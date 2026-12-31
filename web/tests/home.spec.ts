import { dayView, LAST_DAY, TODAY, tonight, venue } from './fixtures'
import { expect, test, type Api } from './harness'

const today = `GET /api/days/${TODAY}`
const evening = (api: Api) => api.on('GET /api/venue', venue()).on(today, tonight())

test('[screen-court-hours] [FR-1] without a tap: tonight, its prices, the next free hour and a free court', async ({ page, api }) => {
  evening(api)
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Play tonight')
  await expect(page.getByRole('button', { name: 'Today' })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByText('₱400 an hour')).toBeVisible()
  const seven = page.getByRole('button', { name: /^7 ?PM/ })
  await expect(seven).toContainText('2 free')
  await expect(seven).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByRole('button', { name: 'Court 2' })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByRole('button', { name: /^6 ?PM/ })).toContainText('Full')
  await expect(page.getByRole('button', { name: /^6 ?PM/ })).toBeDisabled()
  await expect(page.getByRole('button', { name: /^5 ?PM/ })).toContainText('Started')
  await expect(page.getByRole('button', { name: /^5 ?PM/ })).toBeDisabled()
  await expect(page.getByRole('link', { name: 'Book Court 2' })).toBeVisible()
})

test('[screen-court-hours] on a day with two prices every hour stands under its own', async ({ page, api }) => {
  const view = tonight()
  evening(api).on(today, { ...view, hours: view.hours.map((hour, i) => (i + 6 < 20 ? hour : { ...hour, price: '350.00' })) })
  await page.goto('/')
  const under = (price: string) => page.getByRole('group', { name: `${price} an hour` })
  await expect(under('₱400').getByRole('button')).toHaveText([/^5 ?PM/, /^6 ?PM/, /^7 ?PM/])
  await expect(under('₱350').getByRole('button')).toHaveText([/^8 ?PM/, /^9 ?PM/, /^10 ?PM/])
  for (const price of ['₱400', '₱350']) await expect(under(price).getByText(`${price} an hour`)).toBeVisible()
})

for (const wrong of ['2027-02-20', '2027-06-01']) {
  test(`a phone that believes it is ${wrong} asks once, and only for the day that the server has`, async ({ page, api }) => {
    evening(api)
    await page.clock.setSystemTime(new Date(`${wrong}T09:15:00Z`))
    await page.goto('/')
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Play tonight')
    await expect(page.getByRole('link', { name: 'Book Court 2' })).toBeVisible()
    expect(api.calls.map(({ name }) => name)).toEqual(['GET /api/venue', today])
  })
}

test('with forced colours the chosen day, hour and court still differ from the others', async ({ page, api }) => {
  await page.emulateMedia({ forcedColors: 'active' })
  evening(api)
  await page.goto('/')
  await expect(page.getByRole('link', { name: 'Book Court 2' })).toBeVisible()
  const back = (name: string | RegExp) => page.getByRole('button', { name }).evaluate((piece) => getComputedStyle(piece).backgroundColor)
  for (const [chosen, other] of [['Today', 'Tomorrow'], [/^7 ?PM/, /^8 ?PM/], ['Court 2', 'Court 5']]) expect(await back(chosen)).not.toBe(await back(other))
})

test('at 360 pixels the three days stand in one row and the main button in the first view; a wide page has no loose link', async ({ page, api }) => {
  evening(api)
  const box = async (role: 'button' | 'link' | 'main', name?: string) => (await page.getByRole(role, { name }).boundingBox())!
  await page.setViewportSize({ width: 360, height: 740 })
  await page.goto('/')
  await expect(page.getByRole('link', { name: 'Book Court 2' })).toBeInViewport({ ratio: 1 })
  const days = await Promise.all(['Today', 'Tomorrow', 'Another day'].map((name) => box('button', name)))
  expect(new Set(days.map(({ y }) => y)).size).toBe(1)
  await page.setViewportSize({ width: 360, height: 640 }) // what a browser leaves of a phone
  await expect(page.getByRole('link', { name: 'Book Court 2' })).toBeInViewport({ ratio: 1 })

  await page.setViewportSize({ width: 1280, height: 800 })
  const [main, mine, more] = [await box('main'), await box('link', 'My booking'), await box('link', 'Prices, rules and privacy')]
  expect(Math.abs(mine.x + mine.width - main.x - main.width)).toBeLessThan(2)
  expect(mine.y + mine.height).toBeLessThanOrEqual((await page.getByRole('heading', { level: 1 }).boundingBox())!.y)
  expect(more.y).toBeLessThan(560)
})

