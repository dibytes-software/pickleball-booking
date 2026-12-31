import { expect, type Page } from '@playwright/test'
import { sells } from './desk'
import { evening } from './evening'
import { test } from './players'
import { newSystem, sql } from './program'
import { approve, approveButton, asOwner, atDesk, chooseReason, openPayment, payment, paysOnline, rejectButton, startInvoices } from './staff'
import { box, focused, note, see, step } from './walk'

// The walk of the third look: what the first run left open. Not a test, and never merged.

test.use({ actionTimeout: 10_000 })
const DESK = { width: 1280, height: 800 }

const lastCourt = (page: Page) =>
  page.evaluate(() => {
    const lanes = [...document.querySelectorAll('ul.lane')].map((lane) => Math.round(lane.getBoundingClientRect().bottom))
    const shot = document.querySelector('.shot .frame')?.getBoundingClientRect().height
    return { courts: lanes.length, last: lanes.at(-1), shot: shot && Math.round(shot), said: document.querySelector('.said')?.textContent }
  })

/** Every stop of the panel with Tab that lies under the foot. */
async function covered(page: Page) {
  const bad: string[] = []
  let count = 0
  for (let press = 0; press < 60; press++) {
    await page.keyboard.press('Tab')
    await page.waitForTimeout(40)
    const one = await page.evaluate(() => {
      const el = document.activeElement as HTMLInputElement | null
      const panel = document.querySelector('dialog.panel')
      const foot = panel?.querySelector('.foot')
      if (!el || !foot || !panel?.contains(el)) return null
      const [mine, its] = [el.getBoundingClientRect(), foot.getBoundingClientRect()]
      const name = (el.getAttribute('aria-label') ?? el.labels?.[0]?.textContent ?? el.textContent ?? '').trim().slice(0, 50)
      return { name, under: foot.contains(el) ? 0 : Math.round(Math.min(mine.bottom, its.bottom) - Math.max(mine.top, its.top)), high: Math.round(mine.height) }
    })
    if (!one) {
      if (count > 0) break
      continue
    }
    count++
    if (one.under > 0) bad.push(`${one.name}: ${one.under} of ${one.high} px`)
  }
  return { stops: count, bad }
}

