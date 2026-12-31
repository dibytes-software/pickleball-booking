import type { Page } from '@playwright/test'
import { buysOnline, card, moneyBack, reverse, sells } from './desk'
import { expect, test } from './players'
import { newSystem, rowsOf, setClock, sql } from './program'
import { approve, approveButton, asOwner, atDesk, download, openPayment, payment, paysOnline, startInvoices } from './staff'

// June to August 2027, each test on a new system with the test venue.

/** The four numbers on the page: name, number, goal, and whether it is reached. */
const goals = (page: Page) => page.locator('.goals li').evaluateAll((lines) => lines.map((line) => [...line.children].map((part) => part.textContent)))

/** Ben types the numbers of the paper invoices, as the page asks for them. Enter saves one and goes on to the next. */
async function typeNumbers(ben: Page, numbers: Record<string, string>) {
  await ben.goto('/staff/money')
  const missing = card(ben, 'Missing paper numbers')
  await expect(missing.getByRole('listitem')).toHaveCount(Object.keys(numbers).length)
  for (const [name, number] of Object.entries(numbers)) {
    await missing.getByLabel(`Paper number for ${name}`).fill(number)
    await missing.getByLabel(`Paper number for ${name}`).press('Enter')
    await expect(missing.getByRole('status')).toHaveText(`${number} is saved for ${name}.`)
  }
  await ben.reload()
  await expect(missing).toContainText('None. Every paid booking has its invoice number.')
}

/** Adds up to the centavo. */
const sum = (rows: Record<string, string>[]) => (rows.reduce((all, { Total }) => all + Math.round(Number(Total) * 100), 0) / 100).toFixed(2)

test('[SC-8, SC-13] closing the day and the month: Ben compares the totals for cash, GCash, Maya and bank, and types the missing paper numbers; at month end Carla sees her four numbers and downloads the invoice list, and the discount sales with names, ID numbers, full prices and invoice numbers', async ({ visit }) => {
  test.setTimeout(120_000)
  // Friday 30 July: ₱800.00 in the drawer, ₱400.00 and ₱285.71 by GCash, ₱320.00 by Maya, ₱400.00 at the bank.
  await newSystem('2027-07-30 17:00')
  let ben = await atDesk(visit)
  await sells(ben, { name: 'Leo Reyes', hours: ['7 PM', '8 PM'], court: 2 })
  await sells(ben, { name: 'Ramon Reyes', hours: ['7 PM'], court: 3, method: 'GCash', reference: '7021334775001', card: ['senior', 'QC-0012345'] })
  await sells(ben, { name: 'Mia Reyes', hours: ['7 PM'], court: 4, method: 'Maya', reference: '7021334775002', card: ['athlete', 'NA-0042'] })
  await sells(ben, { name: 'Leo Santos', hours: ['7 PM'], court: 5, method: 'Bank', reference: '7021334775003' })
  await buysOnline(visit, ben, 'Ana Reyes', '2027-07-30 19:00', { court: 1 })

  // 1. and 2. At closing, ten minutes before 11 PM.
  await setClock('2027-07-30 22:50')
  ben = await atDesk(visit, 'Ben', '/staff/money')
  await expect(ben.getByRole('table', { name: 'Money on Fri 30 Jul' }).getByRole('row')).toHaveText([
    'Paid byCame inWent outNet',
    'Cash₱800.00₱0.00₱800.00',
    'GCash₱685.71₱0.00₱685.71',
    'Maya₱320.00₱0.00₱320.00',
    'Bank₱400.00₱0.00₱400.00',
    'All₱2,205.71₱0.00₱2,205.71',
  ])
  await typeNumbers(ben, { 'Leo Reyes': '000201', 'Ramon Reyes': '000202', 'Mia Reyes': '000203', 'Leo Santos': '000204', 'Ana Reyes': '000205' })

  // 3. and 4. Saturday 31 July.
  await setClock('2027-07-31 22:50')
  const { page: carla } = await asOwner(visit, '/staff/money')
  await expect(carla.getByText('Thu 1 Jul to Sat 31 Jul')).toBeVisible()
  expect(await goals(carla)).toEqual([
    ['Court hours sold twice', '0', 'Goal: 0', 'Reached'],
    ['Payments checked within 10 minutes', '100%', 'Goal: 9 of 10 or better', 'Reached'],
    ['Paid bookings without an invoice number', '0', 'Goal: 0', 'Reached'],
    ['Bookings that players made online', '20%', 'Goal: more than half', 'Not reached'],
  ])
  const list = await download(carla, 'Download Sales')
  expect(list.name).toBe('sales-2027-07-01-to-2027-07-31.csv')
  const sales = rowsOf(list.bytes)
  expect(sales.map((sale) => [sale.Date, sale.Document, sale.Number, sale.Customer, sale.Total])).toEqual([
    ['2027-07-30', 'Paper invoice', '000201', 'Leo Reyes', '800.00'],
    ['2027-07-30', 'Paper invoice', '000202', 'Ramon Reyes', '285.71'],
    ['2027-07-30', 'Paper invoice', '000203', 'Mia Reyes', '320.00'],
    ['2027-07-30', 'Paper invoice', '000204', 'Leo Santos', '400.00'],
    ['2027-07-30', 'Paper invoice', '000205', 'Ana Reyes', '400.00'],
  ])
  expect(sum(sales)).toBe('2205.71') // as Ben counted it
  const discounts = await download(carla, 'Download Discount sales')
  expect(discounts.name).toBe('discounts-2027-07-01-to-2027-07-31.csv')
  expect(rowsOf(discounts.bytes).map((sale) => [sale.Name, sale['Legal discount'], sale['ID number'], sale['Price with VAT'], sale.Discount, sale.Total, sale.Number])).toEqual([
    ['Ramon Reyes', 'Senior citizen', 'QC-0012345', '400.00', '71.43', '285.71', '000202'],
    ['Mia Reyes', 'National athlete or coach', 'NA-0042', '400.00', '71.43', '320.00', '000203'],
  ])
})