test('[FR-2] day 30, Court 2 and four hours in a row lead to the details; a fifth hour and a gap do not', async ({ page, api }) => {
  evening(api).on(`GET /api/days/${LAST_DAY}`, dayView(LAST_DAY)).on('GET /api/days/2027-03-05', dayView('2027-03-05'))
  await page.goto('/')
  await page.getByRole('button', { name: 'Another day' }).click()
  const days = page.getByRole('combobox', { name: 'Day' })
  await expect(days.locator('option').last()).toHaveText('Fri 2 Apr')
  await days.selectOption('Fri 2 Apr')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Play Fri 2 Apr')
  const hour = (label: string) => page.getByRole('button', { name: new RegExp(`^${label} ?PM`) })
  for (const label of ['5', '6', '7', '8']) await hour(label).click()
  await expect(page.locator('.hour[aria-pressed=true]')).toHaveCount(4)
  await expect(page.getByText('5 to 9 PM')).toBeVisible()
  await expect(page.getByText('₱1,600')).toBeVisible()

  await hour('9').click()
  await expect(page.getByText('4 hours is the most for one booking.')).toBeVisible()
  await expect(page.locator('.hour[aria-pressed=true]')).toHaveCount(4)

  await page.getByRole('button', { name: 'Court 2' }).click()
  await expect(page.getByRole('link', { name: 'Book Court 2' })).toHaveAttribute('href', '/book?from=2027-04-02T09%3A00%3A00Z&hours=4&court=2')

  await hour('10').click()
  await expect(page.locator('.hour[aria-pressed=true]')).toHaveCount(1)
})

test('[FR-2] "Any" leaves the court to the venue', async ({ page, api }) => {
  evening(api)
  await page.goto('/')
  await page.getByRole('button', { name: 'Any court' }).click()
  await expect(page.getByRole('link', { name: 'Book any free court' })).toHaveAttribute('href', '/book?from=2027-03-03T11%3A00%3A00Z&hours=1')
})

