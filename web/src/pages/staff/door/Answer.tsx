import { useEffect, useRef, useState } from 'react'
import { Link } from 'react-router'
import { z } from 'zod'
import type { BookingLine, BookingRecord, DoorAnswer, Method, NoCardRequest } from '@/lib/api'
import * as fields from '@/lib/fields'
import { DISCOUNTS, hoursLabel, peso } from '@/lib/format'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Field, useForm } from '@/ui/Field'
import { Card, Ledger, Letter } from '@/ui/pieces'
import { Warning } from '@/ui/states'
import { PaidWith } from '../PaidWith'
import { Reused, type Used } from '../Reused'

/** What to do about a no. The reason itself comes from the server. */
const NEXT: Partial<Record<DoorAnswer['answer'], string>> = {
  not_found: 'Read the code again, or look for the name under Bookings.',
  replaced: 'The booking has a new time or a corrected email address. The right code is in the latest email. Without one, type the booking code.',
  not_approved: 'Its payment is not approved. Look at the desk whether it still waits there.',
}

const Open = ({ booking }: { booking: BookingLine }) => (
  <Link to={`/staff/bookings/${booking.code}`} className="bz-link">
    Open the booking
  </Link>
)

/** Yes is a letter with a gold edge, no is a card with a heavy border, and both say it in words: nobody needs to tell
 *  colours apart. */
export function Answer({ said, code, onDone, onSeen, onClose }: {
  said: DoorAnswer
  code: string
  onDone: (said: DoorAnswer) => void
  /** The card is right: the same code once more, with that word. */
  onSeen: () => void
  onClose: () => void
}) {
  const { answer, sentence, booking } = said
  if (answer === 'card' && booking && said.card) return <LookAtTheCard booking={booking} card={said.card} onSeen={onSeen} onDone={onDone} onClose={onClose} />
  if (answer === 'in') {
    return (
      <Letter>
        <h2 className="title">Checked in</h2>
        <p className="heading">{sentence}</p>
        {booking && <Undo booking={booking} onClose={onClose} />}
      </Letter>
    )
  }
  return (
    <Card on="cream">
      <div className="warn grid gap-2">
        <h2 className="title">{answer === 'already_in' ? 'Already checked in' : 'Not checked in'}</h2>
        <p className="heading">{sentence}</p>
        {NEXT[answer] && <p>{NEXT[answer]}</p>}
        <p>
          {booking ? (
            <>
              {booking.name}, {booking.slot.court}. <Open booking={booking} />
            </>
          ) : (
            <Link to="/staff/bookings" state={{ q: code.length < 12 ? code : '' }} className="bz-link">
              Look under Bookings
            </Link>
          )}
        </p>
      </div>
    </Card>
  )
}

function Undo({ booking, onClose }: { booking: BookingLine; onClose: () => void }) {
  const undo = useSend<BookingRecord>({ onSuccess: onClose })
  return (
    <>
      <Button busy={undo.isPending && 'Undoing'} onClick={() => undo.mutate({ path: `/api/staff/bookings/${booking.code}/undo-check-in` })}>
        Undo the check-in
      </Button>
      {undo.error && <Warning>{undo.error.message}</Warning>}
      <p>
        <Open booking={booking} />
      </p>
    </>
  )
}

const NO_CARD = z.object({
  reference_number: fields.referenceNumber.optional(),
  reuse_reason: fields.reason.optional(),
  paper_number: fields.paperNumber.optional(),
})

/** A legal discount counts only with its card. Without it the player pays the difference and is checked in with that. */
function LookAtTheCard({ booking, card, onSeen, onDone, onClose }: {
  booking: BookingLine
  card: NonNullable<DoorAnswer['card']>
  onSeen: () => void
  onDone: (said: DoorAnswer) => void
  onClose: () => void
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  const [missing, setMissing] = useState(false)
  const [method, setMethod] = useState<Method>('cash')
  const [used, setUsed] = useState<Used>([]) // for this number and this way of paying
  const form = useForm(NO_CARD)
  const pay = useSend<BookingRecord>({
    onSuccess: ({ booking: paid }) => {
      const { slot, name } = paid
      const sentence = `${slot.court}, ${hoursLabel(slot.starts_at, slot.ends_at)}, ${name}, paid`
      onDone({ answer: 'in', sentence, booking: paid, card: null })
    },
    onError: (error) => {
      form.mark(error.fields)
      if (error.code === 'reason_needed') setUsed(error.data as Used)
    },
  })
  // everything else is said at its field
  const refused = pay.error && pay.error.code !== 'reason_needed' && !Object.keys(NO_CARD.shape).some((field) => pay.error.fields[field])
  useEffect(() => heading.current?.focus(), [missing])
  return (
    <form
      ref={form.ref}
      noValidate
      className="bz-card bz-cream"
      onSubmit={(event) => {
        event.preventDefault()
        if (!missing) return onSeen()
        const typed = form.read()
        const body: NoCardRequest | null = typed && { method, reference_number: typed.reference_number ?? null, reuse_reason: typed.reuse_reason, paper_number: typed.paper_number }
        if (body) pay.mutate({ path: `/api/staff/bookings/${booking.code}/no-card`, body })
      }}
    >
      <h2 className="heading" ref={heading} tabIndex={-1}>
        {missing ? `Without the card: ${peso(card.to_pay_without)} to pay` : 'Look at the card first'}
      </h2>
      {missing ? (
        <>
          <p>
            {card.name} pays the difference to the full price. The first invoice is cancelled, and a new one goes out. This cannot be undone.
          </p>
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
          {/* the server also asks for it when somebody noted a number after the code was read */}
          {(card.paper_number || form.errors.paper_number) && (
            <Field label="Paper invoice that is cancelled, as on the paper" name="paper_number" autoComplete="off" defaultValue={card.paper_number ?? undefined} error={form.errors.paper_number} />
          )}
        </>
      ) : (
        <>
          <Ledger
            lines={[
              ['Card', DISCOUNTS[card.kind]],
              ['Name on it', card.name],
              ['ID number', card.id_number],
            ]}
          />
          {card.kind === 'senior' && <p>Only the senior citizen card counts, no other ID.</p>}
        </>
      )}
      {refused && <Warning>{pay.error.message}</Warning>}
      <Button type="submit" look="main-on-paper" wide busy={pay.isPending && 'Checking in'}>
        {missing ? `${peso(card.to_pay_without)} is paid, check in` : 'The card is right, check in'}
      </Button>
      <Button
        wide
        onClick={() => {
          setMissing(!missing)
          setUsed([]) // the number is typed anew
        }}
      >
        {missing ? 'The card is here after all' : `No card, ${peso(card.to_pay_without)} to pay`}
      </Button>
      <Button wide onClick={onClose}>
        Cancel
      </Button>
    </form>
  )
}
