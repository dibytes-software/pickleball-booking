import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/react-query'
import { encodeQR } from 'qr'
import { useState } from 'react'
import { Link } from 'react-router'
import { z } from 'zod'
import type { Day, DiscountKind, Method, Quote, StaffQuoteRequest, WalkInAnswer, WalkInRequest } from '@/lib/api'
import * as fields from '@/lib/fields'
import { dayOf, METHODS, peso } from '@/lib/format'
import { api } from '@/lib/http'
import { serverNow } from '@/lib/clock'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Panel } from '@/ui/Dialog'
import { Check, Field, useForm } from '@/ui/Field'
import { Ledger } from '@/ui/pieces'
import { Warning } from '@/ui/states'
import { EXTRAS, Extras, extrasOf } from '../../extras'
import { useTyped } from '../LeaveGuard'
import { PaidWith } from '../PaidWith'
import { Reused, type Used } from '../Reused'
import { useSlot } from './PickSlot'
import { slotTime } from './words'

const WALK_IN = z.object({
  name: fields.theirName,
  email: fields.maybe(fields.email),
  mobile: fields.maybe(fields.mobile),
  reference_number: fields.referenceNumber.optional(),
  reuse_reason: fields.reason.optional(),
  'paper.number': fields.paperNumber.optional(),
  'paper.date': fields.day.optional(),
  ...EXTRAS,
})

type Props = { day: Day; off: boolean; onClose: () => void }

/** Paid and confirmed on the spot, while the queue stays in view. */
export function WalkIn(props: Props) {
  const [done, setDone] = useState<WalkInAnswer>()
  return done ? <Done answer={done} onClose={props.onClose} /> : <Enter {...props} onDone={setDone} />
}

