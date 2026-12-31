import { useQuery } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import { Link } from 'react-router'
import type { DocumentLine, PlayerBooking } from '@/lib/api'
import { useNow } from '@/lib/clock'
import { dayWord, hoursLabel, peso, shortDay, time, tied } from '@/lib/format'
import { Button } from '@/ui/Button'
import { Card, Envelope, Ledger, Letter } from '@/ui/pieces'
import { fileQuery, SaveButton } from '@/ui/SaveButton'
import { Message } from '@/ui/states'
import { Phone, useVenue } from '../Layout'

type Props = { booking: PlayerBooking; as: string }

export function ToCheck({ booking: { slot, amounts, proof } }: Props) {
  const now = useNow(30_000)
  return (
    <>
      <Envelope letter={slot.court}>
        <h1 className="heading">We're checking your payment</h1>
        <p>The court stays yours, and your QR code comes by email.</p>
      </Envelope>
      <Card>
        <Ledger
          lines={[
            [dayWord(slot.starts_at, now), hoursLabel(slot.starts_at, slot.ends_at)],
            ['You sent', peso(amounts.total)],
            ...(proof ? ([['Sent at', time(proof.sent_at)]] as [string, string][]) : []),
          ]}
        />
      </Card>
    </>
  )
}

export function Confirmed({ booking, as }: Props) {
  const { slot, code, documents, has_qr } = booking
  const venue = useVenue()
  const now = useNow(30_000)
  const directions = `https://www.google.com/maps/search/?api=1&query=${encodeURIComponent(venue.public_address)}`
  const invoice = documents.some((one) => one.kind === 'invoice')
  return (
    <div>
      <Letter>
        <h1 className="title">{slot.court} is yours</h1>
        <p className="imprint">
          {dayWord(slot.starts_at, now)}, {tied(hoursLabel(slot.starts_at, slot.ends_at))}
        </p>
        {has_qr && <DoorCode as={as} code={code} />}
        <p className="heading">{code}</p>
        <div className="pair self-stretch">
          {has_qr && (
            <SaveButton look="main-on-paper" path="/api/booking/qr.png" as={as} name={`${code}.png`}>
              Save to photos
            </SaveButton>
          )}
          <Button asChild>
            <a href={directions} target="_blank" rel="noreferrer">
              Directions
            </a>
          </Button>
        </div>
      </Letter>
      <Envelope>
        <p>{invoice ? 'Your invoice is in your email' : 'Your payment receipt is in your email. The paper invoice waits for you at the counter.'}</p>
        <Documents documents={documents} as={as} />
      </Envelope>
    </div>
  )
}

/** The picture needs the link, so it cannot simply stand in a src. */
function DoorCode({ as, code }: { as: string; code: string }) {
  const picture = useQuery(fileQuery('/api/booking/qr.png', as))
  const image = useRef<HTMLImageElement>(null)
  useEffect(() => {
    if (!picture.data || !image.current) return
    const url = URL.createObjectURL(picture.data)
    image.current.src = url
    return () => URL.revokeObjectURL(url)
  }, [picture.data])
  if (picture.isError) return <p className="small">The QR code did not load. Your booking code below works at the door too.</p>
  return <img ref={image} className="qr" width={232} height={232} alt={`QR code for the door, booking code ${code}`} />
}

const PAPERS = { invoice: 'invoice', credit_memo: 'credit memo', payment_receipt: 'payment receipt' }

function Documents({ documents, as }: { documents: DocumentLine[]; as: string }) {
  return documents.map(({ id, kind, number }) => {
    const name = `${PAPERS[kind]}${number === null ? '' : ` ${number}`}`
    return (
      <SaveButton key={id} path={`/api/booking/documents/${id}`} as={as} name={`${name.replaceAll(' ', '-')}.pdf`}>
        Save {name}
      </SaveButton>
    )
  })
}

export const Rejected = ({ booking: { reject_reason, slot, to_settle } }: Props) => (
  <Message title="We could not accept your payment" first>
    {reject_reason && <p>{reject_reason.replace(/([^.!?])$/, '$1.')}</p>}
    <p>
      {tied(slot.court)} on {shortDay(slot.day)} is free for everyone again.
      {to_settle && ` We have ${peso(to_settle)} of yours and will settle it with you.`} If you think this is wrong, call us at <Phone />.
    </p>
    <NewTime day={slot.day} />
  </Message>
)

/** Paid, but without a court: the venue closed it, somebody else was faster, or play had started. The same words fit a
 *  late proof and a rejection that was taken back too late. */
export const NoCourt = ({ booking: { slot, closed_by_venue, to_settle } }: Props) => {
  const { email } = useVenue()
  return (
    <Message title={closed_by_venue ? 'We closed this court' : 'We could not keep the court for you'} first>
      <p>
        {closed_by_venue
          ? `We had to close ${tied(slot.court)} on ${shortDay(slot.day)}, ${tied(hoursLabel(slot.starts_at, slot.ends_at))}.`
          : `${tied(slot.court)} on ${shortDay(slot.day)}, ${tied(hoursLabel(slot.starts_at, slot.ends_at))}, was taken meanwhile, or play had started.`}
        {to_settle && ` We have ${peso(to_settle)} of yours.`}
      </p>
      <p>
        Pick a new time or get your money back: call us at <Phone />, or write to{' '}
        <a className="bz-link" href={`mailto:${email}`}>
          {email}
        </a>
        .
      </p>
      <NewTime day={slot.day} text="See free courts" />
    </Message>
  )
}

export const Refunded = ({ booking: { slot, documents }, as }: Props) => (
  <Message title="We sent your money back" first>
    <p>
      For {tied(slot.court)} on {shortDay(slot.day)}, {tied(hoursLabel(slot.starts_at, slot.ends_at))}. The amount and the reference number are in our email.
      Something is missing? Call us at <Phone />.
    </p>
    <Documents documents={documents} as={as} />
    <NewTime day={slot.day} text="See free courts" />
  </Message>
)

const NewTime = ({ day, text = 'Pick a new time' }: { day: string; text?: string }) => (
  <Button look="main-on-paper" asChild>
    <Link to={`/?day=${day}`}>{text}</Link>
  </Button>
)
