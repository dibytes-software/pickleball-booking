import type { Locator, Page, Request } from '@playwright/test'
import type { PlayerBooking, QuoteRequest } from '../src/lib/api'
import { confirmed, held, problem, quote, ranOut, SECRET, TODAY, toCheck, tonight, venue } from './fixtures'
import { expect, never, noConnection, refuse, test, type Api } from './harness'

const path = `/booking#${SECRET}`
const PROOF = 'POST /api/booking/proof'
const shows = (api: Api, booking: PlayerBooking) => api.on('GET /api/venue', venue()).on('GET /api/booking', booking)
const screenshot = { name: 'screenshot.png', mimeType: 'image/png', buffer: Buffer.from('a picture') }
const keyOf = (request: Request) => request.headers()['idempotency-key']
const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText())
/** The clock of the page runs, and a busy runner may take some seconds to open it: 14:32 down to 14:10. */
const NEARLY_15 = /^14:[1-3]\d$/
const secondsLeft = async (page: Page) => {
  const [minutes, seconds] = (await page.getByRole('timer').innerText()).split(':').map(Number)
  return minutes * 60 + seconds
}
const h1 = (page: Page) => page.getByRole('heading', { level: 1 })

test('[screen-pay] at 360 pixels the time left, the amount and the account number are visible together', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  await expect(page.getByRole('timer')).toHaveText(NEARLY_15)
  await expect(page.getByRole('timer')).toBeInViewport({ ratio: 1 })
  for (const words of ['₱400.00', '0917 000 0000']) await expect(page.getByText(words, { exact: true })).toBeInViewport({ ratio: 1 })
  await expect(page.getByText('in the name of Sample Venue')).toBeVisible()
  await expect(page.getByText('Keep this page open until you have sent your proof.')).toBeVisible()
  await expect(page.getByText('If you do not pay, the court is free for everyone again when the time is over.')).toBeVisible()
})

test('[screen-pay] the account number stays on one line at 320 pixels too, and Copy stands under it only there', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  const box = async (what: Locator) => (await what.boundingBox())!
  for (const [width, under] of [[320, true], [360, false]] as const) {
    await page.setViewportSize({ width, height: 740 })
    const number = await box(page.getByText('0917 000 0000', { exact: true }))
    expect(number.height).toBeLessThan(40)
    expect((await box(page.getByRole('button', { name: 'Copy the GCash number' }))).y > number.y + number.height).toBe(under)
  }
})

