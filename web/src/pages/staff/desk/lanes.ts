import type { DeskDay, DeskHour } from '@/lib/api'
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

/** The hours that the table shows: opening hours, and what was sold outside them before they were changed. */
export const hoursShown = ({ opens, closes, taken }: DeskDay) => {
  const starts = taken.map((hour) => hourOf(hour.starts_at))
  const first = Math.min(opens ?? 24, ...starts)
  const end = Math.max(closes ?? 0, ...starts.map((hour) => hour + 1))
  return Array.from({ length: Math.max(0, end - first) }, (_, count) => first + count)
}
