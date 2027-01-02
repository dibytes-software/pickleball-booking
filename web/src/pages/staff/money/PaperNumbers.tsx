import { useInfiniteQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { Link } from 'react-router'
import { z } from 'zod'
import type { BookingLine, Day, PaperNumberRequest } from '@/lib/api'
import { peso, when } from '@/lib/format'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { useForm } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { Loading, Problem, Stale } from '@/ui/states'
import { More } from '../record/More'
import { listQuery } from '../record/queries'

const LIST = listQuery<BookingLine>('paper-missing', '/api/staff/paper-missing')
const NUMBER = z.object({
  number: z
    .string()
    .trim()
    .regex(/^[a-z\d-]{1,20}$/i, 'Type the number on the paper invoice, 1 to 20 letters, digits and dashes.'),
})

/** Paid bookings without an invoice number. The numbers are typed one after the other: Enter saves one and goes on. */
export function PaperNumbers({ today }: { today: Day }) {
  const client = useQueryClient()
  const list = useInfiniteQuery(LIST)
  const rows = list.data?.pages.flatMap((page) => page.rows) ?? []
  const [date, setDate] = useState(today)
  const [said, setSaid] = useState('')
  const title = useRef<HTMLHeadingElement>(null)
  const saved = (booking: BookingLine, number: string, line: HTMLElement | null) => {
    setSaid(`${number} is saved for ${booking.name}.`)
    const next = line?.nextElementSibling ?? line?.previousElementSibling
    ;(next?.querySelector('input') ?? title.current)?.focus()
    const others = ({ code }: BookingLine) => code !== booking.code
    client.setQueryData(LIST.queryKey, (now) => now && { ...now, pages: now.pages.map((page) => ({ ...page, rows: page.rows.filter(others) })) })
    // A page that is on its way would bring the line back with it: it was added to the lines of before.
    if (!rows.some(others) || client.isFetching({ queryKey: LIST.queryKey })) void client.invalidateQueries({ queryKey: LIST.queryKey })
  }
  if (list.isPending) return <Loading on="cream" />
  if (!list.data) return <Problem query={list} quiet />
  return (
    <Card on="cream">
      <h2 className="heading" ref={title} tabIndex={-1}>
        Missing paper numbers
      </h2>
      <Stale query={list} />
      {rows.length === 0 ? (
        <p>{list.hasNextPage ? 'These are done. The next ones are on their way.' : 'None. Every paid booking has its invoice number.'}</p>
      ) : (
        <>
          <p>These bookings are paid and still need the number of their paper invoice. Enter saves a number and goes on to the next one.</p>
          <div className="bz-field paper-date">
            <label className="label" htmlFor="paper-date">
              Date on the paper invoices
            </label>
            <input id="paper-date" type="date" max={today} value={date} onChange={(event) => setDate(event.target.value || today)} />
          </div>
          <ul className="lines">
            {rows.map((booking) => (
              <Line key={booking.code} booking={booking} date={date} onSaved={saved} />
            ))}
          </ul>
          <More query={list} />
        </>
      )}
      <p role="status" className="empty:hidden">
        {said}
      </p>
    </Card>
  )
}

function Line({ booking, date, onSaved }: { booking: BookingLine; date: Day; onSaved: (booking: BookingLine, number: string, line: HTMLElement | null) => void }) {
  const { ref, errors, mark, read } = useForm(NUMBER)
  const send = useSend({ onError: (error) => mark({ number: error.fields.number ?? error.fields.date ?? error.message }) })
  const id = `paper-${booking.code}`
  const line = when(booking.slot.starts_at, booking.slot.ends_at)
  return (
    <li>
      <form
        ref={ref}
        noValidate
        className="paper-line"
        onSubmit={(event) => {
          event.preventDefault()
          const typed = read()
          if (!typed || send.isPending) return
          const body: PaperNumberRequest = { ...typed, date }
          send.mutate(
            { path: `/api/staff/bookings/${booking.code}/paper-number`, body },
            { onSuccess: () => onSaved(booking, typed.number, ref.current?.closest('li') ?? null) },
          )
        }}
      >
        <p className="min-w-0">
          <Link className="bz-link" to={`/staff/bookings/${booking.code}`}>
            {booking.name}
          </Link>
          <span className="block small">{line}</span>
        </p>
        <span className="amount">{peso(booking.total)}</span>
        <span className="bz-field">
          <span className="label" aria-hidden="true">
            Paper number
          </span>
          <input
            name="number"
            autoComplete="off"
            aria-label={`Paper number for ${booking.name}, ${line}`}
            aria-invalid={errors.number ? true : undefined}
            aria-describedby={errors.number && id}
          />
        </span>
        <Button type="submit" busy={send.isPending && 'Saving'} aria-label={send.isPending ? undefined : `Save the number for ${booking.name}`}>
          Save
        </Button>
        {errors.number && (
          <p className="small wrong" id={id}>
            {errors.number}
          </p>
        )}
      </form>
    </li>
  )
}
