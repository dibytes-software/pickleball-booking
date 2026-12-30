import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { Link, useNavigate, useSearchParams } from 'react-router'
import { z } from 'zod'
import type { Amounts, DayView, DiscountKind, HoldAnswer, HoldRequest, Moment, Quote, QuoteRequest } from '@/lib/api'
import { useNow } from '@/lib/clock'
import * as fields from '@/lib/fields'
import { clockHour, dayOf, dayWord, DISCOUNTS, endOf, hourOf, hoursLabel, peso } from '@/lib/format'
import { api } from '@/lib/http'
import { secretOf } from '@/lib/link'
import { bookingQuery, dayQuery } from '@/lib/queries'
import { useSend } from '@/lib/send'
import { courtsFor, isFree, MOST_HOURS } from '@/lib/slots'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Check, Field, useForm } from '@/ui/Field'
import { Page } from '@/ui/Page'
import { Ledger } from '@/ui/pieces'
import { Message, Warning } from '@/ui/states'
import { Bar } from './Layout'

const DETAILS = z.object({
  name: fields.personName,
  email: fields.email,
  mobile: fields.mobile,
  'discount.kind': z.enum(['senior', 'pwd', 'athlete', 'valor']).optional(),
  'discount.id_number': fields.discountId.optional(),
  'company.name': fields.companyName.optional(),
  'company.address': fields.companyAddress.optional(),
  'company.tin': fields.tin.optional(),
})
type Details = z.output<typeof DETAILS>
const NOT_BOTH = "A booking has a discount or a company's name, not both."

/** The hours in the address: ?from=<first hour>&hours=2. */
const hoursIn = (params: URLSearchParams): Moment[] => {
  const from = Date.parse(params.get('from') ?? '')
  const count = Number(params.get('hours'))
  if (Number.isNaN(from) || !(count >= 1 && count <= MOST_HOURS)) return []
  return Array.from({ length: count }, (_, more) => new Date(from + more * 3_600_000).toISOString().replace('.000Z', 'Z'))
}

export default function Book() {
  const [params] = useSearchParams()
  const hours = hoursIn(params)
  if (hours.length > 0) return <Form hours={hours} asked={Number(params.get('court')) || null} />
  return (
    <Page title="Pick an hour first" bar={<Bar />}>
      <Message title="Pick an hour first" first>
        <p>Choose a day, an hour and a court. Then you come back here with them.</p>
        <Button look="main-on-paper" asChild>
          <Link to="/">See free courts</Link>
        </Button>
      </Message>
    </Page>
  )
}

const request = (typed: Details, hours: Moment[], court_id: number | null): HoldRequest => ({
  court_id,
  hours,
  name: typed.name,
  email: typed.email,
  mobile: typed.mobile,
  discount: typed['discount.kind'] ? { kind: typed['discount.kind'], id_number: typed['discount.id_number'] ?? '' } : null,
  company:
    typed['company.tin'] === undefined
      ? null
      : { name: typed['company.name'] ?? '', address: typed['company.address'] ?? '', tin: typed['company.tin'] },
})

