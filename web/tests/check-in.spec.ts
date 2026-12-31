import type { CheckInRequest, NoCardRequest } from '../src/lib/api'
import { noCamera, showToCamera } from './camera'
import { bookingLine, counter, door, REASON_NEEDED, record, senior } from './desk.fixtures'
import { me, problem, venue } from './fixtures'
import { expect, noConnection, refuse, test, type Api } from './harness'

const CHECK_IN = 'POST /api/staff/check-in'
const DOOR_CODE = 'V9kT-made-up-door-code-of-ana-0001'
const staff = (api: Api) => api.on('GET /api/venue', venue()).on('GET /api/staff/me', me())
const asked = (api: Api) => api.called(CHECK_IN).map((request) => request.postDataJSON() as CheckInRequest)
const yes = () => door('in', 'Court 2, 7 to 8 PM, Ana Reyes, paid', bookingLine({ checked_in_at: '2027-03-03T10:52:00Z' }))

test('[screen-check-in] the camera reads a QR code by itself, and sends the same code only once', async ({ page, api }) => {
  staff(api).on(CHECK_IN, yes())
  await showToCamera(page, DOOR_CODE)
  await page.goto('/staff/check-in')
  await expect(page.getByRole('heading', { name: 'Checked in', exact: true })).toBeVisible({ timeout: 10_000 })
  await expect(page.locator('.bz-letter').getByText('Court 2, 7 to 8 PM, Ana Reyes, paid')).toBeVisible()
  await page.clock.runFor(2000)
  expect(asked(api)).toEqual([{ code: DOOR_CODE }])
})

test('[screen-check-in] without a camera the field takes over, ready to type', async ({ page, api }) => {
  staff(api).on(CHECK_IN, door('not_found', 'Not found', null))
  await noCamera(page, 'NotAllowedError')
  await page.goto('/staff/check-in')
  await expect(page.getByLabel('Booking code')).toBeFocused()
  await expect(page.getByText('The browser may not use the camera.')).toBeVisible()
  await page.keyboard.type('kt7 42q')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: 'Not checked in' })).toBeVisible()
  await expect(page.locator('.bz-card .warn').getByText('Not found', { exact: true })).toBeVisible()
  await expect(page.locator('.bz-card .warn')).toHaveCSS('border-top-width', '3px')
  await expect(page.getByLabel('Booking code')).toHaveValue('')
  expect(asked(api)).toEqual([{ code: 'kt7 42q' }])
})

test('[screen-check-in] a legal discount: the right card first, then the same code with that word', async ({ page, api }) => {
  staff(api).on(CHECK_IN, (request) => ((request.postDataJSON() as CheckInRequest).card_seen ? yes() : senior()))
  await showToCamera(page, DOOR_CODE)
  await page.goto('/staff/check-in')
  await expect(page.getByRole('heading', { name: 'Look at the card first' })).toBeFocused({ timeout: 10_000 })
  await expect(page.getByRole('status').filter({ hasText: 'Senior citizen' })).toContainText('Ana Reyes')
  await page.getByRole('button', { name: 'The card is right, check in' }).click()
  await expect(page.getByRole('heading', { name: 'Checked in', exact: true })).toBeVisible()
  expect(asked(api)).toEqual([{ code: DOOR_CODE }, { code: DOOR_CODE, card_seen: true }])
})

test('[screen-check-in] no card: the difference is paid, and the player is in', async ({ page, api }) => {
  const NO_CARD = 'POST /api/staff/bookings/KT7-42Q/no-card'
  staff(api).on(CHECK_IN, senior()).on(NO_CARD, record({ booking: yes().booking! }))
  await noCamera(page, 'NotFoundError')
  await page.goto('/staff/check-in')
  await page.getByLabel('Booking code').fill('KT7-42Q')
  await page.keyboard.press('Enter')
  await page.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
  await page.getByRole('button', { name: 'GCash' }).click()
  await page.getByRole('button', { name: '₱114.29 is paid, check in' }).click()
  await expect(page.getByLabel('Reference number')).toBeFocused()
  expect(api.called(NO_CARD)).toEqual([])
  await page.getByLabel('Reference number').fill('5021 334 771 209')
  await page.getByRole('button', { name: '₱114.29 is paid, check in' }).click()
  await expect(page.getByText('Court 2, 7 to 8 PM, Ana Reyes, paid')).toBeVisible()
  expect(api.called(NO_CARD).map((request) => request.postDataJSON() as NoCardRequest)).toEqual([{ method: 'gcash', reference_number: '5021 334 771 209' }])
})

test('[screen-check-in] no card: the paper invoice that is cancelled is shown, and a mistyped number is corrected first', async ({ page, api }) => {
  const NO_CARD = 'POST /api/staff/bookings/KT7-42Q/no-card'
  const sentence = 'Another booking has this number.'
  staff(api)
    .on(CHECK_IN, senior('A-000132'))
    .on(NO_CARD, () => refuse(400, problem('invalid', sentence, { fields: { paper_number: sentence } })))
  await noCamera(page, 'NotFoundError')
  await page.goto('/staff/check-in')
  await page.getByLabel('Booking code').fill('KT7-42Q')
  await page.keyboard.press('Enter')
  await page.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
  const [paper, paid] = [page.getByLabel('Paper invoice that is cancelled, as on the paper'), page.getByRole('button', { name: '₱114.29 is paid, check in' })]
  await expect(paper).toHaveValue('A-000132')
  await paper.fill('')
  await paid.click()
  await expect(paper).toBeFocused()
  expect(api.called(NO_CARD)).toEqual([])
  await paper.fill('A-000231')
  await paid.click()
  await expect(page.getByText(sentence)).toHaveCount(1)
  await expect(paper).toBeFocused()
  api.on(NO_CARD, record({ booking: yes().booking! }))
  await paper.fill('A-000123')
  await paid.click()
  await expect(page.getByText('Court 2, 7 to 8 PM, Ana Reyes, paid')).toBeVisible()
  expect(api.called(NO_CARD).map((request) => (request.postDataJSON() as NoCardRequest).paper_number)).toEqual(['A-000231', 'A-000123'])
})

