import { useMutation, useQueryClient } from '@tanstack/react-query'
import { Fragment, useEffect, useRef, useState } from 'react'
import type { Day } from '@/lib/api'
import { addDays } from '@/lib/format'
import { file } from '@/lib/http'
import { save } from '@/lib/save'
import { Button } from '@/ui/Button'
import { Field } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { Warning } from '@/ui/states'
import { settingsQuery } from '../settings/settings'
import { SalesOnPaper, type Paper } from './SalesOnPaper'

/** The longest month. When all courts are full it has 2,500 rows, for which Chromium needs 4 s and 0.9 GB; a quarter
 *  would need 9 s and 1.9 GB. */
const MOST_DAYS = 31
const LISTS = [
  { file: 'sales', name: 'Sales', what: 'Every invoice and credit memo' },
  { file: 'print', name: 'Sales list on paper', what: 'The same rows and their total, to print on A4. One month at a time' },
  { file: 'discounts', name: 'Discount sales', what: 'Names and ID numbers, as the tax rules ask' },
  { file: 'bookings', name: 'Bookings', what: 'By the day of play' },
  { file: 'payments', name: 'Payments', what: 'Money that came in and refunds' },
  { file: 'log', name: 'Activity log', what: 'Who did what' },
]

/** Spreadsheet files for the bookkeeper, for any days. The one with ID numbers needs the second step. */
export function Downloads({ today }: { today: Day }) {
  const [days, setDays] = useState({ from: `${today.slice(0, 7)}-01`, to: today })
  const [paper, setPaper] = useState<Paper>()
  const [second, setSecond] = useState<{ code: string; wrong?: string }>() // once the server has asked for it
  const form = useRef<HTMLFormElement>(null)
  const client = useQueryClient()
  const get = useMutation({
    mutationFn: async (list: string) => {
      const secondStep = list === 'discounts' ? second?.code.replace(/[^a-z0-9]/gi, '') : undefined
      const content = await file(`/api/staff/downloads/${list === 'print' ? 'sales' : list}.csv?from=${days.from}&to=${days.to}`, { secondStep })
      if (list === 'discounts') setSecond(undefined)
      if (list !== 'print') return save(content, `${list}-${days.from}-to-${days.to}.csv`)
      const { venue } = await client.ensureQueryData(settingsQuery)
      setPaper({ ...days, venue, csv: await content.text() })
    },
    onError: ({ code, message }) => {
      if (code === 'code_needed') setSecond((typed) => ({ code: typed?.code ?? '', wrong: typed && message }))
    },
  })
  useEffect(() => {
    if (get.error?.code === 'code_needed') form.current?.querySelector('input')?.focus()
  }, [get.error])
  const change = (part: Partial<typeof days>) => {
    get.reset()
    setPaper(undefined)
    setDays((before) => ({ ...before, ...part }))
  }
  const noDays = !days.from || !days.to || days.from > days.to
  const press = (list: string) => !noDays && !get.isPending && get.mutate(list)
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
          <Fragment key={list}>
            <li className="line-up">
              <span className="min-w-0">
                <b>{name}</b>
                <span className="block small">{what}</span>
              </span>
              <Button
                disabled={noDays || (list === 'print' && days.to > addDays(days.from, MOST_DAYS - 1))}
                busy={get.isPending && get.variables === list && 'Loading'}
                aria-label={get.isPending && get.variables === list ? undefined : `${list === 'print' ? 'Print' : 'Download'} ${name}`}
                onClick={() => press(list)}
              >
                {list === 'print' ? 'Print' : 'Download'}
              </Button>
            </li>
            {list === 'discounts' && second && (
              <li>
                <form
                  ref={form}
                  noValidate
                  onSubmit={(event) => {
                    event.preventDefault()
                    press(list)
                  }}
                >
                  <Field
                    label="Code"
                    name="code"
                    autoComplete="one-time-code"
                    autoCapitalize="none"
                    spellCheck={false}
                    value={second.code}
                    onChange={(event) => setSecond({ code: event.target.value })}
                    error={second.wrong}
                    hint="This list needs your second step: the code from your authenticator app, or a backup code."
                  />
                </form>
              </li>
            )}
          </Fragment>
        ))}
      </ul>
      {get.error && get.error.code !== 'code_needed' && !get.error.fields.to && <Warning>{get.error.message}</Warning>}
      <p role="status" className="empty:hidden">
        {get.isSuccess && get.variables !== 'print' && 'The file is on your device.'}
      </p>
      {paper && <SalesOnPaper paper={paper} />}
    </Card>
  )
}
