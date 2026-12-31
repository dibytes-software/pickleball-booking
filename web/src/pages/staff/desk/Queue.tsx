import type { Ref } from 'react'
import { Link } from 'react-router'
import type { Desk, Id } from '@/lib/api'
import { METHODS, peso } from '@/lib/format'
import { cn } from '@/lib/utils'
import { Button } from '@/ui/Button'
import { Card, Mark } from '@/ui/pieces'
import { SHUT, useAddress } from './address'
import { slotTime, waited } from './words'

const waits = (time: string) => (time === 'just now' ? 'sent just now' : `waits ${time}`)

/** Payments to check, oldest first. The mark "Urgent" never changes a place, and the open one lies face up. */
export function Queue({ desk, open, now, heading }: { desk: Desk; open: Id | undefined; now: number; heading: Ref<HTMLHeadingElement> }) {
  const { at } = useAddress()
  const { to_check: lines, to_check_total: total } = desk
  return (
    <Card on="navy" className="queue">
      <div className="line-up">
        {/* around the heading: inside it the words would no longer count as the heading's name */}
        <div role="status">
          <h1 className="heading" ref={heading} tabIndex={-1}>
            {total} to check
          </h1>
        </div>
        <Button asChild className="back">
          <Link to={at({ ...SHUT, payment: undefined })} preventScrollReset>
            Back to the list
          </Link>
        </Button>
      </div>
      {total === 0 && <p>All payments are checked. New ones show up here by themselves.</p>}
      <ul>
        {lines.map((line) => (
          <li key={line.id}>
            <Link
              to={at({ ...SHUT, payment: line.id })}
              preventScrollReset
              aria-current={line.id === open || undefined}
              className={cn('waiting', line.id === open && 'bz-cream')}
            >
              <span className="line-up">
                <b>{line.name}</b>
                <span className="figure">{peso(line.amount_due)}</span>
              </span>
              <span className="line-up">
                <span>
                  {/* to be seen it would need a second row in every urgent line; the open payment shows it large */}
                  <span className="sr-only">{METHODS[line.method]}, </span>
                  {line.slot.court}, {slotTime(line.slot, now)}
                </span>
                {line.urgent ? <Mark>Urgent, {waited(line.sent_at, now)}</Mark> : <span>{waits(waited(line.sent_at, now))}</span>}
              </span>
            </Link>
          </li>
        ))}
      </ul>
      {total > lines.length && <p className="small">The oldest {lines.length} are here. The next ones move up when these are decided.</p>}
    </Card>
  )
}
