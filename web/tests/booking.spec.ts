import type { Page, Request } from '@playwright/test'
import type { PlayerBooking, QuoteRequest } from '../src/lib/api'
import { confirmed, held, holdAnswer, problem, quote, ranOut, SECRET, TODAY, toCheck, tonight, venue } from './fixtures'
import { expect, noConnection, refuse, test, type Api } from './harness'

const path = `/booking#${SECRET}`
const PROOF = 'POST /api/booking/proof'
const shows = (api: Api, booking: PlayerBooking) => api.on('GET /api/venue', venue()).on('GET /api/booking', booking)
const screenshot = { name: 'screenshot.png', mimeType: 'image/png', buffer: Buffer.from('a picture') }
const keyOf = (request: Request) => request.headers()['idempotency-key']
const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText())
const h1 = (page: Page) => page.getByRole('heading', { level: 1 })

test('[screen-pay] at 360 pixels the time left, the amount and the account number are visible together', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  await expect(page.getByRole('timer')).toHaveText('14:32')
  for (const words of ['14:32', '₱400.00', '0917 000 0000']) await expect(page.getByText(words, { exact: true })).toBeInViewport({ ratio: 1 })
  await expect(page.getByText('in the name of Sample Venue')).toBeVisible()
})

test('[screen-pay] [FR-9] Copy puts 400.00 on the clipboard and says so for 2 seconds, also to a screen reader', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  await page.getByRole('button', { name: 'Copy the amount' }).click()
  expect(await clipboard(page)).toBe('400.00')
  await expect(page.getByRole('button', { name: 'Copied' })).toBeVisible()
  await expect(page.getByRole('status').filter({ hasText: 'Copied: amount' })).toBeAttached()
  await page.clock.runFor(2100)
  await expect(page.getByRole('button', { name: 'Copy the amount' })).toHaveText('Copy')

  await page.getByRole('button', { name: 'Maya' }).click()
  await expect(page.getByText('0917 000 0001', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Copy the Maya number' }).click()
  expect(await clipboard(page)).toBe('09170000001')
})

test('[FR-9] the payment QR code can be saved as a picture', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Save the QR code to my photos' }).click()
  expect((await download).suggestedFilename()).toBe('GCash-qr.png')
})

test('[screen-pay] the countdown runs on the time of the server and is not read out every second', async ({ page, api }) => {
  await page.clock.setSystemTime(new Date('2027-03-03T09:00:00Z')) // this phone is 15 minutes slow
  shows(api, held())
  await page.goto(path)
  const timer = page.getByRole('timer')
  await expect(timer).toHaveText('14:32')
  await page.clock.runFor(2000)
  await expect(timer).toHaveText('14:30')
  await expect(timer).not.toHaveAttribute('aria-live')
  const live = page.locator('[aria-live], [role=status], [role=alert]')
  expect((await live.allTextContents()).join('')).toBe('')
})

test('[FR-10] after a lost connection "Send proof" goes out again with the same key, and the clock stops when it has arrived', async ({ page, api }) => {
  shows(api, held()).on(PROOF, noConnection)
  await page.goto(path)
  await page.getByLabel('Add your screenshot').setInputFiles(screenshot)
  await expect(page.getByText('screenshot.png')).toBeVisible()
  await page.getByLabel('Reference number').fill('5021 334 771209')
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(page.getByRole('alert')).toHaveText('No connection. Check it and try again.')
  await expect(page.getByRole('timer')).toBeVisible()
  await expect(page.getByLabel('Reference number')).toHaveValue('5021 334 771209')

  shows(api, toCheck()).on(PROOF, toCheck())
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(h1(page)).toHaveText("We're checking your payment")
  await expect(h1(page)).toBeFocused()
  await expect(page.getByRole('timer')).toHaveCount(0)
  await expect(page.locator('.bz-ledger')).toHaveText(/Tonight7 to 8 PMYou sent₱400\.00Sent at5:09 PM/)

  const [first, second] = api.called(PROOF)
  expect(keyOf(second)).toBe(keyOf(first))
  expect(second.headers().authorization).toBe(`Booking ${SECRET}`)
  const body = second.postDataBuffer()?.toString() ?? ''
  for (const part of ['name="method"', 'gcash', 'name="reference_number"', 'name="picture"; filename="screenshot.png"']) expect(body).toContain(part)
})

test('[FR-10] a file that is no picture is explained at once and nothing is sent', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  await page.getByLabel('Add your screenshot').setInputFiles({ name: 'invoice.pdf', mimeType: 'application/pdf', buffer: Buffer.from('x') })
  await page.getByLabel('Reference number').fill('5021334771209')
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(page.getByLabel('Add your screenshot')).toBeFocused()
  await expect(page.getByLabel('Add your screenshot')).toHaveAccessibleDescription(/This file is not a JPG, PNG or WebP picture\. Add a screenshot\./)
  expect(api.called(PROOF)).toEqual([])
})

test('[FR-7] [FR-11] at 0:00 the page says that the hold ran out, keeps what was typed and still takes proof', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  await page.getByLabel('Reference number').fill('5021334771209')
  await page.getByLabel('Add your screenshot').setInputFiles(screenshot)
  shows(api, ranOut({ now: '2027-03-03T09:29:40Z' })).on(PROOF, toCheck())
  await page.clock.fastForward(14 * 60_000 + 33_000)
  await expect(h1(page)).toHaveText('Your 15 minutes are over')
  await expect(page.getByText('Court 2, tonight, 7 to 8 PM, is free for everyone again.')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Pick a new time' })).toHaveAttribute('href', `/?day=${TODAY}`)
  await expect(page.getByLabel('Reference number')).toHaveValue('5021334771209')
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(h1(page)).toHaveText("We're checking your payment")
})

