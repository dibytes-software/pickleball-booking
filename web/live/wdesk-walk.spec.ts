import { expect, type Page } from '@playwright/test'
import { evening } from './evening'
import { bookAddress, hold, someone, test } from './players'
import { newSystem, setClock, sql } from './program'
import { approve, approveButton, asOwner, atDesk, chooseReason, inQueue, openPayment, payment, paysOnline, rejectButton, sendsReceipt, typesPaperNumber } from './staff'
import { box, focused, note, OUT, see, step, whole } from './walk'

// The walk of the third look: the desk after its repairs. Not a test, and never merged.

test.use({ actionTimeout: 10_000 })

/** Where the parts of the desk end. The screen is 800 high. */
const desk = (page: Page) =>
  page.evaluate(() => {
    const root = document.documentElement
    const at = (what: string) => {
      const found = root.querySelector(what)?.getBoundingClientRect()
      return found && { top: Math.round(found.top), bottom: Math.round(found.bottom), left: Math.round(found.left) }
    }
    const lanes = [...document.querySelectorAll('ul.lane')].map((lane) => Math.round(lane.getBoundingClientRect().bottom))
    return {
      lastCourt: Math.max(...lanes), courts: lanes.length, firstCourt: at('ul.lane')?.top, pay: at('.pay'), shot: at('.shot .frame'), said: at('.said'), facts: at('.facts'),
      decide: at('.decide'), queue: at('.queue'), high: root.scrollHeight, words: document.querySelector('.said')?.textContent,
    }
  })

