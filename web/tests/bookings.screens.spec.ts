import type { Page } from '@playwright/test'
import { momentOf } from '../src/lib/format'
import { bookingLine, deskDay, desk } from './desk.fixtures'
import { problem, slot, TODAY } from './fixtures'
import { never, noConnection, nothing, refuse, type Api } from './harness'
import { screens } from './look'
import { after, ANAS, anas, INVOICE, leos, LEOS, MIAS, page as pageOf, paid, RAMONS, signedIn } from './record.fixtures'

const LIST = 'POST /api/staff/bookings/find'
const ONE = 'GET /api/staff/bookings/KT7-42Q'
const DESK = 'GET /api/staff/desk'
const SETTLE = 'GET /api/staff/to-settle'
const RECORD = '/staff/bookings/KT7-42Q'
const LONG = 'Maria Concepcion Evangelista-Villanueva de los Santos'

const found = [
  bookingLine({ code: 'KT7-42Q', name: 'Ana Reyes', state: 'to_check' }),
  bookingLine({ code: 'AN2-6CR', name: 'Ana Cruz', slot: slot('2027-03-01', 18, 2, 1), total: '800.00', checked_in_at: '2027-03-01T10:01:00Z' }),
  bookingLine({ code: 'AN8-3LM', name: 'Joana Lim', slot: slot('2027-02-20', 9, 1, 3), total: '300.00', missed_at: '2027-02-20T02:00:00Z' }),
]
const fifty = Array.from({ length: 50 }, (_, count) =>
  bookingLine({ code: `MA${2 + (count % 8)}-${2 + Math.floor(count / 8)}KX`, name: count === 1 ? LONG : `Player ${count + 1}`, slot: slot(TODAY, 6 + (count % 16), 1, 1 + (count % 5)) }),
)
/** The page has everything, and then the connection is gone: whoever comes back to the window sees how old it is. */
const cut = async (page: Page, first: string) => {
  await page.getByText(first).first().waitFor()
  await page.route('**/api/**', (route) => route.abort('connectionfailed'))
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange', { bubbles: true })))
  await page.clock.runFor(1500) // it is tried once more after a second
}
const record = (api: Api, answer = anas()) => signedIn(api).on(ONE, answer)
const story = anas() // what happened before the approval is in the later part of its lists
const search = (words: string) => async (page: Page) => {
  await page.getByLabel('Find a booking').fill(words)
  await page.clock.runFor(300)
}
const press = (name: string) => (page: Page) => page.getByRole('button', { name, exact: true }).click()

