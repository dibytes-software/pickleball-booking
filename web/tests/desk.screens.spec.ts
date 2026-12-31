import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import type { PaymentLine } from '../src/lib/api'
import { momentOf } from '../src/lib/format'
import { ANA, block, counter, decided, desk, deskDay, hits, LEO, line, MIA, payment, RAMON, REASON_NEEDED, reused, walkedIn } from './desk.fixtures'
import { me, NOW, problem, slot, TODAY, venue } from './fixtures'
import { never, noConnection, refuse, type Api } from './harness'
import { screens } from './look'

const DESK = 'GET /api/staff/desk'
const RECEIPT = readFileSync(new URL('./receipt.svg', import.meta.url), 'utf8')
const open = `/staff?payment=${LEO.id}`

/** A real screenshot is a tall picture, not a QR code. */
const receipt = (page: Page) =>
  page.route('**/api/staff/payments/*/picture', (route) => route.fulfill({ body: RECEIPT, contentType: 'image/svg+xml' }))
const approve = (page: Page) => page.getByRole('button', { name: 'Money arrived, approve' }).click()
const reject = async (page: Page, reason?: string) => {
  await page.getByRole('button', { name: 'Reject with a reason' }).click()
  if (reason) await page.getByLabel('Why it is rejected').selectOption(reason)
}

const WALK_IN = '/staff?panel=walk-in'
const BLOCK = '/staff?panel=block'
const book = (page: Page) => page.getByRole('button', { name: /is paid, book/ }).click()

const LONG = 'Maria Concepcion Evangelista-Villanueva de los Santos'
const many: PaymentLine[] = Array.from({ length: 50 }, (_, count) =>
  line(`m${count}`, count === 1 ? LONG : `Player ${count + 1}`, {
    code: `MA${2 + (count % 8)}-${2 + Math.floor(count / 8)}KX`,
    slot: slot('2027-03-13', 6 + (count % 12), 4, 5),
    amount_due: '1800.00',
    sent_at: new Date(Date.parse(NOW) - (1500 - count) * 60_000).toISOString(),
    urgent: count < 3,
  }),
)