test('an hour that somebody takes meanwhile is given up with a word about it', async ({ page, api }) => {
  evening(api).on(today, tonight())
  await page.goto('/')
  await page.getByRole('button', { name: /^8 ?PM/ }).click()
  api.on(today, dayView(TODAY, { 17: [], 18: [], 19: [5], 20: [] }))
  await page.clock.runFor(21_000)
  await expect(page.getByText('Someone just took these hours. The next free one is chosen.')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Book Court 5' })).toBeVisible()
})

test('[venue-photo] the photo comes before the textures, is small, has words for those who cannot see it, and a credit', async ({ page, api }) => {
  evening(api)
  const loaded: string[] = []
  page.on('requestfinished', (request) => loaded.push(new URL(request.url()).pathname))
  await page.goto('/')
  const photo = page.locator('[data-slot=venue-photo]')
  await expect(photo).toHaveAttribute('alt', 'The courts at dusk, seen from above')
  await page.locator('html.textures').waitFor({ state: 'attached' })
  await expect.poll(() => loaded).toContain('/media/felt.webp')
  expect(loaded.indexOf('/media/venue-photo.webp')).toBeLessThan(loaded.indexOf('/media/felt.webp'))
  expect(await photo.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(840)
  expect((await (await page.request.get('/media/venue-photo.webp')).body()).length).toBeLessThanOrEqual(100_000)
  await expect(photo).toHaveCSS('background-image', 'none')
  await expect(page.getByText('City of Greenville NC, public domain')).toBeVisible()
})

for (const [width, height] of [[360, 740], [1280, 800]]) {
  test(`[venue-photo] only the visiting card lies on the photo, over its corner: no other words and no texture (${width})`, async ({ page, api }) => {
    await page.setViewportSize({ width, height })
    evening(api)
    await page.goto('/')
    await page.locator('html.textures').waitFor({ state: 'attached' })
    const seen = await page.evaluate(() => {
      const photo = document.querySelector('[data-slot=venue-photo]')!
      const card = document.querySelector('.who .name')!
      const box = photo.getBoundingClientRect()
      const others: string[] = []
      const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
      const range = document.createRange()
      while (texts.nextNode()) {
        range.selectNodeContents(texts.currentNode)
        const lies = [...range.getClientRects()].some((r) => r.left < box.right && r.right > box.left && r.top < box.bottom && r.bottom > box.top)
        if (lies && !card.contains(texts.currentNode)) others.push(texts.currentNode.textContent!)
      }
      // a layer that lets every press through would hide from elementsFromPoint
      for (const piece of document.querySelectorAll<HTMLElement>('body *')) piece.style.setProperty('pointer-events', 'auto', 'important')
      let [points, covered] = [0, 0]
      for (let x = box.left; x < box.right; x += 6) {
        for (let y = box.top; y < box.bottom; y += 6) {
          const pile = document.elementsFromPoint(x, y)
          if (!pile.includes(photo)) continue // the photo lies askew in its box
          const above = pile.slice(0, pile.indexOf(photo))
          points += 1
          if (above.includes(card)) covered += 1
          const textured = above.filter((piece) => !card.contains(piece) && [null, '::before', '::after'].some((part) => getComputedStyle(piece, part).backgroundImage !== 'none'))
          others.push(...textured.map((piece) => piece.outerHTML.slice(0, 80)))
        }
      }
      return { share: covered / points, others }
    })
    expect(seen.others).toEqual([])
    expect(seen.share).toBeGreaterThan(0)
    expect(seen.share).toBeLessThan(0.5)
  })
}

test('players never download the pages of the staff', async ({ page, api }) => {
  evening(api)
  const scripts: string[] = []
  page.on('request', (request) => request.resourceType() === 'script' && scripts.push(request.url()))
  await page.goto('/')
  await page.getByText('Book Court 2').waitFor()
  expect(scripts.filter((url) => /\/(Desk|CheckIn|Bookings|Money|Settings|Setup|Log|Bir|Privacy|SignIn|ToSettle)-/.test(url))).toEqual([])
})

test('a phone that loses the net while the page loads is told to reload, not left on an empty page', async ({ page, api }) => {
  evening(api)
  await page.route('**/assets/*.js', (route) => route.abort('connectionfailed'))
  await page.goto('/')
  const slow = page.getByText('Still loading. If nothing shows up soon, please reload this page.')
  await expect(slow).toBeHidden() // a quick phone never sees it
  await expect(slow).toBeVisible({ timeout: 8000 })
  await page.unroute('**/assets/*.js')
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Play tonight')
  await expect(slow).toHaveCount(0)
})

for (const reducedMotion of ['no-preference', 'reduce'] as const) {
  test(`[design-motion] a pressed button goes down one pixel in 80 ms and nothing else moves (${reducedMotion})`, async ({ page, api }) => {
    evening(api)
    await page.emulateMedia({ reducedMotion })
    await page.goto('/')
    const any = page.locator('[data-court=any]')
    await any.hover()
    await page.mouse.down()
    const moving = await page.evaluate(() =>
      document.getAnimations().map((animation) => [
        (animation.effect as KeyframeEffect).target?.textContent,
        (animation as CSSTransition).transitionProperty,
        animation.effect!.getComputedTiming().duration,
      ]),
    )
    const still = reducedMotion === 'reduce'
    if (still) expect(moving).toEqual([])
    else expect(moving).toContainEqual(['Any', 'transform', 80])
    expect(moving.every(([text]) => text === 'Any')).toBe(true)
    await expect(any).toHaveCSS('transform', still ? 'none' : 'matrix(1, 0, 0, 1, 0, 1)')
    await page.mouse.up()
    await expect(any).toHaveAttribute('aria-pressed', 'true')
  })
}
