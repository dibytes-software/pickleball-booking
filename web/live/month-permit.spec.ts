import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { buysOnline, card, moneyBack, papers, sells } from './desk'
import { expect, test } from './players'
import { newSystem, rowsOf, setClock, sql, sumOf, textOf } from './program'
import { approveButton, asOwner, atDesk, CERTIFICATE, download, openPayment, payment, paysOnline, PERMIT, pressWithCode, startInvoices, typesPaperNumber, type Owner } from './staff'

// From July 2027 on, each test on new systems with the test venue. SC-14 ends in October, so the file after this one
// has to begin on a new system too.

const words = (pdf: Buffer) => textOf(pdf).replace(/\s+/g, ' ')

/** Presses the link of a sample, which opens a PDF in a new tab to print it there, and gives the words of that PDF. */
async function sample(page: Page, name: string) {
  const link = page.getByRole('link', { name: `Open the sample: ${name}, in a new tab` })
  const [opened] = await Promise.all([page.context().waitForEvent('response', (one) => one.url().includes('/bir/samples/')), link.click()])
  expect([opened.status(), opened.headers()['content-type']]).toEqual([200, 'application/pdf'])
  // this browser has no window for a PDF, so the same address is read once more
  return words(await (await page.request.get(opened.url())).body())
}

/** Presses the button that prints the page, and gives the words on the paper: A4, or as the page itself asks. */
async function printed(page: Page, button: string) {
  const asked = page.evaluate(() => new Promise<void>((done) => (window.print = () => done())))
  await page.getByRole('button', { name: button }).click()
  await asked
  return words(await page.pdf({ format: 'A4', preferCSSPageSize: true }))
}

const sales = async (page: Page, from: string) => {
  await page.goto('/staff/money')
  await page.getByLabel('From').fill(from)
  return rowsOf((await download(page, 'Download Sales')).bytes)
}
const inShort = (rows: Record<string, string>[]) => rows.map((row) => [row.Document, row.Number, row.Customer, row.Total])
const AMOUNTS = ['Price before VAT', 'Discount', 'Net sales', 'Sales with VAT', 'Sales free of VAT', 'VAT', 'Total']

/** What comes with the program for the filing. */
const filing = readFileSync(new URL('../../docs/BIR-FILING.md', import.meta.url), 'utf8')

