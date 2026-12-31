import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import type { Day, Moment } from '@/lib/api'
import { useNow } from '@/lib/clock'
import { dayOf, endOf, hoursLabel, tied } from '@/lib/format'
import { courtsFor, notOver, tap, type Chosen } from '@/lib/slots'
import { Choice, HourPiece } from '@/ui/Choice'
import { Field } from '@/ui/Field'
import { Loading, Problem } from '@/ui/states'
import { asDayView } from './lanes'
import { deskQuery } from './queries'

/** For <input {...useDayInput(day, show)}>. While somebody types, the field keeps the date that is not whole yet. */
export function useDayInput(day: Day, onDay: (day: Day) => void) {
  const [draft, setDraft] = useState<string>()
  return {
    type: 'date',
    value: draft ?? day,
    onChange: ({ target: { value } }: { target: { value: string } }) => {
      setDraft(value)
      if (value > '2020') onDay(value)
    },
    onBlur: () => setDraft(undefined),
  }
}

const later = (start: Moment, hours: number) => new Date(Date.parse(start) + hours * 3_600_000).toISOString().replace('.000Z', 'Z')

/** Day, hours and court, for a walk-in and for a new time. `count` fixes how many hours it has to be, and the hours of
 *  the booking `own` count as free, because it may move by one hour. The next free hour is chosen before anything is
 *  pressed; a choice that somebody else takes meanwhile falls back to it and says so. */
export function useSlot({ start, paper = false, count, own }: { start: Day; paper?: boolean; count?: number; own?: string }) {
  const now = useNow(30_000)
  const [day, setDay] = useState(start)
  const [picked, setPicked] = useState<Chosen>({ hours: [] })
  const [wanted, setWanted] = useState<number>()
  const query = useQuery(deskQuery(day === dayOf(now) ? undefined : day))
  const input = useDayInput(day, (next) => {
    setDay(next)
    setPicked({ hours: [] })
  })

  const view = query.data && asDayView({ ...query.data.day, taken: query.data.day.taken.filter(({ code }) => !own || code !== own) }, now, paper)
  const run = (first: Moment) => Array.from({ length: count ?? 1 }, (_, more) => later(first, more))
  const free = (hours: Moment[]) => (view && hours.length > 0 ? courtsFor(view, hours) : [])
  // a new time needs all of its hours in a row, so an hour that is too close to the next booking counts as full
  const hours = view ? (paper ? view.hours : notOver(view, now)).map((hour) => ({ ...hour, free_courts: free(run(hour.starts_at)).map(({ id }) => id) })) : []
  const stands = free(picked.hours).length > 0
  const open = hours.filter((hour) => hour.free_courts.length > 0)
  // a walk-in plays at once; who moves comes later, so the hour that is running is only the last resort
  const first = (count && open.find((hour) => Date.parse(hour.starts_at) > now)) || open[0]
  const chosen = stands ? picked.hours : first ? run(first.starts_at) : []
  const courts = free(chosen)
  const court = courts.find(({ id }) => id === wanted) ?? courts[0]
  const press = (hour: Moment) => setPicked(count || !view ? { hours: run(hour) } : tap(view, chosen, hour))
  const lost = picked.hours.length > 0 && !stands
  const note = lost ? 'These hours are taken now. The next free ones are chosen.' : picked.note

  const fields = (
    <>
      <Field {...input} label="Day" name="slot.day" />
      {query.isPending && <Loading on="cream" />}
      {!view && query.isError && <Problem query={query} />}
      {view && hours.length === 0 && <p>The venue is closed on this day, or its hours are over.</p>}
      {count && <p>{count === 1 ? 'Choose 1 hour.' : `Choose ${count} hours in a row: press the first one.`}</p>}
      {hours.length > 0 && (
        <div role="group" aria-label="Hours" className="hours">
          {hours.map((hour) => (
            <HourPiece key={hour.starts_at} hour={hour} waiting={false} chosen={chosen.includes(hour.starts_at)} onClick={() => press(hour.starts_at)} />
          ))}
        </div>
      )}
      <p className="small" role="status">
        {note ?? (!count && 'Press the next hour too for a longer game.')}
      </p>
      {courts.length > 0 && (
        <Choice name="court" label="Court" value={court.id} onChange={setWanted} options={courts.map(({ id, name }) => ({ value: id, text: name }))} />
      )}
    </>
  )
  return { fields, slot: court && { court, day, hours: chosen, label: `${tied(court.name)}, ${hoursLabel(chosen[0], endOf(chosen))}` } }
}
