import { expect, type Page } from '@playwright/test'
import { sells } from './desk'
import { evening } from './evening'
import { test } from './players'
import { newSystem } from './program'
import { atDesk } from './staff'
import { box, focused, note, see, step, wrong } from './walk'

// The walk of the third look: the foot of the walk-in. Not a test, and never merged.

test.use({ actionTimeout: 10_000 })
const DESK = { width: 1280, height: 800 }

/** Goes through the panel with Tab or back, and gives every stop that the foot covers or that is out of view. */
async function covered(page: Page, back = false) {
  const bad: string[] = []
  let count = 0
  for (let press = 0; press < 70; press++) {
    await page.keyboard.press(back ? 'Shift+Tab' : 'Tab')
    await page.waitForTimeout(40)
    const one = await page.evaluate(() => {
      const el = document.activeElement as HTMLInputElement | null
      const panel = document.querySelector('dialog.panel')
      const foot = panel?.querySelector('.foot')
      if (!el || !foot || !panel?.contains(el)) return null
      const name = (el.getAttribute('aria-label') ?? el.labels?.[0]?.textContent ?? el.textContent ?? '').trim().slice(0, 50)
      const [mine, its] = [el.getBoundingClientRect(), foot.getBoundingClientRect()]
      const under = foot.contains(el) ? 0 : Math.round(Math.min(mine.bottom, its.bottom) - Math.max(mine.top, its.top))
      const hidden = mine.bottom > innerHeight + 1 || mine.top < -1
      return { name, under, hidden, high: Math.round(mine.height) }
    })
    if (!one) {
      if (count > 0) break
      continue
    }
    count++
    if (one.under > 0 || one.hidden) bad.push(`${one.name}: ${one.under} of ${one.high} px under the foot${one.hidden ? ', out of view' : ''}`)
  }
  return { stops: count, bad }
}

test('walk: the foot of the walk-in', async ({ visit }) => {
  test.setTimeout(20 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { ben } = await evening(visit)
  const panel = ben.getByRole('dialog', { name: 'Add a walk-in' })
  const main = panel.getByRole('button', { name: /is paid, book/ })
  const name = panel.getByLabel('Name', { exact: true })
  const foot = panel.locator('.foot')
  const open = async () => {
    await ben.goto('/staff?panel=walk-in')
    await expect(main).toBeVisible()
  }
  const everything = async () => {
    await panel.getByLabel('Senior, PWD or athlete ID, 20% off').check()
    await panel.getByRole('button', { name: 'GCash', exact: true }).click()
    await panel.getByLabel('It was sold on paper while the app was down').check()
    await expect(main).toBeVisible()
  }
  for (const [width, height] of [[1280, 800], [1024, 768], [768, 1024], [390, 844], [360, 740], [360, 640], [320, 640], [1280, 600], [390, 420]]) {
    const at = `${width}x${height}`
    await step(`foot at ${at}`, async () => {
      await ben.setViewportSize({ width, height })
      await open()
      await see(ben, `foot-${at}`)
      const quiet = { foot: await box(foot), name: await box(name), position: await foot.evaluate((el) => getComputedStyle(el).position), words: await foot.innerText(), focus: await focused(ben) }
      const there = await covered(ben)
      const back = await covered(ben, true)
      await open()
      await everything()
      await see(ben, `foot-${at}-everything`)
      const full = { foot: await box(foot), words: await foot.innerText(), there: await covered(ben), back: await covered(ben, true) }
      note(`foot at ${at}`, { quiet, there, back, full })
    })
    await step(`number missing at ${at}`, async () => {
      await open()
      await panel.getByRole('button', { name: 'GCash', exact: true }).click()
      await name.fill('Mia Diez')
      await main.click()
      await see(ben, `foot-${at}-number-missing`)
      note(`number missing at ${at}`, { focus: await focused(ben), field: await box(panel.getByLabel('Reference number')), error: await box(panel.locator('.wrong')), foot: await box(foot), wrong: await wrong(ben) })
    })
  }
  await step('the discount', async () => {
    await ben.setViewportSize(DESK)
    await open()
    await panel.getByLabel('Senior, PWD or athlete ID, 20% off').check()
    await expect(foot).toContainText('285.71')
    await panel.getByLabel('ID number').scrollIntoViewIfNeeded()
    await see(ben, 'foot-discount')
    note('foot with a discount', await foot.innerText())
  })
  await step('somebody else takes the hour', async () => {
    const mia = await atDesk(visit, 'Mia')
    for (const [width, height] of [[1280, 800], [390, 844], [320, 640]]) {
      await ben.setViewportSize({ width, height })
      await open()
      const label = await main.innerText()
      const court = Number(label.match(/Court (\d)/)?.[1])
      const hour = label.match(/, (\d+)\sto/)?.[1]
      await ben.route('**/api/staff/desk*', (route) => route.abort())
      await mia.goto('/staff')
      await sells(mia, { name: 'Leo Once', hours: [`${hour} PM`], court })
      await name.fill('Mia Diez')
      await name.press('Enter')
      await ben.waitForTimeout(1200)
      await see(ben, `foot-taken-${width}`)
      note(`taken at ${width}`, { label, foot: await box(foot), words: (await panel.innerText()).slice(-400) })
      await ben.unroute('**/api/staff/desk*')
    }
    await mia.close()
  })
  await step('no connection', async () => {
    for (const [width, height] of [[1280, 800], [360, 640]]) {
      await ben.setViewportSize({ width, height })
      await open()
      await ben.context().setOffline(true)
      await expect(foot).toContainText('No connection', { timeout: 20_000 })
      await see(ben, `foot-offline-${width}`)
      note(`foot offline at ${width}`, { foot: await box(foot), there: await covered(ben) })
      await ben.context().setOffline(false)
    }
  })
  await ben.context().setOffline(false)
  await step('a name and Enter', async () => {
    await ben.setViewportSize(DESK)
    await open()
    const before = { foot: await box(foot), words: await foot.innerText() }
    await name.fill('Ramon Once')
    await see(ben, 'foot-name-typed')
    await name.press('Enter')
    await expect(ben.getByRole('dialog', { name: 'Ramon Once is booked' })).toBeVisible()
    await see(ben, 'foot-after-enter')
    note('a name and Enter', { before, panel: (await ben.getByRole('dialog').innerText()).slice(0, 300) })
  })
  await step('forced colours and wide letters', async () => {
    await open()
    await ben.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' })
    await see(ben, 'foot-forced')
    await ben.emulateMedia({ forcedColors: null, colorScheme: null })
    await ben.setViewportSize({ width: 390, height: 844 })
    await open()
    await ben.evaluate(() => {
      const wider = new CSSStyleSheet()
      wider.replaceSync('* { line-height: 1.5 !important; letter-spacing: 0.12em !important; word-spacing: 0.16em !important }')
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, wider]
    })
    await see(ben, 'foot-wider-text')
    note('foot with wider text at 390', { foot: await box(foot), there: await covered(ben) })
  })
})
