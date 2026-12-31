import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { Link } from 'react-router'
import { z } from 'zod'
import type { Block, BlockHits, BlockLookRequest, BlockRequest, Day, DeskDay, Page } from '@/lib/api'
import { serverNow } from '@/lib/clock'
import { addDays, clockHour, dayOf, hourOf, hoursLabel, momentOf, peso, shortDay } from '@/lib/format'
import { api } from '@/lib/http'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Piece } from '@/ui/Choice'
import { Panel } from '@/ui/Dialog'
import { Field, useForm } from '@/ui/Field'
import { useTyped } from '../LeaveGuard'
import { Ledger } from '@/ui/pieces'
import { Loading, Off, Problem, Warning } from '@/ui/states'
import { useDayInput } from './PickSlot'
import { deskQuery } from './queries'
import { slotTime } from './words'

type Props = { id?: string; day: Day; off: boolean; onClose: () => void }

/** Closing courts, and the block that is there already when `id` names one. */
export function BlockPanel({ id, ...props }: Props) {
  const today = props.day === dayOf(serverNow())
  const desk = useQuery(deskQuery(today ? undefined : props.day))
  // ponytail: the first 50 running and coming blocks; ask for one by its id when a venue has more
  const blocks = useQuery({ queryKey: ['blocks'], queryFn: () => api<Page<Block>>('/api/staff/blocks'), enabled: id !== undefined })
  const [done, setDone] = useState<string>()
  const query = id !== undefined && !blocks.data ? blocks : desk
  const block = blocks.data?.rows.find((one) => one.id === id)
  if (done) return <Done sentence={done} onClose={props.onClose} />
  if (id === undefined && desk.data) return <Make {...props} view={desk.data.day} onDone={setDone} />
  if (block && desk.data) return <Change {...props} view={desk.data.day} block={block} onDone={setDone} />
  return (
    <Panel title={id === undefined ? 'Block courts' : 'Blocked'} onClose={props.onClose}>
      {query.isPending ? <Loading on="cream" /> : query.isError ? <Problem query={query} /> : <p>This block is over, or somebody removed it.</p>}
      <Button wide onClick={props.onClose}>
        Close
      </Button>
    </Panel>
  )
}

function Done({ sentence, onClose }: { sentence: string; onClose: () => void }) {
  return (
    <Panel title="Done" onClose={onClose} onSubmit={onClose}>
      <p role="status">{sentence}</p>
      <Button type="submit" look="main-on-paper" wide>
        Close
      </Button>
    </Panel>
  )
}

type Time = { day: Day; hour: number }
type Area = { courts: number[]; from: Time; to: Time }
type Errors = Record<string, string>

const request = ({ courts, from, to }: Area): BlockLookRequest => ({
  court_ids: courts,
  starts_at: momentOf(from.day, from.hour),
  ends_at: momentOf(to.day, to.hour),
})
/** "Sat 6 Mar, 7 to 11 PM", or both ends when it lasts longer than a day. */
const span = ({ from, to }: Area) =>
  from.day === to.day
    ? `${shortDay(from.day)}, ${hoursLabel(momentOf(from.day, from.hour), momentOf(to.day, to.hour))}`
    : `${shortDay(from.day)}, ${clockHour(from.hour)} to ${shortDay(to.day)}, ${clockHour(to.hour)}`
