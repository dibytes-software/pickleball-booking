import type { UseQueryResult } from '@tanstack/react-query'
import { useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { Link } from 'react-router'
import type { Day, Desk, DeskDay, PaymentLine } from '@/lib/api'
import { clockHour, dayOf, dayWord, hourOf, hoursLabel, momentOf, shortDay, time } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Button } from '@/ui/Button'
import { Loading, Problem } from '@/ui/states'
import { useAddress } from './address'
import { hoursShown, laid, type Laid } from './lanes'

const LOOKS = { held: 'held', to_check: 'bz-cream', confirmed: 'bz-green', block: 'bz-navy' }

const says = (piece: Laid, now: number): [title: string, state: string] => {
  if (piece.what === 'block') return [`Closed: ${piece.reason ?? ''}`, '']
  const name = piece.name ?? piece.code ?? ''
  if (piece.what === 'to_check') return [name, 'To check']
  if (piece.what === 'held') {
    const left = piece.hold_ends_at && Math.max(1, Math.ceil((Date.parse(piece.hold_ends_at) - now) / 60_000))
    return ['Held', left ? `${left} min left` : name]
  }
  if (piece.missed) return [name, 'Did not come']
  return [name, piece.checked_in ? 'Checked in' : 'Paid']
}

/** The courts of one day, today or the one that was picked. `children` are the buttons at the right. */
export function Courts({ query, day, now, lines, children }: {
  query: UseQueryResult<Desk>
  day: Day
  now: number
  lines: PaymentLine[]
  children?: ReactNode
}) {
  const today = dayOf(now)
  const word = day === today ? dayWord(new Date(now).toISOString(), now).toLowerCase() : `on ${shortDay(day)}`
  const view = query.data?.day
  const hours = view ? hoursShown(view) : []
  return (
    <section className="courts" aria-labelledby="courts">
      <div className="over">
        <h2 className="heading" id="courts">
          Courts {word}
        </h2>
        <PickDay today={today} day={day} />
        {children}
      </div>
      {view && hours.length > 0 && <Lanes key={day} day={view} hours={hours} now={now} lines={lines} />}
      {view && hours.length === 0 && <p>The venue is closed on this day, and nothing is booked.</p>}
      {query.isPending && <Loading />}
      {!view && query.isError && <Problem query={query} />}
    </section>
  )
}

/** Any other day is one step away. While somebody types, the field keeps the date that is not whole yet. */
function PickDay({ today, day }: { today: Day; day: Day }) {
  const { go } = useAddress()
  const [draft, setDraft] = useState<string>()
  const show = (next: Day) => go({ day: next === today ? undefined : next })
  return (
    <>
      <label className="bz-field beside">
        <span>Day</span>
        <input
          type="date"
          name="day"
          value={draft ?? day}
          onChange={({ target: { value } }) => {
            setDraft(value)
            if (value > '2020') show(value)
          }}
          onBlur={() => setDraft(undefined)}
        />
      </label>
      {day !== today && <Button onClick={() => show(today)}>Back to today</Button>}
    </>
  )
}

/** One lane to a court, laid out on the felt. It opens two hours before now and scrolls sideways in its own box. */
function Lanes({ day, hours, now, lines }: { day: DeskDay; hours: number[]; now: number; lines: PaymentLine[] }) {
  const box = useRef<HTMLDivElement>(null)
  const first = hours[0]
  const past = (now - Date.parse(momentOf(day.day, first))) / 3_600_000
  const running = past >= 0 && past < hours.length ? Math.floor(past) : -1
  const [start] = useState(Math.max(0, running - 2)) // later the clerk decides what is in view
  useLayoutEffect(() => {
    const column = box.current?.querySelector<HTMLElement>(`[data-hour="${start}"]`)
    if (column) box.current!.scrollLeft = column.offsetLeft
  }, [start])
  const pieces = laid(day)
  return (
    <div className="table">
      <div className="names" aria-hidden="true">
        {day.courts.map((court) => (
          <b key={court.id}>{court.name}</b>
        ))}
      </div>
      {/* the box scrolls sideways, so the keyboard has to reach it */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      <section ref={box} className="lanes" data-scrolls tabIndex={0} aria-label="Courts hour by hour">
        <div className="track" style={{ '--hours': hours.length } as CSSProperties}>
          <div className="lane hrs" aria-hidden="true">
            {hours.map((hour, place) => (
              <span key={hour} data-hour={place} className={cn(place === running && 'at')}>
                {place === running ? time(now) : clockHour(hour)}
              </span>
            ))}
          </div>
          {running >= 0 && <div className="now" style={{ left: `${(past / hours.length) * 100}%` }} />}
          {day.courts.map((court) => (
            <ul key={court.id} className="lane" aria-label={court.name}>
              {pieces
                .filter((piece) => piece.court_id === court.id)
                .map((piece) => (
                  <li key={piece.from} style={{ gridColumn: `${piece.from - first + 1} / span ${piece.count}` }}>
                    <Piece piece={piece} court={court.name} now={now} payment={lines.find((line) => line.code === piece.code)} />
                  </li>
                ))}
            </ul>
          ))}
        </div>
      </section>
    </div>
  )
}

/** A payment to check opens on the desk, everything else on the page of its booking. */
function Piece({ piece, court, now, payment }: { piece: Laid; court: string; now: number; payment: PaymentLine | undefined }) {
  const { at } = useAddress()
  const [title, state] = says(piece, now)
  const ends = momentOf(dayOf(piece.starts_at), hourOf(piece.starts_at) + piece.count)
  const words = (
    <>
      <span>{title}</span>
      {state && <small>{state}</small>}
      <span className="sr-only">
        {court}, {hoursLabel(piece.starts_at, ends)}
      </span>
    </>
  )
  if (piece.what === 'block') return <span className="bz-btn bz-navy">{words}</span>
  return (
    <Link
      className={cn('bz-btn', LOOKS[piece.what])}
      to={payment ? at({ payment: payment.id }) : `/staff/bookings/${piece.code}`}
      preventScrollReset={payment !== undefined}
    >
      {words}
    </Link>
  )
}
