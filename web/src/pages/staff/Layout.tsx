import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import { Link, Navigate, NavLink, Outlet, ScrollRestoration, useLocation, useOutletContext } from 'react-router'
import type { Me } from '@/lib/api'
import type { ApiError } from '@/lib/http'
import { meQuery, venueQuery } from '@/lib/queries'
import { Page, TestCopy } from '@/ui/Page'
import { Problem } from '@/ui/states'
import { Waiting } from '../Layout'

/** Every page behind the sign-in. Whoever is not signed in goes to the sign-in page, which finds the way back in
 *  `useLocation().state.from`. */
export default function StaffLayout() {
  const here = useLocation()
  const me = useQuery(meQuery)
  if ((me.error as ApiError | null)?.status === 401) return <Navigate to="/staff/sign-in" replace state={{ from: here.pathname + here.search }} />
  if (me.isPending) return <Waiting />
  if (!me.data) {
    return (
      <Page title="No connection">
        <Problem query={me} first />
      </Page>
    )
  }
  if (me.data.password_due) return <Navigate to="/staff/password" replace />
  return (
    <>
      {me.data.test_copy && <TestCopy />}
      <ScrollRestoration />
      <Outlet context={me.data} />
    </>
  )
}

export const useMe = () => useOutletContext<Me>()

/** A page of the staff: <StaffPage title="Money">. `beside` stands at the right end of the bar, such as the scan field. */
export function StaffPage({ title, beside, children }: { title: string; beside?: ReactNode; children: ReactNode }) {
  const me = useMe()
  const venue = useQuery(venueQuery)
  const bar = (
    <nav className="top" aria-label="Main">
      {venue.data?.trade_name && (
        <Link to="/staff" className="wordmark bz-foil">
          {venue.data.trade_name}
        </Link>
      )}
      <NavLink to="/staff" end>
        Desk
      </NavLink>
      <NavLink to="/staff/check-in">Check-in</NavLink>
      <NavLink to="/staff/bookings">Bookings</NavLink>
      <NavLink to="/staff/to-settle">To settle</NavLink>
      <NavLink to="/staff/money">Money</NavLink>
      {me.role === 'owner' && <NavLink to="/staff/settings">Settings</NavLink>}
      <span className="flex items-center gap-3">
        {beside}
        {me.name}
      </span>
    </nav>
  )
  return (
    <Page title={title} className="staff" bar={bar}>
      {children}
    </Page>
  )
}
