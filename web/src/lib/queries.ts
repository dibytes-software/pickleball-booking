import { QueryCache, QueryClient, queryOptions } from '@tanstack/react-query'
import type { Day, DayView, Me, PlayerBooking, Venue } from './api'
import { serverNow } from './clock'
import { dayOf } from './format'
import { api, type ApiError } from './http'

const worthAnotherTry = (failures: number, error: ApiError) => failures < 1 && (error.status === 0 || error.status >= 500)

declare module '@tanstack/react-query' {
  interface Register {
    defaultError: ApiError // http.ts throws nothing else
  }
}

// 'always': a lost connection is a failure that the page can show, not a question that waits in silence.
// Answers live in memory only and are gone when the page is closed.
export const queryClient = new QueryClient({
  // signed out meanwhile: the staff's layout notices and leads to the sign-in page
  queryCache: new QueryCache({
    onError: (error, { queryKey }) => {
      if (error.status === 401 && queryKey[0] !== 'me') void queryClient.invalidateQueries({ queryKey: ['me'] })
    },
  }),
  defaultOptions: {
    queries: { networkMode: 'always', refetchOnReconnect: true, retry: worthAnotherTry, retryDelay: 1000 },
    mutations: { networkMode: 'always' },
  },
})

export const venueQuery = queryOptions({
  queryKey: ['venue'],
  queryFn: () => api<Venue>('/api/venue'),
  staleTime: 5 * 60_000,
})

export const dayQuery = (day: Day) =>
  queryOptions({
    queryKey: ['day', day],
    queryFn: () => api<DayView>(`/api/days/${day}`),
    refetchInterval: 20_000,
    enabled: () => day >= dayOf(serverNow()), // the server refuses a day that is over, as on a page left open overnight
  })

export const bookingQuery = (secret: string) =>
  queryOptions({
    queryKey: ['booking', secret],
    queryFn: () => api<PlayerBooking>('/api/booking', { as: `Booking ${secret}` }),
    refetchInterval: 5000,
  })

export const meQuery = queryOptions({
  queryKey: ['me'],
  queryFn: () => api<Me>('/api/staff/me', { background: true }),
  staleTime: 60_000,
})
