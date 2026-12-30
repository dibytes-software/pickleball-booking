import { useQuery } from '@tanstack/react-query'
import type { Success } from '@/lib/api'
import { shortDay } from '@/lib/format'
import { api } from '@/lib/http'
import { Choice } from '@/ui/Choice'
import { Card, Mark } from '@/ui/pieces'
import { Loading, Problem, Stale } from '@/ui/states'

export type Period = 'month' | '90d'

const NAMES: Record<Success['numbers'][number]['name'], string> = {
  no_double_booking: 'Court hours sold twice',
  decided_in_time: 'Payments checked within 10 minutes',
  without_number: 'Paid bookings without an invoice number',
  booked_online: 'Bookings that players made online',
}

/** The four numbers that say whether the app does what it was made for. The server counts and judges them. */
export function Goals({ period, show }: { period: Period; show: (period: Period) => void }) {
  const success = useQuery({ queryKey: ['success', period], queryFn: () => api<Success>(`/api/staff/success?period=${period}`) })
  return (
    <section className="grid content-start gap-frame" aria-labelledby="goals">
      <div className="line-up flex-wrap">
        <h2 className="heading" id="goals">
          Four goals
        </h2>
        <Choice
          name="period"
          label="Period"
          value={period}
          onChange={show}
          options={[
            { value: 'month', text: 'This month' },
            { value: '90d', text: 'Last 90 days' },
          ]}
        />
      </div>
      {success.data ? (
        <Card on="green">
          <Stale query={success} />
          <p className="small">
            {shortDay(success.data.from)} to {shortDay(success.data.to)}
          </p>
          <ul className="goals">
            {success.data.numbers.map(({ name, value, goal, reached }) => (
              <li key={name}>
                <span className="label">{NAMES[name]}</span>
                <span className="figure">{reached === null ? 'None yet' : value}</span>
                <span className="small">Goal: {goal}</span>
                <span>
                  <Mark>{reached === null ? 'Nothing to count yet' : reached ? 'Reached' : 'Not reached'}</Mark>
                </span>
              </li>
            ))}
          </ul>
        </Card>
      ) : success.isError ? (
        <Problem query={success} />
      ) : (
        <Loading on="green" />
      )}
    </section>
  )
}