screens([
  { name: 'desk', path: '/staff', prepare: counter, before: receipt, says: '4 to check' },
  { name: 'desk-open-payment', path: open, prepare: counter, before: receipt, says: 'Money arrived, approve' },
  {
    name: 'desk-owner-test-copy',
    path: open,
    prepare: (api) => counter(api).on('GET /api/staff/me', me({ name: 'Carla', role: 'owner', test_copy: true })),
    before: receipt,
    says: 'Settings',
  },
  {
    name: 'desk-loading',
    path: '/staff',
    prepare: (api) => counter(api).on(DESK, never),
    says: 'To check',
  },
  {
    name: 'desk-empty',
    path: '/staff',
    prepare: (api) => counter(api).on(DESK, desk([], { to_settle_total: 0, day: deskDay({ taken: [] }) })),
    says: 'All payments are checked. New ones show up here by themselves.',
  },
  {
    name: 'desk-long-queue',
    path: '/staff?payment=m1',
    prepare: (api) =>
      counter(api)
        .on(DESK, desk(many, { to_check_total: 63, paper_missing_total: 12 }))
        .on(
          'GET /api/staff/payments/m1',
          payment(many[1], {
            paper_invoice: true,
            discount: { kind: 'pwd', id_number: '13-7404-000-0001' },
            used_before: [
              { what: 'number', code: 'M4P-9RD', day: '2026-12-03' },
              { what: 'picture', code: 'M4P-9RD', day: '2026-12-03' },
              { what: 'picture', code: 'QW3-7TN', day: '2027-03-01' },
            ],
          }),
        ),
    before: receipt,
    says: 'This reference number and this picture were used on 3 Dec.',
  },
  {
    name: 'desk-used-before',
    path: open,
    prepare: (api) => counter(api).on('GET /api/staff/payments/p1', reused()),
    before: receipt,
    says: 'This reference number was used on 3 Dec.',
  },
  {
    name: 'desk-used-before-without-reason',
    path: open,
    prepare: (api) => counter(api).on('GET /api/staff/payments/p1', reused()),
    before: receipt,
    open: async (page) => {
      await approve(page)
    },
    says: 'Write the reason, 5 to 300 characters.',
  },
  {
    name: 'desk-paper-number',
    path: open,
    prepare: (api) => counter(api).on('POST /api/staff/payments/p1/approve', { ...decided(LEO, 'approved'), paper_invoice: true }),
    before: receipt,
    open: approve,
    says: 'Number on the paper invoice, now or later',
  },
  {
    name: 'desk-typed-and-leaving',
    path: open,
    prepare: (api) => counter(api).on('GET /api/staff/payments/p1', reused()),
    before: receipt,
    open: async (page) => {
      await page.getByLabel('To approve anyway, write why').fill('Paid twice by mistake')
      await page.getByRole('link', { name: 'M4P-9RD' }).click()
    },
    says: 'Leave without saving?',
  },
  {
    name: 'desk-too-little',
    path: open,
    prepare: (api) =>
      counter(api).on('POST /api/staff/payments/p1/approve', () =>
        refuse(400, problem('too_little', 'Less than the amount due arrived. Reject it, and the money goes on the To settle list.')),
      ),
    before: receipt,
    open: async (page) => {
      await page.getByLabel('What arrived').fill('350')
      await approve(page)
    },
    says: 'Less than the amount due arrived.',
  },
  {
    name: 'desk-correct-reference',
    path: open,
    prepare: counter,
    before: receipt,
    open: async (page) => {
      await page.getByRole('button', { name: 'Correct' }).click()
    },
    says: 'Reference number on the screenshot',
  },
  {
    name: 'desk-reject',
    path: open,
    prepare: counter,
    before: receipt,
    open: async (page) => {
      await reject(page, 'wrong_amount')
    },
    says: 'A wrong amount arrived',
  },
  {
    name: 'desk-reject-other',
    path: open,
    prepare: counter,
    before: receipt,
    open: async (page) => {
      await reject(page, 'other')
      await page.getByRole('button', { name: 'Reject and tell the player' }).click()
    },
    says: 'Write the reason, 5 to 300 characters.',
  },
  {
    name: 'desk-approved',
    path: open,
    prepare: (api) =>
      counter(api).on('POST /api/staff/payments/p1/approve', () => {
        api.on(DESK, desk([MIA, ANA, RAMON]))
        return decided(LEO, 'approved')
      }),
    before: receipt,
    open: async (page) => {
      await approve(page)
    },
    says: 'Approved: Leo Santos',
  },
  {
    name: 'desk-rejected',
    path: open,
    prepare: (api) =>
      counter(api).on('POST /api/staff/payments/p1/reject', () => {
        api.on(DESK, desk([MIA, ANA, RAMON]))
        return decided(LEO, 'rejected')
      }),
    before: receipt,
    open: async (page) => {
      await reject(page, 'no_money')
      await page.getByRole('button', { name: 'Reject and tell the player' }).click()
    },
    says: 'Rejected: Leo Santos',
  },
  {
    name: 'desk-already-approved',
    path: open,
    prepare: (api) =>
      counter(api).on('POST /api/staff/payments/p1/approve', () => {
        api.on(DESK, desk([MIA, ANA, RAMON]))
        return refuse(409, problem('decided', 'Already approved by Mia, 5:12 PM', { data: decided(LEO, 'approved', 'Mia', '2027-03-03T09:12:00Z') }))
      }),
    before: receipt,
    open: async (page) => {
      await approve(page)
    },
    says: 'Already approved by Mia, 5:12 PM.',
  },
  {
    name: 'desk-decided-while-reading',
    path: open,
    prepare: (api) =>
      counter(api)
        .on(DESK, desk([MIA, ANA, RAMON]))
        .on('GET /api/staff/payments/p1', decided(LEO, 'approved', 'Mia', '2027-03-03T09:12:00Z')),
    before: receipt,
    says: 'Show the next one',
  },
  {
    name: 'desk-last-one-decided',
    path: open,
    prepare: (api) =>
      counter(api)
        .on(DESK, desk([LEO]))
        .on('POST /api/staff/payments/p1/approve', () => {
          api.on(DESK, desk([]))
          return decided(LEO, 'approved')
        }),
    before: receipt,
    open: async (page) => {
      await approve(page)
    },
    says: 'Approved: Leo Santos',
  },
  {
    name: 'desk-payment-not-loaded',
    path: open,
    prepare: (api) => counter(api).on('GET /api/staff/payments/p1', noConnection),
    says: 'No connection',
  },
  {
    name: 'desk-screenshot-large',
    path: open,
    prepare: counter,
    before: receipt,
    open: async (page) => {
      await page.getByRole('button', { name: 'Enlarge the screenshot from Leo Santos' }).click()
    },
    says: 'Screenshot from Leo Santos',
  },
  {
    name: 'desk-screenshot-missing',
    path: open,
    prepare: (api) => counter(api).on('GET /api/staff/payments/p1/picture', noConnection),
    says: 'The screenshot did not arrive.',
  },
  {
    name: 'desk-another-day',
    path: '/staff?day=2027-03-06',
    prepare: (api) =>
      counter(api).on(DESK, (request) =>
        request.url().includes('day=')
          ? desk(undefined, { day: deskDay({ day: '2027-03-06', taken: [{ ...deskDay().taken[4], starts_at: momentOf('2027-03-06', 7) }] }) })
          : desk(),
      ),
    before: receipt,
    says: 'Back to today',
  },
  {
    name: 'desk-closed-day',
    path: '/staff?day=2027-03-25',
    prepare: (api) =>
      counter(api).on(DESK, (request) =>
        request.url().includes('day=') ? desk(undefined, { day: deskDay({ day: '2027-03-25', opens: null, closes: null, taken: [], prices: [] }) }) : desk(),
      ),
    before: receipt,
    says: 'The venue is closed on this day, and nothing is booked.',
  },
  {
    name: 'desk-no-connection',
    path: open,
    prepare: counter,
    before: receipt,
    open: async (page) => {
      await page.getByText('Money arrived, approve').waitFor()
      await page.route('**/api/**', (route) => route.abort('connectionfailed'))
      await page.clock.runFor(6000)
    },
    says: /^No connection\. Last updated 5:15 PM\./,
  },
  {
    name: 'desk-not-loaded',
    path: '/staff',
    prepare: (api: Api) => api.on('GET /api/venue', venue()).on('GET /api/staff/me', me()).on(DESK, noConnection),
    says: 'We could not load this',
  },
  { name: 'desk-walk-in', path: WALK_IN, prepare: counter, says: 'Add a walk-in' },
  {
    name: 'desk-walk-in-paper-discount',
    path: WALK_IN,
    prepare: counter,
    open: async (page) => {
      await page.getByLabel('It was sold on paper while the app was down').check()
      await page.getByLabel('Senior, PWD or athlete ID, 20% off').check()
      await page.getByRole('button', { name: 'GCash' }).click()
      await page.getByRole('button', { name: '₱285.71 is paid' }).click()
    },
    says: 'Type the number on the paper: letters, digits and dashes.',
  },
  {
    name: 'desk-walk-in-taken',
    path: WALK_IN,
    prepare: (api) =>
      counter(api).on('POST /api/staff/walk-ins', () => refuse(409, problem('taken', 'This time is taken. Free then: Court 3.', { data: deskDay() }))),
    open: async (page) => {
      await page.getByLabel('Name', { exact: true }).fill('Ramon')
      await book(page)
    },
    says: 'This time is taken. Free then: Court 3.',
  },
  {
    name: 'desk-walk-in-used-before',
    path: WALK_IN,
    prepare: (api) => counter(api).on('POST /api/staff/walk-ins', () => refuse(400, REASON_NEEDED)),
    open: async (page) => {
      await page.getByLabel('Name', { exact: true }).fill('Ramon')
      await page.getByRole('button', { name: 'GCash' }).click()
      await page.getByRole('textbox', { name: 'Reference number' }).fill('5021 334 771 209')
      await book(page)
    },
    says: 'This reference number was used on 3 Dec.',
  },
  {
    name: 'desk-walk-in-done',
    path: WALK_IN,
    prepare: (api) => counter(api).on('POST /api/staff/walk-ins', walkedIn({ paper_needed: true })),
    open: async (page) => {
      await page.getByLabel('Name', { exact: true }).fill('Ramon')
      await book(page)
    },
    says: 'Ramon is booked',
  },
  { name: 'desk-block', path: BLOCK, prepare: counter, says: 'Show what it hits' },
  {
    name: 'desk-block-hits',
    path: BLOCK,
    prepare: (api) => counter(api).on('POST /api/staff/blocks/look', hits()),
    open: async (page) => {
      await page.getByRole('button', { name: 'Court 2' }).click()
      await page.getByLabel('Reason').fill('Rain')
      await page.getByRole('button', { name: 'Show what it hits' }).click()
    },
    says: 'Close, and take the hours from 3 bookings',
  },
  {
    name: 'desk-block-existing',
    path: '/staff?panel=block&block=b1',
    prepare: (api) => counter(api).on('GET /api/staff/blocks', { rows: [block()], next: null }),
    says: 'Remove the block',
  },
  {
    name: 'desk-block-gone',
    path: '/staff?panel=block&block=b1',
    prepare: (api) => counter(api).on('GET /api/staff/blocks', { rows: [], next: null }),
    says: 'This block is over, or somebody removed it.',
  },
])

// the day of the fixtures and the day of the pages are the same one
if (deskDay().day !== TODAY) throw new Error('desk.fixtures.ts and fixtures.ts disagree about today')
