import { useInfiniteQuery, useQuery } from '@tanstack/react-query'
import { useState, type ReactNode } from 'react'
import { Link } from 'react-router'
import { z } from 'zod'
import type { BookingRecord, CloseSettleRequest, SettleLine } from '@/lib/api'
import { useNow } from '@/lib/clock'
import * as fields from '@/lib/fields'
import { METHODS, peso, when } from '@/lib/format'
import { Button } from '@/ui/Button'
import { Choice } from '@/ui/Choice'
import { Panel } from '@/ui/Dialog'
import { Field } from '@/ui/Field'
import { Call, Card } from '@/ui/pieces'
import { Loading, Message, Off, Problem, Stale } from '@/ui/states'
import { SHUT, useAddress } from './desk/address'
import { waited, WHY } from './desk/words'
import { StaffPage } from './Layout'
import { Act, Work, type ActProps } from './record/Act'
import { More } from './record/More'
import { Move } from './record/Move'
import { listQuery, recordQuery } from './record/queries'
import { Refund } from './record/Refund'

/** Money the venue has without a court for it. An entry leaves only by a new time, a refund, or a written reason. */
export default function ToSettle() {
  const { asked, go } = useAddress()
  const [said, setSaid] = useState<{ text: string }>()
  const query = useInfiniteQuery({ ...listQuery<SettleLine>('to-settle', '/api/staff/to-settle'), refetchInterval: 20_000 })
  const entries = query.data?.pages.flatMap((page) => page.rows) ?? []
  const entry = entries.find(({ id }) => id === asked.entry)
  const off = query.isRefetchError
  const props = {
    off,
    onClose: () => go(SHUT),
    onDone: (text: string) => {
      setSaid({ text })
      go(SHUT)
    },
  }
  return (
    <StaffPage title="To settle">
      <h1 className="heading">To settle</h1>
      <Stale query={query} />
      {query.isPending && <Loading on="cream" />}
      {!query.data && query.isError && <Problem query={query} />}
      {query.data && (
        <Work open={entry && `${asked.panel} ${entry.id}`} said={said} panel={entry && <Way out={asked.panel} entry={entry} {...props} />}>
          {entries.length === 0 ? (
            <Message title="Nothing to settle">
              <p>Money without a court shows up here: a late proof, a closed court, a wrong amount.</p>
            </Message>
          ) : (
            <Card on="cream">
              <p>Money without a court for it, the oldest first. Give each entry a new time, a refund, or a written reason.</p>
              {off && <Off />}
              <ul className="entries" aria-label="To settle">
                {entries.map((line) => (
                  <Entry
                    key={line.id}
                    entry={line}
                    off={off}
                    onOpen={(panel) => {
                      setSaid(undefined)
                      go({ entry: line.id, panel })
                    }}
                  />
                ))}
              </ul>
              <More query={query} />
            </Card>
          )}
        </Work>
      )}
    </StaffPage>
  )
}

/** Without a court only a new time, a refund or "no money" ends the booking; other words would leave it like that. */
const lostCourt = ({ booking, why }: SettleLine) => booking.state === 'no_court' && (why === 'slot_gone' || why === 'closed_court')

