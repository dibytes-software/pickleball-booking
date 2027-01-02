import type { BookingLine, BookingRecord, BookingState, Day, DocumentKind, EmailKind, Moment, PaymentRecord, RejectReason, SettleLine, Slot } from '@/lib/api'
import { addDays, dayOf, hoursLabel, shortDay, time } from '@/lib/format'

const MINUTE = 60_000

const span = (minutes: number) => {
  const rest = minutes % 60
  if (minutes < 60) return `${minutes} min`
  return `${Math.floor(minutes / 60)} h${rest ? ` ${rest} min` : ''}`
}

/** How long a payment has waited: "6 min", "1 h 5 min", "25 h", "3 days". */
export const waited = (since: Moment, now: number) => {
  const minutes = Math.floor((now - Date.parse(since)) / MINUTE)
  if (minutes < 1) return 'just now'
  if (minutes >= 2880) return `${Math.floor(minutes / 1440)} days`
  return span(minutes < 600 ? minutes : minutes - (minutes % 60)) // after 10 hours the minutes say nothing
}

/** "6 to 7 PM" today, "Sun 7 Mar, 1 to 3 PM" on any other day. */
export const slotTime = ({ day, starts_at, ends_at }: Slot, now: number) =>
  `${day === dayOf(now) ? '' : `${shortDay(day)}, `}${hoursLabel(starts_at, ends_at)}`

/** How soon play starts, as long as that matters today. */
export const plays = ({ starts_at, ends_at }: Slot, now: number) => {
  const minutes = Math.ceil((Date.parse(starts_at) - now) / MINUTE)
  if (now >= Date.parse(ends_at)) return 'play is over'
  if (minutes <= 0) return 'play has started'
  if (minutes < 60) return `plays in ${minutes} ${minutes === 1 ? 'minute' : 'minutes'}`
  return minutes <= 1440 ? `plays in ${span(minutes)}` : ''
}

/** "3 Dec"; with the year when it is so long ago that one could mistake it. */
export const shortDate = (day: Day, now: number) => {
  const date = shortDay(day).replace(/^\w+ /, '')
  return day < addDays(dayOf(now), -300) ? `${date} ${day.slice(0, 4)}` : date
}

/** What was used before, each once, and all earlier bookings with exactly that: one sentence. */
export const reuse = (used: PaymentRecord['used_before'], now: number) => {
  const bookings = [...new Set(used.map(({ code }) => code))].map((code) => {
    const same = used.filter((one) => one.code === code)
    const has = (what: string) => same.some((one) => one.what === what)
    const both = has('number') && has('picture')
    const what = both ? 'This reference number and this picture were' : has('number') ? 'This reference number was' : 'This picture was'
    return { code, what, on: shortDate(same[0].day, now) }
  })
  return [...new Set(bookings.map(({ what }) => what))].map((what) => ({
    what: `${what} used`,
    bookings: bookings.filter((one) => one.what === what).map(({ code, on }) => ({ code, on })),
  }))
}

/** What the clerk picks, and what the player then reads. The second column is RejectReason::sentence in crates/rules. */
export const REJECT: Record<RejectReason, { pick: string; reads: string }> = {
  no_money: { pick: 'Money did not arrive', reads: 'The money did not arrive' },
  wrong_amount: { pick: 'Wrong amount', reads: 'A wrong amount arrived' },
  number_not_found: { pick: 'Reference number not found', reads: 'We could not find the reference number' },
  used_before: { pick: 'Used before', reads: 'This proof was used before' },
  other: { pick: 'Other, with a note', reads: '' },
}

/** "5:12 PM" today, "Wed 3 Mar, 5:12 PM" on any other day; a day alone stays a day. */
export const momentIn = (at: Moment | Day, now: number) => {
  if (at.length === 10) return shortDay(at)
  const day = dayOf(at)
  return `${day === dayOf(now) ? '' : `${shortDay(day)}, `}${time(at)}`
}

const STATES: Record<Exclude<BookingState, 'confirmed'>, string> = {
  held: 'Held',
  ran_out: 'Hold ran out',
  to_check: 'To check',
  rejected: 'Rejected',
  no_court: 'No court',
  refunded: 'Refunded',
}
/** Where a booking stands, in one or three words. */
export const stateOf = ({ state, checked_in_at, missed_at }: BookingLine) => {
  if (state !== 'confirmed') return STATES[state]
  if (missed_at) return 'Did not come'
  return checked_in_at ? 'Checked in' : 'Paid'
}

export const WHY: Record<SettleLine['why'], string> = {
  slot_gone: 'Paid, slot gone.',
  closed_court: 'The venue closed the court.',
  wrong_amount: 'A wrong amount arrived.',
  extra_amount: 'More arrived than was due.',
}

export const PAPERS: Record<DocumentKind, string> = { invoice: 'Invoice', credit_memo: 'Credit memo', payment_receipt: 'Payment receipt' }

export const EMAILS: Record<EmailKind, string> = {
  checking: 'We are checking your payment',
  yours: 'The court is yours',
  not_accepted: 'We could not accept your payment',
  closed_court: 'We closed your court',
  new_time: 'Your new time',
  new_link: 'Your booking has a new link',
  money_back: 'Your money went back',
  set_password: 'Set your password',
  todays_bookings: "Today's bookings",
  waited_long: 'A payment has waited 30 minutes',
  account_changed: 'An account was changed',
  trouble: 'The booking app needs your attention',
}
export const SENT: Record<BookingRecord['emails'][number]['state'], string> = {
  waiting: 'goes out soon',
  sent: 'sent',
  delivered: 'arrived',
  not_sent: 'could not be sent',
  did_not_arrive: 'did not arrive',
}
