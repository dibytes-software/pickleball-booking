import { useState } from 'react'
import { z } from 'zod'
import type { Method, RefundRequest, SettleLine } from '@/lib/api'
import { useNow } from '@/lib/clock'
import * as fields from '@/lib/fields'
import { dayOf, peso } from '@/lib/format'
import { Field } from '@/ui/Field'
import { PaidWith } from '../PaidWith'
import { Act, type ActProps } from './Act'

const REFUND = z.object({
  amount: fields.amount,
  reference_number: fields.referenceNumber.optional(),
  refunded_on: fields.day,
  reason: fields.reason,
})

/** The money went back by hand; this writes it down. `entry` is the line of To settle that it settles. */
export function Refund({ record, entry, ...rest }: ActProps & { entry?: SettleLine }) {
  const { code, name, state } = record.booking
  const today = dayOf(useNow(60_000))
  const open = entry ?? record.to_settle.find(({ closed }) => !closed)
  const [method, setMethod] = useState<Method>(open?.method ?? record.payments[0]?.method ?? 'gcash')
  const [amount, setAmount] = useState<string>()
  const invoiced = record.documents.some(({ kind }) => kind === 'invoice') && open?.why !== 'extra_amount'
  return (
    <Act
      {...rest}
      title={`Money back to ${name}`}
      schema={REFUND}
      request={(typed) => {
        setAmount(typed.amount)
        const body: RefundRequest = { ...typed, to_settle_id: entry?.id ?? null, method, reference_number: typed.reference_number ?? null }
        return { path: `/api/staff/bookings/${code}/refund`, body }
      }}
      said={() => `The refund${amount ? ` of ${peso(amount)}` : ''} to ${name} is recorded.`}
      button="The money is sent, record it"
      busy="Recording"
    >
      {(errors) => (
        <>
          <p>Send the money first. This writes it down and cannot be undone.</p>
          <Field label="Amount sent back" name="amount" inputMode="decimal" autoComplete="off" defaultValue={open?.amount} error={errors.amount} />
          <PaidWith label="Sent with" method={method} onMethod={setMethod} error={errors.reference_number} />
          <Field label="Sent on" name="refunded_on" type="date" defaultValue={today} max={today} error={errors.refunded_on} />
          <Field label="Reason" name="reason" autoComplete="off" error={errors.reason} />
          <p className="small">
            {record.email ? `${name} gets an email about it.` : 'There is no email address, so tell the player.'}
            {invoiced && ' A credit memo lowers the invoice.'}
            {state === 'confirmed' && !open && ' The booking keeps its court.'}
          </p>
        </>
      )}
    </Act>
  )
}
