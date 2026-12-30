import { z } from 'zod'
import type { OpeningDay, Prices } from '@/lib/api'
import { amount } from '@/lib/fields'

export const price = amount.refine((typed) => Number(typed) >= 1 && Number(typed) <= 100_000, 'A price is ₱1.00 to ₱100,000.00.')

export type PricedHour = { hour: number; weekday: boolean; weekend: boolean }
const DAY = Array.from({ length: 24 }, (_, hour) => hour)
const isOpen = (days: OpeningDay[], hour: number) => days.some(({ opens, closes }) => opens <= hour && hour < closes)

/** Which prices each hour of the day needs. An open hour always needs a weekend price, because any day can be marked
 *  later; a weekday price only if it is open from Monday to Friday. */
export const pricedHours = (days: OpeningDay[]): PricedHour[] =>
  DAY.map((hour) => ({ hour, weekday: isOpen(days.filter(({ weekday }) => weekday <= 5), hour), weekend: isOpen(days, hour) }))

/** The fields are weekday.19 and weekend.19 for the hour that starts at 7 PM. Hours without a field keep their price.
 *  A closed hour may stay empty, or get its price before the venue opens longer. */
export const pricesSchema = (now: Prices, needed: PricedHour[]) =>
  z.record(z.string(), z.string()).transform((typed, context): Prices => {
    const list = (kind: keyof Prices) =>
      needed.map((need) => {
        const name = `${kind}.${need.hour}`
        if (!(name in typed)) return now[kind][need.hour]
        if (!need[kind] && typed[name].trim() === '') return null
        const read = price.safeParse(typed[name])
        if (!read.success) context.addIssue({ code: 'custom', path: [name], message: typed[name].trim() ? read.error.issues[0].message : 'Type a price.' })
        return read.data ?? null
      })
    return { weekday: list('weekday'), weekend: list('weekend') }
  })
