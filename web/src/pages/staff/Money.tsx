import { useSearchParams } from 'react-router'
import { serverNow } from '@/lib/clock'
import { dayOf } from '@/lib/format'
import '@/styles/owner.css'
import { StaffPage, useMe } from './Layout'
import { DayTotals } from './money/DayTotals'
import { Downloads } from './money/Downloads'
import { Goals } from './money/Goals'
import { PaperNumbers } from './money/PaperNumbers'

/** Closing the day: the totals and the missing paper numbers. For the owner also the goals and the bookkeeper's lists. */
export default function Money() {
  const me = useMe()
  const [search, setSearch] = useSearchParams()
  const today = dayOf(serverNow())
  const asked = search.get('day') ?? ''
  const day = /^\d{4}-\d\d-\d\d$/.test(asked) && !Number.isNaN(Date.parse(asked)) && asked <= today ? asked : today
  const show = (name: 'day' | 'period', value: string) =>
    setSearch((before) => {
      const next = new URLSearchParams(before)
      next.set(name, value)
      return next
    })
  return (
    <StaffPage title="Money">
      <h1 className="heading">Money</h1>
      <div className="money">
        <DayTotals day={day} today={today} show={(next) => show('day', next)} />
        <PaperNumbers today={today} />
        {me.role === 'owner' && (
          <>
            <Goals period={search.get('period') === '90d' ? '90d' : 'month'} show={(period) => show('period', period)} />
            <Downloads today={today} />
          </>
        )}
      </div>
    </StaffPage>
  )
}
