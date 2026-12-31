import { mkdirSync, writeFileSync } from 'node:fs'
import { expect, type Locator, type Page } from '@playwright/test'
import { test } from './players'
import { newSystem, setClock } from './program'
import { approveButton, atDesk, paysOnline } from './staff'

// The walk of the second look of the design review: each finding of the first look on the running page, with new pictures
// and measures. Not a test, and never merged.

const OUT = 'design-scan/walk'
mkdirSync(OUT, { recursive: true })
const calm = async (page: Page) => {
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(700)
}
/** What fits on the screen, as the person sees it. */
const see = async (page: Page, name: string, fullPage = false) => {
  await calm(page)
  await page.screenshot({ path: `${OUT}/${name}.png`, fullPage })
}
const said: Record<string, unknown> = {}
const note = (name: string, what: unknown) => {
  said[name] = what
  writeFileSync(`${OUT}/notes.json`, JSON.stringify(said, null, 1))
}
/** Tries a step; what fails is written down and the walk goes on. */
const step = async (name: string, act: () => Promise<unknown>) => {
  try {
    await act()
  } catch (error) {
    note(`FAILED ${name}`, String(error).slice(0, 900))
  }
}
const box = async (what: Locator) => {
  const at = await what.first().boundingBox({ timeout: 1000 }).catch(() => null) // null: it is not there
  return at && { top: Math.round(at.y), bottom: Math.round(at.y + at.height), left: Math.round(at.x), right: Math.round(at.x + at.width) }
}
const focused = (page: Page) =>
  page.evaluate(() => {
    const el = document.activeElement as HTMLInputElement | null
    return `${el?.tagName} ${el?.getAttribute('aria-label') ?? el?.labels?.[0]?.textContent ?? el?.textContent ?? ''}`.slice(0, 90)
  })
test.use({ actionTimeout: 10_000 })

test('walk: a second press', async ({ visit }) => {
  test.setTimeout(10 * 60_000)
  await newSystem('2027-03-05 18:00')
  await setClock('2027-03-05 18:02')
  const people = ['Ana Uno', 'Leo Dos', 'Ramon Tres', 'Mia Cuatro', 'Ana Cinco', 'Leo Seis', 'Ramon Siete', 'Mia Ocho', 'Ana Nueve', 'Leo Diez', 'Ramon Once', 'Mia Doce']
  for (const [at, name] of people.entries()) await paysOnline(visit, name, `2027-03-06 ${String(8 + Math.floor(at / 4)).padStart(2, '0')}:00`, { court: 1 + (at % 4) })
  const ben = await atDesk(visit)
  await expect(ben.locator('.queue li')).toHaveCount(12)
  // about the way to a server in Singapore and back
  await ben.route('**/approve', async (route) => {
    await ben.waitForTimeout(100)
    await route.continue()
  })
  let sent = 0
  ben.on('request', (request) => {
    if (request.url().endsWith('/approve')) sent++
  })
  const waiting = () => ben.locator('.queue li').count()
  const twice = (name: string, gap: number) =>
    step(name, async () => {
      const before = await waiting()
      sent = 0
      const first = await box(approveButton(ben))
      if (!first) throw new Error('no button to approve')
      const [x, y] = [(first.left + first.right) / 2, (first.top + first.bottom) / 2]
      await ben.mouse.click(x, y)
      await ben.waitForTimeout(gap)
      await ben.mouse.click(x, y)
      await ben.waitForTimeout(2000)
      await see(ben, name.replace(/\W+/g, '-'))
      note(name, { before, after: await waiting(), sent, button: first, next: await box(approveButton(ben)), said: await ben.locator('.said').innerText(), focus: await focused(ben) })
    })
  for (const gap of [150, 300, 600, 1000]) await twice(`second press after ${gap} ms`, gap)
  await step('Enter twice', async () => {
    const before = await waiting()
    sent = 0
    await approveButton(ben).focus()
    await ben.keyboard.press('Enter')
    await ben.waitForTimeout(400)
    await ben.keyboard.press('Enter')
    await ben.waitForTimeout(1500)
    note('Enter twice', { before, after: await waiting(), sent, focus: await focused(ben) })
  })
  await step('the icon of the day', async () => {
    const day = ben.getByLabel('Day')
    await day.focus()
    for (let stop = 1; stop <= 4; stop++) {
      const at = (await day.boundingBox())!
      await ben.waitForTimeout(300)
      await ben.screenshot({ path: `${OUT}/day-stop-${stop}.png`, clip: { x: at.x - 12, y: at.y - 12, width: at.width + 24, height: at.height + 24 } })
      await ben.keyboard.press('Tab')
    }
  })
  await step('phone', async () => {
    await ben.setViewportSize({ width: 390, height: 844 })
    await ben.goto('/staff')
    await ben.locator('.queue li').first().getByRole('link').click()
    await approveButton(ben).scrollIntoViewIfNeeded()
    await twice('second press on a phone', 400)
  })
})
