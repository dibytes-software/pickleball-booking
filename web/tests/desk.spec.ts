import type { Page } from '@playwright/test'
import type { ApproveRequest, RejectRequest } from '../src/lib/api'
import { ANA, counter, decided, desk, LEO, line, MIA, payment, RAMON, reused } from './desk.fixtures'
import { problem } from './fixtures'
import { expect, noConnection, refuse, test } from './harness'

// What the desk does. How it looks is in desk.screens.spec.ts.

const DESK = 'GET /api/staff/desk'
const APPROVE = 'POST /api/staff/payments/p1/approve'
const WIDE = { width: 1280, height: 800 }
const lines = (page: Page) => page.locator('.queue li b')
const card = (page: Page) => page.locator('.pay')
const approve = (page: Page) => page.getByRole('button', { name: 'Money arrived, approve' })

test.beforeEach(({ page }) => page.setViewportSize(WIDE))

test('[screen-desk] the queue, the open payment with its screenshot and five courts are in view at 1280 by 800', async ({ page, api }) => {
  counter(api).on('GET /api/staff/payments/p1', reused())
  await page.goto('/staff')
  await expect(card(page).getByRole('heading', { name: 'Leo Santos' })).toBeVisible()
  for (const what of [
    lines(page).last(),
    card(page).locator('.shot'),
    approve(page),
    page.getByRole('button', { name: 'Reject with a reason' }),
    page.getByRole('list', { name: 'Court 5' }),
  ]) {
    const box = await what.boundingBox()
    expect(box && box.y >= 0 && box.y + box.height, String(what)).toBeLessThanOrEqual(800)
  }
  expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBeLessThanOrEqual(800)
})

test('[screen-desk] oldest first, and an urgent payment is marked where it stands', async ({ page, api }) => {
  counter(api).on(DESK, desk([LEO, { ...RAMON, sent_at: LEO.sent_at }, MIA, ANA]))
  await page.goto('/staff')
  await expect(lines(page)).toHaveText(['Leo Santos', 'Ramon Lim', 'Mia Cruz', 'Ana Reyes'])
  await expect(page.locator('.queue li').nth(2)).toContainText('Urgent, 11 min')
  await expect(page.locator('.queue li').nth(1)).not.toContainText('Urgent')
})

test('[screen-desk] a new proof appears by itself and moves nothing that the clerk is reading', async ({ page, api }) => {
  counter(api).on(DESK, desk([MIA, ANA]))
  await page.goto('/staff')
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeVisible()
  await page.getByLabel('What arrived').fill('850')
  const before = await card(page).boundingBox()
  api.on(DESK, desk([LEO, MIA, ANA, line('p9', 'Carla Diaz', { code: 'CD3-4EF' })]))
  await page.clock.runFor(5500)
  await expect(lines(page)).toHaveText(['Leo Santos', 'Mia Cruz', 'Ana Reyes', 'Carla Diaz'])
  await expect(page).toHaveTitle(/^4 to check/)
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeVisible()
  await expect(page.getByLabel('What arrived')).toHaveValue('850')
  expect(await card(page).boundingBox()).toEqual(before)
  expect(api.called(DESK).every((request) => request.headers().background === '1')).toBe(true)
})

test('[screen-desk] approving sends what arrived once, and the next oldest opens with the focus on it', async ({ page, api }) => {
  counter(api).on(APPROVE, () => {
    api.on(DESK, desk([MIA, ANA, RAMON]))
    return decided(LEO, 'approved')
  })
  await page.goto('/staff')
  await expect(page.getByLabel('What arrived')).toHaveValue('400.00')
  await page.getByLabel('What arrived').fill('₱1,400')
  await approve(page).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  await expect(card(page).locator('.said')).toContainText('Approved: Leo Santos, Court 4, 6 to 7 PM. The email goes out now. The extra money stands on To settle.')
  await expect(lines(page)).toHaveText(['Mia Cruz', 'Ana Reyes', 'Ramon Lim'])
  const sent = api.called(APPROVE)
  expect(sent.map((request) => request.postDataJSON() as ApproveRequest)).toEqual([{ amount_arrived: '1400.00' }])
  expect(sent[0].headers()['idempotency-key']).toMatch(/^[0-9a-f-]{36}$/)
})

test('[screen-desk] a number that was used before names the booking and its date, and approving asks why', async ({ page, api }) => {
  counter(api).on('GET /api/staff/payments/p1', reused()).on(APPROVE, decided(LEO, 'approved'))
  await page.goto('/staff')
  await expect(card(page)).toContainText('This reference number was used on 3 Dec. Booking M4P-9RD.')
  await expect(card(page).getByRole('link', { name: 'M4P-9RD' })).toHaveAttribute('href', '/staff/bookings/M4P-9RD')
  await approve(page).click()
  const why = page.getByLabel('To approve anyway, write why')
  await expect(why).toBeFocused()
  expect(api.called(APPROVE)).toEqual([])
  await why.fill('Paid twice by mistake, both arrived')
  await approve(page).click()
  await expect.poll(() => api.called(APPROVE).map((request) => request.postDataJSON() as ApproveRequest)).toEqual([
    { amount_arrived: '400.00', reuse_reason: 'Paid twice by mistake, both arrived' },
  ])
})

