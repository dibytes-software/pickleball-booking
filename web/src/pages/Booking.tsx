import { useQuery } from '@tanstack/react-query'
import { useEffect } from 'react'
import { Link, useLocation, useNavigate } from 'react-router'
import type { BookingState, PlayerBooking } from '@/lib/api'
import { forgetLink, keepLink, keptLink } from '@/lib/link'
import { bookingQuery } from '@/lib/queries'
import { Button } from '@/ui/Button'
import { Page } from '@/ui/Page'
import { Loading, Message, Problem, Stale } from '@/ui/states'
import { Confirmed, NoCourt, Refunded, Rejected, ToCheck } from './booking/After'
import { Pay } from './booking/Pay'
import { Bar, Phone } from './Layout'

/** One private link opens one booking and shows where it stands. The page asks again by itself. */
export default function Booking() {
  const secret = useLocation().hash.slice(1)
  const navigate = useNavigate()
  const query = useQuery({ ...bookingQuery(secret), enabled: secret !== '' })
  const booking = query.data
  const status = query.error?.status
  const without = !secret ? 'none' : status === 404 ? 'unknown' : status === 410 ? 'replaced' : undefined

  useEffect(() => {
    const kept = keptLink()
    if (!secret && kept) void navigate(`/booking#${kept}`, { replace: true })
  }, [secret, navigate])
  const known = booking !== undefined
  const until = booking?.state === 'held' ? booking.hold_ends_at : null
  useEffect(() => {
    if (secret && without) forgetLink(secret) // first, because what the page knew before is still there
    else if (known) keepLink(secret, until)
  }, [known, until, without, secret])
  // another state is another page: its heading takes the focus, and a screen reader starts to read there
  const step = booking && stepOf(booking.state)
  useEffect(() => {
    scrollTo(0, 0) // in braces: new browsers return a promise here, which React would take for a clean-up
  }, [step])

  if (without) return <NoLink why={without} />
  if (!booking) {
    return (
      <Page title="My booking" ready={query.isError} bar={<MyBar />}>
        {query.isError ? (
          <Problem query={query} first />
        ) : (
          <>
            <h1 className="sr-only">My booking</h1>
            <Loading />
          </>
        )}
      </Page>
    )
  }
  return (
    <Page key={step} title={TITLES[booking.state]} bar={<MyBar paying={booking.state === 'held'} />}>
      <Stale query={query} />
      <Step booking={booking} secret={secret} />
    </Page>
  )
}

const TITLES: Record<BookingState, string> = {
  held: 'Pay for your court',
  ran_out: 'Your hold ran out',
  to_check: "We're checking your payment",
  confirmed: 'Your court',
  rejected: 'We could not accept your payment',
  no_court: 'Your money is with us',
  refunded: 'We sent your money back',
}
/** A hold that runs out stays on the same page, so that a proof that is half typed is not lost. */
const stepOf = (state: BookingState) => (state === 'ran_out' ? 'held' : state)

function Step({ booking, secret }: { booking: PlayerBooking; secret: string }) {
  const rest = { booking, as: `Booking ${secret}` }
  switch (booking.state) {
    case 'held':
    case 'ran_out':
      return <Pay booking={booking} secret={secret} />
    case 'to_check':
      return <ToCheck {...rest} />
    case 'confirmed':
      return <Confirmed {...rest} />
    case 'rejected':
      return <Rejected {...rest} />
    case 'no_court':
      return <NoCourt {...rest} />
    case 'refunded':
      return <Refunded {...rest} />
  }
}

const MyBar = ({ paying }: { paying?: boolean }) => (
  <Bar>
    {paying ? (
      <Link to="/" className="bz-link">
        See other courts
      </Link>
    ) : (
      <Link to="/booking" className="bz-link" aria-current="page">
        My booking
      </Link>
    )}
  </Bar>
)

/** Title and sentence. Somebody else may have the replaced link, so nothing here says which address was corrected. */
const NO_LINK = {
  none: ['Open the link from our email', 'Your booking has a private link. We email it to you when your payment proof has arrived.'],
  unknown: ['We cannot find this booking', 'The link may be cut off or too old. Open the newest one from our email.'],
  replaced: ['This link was replaced', 'The new link is in the email to the corrected address. No email? Ask at the desk.'],
}

const NoLink = ({ why }: { why: keyof typeof NO_LINK }) => (
  <Page title="My booking" bar={<MyBar />}>
    <Message title={NO_LINK[why][0]} first>
      <p>
        {NO_LINK[why][1]} You cannot find it? Call us at <Phone />.
      </p>
      <Button look="main-on-paper" asChild>
        <Link to="/">See free courts</Link>
      </Button>
    </Message>
  </Page>
)
