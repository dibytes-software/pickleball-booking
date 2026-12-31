import type { Request } from '@playwright/test'
import type { CloseSettleRequest, ContactRequest, MoveRequest, RefundRequest } from '../src/lib/api'
import { momentOf } from '../src/lib/format'
import { bookingLine, counter, desk } from './desk.fixtures'
import { problem, slot, TODAY } from './fixtures'
import { expect, never, noConnection, nothing, refuse, test } from './harness'
import { after, ANAS, anas, leos, LEOS, page as pageOf, RAMONS, signedIn } from './record.fixtures'

const LIST = 'POST /api/staff/bookings/find'
const asked = (request: Request) => request.postDataJSON() as { q?: string; day?: string; after?: string }
const ONE = 'GET /api/staff/bookings/KT7-42Q'
const DESK = 'GET /api/staff/desk'
const SETTLE = 'GET /api/staff/to-settle'
const CRUZ = bookingLine({ code: 'AN2-6CR', name: 'Ana Cruz' })
const many = (from: number) => Array.from({ length: 50 }, (_, count) => bookingLine({ code: `P${from + count}`, name: `Player ${from + count}` }))

test('[screen-find] typing searches by itself, the way back from a booking keeps the search, and no address holds it', async ({ page, api }) => {
  signedIn(api)
    .on(LIST, (request) => pageOf(asked(request).q === 'ana cruz' ? [CRUZ] : [CRUZ, bookingLine()]))
    .on('GET /api/staff/bookings/AN2-6CR', anas({ booking: CRUZ }))
  await page.goto('/staff/bookings')
  await expect(page.getByRole('list', { name: 'Bookings' }).getByRole('link')).toHaveCount(2)
  await page.getByLabel('Find a booking').pressSequentially('ana cruz')
  await page.clock.runFor(300)
  await expect(page.getByRole('status').filter({ hasText: '1 booking.' })).toBeVisible()
  await expect(page).toHaveURL('/staff/bookings')
  await page.getByRole('link', { name: /Ana Cruz/ }).click()
  await expect(page.getByRole('heading', { name: 'Ana Cruz', level: 1 })).toBeFocused()
  await page.goBack()
  await expect(page.getByLabel('Find a booking')).toHaveValue('ana cruz')
  await expect(page.getByRole('list', { name: 'Bookings' }).getByRole('link')).toHaveCount(1)
  await expect(page).toHaveURL('/staff/bookings')
  expect(api.calls.map(({ request }) => request.url()).filter((url) => /cruz/i.test(url))).toEqual([]) // the host may keep addresses
})

test('[screen-find] a search that is still on its way finds nothing yet, and says so when the connection goes meanwhile', async ({ page, api }) => {
  let answer: (said: object) => void = () => {}
  const waits = new Promise<object>((resolve) => (answer = resolve))
  signedIn(api).on(LIST, (request) => (asked(request).q ? waits : pageOf([])))
  await page.goto('/staff/bookings')
  await expect(page.getByText('No bookings here')).toBeVisible()
  await page.getByLabel('Find a booking').fill('cruz')
  await page.clock.runFor(300)
  await expect(page.getByText('Looking.')).toBeVisible()
  await expect(page.getByText('Nothing found')).toHaveCount(0)
  answer(noConnection())
  await expect(page.getByRole('alert')).toHaveText('No connection. Check it and try again.')
  api.on(LIST, pageOf([CRUZ]))
  await page.getByRole('button', { name: 'Try again' }).click()
  await expect(page.getByText('1 booking.')).toBeVisible()
})

test('[screen-find] a list comes in pages of 50, and the next page is added below', async ({ page, api }) => {
  signedIn(api).on(LIST, (request) => (asked(request).after === '50' ? pageOf(many(51).slice(0, 7)) : pageOf(many(1), '50')))
  await page.goto('/staff/bookings')
  await page.getByLabel('Find a booking').fill('player')
  await page.clock.runFor(300)
  const rows = page.getByRole('list', { name: 'Bookings' }).getByRole('link')
  await expect(rows).toHaveCount(50)
  await expect(page.getByText('The first 50 bookings.')).toBeVisible()
  await page.getByRole('button', { name: 'Show 50 more' }).click()
  await expect(rows).toHaveCount(57)
  await expect(page.getByText('57 bookings.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Show 50 more' })).toHaveCount(0)
})