const namesOf = ({ courts }: DeskDay, ids: number[]) => {
  const names = courts.filter(({ id }) => ids.includes(id)).map(({ name }) => name)
  return names.length < 2 ? (names[0] ?? 'No court') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`
}

/** Courts and time. `within` keeps a block that exists from growing. */
function AreaFields({ view, area, onChange, errors, within }: {
  view: DeskDay
  area: Area
  onChange: (area: Area) => void
  errors: Errors
  within?: Area
}) {
  const { courts, from, to } = area
  const offered = within ? view.courts.filter(({ id }) => within.courts.includes(id)) : view.courts
  const toggle = (id: number) => onChange({ ...area, courts: courts.includes(id) ? courts.filter((one) => one !== id) : [...courts, id] })
  const hours = Array.from({ length: 24 }, (_, hour) => hour)
  return (
    <>
      <div role="group" aria-label="Courts" className="choice">
        {offered.map(({ id, name }) => (
          <Piece key={id} chosen={courts.includes(id)} onClick={() => toggle(id)}>
            {name}
          </Piece>
        ))}
      </div>
      <input type="hidden" name="court_ids" value={courts.join()} />
      {errors.court_ids && <Warning>{errors.court_ids}</Warning>}
      <TimeFields name="From" field="starts_at" time={from} hours={hours} error={errors.starts_at} onChange={(next) => onChange({ ...area, from: next, to: to.day < next.day ? { ...to, day: next.day } : to })} />
      <TimeFields name="Until" field="ends_at" time={to} hours={hours.map((hour) => hour + 1)} error={errors.ends_at} onChange={(next) => onChange({ ...area, to: next })} />
    </>
  )
}

function TimeFields({ name, field, time, hours, error, onChange }: {
  name: string
  field: string
  time: Time
  hours: number[]
  error?: string
  onChange: (time: Time) => void
}) {
  const input = useDayInput(time.day, (day) => onChange({ ...time, day }))
  return (
    <div className="area" role="group" aria-label={name}>
      <Field {...input} label={`${name} day`} name={field} error={error} />
      <Field as="select" label="Hour" name={`${field}.hour`} value={time.hour} onChange={(event) => onChange({ ...time, hour: Number(event.target.value) })}>
        {hours.map((hour) => (
          <option key={hour} value={hour}>
            {clockHour(hour)}
          </option>
        ))}
      </Field>
    </div>
  )
}

const TWO_TO_300 = 'Write the reason, 2 to 300 characters.'
const BLOCK = z.object({ court_ids: z.string().min(1, 'Choose at least one court.'), reason: z.string().trim().min(2, TWO_TO_300).max(300, TWO_TO_300) })

/** First a look at what it hits, and only then the button that does it. A changed choice needs a new look. */
function Make({ day, view, off, onClose, onDone }: Props & { view: DeskDay; onDone: (sentence: string) => void }) {
  const client = useQueryClient()
  const form = useForm(BLOCK)
  const typing = useTyped()
  const [area, setArea] = useState<Area>(() => {
    const now = serverNow()
    const opens = view.opens ?? 6
    const hour = day === dayOf(now) ? Math.max(opens, hourOf(new Date(now).toISOString())) : opens
    return { courts: [], from: { day, hour }, to: { day, hour: Math.max(hour + 1, view.closes ?? 24) } }
  })
  const [hits, setHits] = useState<BlockHits>()
  const look = useSend<BlockHits>({ onSuccess: setHits, onError: (error) => form.mark(error.fields) })
  const make = useSend<Block>({
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: ['desk'] })
      void client.invalidateQueries({ queryKey: ['blocks'] })
      const lost = hits && Number(hits.total) > 0 ? ` ${peso(hits.total)} now stands on To settle.` : ''
      onDone(`${namesOf(view, area.courts)} closed: ${span(area)}.${lost}`)
    },
    onError: (error) => {
      form.mark(error.fields)
      if (error.code === 'hits_changed') setHits(error.data as BlockHits)
    },
  })
  const change = (next: Area) => {
    setArea(next)
    setHits(undefined)
    look.reset()
    make.reset()
    if (next.courts !== area.courts) form.mend('court_ids')
  }
  const submit = () => {
    const typed = form.read()
    if (!typed) return
    if (!hits) look.mutate({ path: '/api/staff/blocks/look', body: request(area) })
    else make.mutate({ path: '/api/staff/blocks', body: { ...request(area), reason: typed.reason, seen: hits.seen } satisfies BlockRequest })
  }
  const error = make.error ?? look.error
  const count = hits?.hits.length ?? 0
  return (
    <Panel title="Block courts" form={form.ref} onClose={onClose} onSubmit={submit} {...typing}>
      <AreaFields view={view} area={area} onChange={change} errors={form.errors} />
      <Field label="Reason" name="reason" autoComplete="off" error={form.errors.reason} hint="Players read it: your court is closed because of net repair." />
      {error && Object.keys(error.fields).length === 0 && <Warning>{error.message}</Warning>}
      {hits && <Hits hits={hits} />}
      {off && <Off />}
      {hits ? (
        <Button type="submit" look="main-on-paper" wide disabled={off} busy={make.isPending && 'Closing'}>
          {count === 0 ? `Close ${namesOf(view, area.courts)}` : `Close, and take the hours from ${count === 1 ? '1 booking' : `${count} bookings`}`}
        </Button>
      ) : (
        <Button type="submit" look="main-on-paper" wide disabled={off} busy={look.isPending && 'Looking'}>
          Show what it hits
        </Button>
      )}
      <Button wide onClick={onClose}>
        Cancel
      </Button>
    </Panel>
  )
}

function Hits({ hits: { hits, total } }: { hits: BlockHits }) {
  if (hits.length === 0) return <p role="status">No booking is in this time.</p>
  return (
    <div role="status">
      <p>
        <b>{hits.length === 1 ? '1 booking loses its hours.' : `${hits.length} bookings lose their hours.`}</b> Everybody with an email hears about it at once.
        Removing the block later does not bring them back.
      </p>
      <ul>
        {hits.map(({ booking, hours_lost, to_settle }) => (
          <li key={booking.code} className="hit line-up">
            <span>
              <b>{booking.name}</b>
              <br />
              <span className="small">
                {booking.slot.court}, {slotTime(booking.slot, serverNow())}
                {hours_lost < booking.slot.hours.length && `, loses ${hours_lost} of ${booking.slot.hours.length} hours`}
                {booking.state === 'held' && ', not paid yet'}
              </span>
            </span>
            <span className="figure">{peso(to_settle)}</span>
          </li>
        ))}
      </ul>
      <Ledger lines={[['Goes to To settle', peso(total)]]} />
    </div>
  )
}

/** A block only gets smaller. For more time or more courts there is a second one. */
function Change({ view, block, off, onClose, onDone }: Props & { view: DeskDay; block: Block; onDone: (sentence: string) => void }) {
  const client = useQueryClient()
  const last = hourOf(block.ends_at) || 24
  const before: Area = {
    courts: block.court_ids,
    from: { day: dayOf(block.starts_at), hour: hourOf(block.starts_at) },
    to: { day: last === 24 ? addDays(dayOf(block.ends_at), -1) : dayOf(block.ends_at), hour: last },
  }
  const [area, setArea] = useState(before)
  const typing = useTyped()
  const done = (sentence: string) => () => {
    void client.invalidateQueries({ queryKey: ['desk'] })
    void client.invalidateQueries({ queryKey: ['blocks'] })
    onDone(sentence)
  }
  const save = useSend<Block>({ onSuccess: done(`${namesOf(view, area.courts)} closed: ${span(area)}. All other hours are open again.`) })
  const remove = useSend<void>({ onSuccess: done('The block is gone, and its hours are open again.') })
  const path = `/api/staff/blocks/${block.id}`
  const error = save.error ?? remove.error
  const errors = area.courts.length === 0 ? { court_ids: 'Choose at least one court, or remove the block.' } : (error?.fields ?? {})
  const changed = JSON.stringify(request(area)) !== JSON.stringify(request(before))
  return (
    <Panel
      {...typing}
      title={`Closed: ${block.reason}`}
      onClose={onClose}
      onSubmit={() => {
        if (changed && area.courts.length > 0) save.mutate({ path, method: 'PUT', body: request(area) })
      }}
    >
      <p>
        {namesOf(view, block.court_ids)}, {span(before)}, by {block.by}.
      </p>
      <AreaFields view={view} area={area} onChange={setArea} errors={errors} within={before} />
      <p className="small">A block can get shorter here. For more time or more courts, add another one.</p>
      {error && Object.keys(error.fields).length === 0 && <Warning>{error.message}</Warning>}
      {off && <Off />}
      <Button type="submit" look="main-on-paper" wide disabled={off || !changed} busy={save.isPending && 'Saving'}>
        Save the shorter block
      </Button>
      <Button wide disabled={off} busy={remove.isPending && 'Removing'} onClick={() => remove.mutate({ path, method: 'DELETE' })}>
        Remove the block
      </Button>
      <p className="small">
        Bookings that lost their hours do not come back by themselves. Their money stands on{' '}
        <Link to="/staff/to-settle" className="bz-link">
          To settle
        </Link>
        .
      </p>
      <Button wide onClick={onClose}>
        Close
      </Button>
    </Panel>
  )
}
