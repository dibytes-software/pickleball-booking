import { memo, useEffect } from 'react'
import { createPortal } from 'react-dom'
import type { Day, VenueDetails } from '@/lib/api'
import { add, dayWithYear } from '@/lib/format'

/** How much of the page each column of sales.csv gets, in percent. */
const WIDTHS = [5.4, 4.9, 4, 4, 4.4, 5.4, 6.5, 8, 6.2, 10.3, 5.4, 4.7, 5.4, 5.4, 4.7, 5, 5.4, 4.9]
/** "Price before VAT" to "Total". owner.css puts the same columns on the right. */
const isAmount = (column: number) => column >= 10 && column <= 16

/** Rows in one table; the next begins on a new page. With a single table a full month needs twice the memory. */
const TOGETHER = 500

/** The cells of a list of the server, line by line. Every line ends with a line break. */
function linesOf(csv: string) {
  const lines: string[][] = []
  let line: string[] = []
  for (const [, cell, end] of csv.matchAll(/("(?:[^"]|"")*"|[^",\n]*)(,|\n|$)/g)) {
    line.push(cell.startsWith('"') ? cell.slice(1, -1).replaceAll('""', '"') : cell)
    if (end !== '\n') continue
    lines.push(line)
    line = []
  }
  return lines
}

export type Paper = { venue: VenueDetails | null; from: Day; to: Day; csv: string }

/* oxlint-disable react/no-array-index-key -- each print brings a whole new list, and sales on paper that have no number yet
   are all called the same: with the number as the key, a row of the last print stayed */

/** The very rows of sales.csv and their total, only on paper: the browser prints this instead of the page (owner.css). */
export const SalesOnPaper = memo(function SalesOnPaper({ paper }: { paper: Paper }) {
  useEffect(() => print(), [paper])
  const { venue, from, to } = paper
  const [names, ...rows] = linesOf(paper.csv)
  const parts = rows.length > 0 ? rows.flatMap((_, at) => (at % TOGETHER === 0 ? [rows.slice(at, at + TOGETHER)] : [])) : [[]]
  return createPortal(
    <div className="on-paper">
      {parts.map((part, table) => (
        <table key={table}>
          <colgroup>
            {names.map((name, column) => (
              <col key={name} style={{ width: `${WIDTHS[column]}%` }} />
            ))}
          </colgroup>
          <thead>
            <tr>
              <th colSpan={names.length}>
                {venue && (
                  <>
                    {venue.trade_name}, {venue.registered_name}
                    <br />
                    TIN {[...(venue.tin.match(/.{3}/g) ?? []), venue.branch_code].join('-')}
                    <br />
                  </>
                )}
                Sales list, {dayWithYear(from)} to {dayWithYear(to)}
              </th>
            </tr>
            <tr>
              {names.map((name) => (
                <th key={name}>{name}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {part.map((row, line) => (
              <tr key={line}>
                {row.map((cell, column) => (
                  <td key={names[column]}>{cell}</td>
                ))}
              </tr>
            ))}
            {/* not a tfoot, which browsers print at the end of every page */}
            {part === parts.at(-1) && (
              <tr>
                {names.map((name, column) => (
                  <th key={name}>{column === 0 ? 'Total' : isAmount(column) && add(rows.map((row) => row[column]))}</th>
                ))}
              </tr>
            )}
          </tbody>
        </table>
      ))}
    </div>,
    document.body,
  )
})