test('[FR-41] one month of sales, with discounts, a refund and a reversal: the file adds up to all invoices minus all credit memos, to the centavo, and the days before and after are not in it', async ({ visit }) => {
  test.setTimeout(120_000)
  await newSystem('2027-06-30 17:00')
  await startInvoices(await asOwner(visit))
  await sells(await atDesk(visit), { name: 'Leo Before', hours: ['7 PM'], court: 1 })

  // Thursday 1 July: 700.00 and 214.29 and 285.71 and 320.00 are sold, 150.55 of the first goes back, and the last one
  // is reversed and approved once more.
  await setClock('2027-07-01 10:00')
  const carla = await asOwner(visit)
  const ben = await atDesk(visit)
  const refunded = await sells(ben, { name: 'Ana Reyes', hours: ['3 PM', '4 PM'], court: 1 })
  await sells(ben, { name: 'Leo Reyes', hours: ['2 PM'], court: 2, card: ['senior', 'QC-0012345'] })
  await sells(ben, { name: 'Ramon Reyes', hours: ['7 PM'], court: 3, card: ['pwd', 'PWD-0099'] })
  const reversed = await sells(ben, { name: 'Mia Reyes', hours: ['7 PM'], court: 4, card: ['athlete', 'NA-0042'] })
  await ben.goto(`/staff/bookings/${refunded}`)
  await ben.getByRole('button', { name: 'Record a refund' }).click()
  await (await moneyBack(ben, 'Ana Reyes', { amount: '150.55', day: '2027-07-01', reference: '9001223344' })).click()
  await expect(ben.getByText('The refund of ₱150.55 to Ana Reyes is recorded.')).toBeVisible()
  await reverse(carla, reversed, 'Ben typed the wrong amount')
  await ben.goto('/staff')
  await approve(ben, 'Mia Reyes', '320')
  await expect(payment(ben)).toContainText('Approved: Mia Reyes')

  // The last hour of July, and the first one of August.
  await setClock('2027-07-31 21:50')
  await sells(await atDesk(visit), { name: 'Ana Last', hours: ['10 PM'], court: 1 })
  await setClock('2027-08-01 06:05')
  await sells(await atDesk(visit), { name: 'Leo After', hours: ['7 AM'], court: 1 })

  const { page } = await asOwner(visit, '/staff/money')
  await page.getByLabel('From').fill('2027-07-01')
  await page.getByLabel('To', { exact: true }).fill('2027-07-31')
  const { name, bytes } = await download(page, 'Download Sales')
  expect(name).toBe('sales-2027-07-01-to-2027-07-31.csv')
  const sales = rowsOf(bytes)
  expect(sales.map((sale) => [sale.Document, sale.Customer, sale.Total])).toEqual([
    ['Invoice', 'Ana Reyes', '700.00'],
    ['Invoice', 'Leo Reyes', '214.29'],
    ['Invoice', 'Ramon Reyes', '285.71'],
    ['Invoice', 'Mia Reyes', '320.00'],
    ['Credit memo', 'Ana Reyes', '-150.55'],
    ['Credit memo', 'Mia Reyes', '-320.00'],
    ['Invoice', 'Mia Reyes', '320.00'],
    ['Invoice', 'Ana Last', '450.00'],
  ])
  // 2,290.00 of invoices minus 470.55 of credit memos
  expect(sum(sales)).toBe('1819.45')
  expect(sql("select kind, sum(total) from sales_document where issued_on between '2027-07-01' and '2027-07-31' group by kind order by kind")).toBe(
    'credit_memo|470.55\ninvoice|2290.00',
  )
})

