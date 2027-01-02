import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { Link, Navigate } from 'react-router'
import { z } from 'zod'
import type { Venues, VenueAdded, VenueLine, VenueRequest } from '@/lib/api'
import { email, theirName } from '@/lib/fields'
import { api } from '@/lib/http'
import { venueQuery } from '@/lib/queries'
import { Button, CopyButton } from '@/ui/Button'
import { Field } from '@/ui/Field'
import { Card, Mark } from '@/ui/pieces'
import { Loading, Problem, Stale } from '@/ui/states'
import { ChangeForm } from './ChangeForm'
import { useMe } from './Layout'
import { LeaveGuard } from './LeaveGuard'
import { OwnerPage } from './OwnerPage'

const venuesQuery = queryOptions({
  queryKey: ['venues'],
  queryFn: () => api<Venues>('/api/staff/venues', { background: true }),
  refetchInterval: ({ state }) => (state.data?.venues.some((venue) => venue.state === 'opening') ? 2000 : 15_000),
})

const STATES: Record<VenueLine['state'], string> = {
  opening: 'Opening',
  away: 'Does not answer',
  waits_for_owner: 'Waits for its owner',
  setup: 'Being set up',
  open: 'Open for booking',
}
const hostOf = (address: string) => address.replace(/^https?:\/\//, '')

/** Venues for others. Each has an address, courts, prices, people and books of its own. Only the first venue has this
 *  page. */
export default function VenuesPage() {
  const me = useMe()
  const own = useQuery(venueQuery)
  const list = useQuery({ ...venuesQuery, enabled: me.home && me.role === 'owner' })
  if (!me.home) return <Navigate to="/staff" replace />
  return (
    <OwnerPage title="Venues">
      <h1 className="heading">Venues</h1>
      {list.data ? (
        <LeaveGuard>
          <Stale query={list} />
          <Both list={list.data} ownMissing={own.data?.open === false} />
        </LeaveGuard>
      ) : list.isError ? (
        <Problem query={list} />
      ) : (
        <Loading on="cream" />
      )}
    </OwnerPage>
  )
}

function Both({ list, ownMissing }: { list: Venues; ownMissing: boolean }) {
  const client = useQueryClient()
  /** The venue whose owner gets a new link; otherwise a new venue is added. */
  const [waiting, setWaiting] = useState<VenueLine>()
  const [added, setAdded] = useState<VenueAdded>()
  const start = (venue?: VenueLine) => {
    setAdded(undefined)
    setWaiting(venue)
  }
  const line = list.venues.find(({ address }) => address === added?.address)
  return (
    <div className="halves">
      <Card on="cream">
        {added ? (
          <Ready title={waiting ? 'Here is the new link' : 'The venue is added'} added={added} opening={!line || line.state === 'opening'} again={() => start()} />
        ) : waiting || list.places > 0 ? (
          <Form
            key={waiting?.address ?? 'new'}
            home={list.home}
            first={list.venues.length === 0}
            waiting={waiting}
            cancel={() => start()}
            onSaved={(answer) => {
              setAdded(answer)
              void client.invalidateQueries({ queryKey: venuesQuery.queryKey })
            }}
          />
        ) : (
          <>
            <h2 className="heading">Every place is taken</h2>
            <p>The person who looks after this site can make room for more. docs/RUNBOOK.md, part 11, says how.</p>
          </>
        )}
      </Card>
      <Card on="cream">
        <h2 className="heading">Added so far</h2>
        {list.venues.length === 0 ? (
          <p>None yet. The first one you add stands here, and you see how far its setup is.</p>
        ) : (
          <ul className="lines">
            {list.venues.map((venue) => (
              <li key={venue.address} className="line-up">
                <div className="min-w-0">
                  {venue.trade_name && <b>{venue.trade_name} </b>}
                  <Mark>{STATES[venue.state]}</Mark>
                  <a className="bz-link email block py-frame" href={venue.address} target="_blank" rel="noreferrer">
                    {hostOf(venue.address)}
                  </a>
                  <span className="small block">In the copies: {venue.database}</span>
                </div>
                {venue.state === 'waits_for_owner' && (
                  <Button aria-label={`New link for ${hostOf(venue.address)}`} onClick={() => start(venue)}>
                    New link
                  </Button>
                )}
              </li>
            ))}
          </ul>
        )}
        {list.places > 0 && <p className="small">There is room for {list.places} more.</p>}
        {ownMissing && (
          <p className="small">
            Do you have courts of your own? They can be booked here, at {list.home}.{' '}
            <Link className="bz-link" to="/staff/setup">
              Set up your own venue
            </Link>
          </p>
        )}
      </Card>
    </div>
  )
}

const VENUE = z.object({
  address: z
    .string()
    .trim()
    .toLowerCase()
    .regex(/^(https?:\/\/)?[a-z0-9]([a-z0-9.:-]*[a-z0-9])?\/?$/, 'Use small letters, digits and -, such as north.'),
  name: theirName,
  email,
})

function Form({ home, first, waiting, cancel, onSaved }: { home: string; first: boolean; waiting?: VenueLine; cancel: () => void; onSaved: (answer: VenueAdded) => void }) {
  const [typed, setTyped] = useState('')
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (waiting) box.current?.querySelector<HTMLElement>('[name=name]')?.focus()
  }, [waiting])
  const name = hostOf(typed.trim().toLowerCase())
  const own = name.includes('.') && !name.endsWith(`.${home}`)
  return (
    <div ref={box} className="grid gap-frame">
      <h2 className="heading">{waiting ? 'New link for the owner' : 'Add a venue'}</h2>
      <ChangeForm<typeof VENUE, VenueAdded>
        schema={VENUE}
        request={(body) => ({ path: '/api/staff/venues', body: { ...body, ...(waiting && { again: true }) } satisfies VenueRequest })}
        onSaved={onSaved}
        save={waiting ? 'Make a new link' : 'Add this venue'}
        busy={waiting ? 'Making the link' : 'Adding'}
        beside={waiting && <Button onClick={cancel}>Cancel</Button>}
      >
        {(errors) => (
          <>
            {waiting ? (
              <Field label="Address" name="address" defaultValue={hostOf(waiting.address)} readOnly error={errors.address} hint="The link of before stops working." />
            ) : (
              <Field
                label="Address"
                name="address"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                placeholder="north"
                onChange={(event) => setTyped(event.target.value)}
                error={errors.address}
                hint={
                  own ? (
                    <>Players open {name}. First this address has to lead here: docs/RUNBOOK.md, part 11.</>
                  ) : (
                    <>
                      Players open {name.includes('.') ? name : `${name || 'north'}.${home}`}. This cannot be changed later.
                      {first && ` Before the first one, every address in front of ${home} has to lead here: docs/RUNBOOK.md, part 11 A.`}
                    </>
                  )
                }
              />
            )}
            <Field label="Name of its owner" name="name" autoComplete="off" error={errors.name} />
            <Field
              label="Email of its owner"
              name="email"
              type="email"
              autoComplete="off"
              error={errors.email}
              hint="You get a link to send to this person. Do you set up the venue for them? Then type your own name and email, and add them as an owner later, under Settings, Staff."
            />
          </>
        )}
      </ChangeForm>
    </div>
  )
}

