import { useQuery } from '@tanstack/react-query'
import { useEffect, type ReactNode } from 'react'
import { Link, Outlet, ScrollRestoration, useOutletContext, useRouteError } from 'react-router'
import type { Venue } from '@/lib/api'
import { heldLink } from '@/lib/link'
import { venueQuery } from '@/lib/queries'
import { Button } from '@/ui/Button'
import { Page, TestCopy } from '@/ui/Page'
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
      {venue.data.open ? <Outlet context={venue.data} /> : <NotOpen name={venue.data.trade_name} />}
    </>
  )
}

export const useVenue = () => useOutletContext<Venue>()

export const Waiting = () => (
  <main className="player">
    <Loading />
  </main>
)

const NotOpen = ({ name }: { name: string }) => (
  <Page title="Booking is not open yet" bar={name && <header className="bar"><span className="wordmark bz-foil">{name}</span></header>}>
    <Message title="Booking is not open yet" first on="green">
      <p>We are still setting up. Come back soon to book a court here.</p>
    </Message>
  </Page>
)

/** The venue's number, to press. */
export function Phone() {
  const { phone } = useVenue()
  return (
    <a className="bz-link whitespace-nowrap" href={`tel:${phone.replace(/\s/g, '')}`}>
      {phone}
    </a>
  )
}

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
