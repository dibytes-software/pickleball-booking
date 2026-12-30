import { expect, test, type Browser, type CDPSession, type Page } from '@playwright/test'

// The first visit of a player on slow mobile data: 1.6 Mbit a second, 150 ms delay. speed.spec.ts measures the pages
// with the typed-in answers of serve.ts, live/speed.spec.ts the running program.

type Seen = { hours: number; largest: number; piece: string; shifts: { at: number; by: number }[] }
const seen = (page: Page) => page.evaluate(() => (window as unknown as { seen: Seen }).seen)

/** Runs in the page before everything else. Its clock says `evening` and runs on; Playwright's own clock would stand in
 *  the way of measuring. */
function watch(evening: number) {
  const clock = Date.now.bind(Date)
  const moved = evening - clock()
  Date.now = () => clock() + moved
  const notes: Seen = { hours: 0, largest: 0, piece: '', shifts: [] }
  Object.assign(window, { seen: notes })
  new PerformanceObserver((list) => {
    for (const entry of list.getEntries() as (PerformanceEntry & { value: number; hadRecentInput: boolean })[]) {
      if (!entry.hadRecentInput) notes.shifts.push({ at: entry.startTime, by: entry.value })
    }
  }).observe({ type: 'layout-shift', buffered: true })
  new PerformanceObserver((list) => {
    const last = list.getEntries().at(-1) as PerformanceEntry & { element?: Element }
    notes.largest = last.startTime
    notes.piece = last.element?.outerHTML.slice(0, 90) ?? ''
  }).observe({ type: 'largest-contentful-paint', buffered: true })
  // the way on is a link as soon as the free hours are there
  const look = () => {
    if (document.querySelector('a[href^="/book?from="]')) notes.hours = performance.now()
    else requestAnimationFrame(look)
  }
  look()
}

async function slowPhone(browser: Browser, baseURL: string | undefined, evening: string) {
  const context = await browser.newContext({ baseURL, viewport: { width: 360, height: 740 }, permissions: ['clipboard-write'] })
  const page = await context.newPage()
  await page.addInitScript(watch, Date.parse(evening))
  const line = await context.newCDPSession(page)
  await line.send('Network.enable')
  await line.send('Network.emulateNetworkConditions', { offline: false, latency: 150, downloadThroughput: 200_000, uploadThroughput: 93_750 })
  return { page, ...record(line) }
}

type Loaded = { path: string; from: number; to: number; bytes: number }
/** What goes over the line and when, in milliseconds since the first request. The page's own list leaves files out. */
function record(line: CDPSession) {
  const asked = new Map<string, { path: string; at: number }>()
  const files: Loaded[] = []
  let start = 0
  let moved = Date.now()
  line.on('Network.requestWillBeSent', ({ requestId, request, timestamp }) => {
    start ||= timestamp
    moved = Date.now()
    asked.set(requestId, { path: new URL(request.url).pathname, at: timestamp })
  })
  const over = (id: string, timestamp: number, bytes: number) => {
    const file = asked.get(id)
    moved = Date.now()
    asked.delete(id)
    if (file) files.push({ path: file.path, from: (file.at - start) * 1000, to: (timestamp - start) * 1000, bytes })
  }
  line.on('Network.loadingFinished', (event) => over(event.requestId, event.timestamp, event.encodedDataLength))
  line.on('Network.loadingFailed', (event) => over(event.requestId, event.timestamp, 0))
  /** Nothing has been on the line for half a second. */
  const quiet = () => expect.poll(() => asked.size === 0 && Date.now() - moved > 500, { timeout: 15_000 }).toBe(true)
  return { files, quiet }
}
const told = ({ path, from, to, bytes }: Loaded) => `  ${Math.round(from)} to ${Math.round(to)} ms, ${Math.round(bytes / 1000)} KB, ${path}`

/** The textures are asked for last, once the hours and the photo are there. */
const textured = (page: Page) => page.locator('html.textures').waitFor({ state: 'attached' })

/** Opens `/` and says when the hours and the photo were there. Read before the textures arrive, because with one of
 *  them a card counts as the largest piece, and they are no main content. */
async function firstVisit(browser: Browser, baseURL: string | undefined, evening: string) {
  const phone = await slowPhone(browser, baseURL, evening)
  await phone.page.goto('/', { waitUntil: 'commit' })
  await textured(phone.page)
  const { hours, largest, piece } = await seen(phone.page)
  expect(hours, 'the free hours are there').toBeGreaterThan(0)
  expect(piece, 'the largest piece is the photo').toContain('venue-photo')
  return { ...phone, hours, largest, main: Math.max(hours, largest) }
}

