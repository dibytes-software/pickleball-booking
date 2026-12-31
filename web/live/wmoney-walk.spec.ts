import { execFileSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { look, sells } from './desk'
import { evening } from './evening'
import { test } from './players'
import { newSystem, sql } from './program'
import { approve, asOwner, payment, paysOnline, startInvoices } from './staff'
import { box, focused, listen, note, OUT, see, size, step, whole } from './walk'

// The walk of the third look: money, the sales list on paper, empty lists, phones. Not a test, and never merged.

test.use({ actionTimeout: 10_000 })
const DESK = { width: 1280, height: 800 }

const parts = async (page: Page) => {
  const sections = await page.locator('.money > *').all()
  const boxes = await Promise.all(sections.map(async (part) => [(await part.getByRole('heading').first().innerText()).slice(0, 40), await box(part)]))
  return { ...Object.fromEntries(boxes), page: await size(page) }
}

test('walk: money, paper, empty lists, phones', async ({ visit }) => {
  test.setTimeout(20 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { ben } = await evening(visit)
  await ben.goto('/staff')
  await approve(ben, 'Leo Seis')
  await expect(payment(ben)).toContainText('Approved: Leo Seis')
  await approve(ben, 'Maria Ana')
  await expect(payment(ben)).toContainText('Approved: Maria Ana')
  await step('one more sale', async () => {
    await ben.goto('/staff')
    await sells(ben, { name: 'Mia Diez', hours: ['7 PM'], court: 3 })
  })

  await step('nothing found', async () => {
    for (const [width, height] of [[1280, 800], [390, 844], [320, 640]]) {
      await ben.setViewportSize({ width, height })
      await look(ben, 'nobody')
      await expect(ben.getByRole('heading', { name: 'Nothing found for nobody' })).toBeVisible()
      await see(ben, `bookings-none-${width}`)
      await ben.getByLabel('Day, if you know it').fill('2027-03-20')
      await expect(ben.getByRole('button', { name: 'Look on every day' })).toBeVisible()
      await see(ben, `bookings-none-that-day-${width}`)
      await ben.getByLabel('Find a booking').fill('')
      await expect(ben.getByText(/Nobody has booked/)).toBeVisible()
      await see(ben, `bookings-empty-day-${width}`)
      note(`empty bookings at ${width}`, { message: await box(ben.getByRole('heading', { name: 'No bookings here' })), focus: await focused(ben) })
    }
    await ben.setViewportSize(DESK)
  })
  await step("Ben's money", async () => {
    await ben.goto('/staff/money')
    await whole(ben, 'money-ben')
    note("Ben's money", await parts(ben))
  })
  const carla = await asOwner(visit, '/staff/money')
  const { page } = carla
  await step('money', async () => {
    for (const [width, height] of [[1280, 800], [1024, 768], [1440, 900], [768, 1024], [390, 844], [360, 740], [320, 640]]) {
      await page.setViewportSize({ width, height })
      await page.goto('/staff/money')
      await see(page, `money-first-view-${width}`)
      await whole(page, `money-${width}`)
      note(`money at ${width}`, await parts(page))
    }
    await page.setViewportSize(DESK)
    await page.goto('/staff/money')
    await listen(page, 'money')
    await page.goto('/staff/money')
    await page.getByLabel('From', { exact: true }).fill('2027-01-20')
    await page.getByRole('button', { name: 'Print Sales list on paper' }).scrollIntoViewIfNeeded()
    await see(page, 'money-too-many-days')
    note('32 days or more', { off: await page.getByRole('button', { name: 'Print Sales list on paper' }).isDisabled(), words: await page.getByRole('listitem').filter({ hasText: 'on paper' }).innerText() })
  })
  await step('the bar of the owner', async () => {
    for (const [width, height] of [[600, 900], [430, 932], [390, 844], [360, 740], [320, 640], [601, 900], [768, 1024], [1280, 800]]) {
      await page.setViewportSize({ width, height })
      for (const [name, address] of [['desk', '/staff'], ['settings', '/staff/settings'], ['bir', '/staff/bir'], ['log', '/staff/log']]) {
        await page.goto(address)
        await see(page, `bar-${name}-${width}`)
        const links = await page.locator('nav.top').evaluate((bar) =>
          [...bar.querySelectorAll('a, button')].map((one) => {
            const { left, top, right, height: high } = one.getBoundingClientRect()
            const current = one.getAttribute('aria-current')
            return `${one.textContent} ${Math.round(left)} to ${Math.round(right)}, top ${Math.round(top)}, ${Math.round(high)} high${current ? `, current ${current}` : ''}`
          }),
        )
        note(`the owner's ${name} at ${width}`, { bar: await box(page.locator('nav.top')), links, heading: await box(page.locator('main h1, main h2')) })
      }
    }
    await page.setViewportSize(DESK)
  })

  const paper = async (name: string) => {
    const asked = page.evaluate(() => new Promise<void>((done) => (window.print = () => done())))
    await page.getByRole('button', { name: 'Print Sales list on paper' }).click()
    await asked
    await see(page, `${name}-after-print`)
    writeFileSync(`${OUT}/${name}.pdf`, await page.pdf({ preferCSSPageSize: true }))
    execFileSync('pdftoppm', ['-r', '110', '-png', `${OUT}/${name}.pdf`, `${OUT}/${name}`])
  }
  await step('paper of an evening, before the permit', async () => {
    await page.goto('/staff/money')
    await paper('paper')
  })
  await step('paper with nothing sold', async () => {
    await page.goto('/staff/money')
    await page.getByLabel('From', { exact: true }).fill('2027-02-01')
    await page.getByLabel('To', { exact: true }).fill('2027-02-20')
    await paper('paper-empty')
  })
  await step('after the permit', async () => {
    await startInvoices(carla)
    await whole(page, 'bir-on')
    await ben.goto('/staff')
    for (const [at, name] of ['Mia Doce', 'Ana Trece', 'Leo Catorce'].entries()) {
      await paysOnline(visit, name, '2027-03-06 11:00', { court: 1 + at, ...(at === 1 && { card: 'OSCA-0001234' }) })
      await approve(ben, name, at === 1 ? '321.43' : '450')
      await expect(payment(ben)).toContainText(`Approved: ${name}`)
    }
  })
  await step('paper with emailed invoices', async () => {
    await page.waitForTimeout(4000)
    await page.goto('/staff/money')
    await paper('paper-invoices')
  })
  await step('paper of a full month', async () => {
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
  await step('first page on many phones', async () => {
    for (const long of [false, true]) {
      if (long) sql("update venue set trade_name = 'Sampaguita Pickleball and Sports Club'")
      for (const [width, height] of [[360, 640], [375, 667], [390, 664], [320, 568], [360, 740], [412, 915], [360, 700], [360, 701]]) {
        const phone = await visit('/', { viewport: { width, height } })
        await see(phone, `home-${long ? 'long-' : 'short-'}${width}x${height}`)
        note(`first page${long ? ' with a long name' : ''} at ${width}x${height}`, { main: await box(phone.getByRole('link', { name: /^Book / })), card: await box(phone.locator('.home > main > .bz-card')), name: await box(phone.locator('.name')), mine: await box(phone.getByRole('link', { name: 'My booking' })) })
        await phone.close()
      }
    }
  })
})
