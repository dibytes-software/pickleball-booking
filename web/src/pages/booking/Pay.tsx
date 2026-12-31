import { useQueryClient } from '@tanstack/react-query'
import { useState, type ReactNode } from 'react'
import { Link } from 'react-router'
import { z } from 'zod'
import type { PaymentAccount, PlayerBooking } from '@/lib/api'
import { useNow } from '@/lib/clock'
import * as fields from '@/lib/fields'
import { accountName, dayWord, hoursLabel, minutesLeft, peso, tied, whole } from '@/lib/format'
import { bookingQuery } from '@/lib/queries'
import { useSend } from '@/lib/send'
import { Button, CopyButton } from '@/ui/Button'
import { Choice } from '@/ui/Choice'
import { Field, FileField, useForm } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { SaveButton } from '@/ui/SaveButton'
import { Warning } from '@/ui/states'
import { Phone } from '../Layout'

const PROOF = z.object({ reference_number: fields.referenceNumber, picture: fields.picture })
const MINUTE = 60_000

/** The hold with its countdown, and the same page after it ran out: what was typed into the proof stays there. */
export function Pay({ booking, secret }: { booking: PlayerBooking; secret: string }) {
  const now = useNow()
  const [id, setId] = useState(booking.accounts[0]?.id)
  const account = booking.accounts.find((one) => one.id === id) ?? booking.accounts[0]
  const left = booking.hold_ends_at ? Date.parse(booking.hold_ends_at) - now : 0
  const over = booking.state === 'ran_out' || left <= 0
  const choice = (
    <Choice
      name="account"
      label="Way to pay"
      value={account?.id}
      onChange={setId}
      options={booking.accounts.map((one) => ({ value: one.id, text: accountName(one) }))}
    />
  )
  return (
    <>
      {over ? <RanOut booking={booking} now={now} /> : <Countdown booking={booking} left={left} now={now} />}
      {!over && account && (
        <Card>
          <Figure label="Send exactly" figure={peso(booking.amounts.total)} copy={booking.amounts.total} what="amount" />
          {choice}
          <Figure
            label={`${accountName(account)} number`}
            figure={whole(account.account_number)}
            copy={account.account_number.replace(/[\s-]/g, '')}
            what={`${accountName(account)} number`}
            note={`in the name of ${account.account_name}`}
          />
          {account.qr_picture_id && (
            <SaveButton key={account.id} path={`/api/pictures/${account.qr_picture_id}`} name={`${accountName(account)}-qr.jpg`}>
              Save the {accountName(account)} QR code
            </SaveButton>
          )}
          <p className="small">Keep this page open until you have sent your proof.</p>
        </Card>
      )}
      {booking.takes_proof && account && <Proof key="proof" account={account} secret={secret} late={over && choice} />}
      {!over && <p className="small">If you do not pay, the court is free for everyone again when the time is over.</p>}
    </>
  )
}

/** The seconds are not read out. A screen reader hears it at five minutes and at one minute. */
function Countdown({ booking: { slot }, left, now }: { booking: PlayerBooking; left: number; now: number }) {
  const said = left <= MINUTE ? '1 minute left to pay.' : left <= 5 * MINUTE ? '5 minutes left to pay.' : ''
  return (
    <div>
      <h1 className="clock">
        <span className="title" role="timer">
          {minutesLeft(left)}
        </span>
        <span>
          left to pay for {tied(slot.court)}, {dayWord(slot.starts_at, now).replace(/^To/, 'to')}, {hoursLabel(slot.starts_at, slot.ends_at)}
        </span>
      </h1>
      <p role="status" className="sr-only">
        {said}
      </p>
    </div>
  )
}

function RanOut({ booking: { slot, closed_by_venue, takes_proof }, now }: { booking: PlayerBooking; now: number }) {
  const what = `${tied(slot.court)}, ${dayWord(slot.starts_at, now).replace(/^To/, 'to')}, ${hoursLabel(slot.starts_at, slot.ends_at)}`
  return (
    <Card>
      <h1 className="heading">{closed_by_venue ? 'We closed this court' : 'Your 15 minutes are over'}</h1>
      <p role="status">
        {closed_by_venue ? `We had to close ${what}.` : `${what}, is free for everyone again.`}
      </p>
      <Button look="main" wide asChild>
        <Link to={`/?day=${slot.day}`}>Pick a new time</Link>
      </Button>
      <p>
        Paid already?{' '}
        {takes_proof
          ? 'Send your proof below. If the hours are still free, they are yours again. If not, you get a new time or your money back.'
          : 'You get a new time or your money back.'}{' '}
        Our number is <Phone />.
      </p>
    </Card>
  )
}

const Figure = ({ label, figure, copy, what, note }: { label: string; figure: string; copy: string; what: string; note?: string }) => (
  <div className="copy">
    <div>
      <span className="label">{label}</span>
      <b className="figure">{figure}</b>
      {note && <span className="small">{note}</span>}
    </div>
    <CopyButton key={copy} value={copy} what={what} />
  </div>
)

function Proof({ account, secret, late }: { account: PaymentAccount; secret: string; late: ReactNode }) {
  const client = useQueryClient()
  const form = useForm(PROOF)
  const { queryKey } = bookingQuery(secret)
  const send = useSend<PlayerBooking>({
    onSuccess: async (booking) => {
      await client.cancelQueries({ queryKey }) // an answer from before the proof must not come after it
      client.setQueryData(queryKey, booking)
    },
    onError: (error) => {
      form.mark(error.fields)
      if (error.code === 'already_sent') void client.invalidateQueries({ queryKey })
    },
  })
  const submit = () => {
    const typed = form.read()
    if (!typed) return
    const body = new FormData()
    body.set('method', account.method)
    body.set('reference_number', typed.reference_number)
    body.set('picture', typed.picture)
    send.mutate({ path: '/api/booking/proof', body, as: `Booking ${secret}` })
  }
  return (
    <form
      ref={form.ref}
      noValidate
      className="bz-card bz-cream"
      aria-label="Proof of your payment"
      onSubmit={(event) => {
        event.preventDefault()
        submit()
      }}
    >
      {late}
      <FileField preview label="Add your screenshot" name="picture" error={form.errors.picture} />
      <Field
        label="Reference number"
        name="reference_number"
        autoComplete="off"
        autoCapitalize="characters"
        error={form.errors.reference_number}
        hint="It stands on your screenshot, for example 5021 334 771209."
      />
      {send.error && !send.isPending && Object.keys(send.error.fields).length === 0 && <Warning>{send.error.message}</Warning>}
      <Button type="submit" look={late ? 'quiet' : 'main-on-paper'} wide busy={send.isPending && 'Sending your proof'}>
        Send proof
      </Button>
    </form>
  )
}