const answerTime = (button: HTMLButtonElement) =>
  new Promise<number>((resolve) => {
    const start = performance.now()
    const changes = new MutationObserver(() => requestAnimationFrame(() => resolve(performance.now() - start)))
    // not the whole page: the countdown changes it every second
    changes.observe(button.closest('form') ?? button, { attributes: true, childList: true, characterData: true, subtree: true })
    button.click()
  })

type Place = {
  /** The moment of the visit. */
  evening: string
  /** `/book` with a free hour. */
  book: string
  /** The private link of a booking that waits for its payment. */
  booking: (page: Page) => Promise<string>
}

export function speedTests({ evening, book, booking }: Place) {
  test('[main-content-speed] [NFR-4] the main content is there within 2.5 seconds on slow mobile data', async ({ browser, baseURL }) => {
    test.setTimeout(60_000)
    const runs: number[] = []
    for (let run = 0; run < 5; run++) {
      const { page, files, hours, largest, main } = await firstVisit(browser, baseURL, evening)
      runs.push(main)
      if (run === 4) console.log([`one visit: hours after ${Math.round(hours)} ms, photo after ${Math.round(largest)} ms`, ...files.map(told)].join('\n'))
      await page.context().close()
    }
    const middle = runs.toSorted((a, b) => a - b)[2]
    console.log(`main content after ${runs.map(Math.round).join(', ')} ms, middle ${Math.round(middle)}`)
    expect(middle).toBeLessThanOrEqual(2500)
  })

  test('[first-visit-size] [NFR-4] the first visit weighs at most 600 KB, and the textures come last and move nothing', async ({ browser, baseURL }) => {
    const { page, files, quiet, main } = await firstVisit(browser, baseURL, evening)
    await quiet()
    const { shifts } = await seen(page)
    const bytes = files.reduce((sum, file) => sum + file.bytes, 0)
    const textures = files.filter(({ path }) => /^\/media\/(felt|green|navy|gold|cream)\.webp$/.test(path))
    const first = Math.min(...textures.map(({ from }) => from))
    console.log(`first visit ${Math.round(bytes / 1000)} KB, main content after ${Math.round(main)} ms, ${textures.length} textures from ${Math.round(first)} ms`)
    expect(bytes).toBeLessThanOrEqual(600_000)
    expect(await page.locator('[data-slot=venue-photo]').evaluate((photo: HTMLImageElement) => photo.naturalWidth), 'the photo is a real one').toBeGreaterThan(300)
    expect(files.filter(({ path }) => path.endsWith('.woff2')).length, 'the letters are in it').toBeGreaterThan(1)
    expect(textures.length, 'the textures are in it').toBeGreaterThan(0)
    expect(first, 'the textures come after the main content').toBeGreaterThanOrEqual(main)
    expect(shifts.filter(({ at }) => at >= first), 'nothing moves when they arrive').toEqual([])
    await page.context().close()
  })

  const pages = [
    { name: 'home', address: async () => '/', taps: [/^8 ?PM/, /^Any court/] },
    { name: 'book', address: async () => book, taps: [/^Hold my court/] },
    { name: 'booking', address: booking, taps: [/^Copy the amount/, /^Maya/] },
  ]
  for (const { name, address, taps } of pages) {
    test(`[tap-and-layout] [NFR-4] ${name}-nothing-jumps, and a tap is answered within 200 ms`, async ({ browser, baseURL, page: before }) => {
      const path = await address(before)
      const { page, quiet } = await slowPhone(browser, baseURL, evening)
      await page.goto(path)
      await page.getByRole('button', { name: taps[0] }).waitFor()
      await textured(page)
      await quiet()
      const shift = (await seen(page)).shifts.reduce((sum, { by }) => sum + by, 0)
      const waits: number[] = []
      for (const tap of taps) waits.push(await page.getByRole('button', { name: tap }).evaluate(answerTime))
      console.log(`${name}: layout shift ${shift.toFixed(3)}, taps answered after ${waits.map(Math.round).join(', ')} ms`)
      expect(shift).toBeLessThanOrEqual(0.1)
      expect(Math.max(...waits)).toBeLessThanOrEqual(200)
      await page.context().close()
    })
  }
}
