import type { ComponentType } from 'react'
import type { RouteObject } from 'react-router'
import Home from './pages/Home'
import { Broken, NotFound, PlayerLayout, Waiting } from './pages/Layout'

/** A page in a file of its own. The first visit loads only what `/` shows, and players never download the staff's pages. */
const later = (load: () => Promise<{ default: ComponentType }>) => async () => ({ Component: (await load()).default })

/** The Navigation table of DESIGN.md. web/routes.txt lists the same addresses for the checks. */
export const routes: RouteObject[] = [
  {
    ErrorBoundary: Broken,
    HydrateFallback: Waiting,
    children: [
      {
        Component: PlayerLayout,
        children: [
          { path: '/', Component: Home },
          { path: '/book', lazy: later(() => import('./pages/Book')) },
          { path: '/booking', lazy: later(() => import('./pages/Booking')) },
          { path: '/about', lazy: later(() => import('./pages/About')) },
        ],
      },
      { path: '/staff/sign-in', lazy: later(() => import('./pages/staff/SignIn')) },
      { path: '/staff/password', lazy: later(() => import('./pages/staff/Password')) },
      { path: '/staff/first', lazy: later(() => import('./pages/staff/First')) },
      {
        lazy: later(() => import('./pages/staff/Layout')),
        children: [
          { path: '/staff', lazy: later(() => import('./pages/staff/Desk')) },
          { path: '/staff/check-in', lazy: later(() => import('./pages/staff/CheckIn')) },
          { path: '/staff/bookings', lazy: later(() => import('./pages/staff/Bookings')) },
          { path: '/staff/bookings/:code', lazy: later(() => import('./pages/staff/BookingRecord')) },
          { path: '/staff/to-settle', lazy: later(() => import('./pages/staff/ToSettle')) },
          { path: '/staff/money', lazy: later(() => import('./pages/staff/Money')) },
          { path: '/staff/settings', lazy: later(() => import('./pages/staff/Settings')) },
          { path: '/staff/setup', lazy: later(() => import('./pages/staff/Setup')) },
          { path: '/staff/venues', lazy: later(() => import('./pages/staff/Venues')) },
          { path: '/staff/bir', lazy: later(() => import('./pages/staff/Bir')) },
          { path: '/staff/log', lazy: later(() => import('./pages/staff/Log')) },
          { path: '/staff/privacy', lazy: later(() => import('./pages/staff/Privacy')) },
        ],
      },
      { path: '*', Component: NotFound },
    ],
  },
]