test('[screen-find] nothing found: the page says what to try, and one press looks on every day', async ({ page, api }) => {
  signedIn(api).on(LIST, (request) => pageOf(asked(request).day ? [] : [CRUZ]))
  await page.goto(`/staff/bookings?day=${TODAY}`)
  await page.getByLabel('Find a booking').fill('cruz')
  await page.clock.runFor(300)
  await expect(page.getByText('Nothing found for cruz')).toBeVisible()
  await page.getByRole('button', { name: 'Look on every day' }).click()
  await expect(page.getByRole('link', { name: /Ana Cruz/ })).toBeVisible()
  await expect(page.getByLabel('Day, if you know it')).toHaveValue('')
  await expect(page.getByLabel('Find a booking')).toHaveValue('cruz')
  await expect(page).toHaveURL('/staff/bookings')
})

test('a session that ended leaves no names in memory: the way back starts empty', async ({ page, api }) => {
  const ended = () => refuse(401, problem('sign_in', 'Please sign in.'))
  counter(api).on(LIST, pageOf([CRUZ]))
  await page.goto('/staff/bookings')
  await expect(page.getByRole('link', { name: /Ana Cruz/ })).toBeVisible()
  await page.getByRole('link', { name: 'Desk', exact: true }).click()
  await expect(page.getByRole('heading', { name: '4 to check' })).toBeVisible()
  api.on('GET /api/staff/me', ended).on(DESK, ended)
  await page.clock.runFor(6000)
  await expect(page.getByRole('heading', { name: 'Sign in' })).toBeVisible()
  await expect(page).toHaveURL('/staff/sign-in')
  expect(api.called('GET /api/staff/me')).toHaveLength(2) // once at the start, once after the desk was refused
  signedIn(api).on(LIST, never)
  await page.goBack()
  await expect(page.locator('.blank')).toBeVisible()
  await expect(page.getByText('Ana Cruz')).toHaveCount(0)
})

test('a booking moves by one hour into its own time, and the focus goes to what was done', async ({ page, api }) => {
  const MOVE = 'POST /api/staff/bookings/KT7-42Q/move'
  const two = bookingLine({ slot: slot(TODAY, 19, 2) })
  const evening = desk()
  const own = { ...evening.day.taken[0], court_id: 2, what: 'confirmed' as const, code: 'KT7-42Q', name: 'Ana Reyes', checked_in: false }
  const taken = [own, { ...own, starts_at: momentOf(TODAY, 20) }].map((hour, count) => ({ ...hour, starts_at: momentOf(TODAY, 19 + count) }))
  signedIn(api)
    .on(ONE, anas({ booking: two, hours_to_move: 2 }))
    .on(DESK, desk([], { day: { ...evening.day, taken } }))
    .on(MOVE, after('Booking moved', { booking: bookingLine({ slot: slot(TODAY, 20, 2) }), hours_to_move: 2 }))
  await page.goto('/staff/bookings/KT7-42Q')
  await page.getByRole('button', { name: 'Move', exact: true }).click()
  const panel = page.getByRole('dialog', { name: 'A new time for Ana Reyes' })
  await expect(panel).toContainText('Choose 2 hours in a row')
  await expect(panel.getByRole('button', { name: 'Move to Court 1, 6 to 8 PM' })).toBeVisible() // it is 5:15 PM, and 5 PM is free too
  await panel.getByRole('button', { name: /^7 ?PM/ }).click()
  await panel.getByRole('button', { name: 'Court 2', exact: true }).click()
  await expect(panel).toContainText('The booking has this court and time already.')
  await expect(panel.getByRole('button', { name: /^Move to/ })).toBeDisabled()
  await panel.getByRole('button', { name: /^8 ?PM/ }).click()
  await panel.getByRole('button', { name: 'Move to Court 2, 8 to 10 PM' }).click()
  await expect(page.getByText('Ana Reyes plays on Court 2, 8 to 10 PM now.')).toBeFocused()
  await expect(panel).toHaveCount(0)
  const sent = api.called(MOVE).map((request) => request.postDataJSON() as MoveRequest)
  expect(sent).toEqual([{ court_id: 2, hours: [momentOf(TODAY, 20), momentOf(TODAY, 21)] }])
})

