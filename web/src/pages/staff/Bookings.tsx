import { keepPreviousData, useInfiniteQuery } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import { Link, useLocation } from 'react-router'
import type { BookingLine } from '@/lib/api'
import { useNow } from '@/lib/clock'
import { dayOf, hoursLabel, peso, shortDay } from '@/lib/format'
import { Button } from '@/ui/Button'
import { Field } from '@/ui/Field'
import { Card, Mark } from '@/ui/pieces'
import { Loading, Message, Problem, Stale } from '@/ui/states'
import { useAddress } from './desk/address'
import { stateOf } from './desk/words'
import { StaffPage } from './Layout'
import { More } from './record/More'
import { listQuery } from './record/queries'

const PAUSE = 250 // while somebody types

export default function Bookings() {
  const { asked, go } = useAddress()
  const { day = '' } = asked
  const q = (useLocation().state as { q?: string } | null)?.q ?? ''
  const search = (next: { q: string; day?: string }) => go({ day: next.day }, { q: next.q })
  const query = useInfiniteQuery({ ...listQuery<BookingLine>('bookings', '/api/staff/bookings/find', { q, day }), placeholderData: keepPreviousData })
  const rows = query.data?.pages.flatMap((page) => page.rows) ?? []
  const looking = query.isPlaceholderData // these are the rows of the search before
  return (
    <StaffPage title="Bookings">
      <h1 className="heading">Bookings</h1>
      <Search q={q} day={day} onSearch={search} />
      <Stale query={query} />
      {query.isPending && <Loading on="cream" />}
      {!query.data && query.isError && <Problem query={query} />}
      {query.data && (
        <p role="status" className={looking || rows.length > 0 ? 'small' : 'sr-only'}>
          {looking ? 'Looking.' : counted(rows.length, query.hasNextPage, q, day)}
        </p>
      )}
      {query.data && !looking && rows.length === 0 && <Nothing q={q} day={day} onEveryDay={() => search({ q })} />}
      {rows.length > 0 && (
        <Card on="cream">
          <Found rows={rows} />
          <More query={query} />
        </Card>
      )}
    </StaffPage>
  )
}

const counted = (count: number, more: boolean, q: string, day: string) => {
  if (count === 0) return 'Nothing found.'
  if (!q && !day) return 'The bookings around today, the nearest first.'
  return `${more ? `The first ${count}` : count} ${count === 1 ? 'booking' : 'bookings'}${day ? ` on ${shortDay(day)}` : ''}.`
}

function Search({ q, day, onSearch }: { q: string; day: string; onSearch: (asked: { q: string; day: string }) => void }) {
  const form = useRef<HTMLFormElement>(null)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  useEffect(() => () => clearTimeout(timer.current), [])
  // the address changed without the field, for example by "Bookings" in the bar
  useEffect(() => {
    for (const [name, value] of Object.entries({ q, day })) {
      const field = form.current?.querySelector<HTMLInputElement>(`[name=${name}]`)
      if (field && field !== document.activeElement) field.value = value
    }
  }, [q, day])
  const read = () => {
    const typed = Object.fromEntries(new FormData(form.current!)) as { q: string; day: string }
    onSearch({ q: typed.q.trim(), day: typed.day > '2020' ? typed.day : '' }) // a year that is still being typed is 0002
  }
  return (
    <form
      ref={form}
      role="search"
      className="search"
      onSubmit={(event) => event.preventDefault()}
      onChange={() => {
        clearTimeout(timer.current)
        timer.current = setTimeout(read, PAUSE)
      }}
    >
      <Field
        label="Find a booking"
        name="q"
        type="search"
        autoComplete="off"
        autoCapitalize="none"
        spellCheck={false}
        maxLength={80}
        defaultValue={q}
        hint="Part of a name, a mobile number, a booking code or a reference number."
      />
      <Field label="Day, if you know it" name="day" type="date" defaultValue={day} />
    </form>
  )
}

function Found({ rows }: { rows: BookingLine[] }) {
  const today = dayOf(useNow(60_000))
  return (
    <ul className="found" aria-label="Bookings">
      {rows.map((booking) => {
        const { code, name, slot, total } = booking
        return (
          <li key={code}>
            <Link to={`/staff/bookings/${code}`}>
              <span>
                <b>{name}</b> <span className="small">{code}</span>
              </span>
              <span className="small">
                {slot.court}, {slot.day === today ? 'today' : shortDay(slot.day)}, {hoursLabel(slot.starts_at, slot.ends_at)}
              </span>
              <span>{peso(total)}</span>
              <Mark>{stateOf(booking)}</Mark>
            </Link>
          </li>
        )
      })}
    </ul>
  )
}

/** A search without a result says what to try next. */
function Nothing({ q, day, onEveryDay }: { q: string; day: string; onEveryDay: () => void }) {
  return (
    <Message title={q ? `Nothing found for ${q}` : 'No bookings here'}>
      {q && <p>Try a shorter part of the name, the last 4 digits of the mobile number, or the booking code from the email.</p>}
      {!q && <p>{day ? `Nobody has booked ${shortDay(day)}.` : 'New bookings show up here.'}</p>}
      {day && (
        <Button look="main-on-paper" onClick={onEveryDay}>
          {q ? 'Look on every day' : 'Show the days around today'}
        </Button>
      )}
    </Message>
  )
}
