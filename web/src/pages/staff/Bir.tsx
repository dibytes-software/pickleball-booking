import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from 'react-router'
import { z } from 'zod'
import type { Bir, BirRequest } from '@/lib/api'
import { serverNow } from '@/lib/clock'
import { dayOf, dayWithYear, time } from '@/lib/format'
import { api } from '@/lib/http'
import { Button } from '@/ui/Button'
import { Check, Field } from '@/ui/Field'
import { Card, Mark } from '@/ui/pieces'
import { Loading, Problem } from '@/ui/states'
import { ChangeForm } from './ChangeForm'
import { LeaveGuard } from './LeaveGuard'
import { OwnerPage } from './OwnerPage'

const birQuery = queryOptions({ queryKey: ['bir'], queryFn: () => api<Bir>('/api/staff/bir') })

/** The two approvals of the BIR, the number range, and the one step from payment receipts to emailed invoices. */
export default function BirPage() {
  return (
    <OwnerPage title="BIR papers and numbers">
      <h1 className="heading">BIR papers and numbers</h1>
      <Content />
    </OwnerPage>
  )
}

function Content() {
  const bir = useQuery(birQuery)
  if (bir.isPending) return <Loading on="cream" />
  if (!bir.data) return <Problem query={bir} />
  return (
    <LeaveGuard>
      <div className="money">
        <Numbers bir={bir.data} />
        <div className="grid content-start gap-frame">
          {bir.data.invoices_since ? <Started bir={bir.data} since={bir.data.invoices_since} /> : <Start bir={bir.data} />}
          <Papers />
        </div>
      </div>
    </LeaveGuard>
  )
}

const sixDigits = (number: number) => String(number).padStart(6, '0')
const orNull = (typed: string) => typed.trim() || null
const approval = z
  .string()
  .transform(orNull)
  .refine((number) => !number || (number.length >= 3 && number.length <= 60), 'Type the number as it stands on the paper, 3 to 60 characters.')
const day = z
  .string()
  .transform(orNull)
  .refine((date) => !date || date <= dayOf(serverNow()), 'This day has not come yet.')
const place = z
  .string()
  .trim()
  .regex(/^\d{1,9}$/, 'Type a number with up to 9 digits.')
  .transform(Number)
const NUMBERS = z.object({ certificate_number: approval, certificate_date: day, permit_number: approval, permit_date: day, range_from: place, range_to: place })

function useBirSaved() {
  const client = useQueryClient()
  return (bir: Bir) => {
    client.setQueryData(birQuery.queryKey, bir)
    void client.invalidateQueries({ queryKey: ['venue'] }) // the certificate's number stands on the page about the venue
  }
}

function Numbers({ bir }: { bir: Bir }) {
  const saved = useBirSaved()
  const today = dayOf(serverNow())
  return (
    <Card on="cream">
      <h2 className="heading">Numbers from the BIR</h2>
      <p>From the acknowledgement certificate and the permit to use. You can save them one by one, as the papers arrive.</p>
      <ChangeForm<typeof NUMBERS, Bir>
        schema={NUMBERS}
        request={(typed) => ({ path: '/api/staff/bir', method: 'PUT', body: { ...typed, confirm: false } satisfies BirRequest })}
        onSaved={saved}
        save="Save numbers"
        quiet={!bir.invoices_since && isReady(bir)}
      >
        {(errors) => (
          <>
            <div className="two">
              <Field label="Certificate number" name="certificate_number" autoComplete="off" defaultValue={bir.certificate_number ?? ''} error={errors.certificate_number} />
              <Field label="Certificate date" name="certificate_date" type="date" max={today} defaultValue={bir.certificate_date ?? ''} error={errors.certificate_date} />
              <Field label="Permit number" name="permit_number" autoComplete="off" defaultValue={bir.permit_number ?? ''} error={errors.permit_number} />
              <Field label="Permit date" name="permit_date" type="date" max={today} defaultValue={bir.permit_date ?? ''} error={errors.permit_date} />
              <Field label="First invoice number" name="range_from" inputMode="numeric" autoComplete="off" defaultValue={sixDigits(bir.range_from)} error={errors.range_from} />
              <Field label="Last invoice number" name="range_to" inputMode="numeric" autoComplete="off" defaultValue={sixDigits(bir.range_to)} error={errors.range_to} />
            </div>
            <p className="small">The range is the one that the BIR approved. Used so far: {used('invoice', bir.last_invoice)}, {used('credit memo', bir.last_credit_memo)}.</p>
          </>
        )}
      </ChangeForm>
    </Card>
  )
}
const used = (what: string, last: number) => (last === 0 ? `no ${what}` : `${what} ${sixDigits(last)}`)

