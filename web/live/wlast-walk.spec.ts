import { execFileSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { sells } from './desk'
import { evening } from './evening'
import { test } from './players'
import { newSystem, sql } from './program'
import { approve, asOwner, atDesk, openPayment, payment, paysOnline, startInvoices } from './staff'
import { box, focused, note, OUT, see, step } from './walk'

// The walk after the last repairs: only what they touch. Not a test, and never merged.

test.use({ actionTimeout: 10_000 })
const DESK = { width: 1280, height: 800 }
const SIZES = [[1280, 800], [1280, 600], [1366, 625], [1280, 480], [1280, 479], [768, 1024], [390, 844], [360, 740], [360, 640], [320, 640], [390, 420]]

const desk = (page: Page) =>
  page.evaluate(() => {
    const lanes = [...document.querySelectorAll('ul.lane')].map((lane) => Math.round(lane.getBoundingClientRect().bottom))
    return { courts: lanes.length, last: lanes.at(-1), approve: document.querySelector('.pay button[data-primary]')?.getBoundingClientRect().top, warning: document.querySelector('.pay .warn')?.textContent, said: document.querySelector('.said')?.textContent }
  })

/** Every stop of the panel with Tab or back that lies under the foot or out of the window. */
async function covered(page: Page, key: 'Tab' | 'Shift+Tab') {
  const bad: string[] = []
  let count = 0
  await page.getByRole('dialog').getByLabel('Name', { exact: true }).focus()
  for (let press = 0; press < 60; press++) {
    await page.keyboard.press(key)
    await page.waitForTimeout(40)
    const one = await page.evaluate(() => {
      const el = document.activeElement as HTMLInputElement | null
      const foot = document.querySelector('.panel .foot')
      if (!el || !foot || !el.closest('.panel')) return null
      const [mine, its] = [el.getBoundingClientRect(), foot.getBoundingClientRect()]
      const name = (el.getAttribute('aria-label') ?? el.labels?.[0]?.textContent ?? el.textContent ?? '').trim().slice(0, 50)
      const under = foot.contains(el) ? 0 : Math.round(Math.min(mine.bottom, its.bottom) - Math.max(mine.top, its.top))
      return { name, under, out: mine.bottom > innerHeight + 1 || mine.top < -1 }
    })
    if (!one) {
      if (count > 0) break
      continue
    }
    count++
    if (one.under > 0 || one.out) bad.push(`${one.name}: ${one.under} px under${one.out ? ', out of the window' : ''}`)
  }
  return { count, bad }
}

test('walk: after the last repairs', async ({ visit }) => {
  test.setTimeout(20 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { ben, record } = await evening(visit)
  const panel = ben.getByRole('dialog', { name: 'Add a walk-in' })
  const main = panel.getByRole('button', { name: /is paid, book/ })
  const name = panel.getByLabel('Name', { exact: true })
  const foot = panel.locator('.foot')
  const open = async () => {
    await ben.goto('/staff?panel=walk-in')
    await expect(main).toBeVisible()
  }
  const measure = async (what: string) => {
    await see(ben, `last-${what}`)
    note(what, await desk(ben))
  }

  await step('five courts', async () => {
    await paysOnline(visit, 'Mia Ocho', '2027-03-06 09:00', { court: 3, reference: '5021 334 771209' })
    await ben.goto('/staff')
    await expect(ben.locator('.queue li')).toHaveCount(4)
    await measure('five-quiet')
    await openPayment(ben, 'Ramon Siete')
    await measure('five-warning')
    await openPayment(ben, 'Mia Ocho')
    await measure('five-warning-used-twice')
    await ben.goto('/staff?panel=block')
    await expect(ben.getByRole('dialog').getByRole('button', { name: 'Show what it hits' })).toBeVisible()
    await measure('five-block')
    await ben.goto('/staff')
    await ben.context().setOffline(true)
    await expect(ben.getByText(/No connection/).first()).toBeVisible({ timeout: 20_000 })
    await measure('five-offline')
  })
  await ben.context().setOffline(false)

  await step('the foot, quiet and with a message', async () => {
    const mia = await atDesk(visit, 'Mia')
    for (const [width, height] of SIZES) {
      const at = `${width}x${height}`
      await step(`foot at ${at}`, async () => {
        await ben.setViewportSize({ width, height })
        await open()
        await see(ben, `last-foot-${at}`)
        const quiet = { foot: await box(foot), main: await box(main), name: await box(name), position: await foot.evaluate((el) => getComputedStyle(el).position), scrolled: await ben.evaluate(() => Math.round(scrollY)), focus: await focused(ben), there: await covered(ben, 'Tab'), back: await covered(ben, 'Shift+Tab') }
        note(`foot at ${at}`, quiet)
      })
    }
    for (const [width, height] of [[1280, 800], [1280, 600], [390, 844], [360, 640]]) {
      const at = `${width}x${height}`
      await step(`taken at ${at}`, async () => {
        await ben.setViewportSize({ width, height })
        await open()
        const label = await main.innerText()
        const court = Number(label.match(/Court\s(\d)/)?.[1])
        const hour = label.match(/, (\d+)\sto/)?.[1]
        await mia.goto('/staff')
        await sells(mia, { name: 'Leo Once', hours: [`${hour} PM`], court })
        await name.fill('Mia Diez')
        await name.press('Enter')
        await expect(foot).toContainText('This time is taken')
        await see(ben, `last-taken-${at}`)
        note(`taken at ${at}`, { label, foot: await box(foot), name: await box(name), there: await covered(ben, 'Tab'), back: await covered(ben, 'Shift+Tab') })
      })
    }
    await mia.close()
  })
  await step('no connection', async () => {
    for (const [width, height] of [[1280, 600], [360, 640]]) {
      await ben.setViewportSize({ width, height })
      await open()
      await ben.context().setOffline(true)
      await expect(foot).toContainText('No connection', { timeout: 20_000 })
      await see(ben, `last-foot-offline-${width}`)
      note(`foot offline at ${width}x${height}`, { foot: await box(foot), name: await box(name), there: await covered(ben, 'Tab') })
      await ben.context().setOffline(false)
    }
  })
  await ben.context().setOffline(false)
  await step('a name in a low window', async () => {
    await ben.setViewportSize({ width: 1280, height: 600 })
    await open()
    await name.fill('Ramon Once')
    await see(ben, 'last-name-typed-1280x600')
  })
  await step('moved, on a phone', async () => {
    await ben.setViewportSize({ width: 360, height: 740 })
    await ben.goto(`${record}?panel=move`)
    const move = ben.getByRole('button', { name: /^Move to/ })
    await expect(move).toBeVisible()
    await move.scrollIntoViewIfNeeded()
    await see(ben, 'last-move-360')
    note('move', await move.innerText())
    await move.click()
    await expect(ben.getByText(/plays on/)).toBeVisible()
    await see(ben, 'last-moved-360')
  })

  await step('six courts', async () => {
    await ben.setViewportSize(DESK)
    sql("insert into court (name, position) values ('Court 6', 6)")
    for (const [person, court] of [['Ana Dos', 2], ['Leo Tres', 3]] as const) await paysOnline(visit, person, '2027-03-05 22:00', { court })
    await ben.goto('/staff')
    await expect(ben.locator('.queue li')).toHaveCount(6)
    await measure('six-quiet')
    await approve(ben, 'Ana Dos')
    await expect(payment(ben)).toContainText('Approved: Ana Dos')
    await openPayment(ben, 'Leo Tres')
    await measure('six-approved')
    await openPayment(ben, 'Ramon Siete')
    await measure('six-approved-warning')
    await payment(ben).getByLabel(/^Number on the paper/).fill('000301')
    await payment(ben).getByRole('button', { name: 'Save number' }).click()
    await openPayment(ben, 'Leo Tres')
    await measure('six-number-saved')
    await ben.setViewportSize({ width: 360, height: 740 })
    await approve(ben, 'Leo Tres')
    await expect(payment(ben)).toContainText('Approved: Leo Tres')
    await see(ben, 'last-approved-360', true)
    await ben.setViewportSize(DESK)
  })

  const carla = await asOwner(visit, '/staff/money')
  const { page } = carla
  const paper = async (what: string) => {
    const asked = page.evaluate(() => new Promise<void>((done) => (window.print = () => done())))
    await page.getByRole('button', { name: 'Print Sales list on paper' }).click()
    await asked
    writeFileSync(`${OUT}/${what}.pdf`, await page.pdf({ preferCSSPageSize: true }))
    execFileSync('pdftoppm', ['-r', '110', '-png', `${OUT}/${what}.pdf`, `${OUT}/${what}`])
    // how many lines each booking code takes on the paper
    await page.emulateMedia({ media: 'print' })
    await page.setViewportSize({ width: 1062, height: 700 }) // 281 mm
    note(what, await page.evaluate(() => [...document.querySelectorAll('.on-paper tbody tr')].map((row) => {
      const [code] = [...row.children].slice(-1)
      const range = document.createRange()
      range.selectNodeContents(code)
      return `${row.children[4].textContent} ${row.children[6].textContent}: ${code.textContent} on ${new Set([...range.getClientRects()].map(({ top }) => Math.round(top))).size}`
    })))
    await page.emulateMedia({ media: null })
    await page.setViewportSize(DESK)
  }
  await step('printed, a number typed, printed again', async () => {
    await page.goto('/staff/money')
    await paper('paper-first')
    await ben.goto('/staff/money')
    await ben.getByLabel('Paper number for Leo Dos').fill('000400')
    await ben.getByLabel('Paper number for Leo Dos').press('Enter')
    await expect(ben.getByRole('status').filter({ hasText: '000400 is saved' })).toBeVisible()
    await paper('paper-again')
  })
  await step('printed after the permit', async () => {
    await startInvoices(carla)
    await ben.goto('/staff')
    await paysOnline(visit, 'Mia Doce', '2027-03-06 11:00', { court: 1 })
    await approve(ben, 'Mia Doce', '450')
    await expect(payment(ben)).toContainText('Approved: Mia Doce')
    await measure('six-approved-by-email')
    await page.waitForTimeout(4000)
    await page.goto('/staff/money')
    await paper('paper-invoices')
  })
})
