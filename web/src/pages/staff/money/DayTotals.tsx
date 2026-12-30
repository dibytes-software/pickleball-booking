import { useQuery } from '@tanstack/react-query'
import type { Day, MoneyDay } from '@/lib/api'
import { toServerTime } from '@/lib/clock'
import { addDays, METHODS, minus, peso, shortDay, time } from '@/lib/format'
import { api } from '@/lib/http'
import { Button } from '@/ui/Button'
import { Table } from '@/ui/pieces'
import { Loading, Problem, Stale } from '@/ui/states'

/** What came in and went out on one day, by the way it was paid, to compare with the drawer and the wallets. */
export function DayTotals({ day, today, show }: { day: Day; today: Day; show: (day: Day) => void }) {
  const totals = useQuery({ queryKey: ['money', day], queryFn: () => api<MoneyDay>(`/api/staff/money/${day}`) })
  return (
    <section className="grid content-start gap-frame" aria-labelledby="day">
      <div className="line-up flex-wrap">
        <h2 className="heading" id="day" aria-live="polite">
          {shortDay(day)}
          {day === today && ', today'}
        </h2>
        <div className="flex flex-wrap items-center gap-2">
          <Button onClick={() => show(addDays(day, -1))}>Day before</Button>
          <Button onClick={() => show(addDays(day, 1))} disabled={day === today}>
            Day after
          </Button>
          <span className="bz-field">
            <input type="date" aria-label="Go to a day" max={today} value={day} onChange={(event) => event.target.value && show(event.target.value)} />
          </span>
        </div>
      </div>
      {totals.data ? (
        <>
          <Stale query={totals} />
          <Table caption={`Money on ${shortDay(day)}`}>
            <thead>
              <tr>
                <th scope="col">Paid by</th>
                <th scope="col" className="num">
                  Came in
                </th>
                <th scope="col" className="num">
                  Went out
                </th>
                <th scope="col" className="num">
                  Net
                </th>
              </tr>
            </thead>
            <tbody>
              {totals.data.methods.map(({ method, came_in, went_out }) => (
                <tr key={method}>
                  <th scope="row">{METHODS[method]}</th>
                  <td className="num">{peso(came_in)}</td>
                  <td className="num">{peso(went_out)}</td>
                  <td className="num">{peso(minus(came_in, went_out))}</td>
                </tr>
              ))}
              <tr className="all">
                <th scope="row">All</th>
                <td className="num">{peso(totals.data.came_in)}</td>
                <td className="num">{peso(totals.data.went_out)}</td>
                <td className="num">{peso(totals.data.net)}</td>
              </tr>
            </tbody>
          </Table>
          <p className="small">
            {day === today ? `As of ${time(toServerTime(totals.dataUpdatedAt))}. ` : ''}Payments count on the day the money arrived, refunds on the day they were sent.
          </p>
        </>
      ) : totals.isError ? (
        <Problem query={totals} />
      ) : (
        <Loading on="cream" />
      )}
    </section>
  )
}