function Enter({ day, off, onClose, onDone }: Props & { onDone: (answer: WalkInAnswer) => void }) {
  const client = useQueryClient()
  const [paper, setPaper] = useState(false)
  const [method, setMethod] = useState<Method>('cash')
  const [used, setUsed] = useState<Used>([]) // for this number and this way of paying
  const [discount, setDiscount] = useState<DiscountKind | null>(null)
  const { fields: slotFields, slot } = useSlot({ start: day, paper })
  const form = useForm(WALK_IN)
  const typing = useTyped()
  const wish: StaffQuoteRequest = { hours: slot?.hours ?? [], discount, paper }
  const quote = useQuery({
    queryKey: ['staff-quote', wish],
    queryFn: () => api<Quote>('/api/staff/quote', { method: 'POST', body: wish }),
    enabled: slot !== undefined,
    placeholderData: keepPreviousData,
  })
  const amounts = slot && quote.data?.amounts
  const ready = amounts && !quote.isPlaceholderData
  const send = useSend<WalkInAnswer>({
    onSuccess: (answer) => {
      void client.invalidateQueries({ queryKey: ['desk'] })
      onDone(answer)
    },
    onError: (error) => {
      form.mark(error.fields)
      if (error.code === 'reason_needed') setUsed(error.data as Used)
      if (error.code === 'taken') void client.invalidateQueries({ queryKey: ['desk'] })
    },
  })
  const submit = () => {
    const typed = form.read()
    if (!typed || !slot || !ready) return
    const body: WalkInRequest = {
      court_id: slot.court.id,
      hours: slot.hours,
      name: typed.name,
      email: typed.email,
      mobile: typed.mobile,
      method,
      reference_number: typed.reference_number ?? null,
      ...extrasOf(typed),
      paper: paper ? { number: typed['paper.number'] ?? '', date: typed['paper.date'] ?? slot.day } : null,
      reuse_reason: typed.reuse_reason,
    }
    send.mutate({ path: '/api/staff/walk-ins', body })
  }
  const refused = send.error && send.error.code !== 'reason_needed' && Object.keys(send.error.fields).length === 0 && send.error
  const problem = refused || quote.error

  return (
    <Panel title="Add a walk-in" form={form.ref} onClose={onClose} onSubmit={submit} {...typing}>
      {/* first, because the cursor goes there */}
      <Field label="Name" name="name" autoComplete="off" error={form.errors.name} />
      {slotFields}
      <div className="area">
        <Field label="Email, if any" name="email" type="email" autoComplete="off" error={form.errors.email} />
        <Field label="Mobile, if any" name="mobile" type="tel" autoComplete="off" error={form.errors.mobile} />
      </div>
      <Extras
        discount={discount}
        onDiscount={setDiscount}
        errors={form.errors}
        amounts={amounts}
        total="With the discount"
        hint="Look at the card first: it has to be in this player's name."
      />
      <PaidWith
        method={method}
        onMethod={(next) => {
          setMethod(next)
          setUsed([])
        }}
        onNumber={() => setUsed([])}
        error={form.errors.reference_number}
      />
      <Reused used={used} error={form.errors.reuse_reason} asked />
      <Check onChange={(event) => setPaper(event.target.checked)}>It was sold on paper while the app was down</Check>
      {paper && (
        <div className="area">
          <Field label="Number on the paper invoice" name="paper.number" autoComplete="off" error={form.errors['paper.number']} />
          <Field label="Date on it" name="paper.date" type="date" defaultValue={day} max={dayOf(serverNow())} error={form.errors['paper.date']} />
        </div>
      )}
      {/* stays in view, because Enter in any field books what stands here */}
      <div className="foot bz-cream">
        {amounts && <Ledger lines={[[`To collect, ${METHODS[method]}`, peso(amounts.total)]]} />}
        {problem && <Warning>{problem.message}</Warning>}
        {off && <p className="small">No connection. Write the sale on paper and add it here later.</p>}
        <Button type="submit" look="main-on-paper" wide disabled={off || !slot} busy={send.isPending ? 'Booking' : slot && !ready && !quote.error && 'Asking for the price'}>
          {slot && amounts ? `${peso(amounts.total)} is paid, book ${slot.label}` : 'Book'}
        </Button>
      </div>
      <Button wide onClick={onClose}>
        Cancel
      </Button>
    </Panel>
  )
}

function Done({ answer: { link, booking: { booking, email, paper_needed } }, onClose }: { answer: WalkInAnswer; onClose: () => void }) {
  return (
    <Panel title={`${booking.name} is booked`} onClose={onClose} onSubmit={onClose}>
      <p role="status">
        {booking.slot.court}, {slotTime(booking.slot, serverNow())}, {peso(booking.total)} paid.
        {email && ' The email with the QR code goes out now.'}
      </p>
      {!email && (
        <>
          <Scan text={link} />
          <p>
            {booking.name} can scan this with a phone. It opens the booking with the QR code for the door. Without a phone the booking code is enough:{' '}
            <b>{booking.code}</b>
          </p>
        </>
      )}
      {paper_needed && <p>Write a paper invoice, then type its number into the booking.</p>}
      <Button type="submit" look="main-on-paper" wide>
        Done
      </Button>
      <Button asChild wide>
        <Link to={`/staff/bookings/${booking.code}`}>Open the booking</Link>
      </Button>
    </Panel>
  )
}

/** Drawn here, because the private link should not travel to anybody else to become a picture. */
function Scan({ text }: { text: string }) {
  const rows = encodeQR(text, 'raw', { ecc: 'medium', border: 1 })
  const dark = rows.flatMap((row, y) => row.flatMap((on, x) => (on ? [`M${x} ${y}h1v1h-1z`] : [])))
  return (
    <svg className="qr mx-auto" role="img" aria-label="QR code of the booking's private link" viewBox={`0 0 ${rows.length} ${rows.length}`} shapeRendering="crispEdges">
      <path d={dark.join('')} fill="currentColor" />
    </svg>
  )
}
