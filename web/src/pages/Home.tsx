import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { Link, useSearchParams } from 'react-router'
import type { Day, DayView, Venue } from '@/lib/api'
import { useNow } from '@/lib/clock'
import { add, addDays, clockHour, dayOf, dayWord, endOf, hourOf, hoursLabel, shortDay, shortPeso, weekdayName } from '@/lib/format'
import { dayQuery } from '@/lib/queries'
import { byPrice, courtsFor, isFree, notOver, opensOn, outline, tap, type Chosen, type Hour } from '@/lib/slots'
import { cn } from '@/lib/utils'
import { Button } from '@/ui/Button'
import { Choice, Piece } from '@/ui/Choice'
import { Field } from '@/ui/Field'
import { Page } from '@/ui/Page'
import { Card } from '@/ui/pieces'
import { Problem, Stale } from '@/ui/states'
import { Phone, useVenue } from './Layout'

export default function Home() {
  const venue = useVenue()
  const now = useNow(30_000)
  const [params, setParams] = useSearchParams()
  const today = dayOf(now)
  const asked = params.get('day') ?? today
  const day = asked > today && asked <= venue.last_day ? asked : today
  const query = useQuery(dayQuery(day))
  const view = query.data ?? outline(venue, day)
  const hours = notOver(view, now)
  const free = hours.filter(isFree)
  const word = dayWord((free[0] ?? hours[0])?.starts_at ?? `${day}T00:00:00Z`, now)
  const title = `Play ${word.startsWith('To') ? word.toLowerCase() : word}`
  const show = (next: Day) => setParams(next === today ? {} : { day: next }, { replace: true, preventScrollReset: true })

  return (
    <Page title={title} ready={query.isSuccess} className="player home" bar={<Who venue={venue} />} foot={<Foot venue={venue} />}>
      <h1 className="title">{title}</h1>
      {query.isError && !query.data ? (
        <Problem query={query} />
      ) : (
        <Card aria-busy={query.isPending}>
          <Days venue={venue} today={today} day={day} onChange={show} />
          <Stale query={query} />
          {free.length > 0 || query.isPending ? (
            <Slots key={day} view={view} hours={hours} waiting={query.isPending} off={query.isRefetchError} />
          ) : (
            <Full view={view} word={word} over={hours.length === 0} now={now} onShow={show} />
          )}
        </Card>
      )}
    </Page>
  )
}

function Who({ venue }: { venue: Venue }) {
  const { photo, trade_name: name } = venue
  return (
    <header className="who">
      <img
        className="print"
        data-slot="venue-photo"
        src={photo ? `/api/pictures/${photo.id}` : '/media/venue-photo.webp'}
        width={photo?.width ?? 840}
        height={photo?.height ?? 560}
        alt={photo ? `The courts of ${name}` : 'The courts at dusk, seen from above'}
        fetchPriority="high"
        // the next two pages come after the main content, so that the way on does not wait for them
        onLoad={() => void Promise.allSettled([import('./Book'), import('./Booking')])}
      />
      <div className="name bz-card bz-green">
        <span className={cn('wordmark bz-foil', name.length > 14 && 'long')}>{name}</span>
        <hr className="bz-rule" />
        <span className="imprint">Pickleball</span>
      </div>
      <nav className="mine" aria-label="Main">
        <Link to="/booking" className="bz-link inline-block py-frame">
          My booking
        </Link>
      </nav>
    </header>
  )
}

const Foot = ({ venue }: { venue: Venue }) => (
  <footer className="foot">
    <nav aria-label="About the venue">
      <Link to="/about" className="bz-link">
        Prices, rules and privacy
      </Link>
    </nav>
    {!venue.photo && <p className="small">Photo: Elm Street Park courts, City of Greenville NC, public domain.</p>}
  </footer>
)

function Days({ venue, today, day, onChange }: { venue: Venue; today: Day; day: Day; onChange: (day: Day) => void }) {
  const tomorrow = addDays(today, 1)
  const others = Array.from({ length: 29 }, (_, count) => addDays(today, count + 2)).filter((other) => other <= venue.last_day)
  const other = day > tomorrow
  return (
    <>
      <Choice
        name="day"
        label="Day"
        value={other ? 'other' : day}
        onChange={(next) => onChange(next === 'other' ? (other ? day : others[0]) : next)}
        options={[
          { value: today, text: 'Today' },
          { value: tomorrow, text: 'Tomorrow' },
          { value: 'other', text: 'Another day' },
        ]}
      />
      {other && (
        <Field as="select" label="Day" name="day" value={day} onChange={(event) => onChange(event.target.value)}>
          {others.map((date) => (
            <option key={date} value={date} disabled={!opensOn(venue, date)}>
              {shortDay(date)}
              {!opensOn(venue, date) && ', closed'}
            </option>
          ))}
        </Field>
      )}
    </>
  )
}

