import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { Link, useSearchParams } from 'react-router'
import type { LogLine, Page } from '@/lib/api'
import { serverNow } from '@/lib/clock'
import { dayOf, dayWithYear, time } from '@/lib/format'
import { api } from '@/lib/http'
import { Button } from '@/ui/Button'
import { Field } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { Loading, Problem, Stale } from '@/ui/states'
import { OwnerPage } from './OwnerPage'
import { settingsQuery } from './settings/settings'

const FILTERS = ['from', 'to', 'who', 'action'] as const
/** What an entry is about: the word before the dot of its action. */
const KINDS: [string, string][] = [
  ['payment', 'Payments'],
  ['proof', 'Proofs of payment'],
  ['refund', 'Refunds'],
  ['to_settle', 'To settle'],
  ['booking', 'Bookings'],
  ['hold', 'Held courts'],
  ['walk_in', 'Walk-ins'],
  ['check_in', 'Check-in'],
  ['missed', 'Did not come'],
  ['block', 'Blocked courts'],
  ['invoice', 'Corrected invoices'],
  ['contact', 'Corrected contacts'],
  ['email', 'Emails'],
  ['price', 'Prices'],
  ['marked_dates', 'Marked days'],
  ['opening_hours', 'Opening hours'],
  ['court', 'Courts'],
  ['account', 'Payment accounts'],
  ['venue', 'Venue and tax'],
  ['tax', 'BIR numbers'],
  ['invoices', 'Start of emailed invoices'],
  ['staff', 'Staff'],
  ['venues', 'Added venues'],
  ['person', 'Deleted personal data'],
  ['everything', 'Full downloads'],
  ['clean_up', 'Nightly clean-up'],
]
const OTHERS: Record<string, string> = { system: 'The app', player: 'A player' }

/** Who did what, newest first. The filter and the page stand in the address, so a view can be kept or sent on. */
export default function Log() {
  const [search] = useSearchParams()
  return (
    <OwnerPage title="Activity log">
      <h1 className="heading">Activity log</h1>
      <Filter key={FILTERS.map((name) => search.get(name)).join()} />
      <Lines />
    </OwnerPage>
  )
}

function Filter() {
  const [search, setSearch] = useSearchParams()
  const staff = useQuery(settingsQuery).data?.staff ?? []
  const today = dayOf(serverNow())
  const [wrong, setWrong] = useState('')
  const value = (name: (typeof FILTERS)[number]) => search.get(name) ?? ''
  const people = [...new Set([...staff.map(({ name }) => name), value('who')])].filter((name) => name && !(name in OTHERS))
  return (
    <Card on="cream" className="no-print">
      <form
        className="fill two-or-four"
        onSubmit={(event) => {
          event.preventDefault()
          const typed = new URLSearchParams([...new FormData(event.currentTarget)].filter(([, chosen]) => chosen !== '') as [string, string][])
          const { from, to } = Object.fromEntries(typed)
          if (from > to) return setWrong('The last day comes before the first one.')
          setWrong('')
          setSearch(typed)
        }}
      >
        <Field label="From" name="from" type="date" max={today} defaultValue={value('from')} />
        <Field label="To" name="to" type="date" max={today} defaultValue={value('to')} error={wrong} />
        {/* the names come a moment later than the page */}
        <Field key={people.length} as="select" label="Who" name="who" defaultValue={value('who')}>
          <option value="">Everyone</option>
          {people.map((name) => (
            <option key={name}>{name}</option>
          ))}
          {Object.entries(OTHERS).map(([who, name]) => (
            <option key={who} value={who}>
              {name}
            </option>
          ))}
        </Field>
        <Field as="select" label="Kind" name="action" defaultValue={value('action')}>
          <option value="">All kinds</option>
          {KINDS.map(([kind, name]) => (
            <option key={kind} value={kind}>
              {name}
            </option>
          ))}
        </Field>
        <div className="whole flex flex-wrap items-center gap-frame">
          <Button type="submit" look="main-on-paper">
            Filter
          </Button>
          {FILTERS.some(value) && (
            <Link className="bz-link tap" to="/staff/log">
              Show everything
            </Link>
          )}
        </div>
      </form>
    </Card>
  )
}

function Lines() {
  const [search] = useSearchParams()
  const asked = search.toString()
  const list = useQuery({ queryKey: ['log', asked], queryFn: () => api<Page<LogLine>>(`/api/staff/log${asked && `?${asked}`}`) })
  if (list.isPending) return <Loading on="cream" />
  if (!list.data) return <Problem query={list} quiet />
  const { rows, next } = list.data
  const page = (after: string | null) => {
    const to = new URLSearchParams(search)
    to.delete('after')
    if (after) to.set('after', after)
    return `/staff/log?${to}`
  }
  return (
    <Card on="cream">
      <Stale query={list} />
      {rows.length === 0 ? (
        <p>Nothing here. {FILTERS.some((name) => search.has(name)) ? 'Choose other days, another person or another kind.' : 'Everything that staff do from now on stands here.'}</p>
      ) : (
        <ol className="lines log">
          {rows.map((line) => (
            <Entry key={line.id} line={line} />
          ))}
        </ol>
      )}
      <div className="flex flex-wrap gap-frame">
        {search.has('after') && (
          <Button asChild>
            <Link to={page(null)}>Newest</Link>
          </Button>
        )}
        {next && (
          <Button asChild>
            <Link to={page(next)}>Older</Link>
          </Button>
        )}
        {rows.length > 0 && <Button onClick={() => print()}>Print this page</Button>}
      </div>
    </Card>
  )
}

const Entry = ({ line: { at, who, sentence, reason, code } }: { line: LogLine }) => (
  <li>
    <span className="small">
      {dayWithYear(dayOf(at))}, {time(at)}
    </span>
    <b>{OTHERS[who] ?? who}</b>
    <span className="min-w-0">
      <span className="email">{sentence}.</span>
      {reason && <span className="block email">Reason: {reason}</span>}
    </span>
    <span>
      {code && (
        <Link className="bz-link tap" to={`/staff/bookings/${code}`}>
          {code}
        </Link>
      )}
    </span>
  </li>
)
