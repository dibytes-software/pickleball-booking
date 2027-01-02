import { useQuery } from '@tanstack/react-query'
import { useEffect, type ReactNode } from 'react'
import { Link, Outlet, ScrollRestoration, useOutletContext, useRouteError } from 'react-router'
import type { Venue } from '@/lib/api'
import { heldLink } from '@/lib/link'
import { venueQuery } from '@/lib/queries'
import { Button } from '@/ui/Button'
import { Page, TestCopy } from '@/ui/Page'
import { Call } from '@/ui/pieces'
import { Loading, Message, Problem } from '@/ui/states'

/** Everything a player sees needs the venue, so it is asked for here, once. */
export function PlayerLayout() {
  const venue = useQuery(venueQuery)
  const known = venue.data !== undefined // and with it the server's time
  useEffect(() => {
    if (!known) return
    heldLink() // the link of a hold that has run out leaves the device, whichever page is open
    const timer = setInterval(heldLink, 5000)
    return () => clearInterval(timer)
  }, [known])
  if (venue.isPending) return <Waiting />
  if (!venue.data) {
    return (
      <Page title="No connection">
        <Problem query={venue} first />
      </Page>
    )
  }
  return (
    <>
      {venue.data.test_copy && <TestCopy />}
      <ScrollRestoration />
      {venue.data.open ? <Outlet context={venue.data} /> : <NotOpen venue={venue.data} />}
    </>
  )
}

export const useVenue = () => useOutletContext<Venue>()

export const Waiting = () => (
  <main className="player">
    <h1 className="sr-only">Pickleball</h1>
    <Loading />
  </main>
)

/** No bookings here, or not yet. At the address of the first venue this is where venues for others are set up. */
function NotOpen({ venue: { home, no_owner, trade_name: name } }: { venue: Venue }) {
  const title = home ? 'Set up a venue' : `${name || 'This venue'} is being set up`
  return (
    <Page title={title} bar={name && <header className="bar"><span className="wordmark bz-foil">{name}</span></header>}>
      <Message title={title} first on="green">
        {home ? (
          <>
            <p>Give a venue its own booking site: an address, courts, hours, prices, payment accounts and staff.</p>
            <Button look="main" wide asChild>
              {no_owner ? <Link to="/staff/first">Make the first account</Link> : <Link to="/staff/venues">Sign in and start</Link>}
            </Button>
            <p className="small">Do you want to book a court? Open the address that your venue gave you.</p>
          </>
        ) : (
          <>
            <p>You can book a court here as soon as the setup is finished.</p>
            {no_owner ? (
              <p>Do you run this venue? Open the link that you were given, and choose a password.</p>
            ) : (
              <>
                <p>Do you run this venue?</p>
                <Button look="main" wide asChild>
                  <Link to="/staff/setup">Go on with the setup</Link>
                </Button>
              </>
            )}
          </>
        )}
      </Message>
    </Page>
  )
}

/** The venue's number, to press. */
export const Phone = () => <Call number={useVenue().phone} />

/** The head of every player's page but the first: the venue's name leads home. */
export const Bar = ({ children }: { children?: ReactNode }) => (
  <nav className="bar" aria-label="Main">
    <Link to="/" className="wordmark bz-foil">
      {useVenue().trade_name}
    </Link>
    {children}
  </nav>
)

export const NotFound = () => (
  <Page title="Page not found">
    <Message title="There is no page here" first>
      <p>The address may be typed wrong or out of date.</p>
      <Button look="main-on-paper" asChild>
        <Link to="/">See free courts</Link>
      </Button>
    </Message>
  </Page>
)

/** A part of the app could not be loaded, most often because a new version went online meanwhile. */
export function Broken() {
  const error = useRouteError()
  return (
    <Page title="This page did not load">
      <Message title="This page did not load" first>
        <p role="alert">There may be a new version, or the connection was lost. Nothing you sent before is lost.</p>
        {import.meta.env.DEV && <p className="small">{String(error)}</p>}
        <Button look="main-on-paper" onClick={() => location.reload()}>
          Load it again
        </Button>
      </Message>
    </Page>
  )
}