test('a wrong email is corrected, and the last email goes out again with a key of its own each time', async ({ page, api }) => {
  const [CONTACT, AGAIN] = ['POST /api/staff/bookings/KT7-42Q/contact', 'POST /api/staff/bookings/KT7-42Q/send-again']
  let sent = 0
  signedIn(api)
    .on(ONE, anas({ email: 'ana@exampel.com' }))
    .on(CONTACT, after('Contact corrected', { email: 'ana@example.com' }))
    .on(AGAIN, () => {
      sent += 1
      const answer = after('Email sent again', { email: 'ana@example.com' })
      return { ...answer, history: [{ ...answer.history[0], id: 10 + sent }, ...answer.history] }
    })
  await page.goto('/staff/bookings/KT7-42Q')
  await page.getByRole('button', { name: 'Correct the details' }).click()
  const panel = page.getByRole('dialog', { name: 'Correct the contact details' })
  await panel.getByLabel('Email, if any').fill('ana@')
  await panel.getByRole('button', { name: 'Save the details' }).click()
  await expect(panel.getByLabel('Email, if any')).toBeFocused()
  await panel.getByLabel('Email, if any').fill('ana@example.com')
  await panel.getByRole('button', { name: 'Save the details' }).click()
  await expect(page.getByText(/^The contact details are corrected\./)).toBeFocused()
  expect(api.called(CONTACT).map((request) => request.postDataJSON() as ContactRequest)).toEqual([{ name: 'Ana Reyes', email: 'ana@example.com', mobile: '09170000001' }])
  for (const count of [1, 2]) {
    await page.getByRole('button', { name: 'Send the last email again' }).click()
    await expect.poll(() => api.called(AGAIN).length).toBe(count)
    await expect(page.getByText('The last email goes out again, to ana@example.com.')).toBeFocused()
  }
  const keys = api.called(AGAIN).map((request) => request.headers()['idempotency-key'])
  expect(new Set(keys).size).toBe(2)
})

test('an invoice that never went out by email is sent for the first time', async ({ page, api }) => {
  signedIn(api)
    .on(ONE, anas({ emails: [] }))
    .on('POST /api/staff/bookings/KT7-42Q/send-again', after('Email sent again'))
  await page.goto('/staff/bookings/KT7-42Q')
  await page.getByRole('button', { name: 'Send the invoice by email' }).click()
  await expect(page.getByText('The email goes out, to ana@example.com.')).toBeFocused()
  await expect(page.getByRole('button', { name: 'Send the last email again' })).toBeVisible()
})

test('[screen-offline-desk] the record without a connection: nothing on it can be pressed, checking in neither', async ({ page, api }) => {
  signedIn(api).on(ONE, anas())
  await page.goto('/staff/bookings/KT7-42Q')
  await expect(page.getByRole('link', { name: 'Check in', exact: true })).toBeVisible()
  api.on(ONE, noConnection)
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange', { bubbles: true })))
  await page.clock.runFor(1500)
  await expect(page.getByText('These buttons are off until the connection is back.')).toBeVisible()
  for (const name of ['Check in', 'Move', 'Record a refund', 'Correct the details', 'Send the last email again']) {
    await expect(page.getByRole('button', { name, exact: true })).toBeDisabled()
  }
})

test('a panel that is closed gives the focus back to its button, also on a phone', async ({ page, api }) => {
  signedIn(api).on(ONE, anas())
  await page.goto('/staff/bookings/KT7-42Q')
  await page.getByRole('button', { name: 'Record a refund' }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'History' })).toBeHidden()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Record a refund' })).toBeFocused()
})

test('Ben reads the mobile number out in groups and calls it with a press, and sees that a paper is a PDF', async ({ page, api }) => {
  signedIn(api).on(ONE, anas()).on(SETTLE, pageOf(ANAS))
  await page.goto('/staff/bookings/KT7-42Q')
  await expect(page.getByRole('link', { name: '0917 000 0001' })).toHaveAttribute('href', 'tel:09170000001')
  await expect(page.getByRole('link', { name: 'Invoice 118, PDF, opens in a new tab' })).toBeVisible()
  await page.goto('/staff/to-settle')
  await expect(page.getByRole('link', { name: '0917 000 0004' }).first()).toHaveAttribute('href', 'tel:09170000004')
  await expect(page.getByText('0917 000 0004, leo@example.com').first()).toBeVisible()
})

test('what the server does not allow has no button, and no address opens it', async ({ page, api }) => {
  signedIn(api).on(ONE, anas({ may: [], hours_to_move: null }))
  await page.goto('/staff/bookings/KT7-42Q?panel=reverse')
  await expect(page.getByRole('heading', { name: 'Ana Reyes', level: 1 })).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  for (const name of ['Move', 'Record a refund', 'Reverse the approval', 'Correct the invoice', 'Send the last email again']) {
    await expect(page.getByRole('button', { name, exact: true })).toHaveCount(0)
  }
})