test('[screen-desk] rejecting shows what the player reads, and can be taken back', async ({ page, api }) => {
  counter(api)
    .on('POST /api/staff/payments/p1/reject', () => {
      api.on(DESK, desk([MIA, ANA, RAMON]))
      return decided(LEO, 'rejected')
    })
    .on('POST /api/staff/payments/p1/take-back', () => {
      api.on(DESK, desk())
      return payment(LEO)
    })
  await page.goto('/staff')
  await page.getByRole('button', { name: 'Reject with a reason' }).click()
  await expect(page.getByLabel('Why it is rejected')).toBeFocused()
  await page.getByRole('button', { name: 'Reject and tell the player' }).click()
  await expect(page.getByLabel('Why it is rejected')).toHaveAccessibleDescription('Choose the reason. The player reads it.')
  await page.getByLabel('Why it is rejected').selectOption('Reference number not found')
  await expect(card(page)).toContainText('Leo Santos reads: We could not find the reference number.')
  await page.getByRole('button', { name: 'Reject and tell the player' }).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  expect(api.called('POST /api/staff/payments/p1/reject').map((request) => request.postDataJSON() as RejectRequest)).toEqual([
    { reason: 'number_not_found', amount_arrived: '0.00' },
  ])
  await page.getByRole('button', { name: 'Take it back' }).click()
  await expect(card(page).getByRole('heading', { name: 'Leo Santos' })).toBeVisible()
  await expect(card(page).locator('.said')).toContainText('Taken back: Leo Santos')
  await expect(lines(page)).toHaveCount(4)
})

test('[screen-desk] somebody else was first: the decision is shown, nothing changes, the next one opens', async ({ page, api }) => {
  counter(api).on(APPROVE, () => {
    api.on(DESK, desk([MIA, ANA, RAMON]))
    return refuse(409, problem('decided', 'Already approved by Mia, 5:12 PM', { data: decided(LEO, 'approved', 'Mia', '2027-03-03T09:12:00Z') }))
  })
  await page.goto('/staff')
  await approve(page).click()
  await expect(card(page).locator('.said')).toHaveText('Already approved by Mia, 5:12 PM. Nothing was changed. Showing the next one.')
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
})

test('[screen-desk] decided elsewhere while it lies open: it stays until the clerk goes on', async ({ page, api }) => {
  counter(api)
  await page.goto('/staff')
  await expect(approve(page)).toBeVisible()
  api.on(DESK, desk([MIA, ANA, RAMON])).on('GET /api/staff/payments/p1', decided(LEO, 'approved', 'Mia', '2027-03-03T09:12:00Z'))
  await page.clock.runFor(5500)
  await expect(lines(page)).toHaveCount(3)
  await page.clock.runFor(5500)
  await expect(card(page)).toContainText('Already approved by Mia, 5:12 PM.')
  await expect(approve(page)).toHaveCount(0)
  await page.getByRole('button', { name: 'Show the next one' }).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeVisible()
})

test('[screen-desk] a wrong reference number is corrected in place', async ({ page, api }) => {
  counter(api).on('POST /api/staff/payments/p1/reference', payment(LEO, { reference_number: '5021334771200' }))
  await page.goto('/staff')
  await page.getByRole('button', { name: 'Correct' }).click()
  const field = page.getByLabel('Reference number on the screenshot')
  await expect(field).toBeFocused()
  await field.fill('5021 334 771 200')
  await field.press('Enter')
  await expect(card(page).locator('.reference')).toHaveText('5021334771200')
  await expect(field).toHaveCount(0)
})

test('[screen-desk] at 768 the open payment covers the list and has a way back', async ({ page, api }) => {
  counter(api)
  await page.setViewportSize({ width: 768, height: 1024 })
  await page.goto('/staff')
  await expect(card(page)).toBeHidden()
  await page.getByRole('link', { name: /Mia Cruz.*Urgent/ }).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  await expect(lines(page).first()).toBeHidden()
  await page.getByRole('link', { name: 'Back to the list' }).click()
  await expect(card(page)).toBeHidden()
  await expect(page.getByRole('heading', { level: 1 })).toBeFocused()
})

test('[screen-desk] the scan field takes a code to the door page, and never through the address', async ({ page, api }) => {
  counter(api)
  await page.goto('/staff')
  await page.getByLabel('Scan a QR code or type a booking code').fill('kt7 42q')
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL('/staff/check-in')
})

test('[screen-offline-desk] without a connection the courts stay, the time is told, and nothing can be changed until it is back', async ({ page, api }) => {
  counter(api)
  await page.goto('/staff')
  await expect(approve(page)).toBeEnabled()
  api.on(DESK, noConnection)
  await page.clock.runFor(6000)
  await expect(page.getByText(/^No connection\. Last updated 5:15 PM\.$/)).toBeVisible()
  await expect(page.getByRole('list', { name: 'Court 4' })).toContainText('Tina Yu')
  await expect(approve(page)).toBeDisabled()
  await expect(page.getByRole('button', { name: 'Reject with a reason' })).toBeDisabled()
  await expect(page.getByRole('button', { name: 'Correct' })).toBeDisabled()
  await expect(card(page)).toContainText('These buttons are off until the connection is back.')
  api.on(DESK, desk())
  await page.clock.runFor(5500)
  await expect(approve(page)).toBeEnabled()
  await expect(page.getByText(/^No connection/)).toHaveCount(0)
})
