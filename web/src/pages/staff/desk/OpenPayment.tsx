import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Link } from 'react-router'
import { z } from 'zod'
import type { CorrectReferenceRequest, Id, PaymentLine, PaymentRecord } from '@/lib/api'
import * as fields from '@/lib/fields'
import { accountName, DISCOUNTS, METHODS, peso, time, whole } from '@/lib/format'
import { useSend } from '@/lib/send'
import { Button, CopyButton } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Field, useForm } from '@/ui/Field'
import { Ledger } from '@/ui/pieces'
import { Problem, Warning } from '@/ui/states'
import { Decide, type Said } from './Decide'
import { paymentQuery } from './queries'
import { plays, slotTime } from './words'

type Props = {
  id: Id
  /** Its line in the queue. Without one somebody else may have decided, so the payment is asked for again. */
  line: PaymentLine | undefined
  now: number
  off: boolean
  /** The clerk opened it, so the reading starts here. */
  focus: boolean
  onDecided: (record: PaymentRecord, said: Said) => void
  /** Leads on when the payment was decided somewhere else. */
  onNext: () => void
}

/** Everything about one payment side by side: what was sent, what should be there, and the two decisions. */
export function OpenPayment({ id, line, now, off, focus, onDecided, onNext }: Props) {
  const payment = useQuery({
    ...paymentQuery(id),
    refetchInterval: ({ state }) => (!line && state.data?.booking.state === 'to_check' ? 5000 : false),
  })
  const record = payment.data
  const booking = record?.booking ?? line
  if (!booking) return payment.isError ? <Problem query={payment} /> : <p role="status">Loading</p>
  const { name, slot, code } = booking
  const facts = [slot.court, slotTime(slot, now), plays(slot, now)].filter(Boolean).join(', ')
  return (
    <>
      {record?.has_picture && <Screenshot id={id} name={name} />}
      <div className="facts" aria-busy={payment.isPending}>
        <div className="line-up flex-wrap">
          <Name name={name} focus={focus} />
          <p>
            <Link to={`/staff/bookings/${code}`} className="bz-link">
              {code}
            </Link>
            , {facts}
          </p>
        </div>
        {!record && payment.isError && <Warning>{payment.error.message}</Warning>}
        {record && <Facts record={record} off={off} />}
        {record && (record.booking.state === 'to_check' ? <Decide record={record} off={off} onDecided={onDecided} /> : <Over record={record} onNext={onNext} />)}
      </div>
    </>
  )
}

function Name({ name, focus }: { name: string; focus: boolean }) {
  const ref = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    if (focus) ref.current?.focus()
  }, [focus])
  return (
    <h2 className="heading" ref={ref} tabIndex={-1}>
      {name}
    </h2>
  )
}

function Facts({ record, off }: { record: PaymentRecord; off: boolean }) {
  const [correcting, setCorrecting] = useState(false)
  const { account, discount, company, reference_number: number } = record
  const where = account ? `${accountName(account)}, ${whole(account.account_number)}` : METHODS[record.method]
  return (
    <>
      <Ledger
        lines={[
          [`Should be in ${where}`, peso(record.amount_due)],
          ...(number && !correcting
            ? ([
                [
                  'Reference they typed',
                  <>
                    <span className="reference">{number}</span>
                    <CopyButton value={number} what="reference number" />
                    <Button disabled={off} onClick={() => setCorrecting(true)}>
                      Correct
                    </Button>
                  </>,
                ],
              ] as [string, ReactNode][])
            : []),
        ]}
      />
      {correcting && <Correct id={record.id} number={number ?? ''} off={off} onClose={() => setCorrecting(false)} />}
      {discount && (
        <p className="small">
          {DISCOUNTS[discount.kind]}, ID {discount.id_number}: the discount is already taken off.
        </p>
      )}
      {company && (
        <p className="small">
          Invoice for {company.name}, TIN {company.tin}.
        </p>
      )}
    </>
  )
}

const NUMBER = z.object({ reference_number: fields.referenceNumber })

function Correct({ id, number, off, onClose }: { id: Id; number: string; off: boolean; onClose: () => void }) {
  const client = useQueryClient()
  const form = useForm(NUMBER)
  const send = useSend<PaymentRecord>({
    onSuccess: (record) => {
      client.setQueryData(paymentQuery(id).queryKey, record)
      onClose()
    },
    onError: (error) => {
      form.mark(error.fields)
      if (error.code === 'decided') client.setQueryData(paymentQuery(id).queryKey, error.data as PaymentRecord)
    },
  })
  useEffect(() => form.ref.current?.querySelector('input')?.focus(), [form.ref])
  return (
    <form
      ref={form.ref}
      noValidate
      className="correct"
      onSubmit={(event) => {
        event.preventDefault()
        const typed = form.read()
        if (typed) send.mutate({ path: `/api/staff/payments/${id}/reference`, body: typed satisfies CorrectReferenceRequest })
      }}
    >
      <Field label="Reference number on the screenshot" name="reference_number" defaultValue={number} autoComplete="off" error={form.errors.reference_number} />
      <Button type="submit" look="second" disabled={off} busy={send.isPending && 'Saving'}>
        Save number
      </Button>
      <Button onClick={onClose}>Cancel</Button>
      {send.error && !send.error.fields.reference_number && <Warning>{send.error.message}</Warning>}
    </form>
  )
}

/** Straight and without texture, as the player sent it. In the card it is as wide as fits and scrolls; a press shows it large. */
function Screenshot({ id, name }: { id: Id; name: string }) {
  const [large, setLarge] = useState(false)
  const [lost, setLost] = useState(false)
  const path = `/api/staff/payments/${id}/picture`
  if (lost) {
    return (
      <div className="grid content-start gap-frame">
        <p role="alert">The screenshot did not arrive.</p>
        <Button onClick={() => setLost(false)}>Load it again</Button>
      </div>
    )
  }
  return (
    <figure className="shot">
      <div className="frame">
        <button type="button" aria-label={`Enlarge the screenshot from ${name}`} onClick={() => setLarge(true)}>
          <img src={path} alt="" onError={() => setLost(true)} />
        </button>
      </div>
      <figcaption className="small">Press it to see it large.</figcaption>
      {large && (
        <Dialog title={`Screenshot from ${name}`} onClose={() => setLarge(false)} onSubmit={() => setLarge(false)}>
          {/* first, because the focus goes there, and the picture should begin at its top */}
          <Button type="submit" look="main-on-paper">
            Close
          </Button>
          <img className="shot-large" src={path} alt={`What ${name} sent as proof`} />
        </Dialog>
      )}
    </figure>
  )
}

/** Decided by somebody else, or its court is gone, while it lay open here. It stays until the clerk goes on. */
function Over({ record: { booking, decision }, onNext }: { record: PaymentRecord; onNext: () => void }) {
  return (
    <>
      <p className="warn" role="status">
        <b>{decision ? `Already ${decision.what} by ${decision.by}, ${time(decision.at)}.` : 'This booking has lost its court.'}</b>
        <br />
        {booking.state === 'no_court' ? (
          <Link to="/staff/to-settle" className="bz-link">
            Its money stands on To settle.
          </Link>
        ) : (
          'There is nothing left to do here.'
        )}
      </p>
      <Button look="main" onClick={onNext}>
        Show the next one
      </Button>
    </>
  )
}
