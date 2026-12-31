import { execFileSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { expect } from '@playwright/test'
import { sells } from './desk'
import { evening } from './evening'
import { test } from './players'
import { newSystem } from './program'
import { approve, asOwner, payment, paysOnline, startInvoices } from './staff'
import { note, OUT, see, step } from './walk'

// The paper and the phone after the last repair. Not a test, and never merged.

test.use({ actionTimeout: 10_000 })
const DESK = { width: 1280, height: 800 }

test('walk: paper and phone', async ({ visit }) => {
  test.setTimeout(20 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { ben } = await evening(visit)
  await step('a decision on a phone', async () => {
    await ben.setViewportSize({ width: 360, height: 740 })
    await ben.goto('/staff')
    await approve(ben, 'Leo Seis')
    await expect(payment(ben)).toContainText('Approved: Leo Seis')
    await payment(ben).scrollIntoViewIfNeeded()
    await see(ben, 'paper-line-360')
    await see(ben, 'paper-line-360-whole', true)
    await ben.setViewportSize(DESK)
    await ben.goto('/staff')
    await sells(ben, { name: 'Leo Once', hours: ['7 PM'], court: 3 })
    await sells(ben, { name: 'Leo Once', hours: ['7 PM'], court: 4 })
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
    await page.waitForTimeout(4000)
    // the rows of this evening, again and again under new numbers, with the widest code, long names and a large total
    await page.route('**/downloads/sales.csv*', async (route) => {
      const answer = await route.fetch()
      const [names, ...rows] = (await answer.text()).trimEnd().split('\n')
      const many = Array.from({ length: 60 }, (_, at) => {
        const cells = rows[at % rows.length].split(',')
        cells[2] = String(at + 1).padStart(6, '0')
        if (at % 9 === 4) [cells[6], cells[7], cells[8]] = ['Maria Ana Josefina Cinco de la Segunda Sports and Recreation Inc.', '123-456-789-00000', '"Unit 12, 1 Sample Street, Barangay Sample, Makati City"']
        if (at % 5 === 2) cells[cells.length - 1] = 'WMW-MWM'
        return cells.join(',')
      })
      await route.fulfill({ response: answer, body: `${[names, ...many].join('\n')}\n` })
    })
    await page.goto('/staff/money')
    await paper('paper-many')
  })
})