function Entry({ entry, off, onOpen }: {
  entry: SettleLine
  off: boolean
  onOpen: (panel: string) => void
}) {
  const now = useNow(60_000)
  const { id, booking, why, amount, method, purpose, created_at, mobile, email } = entry
  const { code, name, slot } = booking
  const lost = lostCourt(entry)
  const about = `${METHODS[method]}${purpose === 'difference' ? ', the difference paid at the door' : ''}. ${WHY[why]}`
  const way = (panel: string) => ({ 'data-opens': `${panel} ${id}`, disabled: off, onClick: () => onOpen(panel) })
  return (
    <li>
      <div className="grid gap-1 [overflow-wrap:anywhere]">
        <h2 className="over">
          <span className="heading">{peso(amount)}</span>{' '}
          <Link to={`/staff/bookings/${code}`} className="bz-link">
            {name}, {code}
          </Link>
        </h2>
        <p>
          {about} It was {slot.court}, <span className="whitespace-nowrap">{when(slot.starts_at, slot.ends_at)}</span>.
        </p>
        <p className="small">
          Waits {waited(created_at, now).replace('just now', 'since a moment ago')}. {mobile && <Call number={mobile} />}
          {mobile && email && ', '}
          {email ?? (!mobile && 'No mobile number and no email address.')}
        </p>
      </div>
      <div className="act" role="group" aria-label={`Ways out for ${name}, ${code}, ${peso(amount)}, ${about}`}>
        {lost && <Button {...way('move')}>New time</Button>}
        <Button {...way('refund')}>Refund</Button>
        {/* staff took the difference at the door themselves, so the server refuses "no money" for it */}
        {!(lost && purpose === 'difference') && <Button {...way('close')}>{lost ? 'No money arrived' : 'Reason'}</Button>}
      </div>
    </li>
  )
}

type WayProps = Omit<ActProps, 'record'> & { entry: SettleLine }

function Way({ out, ...props }: WayProps & { out?: string }) {
  if (out === 'close') return <Close {...props} />
  return (
    <WithRecord code={props.entry.booking.code} title={props.entry.booking.name} onClose={props.onClose}>
      {(record) => {
        if (out === 'refund') return <Refund {...props} record={record} />
        if (record.hours_to_move) return <Move {...props} record={record} hours={record.hours_to_move} />
        return (
          <Panel title="No new time" onClose={props.onClose} onSubmit={props.onClose}>
            <p>This booking cannot be moved any more. Record a refund, or write a reason.</p>
            <Button type="submit" look="main-on-paper" wide>
              Back to the list
            </Button>
          </Panel>
        )
      }}
    </WithRecord>
  )
}

function WithRecord({ code, title, onClose, children }: { code: string; title: string; onClose: () => void; children: (record: BookingRecord) => ReactNode }) {
  const query = useQuery(recordQuery(code))
  if (query.data) return children(query.data)
  return (
    <Panel title={title} onClose={onClose}>
      {query.isPending ? <p role="status">Loading the booking</p> : <p role="alert">{query.error.message}</p>}
      {query.isError && <Button onClick={() => query.refetch()}>Try again</Button>}
      <Button wide onClick={onClose}>
        Cancel
      </Button>
    </Panel>
  )
}

const CLOSE = z.object({ note: fields.reason })
const HOW: { value: CloseSettleRequest['how']; text: string }[] = [
  { value: 'no_money', text: 'No money arrived' },
  { value: 'other', text: 'Another reason' },
]

/** The third way out: somebody writes why nothing has to happen any more. */
function Close({ entry, ...rest }: WayProps) {
  const { id, amount, booking } = entry
  const lost = lostCourt(entry)
  const [how, setHow] = useState<CloseSettleRequest['how']>('no_money')
  return (
    <Act
      {...rest}
      title={`Take ${booking.name} off the list`}
      schema={CLOSE}
      request={({ note }) => ({ path: `/api/staff/to-settle/${id}/close`, body: { how, note } satisfies CloseSettleRequest })}
      said={() => `${booking.name} is off the list, with your reason.`}
      button="Take it off the list"
      busy="Saving"
    >
      {(errors) => (
        <>
          {lost ? (
            <p>
              Only when {peso(amount)} never arrived. The payment is then rejected, and an invoice for it is cancelled. {booking.name} is told by email. This cannot be undone.
            </p>
          ) : (
            <>
              <p>
                {peso(amount)} is then settled without a refund and without a new time. This cannot be undone. The reason stays in the history of the booking.
              </p>
              <Choice name="how" label="What happened" value={how} onChange={setHow} options={HOW} />
            </>
          )}
          <Field label="Reason" name="note" autoComplete="off" error={errors.note} />
        </>
      )}
    </Act>
  )
}