test('[screen-pay] [FR-9] Copy puts 400.00 on the clipboard and says so for 2 seconds, also to a screen reader', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  await page.getByRole('button', { name: 'Copy the amount' }).waitFor()
  await page.clock.pauseAt('2027-03-03T09:16:00Z') // from here on only runFor moves the time
  await page.getByRole('button', { name: 'Copy the amount' }).click()
  expect(await clipboard(page)).toBe('400.00')
  await expect(page.getByRole('button', { name: 'Copied' })).toBeVisible()
  await expect(page.getByRole('status').filter({ hasText: 'Copied: amount' })).toBeAttached()
  await page.clock.runFor(1900)
  await expect(page.getByRole('button', { name: 'Copied' })).toBeVisible()
  await page.clock.runFor(200)
  await expect(page.getByRole('button', { name: 'Copy the amount' })).toHaveText('Copy')
  await page.clock.resume()

  await page.getByRole('button', { name: 'Maya' }).click()
  await expect(page.getByText('0917 000 0001', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Copy the Maya number' }).click()
  expect(await clipboard(page)).toBe('09170000001')
  await expect(page.getByRole('button', { name: 'Copied' })).toBeVisible()
  // the next number was not copied by anybody, so nothing beside it may say so
  await page.getByRole('button', { name: 'GCash' }).click()
  expect(await page.getByRole('button', { name: 'Copied' }).count()).toBe(0)
})

test('[FR-9] the payment QR code can be saved as a picture', async ({ page, api }) => {
  shows(api, held())
  await page.goto(path)
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Save the GCash QR code' }).click()
  expect((await download).suggestedFilename()).toBe('GCash-qr.jpg')
})

test('[screen-pay] the countdown runs on the time of the server and is not read out every second', async ({ page, api }) => {
  await page.clock.setSystemTime(new Date('2027-03-03T09:00:00Z')) // this phone is 15 minutes slow
  shows(api, held())
  await page.goto(path)
  const timer = page.getByRole('timer')
  await expect(timer).toHaveText(NEARLY_15)
  api.on('GET /api/booking', never) // each canned answer says 14:32 again
  const before = await secondsLeft(page)
  await page.clock.runFor(8000)
  expect(before - (await secondsLeft(page))).toBeGreaterThanOrEqual(8)
  await expect(timer).not.toHaveAttribute('aria-live')
  const live = page.locator('[aria-live], [role=status], [role=alert]')
  expect((await live.allTextContents()).join('')).toBe('')
})

test('[FR-10] after a lost connection "Send proof" goes out again with the same key, and the clock stops when it has arrived', async ({ page, api }) => {
  shows(api, held()).on(PROOF, noConnection)
  await page.goto(path)
  await page.getByLabel('Add your screenshot').setInputFiles({ ...screenshot, buffer: await page.screenshot() })
  await expect(page.getByText('screenshot.png')).toBeVisible()
  await expect(page.locator('.file canvas')).toBeVisible()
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
  await expect(page.locator('.bz-ledger')).toHaveText(/Tonight7\sto\s8\sPMYou sent₱400\.00Sent at5:09 PM/)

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

  // what was wrong is mended, so nothing says any more that it is wrong
  await page.getByLabel('Reference number').fill('12')
  await page.getByRole('button', { name: 'Send proof' }).click()
  await expect(page.locator('.wrong')).toHaveCount(2)
  await page.getByLabel('Reference number').fill('5021334771209')
  await expect(page.locator('.wrong')).toHaveText([/^This file is not/])
  await expect(page.getByLabel('Reference number')).toBeFocused()
  await page.getByLabel('Add your screenshot').setInputFiles(screenshot)
  await expect(page.locator('.wrong, [aria-invalid]')).toHaveCount(0)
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
  await page.getByRole('link', { name: 'See other courts' }).click()
  await page.getByRole('link', { name: 'My booking' }).click()
  await expect(page).toHaveURL(path)
  await expect(page.getByRole('timer')).toBeVisible()
})

test('whoever loses the tab before the proof finds the booking in a new one; after the proof nothing is left', async ({ page, api }) => {
  await page.context().route('**/api/**', api.handle)
  shows(api, held()).on(`GET /api/days/${TODAY}`, tonight())
  const kept = (tab: Page) => tab.evaluate(() => localStorage.length)
  const newTab = async () => {
    const tab = await page.context().newPage()
    await tab.goto('/')
    await tab.getByRole('link', { name: 'My booking' }).click()
    return tab
  }
  await page.goto(path)
  await expect(page.getByRole('timer')).toBeVisible()

  const second = await newTab()
  await page.close()
  await expect(second).toHaveURL(path)
  await expect(second.getByRole('timer')).toBeVisible()
  shows(api, toCheck()).on(PROOF, toCheck())
  await second.getByLabel('Add your screenshot').setInputFiles(screenshot)
  await second.getByLabel('Reference number').fill('5021334771209')
  await second.getByRole('button', { name: 'Send proof' }).click()
  await expect(h1(second)).toHaveText("We're checking your payment")
  expect(await kept(second)).toBe(0)
  await expect(h1(await newTab())).toHaveText('Open the link from our email')
})

test('a hold that has run out leaves no link behind, whichever page is open', async ({ page, api }) => {
  shows(api, held()).on(`GET /api/days/${TODAY}`, tonight())
  const kept = () => page.evaluate(() => localStorage.length)
  await page.goto(path)
  await expect(page.getByRole('timer')).toBeVisible()
  await page.goto('/')
  await expect(page.getByRole('link', { name: 'Book Court 2' })).toBeVisible()
  await page.clock.runFor(10_000)
  expect(await kept()).toBe(1)
  // the venue's answer says 5:15 PM again and again, so only the phone's clock goes on
  await page.clock.fastForward(15 * 60_000)
  await expect.poll(kept).toBe(0)
})

for (const [why, answer, words] of [
  ['refused', () => refuse(404, problem('not_ready', 'This paper is being printed. Please try again in a minute.')), 'This paper is being printed. Please try again in a minute.'],
  ['lost on the way', noConnection, 'No connection. Check it and try again.'],
] as const) {
  test(`[FR-12] an invoice that is ${why} says so and goes on saying it, and the next press saves it`, async ({ page, api }) => {
    shows(api, confirmed()).on('GET /api/booking/documents/d1', answer)
    await page.goto(path)
    const save = page.getByRole('button', { name: 'Save invoice 118' })
    await save.click()
    await expect(page.getByRole('alert')).toHaveText(words)
    await page.clock.runFor(11_000) // the page asks for the booking again meanwhile
    await expect.poll(() => api.called('GET /api/booking').length).toBeGreaterThan(1)
    await expect(page.getByRole('alert')).toHaveText(words)

    api.on('GET /api/booking/documents/d1', { pdf: true })
    const download = page.waitForEvent('download')
    await save.click()
    expect((await download).suggestedFilename()).toBe('invoice-118.pdf')
    await expect(page.getByRole('alert')).toHaveCount(0)
  })
}

test('[venue-photo] no photo is loaded on /book and /booking', async ({ page, api }) => {
  shows(api, held())
    .on(`GET /api/days/${TODAY}`, tonight())
    .on('POST /api/quote', (request) => quote(request.postDataJSON() as QuoteRequest))
  const pictures: string[] = []
  page.on('request', (request) => request.resourceType() === 'image' && pictures.push(new URL(request.url()).pathname))
  for (const [address, words] of [['/book?from=2027-03-03T11:00:00Z&hours=1&court=2', 'Tonight, ₱400.00'], [path, '₱400.00']]) {
    await page.goto(address)
    await expect(page.getByText(words, { exact: true })).toBeVisible()
    await page.locator('html.textures').waitFor({ state: 'attached' })
    await expect.poll(() => pictures).toContain('/media/felt.webp') // so the list does fill up
    expect(pictures.filter((picture) => picture.includes('venue-photo'))).toEqual([])
    expect(await page.locator('img').count()).toBe(0)
    pictures.length = 0
  }
})

test('[FR-12] a wrong link shows nothing and is forgotten', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on('GET /api/booking', () => refuse(404, problem('not_found', 'Not found.')))
  await page.goto(path)
  await expect(h1(page)).toHaveText('We cannot find this booking')
  expect(await page.evaluate(() => sessionStorage.length + localStorage.length)).toBe(0)
})
