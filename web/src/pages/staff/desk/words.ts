import type { Day, Moment, PaymentRecord, RejectReason, Slot } from '@/lib/api'
import { addDays, dayOf, hoursLabel, shortDay } from '@/lib/format'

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

/** One sentence for each earlier booking with the same number or picture. */
export const reuse = (used: PaymentRecord['used_before'], now: number) =>
  [...new Set(used.map(({ code }) => code))].map((code) => {
    const same = used.filter((one) => one.code === code)
    const things = same.map(({ what }) => (what === 'number' ? 'reference number' : 'picture'))
    const names = [...new Set(things)].map((thing) => `this ${thing}`).join(' and ')
    const verb = names.includes(' and ') ? 'were' : 'was'
    return { code, sentence: `${names.replace('this', 'This')} ${verb} used on ${shortDate(same[0].day, now)}.` }
  })

/** What the clerk picks, and what the player then reads. The second column is RejectReason::sentence in crates/rules. */
export const REJECT: Record<RejectReason, { pick: string; reads: string }> = {
  no_money: { pick: 'Money did not arrive', reads: 'The money did not arrive' },
  wrong_amount: { pick: 'Wrong amount', reads: 'A wrong amount arrived' },
  number_not_found: { pick: 'Reference number not found', reads: 'We could not find the reference number' },
  used_before: { pick: 'Used before', reads: 'This proof was used before' },
  other: { pick: 'Other, with a note', reads: '' },
}
