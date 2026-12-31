import type { Page } from '@playwright/test'
import type { Bir, LogLine, Page as Rows, PersonDeleted, PersonFound } from '../src/lib/api'
import { me, problem, venue } from './fixtures'
import { type Api, never, noConnection, refuse } from './harness'
import { screens, type State } from './look'
import { carla, line, settings } from './owner.fixtures'

const owner = (answers: Record<string, object>) => (api: Api) => {
  api.on('GET /api/venue', venue()).on('GET /api/staff/me', carla()).on('GET /api/staff/settings', settings())
  for (const [name, answer] of Object.entries(answers)) api.on(name, answer)
}
const press = (name: string) => (page: Page) => page.getByRole('button', { name, exact: true }).click()

const bir = (changes: Partial<Bir> = {}): Bir => ({
  certificate_number: null,
  certificate_date: null,
  permit_number: null,
  permit_date: null,
  range_from: 1,
  range_to: 999_999,
  last_invoice: 0,
  last_credit_memo: 0,
  invoices_since: null,
  ...changes,
})
const approved = { certificate_number: 'AC_000_032027_000123', certificate_date: '2027-02-15', permit_number: 'PTU-2027-000456', permit_date: '2027-02-26' }

const birStates: State[] = [
  { name: 'bir-missing', path: '/staff/bir', prepare: owner({ 'GET /api/staff/bir': bir({ certificate_number: approved.certificate_number, certificate_date: approved.certificate_date }) }), says: 'Then you can start.' },
  { name: 'bir-ready', path: '/staff/bir', prepare: owner({ 'GET /api/staff/bir': bir(approved) }), says: 'This cannot be taken back.' },
  { name: 'bir-no-yes', path: '/staff/bir', prepare: owner({ 'GET /api/staff/bir': bir(approved) }), open: press('Start emailed invoices'), says: 'Tick the box when the numbers above are right.' },
  {
    name: 'bir-start-code',
    path: '/staff/bir',
    prepare: owner({ 'GET /api/staff/bir': bir(approved), 'PUT /api/staff/bir': refuse(403, problem('code_needed', 'Please type the code from your authenticator app.')) }),
    open: async (page) => {
      await page.getByLabel(/^Yes, the BIR has approved/).check()
      await press('Start emailed invoices')(page)
    },
    says: 'This change needs your second step',
  },
  {
    name: 'bir-wrong-fields',
    path: '/staff/bir',
    prepare: owner({ 'GET /api/staff/bir': bir() }),
    open: async (page) => {
      await page.getByLabel('Permit number').fill('4')
      await page.getByLabel('Last invoice number').fill('one million')
      await press('Save numbers')(page)
    },
    says: 'Type the number as it stands on the paper',
  },
  { name: 'bir-started', path: '/staff/bir', prepare: owner({ 'GET /api/staff/bir': bir({ ...approved, last_invoice: 412, last_credit_memo: 7, invoices_since: '2027-03-01T02:00:00Z' }) }), says: 'Emailed invoices are on' },
  { name: 'bir-loading', path: '/staff/bir', prepare: owner({ 'GET /api/staff/bir': never }), says: 'BIR papers and numbers' },
  { name: 'bir-no-connection', path: '/staff/bir', prepare: owner({ 'GET /api/staff/bir': noConnection }), open: (page) => page.clock.runFor(2000), says: 'We could not load this' },
  { name: 'bir-clerk', path: '/staff/bir', prepare: (api) => { owner({})(api); api.on('GET /api/staff/me', me()) }, says: 'Only the owner can open this page' },
]