const approvalText = (number: string | null, date: string | null) => (number && date ? `${number}, ${dayWithYear(date)}` : null)
const isReady = (bir: Bir) => !!(bir.certificate_number && bir.certificate_date && bir.permit_number && bir.permit_date)

/** No ledger, because the BIR's own numbers can have 60 characters. */
const Saved = ({ bir }: { bir: Bir }) => {
  const lines = [
    ['Acknowledgement certificate', approvalText(bir.certificate_number, bir.certificate_date)],
    ['Permit to use', approvalText(bir.permit_number, bir.permit_date)],
    ['Invoice numbers', `${sixDigits(bir.range_from)} to ${sixDigits(bir.range_to)}`],
  ]
  return (
    <dl className="grid gap-2">
      {lines.map(([name, value]) => (
        <div key={name}>
          <dt className="small">{name}</dt>
          <dd className="wrap-anywhere">{value ?? <Mark>Missing</Mark>}</dd>
        </div>
      ))}
    </dl>
  )
}

const YES = z.object({ yes: z.literal('on', 'Tick the box when the numbers above are right.') })

function Start({ bir }: { bir: Bir }) {
  const saved = useBirSaved()
  const ready = isReady(bir)
  return (
    <Card on="cream">
      <h2 className="heading">Before the first emailed invoice</h2>
      <p>Until you start, each approval sends a payment receipt, and the counter writes a paper invoice. From the start on, each approval sends a BIR invoice with the next number.</p>
      <Saved bir={bir} />
      {ready ? (
        <ChangeForm<typeof YES, Bir>
          schema={YES}
          request={() => {
            const { certificate_number, certificate_date, permit_number, permit_date, range_from, range_to } = bir
            return { path: '/api/staff/bir', method: 'PUT', body: { certificate_number, certificate_date, permit_number, permit_date, range_from, range_to, confirm: true } satisfies BirRequest }
          }}
          onSaved={saved}
          save="Start emailed invoices"
          busy="Starting"
        >
          {(errors) => (
            <div className="grid gap-2">
              <p className="warn">This cannot be taken back.</p>
              <Check name="yes" aria-invalid={errors.yes ? true : undefined} aria-describedby={errors.yes && 'yes-error'}>
                Yes, the BIR has approved, and these numbers are right
              </Check>
              {errors.yes && (
                <p className="small wrong" id="yes-error">
                  {errors.yes}
                </p>
              )}
            </div>
          )}
        </ChangeForm>
      ) : (
        <p>File the samples below with the BIR. When both papers are here, save their numbers and dates. Then you can start.</p>
      )}
    </Card>
  )
}

const Started = ({ bir, since }: { bir: Bir; since: string }) => (
  <Card on="cream">
    <h2 className="heading">Emailed invoices are on</h2>
    <p>
      Since {dayWithYear(dayOf(since))}, {time(since)}, each approval sends a BIR invoice.
    </p>
    <Saved bir={bir} />
    <p className="small">When the numbers run out, save the next range that the BIR approved.</p>
  </Card>
)

const SAMPLES = [
  { file: 'invoice', name: 'Invoice' },
  { file: 'credit-memo', name: 'Credit memo' },
  { file: 'payment-receipt', name: 'Payment receipt' },
]

const Papers = () => (
  <Card on="cream">
    <h2 className="heading">Papers for the filing</h2>
    <p>Each sample is marked SAMPLE and uses no real number. It opens in a new tab, where you can print it.</p>
    <ul className="lines">
      {SAMPLES.map(({ file, name }) => (
        <li key={file} className="line-up">
          {name}
          <Button asChild>
            <a href={`/api/staff/bir/samples/${file}.pdf`} target="_blank" rel="noreferrer" aria-label={`Open the sample: ${name}, in a new tab`}>
              Open the sample
            </a>
          </Button>
        </li>
      ))}
      <li className="line-up">
        Activity log
        <Link className="bz-link tap" to="/staff/log">
          Open the log
        </Link>
      </li>
      <li className="line-up">
        <span className="min-w-0">
          Sales list
          <span className="block small">On that page: Printable sales list, for the days you choose</span>
        </span>
        <Link className="bz-link tap" to="/staff/money">
          Lists under Money
        </Link>
      </li>
    </ul>
  </Card>
)
