import { useState } from 'react'
import { z } from 'zod'
import type { Day, MarkedDatesRequest, Settings } from '@/lib/api'
import { serverNow } from '@/lib/clock'
import { addDays, dayOf, shortDay } from '@/lib/format'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Field, useForm } from '@/ui/Field'
import { Warning } from '@/ui/states'
import { useUnsaved } from '../LeaveGuard'
import { useSettingsSaved } from './settings'

const longDay = (day: Day, today: Day) => (day.slice(0, 4) === today.slice(0, 4) ? shortDay(day) : `${shortDay(day)} ${day.slice(0, 4)}`)

/** Days that cost as much as a weekend, such as holidays. Adding one and taking one away is saved at once. */
export function MarkedDays({ dates }: { dates: Settings['marked_dates'] }) {
  const today = dayOf(serverNow())
  const { ref, errors, mark, read } = useForm(
    z.object({
      day: z
        .string()
        .min(1, 'Choose a day.')
        .refine((day) => day >= today, 'This day is over. Choose one from today on.')
        .refine((day) => !dates.some((marked) => marked.day === day), 'This day is marked already.'),
      note: z.string().trim().max(300, 'A note has at most 300 characters.'),
    }),
  )
  const keep = useSettingsSaved()
  const [said, setSaid] = useState('')
  const [typing, setTyping] = useState(false)
  useUnsaved(typing)
  const send = useSend<Settings>({ onSuccess: keep, onError: (error) => mark({ day: error.fields.dates ?? '' }) })
  const save = (next: MarkedDatesRequest['dates'], words: string) => {
    setSaid('')
    send.mutate(
      { path: '/api/staff/settings/marked-dates', method: 'PUT', body: { dates: next } satisfies MarkedDatesRequest },
      {
        onSuccess: () => {
          setSaid(words)
          setTyping(false)
          ref.current?.reset()
          ref.current?.querySelector('input')?.focus()
        },
      },
    )
  }
  return (
    <form
      ref={ref}
      noValidate
      className="grid gap-frame"
      onChange={() => setTyping(true)}
      onSubmit={(event) => {
        event.preventDefault()
        const typed = read()
        if (typed) save([...dates, typed], `${longDay(typed.day, today)} is marked.`)
      }}
    >
      <h3 className="heading">Marked days</h3>
      <p>On these days the weekend prices count, such as on holidays.</p>
      {dates.length > 0 && (
        <ul className="lines">
          {dates.map(({ day, note }) => (
            <li key={day} className="line-up">
              <span className="min-w-0">
                <b>{longDay(day, today)}</b> {note}
              </span>
              <Button
                aria-label={`Take away ${longDay(day, today)}`}
                onClick={() => save(dates.filter((other) => other.day !== day), `${longDay(day, today)} is no longer marked.`)}
              >
                Take away
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className="fill">
        <Field label="Day" name="day" type="date" min={today} max={addDays(today, 730)} error={errors.day} />
        <Field label="Note" name="note" placeholder="Maundy Thursday" error={errors.note} />
        <Button type="submit" busy={send.isPending && 'Saving'}>
          Mark this day
        </Button>
      </div>
      {send.error && !send.error.fields.dates && <Warning>{send.error.message}</Warning>}
      <p role="status" className="empty:hidden">
        {said}
      </p>
    </form>
  )
}
