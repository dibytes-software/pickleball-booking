import { useState } from 'react'
import { z } from 'zod'
import type { BookingRecord, ContactRequest, CorrectInvoiceRequest, PaperNumberRequest, ReverseRequest } from '@/lib/api'
import { useNow } from '@/lib/clock'
import * as fields from '@/lib/fields'
import { dayOf } from '@/lib/format'
import { Check, Field } from '@/ui/Field'
import { COMPANY, CompanyFields, companyOf } from '../../extras'
import { Act, type ActProps } from './Act'

const CONTACT = z.object({ name: fields.theirName, email: fields.maybe(fields.email), mobile: fields.maybe(fields.mobile) })

/** What an address that changed means for the player's link. */
const aboutLink = ({ email: was, emails }: BookingRecord, is: string | null) => {
  if (was?.toLowerCase() === is?.toLowerCase()) return ''
  // before the first email only the player has the link, and keeps it
  if (!is) return emails.length === 0 ? '' : ' The old link and QR code stop working. At the door, find the booking by its code.'
  return ' A new private link goes to the new address, and the old link and QR code stop working. If another email went to a wrong address, send it again.'
}

export function Contact({ record, ...rest }: ActProps) {
  const { code, name } = record.booking
  return (
    <Act
      {...rest}
      title="Correct the contact details"
      schema={CONTACT}
      request={(typed) => ({ path: `/api/staff/bookings/${code}/contact`, body: typed satisfies ContactRequest })}
      said={(answer) => `The contact details are corrected.${answer ? aboutLink(record, answer.email) : ''}`}
      button="Save the details"
      busy="Saving"
    >
      {(errors) => (
        <>
          <Field label="Name" name="name" autoComplete="off" defaultValue={name} error={errors.name} />
          <Field label="Email, if any" name="email" type="email" autoComplete="off" defaultValue={record.email ?? ''} error={errors.email} />
          <Field label="Mobile, if any" name="mobile" type="tel" autoComplete="off" defaultValue={record.mobile ?? ''} error={errors.mobile} />
          {record.documents.length > 0 && <p className="small">Papers that went out keep the old name.</p>}
        </>
      )}
    </Act>
  )
}

const PAPER = z.object({ number: fields.paperNumber, date: fields.day })

export function PaperNumber({ record, ...rest }: ActProps) {
  const today = dayOf(useNow(60_000))
  return (
    <Act
      {...rest}
      title="Number of the paper invoice"
      schema={PAPER}
      request={(typed) => ({ path: `/api/staff/bookings/${record.booking.code}/paper-number`, body: typed satisfies PaperNumberRequest })}
      said={(answer) => `Paper invoice ${answer?.paper_number ?? ''} belongs to this booking now.`}
      button="Save the number"
      busy="Saving"
    >
      {(errors) => (
        <>
          <Field label="Number on the paper invoice" name="number" autoComplete="off" error={errors.number} />
          <Field label="Date on it" name="date" type="date" defaultValue={today} max={today} error={errors.date} />
        </>
      )}
    </Act>
  )
}

const REVERSE = z.object({ reason: fields.reason })

export function Reverse({ record, ...rest }: ActProps) {
  const { code, name } = record.booking
  const invoiced = record.documents.some(({ kind }) => kind === 'invoice')
  return (
    <Act
      {...rest}
      title="Reverse the approval"
      schema={REVERSE}
      request={(typed) => ({ path: `/api/staff/bookings/${code}/reverse`, body: typed satisfies ReverseRequest })}
      said={() => 'The approval is reversed. The payment waits at the desk again.'}
      button="Reverse the approval"
      busy="Reversing"
    >
      {(errors) => (
        <>
          <p>What happens:</p>
          <ul className="grid list-disc gap-2 pl-3">
            <li>The payment goes back to the desk to be checked. The court stays taken.</li>
            <li>The QR code stops working.</li>
            {invoiced && <li>A credit memo cancels the invoice for good.</li>}
            <li>{record.email ? `${name} is told by email.` : 'There is no email address, so tell the player.'}</li>
          </ul>
          <Field label="Reason" name="reason" autoComplete="off" error={errors.reason} />
        </>
      )}
    </Act>
  )
}

const INVOICE = z.object({ name: fields.theirName, reason: fields.reason, ...COMPANY })

export function CorrectInvoice({ record, ...rest }: ActProps) {
  const [company, setCompany] = useState(record.company !== null)
  const { code, name } = record.booking
  return (
    <Act
      {...rest}
      title="Correct the invoice"
      schema={INVOICE}
      request={(typed) => ({
        path: `/api/staff/bookings/${code}/correct-invoice`,
        body: { name: typed.name, company: companyOf(typed), reason: typed.reason } satisfies CorrectInvoiceRequest,
      })}
      said={() => 'A credit memo cancels the old invoice, and a new one is made.'}
      button="Make a new invoice"
      busy="Making the invoice"
    >
      {(errors) => (
        <>
          <p>
            An invoice is never changed. A credit memo cancels it and a new one with its own number is made. This cannot be undone.
            {record.email && ' The new one goes out by email.'}
          </p>
          <Field label="Name" name="name" autoComplete="off" defaultValue={name} error={errors.name} />
          <Check
            checked={company}
            off={record.discount !== null && "A booking has a discount or a company's name, not both."}
            onChange={(event) => setCompany(event.target.checked)}
          >
            Invoice in a company's name
          </Check>
          {company && <CompanyFields errors={errors} company={record.company} />}
          <Field label="Reason" name="reason" autoComplete="off" error={errors.reason} />
        </>
      )}
    </Act>
  )
}