test('walk: what was left open', async ({ visit }) => {
  test.setTimeout(20 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { ben, reused } = await evening(visit)
  sql("insert into court (name, position) values ('Court 6', 6)")
  const panel = ben.getByRole('dialog', { name: 'Add a walk-in' })
  const main = panel.getByRole('button', { name: /is paid, book/ })
  const name = panel.getByLabel('Name', { exact: true })
  const foot = panel.locator('.foot')
  const measure = async (what: string) => {
    await see(ben, `more-${what}`)
    note(what, await lastCourt(ben))
  }

  await step('panels with six courts', async () => {
    await ben.goto('/staff?panel=walk-in')
    await expect(main).toBeVisible()
    await measure('walk-in')
    await ben.goto('/staff?panel=block')
    await expect(ben.getByRole('dialog').getByRole('button', { name: 'Show what it hits' })).toBeVisible()
    await measure('block')
  })
  await step('somebody else takes the hour', async () => {
    const mia = await atDesk(visit, 'Mia')
    for (const [width, height] of [[1280, 800], [390, 844], [360, 640]]) {
      await ben.setViewportSize({ width, height })
      await ben.goto('/staff?panel=walk-in')
      await expect(main).toBeVisible()
      const label = await main.innerText()
      const court = Number(label.match(/Court (\d)/)?.[1])
      const hour = label.match(/, (\d+)\sto/)?.[1]
      await mia.goto('/staff')
      await sells(mia, { name: 'Leo Once', hours: [`${hour} PM`], court })
      await name.fill('Mia Diez')
      await name.press('Enter')
      await expect(foot).toContainText('This time is taken')
      await see(ben, `more-taken-${width}`)
      note(`taken at ${width}`, { label, foot: await box(foot), words: await foot.innerText(), focus: await focused(ben), there: await covered(ben) })
      await see(ben, `more-taken-${width}-end`)
    }
    await mia.close()
    await ben.setViewportSize(DESK)
  })
  await step('no connection', async () => {
    for (const [width, height] of [[1280, 800], [768, 1024], [360, 740]]) {
      await ben.setViewportSize({ width, height })
      await ben.goto('/staff?panel=walk-in')
      await expect(main).toBeVisible()
      await ben.context().setOffline(true)
      await expect(foot).toContainText('No connection', { timeout: 20_000 })
      note(`foot offline at ${width}`, { foot: await box(foot), there: await covered(ben) })
      await ben.context().setOffline(false)
    }
    await ben.setViewportSize(DESK)
    await ben.goto('/staff')
    await expect(ben.locator('.queue li')).toHaveCount(3)
    await ben.context().setOffline(true)
    await expect(ben.getByText(/No connection/).first()).toBeVisible({ timeout: 20_000 })
    await measure('offline')
  })
  await ben.context().setOffline(false)

  await step('decisions before the permit, with short names', async () => {
    for (const [person, hour, court] of [['Ana Dos', 21, 2], ['Leo Tres', 21, 5], ['Mia Ocho', 22, 2], ['Ramon Nueve', 22, 3]] as const) await paysOnline(visit, person, `2027-03-05 ${hour}:00`, { court })
    await ben.goto('/staff')
    await expect(ben.locator('.queue li')).toHaveCount(7)
    await approve(ben, 'Maria Ana')
    await expect(payment(ben)).toContainText('Approved: Maria Ana')
    for (const person of ['Leo Seis', 'Ana Dos', 'Leo Tres']) {
      await approve(ben, person)
      await expect(payment(ben)).toContainText(`Approved: ${person}`)
      for (const next of ['Mia Ocho', 'Ramon Nueve', 'Ramon Siete']) {
        await openPayment(ben, next)
        note(`before the permit: ${person} approved, ${next} open`, await lastCourt(ben))
      }
      await see(ben, `more-${person.replace(' ', '-')}`)
    }
  })
  await step('decisions with emailed invoices', async () => {
    const carla = await asOwner(visit)
    await startInvoices(carla)
    await ben.goto('/staff')
    for (const [person, from, court] of [['Ana Diez', '2027-03-05 22:00', 5], ['Leo Doce', '2027-03-05 22:00', 1], ['Mia Trece', '2027-03-06 12:00', 2], ['Ramon Uno', '2027-03-06 12:00', 3]] as const) await paysOnline(visit, person, from, { court })
    await ben.goto('/staff')
    await approve(ben, 'Mia Ocho')
    await expect(payment(ben)).toContainText('Approved: Mia Ocho')
    for (const next of ['Ana Diez', 'Mia Trece', 'Ramon Siete']) {
      await openPayment(ben, next)
      await measure(`invoices-approved-${next.replace(' ', '-')}`)
    }
    await chooseReason(ben, 'Ana Diez', 'no_money')
    await rejectButton(ben).click()
    await expect(payment(ben)).toContainText('Rejected: Ana Diez')
    for (const next of ['Leo Doce', 'Mia Trece', 'Ramon Siete']) {
      await openPayment(ben, next)
      await measure(`invoices-rejected-${next.replace(' ', '-')}`)
    }
  })
  await step('somebody else was faster', async () => {
    const mia = await atDesk(visit, 'Mia')
    await openPayment(mia, 'Leo Doce')
    await openPayment(ben, 'Leo Doce')
    await ben.route('**/api/staff/desk*', (route) => route.abort())
    await ben.waitForTimeout(1200)
    await approveButton(mia).click()
    await expect(payment(mia)).toContainText('Approved: Leo Doce')
    await approveButton(ben).click()
    await ben.waitForTimeout(1500)
    await ben.unroute('**/api/staff/desk*')
    await measure('late')
    await mia.close()
  })
  await step('all checked', async () => {
    await ben.goto(reused)
    await expect(ben.locator('.queue li').first()).toBeVisible()
    for (let left = await ben.locator('.queue li').count(); left > 0; left--) {
      await ben.waitForTimeout(1500)
      const why = ben.getByLabel('To approve anyway, write why')
      if (await why.isVisible()) await why.fill('Two transfers, both arrived')
      await approveButton(ben).click()
      await expect(ben.locator('.queue li')).toHaveCount(left - 1)
    }
    await measure('all-checked')
  })
})