/** The link is shown only now. Until the venue has opened it would lead nowhere. */
function Ready({ title, added: { address, link }, opening, again }: { title: string; added: VenueAdded; opening: boolean; again: () => void }) {
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => heading.current?.focus(), [])
  return (
    <>
      <h2 ref={heading} tabIndex={-1} className="heading">
        {title}
      </h2>
      <p role="status" className="wrap-anywhere">
        {hostOf(address)} {opening ? 'opens in a few seconds.' : 'is ready for its setup.'}
      </p>
      <div className="copy">
        <div>
          <span className="label">Link for its owner</span>
          <span className="wrap-anywhere">{link}</span>
        </div>
        <CopyButton value={link} what="link" />
      </div>
      <p>Send it to the owner. Whoever opens it chooses a password and then goes through the setup: courts, hours, prices, payment accounts and staff.</p>
      <p>Open it yourself only if you set up the venue for them. It shows the key for the authenticator app, and only its owner may know that.</p>
      <p className="small">The link is shown only now. It works once, for 3 days. You can make a new one here as long as nobody has used it.</p>
      <p className="small">Before the first day of next month its copies need three rules at Cloudflare, and the venue needs a monitor: docs/RUNBOOK.md, part 11 A.</p>
      <div className="flex flex-wrap gap-frame">
        {!opening && (
          <Button asChild>
            <a href={link} target="_blank" rel="noreferrer">
              Open the link
            </a>
          </Button>
        )}
        <Button onClick={again}>Add another venue</Button>
      </div>
    </>
  )
}
