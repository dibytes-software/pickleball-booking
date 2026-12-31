import { useEffect, type ReactNode } from 'react'
import { Link, useLocation } from 'react-router'
import type { Venue } from '@/lib/api'
import { clockHour, peso, WEEKDAYS, whole } from '@/lib/format'
import { priceRanges } from '@/lib/slots'
import { Button } from '@/ui/Button'
import { Page } from '@/ui/Page'
import { Card, Ledger, Table } from '@/ui/pieces'
import { Bar, Phone, useVenue } from './Layout'

/** Everything about the business that has to be easy to find: who we are, prices, rules, complaints, certificate, privacy. */
export default function About() {
  const venue = useVenue()
  const { hash } = useLocation()
  useEffect(() => {
    const part = hash && document.getElementById(hash.slice(1))
    if (part) part.focus()
  }, [hash])
  return (
    <Page title="About us" bar={<Bar />}>
      <h1 className="title">About us</h1>
      <Contact venue={venue} />
      <div>
        <h2 className="heading">Prices</h2>
        <p>One court, one hour, VAT included.</p>
      </div>
      <Prices venue={venue} />
      <Button wide asChild>
        <Link to="/">See free courts</Link>
      </Button>
      <Card on="cream">
        <Rules />
        <Part id="complaints" title="How to complain">
          <p>{venue.how_to_complain}</p>
        </Part>
        <Certificate venue={venue} />
        <Privacy venue={venue} />
      </Card>
    </Page>
  )
}

const Mail = ({ to }: { to: string }) => (
  <a className="bz-link wrap-anywhere" href={`mailto:${to}`}>
    {to}
  </a>
)

/** Days in a row with the same hours are one line. */
const openingLines = (week: Venue['opening_hours']) =>
  [1, 2, 3, 4, 5, 6, 7]
    .reduce<{ days: number[]; hours: string }[]>((lines, weekday) => {
      const open = week.find((one) => one.weekday === weekday)
      const hours = open ? `${clockHour(open.opens)} to ${clockHour(open.closes)}` : 'Closed'
      const last = lines.at(-1)
      if (last?.hours !== hours) return [...lines, { days: [weekday], hours }]
      return [...lines.slice(0, -1), { hours, days: [...last.days, weekday] }]
    }, [])
    .map(({ days, hours }): [string, string] => {
      const [first, last] = [days[0], days[days.length - 1]].map((weekday) => WEEKDAYS[weekday % 7].slice(0, 3))
      return [first === last ? first : `${first} to ${last}`, hours]
    })

function Contact({ venue }: { venue: Venue }) {
  return (
    <Card>
      <h2 className="heading">{venue.trade_name}</h2>
      <p>
        {venue.registered_name}
        <br />
        {venue.public_address}
        <br />
        <Mail to={venue.email} />
      </p>
      {venue.opening_hours.length > 0 && (
        <div className="week">
          <Ledger lines={openingLines(venue.opening_hours)} />
        </div>
      )}
      <Button look="main" wide asChild>
        <a href={`tel:${venue.phone.replace(/\s/g, '')}`}>Call the venue, {whole(venue.phone)}</a>
      </Button>
    </Card>
  )
}

const Prices = ({ venue: { prices } }: { venue: Venue }) => (
  <Table caption="Prices">
    <thead>
      <tr>
        <th scope="col">When</th>
        <th scope="col" className="num">
          One hour
        </th>
      </tr>
    </thead>
    <tbody>
      {[
        ...priceRanges(prices.weekday).map((range) => ({ ...range, day: 'Monday to Friday' })),
        ...priceRanges(prices.weekend).map((range) => ({ ...range, day: 'Weekends and holidays' })),
      ].map(({ day, from, to, price }) => (
        <tr key={`${day} ${from}`}>
          <td>
            {day}
            <br />
            {clockHour(from)} to {clockHour(to)}
          </td>
          <td className="num">{peso(price)}</td>
        </tr>
      ))}
    </tbody>
  </Table>
)

const Part = ({ id, title, children }: { id: string; title: string; children: ReactNode }) => (
  <>
    <hr className="bz-rule" />
    <h2 className="heading" id={id} tabIndex={-1}>
      {title}
    </h2>
    {children}
  </>
)

const Rules = () => (
  <Part id="rules" title="Rules">
    <p>You can book 1 to 4 hours in a row, up to 30 days ahead, until the hour starts. We hold the court for 15 minutes while you pay.</p>
    <p>No refund or change if you cannot come. If we close the court, pick a new time or get your money back.</p>
    <p>
      Senior citizens, PWDs, national athletes and coaches, and Medal of Valor awardees get 20% off the whole court. Type the ID number when you
      book and show the card at the door. One discount for each booking.
    </p>
    <p>At the door, show your QR code or say your booking code.</p>
  </Part>
)

function Certificate({ venue: { certificate, trade_name } }: { venue: Venue }) {
  if (!certificate.picture_id && !certificate.number) return null
  const picture = `/api/pictures/${certificate.picture_id}`
  return (
    <Part id="certificate" title="BIR certificate of registration">
      {certificate.number && <p>Number {certificate.number}</p>}
      {certificate.picture_id && (
        <a href={picture} target="_blank" rel="noreferrer">
          <img className="certificate" src={picture} alt={`BIR certificate of registration of ${trade_name}. Opens large.`} loading="lazy" />
        </a>
      )}
    </Part>
  )
}

const Privacy = ({ venue }: { venue: Venue }) => (
  <Part id="privacy" title="How we use your details">
    <p>
      {venue.registered_name} is responsible for your details. We ask only for what a booking needs, we do not sell anything, and we do not track
      visitors.
    </p>
    <h3 className="label">What we ask for, and why</h3>
    <ul className="list">
      <li>Name, email and mobile number: to keep the court for you, to reach you and to write your invoice.</li>
      <li>Reference number and screenshot: to find your payment.</li>
      <li>Kind and number of a discount ID: the law gives the discount and tax rules ask us to record it.</li>
      <li>Company name, address and TIN: for an invoice in the company's name.</li>
    </ul>
    <h3 className="label">How long we keep it</h3>
    <ul className="list">
      <li>Email, mobile number, screenshot and private link: 6 months after the day you play, or after we could not accept a payment.</li>
      <li>A hold that nobody paid: 30 days.</li>
      <li>Invoices, payments, reference numbers, and names and ID numbers of discounts: 10 years, because of tax rules.</li>
      <li>The list of what our staff did: 10 years. If we corrected your name, the old and the new one stand in it.</li>
    </ul>
    <h3 className="label">Who sees it</h3>
    <p>Our staff. The companies that run this website, in Singapore, and send our emails handle it for us and for nobody else.</p>
    <h3 className="label">Your rights</h3>
    <p>
      You can ask to see, correct or delete your details: write to <Mail to={venue.email} /> or call <Phone />. We do it within 30 days. What tax
      rules make us keep stays until its time is over. You can also turn to the National Privacy Commission.
    </p>
  </Part>
)
