import { venue } from './fixtures'
import { never, noConnection } from './harness'
import { screens } from './look'

screens([
  { name: 'about', path: '/about', prepare: (api) => api.on('GET /api/venue', venue()), says: 'Call the venue, 0917 000 0000' },
  {
    name: 'about-closed-on-monday-numbered-certificate',
    path: '/about',
    prepare: (api) =>
      api.on('GET /api/venue', venue({
        trade_name: 'Smash Point Pickleball Club of Quezon City',
        opening_hours: venue().opening_hours.filter((open) => open.weekday !== 1),
        certificate: { picture_id: null, number: 'OCN-0000-SAMPLE' },
      })),
    says: 'Number OCN-0000-SAMPLE',
  },
  { name: 'about-loading', path: '/about', prepare: (api) => api.on('GET /api/venue', never), says: 'Loading' },
  { name: 'about-no-connection', path: '/about', prepare: (api) => api.on('GET /api/venue', noConnection), says: 'We could not load this' },
])
