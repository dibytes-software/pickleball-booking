import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import type { Day } from '@/lib/api'
import { addDays } from '@/lib/format'
import { addDays } from '@/lib/format'
import { file } from '@/lib/http'
import { save } from '@/lib/save'
import { Button } from '@/ui/Button'
import { Field } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { Warning } from '@/ui/states'
import { settingsQuery } from '../settings/settings'
import { SalesOnPaper, type Paper } from './SalesOnPaper'

/** The longest quarter. A year of a full venue is more than a browser can print at once: half a year fails. */
const MOST_DAYS = 92
const LISTS = [
  { file: 'sales', name: 'Sales', what: 'Every invoice and credit memo' },
  { file: 'print', name: 'Sales list on paper', what: 'The same rows and their total, to print on A4. Up to 3 months at a time' },
  { file: 'discounts', name: 'Discount sales', what: 'Names and ID numbers, as the tax rules ask' },
  { file: 'bookings', name: 'Bookings', what: 'By the day of play' },
  { file: 'payments', name: 'Payments', what: 'Money that came in and refunds' },
  { file: 'log', name: 'Activity log', what: 'Who did what' },
]

/** Spreadsheet files for the bookkeeper, for any days. */
export function Downloads({ today }: { today: Day }) {
  const [days, setDays] = useState({ from: `${today.slice(0, 7)}-01`, to: today })
  const [paper, setPaper] = useState<Paper>()
  const client = useQueryClient()
  const get = useMutation({
    mutationFn: async (list: string) => {
      const content = await file(`/api/staff/downloads/${list === 'print' ? 'sales' : list}.csv?from=${days.from}&to=${days.to}`)
      if (list !== 'print') return save(content, `${list}-${days.from}-to-${days.to}.csv`)
      const { venue } = await client.ensureQueryData(settingsQuery)
      setPaper({ ...days, venue, csv: await content.text() })
    },
  })
  const change = (part: Partial<typeof days>) => {
    get.reset()
    setPaper(undefined)
    setDays((before) => ({ ...before, ...part }))
  }
  const lastMonth = addDays(`${today.slice(0, 7)}-01`, -1) // its last day
  const wrong = days.from && days.to ? (days.from > days.to ? 'The last day comes before the first one.' : get.error?.fields.to) : 'Choose both days.'
  return (
    <Card on="cream">
      <h2 className="heading">Lists for the bookkeeper</h2>
      <p>Spreadsheet files with every line of these days.</p>
      <div className="two">
        <Field label="From" name="from" type="date" value={days.from} max={today} onChange={(event) => change({ from: event.target.value })} />
        <Field label="To" name="to" type="date" value={days.to} max={today} onChange={(event) => change({ to: event.target.value })} error={wrong} />
      </div>
      <Button className="justify-self-start" onClick={() => change({ from: `${lastMonth.slice(0, 7)}-01`, to: lastMonth })}>
        Last month
      </Button>
      <ul className="lines">
        {LISTS.map(({ file: list, name, what }) => (
          <li key={list} className="line-up">
            <span className="min-w-0">
              <b>{name}</b>
              <span className="block small">{what}</span>
            </span>
            <Button
              disabled={!days.from || !days.to || days.from > days.to || (list === 'print' && days.to > addDays(days.from, MOST_DAYS - 1))}
              busy={get.isPending && get.variables === list && 'Loading'}
              aria-label={get.isPending && get.variables === list ? undefined : `${list === 'print' ? 'Print' : 'Download'} ${name}`}
              onClick={() => !get.isPending && get.mutate(list)}
            >
              {list === 'print' ? 'Print' : 'Download'}
            </Button>
          </li>
        ))}
      </ul>
      {get.error && !get.error.fields.to && <Warning>{get.error.message}</Warning>}
      <p role="status" className="empty:hidden">
        {get.isSuccess && get.variables !== 'print' && 'The file is on your device.'}
      </p>
      {paper && <SalesOnPaper paper={paper} />}
    </Card>
  )
}
