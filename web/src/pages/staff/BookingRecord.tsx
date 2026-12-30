import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { Link, useParams } from 'react-router'
import type { BookingRecord as Record } from '@/lib/api'
import { useNow } from '@/lib/clock'
import { peso, when } from '@/lib/format'
import { Button } from '@/ui/Button'
import { Card, Mark } from '@/ui/pieces'
import { Loading, Message, Off, Problem, Stale, Warning } from '@/ui/states'
import { SHUT, useAddress } from './desk/address'
import { momentIn, stateOf, WHY } from './desk/words'
import { StaffPage } from './Layout'
import { Press, Work, type ActProps } from './record/Act'
import { Contact, CorrectInvoice, PaperNumber, Reverse } from './record/Corrections'
import { History, Money, Papers, Player } from './record/Facts'
import { Move } from './record/Move'
import { recordQuery } from './record/queries'
import { Refund } from './record/Refund'

export default function BookingRecord() {
  const { code = '' } = useParams()
  const query = useQuery(recordQuery(code))
  if (query.data) return <Known key={code} record={query.data} off={query.isRefetchError} stale={<Stale query={query} />} />
  return (
    <StaffPage title={`Booking ${code}`}>
      {query.error?.status === 404 ? (
        <Message title={`No booking has the code ${code}`} first>
          <p>Read the code again, or look for the name.</p>
          <Button asChild look="main-on-paper">
            <Link to="/staff/bookings">Look under Bookings</Link>
          </Button>
        </Message>
      ) : (
        <>
          <h1 className="heading">Booking {code}</h1>
          {query.isPending ? <Loading /> : <Problem query={query} />}
        </>
      )}
    </StaffPage>
  )
}

/** The panel that the address asks for, if the server allows it right now. */
function panelFor(asked: string | undefined, props: ActProps) {
  const { may, hours_to_move } = props.record
  if (asked === 'contact') return <Contact {...props} />
  if (asked === 'move' && may.includes('move') && hours_to_move) return <Move {...props} hours={hours_to_move} />
  if (asked === 'refund' && may.includes('refund')) return <Refund {...props} />
  if (asked === 'reverse' && may.includes('reverse')) return <Reverse {...props} />
  if (asked === 'paper_number' && may.includes('paper_number')) return <PaperNumber {...props} />
  if (asked === 'correct_invoice' && may.includes('correct_invoice')) return <CorrectInvoice {...props} />
  return null
}

const MADE = { online: 'Booked online', counter: 'Walk-in, entered', paper: 'Sold on paper, entered' }

