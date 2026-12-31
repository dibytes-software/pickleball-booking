import { useMutation } from '@tanstack/react-query'
import { useState } from 'react'
import type { Day } from '@/lib/api'
import { addDays } from '@/lib/format'
import { file } from '@/lib/http'
import { save } from '@/lib/save'
import { Button } from '@/ui/Button'
import { Field } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { Warning } from '@/ui/states'

const LISTS = [
  { file: 'sales.csv', name: 'Sales', what: 'Every invoice and credit memo' },
  { file: 'sales.pdf', name: 'Printable sales list', what: 'The same rows and what they add up to, as a PDF on A4' },
  { file: 'discounts.csv', name: 'Discount sales', what: 'Names and ID numbers, as the tax rules ask' },
  { file: 'bookings.csv', name: 'Bookings', what: 'By the day of play' },
  { file: 'payments.csv', name: 'Payments', what: 'Money that came in and refunds' },
  { file: 'log.csv', name: 'Activity log', what: 'Who did what' },
]

/** Files for the bookkeeper and for the BIR, for any days. */
export function Downloads({ today }: { today: Day }) {
  const [days, setDays] = useState({ from: `${today.slice(0, 7)}-01`, to: today })
  const get = useMutation({
    mutationFn: async (list: string) =>
      save(await file(`/api/staff/downloads/${list}?from=${days.from}&to=${days.to}`), list.replace('.', `-${days.from}-to-${days.to}.`)),
  })
  const change = (part: Partial<typeof days>) => {
    get.reset()
    setDays((before) => ({ ...before, ...part }))
  }
  const lastMonth = addDays(`${today.slice(0, 7)}-01`, -1) // its last day
  const wrong = days.from && days.to ? (days.from > days.to ? 'The last day comes before the first one.' : get.error?.fields.to) : 'Choose both days.'
  return (
    <Card on="cream">
      <h2 className="heading">Lists for the bookkeeper</h2>
      <p>Every line of these days: spreadsheet files, and the sales list to print.</p>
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
              disabled={!days.from || !days.to || days.from > days.to}
              busy={get.isPending && get.variables === list && 'Loading'}
              aria-label={get.isPending && get.variables === list ? undefined : `Download ${name}`}
              onClick={() => !get.isPending && get.mutate(list)}
            >
              Download
            </Button>
          </li>
        ))}
      </ul>
      {get.error && !get.error.fields.to && <Warning>{get.error.message}</Warning>}
      <p role="status" className="empty:hidden">
        {get.isSuccess && 'The file is on your device.'}
      </p>
    </Card>
  )
}
