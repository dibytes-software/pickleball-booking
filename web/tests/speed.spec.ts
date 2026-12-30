import type { Browser, Page } from '@playwright/test'
import type { QuoteRequest } from '../src/lib/api'
import { held, NOW, quote, SECRET, TODAY, tonight, venue } from './fixtures'
import { Api, expect, test } from './harness'

// Slow mobile data: 1.6 Mbit a second, 150 ms delay. The tests answer the API themselves, off that line, so they wait
// for the delay here. The clock of the page runs, moved to the evening of the test venue.
// ponytail: canned answers, so these numbers leave the server out; run them against the real one once ops says how to start it

const late = <Asked extends unknown[]>(answer: (...asked: Asked) => object) => async (...asked: Asked) => {
  await new Promise((resolve) => setTimeout(resolve, 200))
  return answer(...asked)
}

type Seen = { shift: number; main: number; largest: string }
const seen = (page: Page) => page.evaluate(() => (window as unknown as { seen: Seen }).seen)

async function slowPhone(browser: Browser, baseURL: string | undefined) {
  const context = await browser.newContext({ baseURL, viewport: { width: 360, height: 740 }, permissions: ['clipboard-write'] })
  const page = await context.newPage()
  const api = new Api()
    .on('GET /api/venue', late(() => venue()))
    .on(`GET /api/days/${TODAY}`, late(() => tonight()))
    .on('GET /api/booking', late(() => held()))
    .on('POST /api/quote', late((request) => quote(request.postDataJSON() as QuoteRequest)))
  await page.route('**/api/**', api.handle)
  await page.addInitScript((evening) => {
    const clock = Date.now.bind(Date)
    const moved = evening - clock()
    Date.now = () => clock() + moved
    const notes = { shift: 0, main: 0, largest: '' }
    Object.assign(window, { seen: notes })
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries() as (PerformanceEntry & { value: number; hadRecentInput: boolean })[]) {
        if (!entry.hadRecentInput) notes.shift += entry.value
      }
    }).observe({ type: 'layout-shift', buffered: true })
    new PerformanceObserver((list) => {
      const last = list.getEntries().at(-1) as PerformanceEntry & { element?: Element }
      notes.main = last.startTime
      notes.largest = last.element?.outerHTML.slice(0, 90) ?? ''
    }).observe({ type: 'largest-contentful-paint', buffered: true })
  }, Date.parse(NOW))
  const line = await context.newCDPSession(page)
  await line.send('Network.enable')
  await line.send('Network.emulateNetworkConditions', { offline: false, latency: 150, downloadThroughput: 200_000, uploadThroughput: 93_750 })
  const weight = { bytes: 0 }
  line.on('Network.loadingFinished', (event) => (weight.bytes += event.encodedDataLength))
  return { page, weight }
}

/** When each thing of the first visit was asked for and there, for whoever has to make it faster. */
const timeline = (page: Page) =>
  page.evaluate(() =>
    performance
      .getEntriesByType('resource')
      .concat(performance.getEntriesByType('navigation'))
      .map((entry) => entry as PerformanceResourceTiming)
      .toSorted((a, b) => a.startTime - b.startTime)
      .map((one) => `  ${Math.round(one.startTime)} to ${Math.round(one.responseEnd)} ms, ${Math.round(one.encodedBodySize / 1000)} KB, ${new URL(one.name).pathname}`)
      .join('\n'),
  )

/** Everything is there, also what comes after the main content. */
async function whole(page: Page) {
  await page.locator('html.textures').waitFor({ state: 'attached' })
  await page.waitForLoadState('networkidle')
}

test('[main-content-speed] [NFR-4] the main content is there within 2.5 seconds on slow mobile data', async ({ browser, baseURL }) => {
  test.setTimeout(60_000)
  const runs: number[] = []
  for (let run = 0; run < 5; run++) {
    const { page } = await slowPhone(browser, baseURL)
    await page.goto('/', { waitUntil: 'commit' })
    await page.getByRole('link', { name: 'Book Court 2' }).waitFor()
    const chosen = await page.evaluate(() => performance.now())
    await page.locator('html.textures').waitFor({ state: 'attached' })
    const { main, largest } = await seen(page)
    runs.push(Math.max(chosen, main))
    if (run === 4) console.log(`one visit: hours after ${Math.round(chosen)} ms, largest piece after ${Math.round(main)} ms, ${largest}\n${await timeline(page)}`)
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
  console.log(`first visit ${Math.round(weight.bytes / 1000)} KB`)
  expect(weight.bytes).toBeLessThanOrEqual(600_000)
  await page.context().close()
})

const PAGES = [
  { name: 'home', path: '/', taps: [/^8 ?PM/, /^Any court/] },
  { name: 'book', path: '/book?from=2027-03-03T11:00:00Z&hours=1&court=2', taps: [/^Hold my court/] },
  { name: 'booking', path: `/booking#${SECRET}`, taps: [/^Copy the amount/, /^Maya/] },
]
for (const { name, path, taps } of PAGES) {
  test(`[tap-and-layout] [NFR-4] ${name}-nothing-jumps, and a tap is answered within 200 ms`, async ({ browser, baseURL }) => {
    const { page } = await slowPhone(browser, baseURL)
    await page.goto(path)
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
