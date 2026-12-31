import { useRef, useState } from 'react'
import type { Prices as Lists } from '@/lib/api'
import { clockHour } from '@/lib/format'
import { Button } from '@/ui/Button'
import { Check, Field } from '@/ui/Field'
import { MarkedDays } from './MarkedDays'
import { PartForm } from './PartForm'
import { price, pricedHours, pricesSchema, type PricedHour } from './priceList'
import type { PartProps } from './settings'

export function Prices({ settings, next, done }: PartProps) {
  const needed = pricedHours(settings.opening_hours)
  if (settings.opening_hours.length === 0) return <p>Set the opening hours first. Each open hour then gets its price here.</p>
  return (
    <>
      <PartForm
        schema={pricesSchema(settings.prices, needed)}
        next={next}
        done={done}
        save="Save prices"
        request={(body) => ({ path: '/api/staff/settings/prices', method: 'PUT', body: body satisfies Lists })}
      >
        {(errors, touch) => <PriceList needed={needed} now={settings.prices} errors={errors} touch={touch} />}
      </PartForm>
      <hr className="bz-rule" />
      <MarkedDays dates={settings.marked_dates} />
    </>
  )
}

const KINDS = { weekday: 'Weekdays', weekend: 'Weekends' } as const
type Kind = keyof typeof KINDS
type ListProps = { needed: PricedHour[]; now: Lists; errors: Record<string, string>; touch: () => void }

function PriceList({ needed, now, errors, touch }: ListProps) {
  const table = useRef<HTMLTableSectionElement>(null)
  const [all, setAll] = useState(false)
  const rows = needed.filter(({ weekend }) => all || weekend)
  const fill = (kinds: string, from: number, to: number, amount: string) => {
    const fields = [...table.current!.querySelectorAll('input')].filter(({ name }) => {
      const [kind, hour] = name.split('.')
      return kinds.includes(kind) && from <= Number(hour) && Number(hour) < to
    })
    for (const field of fields) {
      field.value = amount
      field.dispatchEvent(new Event('input', { bubbles: true })) // what was said about it no longer counts
    }
    touch()
    return fields.length
  }
  return (
    <>
      <p>For one court and one hour, with VAT. Bookings that exist keep their price.</p>
      <Fill key={String(all)} fill={fill} from={rows[0].hour} to={rows[rows.length - 1].hour + 1} />
      {[errors.weekday, errors.weekend].filter(Boolean).map((sentence) => (
        <p key={sentence} role="alert" className="small wrong">
          {sentence}
        </p>
      ))}
      <table className="prices">
        <caption className="sr-only">Prices by hour</caption>
        <thead>
          <tr>
            <th scope="col">From</th>
            <th scope="col">Weekdays</th>
            <th scope="col">Weekends and marked days</th>
          </tr>
        </thead>
        <tbody ref={table}>
          {rows.map(({ hour, weekday }) => (
            <tr key={hour}>
              <th scope="row">{clockHour(hour)}</th>
              <td>{all || weekday ? <Price kind="weekday" hour={hour} now={now} errors={errors} /> : 'Closed'}</td>
              <td>
                <Price kind="weekend" hour={hour} now={now} errors={errors} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <Check checked={all} onChange={(event) => setAll(event.target.checked)}>
        Show closed hours too, to price them before you open longer
      </Check>
    </>
  )
}

function Price({ kind, hour, now, errors }: { kind: Kind; hour: number } & Pick<ListProps, 'now' | 'errors'>) {
  const name = `${kind}.${hour}`
  return (
    <div className="bz-field">
      <input
        name={name}
        inputMode="decimal"
        autoComplete="off"
        defaultValue={now[kind][hour] ?? ''}
        aria-label={`${KINDS[kind]} from ${clockHour(hour)}, price in pesos`}
        aria-invalid={errors[name] ? true : undefined}
        aria-describedby={errors[name] && `${name}-error`}
      />
      {errors[name] && (
        <p className="small wrong" id={`${name}-error`}>
          {errors[name]}
        </p>
      )}
    </div>
  )
}

/** Writes one price into several hours, because a price rarely changes with every hour. */
function Fill({ fill, from, to }: { fill: (kinds: string, from: number, to: number, amount: string) => number; from: number; to: number }) {
  const box = useRef<HTMLFieldSetElement>(null)
  const [wrong, setWrong] = useState('')
  const [said, setSaid] = useState('')
  const press = () => {
    const [kinds, first, last, amount] = [...box.current!.querySelectorAll<HTMLInputElement>('[name]')].map(({ value }) => value)
    const typed = price.safeParse(amount)
    const right = Number(first) < Number(last)
    setWrong(typed.error?.issues[0].message ?? (right ? '' : 'The second hour has to be later than the first.'))
    if (!typed.success || !right) return setSaid('')
    const count = fill(kinds, Number(first), Number(last), typed.data)
    setSaid(count === 1 ? '1 price is filled in. Save when all are right.' : `${count} prices are filled in. Save when all are right.`)
  }
  const options = Array.from({ length: to - from + 1 }, (_, more) => (
    <option key={more} value={from + more}>
      {clockHour(from + more)}
    </option>
  ))
  return (
    <fieldset ref={box} className="fill">
      <legend className="sub">Fill in several hours at once</legend>
      <Field as="select" label="Days" name="fill.kinds" defaultValue="weekday">
        <option value="weekday">Weekdays</option>
        <option value="weekend">Weekends</option>
        <option value="weekday weekend">Every day</option>
      </Field>
      <Field as="select" label="From" name="fill.from" defaultValue={from}>
        {options.slice(0, -1)}
      </Field>
      <Field as="select" label="To" name="fill.to" defaultValue={to}>
        {options.slice(1)}
      </Field>
      <Field
        label="Price"
        name="fill.price"
        inputMode="decimal"
        autoComplete="off"
        placeholder="400.00"
        error={wrong}
        onKeyDown={(event) => {
          if (event.key !== 'Enter') return
          event.preventDefault() // it fills in, it does not save yet
          press()
        }}
      />
      <Button onClick={press}>Fill in</Button>
      <p role="status" className="small empty:hidden">
        {said}
      </p>
    </fieldset>
  )
}