test('[screen-check-in] no card: a paper invoice noted after the code was read is asked for', async ({ page, api }) => {
  const NO_CARD = 'POST /api/staff/bookings/KT7-42Q/no-card'
  const sentence = 'Type the number on the paper invoice.'
  staff(api)
    .on(CHECK_IN, senior())
    .on(NO_CARD, () => refuse(400, problem('invalid', sentence, { fields: { paper_number: sentence } })))
  await noCamera(page, 'NotFoundError')
  await page.goto('/staff/check-in')
  await page.getByLabel('Booking code').fill('KT7-42Q')
  await page.keyboard.press('Enter')
  await page.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
  await page.getByRole('button', { name: '₱114.29 is paid, check in' }).click()
  await expect(page.getByLabel('Paper invoice that is cancelled, as on the paper')).toBeFocused()
  await expect(page.getByText(sentence)).toHaveCount(1)
})

test('[screen-check-in] what was typed instead of a code is looked up under Bookings, and stays out of the address', async ({ page, api }) => {
  staff(api).on(CHECK_IN, door('not_found', 'Not found', null)).on('POST /api/staff/bookings/find', { rows: [], next: null })
  await noCamera(page, 'NotFoundError')
  await page.goto('/staff/check-in')
  await page.getByLabel('Booking code').fill('Ana Cruz')
  await page.keyboard.press('Enter')
  await page.getByRole('link', { name: 'Look under Bookings' }).click()
  await expect(page.getByLabel('Find a booking')).toHaveValue('Ana Cruz')
  await expect(page).toHaveURL('/staff/bookings')
})

test('[screen-check-in] no card: a number that was used before asks why, and another way of paying takes the question away', async ({ page, api }) => {
  const NO_CARD = 'POST /api/staff/bookings/KT7-42Q/no-card'
  staff(api).on(CHECK_IN, senior()).on(NO_CARD, () => refuse(400, REASON_NEEDED))
  await noCamera(page, 'NotFoundError')
  await page.goto('/staff/check-in')
  await page.getByLabel('Booking code').fill('KT7-42Q')
  await page.keyboard.press('Enter')
  await page.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
  await page.getByRole('button', { name: 'GCash' }).click()
  await page.getByLabel('Reference number').fill('5021 334 771 209')
  const [paid, why] = [page.getByRole('button', { name: '₱114.29 is paid, check in' }), page.getByLabel('To approve anyway, write why')]
  await paid.click()
  await expect(why).toBeFocused()
  await expect(page.getByText('This reference number was used on 3 Dec.')).toBeVisible()
  await expect(page.getByText('This proof was used before.')).toHaveCount(0)
  await page.getByRole('button', { name: 'Maya' }).click()
  await expect(why).toHaveCount(0)
  await paid.click()
  await why.fill('Paid twice, both arrived')
  api.on(NO_CARD, record({ booking: yes().booking! }))
  await paid.click()
  await expect(page.getByText('Court 2, 7 to 8 PM, Ana Reyes, paid')).toBeVisible()
  expect(api.called(NO_CARD).at(-1)!.postDataJSON() as NoCardRequest).toEqual({ method: 'maya', reference_number: '5021 334 771 209', reuse_reason: 'Paid twice, both arrived' })
})

test('[screen-check-in] a code that was used says so, and never that the player is not checked in', async ({ page, api }) => {
  staff(api).on(CHECK_IN, door('already_in', 'Already checked in at 6:52 PM by Ben'))
  await noCamera(page, 'NotFoundError')
  await page.goto('/staff/check-in')
  await page.getByLabel('Booking code').fill('KT7-42Q')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: 'Already checked in', exact: true })).toBeVisible()
  await expect(page.getByText('Already checked in at 6:52 PM by Ben')).toBeVisible()
  await expect(page.getByText('Not checked in')).toHaveCount(0)
})

test('[screen-check-in] a mistaken check-in is undone where it happened', async ({ page, api }) => {
  staff(api).on(CHECK_IN, yes()).on('POST /api/staff/bookings/KT7-42Q/undo-check-in', record())
  await noCamera(page, 'NotFoundError')
  await page.goto('/staff/check-in')
  await page.getByLabel('Booking code').fill('KT7-42Q')
  await page.keyboard.press('Enter')
  await page.getByRole('button', { name: 'Undo the check-in' }).click()
  await expect(page.getByRole('heading', { name: 'Checked in', exact: true })).toHaveCount(0)
  await expect(page.getByLabel('Booking code')).toBeFocused()
})

test('[screen-check-in] a code from the desk is looked up at once, and the lost connection gives a second chance with the same key', async ({ page, api }) => {
  counter(api).on(CHECK_IN, noConnection)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/staff')
  await page.getByLabel('Scan a QR code or type a booking code').fill('KT7-42Q')
  await page.keyboard.press('Enter')
  await expect(page.getByText('No connection. Check it and try again.')).toBeVisible()
  api.on(CHECK_IN, yes())
  await page.getByRole('button', { name: 'Try the same code again' }).click()
  await expect(page.getByRole('heading', { name: 'Checked in', exact: true })).toBeVisible()
  const keys = api.called(CHECK_IN).map((request) => request.headers()['idempotency-key'])
  expect(keys).toHaveLength(2)
  expect(keys[0]).toBe(keys[1])
  expect(page.url()).not.toContain('KT7')
})