test('[FR-49] Carla switches between this month and the last 90 days: the four numbers are right, and each says whether its goal is reached', async ({ visit }) => {
  // Monday 21 June: Ana's payment waits for 12 minutes, and nobody types the number of her paper invoice.
  await newSystem('2027-06-21 17:00')
  await paysOnline(visit, 'Ana Reyes', '2027-06-21 19:00', { court: 2 })
  await setClock('2027-06-21 17:12')
  const early = await atDesk(visit)
  await approve(early, 'Ana Reyes')
  await expect(payment(early)).toContainText('Approved: Ana Reyes')

  // Tuesday 20 July: Leo's payment is checked at once, Ramon pays at the counter, and both numbers are typed.
  await setClock('2027-07-20 17:00')
  await paysOnline(visit, 'Leo Reyes', '2027-07-20 19:00', { court: 2 })
  const ben = await atDesk(visit)
  await openPayment(ben, 'Leo Reyes')
  await ben.getByLabel('What arrived').fill('400')
  await ben.getByLabel('Paper invoice, now or later').fill('000201')
  await approveButton(ben).click()
  await expect(payment(ben)).toContainText('Approved: Leo Reyes')
  await sells(ben, { name: 'Ramon Reyes', hours: ['8 PM'], court: 3 })
  await ben.goto('/staff/money')
  await ben.getByLabel('Paper number for Ramon Reyes').fill('000202')
  await ben.getByRole('button', { name: 'Save the number for Ramon Reyes' }).click()
  await expect(ben.getByText('000202 is saved for Ramon Reyes.')).toBeVisible()

  const { page } = await asOwner(visit, '/staff/money')
  const period = page.getByRole('group', { name: 'Period' })
  await expect(page.getByText('Thu 1 Jul to Tue 20 Jul')).toBeVisible()
  await expect(period.getByRole('button', { name: 'This month' })).toHaveAttribute('aria-pressed', 'true')
  const month = [
    ['Court hours sold twice', '0', 'Goal: 0', 'Reached'],
    ['Payments checked within 10 minutes', '100%', 'Goal: 9 of 10 or better', 'Reached'],
    ['Paid bookings without an invoice number', '0', 'Goal: 0', 'Reached'],
    ['Bookings that players made online', '50%', 'Goal: more than half', 'Not reached'],
  ]
  expect(await goals(page)).toEqual(month)

  await period.getByRole('button', { name: 'Last 90 days' }).click()
  await expect(page.getByText('Thu 22 Apr to Tue 20 Jul')).toBeVisible()
  expect(await goals(page)).toEqual([
    ['Court hours sold twice', '0', 'Goal: 0', 'Reached'],
    ['Payments checked within 10 minutes', '50%', 'Goal: 9 of 10 or better', 'Not reached'],
    ['Paid bookings without an invoice number', '1', 'Goal: 0', 'Not reached'],
    ['Bookings that players made online', '66%', 'Goal: more than half', 'Reached'], // 2 of 3
  ])

  await period.getByRole('button', { name: 'This month' }).click()
  await expect(page.getByText('Thu 1 Jul to Tue 20 Jul')).toBeVisible()
  expect(await goals(page)).toEqual(month)
})
