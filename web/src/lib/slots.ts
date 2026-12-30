import type { Day, DayView, Moment, Money, Venue } from './api'
import { momentOf, weekday } from './format'

// Which hours and courts can be chosen. The server decides in the end; this only keeps wrong choices off the page.

export const MOST_HOURS = 4
const HOUR = 3_600_000

export type Hour = DayView['hours'][number]
export type Chosen = { hours: Moment[]; note?: string }

export const isFree = (hour: Hour) => hour.bookable && hour.free_courts.length > 0
/** Hours that are over are left out; the running one stays. */
export const notOver = (view: DayView, now: number) => view.hours.filter((hour) => Date.parse(hour.starts_at) + HOUR > now)

/** The courts that are free in every one of these hours. */
export const courtsFor = (view: DayView, starts: Moment[]) => {
  const hours = starts.map((start) => view.hours.find((hour) => hour.starts_at === start))
  return view.courts.filter((court) => hours.every((hour) => hour && isFree(hour) && hour.free_courts.includes(court.id)))
}

/** What happens to the choice when a free hour is tapped: the neighbour of the chosen hours is added, a chosen one at
 *  the edge is given back, any other hour starts over. So there is never a gap, and never more than four. */
export function tap(view: DayView, chosen: Moment[], start: Moment): Chosen {
  if (chosen.includes(start)) {
    const atEdge = start === chosen[0] || start === chosen[chosen.length - 1]
    if (chosen.length === 1) return { hours: chosen }
    return { hours: atEdge ? chosen.filter((hour) => hour !== start) : [start] }
  }
  const at = Date.parse(start)
  const isNext = at === Date.parse(chosen[chosen.length - 1]) + HOUR
  const isBefore = at === Date.parse(chosen[0]) - HOUR
  if (!isNext && !isBefore) return { hours: [start] }
  if (chosen.length === MOST_HOURS) return { hours: chosen, note: `${MOST_HOURS} hours is the most for one booking.` }
  const longer = isNext ? [...chosen, start] : [start, ...chosen]
  if (courtsFor(view, longer).length > 0) return { hours: longer }
  return { hours: [start], note: 'No court is free in all of these hours, so this one hour is chosen now.' }
}

/** Hours of one price stand together; the next price starts a new group. */
export const byPrice = (hours: Hour[]) =>
  hours.reduce<{ price: Money; hours: Hour[] }[]>((groups, hour) => {
    const last = groups.at(-1)
    if (last?.price !== hour.price) return [...groups, { price: hour.price, hours: [hour] }]
    return [...groups.slice(0, -1), { price: last.price, hours: [...last.hours, hour] }]
  }, [])

/** A price list, short: hours in a row with one price are one line. */
export const priceRanges = (prices: (Money | null)[]) =>
  prices.reduce<{ from: number; to: number; price: Money }[]>((ranges, price, hour) => {
    if (price === null) return ranges
    const last = ranges.at(-1)
    if (last?.price !== price || last.to !== hour) return [...ranges, { from: hour, to: hour + 1, price }]
    return [...ranges.slice(0, -1), { ...last, to: hour + 1 }]
  }, [])

export const opensOn =(venue: Venue, day: Day) => venue.opening_hours.find((open) => open.weekday === weekday(day))
export const pricesOn = (venue: Venue, day: Day) =>
  weekday(day) > 5 || venue.marked_dates.includes(day) ? venue.prices.weekend : venue.prices.weekday

/** The day as far as the venue's own page knows it, to lay blank pieces of the right size while the answer is on its way. */
export function outline(venue: Venue, day: Day): DayView {
  const open = opensOn(venue, day)
  const prices = pricesOn(venue, day)
  const starts = open ? Array.from({ length: open.closes - open.opens }, (_, count) => open.opens + count) : []
  return {
    now: venue.now,
    day,
    closed: null,
    courts: [],
    hours: starts.map((hour) => ({ starts_at: momentOf(day, hour), price: prices[hour] ?? '0.00', bookable: false, free_courts: [] })),
    next_free_day: null,
  }
}
