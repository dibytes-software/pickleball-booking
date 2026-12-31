import type { MoneyDay, Page as Rows, Success } from '../src/lib/api'
import { me, problem, venue } from './fixtures'
import { type Api, never, noConnection, refuse } from './harness'
import { screens, type State } from './look'
import { carla, line } from './owner.fixtures'

/** The closing totals of the test venue on Wednesday 3 March. */
const day = (changes: Partial<MoneyDay> = {}): MoneyDay => ({
  day: '2027-03-03',
  methods: [
    { method: 'cash', came_in: '1500.00', went_out: '0.00' },
    { method: 'gcash', came_in: '685.71', went_out: '400.00' },
    { method: 'maya', came_in: '320.00', went_out: '0.00' },
    { method: 'bank', came_in: '0.00', went_out: '0.00' },
  ],
  came_in: '2505.71',
  went_out: '400.00',
  net: '2105.71',
  ...changes,
})
const missing = (rows = [
  line('Ana Reyes', '2027-03-03', 7),
  line('Maria Consolacion Villanueva-Bautista', '2027-03-03', 12, { code: 'MB3-9QT', total: '1200.00' }),
  line('Leo Cruz', '2027-03-06', 8, { code: 'LC8-2PX', total: '450.00' }),
], next: string | null = null): Rows<unknown> => ({ rows, next })
const success = (values: [string, boolean | null][] = [['0', true], ['90%', true], ['3', false], ['60%', true]]): Success => ({
  from: '2027-03-01',
  to: '2027-03-03',
  numbers: (['no_double_booking', 'decided_in_time', 'without_number', 'booked_online'] as const).map((name, at) => ({
    name,
    value: values[at][0],
    goal: ['0', '9 of 10 or better', '0', 'more than half'][at],
    reached: values[at][1],
  })),
})

const answers = (more: Record<string, object> = {}) => (api: Api) => {
  const all: Record<string, object> = {
    'GET /api/venue': venue(),
    'GET /api/staff/me': carla(),
    'GET /api/staff/money/2027-03-03': day(),
    'GET /api/staff/paper-missing': missing(),
    'GET /api/staff/success': success(),
    ...more,
  }
  for (const [name, answer] of Object.entries(all)) api.on(name, answer)
}

const states: State[] = [
  { name: 'money', path: '/staff/money', prepare: answers(), says: 'Payments checked within 10 minutes' },
  { name: 'money-clerk', path: '/staff/money', prepare: answers({ 'GET /api/staff/me': me() }), says: 'Missing paper numbers' },
  {
    name: 'money-quiet-day',
    path: '/staff/money?day=2027-03-01&period=90d',
    prepare: answers({
      'GET /api/staff/money/2027-03-01': day({ day: '2027-03-01', methods: day().methods.map(({ method }) => ({ method, came_in: '0.00', went_out: '0.00' })), came_in: '0.00', went_out: '0.00', net: '0.00' }),
      'GET /api/staff/paper-missing': missing([]),
      'GET /api/staff/success': success([['0', true], ['nothing to count yet', null], ['0', true], ['nothing to count yet', null]]),
    }),
    says: 'None. Every paid booking has its invoice number.',
  },
  {
    name: 'money-more-out-than-in',
    path: '/staff/money',
    prepare: answers({
      'GET /api/staff/money/2027-03-03': day({
        methods: day().methods.map((one) => (one.method === 'cash' ? { ...one, came_in: '88400.00' } : one.method === 'gcash' ? { ...one, went_out: '112400.00' } : one)),
        came_in: '89405.71',
        went_out: '112400.00',
        net: '-22994.29',
      }),
    }),
    says: '-₱22,994.29',
  },
  {
    name: 'money-number-used',
    path: '/staff/money',
    prepare: answers({
      'POST /api/staff/bookings/KT7-42Q/paper-number': () => refuse(409, problem('number_used', 'Paper invoice 000123 already belongs to another booking.')),
    }),
    open: async (page) => {
      await page.getByLabel(/^Paper number for Ana Reyes/).fill('000123')
      await page.keyboard.press('Enter')
    },
    says: 'already belongs to another booking',
  },
  {
    name: 'money-number-saved',
    path: '/staff/money',
    prepare: answers({ 'POST /api/staff/bookings/KT7-42Q/paper-number': {} }),
    open: async (page) => {
      await page.getByLabel(/^Paper number for Ana Reyes/).fill('000124')
      await page.keyboard.press('Enter')
    },
    says: '000124 is saved for Ana Reyes.',
  },
  {
    name: 'money-download-failed',
    path: '/staff/money',
    prepare: answers({ 'GET /api/staff/downloads/sales.csv': noConnection }),
    open: (page) => page.getByRole('button', { name: 'Download Sales' }).click(),
    says: 'No connection. Check it and try again.',
  },
  {
    name: 'money-code',
    path: '/staff/money',
    prepare: answers({ 'GET /api/staff/downloads/discounts.csv': () => refuse(403, problem('code_needed', 'Please type the code from your authenticator app.')) }),
    open: (page) => page.getByRole('button', { name: 'Download Discount sales' }).click(),
    says: /^This list needs your second step/,
  },
  { name: 'money-loading', path: '/staff/money', prepare: answers({ 'GET /api/staff/money/2027-03-03': never, 'GET /api/staff/paper-missing': never, 'GET /api/staff/success': never }), says: 'Four goals' },
  {
    name: 'money-no-connection',
    path: '/staff/money',
    prepare: answers({ 'GET /api/staff/money/2027-03-03': noConnection, 'GET /api/staff/paper-missing': noConnection }),
    open: (page) => page.clock.runFor(2000),
    says: 'We could not load this',
  },
]

screens(states)
