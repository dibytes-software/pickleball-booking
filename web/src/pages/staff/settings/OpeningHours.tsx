import { useRef } from 'react'
import { z } from 'zod'
import type { OpeningDay, OpeningHoursRequest } from '@/lib/api'
import { clockHour, WEEKDAYS } from '@/lib/format'
import { Button } from '@/ui/Button'
import { Check } from '@/ui/Field'
import { PartForm } from './PartForm'
import type { PartProps } from './settings'

const WEEK = [1, 2, 3, 4, 5, 6, 7]
const nameOf = (weekday: number) => WEEKDAYS[weekday % 7]
/** What stands there on the first day. */
const USUAL = { opens: 6, closes: 23 }

/** The fields are open.1, opens.1 and closes.1 for Monday, up to 7 for Sunday. */
export const HOURS = z.record(z.string(), z.string()).transform((typed, context): OpeningDay[] => {
  const days = WEEK.filter((weekday) => typed[`open.${weekday}`]).map((weekday) => ({
    weekday,
    opens: Number(typed[`opens.${weekday}`]),
    closes: Number(typed[`closes.${weekday}`]),
  }))
  for (const { weekday, opens, closes } of days) {
    if (closes <= opens) context.addIssue({ code: 'custom', path: [`closes.${weekday}`], message: `${nameOf(weekday)} has to close after it opens.` })
  }
  if (days.length === 0) context.addIssue({ code: 'custom', path: ['days'], message: 'At least one day needs opening hours.' })
  return days
})

export function OpeningHours({ settings, next, done }: PartProps) {
  const box = useRef<HTMLDivElement>(null)
  const usual = settings.opening_hours.length === 0
  // The fields keep what is typed, so the button writes into them.
  const copyMonday = () => {
    for (const kind of ['open', 'opens', 'closes']) {
      const [monday, ...others] = WEEK.map((weekday) => box.current!.querySelector<HTMLInputElement>(`[name="${kind}.${weekday}"]`)!)
      for (const field of others) {
        field.value = monday.value
        field.checked = monday.checked
        field.dispatchEvent(new Event('input', { bubbles: true })) // what was said about it no longer counts
      }
    }
  }
  return (
    <PartForm
      schema={HOURS}
      next={next}
      done={done}
      request={(days) => ({ path: '/api/staff/settings/opening-hours', method: 'PUT', body: { days } satisfies OpeningHoursRequest })}
    >
      {(errors, touch) => (
        <>
          <div ref={box} className="days">
            {WEEK.map((weekday) => {
              const day = settings.opening_hours.find((open) => open.weekday === weekday)
              const wrong = errors[`closes.${weekday}`]
              return (
                <div key={weekday} role="group" aria-label={nameOf(weekday)} className="day">
                  <Check name={`open.${weekday}`} defaultChecked={usual || !!day}>
                    {nameOf(weekday)}
                  </Check>
                  <Hour name={`opens.${weekday}`} label={`${nameOf(weekday)} opens at`} hours={[0, 23]} value={day?.opens ?? USUAL.opens} />
                  <span className="when-open">to</span>
                  <Hour name={`closes.${weekday}`} label={`${nameOf(weekday)} closes at`} hours={[1, 24]} value={day?.closes ?? USUAL.closes} wrong={wrong} />
                  <span className="when-closed">Closed</span>
                  {wrong && (
                    <p className="small wrong" id={`closes.${weekday}-error`}>
                      {wrong}
                    </p>
                  )}
                </div>
              )
            })}
          </div>
          {errors.days && (
            <p role="alert" className="small wrong">
              {errors.days}
            </p>
          )}
          <Button
            className="justify-self-start"
            onClick={() => {
              copyMonday()
              touch()
            }}
          >
            Use Monday for every day
          </Button>
          <p className="small">Bookings that exist stay as they are.</p>
        </>
      )}
    </PartForm>
  )
}

const Hour = ({ name, label, hours: [first, last], value, wrong }: { name: string; label: string; hours: [number, number]; value: number; wrong?: string }) => (
  <div className="bz-field when-open">
    <select name={name} aria-label={label} defaultValue={value} aria-invalid={wrong ? true : undefined} aria-describedby={wrong && `${name}-error`}>
      {Array.from({ length: last - first + 1 }, (_, more) => first + more).map((hour) => (
        <option key={hour} value={hour}>
          {clockHour(hour)}
        </option>
      ))}
    </select>
  </div>
)