screens([
  { name: 'bookings', path: '/staff/bookings', prepare: (api) => signedIn(api).on(LIST, pageOf(found)), says: 'The bookings around today, the nearest first.' },
  { name: 'bookings-found', path: '/staff/bookings', prepare: (api) => signedIn(api).on(LIST, pageOf(found)), open: search('ana'), says: '3 bookings.' },
  { name: 'bookings-many', path: `/staff/bookings?day=${TODAY}`, prepare: (api) => signedIn(api).on(LIST, pageOf(fifty, '50')), open: search('a'), says: 'Show 50 more' },
  { name: 'bookings-nothing-found', path: `/staff/bookings?day=${TODAY}`, prepare: (api) => signedIn(api).on(LIST, pageOf([])), open: search('ana crz'), says: 'Nothing found for ana crz' },
  { name: 'bookings-empty-day', path: '/staff/bookings?day=2027-03-25', prepare: (api) => signedIn(api).on(LIST, pageOf([])), says: 'Nobody has booked Thu 25 Mar.' },
  { name: 'bookings-loading', path: '/staff/bookings', prepare: (api) => signedIn(api).on(LIST, never), says: 'Find a booking' },
  { name: 'bookings-not-loaded', path: '/staff/bookings', prepare: (api) => signedIn(api).on(LIST, noConnection), says: 'We could not load this' },
  {
    name: 'bookings-no-connection',
    path: '/staff/bookings',
    prepare: (api) => signedIn(api).on(LIST, pageOf(found)),
    open: async (page) => {
      await search('ana')(page)
      await cut(page, '3 bookings.')
    },
    says: /^No connection\. Last updated 5:15 PM\./,
  },

  { name: 'record', path: RECORD, prepare: record, says: 'Record a refund' },
  {
    name: 'record-owner',
    path: RECORD,
    prepare: (api) =>
      signedIn(api, 'owner').on(
        ONE,
        anas({
          company: { name: 'Ace Trading Corp.', address: '88 Sample Avenue, Makati', tin: '987654321001' },
          may: ['move', 'refund', 'reverse', 'missed', 'send_again', 'correct_invoice'],
        }),
      ),
    says: 'Reverse the approval',
  },
  {
    name: 'record-to-check',
    path: RECORD,
    prepare: (api) => record(api, anas({ booking: bookingLine({ state: 'to_check' }), payments: [paid({ amount_arrived: null, decision: null })], documents: [], emails: story.emails.slice(1), history: story.history.slice(1), may: ['send_again'], hours_to_move: null })),
    says: 'The payment waits to be checked.',
  },
  {
    name: 'record-checked-in',
    path: RECORD,
    prepare: (api) =>
      record(
        api,
        after('Checked in', {
          booking: bookingLine({ name: LONG, checked_in_at: '2027-03-03T10:52:00Z', total: '285.71' }),
          discount: { kind: 'senior', id_number: 'QC-0012345' },
          amounts: { ...anas().amounts, before_vat: '357.14', discount: '71.43', vat: '0.00', total: '285.71' },
          payments: [paid({ amount_due: '285.71', amount_arrived: '285.71' })],
          may: ['refund', 'undo_check_in', 'send_again'],
          hours_to_move: null,
        }),
      ),
    says: 'Checked in at 6:52 PM.',
  },
  {
    name: 'record-did-not-come',
    path: RECORD,
    prepare: (api) => record(api, after('Marked "Did not come"', { booking: bookingLine({ missed_at: momentOf(TODAY, 17) }), may: ['refund', 'undo_missed', 'send_again'], hours_to_move: null })),
    says: 'Undo "Did not come"',
  },
  {
    name: 'record-paper-missing',
    path: RECORD,
    prepare: (api) =>
      record(api, anas({ channel: 'counter', made_by: 'Ben', email: null, mobile: null, emails: [], documents: [{ ...INVOICE, kind: 'payment_receipt', number: null }], paper_needed: true, may: ['move', 'refund', 'paper_number'] })),
    says: 'The number of the paper invoice is missing.',
  },
  {
    name: 'record-to-settle',
    path: '/staff/bookings/LE9-4QT',
    prepare: (api) => signedIn(api).on('GET /api/staff/bookings/LE9-4QT', leos()),
    says: '₱800.00 to settle.',
  },
  {
    name: 'record-refunded',
    path: RECORD,
    prepare: (api) =>
      record(
        api,
        after('Refund recorded: amount ₱400.00, credit memo 7, method GCash, reference number 9001223344, refunded on Wed 3 Mar 2027', {
          booking: bookingLine({ state: 'refunded' }),
          payments: [paid({ refunded_total: '400.00' })],
          documents: [INVOICE, { id: 'd2', kind: 'credit_memo', number: 7, issued_at: '2027-03-03T09:14:00Z', total: '400.00', corrects: 118 }],
          may: ['send_again'],
          hours_to_move: null,
        }),
      ),
    says: 'The money went back. This booking is over.',
  },
  {
    name: 'record-rejected',
    path: RECORD,
    prepare: (api) =>
      record(
        api,
        anas({
          booking: bookingLine({ state: 'rejected' }),
          payments: [paid({ amount_arrived: '0.00', decision: { what: 'rejected', by: 'Mia', at: '2027-03-03T09:12:00Z', reject_reason: 'other', note: 'The screenshot shows another account.' } })],
          documents: [],
          emails: [{ ...story.emails[0], kind: 'not_accepted' }, ...story.emails.slice(1)],
          history: [{ ...story.history[0], who: 'Mia', sentence: 'Payment rejected: amount ₱0.00, reason other' }, ...story.history.slice(1)],
          may: ['send_again'],
          hours_to_move: null,
        }),
      ),
    says: 'The payment was rejected, and the hours are free again.',
  },
  { name: 'record-held', path: RECORD, prepare: (api) => record(api, anas({ booking: bookingLine({ state: 'held' }), payments: [], documents: [], emails: [], history: story.history.slice(2), may: [], hours_to_move: null })), says: 'Nothing is paid yet.' },
  { name: 'record-loading', path: RECORD, prepare: (api) => signedIn(api).on(ONE, never), says: 'Booking KT7-42Q' },
  { name: 'record-not-loaded', path: RECORD, prepare: (api) => signedIn(api).on(ONE, noConnection), says: 'We could not load this' },
  { name: 'record-not-found', path: RECORD, prepare: (api) => signedIn(api).on(ONE, () => refuse(404, problem('not_found', 'We could not find this.'))), says: 'No booking has the code KT7-42Q' },
  { name: 'record-no-connection', path: RECORD, prepare: record, open: (page) => cut(page, 'Record a refund'), says: /^No connection\. Last updated 5:15 PM\./ },
  { name: 'record-move', path: `${RECORD}?panel=move`, prepare: (api) => record(api).on(DESK, desk()), says: 'Choose 1 hour.' },
  {
    name: 'record-move-taken',
    path: '/staff/bookings/LE9-4QT?panel=move',
    prepare: (api) =>
      signedIn(api)
        .on('GET /api/staff/bookings/LE9-4QT', leos())
        .on(DESK, desk())
        .on('POST /api/staff/bookings/LE9-4QT/move', () => refuse(409, problem('taken', 'This time is taken. Free then: Court 5.', { data: deskDay() }))),
    open: (page) => page.getByRole('button', { name: /^Move to/ }).click(),
    says: 'This time is taken. Free then: Court 5.',
  },
  {
    name: 'record-moved',
    path: `${RECORD}?panel=move`,
    prepare: (api) =>
      record(api)
        .on(DESK, desk())
        .on('POST /api/staff/bookings/KT7-42Q/move', after('Booking moved: hours from Wed 3 Mar, 7 to 8 PM to Wed 3 Mar, 10 to 11 PM', { booking: bookingLine({ slot: slot(TODAY, 22, 1, 1) }) })),
    open: async (page) => {
      await page.getByRole('button', { name: /^10 ?PM/ }).click()
      await page.getByRole('button', { name: /^Move to/ }).click()
    },
    says: /^Ana Reyes plays on Court\s\d, 10\sto\s11\sPM now\./,
  },
  {
    name: 'record-refund-wrong',
    path: `${RECORD}?panel=refund`,
    prepare: record,
    open: press('The money is sent, record it'),
    says: 'Type an amount such as 400.00.',
  },
  {
    name: 'record-refund-too-much',
    path: `${RECORD}?panel=refund`,
    prepare: (api) => record(api).on('POST /api/staff/bookings/KT7-42Q/refund', () => refuse(400, problem('too_much', 'Only ₱400.00 can go back.'))),
    open: async (page) => {
      await page.getByLabel('Amount sent back').fill('4000')
      await page.getByLabel('Reference number').fill('9001223344')
      await page.getByLabel('Reason').fill('Rain on the court')
      await press('The money is sent, record it')(page)
    },
    says: 'Only ₱400.00 can go back.',
  },
  { name: 'record-contact', path: `${RECORD}?panel=contact`, prepare: record, says: 'Papers that went out keep the old name.' },
  { name: 'record-reverse', path: `${RECORD}?panel=reverse`, prepare: (api) => signedIn(api, 'owner').on(ONE, anas({ may: ['reverse'] })), says: 'What happens:' },
  {
    name: 'record-correct-invoice',
    path: `${RECORD}?panel=correct_invoice`,
    prepare: (api) => signedIn(api, 'owner').on(ONE, anas({ may: ['correct_invoice'] })),
    open: (page) => page.getByLabel("Invoice in a company's name").check(),
    says: 'Company address',
  },
  { name: 'record-paper-number', path: `${RECORD}?panel=paper_number`, prepare: (api) => record(api, anas({ paper_needed: true, may: ['paper_number'] })), says: 'Number of the paper invoice' },

  { name: 'to-settle', path: '/staff/to-settle', prepare: (api) => signedIn(api).on(SETTLE, pageOf([LEOS, RAMONS, MIAS])), says: 'The venue closed the court.' },
  { name: 'to-settle-two-payments', path: '/staff/to-settle?entry=s4&panel=close', prepare: (api) => signedIn(api).on(SETTLE, pageOf(ANAS)), says: /^Only when ₱285\.71 never arrived\./ },
  { name: 'to-settle-empty', path: '/staff/to-settle', prepare: (api) => signedIn(api).on(SETTLE, pageOf([])), says: 'Nothing to settle' },
  { name: 'to-settle-loading', path: '/staff/to-settle', prepare: (api) => signedIn(api).on(SETTLE, never), says: 'To settle' },
  { name: 'to-settle-not-loaded', path: '/staff/to-settle', prepare: (api) => signedIn(api).on(SETTLE, noConnection), says: 'We could not load this' },
  { name: 'to-settle-no-connection', path: '/staff/to-settle', prepare: (api) => signedIn(api).on(SETTLE, pageOf([LEOS])), open: (page) => cut(page, 'Leo Santos'), says: /^No connection\. Last updated 5:15 PM\./ },
  {
    name: 'to-settle-new-time',
    path: '/staff/to-settle?entry=s1&panel=move',
    prepare: (api) => signedIn(api).on(SETTLE, pageOf([LEOS, RAMONS])).on('GET /api/staff/bookings/LE9-4QT', leos()).on(DESK, desk()),
    says: 'Choose 2 hours in a row: press the first one.',
  },
  {
    name: 'to-settle-refund',
    path: '/staff/to-settle?entry=s1&panel=refund',
    prepare: (api) => signedIn(api).on(SETTLE, pageOf([LEOS, RAMONS])).on('GET /api/staff/bookings/LE9-4QT', leos()),
    says: 'Money back to Leo Santos',
  },
  {
    name: 'to-settle-reason',
    path: '/staff/to-settle?entry=s2&panel=close',
    prepare: (api) => signedIn(api).on(SETTLE, pageOf([LEOS, RAMONS])),
    open: press('Take it off the list'),
    says: 'Write the reason, 5 to 300 characters.',
  },
  {
    name: 'to-settle-done',
    path: '/staff/to-settle?entry=s2&panel=close',
    prepare: (api) => {
      let left = [LEOS, RAMONS]
      signedIn(api).on(SETTLE, () => pageOf(left)).on('POST /api/staff/to-settle/s2/close', () => {
        left = [LEOS]
        return nothing()
      })
    },
    open: async (page) => {
      await page.getByLabel('Reason').fill('The bank took it back')
      await press('Take it off the list')(page)
    },
    says: 'Ramon Lim is off the list, with your reason.',
  },
])
