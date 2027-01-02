import { dayView, fullDay, NOW, TODAY, tonight, venue } from './fixtures'
import { never, noConnection } from './harness'
import { screens } from './look'

const today = `GET /api/days/${TODAY}`
const closed = { now: NOW, open: false, test_copy: false, home: false, no_owner: false, trade_name: 'Sample Venue' }

screens([
  {
    name: 'home',
    path: '/',
    prepare: (api) => api.on('GET /api/venue', venue()).on(today, tonight()),
    says: 'Book Court 2',
  },
  {
    name: 'home-morning-long-name',
    path: '/',
    prepare: (api) => {
      const now = '2027-03-02T22:10:00Z'
      const day = dayView(TODAY)
      const hours = day.hours.map((hour) => (hour.starts_at > now ? { ...hour, bookable: true, free_courts: [1, 2, 3, 4, 5] } : hour))
      api.on('GET /api/venue', venue({ now, trade_name: 'Smash Point Pickleball Club of Quezon City' }))
      api.on(today, { ...day, now, hours })
    },
    says: 'Smash Point Pickleball Club of Quezon City',
  },
  {
    name: 'home-loading',
    path: '/',
    prepare: (api) => api.on('GET /api/venue', venue()).on(today, never),
    says: 'Looking for free courts',
  },
  {
    name: 'home-full',
    path: '/',
    prepare: (api) => api.on('GET /api/venue', venue()).on(today, fullDay()).on('GET /api/days/2027-03-06', dayView('2027-03-06', { 6: [], 7: [], 8: [] })),
    says: 'The next free hour is Saturday, 9 AM.',
  },
  {
    name: 'home-another-day',
    path: '/?day=2027-03-06',
    prepare: (api) => api.on('GET /api/venue', venue()).on('GET /api/days/2027-03-06', dayView('2027-03-06')).on(today, tonight()),
    says: '₱450 an hour',
  },
  {
    name: 'home-no-connection',
    path: '/',
    prepare: (api) => api.on('GET /api/venue', venue()).on(today, noConnection),
    says: 'We could not load this',
  },
  {
    name: 'home-stale',
    path: '/',
    prepare: (api) => {
      let asked = 0
      api.on('GET /api/venue', venue()).on(today, () => (asked++ === 0 ? tonight() : noConnection()))
    },
    open: async (page) => {
      await page.getByText('Book Court 2').waitFor()
      await page.clock.runFor(25_000)
    },
    says: /^No connection\. Last updated 5:15 PM\.$/,
  },
  {
    name: 'first-venue-not-open',
    path: '/',
    prepare: (api) => api.on('GET /api/venue', { ...closed, home: true }),
    says: 'Sign in and start',
  },
  {
    name: 'first-venue-without-owner',
    path: '/',
    prepare: (api) => api.on('GET /api/venue', { ...closed, home: true, no_owner: true, trade_name: '' }),
    says: 'Make the first account',
  },
  {
    name: 'client-not-open',
    path: '/',
    prepare: (api) => api.on('GET /api/venue', closed),
    says: 'Sample Venue is being set up',
  },
  {
    name: 'client-without-owner',
    path: '/',
    prepare: (api) => api.on('GET /api/venue', { ...closed, no_owner: true, trade_name: '' }),
    says: 'Open the link that you were given',
  },
  {
    name: 'not-found',
    path: '/nothing-here',
    prepare: () => {},
    says: 'There is no page here',
  },
])
