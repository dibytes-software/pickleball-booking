import type { DayView, DeskDay, DeskHour } from '@/lib/api'
import { hourOf } from '@/lib/format'

/** Hours in a row that belong to one booking or one block, as one piece on its court. */
export type Laid = DeskHour & { from: number; count: number }

const same = (one: DeskHour, other: DeskHour) =>
  one.court_id === other.court_id && one.code === other.code && one.block_id === other.block_id

export const laid = ({ taken }: DeskDay): Laid[] =>
  taken
    .map((hour) => ({ ...hour, from: hourOf(hour.starts_at), count: 1 }))
    .toSorted((a, b) => a.court_id - b.court_id || a.from - b.from)
    .reduce<Laid[]>((pieces, hour) => {
      const last = pieces.at(-1)
      if (!last || !same(last, hour) || last.from + last.count !== hour.from) return [...pieces, hour]
      return [...pieces.slice(0, -1), { ...last, count: last.count + 1 }]
    }, [])

/** The same day as the player's page knows it, so that hours are chosen in one way everywhere. At the counter the running
 *  hour can still be sold, and with `paper` also what is over. */
export const asDayView = ({ day, courts, taken, prices }: DeskDay, now: number, paper = false): DayView => ({
  now: new Date(now).toISOString(),
  day,
  closed: null,
  courts,
  hours: prices.map(({ starts_at, price }) => {
    const bookable = paper || Date.parse(starts_at) + 3_600_000 > now
    const busy = new Set(taken.filter((hour) => hour.starts_at === starts_at).map((hour) => hour.court_id))
    return { starts_at, price, bookable, free_courts: bookable ? courts.map(({ id }) => id).filter((id) => !busy.has(id)) : [] }
  }),
  next_free_day: null,
})

/** The hours that the table shows: opening hours, and what was sold outside them before they were changed. */
export const hoursShown = ({ opens, closes, taken }: DeskDay) => {
  const starts = taken.map((hour) => hourOf(hour.starts_at))
  const first = Math.min(opens ?? 24, ...starts)
  const end = Math.max(closes ?? 0, ...starts.map((hour) => hour + 1))
  return Array.from({ length: Math.max(0, end - first) }, (_, count) => first + count)
}