test('[screen-pay] [FR-12] when the clerk approves, the page says so within 10 seconds, without a reload', async ({ page, api }) => {
  shows(api, toCheck())
  await page.goto(path)
  await expect(h1(page)).toHaveText("We're checking your payment")
  await page.evaluate(() => Object.assign(window, { sameDocument: true }))
  shows(api, confirmed())
  await page.clock.runFor(10_000)
  await expect(h1(page)).toHaveText('Court 2 is yours')
  await expect(h1(page)).toBeFocused()
  await expect(page.getByText('Tonight, 7 to 8 PM')).toBeVisible()
  await expect(page.getByText('KT7-42Q', { exact: true })).toBeVisible()
  const code = page.getByRole('img', { name: 'QR code for the door, booking code KT7-42Q' })
  await expect.poll(() => code.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0)
  expect(await page.evaluate(() => 'sameDocument' in window)).toBe(true)
  await expect(page.getByRole('link', { name: 'Directions' })).toHaveAttribute('href', /12%20Sample%20Street/)

  api.on('GET /api/booking/documents/d1', { pdf: true })
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Save invoice 118' }).click()
  expect((await download).suggestedFilename()).toBe('invoice-118.pdf')
})

test('[FR-12] the private link goes to the server in a header only, and "My booking" finds the way back', async ({ page, api }) => {
  shows(api, held()).on(`GET /api/days/${TODAY}`, tonight())
  await page.goto(path)
  await expect(page.getByRole('timer')).toBeVisible()
  expect(api.calls.every(({ request }) => !request.url().includes(SECRET))).toBe(true)
  expect(api.called('GET /api/booking')[0].headers().authorization).toBe(`Booking ${SECRET}`)
  await page.getByRole('link', { name: 'Cancel' }).click()
  await page.getByRole('link', { name: 'My booking' }).click()
  await expect(page).toHaveURL(path)
  await expect(page.getByRole('timer')).toBeVisible()
})

test('[venue-photo] no photo is loaded on /book and /booking', async ({ page, api }) => {
  shows(api, held())
    .on(`GET /api/days/${TODAY}`, tonight())
    .on('POST /api/quote', (request) => quote(request.postDataJSON() as QuoteRequest))
  const pictures: string[] = []
  page.on('request', (request) => request.resourceType() === 'image' && pictures.push(new URL(request.url()).pathname))
  for (const [address, words] of [['/book?from=2027-03-03T11:00:00Z&hours=1&court=2', 'Tonight, ₱400.00'], [path, '14:32']]) {
    await page.goto(address)
    await expect(page.getByText(words, { exact: true })).toBeVisible()
    await page.locator('html.textures').waitFor({ state: 'attached' })
    await expect.poll(() => pictures).toContain('/media/felt.webp') // so the list does fill up
    expect(pictures.filter((picture) => picture.includes('venue-photo'))).toEqual([])
    expect(await page.locator('img').count()).toBe(0)
    pictures.length = 0
  }
})

test('[FR-12] a wrong link shows nothing and is forgotten',async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on('GET /api/booking', () => refuse(404, problem('not_found', 'Not found.')))
  await page.goto(path)
  await expect(h1(page)).toHaveText('We cannot find this booking')
  expect(await page.evaluate(() => sessionStorage.length)).toBe(0)
})

for (const reducedMotion of ['no-preference', 'reduce'] as const) test(`[NFR-13] [design-motion] from the first page to the proof with the keyboard alone (${reducedMotion})`, async ({ page, api }) => {
  await page.emulateMedia({ reducedMotion })
  shows(api, held())
    .on(`GET /api/days/${TODAY}`, tonight())
    .on('POST /api/quote', (request) => quote(request.postDataJSON() as QuoteRequest))
    .on('POST /api/bookings', holdAnswer())
    .on(PROOF, () => {
      shows(api, toCheck())
      return toCheck()
    })
  /** Tab until this is reached; whatever has the focus has to show it. */
  const reach = async (name: string | RegExp) => {
    for (let press = 0; press < 40; press++) {
      await page.keyboard.press('Tab')
      const focused = page.locator(':focus')
      const found = await focused.evaluate((element, wanted) => {
        const label = (element as HTMLInputElement).labels?.[0]
        const shown = label && element.matches('.sr-only') ? label : element
        const visible = getComputedStyle(shown).outlineStyle !== 'none'
        return { text: element.getAttribute('aria-label') ?? label?.textContent ?? element.textContent ?? '', visible, wanted }
      }, String(name))
      expect(found.visible, `the focus on "${found.text}" can be seen`).toBe(true)
      if (typeof name === 'string' ? found.text.trim() === name : name.test(found.text)) return
    }
    throw new Error(`Tab does not reach ${name}`)
  }
  await page.goto('/')
  await page.getByText('Book Court 2').waitFor()
  await reach('Court 5')
  await page.keyboard.press('Space')
  await reach('Book Court 5')
  await page.keyboard.press('Enter')
  await expect(h1(page)).toBeFocused()
  await reach('Name')
  await page.keyboard.type('Ana Reyes')
  await reach('Email')
  await page.keyboard.type('ana@example.com')
  await reach('Mobile number')
  await page.keyboard.type('0917 000 0001')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('timer')).toBeVisible()
  await reach('Copy the amount')
  await page.keyboard.press('Enter')
  expect(await clipboard(page)).toBe('400.00')
  await reach('Add your screenshot')
  const chooser = page.waitForEvent('filechooser')
  await page.keyboard.press('Enter')
  await (await chooser).setFiles(screenshot)
  await reach('Reference number')
  await page.keyboard.type('5021334771209')
  await page.keyboard.press('Enter')
  await expect(h1(page)).toHaveText("We're checking your payment")
})