const entry = (id: number, at: string, who: string, sentence: string, changes: Partial<LogLine> = {}): LogLine => ({ id, at, who, action: 'payment.approved', sentence, code: null, old_value: null, new_value: null, reason: null, ...changes })
const log: Rows<LogLine> = {
  rows: [
    entry(90, '2027-03-03T09:12:00Z', 'Ben', 'Payment approved: amount ₱685.71, method gcash', { code: 'KT7-42Q' }),
    entry(89, '2027-03-03T08:40:00Z', 'Ben', 'Payment rejected: reference number 1234 567 890123', { code: 'MB3-9QT', reason: 'The reference number is not in our GCash history.' }),
    entry(88, '2027-03-03T08:02:00Z', 'player', 'Proof sent', { code: 'MB3-9QT' }),
    entry(87, '2027-03-02T11:30:00Z', 'Carla', 'Price changed: weekday 7 PM from ₱400.00 to ₱420.00, weekday 8 PM from ₱400.00 to ₱420.00'),
    entry(86, '2027-03-02T10:05:00Z', 'Maria Consolacion', 'Booking moved: court from Court 1 to Court 2, hours from Wed 3 Mar, 7 to 8 PM to Wed 3 Mar, 8 to 9 PM', { code: 'LC8-2PX' }),
    entry(85, '2027-03-01T19:00:00Z', 'system', 'Clean up done: bookings 3'),
  ],
  next: '85',
}
const logStates: State[] = [
  { name: 'log', path: '/staff/log', prepare: owner({ 'GET /api/staff/log': log }), says: 'Payment approved' },
  { name: 'log-filtered', path: '/staff/log?from=2027-03-01&to=2027-03-03&who=Ben&action=payment&after=91', prepare: owner({ 'GET /api/staff/log': { rows: log.rows.slice(0, 2), next: null } }), says: 'Newest' },
  { name: 'log-nothing-found', path: '/staff/log?who=Ramon', prepare: owner({ 'GET /api/staff/log': { rows: [], next: null } }), says: 'Choose other days, another person or another kind.' },
  { name: 'log-loading', path: '/staff/log', prepare: owner({ 'GET /api/staff/log': never }), says: 'Activity log' },
  { name: 'log-no-connection', path: '/staff/log', prepare: owner({ 'GET /api/staff/log': noConnection }), open: (page) => page.clock.runFor(2000), says: 'We could not load this' },
]

const stays = [
  'The name on 2 bookings, with invoices and receipts, until Thu 31 Dec 2037. The tax rules ask for it.',
  'The activity log for 10 years, with email addresses and mobile numbers shortened.',
]
const found: PersonFound = { bookings: [line('Ana Reyes', '2027-03-06', 19), line('Ana Reyes', '2027-02-10', 8, { code: 'AR2-7HN' })], pictures: 2, emails: 5, stays }
const find = async (page: Page) => {
  await page.getByLabel('Email', { exact: true }).fill('ana@example.com')
  await press('Find')(page)
}
const privacyStates: State[] = [
  { name: 'privacy', path: '/staff/privacy', prepare: owner({}), says: 'Find one person' },
  { name: 'privacy-nothing-typed', path: '/staff/privacy', prepare: owner({}), open: press('Find'), says: 'Type an email address or a mobile number.' },
  { name: 'privacy-looking', path: '/staff/privacy', prepare: owner({ 'POST /api/staff/privacy/find': never }), open: find, says: 'Looking' },
  { name: 'privacy-found', path: '/staff/privacy', prepare: owner({ 'POST /api/staff/privacy/find': found }), open: find, says: 'What the app keeps' },
  { name: 'privacy-nothing-found', path: '/staff/privacy', prepare: owner({ 'POST /api/staff/privacy/find': { bookings: [], pictures: 0, emails: 0, stays: [] } satisfies PersonFound }), open: find, says: 'The app keeps nothing under this address or number.' },
  { name: 'privacy-no-connection', path: '/staff/privacy', prepare: owner({ 'POST /api/staff/privacy/find': noConnection }), open: find, says: 'No connection. Check it and try again.' },
  {
    name: 'privacy-code-needed',
    path: '/staff/privacy',
    prepare: owner({ 'POST /api/staff/privacy/find': found, 'POST /api/staff/privacy/delete': refuse(403, problem('code_needed', 'Please type the code from your authenticator app.')) }),
    open: async (page) => {
      await find(page)
      await page.getByLabel(/^Yes, this is the person/).check()
      await press('Delete personal data')(page)
    },
    says: 'This change needs your second step',
  },
  {
    name: 'privacy-deleted',
    path: '/staff/privacy',
    prepare: owner({ 'POST /api/staff/privacy/find': found, 'POST /api/staff/privacy/delete': { cleared: { bookings: 2, pictures: 2, emails: 5 }, stays } satisfies PersonDeleted }),
    open: async (page) => {
      await find(page)
      await page.getByLabel(/^Yes, this is the person/).check()
      await press('Delete personal data')(page)
    },
    says: 'The data is deleted',
  },
]

screens([...birStates, ...logStates, ...privacyStates])
