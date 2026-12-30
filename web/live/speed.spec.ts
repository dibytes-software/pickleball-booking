import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { expect, test, type Browser, type Page } from '@playwright/test'
import type { HoldAnswer, HoldRequest } from '../src/lib/api'
import { momentIn, setClock } from './program'

// The first visit of a player on slow mobile data, 1.6 Mbit a second with 150 ms delay, against the running program.
// A day of its own, so that no other test has taken the courts.
const EVENING = '2027-03-17 17:15'

/** The test venue has a photo of one byte. These measurements need a real one: the stand-in that ships with the pages. */
test.beforeAll(async () => {
  const photo = readFileSync(new URL('../public/media/venue-photo.webp', import.meta.url)).toString('hex')
  const sql = `update picture set bytes = '\\x${photo}', width = 840, height = 560 where id = (select photo_id from venue);`
  const database = process.env.DATABASE_OWNER_URL ?? process.env.DATABASE_URL ?? 'postgres://postgres:ci-only@localhost:5432/booking'
  execFileSync('psql', [database, '-qv', 'ON_ERROR_STOP=1'], { input: sql })
})
test.beforeEach(() => setClock(EVENING))

type Seen = { shift: number; main: number }
const seen = (page: Page) => page.evaluate(() => (window as unknown as { seen: Seen }).seen)

async function slowPhone(browser: Browser, baseURL: string | undefined) {
  const context = await browser.newContext({ baseURL, viewport: { width: 360, height: 740 }, permissions: ['clipboard-write'] })
  const page = await context.newPage()
  await page.addInitScript((evening) => {
    // The day of the program, with a clock that runs: Playwright's own clock would stand in the way of measuring.
    const clock = Date.now.bind(Date)
    const moved = evening - clock()
    Date.now = () => clock() + moved
    const notes = { shift: 0, main: 0 }
    Object.assign(window, { seen: notes })
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries() as (PerformanceEntry & { value: number; hadRecentInput: boolean })[]) {
        if (!entry.hadRecentInput) notes.shift += entry.value
      }
    }).observe({ type: 'layout-shift', buffered: true })
    new PerformanceObserver((list) => {
      notes.main = list.getEntries().at(-1)!.startTime
    }).observe({ type: 'largest-contentful-paint', buffered: true })
  }, Date.parse(momentIn(EVENING)))
  const line = await context.newCDPSession(page)
  await line.send('Network.enable')
  await line.send('Network.emulateNetworkConditions', { offline: false, latency: 150, downloadThroughput: 200_000, uploadThroughput: 93_750 })
  const weight = { bytes: 0 }
  line.on('Network.loadingFinished', (event) => (weight.bytes += event.encodedDataLength))
  return { page, weight }
}

/** Everything is there, also what comes after the main content. */
async function whole(page: Page) {
  await page.locator('html.textures').waitFor({ state: 'attached' })
  await page.waitForLoadState('networkidle')
}

test('[main-content-speed] [NFR-4] the main content is there within 2.5 seconds on slow mobile data', async ({ browser, baseURL }) => {
  const runs: number[] = []
  for (let run = 0; run < 5; run++) {
    const { page } = await slowPhone(browser, baseURL)
    await page.goto('/', { waitUntil: 'commit' })
    await page.getByRole('link', { name: /^Book / }).waitFor()
    const chosen = await page.evaluate(() => performance.now())
    await page.locator('html.textures').waitFor({ state: 'attached' })
    runs.push(Math.max(chosen, (await seen(page)).main))
    await page.context().close()
  }
  const middle = runs.toSorted((a, b) => a - b)[2]
  console.log(`main content after ${runs.map(Math.round).join(', ')} ms, middle ${Math.round(middle)}`)
  expect(middle).toBeLessThanOrEqual(2500)
})

test('[first-visit-size] [NFR-4] the first visit weighs at most 600 KB with photo, letters and textures', async ({ browser, baseURL }) => {
  const { page, weight } = await slowPhone(browser, baseURL)
  await page.goto('/')
  await whole(page)
  const photo = page.locator('[data-slot=venue-photo]')
  expect(await photo.evaluate((image: HTMLImageElement) => image.naturalWidth), 'the photo is a real one').toBe(840)
  console.log(`first visit ${Math.round(weight.bytes / 1000)} KB`)
  expect(weight.bytes).toBeLessThanOrEqual(600_000)
  await page.context().close()
})

/** Ana holds any free court at 7 PM. The answer brings the private link. */
async function hold(page: Page) {
  await page.goto('/')
  const wish: HoldRequest = {
    court_id: null, hours: [momentIn('2027-03-17 19:00')], company: null, discount: null,
    name: 'Ana Reyes', email: 'ana@example.com', mobile: '0917 000 0001',
  }
  const answer = await page.evaluate(async (body) => {
    const headers = { 'content-type': 'application/json', 'idempotency-key': crypto.randomUUID() }
    const got = await fetch('/api/bookings', { method: 'POST', headers, body: JSON.stringify(body) })
    return { status: got.status, body: (await got.json()) as unknown }
  }, wish)
  expect(answer.status, JSON.stringify(answer.body)).toBeLessThan(300)
  return (answer.body as HoldAnswer).link
}

const PAGES = [
  { name: 'home', open: async () => '/', taps: [/^8 ?PM/, /^Any court/] },
  { name: 'book', open: async () => `/book?from=${momentIn('2027-03-17 20:00')}&hours=1`, taps: [/^Hold my court/] },
  { name: 'booking', open: hold, taps: [/^Copy the amount/, /^Maya/] },
]
for (const { name, open, taps } of PAGES) {
  test(`[tap-and-layout] [NFR-4] ${name}-nothing-jumps, and a tap is answered within 200 ms`, async ({ browser, baseURL, page: before }) => {
    const address = await open(before)
    const { page } = await slowPhone(browser, baseURL)
    await page.goto(address)
    await page.getByRole('button', { name: taps[0] }).waitFor()
    await whole(page)
    const { shift } = await seen(page)
    const waits: number[] = []
    for (const tap of taps) {
      const wait = await page.getByRole('button', { name: tap }).evaluate(
        (button: HTMLButtonElement) =>
          new Promise<number>((resolve) => {
            const start = performance.now()
            const watch = new MutationObserver(() => requestAnimationFrame(() => resolve(performance.now() - start)))
            // not the whole page: the countdown changes it every second
            watch.observe(button.closest('form') ?? button, { attributes: true, childList: true, characterData: true, subtree: true })
            button.click()
          }),
      )
      waits.push(wait)
    }
    console.log(`${name}: layout shift ${shift.toFixed(3)}, taps answered after ${waits.map(Math.round).join(', ')} ms`)
    expect(shift).toBeLessThanOrEqual(0.1)
    expect(Math.max(...waits)).toBeLessThanOrEqual(200)
    await page.context().close()
  })
}