function Known({ record, off, stale }: { record: Record; off: boolean; stale: React.ReactNode }) {
  const now = useNow(60_000)
  const { asked, go } = useAddress()
  const [said, setSaid] = useState<{ text: string }>()
  const { booking, may, email, emails, history } = record
  const { slot } = booking
  const close = () => go(SHUT)
  const panel = panelFor(asked.panel, {
    record,
    off,
    onClose: close,
    onDone: (text) => {
      setSaid({ text })
      close()
    },
  })
  const opener = (name: string) => ({
    'data-opens': name,
    disabled: off,
    onClick: () => {
      setSaid(undefined)
      go({ panel: name })
    },
  })
  // a new booking after every change, so that the same press on purpose counts again
  const press = (what: string) => ({ key: `${what} ${history[0]?.id}`, path: `/api/staff/bookings/${booking.code}/${what}`, off, onDone: (text: string) => setSaid({ text }) })

  return (
    <StaffPage title={booking.name}>
      <header className="over">
        <h1 className="heading">{booking.name}</h1>
        <Mark>{stateOf(booking)}</Mark>
        <p>
          {booking.code}, {slot.court}, <span className="whitespace-nowrap">{when(slot.starts_at, slot.ends_at)}</span>, {peso(booking.total)}
        </p>
      </header>
      {stale}
      <Work open={panel ? asked.panel : undefined} said={said} panel={panel}>
        <div className="record">
          <div className="grid gap-frame">
            <Card>
              <Next record={record} now={now} off={off} quiet={panel !== null} />
              <div className="act">
                {may.includes('move') && record.hours_to_move && <Button {...opener('move')}>Move</Button>}
                {may.includes('refund') && <Button {...opener('refund')}>Record a refund</Button>}
                {may.includes('missed') && (
                  <Press {...press('missed')} busy="Noting it" said="Noted: did not come. The booking and the money stay as they are.">
                    Did not come
                  </Press>
                )}
                {may.includes('undo_missed') && (
                  <Press {...press('undo-missed')} busy="Undoing" said="That is undone. The player can be checked in again.">
                    Undo "Did not come"
                  </Press>
                )}
                {may.includes('undo_check_in') && (
                  <Press {...press('undo-check-in')} busy="Undoing" said="The check-in is undone. The QR code works again.">
                    Undo the check-in
                  </Press>
                )}
                {may.includes('reverse') && <Button {...opener('reverse')}>Reverse the approval</Button>}
              </div>
              {off && <Off />}
              <p className="small">
                {MADE[record.channel]}
                {record.made_by && ` by ${record.made_by}`}, {momentIn(record.made_at, now)}
              </p>
            </Card>
            <Money record={record} now={now} />
          </div>
          <div className="grid gap-frame">
            <Player record={record} now={now}>
              <div className="act">
                <Button {...opener('contact')}>Correct the details</Button>
                {may.includes('send_again') && (
                  <Press {...press('send-again')} busy="Sending" said={emails.length ? `The last email goes out again, to ${email}.` : `The email goes out, to ${email}.`}>
                    {emails.length ? 'Send the last email again' : 'Send the invoice by email'}
                  </Press>
                )}
              </div>
            </Player>
            <Papers record={record} now={now}>
              {(may.includes('paper_number') || may.includes('correct_invoice')) && (
                <div className="act">
                  {may.includes('paper_number') && <Button {...opener('paper_number')}>Type the number</Button>}
                  {may.includes('correct_invoice') && <Button {...opener('correct_invoice')}>Correct the invoice</Button>}
                </div>
              )}
            </Papers>
            <History record={record} now={now} />
          </div>
        </div>
      </Work>
    </StaffPage>
  )
}

/** Where this booking stands, and the one step that comes next. */
function Next({ record: { booking, payments, to_settle }, now, off, quiet }: { record: Record; now: number; off: boolean; quiet: boolean }) {
  const { state, checked_in_at, missed_at, code, name } = booking
  const look = quiet ? 'quiet' : 'main'
  const waiting = payments.find(({ decision }) => !decision)
  const open = to_settle.filter(({ closed }) => !closed)
  return (
    <>
      {open.map(({ id, why, amount }) => (
        <Warning key={id}>
          <b>{peso(amount)} to settle.</b> {WHY[why]}
        </Warning>
      ))}
      {state === 'to_check' && waiting && (
        <>
          <p>The payment waits to be checked.</p>
          <Button asChild look={look}>
            <Link to={`/staff?payment=${waiting.id}`}>Check the payment</Link>
          </Button>
        </>
      )}
      {state === 'confirmed' && checked_in_at && <p>Checked in at {momentIn(checked_in_at, now)}.</p>}
      {state === 'confirmed' && missed_at && <p>Marked as did not come at {momentIn(missed_at, now)}.</p>}
      {state === 'confirmed' && !checked_in_at && !missed_at && (
        <>
          <p>Paid. {name} shows the QR code or the booking code at the counter.</p>
          {off ? (
            <Button look={look} disabled>
              Check in
            </Button>
          ) : (
            <Button asChild look={look}>
              <Link to="/staff/check-in" state={{ code }}>
                Check in
              </Link>
            </Button>
          )}
        </>
      )}
      {state === 'held' && <p>The hours are held for {name}. No proof of payment has come yet.</p>}
      {state === 'ran_out' && <p>No proof came in time, so the hours are free again.</p>}
      {state === 'rejected' && <p>The payment was rejected, and the hours are free again.</p>}
      {state === 'no_court' && open.length === 0 && <p>This booking has no court any more, and nothing is left to settle.</p>}
      {state === 'refunded' && <p>The money went back. This booking is over.</p>}
    </>
  )
}