test('[FR-42] on the test copy Carla prints a sample invoice and a sample credit memo, both marked SAMPLE and without a real number, the activity log and the sales list; the process chart and the system description come with the delivery', async ({ visit }) => {
  await newSystem('2027-07-12 10:00', { testCopy: true })
  const carla = await asOwner(visit, '/staff/bir')
  const { page } = carla
  await expect(page.getByRole('complementary', { name: 'Test copy' })).toHaveText('Test copy. Nothing you do here is real.')

  // As BIR-FILING.md says: with made-up numbers a sale and a refund, so that the log and the sales list hold something.
  await startInvoices(carla)
  const ben = await atDesk(visit)
  const { code } = await buysOnline(visit, ben, 'Ana Reyes', '2027-07-12 19:00', { court: 2 })
  await ben.goto(`/staff/bookings/${code}`)
  await ben.getByRole('button', { name: 'Record a refund' }).click()
  await (await moneyBack(ben, 'Ana Reyes', { amount: '150', day: '2027-07-12', reference: '9001223344' })).click()
  await expect(ben.getByText('The refund of ₱150.00 to Ana Reyes is recorded.')).toBeVisible()

  await page.goto('/staff/bir')
  const used = page.getByText('Used so far: invoice 000001, credit memo 000001.')
  await expect(used).toBeVisible()
  const [invoice, memo] = [await sample(page, 'Invoice'), await sample(page, 'Credit memo')]
  expect(invoice).toContain('Invoice')
  for (const part of ['Credit memo', 'Invoice SAMPLE of 12 July 2027']) expect(memo).toContain(part)
  for (const paper of [invoice, memo]) {
    for (const part of ['No. SAMPLE', 'Test Courts Inc.', 'Total', '₱42.86', '₱400.00']) expect(paper).toContain(part)
    expect(paper).not.toMatch(/No\. \d|\b00000[1-9]\b/)
    for (const real of [CERTIFICATE, PERMIT]) expect(paper).not.toContain(real)
  }
  await page.reload()
  await expect(used).toBeVisible()

  await page.getByRole('link', { name: 'Open the log' }).click()
  const log = await printed(page, 'Print this page')
  for (const part of ['Payment approved', 'Refund recorded', 'Ben', 'Carla', code]) expect(log).toContain(part)
  expect(log).not.toContain('Print this page')

  await page.goto('/staff/bir')
  await page.getByRole('link', { name: 'Lists under Money' }).click()
  await expect(page.getByRole('button', { name: 'Download Sales' })).toBeVisible()
  const file = await sales(page, '2027-07-01')
  expect(inShort(file)).toEqual([
    ['Invoice', '000001', 'Ana Reyes', '400.00'],
    ['Credit memo', '000001', 'Ana Reyes', '-150.00'],
  ])
  // The same days on paper: cell by cell the rows of the file, then what they add up to, and nothing else of the page.
  const paper = await printed(page, 'Print Sales list on paper')
  for (const part of ['Test Courts Inc.', 'TIN 123-456-789-00000', 'Sales list, Thu 1 Jul 2027 to Mon 12 Jul 2027', 'Page 1 of 1']) expect(paper).toContain(part)
  expect(paper).not.toContain('Lists for the bookkeeper')
  const lines = await page.locator('.on-paper tbody tr').evaluateAll((all) => all.map((one) => [...one.children].map((cell) => cell.textContent)))
  expect(lines.slice(0, -1)).toEqual(file.map((row) => Object.values(row)))
  expect(sumOf(file)).toBe('250.00')
  for (const row of file) expect(paper).toContain(AMOUNTS.map((name) => row[name]).join(' '))
  expect(paper).toContain(`Total ${AMOUNTS.map((name) => sumOf(file, name)).join(' ')}`)

  const [, chart, description] = filing.split(/^# (?:Process chart|System description)$/m)
  for (const part of ['From booking to invoice', 'Invoice numbers', 'Corrections and money back', 'Activity log']) expect(chart).toContain(part)
  expect(chart).toContain('```mermaid\nflowchart')
  for (const part of ['Name of the system', 'What it does', 'Where it runs', 'Records', 'Controls']) expect(description).toContain(part)
})

const NEWER = { certificate: 'AC-039-102027-000456', permit: 'PTI-039-2027-0789' }

const saved = (page: Page) => page.locator('dl')

/** Types these on the page of the BIR numbers and saves them with a code. */
async function types(carla: Owner, numbers: Record<string, string>) {
  await carla.page.goto('/staff/bir')
  for (const [field, value] of Object.entries(numbers)) await carla.page.getByLabel(field, { exact: true }).fill(value)
  await pressWithCode(carla, 'Save numbers')
  await expect(saved(carla.page)).toContainText(Object.values(numbers)[0])
}

/** The papers that this address got: the name of each file. */
const filesOf = async (email: string) => (await papers(email)).map(({ name }) => name)

test('[SC-14] getting the BIR approvals: Carla prints the samples and the log, types the certificate and weeks later the permit, and invoices with both numbers go out by email; until then, and when the papers come back, Ben writes paper invoices, which stay valid; before a major change she files again', async ({ visit }) => {
  test.setTimeout(150_000)
  // 1. Monday 5 July, on the test copy: the papers for the filing.
  await newSystem('2027-07-05 10:00', { testCopy: true })
  const { page: trial } = await asOwner(visit)
  const code = await sells(await atDesk(visit), { name: 'Leo Reyes', hours: ['7 PM'], court: 3 })
  const print = async () => {
    await trial.goto('/staff/bir')
    for (const paper of ['Invoice', 'Credit memo', 'Payment receipt']) expect(await sample(trial, paper)).toContain('SAMPLE')
    await trial.getByRole('link', { name: 'Open the log' }).click()
    expect(await printed(trial, 'Print this page')).toContain(code)
  }
  await print()
  // The BIR may return the papers. The paper that she files by says how long she has. Then she prints them again; the page
  // asks for nothing that would stand in the way.
  expect(filing).toContain('correct them within 30 days and file again. The 20 working days start again')
  await print()

  // Thursday 8 July, on the live site: the certificate is here. Opening day comes before the permit.
  await newSystem('2027-07-08 17:00')
  const first = await asOwner(visit)
  await types(first, { 'Certificate number': CERTIFICATE, 'Certificate date': '2027-07-08' })
  await expect(saved(first.page)).toContainText(`${CERTIFICATE}, Thu 8 Jul 2027`)
  await expect(saved(first.page)).toContainText('Permit to useMissing')
  await expect(first.page.getByRole('button', { name: 'Start emailed invoices' })).toHaveCount(0)
  const { person: ana } = await paysOnline(visit, 'Ana Reyes', '2027-07-08 19:00', { court: 2 })
  let ben = await atDesk(visit)
  await openPayment(ben, 'Ana Reyes')
  await approveButton(ben).click()
  await expect(payment(ben)).toContainText('Approved: Ana Reyes')
  await typesPaperNumber(ben, '000123')
  await expect.poll(() => filesOf(ana.email)).toEqual(['payment-receipt.pdf'])

  // Thursday 5 August: 20 working days later the papers have come back. Sales go on with paper invoices.
  await setClock('2027-08-05 17:00')
  const { page: waiting } = await asOwner(visit, '/staff/bir')
  await expect(saved(waiting)).toContainText('Permit to useMissing')
  ben = await atDesk(visit)
  await sells(ben, { name: 'Leo Reyes', email: 'leo.reyes@example.com', hours: ['7 PM'], court: 3 })
  await ben.goto('/staff/money')
  await ben.getByLabel('Paper number for Leo Reyes').fill('000124')
  await ben.getByRole('button', { name: 'Save the number for Leo Reyes' }).click()
  await expect(ben.getByText('000124 is saved for Leo Reyes.')).toBeVisible()

  // 2. Monday 13 September: the permit.
  await setClock('2027-09-13 17:00')
  const carla = await asOwner(visit)
  await types(carla, { 'Permit number': PERMIT, 'Permit date': '2027-09-13' })
  await expect(saved(carla.page)).toContainText(`${CERTIFICATE}, Thu 8 Jul 2027`)
  await expect(saved(carla.page)).toContainText(`${PERMIT}, Mon 13 Sep 2027`)
  await carla.page.getByLabel('Yes, the BIR has approved, and these numbers are right').check()
  await pressWithCode(carla, 'Start emailed invoices')
  await expect(carla.page.getByRole('heading', { name: 'Emailed invoices are on' })).toBeVisible()

  // 3. Each invoice shows both numbers.
  ben = await atDesk(visit)
  await sells(ben, { name: 'Mia Reyes', email: 'mia.reyes@example.com', hours: ['7 PM'], court: 3 })
  const { person: ramon, code: his } = await buysOnline(visit, ben, 'Ramon Reyes', '2027-09-13 19:00', { court: 2 })
  const both = [`Certificate number ${CERTIFICATE} of 8 July 2027`, `Permit number ${PERMIT}`]
  for (const [email, file] of [['mia.reyes@example.com', 'invoice-000001.pdf'], [ramon.email, 'invoice-000002.pdf']]) {
    await expect.poll(() => filesOf(email)).toEqual([file])
    for (const number of both) expect((await papers(email))[0].words).toContain(number)
  }

  // The paper invoices from before stay valid: they stand in the books, and nobody gets a second paper for them.
  expect(inShort(await sales(carla.page, '2027-07-01'))).toEqual([
    ['Paper invoice', '000123', 'Ana Reyes', '400.00'],
    ['Paper invoice', '000124', 'Leo Reyes', '400.00'],
    ['Invoice', '000001', 'Mia Reyes', '400.00'],
    ['Invoice', '000002', 'Ramon Reyes', '400.00'],
  ])
  await carla.page.goto(`/staff/bookings/${sql("select code from booking where name = 'Ana Reyes'")}`)
  await expect(card(carla.page, 'Papers')).toContainText('Paper invoice 000123')
  for (const email of [ana.email, 'leo.reyes@example.com']) expect(await filesOf(email)).toEqual(['payment-receipt.pdf'])

  // Later, a major change: she files again before it goes live. Monday 4 October it does, with the new numbers.
  expect(filing).toContain('File again and wait for the answer **before** the change goes live')
  await setClock('2027-10-04 17:00')
  await types(await asOwner(visit), {
    'Certificate number': NEWER.certificate,
    'Certificate date': '2027-10-04',
    'Permit number': NEWER.permit,
    'Permit date': '2027-10-04',
  })
  ben = await atDesk(visit)
  const { person: ramonAgain } = await buysOnline(visit, ben, 'Ramon Santos', '2027-10-04 19:00', { court: 2 })
  await expect.poll(() => filesOf(ramonAgain.email)).toEqual(['invoice-000003.pdf'])
  const [{ words: newest }] = await papers(ramonAgain.email)
  for (const number of Object.values(NEWER)) expect(newest).toContain(number)
  // an invoice from before keeps the numbers that it was made with
  await ben.goto(`/staff/bookings/${his}`)
  await ben.getByRole('button', { name: 'Send the last email again' }).click()
  await expect.poll(() => filesOf(ramon.email)).toEqual(['invoice-000002.pdf', 'invoice-000002.pdf'])
  for (const number of both) expect((await papers(ramon.email))[1].words).toContain(number)
})
