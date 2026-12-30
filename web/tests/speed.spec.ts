import type { Browser, Page } from '@playwright/test'
import { NOW, TODAY, tonight, venue } from './fixtures'
import { Api, expect, test } from './harness'

// Slow mobile data: 1.6 Mbit a second, 150 ms delay. The tests answer the API themselves, off that line, so they wait
// for the delay here. The clock of the page runs, moved to the evening of the test venue.
const late = (answer: object) => async () => {
  await new Promise((resolve) => setTimeout(resolve, 200))
  return answer
}

type Seen = { shift: number; main: number }
const seen = (page: Page) => page.evaluate(() => (window as unknown as { seen: Seen }).seen)

async function slowPhone(browser: Browser, baseURL: string | undefined) {
  const context = await browser.newContext({ baseURL, viewport: { width: 360, height: 740 } })
  const page = await context.newPage()
  const api = new Api().on('GET /api/venue', late(venue())).on(`GET /api/days/${TODAY}`, late(tonight()))
  await page.route('**/api/**', api.handle)
  await page.addInitScript((evening) => {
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
  }, Date.parse(NOW))
  const line = await context.newCDPSession(page)
  await line.send('Network.enable')
  await line.send('Network.emulateNetworkConditions', { offline: false, latency: 150, downloadThroughput: 200_000, uploadThroughput: 93_750 })
  const weight = { bytes: 0 }
  line.on('Network.loadingFinished', (event) => (weight.bytes += event.encodedDataLength))
  return { page, weight }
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
    runs.push(Math.max(chosen, (await seen(page)).main))
    await page.context().close()
  }
  const middle = runs.toSorted((a, b) => a - b)[2]
  console.log(`main content after ${runs.map(Math.round).join(', ')} ms, middle ${Math.round(middle)}`)
  expect(middle).toBeLessThanOrEqual(2500)
})

test('[NFR-4] [tap-and-layout] the first visit weighs at most 600 KB, nothing jumps, a tap is answered within 200 ms', async ({ browser, baseURL }) => {
  const { page, weight } = await slowPhone(browser, baseURL)
  await page.goto('/')
  await page.getByRole('link', { name: 'Book Court 2' }).waitFor()
  await page.locator('html.textures').waitFor({ state: 'attached' })
  await page.waitForLoadState('networkidle')
  const { shift } = await seen(page)
  console.log(`first visit ${Math.round(weight.bytes / 1000)} KB, layout shift ${shift.toFixed(3)}`)
  expect(weight.bytes).toBeLessThanOrEqual(600_000)
  expect(shift).toBeLessThanOrEqual(0.1)
  for (const name of [/^8 ?PM/, /^Any court/]) {
    const waited = await page.getByRole('button', { name }).evaluate(
      (button: HTMLButtonElement) =>
        new Promise<number>((resolve) => {
          const start = performance.now()
          const watch = new MutationObserver(() => requestAnimationFrame(() => resolve(performance.now() - start)))
          watch.observe(button, { attributes: true })
          button.click()
        }),
    )
    expect(waited).toBeLessThanOrEqual(200)
  }
  await page.context().close()
})