test('walk: the desk with six courts', async ({ visit }) => {
  test.setTimeout(15 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { ben, reused } = await evening(visit)
  sql("insert into court (name, position) values ('Court 6', 6)")
  await paysOnline(visit, 'Ramon Diez', '2027-03-06 09:00', { court: 3, reference: '5021 334 771209', card: 'OSCA-0001234' })
  await step('a company pays', async () => {
    const page = await visit(bookAddress('2027-03-06 10:00', 3))
    await page.getByLabel("Invoice in a company's name").check()
    await page.getByLabel('Company name').fill('Sample Sports and Recreation Incorporated')
    await page.getByLabel('Company address').fill('Unit 12, 1 Sample Street, Makati City')
    await page.getByLabel('TIN').fill('123-456-789-00000')
    await hold(page, { ...someone('Leo'), name: 'Leo Once' })
    await sendsReceipt(page, '4410 220 335518')
  })
  for (const [at, name] of ['Mia Doce', 'Ana Trece', 'Leo Catorce'].entries()) await paysOnline(visit, name, '2027-03-06 11:00', { court: 1 + at })
  const measure = async (name: string) => {
    await see(ben, `six-${name}`)
    note(`six courts: ${name}`, await desk(ben))
  }
  await step('before a decision', async () => {
    await ben.goto('/staff')
    await expect(ben.locator('.queue li')).toHaveCount(8)
    await expect(ben.getByText('Court 6').first()).toBeVisible()
    await measure('quiet')
    await openPayment(ben, 'Ramon Siete')
    await measure('warning')
    await openPayment(ben, 'Ramon Diez')
    await measure('warning-discount')
    await openPayment(ben, 'Leo Once')
    await measure('company')
    await openPayment(ben, 'Ana Trece')
    await measure('plain')
  })
  await step('after an approval', async () => {
    await approve(ben, 'Maria Ana')
    await expect(payment(ben)).toContainText('Approved: Maria Ana')
    await measure('approved')
    await ben.getByRole('button', { name: 'Save number' }).click()
    await measure('approved-number-missing')
    await openPayment(ben, 'Ramon Siete')
    await measure('approved-warning')
    await openPayment(ben, 'Ramon Diez')
    await measure('approved-warning-discount')
    await openPayment(ben, 'Leo Once')
    await measure('approved-company')
    await openPayment(ben, 'Ramon Siete')
    await ben.getByRole('button', { name: 'Correct', exact: true }).click()
    await measure('approved-warning-correcting')
    await ben.locator('.correct').getByRole('button', { name: 'Cancel' }).click()
    await ben.getByRole('button', { name: 'Reject with a reason' }).click()
    await measure('approved-warning-rejecting')
    await ben.getByLabel('Why it is rejected').selectOption('other')
    await measure('approved-warning-rejecting-other')
    await ben.getByRole('button', { name: 'Back', exact: true }).click()
    await approveButton(ben).click()
    await measure('approved-warning-no-reason')
  })
  await step('the paper number', async () => {
    await approve(ben, 'Leo Seis', '500')
    await expect(payment(ben)).toContainText('Approved: Leo Seis')
    await measure('approved-more-arrived')
    await typesPaperNumber(ben, '000301')
    await measure('number-saved')
  })
  await step('after a rejection', async () => {
    await chooseReason(ben, 'Mia Doce', 'no_money')
    await measure('rejecting')
    await rejectButton(ben).click()
    await expect(payment(ben)).toContainText('Rejected: Mia Doce')
    await measure('rejected')
    await openPayment(ben, 'Ramon Diez')
    await measure('rejected-warning-discount')
    await ben.getByRole('button', { name: 'Take it back' }).click()
    await expect(payment(ben)).toContainText('Taken back')
    await measure('taken-back')
    await openPayment(ben, 'Ramon Siete')
    await measure('taken-back-warning')
    await chooseReason(ben, 'Ana Trece', 'other')
    await ben.getByLabel('What Ana Trece reads').fill('The picture is too dark to read')
    await rejectButton(ben).click()
    await expect(payment(ben)).toContainText('Rejected: Ana Trece')
    await measure('rejected-other')
  })
  await step('somebody else was faster', async () => {
    const mia = await atDesk(visit, 'Mia')
    await openPayment(mia, 'Leo Catorce')
    await openPayment(ben, 'Leo Catorce')
    await ben.route('**/api/staff/desk*', (route) => route.abort())
    await approve(mia, 'Leo Catorce')
    await expect(payment(mia)).toContainText('Approved: Leo Catorce')
    await approveButton(ben).click()
    await ben.unroute('**/api/staff/desk*')
    await ben.waitForTimeout(1500)
    await measure('late')
    await mia.close()
  })
  await step('panels with six courts', async () => {
    await ben.goto('/staff?panel=walk-in')
    await measure('walk-in')
    await ben.goto('/staff?panel=block')
    await measure('block')
  })
  await step('without a connection', async () => {
    await ben.goto('/staff')
    await expect(inQueue(ben, 'Ramon Siete')).toBeVisible()
    await ben.context().setOffline(true)
    await expect(ben.getByText(/No connection/).first()).toBeVisible({ timeout: 20_000 })
    await measure('offline')
  })
  await ben.context().setOffline(false)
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
  await step('the log', async () => {
    const { page } = await asOwner(visit, '/staff/log')
    await whole(page, 'log-new')
    note('log', await page.locator('.log > li').allInnerTexts())
    await page.setViewportSize({ width: 360, height: 740 })
    await whole(page, 'log-new-360')
  })
})

test('walk: a second press', async ({ visit }) => {
  test.setTimeout(10 * 60_000)
  await newSystem('2027-03-05 18:00')
  await setClock('2027-03-05 18:02')
  const people = ['Ana Uno', 'Leo Dos', 'Ramon Tres', 'Mia Cuatro', 'Ana Cinco', 'Leo Seis', 'Ramon Siete', 'Mia Ocho', 'Ana Nueve', 'Leo Diez', 'Ramon Once', 'Mia Doce', 'Ana Trece', 'Leo Catorce', 'Ramon Quince', 'Mia Veinte']
  for (const [at, name] of people.entries()) await paysOnline(visit, name, `2027-03-06 ${String(8 + Math.floor(at / 4)).padStart(2, '0')}:00`, { court: 1 + (at % 4) })
  const ben = await atDesk(visit)
  await expect(ben.locator('.queue li')).toHaveCount(people.length)
  // about the way to a server in Singapore and back
  await ben.route(/\/(approve|reject)$/, async (route) => {
    await ben.waitForTimeout(100)
    await route.continue()
  })
  let sent = 0
  ben.on('request', (request) => {
    if (/\/(approve|reject)$/.test(request.url())) sent++
  })
  const waiting = () => ben.locator('.queue li').count()
  const again = (name: string, gaps: number[], button = approveButton(ben)) =>
    step(name, async () => {
      await button.waitFor()
      await ben.waitForTimeout(1300)
      const before = await waiting()
      sent = 0
      const at = await box(button)
      if (!at) throw new Error('no button')
      const [x, y] = [(at.left + at.right) / 2, (at.top + at.bottom) / 2]
      await ben.mouse.click(x, y)
      for (const gap of gaps) {
        await ben.waitForTimeout(gap)
        await ben.mouse.click(x, y)
      }
      await ben.waitForTimeout(1500)
      await see(ben, name.replace(/\W+/g, '-'))
      note(name, { before, after: await waiting(), sent, button: at, next: await box(approveButton(ben)), said: await ben.locator('.said').innerText(), focus: await focused(ben), rejecting: await rejectButton(ben).isVisible() })
      if (await rejectButton(ben).isVisible()) await ben.getByRole('button', { name: 'Back', exact: true }).click()
    })
  for (const gap of [100, 150, 300, 600, 1000]) await again(`second press after ${gap} ms`, [gap])
  await again('five presses in a second', [180, 180, 180, 180])
  await step('reject', async () => {
    await ben.getByRole('button', { name: 'Reject with a reason' }).click()
    await ben.getByLabel('Why it is rejected').selectOption('no_money')
  })
  await again('second press of Reject', [300], rejectButton(ben))
  await step('Enter twice, and Enter in the amount at once', async () => {
    const before = await waiting()
    sent = 0
    await approveButton(ben).focus()
    await ben.keyboard.press('Enter')
    await ben.waitForTimeout(400)
    await ben.keyboard.press('Enter')
    await ben.waitForTimeout(100)
    await ben.getByLabel('What arrived').press('Enter')
    await ben.waitForTimeout(1500)
    note('Enter twice, and Enter in the amount at once', { before, after: await waiting(), sent, focus: await focused(ben) })
  })
  await step('the first second of a payment', async () => {
    await inQueue(ben, 'Mia Veinte').getByRole('link').click()
    await approveButton(ben).waitFor()
    const state = () =>
      approveButton(ben).evaluate((el) => {
        const { color, backgroundColor, opacity, cursor } = getComputedStyle(el)
        return { off: el.getAttribute('aria-disabled'), words: el.textContent, color, backgroundColor, opacity, cursor }
      })
    await ben.screenshot({ path: `${OUT}/first-second.png` })
    const early = await state()
    await ben.waitForTimeout(1300)
    await ben.screenshot({ path: `${OUT}/after-the-first-second.png` })
    note('the button in the first second and after it', { early, later: await state() })
  })
  await step('phone', async () => {
    await ben.setViewportSize({ width: 390, height: 844 })
    await ben.goto('/staff')
    await ben.locator('.queue li').first().getByRole('link').click()
    await approveButton(ben).scrollIntoViewIfNeeded()
    await again('second press on a phone', [400])
    await see(ben, 'phone-after-approval')
  })
})
