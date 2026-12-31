import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { expect, type Locator, type Page } from '@playwright/test'
import { evening } from './evening'
import { test } from './players'
import { newSystem } from './program'
import { approve, asOwner, payment, startInvoices } from './staff'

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
test.use({ actionTimeout: 10_000 })

test('walk: the sales list on paper', async ({ visit }) => {
  test.setTimeout(10 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { ben } = await evening(visit)
  const carla = await asOwner(visit, '/staff/money')
  await startInvoices(carla)
  await ben.goto('/staff')
  await approve(ben, 'Leo Seis')
  await expect(payment(ben)).toContainText('Approved: Leo Seis')
  await approve(ben, 'Maria Ana')
  await expect(payment(ben)).toContainText('Approved: Maria Ana')
  const { page } = carla
  const paper = async (name: string) => {
    const asked = page.evaluate(() => new Promise<void>((done) => (window.print = () => done())))
    await page.getByRole('button', { name: 'Print Sales list on paper' }).click()
    await asked
    await see(page, `${name}-after-print`)
    writeFileSync(`${OUT}/${name}.pdf`, await page.pdf({ preferCSSPageSize: true }))
    execFileSync('pdftoppm', ['-r', '110', '-png', `${OUT}/${name}.pdf`, `${OUT}/${name}`])
  }
  await step('money', async () => {
    await page.goto('/staff/money')
    await see(page, 'money-new', true)
    await page.getByLabel('From', { exact: true }).fill('2027-01-20')
    await page.getByRole('button', { name: 'Print Sales list on paper' }).scrollIntoViewIfNeeded()
    await see(page, 'money-too-many-days')
    note('lists', { first: await box(page.getByRole('heading', { name: 'Lists for the bookkeeper' })), print: await page.getByRole('button', { name: 'Print Sales list on paper' }).isDisabled() })
  })
  await step('paper', async () => {
    await page.goto('/staff/money')
    await paper('paper')
  })
  await step('a full month', async () => {
    // the rows of this evening, again and again under new numbers, with one long name and address
    await page.route('**/downloads/sales.csv*', async (route) => {
      const answer = await route.fetch()
      const [names, ...rows] = (await answer.text()).trimEnd().split('\n')
      const many = Array.from({ length: 90 }, (_, at) => {
        const cells = rows[at % rows.length].split(',')
        cells[2] = String(at + 1).padStart(6, '0')
        if (at % 9 === 4) [cells[6], cells[7], cells[8]] = ['Maria Ana Josefina Cinco de la Segunda Sports and Recreation Inc.', '123-456-789-00000', '"Unit 12, 1 Sample Street, Barangay Sample, Makati City"']
        return cells.join(',')
      })
      await route.fulfill({ response: answer, body: `${[names, ...many].join('\n')}\n` })
    })
    await page.goto('/staff/money')
    await paper('paper-month')
  })
  await step('phone', async () => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto('/staff/money')
    await page.getByRole('heading', { name: 'Lists for the bookkeeper' }).scrollIntoViewIfNeeded()
    await see(page, 'money-lists-390', true)
    await page.goto('/staff/bir')
    await see(page, 'bir-390', true)
    await page.setViewportSize({ width: 1280, height: 800 })
    await page.goto('/staff/bir')
    await see(page, 'bir-new', true)
  })
})
