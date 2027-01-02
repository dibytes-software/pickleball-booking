import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useLayoutEffect, type ReactNode } from 'react'
import { Link, Navigate, NavLink, Outlet, ScrollRestoration, useLocation, useNavigate, useOutletContext } from 'react-router'
import type { Me } from '@/lib/api'
import { meQuery, venueQuery } from '@/lib/queries'
import { useSend } from '@/lib/send'
import { Page, TestCopy } from '@/ui/Page'
import { Problem } from '@/ui/states'
import '@/styles/desk.css'
import { Waiting } from '../Layout'
import { SURE } from './LeaveGuard'
import { forget, restoreLast } from './offline'

/** Every page behind the sign-in. Whoever is not signed in goes to the sign-in page, which finds the way back in
 *  `useLocation().state.from`. */
export default function StaffLayout() {
  const here = useLocation()
  const client = useQueryClient()
  const me = useQuery(meQuery)
  const out = me.error?.status === 401
  const lost = me.error?.status === 0 && !me.data
  useLayoutEffect(() => {
    if (lost) restoreLast(client)
    // Only when this page has gone. Earlier it would forget that nobody is signed in, ask again and lead away again,
    // perhaps after the person has gone on.
    return out ? () => forget(client) : undefined
  }, [out, lost, client])
  if (out) return <Navigate to="/staff/sign-in" replace state={{ from: here.pathname + here.search }} />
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

/** A page of the staff: <StaffPage title="Money">. `beside` stands at the right end of the bar, such as the scan field.
 *  `inSettings` marks "Settings" in the bar, also on a page that is only reached from there. */
export function StaffPage({ title, beside, inSettings, children }: { title: string; beside?: ReactNode; inSettings?: true; children: ReactNode }) {
  const me = useMe()
  const { pathname } = useLocation()
  const venue = useQuery(venueQuery)
  const onlyVenues = me.home && me.role === 'owner' && (me.setup_missing.length > 0 || venue.data?.open === false) // no bookings here, so nothing at the desk
  const bar = (
    <nav className="top" aria-label="Main">
      {venue.data?.trade_name && (
        <NavLink to={onlyVenues ? '/staff/venues' : '/staff'} end className="wordmark bz-foil">
          {venue.data.trade_name}
        </NavLink>
      )}
      <div className="links">
        {onlyVenues ? (
          <NavLink to="/staff/venues">Venues</NavLink>
        ) : (
          <>
            <NavLink to="/staff" end>
              Desk
            </NavLink>
            <NavLink to="/staff/check-in">Check-in</NavLink>
            <NavLink to="/staff/bookings">Bookings</NavLink>
            <NavLink to="/staff/to-settle">To settle</NavLink>
            <NavLink to="/staff/money">Money</NavLink>
          </>
        )}
      </div>
      {/* outside the links: on a phone it stands in the first row, in the place of the name, and the pages fit into one more */}
      {me.role === 'owner' && (
        <Link to="/staff/settings" aria-current={pathname === '/staff/settings' ? 'page' : inSettings && !(onlyVenues && pathname === '/staff/venues') ? true : undefined}>
          Settings
        </Link>
      )}
      <span className="flex items-center gap-frame">
        {beside}
        <span className={me.role === 'owner' ? 'max-[600px]:hidden' : undefined}>{me.name}</span>
        <SignOut />
      </span>
    </nav>
  )
  return (
    <Page title={title} className="staff" bar={bar}>
      {children}
    </Page>
  )
}

function SignOut() {
  const navigate = useNavigate()
  const client = useQueryClient()
  const send = useSend<void>({
    onSuccess: async () => {
      await navigate('/staff/sign-in', { replace: true, state: SURE })
      forget(client)
    },
  })
  return (
    <button type="button" className="bz-link" onClick={() => send.mutate({ path: '/api/staff/sign-out' })}>
      {send.isPending ? 'Signing out' : send.isError ? 'Not signed out, try again' : 'Sign out'}
    </button>
  )
}