/** Hours, court, total and the one button. The next free hour and a free court are chosen before anything is tapped. */
function Slots({ view, hours, waiting, off }: { view: DayView; hours: Hour[]; waiting: boolean; off: boolean }) {
  const [picked, setPicked] = useState<Chosen>({ hours: [] })
  const [wanted, setWanted] = useState<string>()
  // a choice that somebody else has taken meanwhile falls back to the next free hour
  const stands = picked.hours.length > 0 && courtsFor(view, picked.hours).length > 0
  const first = hours.find(isFree)
  const chosen = stands ? picked.hours : first ? [first.starts_at] : []
  const lost = picked.hours.length > 0 && !stands
  const courts = chosen.length > 0 ? courtsFor(view, chosen) : []
  const court = courts.find((one) => String(one.id) === wanted) ?? courts[0]
  const any = wanted === 'any'
  const total = add(view.hours.filter((hour) => chosen.includes(hour.starts_at)).map((hour) => hour.price))
  const label = any ? 'Book any free court' : `Book ${court?.name ?? 'a court'}`
  const to = `/book?${new URLSearchParams({ from: chosen[0] ?? '', hours: String(chosen.length), ...(!any && court && { court: String(court.id) }) })}`

  return (
    <>
      {byPrice(hours).map((group) => (
        <div key={group.hours[0].starts_at} role="group" aria-label={`${shortPeso(group.price)} an hour`} className="grid gap-2">
          <span className="label">{shortPeso(group.price)} an hour</span>
          <div className="hours">
            {group.hours.map((hour) => (
              <HourPiece
                key={hour.starts_at}
                hour={hour}
                waiting={waiting}
                chosen={chosen.includes(hour.starts_at)}
                onClick={() => setPicked(tap(view, chosen, hour.starts_at))}
              />
            ))}
          </div>
        </div>
      ))}
      <p className="small" role="status">
        {lost ? 'Someone just took these hours. The next free one is chosen.' : (picked.note ?? 'Tap the next hour too to play longer.')}
      </p>
      <div className="grid gap-2">
        <span className="label" aria-hidden="true">
          Court
        </span>
        <Choice
          name="court"
          label="Court"
          even
          look="second"
          value={any ? 'any' : String(court?.id)}
          onChange={setWanted}
          options={[...courts.map((one) => ({ value: String(one.id), text: one.name.replace(/^Court /, ''), name: one.name })), { value: 'any', text: 'Any', name: 'Any court' }]}
        />
      </div>
      <div className="line-up">
        <span>{chosen.length > 0 && hoursLabel(chosen[0], endOf(chosen))}</span>
        <b className="heading">{chosen.length > 0 && shortPeso(total)}</b>
      </div>
      {waiting || off ? (
        <Button look="main" wide disabled={off} busy={waiting && 'Looking for free courts'}>
          {label}
        </Button>
      ) : (
        <Button look="main" wide asChild>
          <Link to={to}>{label}</Link>
        </Button>
      )}
    </>
  )
}

function HourPiece({ hour, waiting, chosen, onClick }: { hour: Hour; waiting: boolean; chosen: boolean; onClick: () => void }) {
  const [figure, half] = clockHour(hourOf(hour.starts_at)).split(' ')
  const count = hour.free_courts.length
  const state = count === 0 ? 'Full' : hour.bookable ? `${count} free` : 'Started'
  return (
    <Piece className="hour" look="second" chosen={chosen} disabled={!waiting && !isFree(hour)} aria-disabled={waiting} onClick={waiting ? undefined : onClick}>
      <b>
        {figure}
        <small>{half}</small>
      </b>
      <span>{waiting ? '\u00a0' : state}</span>
    </Piece>
  )
}

/** Nothing to choose on this day: say why, and lead to the next free hour. */
function Full({ view, word, over, now, onShow }: { view: DayView; word: string; over: boolean; now: number; onShow: (day: Day) => void }) {
  const venue = useVenue()
  const next = view.next_free_day
  const nextView = useQuery({ ...dayQuery(next ?? view.day), enabled: next !== null })
  const hour = nextView.data?.hours.find(isFree)
  const today = dayOf(now)
  const name = next && (next === addDays(today, 1) ? 'tomorrow' : next < addDays(today, 7) ? weekdayName(next) : shortDay(next))
  const why = view.closed === 'no_hours' ? `We are closed on ${weekdayName(view.day)}s` : view.closed === 'blocked' ? `All courts are closed ${word.toLowerCase()}` : over ? 'No more hours today' : `${word} is full`
  return (
    <>
      <h2 className="heading">{why}</h2>
      {next ? (
        <>
          <p>
            The next free hour is {name}
            {hour && `, ${clockHour(hourOf(hour.starts_at))}`}.
          </p>
          <Button look="main" wide onClick={() => onShow(next)}>
            Show {name}
          </Button>
        </>
      ) : (
        <p>
          There is no free hour until {shortDay(venue.last_day)}. Call us at <Phone />.
        </p>
      )}
    </>
  )
}
