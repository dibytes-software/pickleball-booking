import type { ComponentType } from 'react'
import type { RouteObject } from 'react-router'
import About from './pages/About'
import Book from './pages/Book'
import Booking from './pages/Booking'
import Home from './pages/Home'
import { Broken, NotFound, PlayerLayout, Waiting } from './pages/Layout'

/** A page of the staff. It is a file of its own that players never download. */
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
          { path: '/book', Component: Book },
          { path: '/booking', Component: Booking },
          { path: '/about', Component: About },
        ],
      },
      { path: '/staff/sign-in', lazy: later(() => import('./pages/staff/SignIn')) },
      { path: '/staff/password', lazy: later(() => import('./pages/staff/Password')) },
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
          { path: '/staff/bir', lazy: later(() => import('./pages/staff/Bir')) },
          { path: '/staff/log', lazy: later(() => import('./pages/staff/Log')) },
          { path: '/staff/privacy', lazy: later(() => import('./pages/staff/Privacy')) },
        ],
      },
      { path: '*', Component: NotFound },
    ],
  },
]