function Form({ hours, asked }: { hours: Moment[]; asked: number | null }) {
  const now = useNow(30_000)
  const navigate = useNavigate()
  const client = useQueryClient()
  const day = dayOf(hours[0])
  const [court, setCourt] = useState(asked)
  const [extra, setExtra] = useState<'discount' | 'company'>()
  const [kind, setKind] = useState<DiscountKind>('senior')
  const [faster, setFaster] = useState<DayView>()
  const form = useForm(DETAILS)
  const view = useQuery(dayQuery(day))
  const discount = extra === 'discount' ? kind : null
  const quote = useQuery({
    queryKey: ['quote', hours, discount],
    queryFn: () => api<Quote>('/api/quote', { method: 'POST', body: { hours, discount } satisfies QuoteRequest }),
    placeholderData: keepPreviousData,
  })
  const hold = useSend<HoldAnswer>({
    onSuccess: ({ link, booking }) => {
      const secret = secretOf(link)
      client.setQueryData(bookingQuery(secret).queryKey, booking)
      void navigate(`/booking#${secret}`, { replace: true })
    },
    onError: (error) => {
      form.mark(error.fields)
      if (error.code !== 'taken') return
      client.setQueryData(dayQuery(day).queryKey, error.data as DayView)
      setFaster(error.data as DayView)
    },
  })

  const name = court ? (view.data?.courts.find((one) => one.id === court)?.name ?? `Court ${court}`) : 'Any court'
  const span = hoursLabel(hours[0], endOf(hours))
  const amounts = quote.data?.amounts
  const submit = (wanted: number | null) => {
    const typed = form.read()
    if (typed) hold.mutate({ path: '/api/bookings', body: request(typed, hours, wanted) })
  }
  const take = (other: number) => {
    setFaster(undefined)
    setCourt(other)
    submit(other)
  }
  const problem = hold.error && hold.error.code !== 'taken' ? hold.error : quote.error

  return (
    <Page
      title={`Book ${name}, ${span}`}
      bar={
        <Bar>
          <Link to={`/?day=${day}`} className="bz-link">
            Cancel
          </Link>
        </Bar>
      }
    >
      <div className="grid gap-2">
        <h1 className="title">
          {name},<br />
          {span}
        </h1>
        <p role="status">
          {dayWord(hours[0], now)}
          {amounts && `, ${peso(amounts.total)}`}
          {amounts && amounts.total !== amounts.listed && ` instead of ${peso(amounts.listed)}`}
        </p>
      </div>
      <form
        ref={form.ref}
        noValidate
        className="bz-card bz-cream"
        onSubmit={(event) => {
          event.preventDefault()
          submit(court)
        }}
      >
        <Field label="Name" name="name" autoComplete="name" error={form.errors.name} />
        <Field label="Email" name="email" type="email" autoComplete="email" error={form.errors.email} hint="Your QR code and invoice go here." />
        <Field label="Mobile number" name="mobile" type="tel" autoComplete="tel" error={form.errors.mobile} />
        <Check off={extra === 'company' && NOT_BOTH} onChange={(event) => setExtra(event.target.checked ? 'discount' : undefined)}>
          Senior, PWD or athlete ID, 20% off
        </Check>
        {extra === 'discount' && <Discount kind={kind} onKind={setKind} errors={form.errors} amounts={amounts} />}
        <Check off={extra === 'discount' && NOT_BOTH} onChange={(event) => setExtra(event.target.checked ? 'company' : undefined)}>
          Invoice in a company's name
        </Check>
        {extra === 'company' && <Company errors={form.errors} />}
        <p className="small">
          We need your details to keep the court for you and to reach you. Email and mobile number are deleted 6 months after you play.{' '}
          <Link to="/about#privacy" className="bz-link">
            How we use your details
          </Link>
        </p>
        {problem && (
          <Warning>
            {problem.message}{' '}
            {problem.code === 'hours' && (
              <Link to={`/?day=${day}`} className="bz-link">
                See other times
              </Link>
            )}
          </Warning>
        )}
        <p className="small" data-slot="refund-rule">
          No refund or change if you cannot come. If we close the court, pick a new time or get your money back.
        </p>
        <Button type="submit" look="main-on-paper" wide busy={(hold.isPending || hold.isSuccess) && 'Holding your court'}>
          Hold my court for 15 minutes
        </Button>
      </form>
      {faster && <Faster view={faster} hours={hours} name={name} span={span} onTake={take} onClose={() => setFaster(undefined)} />}
    </Page>
  )
}

type Errors = Record<string, string>

function Discount({ kind, onKind, errors, amounts }: { kind: DiscountKind; onKind: (kind: DiscountKind) => void; errors: Errors; amounts?: Amounts }) {
  return (
    <fieldset className="grid gap-frame">
      <legend className="sr-only">Discount</legend>
      <Field as="select" label="Card" name="discount.kind" value={kind} onChange={(event) => onKind(event.target.value as DiscountKind)}>
        {Object.entries(DISCOUNTS).map(([value, text]) => (
          <option key={value} value={value}>
            {text}
          </option>
        ))}
      </Field>
      <Field
        label="ID number"
        name="discount.id_number"
        autoComplete="off"
        autoCapitalize="characters"
        error={errors['discount.id_number']}
        hint="The card has to be in your name. Show it at the door. Without it you pay the difference before you play."
      />
      {amounts && (
        <Ledger
          lines={[
            ['Price before VAT', peso(amounts.before_vat)],
            ['20% off', peso(amounts.discount)],
            ['VAT', Number(amounts.vat) ? peso(amounts.vat) : 'none'],
            ['You pay', peso(amounts.total)],
          ]}
        />
      )}
    </fieldset>
  )
}

const Company = ({ errors }: { errors: Errors }) => (
  <fieldset className="grid gap-frame">
    <legend className="sr-only">Company</legend>
    <Field label="Company name" name="company.name" autoComplete="organization" error={errors['company.name']} />
    <Field label="Company address" name="company.address" autoComplete="street-address" error={errors['company.address']} />
    <Field label="TIN" name="company.tin" inputMode="numeric" autoComplete="off" error={errors['company.tin']} />
  </fieldset>
)

/** Nothing was booked. Another court for the same hours first, then other times of that day. */
function Faster({ view, hours, name, span, onTake, onClose }: {
  view: DayView
  hours: Moment[]
  name: string
  span: string
  onTake: (court: number) => void
  onClose: () => void
}) {
  const [other] = courtsFor(view, hours)
  const free = view.hours.filter(isFree).slice(0, 4)
  const at = hours.length === 1 ? `at ${clockHour(hourOf(hours[0]))}` : `from ${span}`
  const times = free.map((hour) => clockHour(hourOf(hour.starts_at))).join(', ')
  return (
    <Dialog title="Someone was faster" onClose={onClose}>
      <p>
        {name} {at} is taken, {other ? `${other.name.replace(' ', '\u00a0')} is still free.` : 'and so is every other court.'}
        {!other && times && ` Still free that day: ${times}.`}
      </p>
      <div className="choice">
        {other && (
          <Button look="main-on-paper" onClick={() => onTake(other.id)}>
            Take {other.name}
          </Button>
        )}
        <Button look={other ? 'quiet' : 'main-on-paper'} asChild>
          <Link to={`/?day=${view.day}`}>Other times</Link>
        </Button>
      </div>
    </Dialog>
  )
}