test('To settle: a refund with its number and a written reason each take their entry off the list', async ({ page, api }) => {
  const [REFUND, CLOSE] = ['POST /api/staff/bookings/LE9-4QT/refund', 'POST /api/staff/to-settle/s2/close']
  let left = [LEOS, RAMONS]
  signedIn(api)
    .on(SETTLE, () => pageOf(left))
    .on('GET /api/staff/bookings/LE9-4QT', leos())
    .on(REFUND, () => {
      left = [RAMONS]
      return leos({ to_settle: [], may: [], hours_to_move: null })
    })
    .on(CLOSE, () => {
      left = []
      return nothing()
    })
  await page.goto('/staff/to-settle')
  await page.getByRole('group', { name: 'Ways out for Leo Santos, LE9-4QT, ₱800.00' }).getByRole('button', { name: 'Refund' }).click()
  const panel = page.getByRole('dialog', { name: 'Money back to Leo Santos' })
  await expect(panel.getByLabel('Amount sent back')).toHaveValue('800.00')
  await panel.getByLabel('Reference number').fill('9001 223 344')
  await panel.getByLabel('Reason').fill('The court was closed')
  await panel.getByRole('button', { name: 'The money is sent, record it' }).click()
  await expect(page.getByText('The refund of ₱800.00 to Leo Santos is recorded.')).toBeFocused()
  await expect(page.getByRole('link', { name: /Leo Santos/ })).toHaveCount(0)
  expect(api.called(REFUND).map((request) => request.postDataJSON() as RefundRequest)).toEqual([
    { to_settle_id: 's1', amount: '800.00', method: 'maya', reference_number: '9001 223 344', refunded_on: TODAY, reason: 'The court was closed' },
  ])

  await page.getByRole('group', { name: /Ramon Lim/ }).getByRole('button', { name: 'Reason' }).click()
  await page.getByLabel('Reason').fill('The bank took it back')
  await page.getByRole('button', { name: 'Take it off the list' }).click()
  await expect(page.getByText('Ramon Lim is off the list, with your reason.')).toBeFocused()
  await expect(page.getByRole('heading', { name: 'Nothing to settle' })).toBeVisible()
  expect(api.called(CLOSE).map((request) => request.postDataJSON() as CloseSettleRequest)).toEqual([{ how: 'no_money', note: 'The bank took it back' }])
})

test('two payments of one booking stand apart, and without a court no other words than "no money" end one', async ({ page, api }) => {
  const CLOSE = 'POST /api/staff/to-settle/s4/close'
  signedIn(api).on(SETTLE, pageOf(ANAS)).on(CLOSE, nothing)
  await page.goto('/staff/to-settle')
  const lines = page.getByRole('list', { name: 'To settle' }).getByRole('listitem')
  await expect(lines.nth(0)).toContainText(/₱285\.71.*GCash\. The venue closed the court\./)
  await expect(lines.nth(1)).toContainText(/₱114\.29.*Cash, the difference paid at the door\. The venue closed the court\./)
  await expect(lines.nth(1).getByRole('button')).toHaveText(['New time', 'Refund'])
  await expect(lines.nth(1).getByRole('group')).toHaveAccessibleName('Ways out for Ana Reyes, KT7-42Q, ₱114.29, Cash, the difference paid at the door. The venue closed the court.')
  await expect(lines.nth(1).getByRole('heading')).toHaveAccessibleName('₱114.29 Ana Reyes, KT7-42Q')
  await lines.nth(0).getByRole('button', { name: 'No money arrived' }).click()
  const panel = page.getByRole('dialog', { name: 'Take Ana Reyes off the list' })
  await expect(panel).toContainText('Only when ₱285.71 never arrived.')
  await expect(panel.getByRole('button', { name: 'Another reason' })).toHaveCount(0)
  await panel.getByLabel('Reason').fill('Nothing came on GCash')
  await panel.getByRole('button', { name: 'Take it off the list' }).click()
  await expect.poll(() => api.called(CLOSE).map((request) => request.postDataJSON() as CloseSettleRequest)).toEqual([{ how: 'no_money', note: 'Nothing came on GCash' }])
})

test('an entry that somebody else settled meanwhile says so, and the list is asked again', async ({ page, api }) => {
  signedIn(api)
    .on(SETTLE, pageOf([RAMONS]))
    .on('POST /api/staff/to-settle/s2/close', () => refuse(409, problem('settled', 'This entry was settled already. Please look at the list again.')))
  await page.goto('/staff/to-settle?entry=s2&panel=close')
  await page.getByLabel('Reason').fill('The bank took it back')
  await page.getByRole('button', { name: 'Take it off the list' }).click()
  await expect(page.getByText(/^This entry was settled already\./)).toBeFocused()
  await expect.poll(() => api.called(SETTLE).length).toBeGreaterThan(1)
})
