import type { Page } from '@playwright/test'
import { buysOnline, card, emailedCode, moneyBack, papers, sells, subjects, typeCode } from './desk'
import { bookAddress, expect, h1, hold, hour, sendProof, someone, test } from './players'
import { newSystem, refusalOf, rowsOf, sql, sqlAsApp } from './program'
import { approve, asOwner, atDesk, chooseReason, download, inQueue, rejectButton, startInvoices, type Owner } from './staff'

// Monday 19 July 2027, each test on a new system with the test venue, and with emailed invoices from the start.

/** Carla starts emailed invoices, the first one with this number, and Ben sits at the desk. */
async function begin(visit: Parameters<typeof asOwner>[0], { firstNumber = 1 } = {}) {
  await newSystem('2027-07-19 17:00')
  sql(`update number_series set last_number = ${firstNumber - 1} where kind = 'invoice'`)
  const carla = await asOwner(visit)
  await startInvoices(carla)
  return { carla, ben: await atDesk(visit) }
}

async function reverse({ page }: Owner, code: string, reason: string) {
  await page.goto(`/staff/bookings/${code}`)
  await page.getByRole('button', { name: 'Reverse the approval' }).click()
  const panel = page.getByRole('dialog', { name: 'Reverse the approval' })
  await panel.getByLabel('Reason').fill(reason)
  await panel.getByRole('button', { name: 'Reverse the approval' }).click()
  await expect(page.getByText('The approval is reversed. The payment waits at the desk again.')).toBeVisible()
}

/** What the server says when somebody with this page's session sends it a request that no button sends. */
const asks = (page: Page, method: string, path: string, body?: object) =>
  page.evaluate(
    async ([way, where, form]) => {
      const headers = { 'content-type': 'application/json', 'idempotency-key': crypto.randomUUID() }
      const answer = await fetch(where, { method: way, headers, body: form })
      return `${answer.status} ${(await answer.json()).message}`
    },
    [method, path, body && JSON.stringify(body)] as const,
  )

const salesOf = async ({ page }: Owner) => {
  await page.goto('/staff/money')
  const sales = rowsOf((await download(page, 'Download Sales')).bytes)
  return sales.map((sale) => [sale.Document, sale.Number, sale['Corrects invoice'], sale.Customer, sale.Total])
}

/** The invoice as it stands in the database, and its PDF. */
const invoice42 = () =>
  sql(`select md5(d::text), f.sha256, sha256(f.pdf) from sales_document d join document_file f on f.document_id = d.id
    where d.kind = 'invoice' and d.number = 42`)

test("[FR-36] invoice 42 has a wrong company name: a credit memo cancels it and invoice 43 has the right one; nobody can change or delete invoice 42, neither the owner in the app nor the app's own database login", async ({ visit }) => {
  const { carla, ben } = await begin(visit, { firstNumber: 42 })
  const { page } = carla
  const person = { ...someone('Ana'), name: 'Ana Reyes' }
  const ana = await visit(bookAddress('2027-07-19 19:00', 2))
  await ana.getByLabel("Invoice in a company's name").check()
  await ana.getByLabel('Company name').fill('Ase Trading')
  await ana.getByLabel('Company address').fill('88 Sample Avenue, Makati City')
  await ana.getByLabel('TIN').fill('987-654-321-00001')
  await hold(ana, person)
  await sendProof(ana)
  await approve(ben, person.name)
  await expect.poll(async () => (await papers(person.email)).map(({ name }) => name)).toEqual(['invoice-000042.pdf'])
  expect((await papers(person.email))[0].words).toContain('Ase Trading')
  const before = invoice42()
  expect(before).not.toBe('')

  await page.goto(`/staff/bookings/${sql('select code from booking')}`)
  await page.getByRole('button', { name: 'Correct the invoice' }).click()
  const panel = page.getByRole('dialog', { name: 'Correct the invoice' })
  await panel.getByLabel('Company name').fill('Ace Trading Corp.')
  await panel.getByLabel('Reason').fill('The company name was wrong')
  await panel.getByRole('button', { name: 'Make a new invoice' }).click()
  await expect(page.getByText('A credit memo cancels the old invoice, and a new one is made.')).toBeVisible()
  await expect.poll(async () => (await papers(person.email)).at(-1)?.name).toBe('invoice-000043.pdf')
  const right = (await papers(person.email)).at(-1)?.words
  expect(right).toContain('Ace Trading Corp.')
  expect(right).not.toContain('Ase Trading')
  await expect(card(page, 'Papers')).toContainText(/Credit memo 0*1\b/)
  await expect(card(page, 'Papers')).toContainText(/corrects invoice 0*42\b/)
  expect((await salesOf(carla)).map(([document, number, corrects, , total]) => [document, number, corrects, total])).toEqual([
    ['Invoice', '000042', '', '400.00'],
    ['Credit memo', '000001', '000042', '-400.00'],
    ['Invoice', '000043', '', '400.00'],
  ])
  expect(invoice42()).toBe(before)

  const paper = `/api/staff/documents/${sql("select id from sales_document where kind = 'invoice' and number = 42")}`
  for (const method of ['PUT', 'PATCH', 'POST', 'DELETE']) expect(await asks(page, method, paper, { total: '1.00' })).toBe('405 Not found')
  expect(sqlAsApp("select number from sales_document where kind = 'invoice' order by number")).toBe('42\n43') // this login works
  for (const change of [
    "update sales_document set buyer_name = 'Somebody Else' where number = 42",
    'update sales_document set total = 1 where number = 42',
    'delete from sales_document where number = 42',
    'truncate sales_document cascade',
  ]) {
    expect(refusalOf(change), change).toContain('permission denied for table sales_document')
  }
  expect(invoice42()).toBe(before)
})

test("[FR-31] Carla reverses an approval with a reason: the payment is back in the queue, the court stays taken, the code is refused at the door, a credit memo exists and Ana gets an email; Ben has no such button, and his session is refused", async ({ visit }) => {
  const { carla, ben } = await begin(visit)
  const { page: ana, person, code } = await buysOnline(visit, ben, 'Ana Reyes', '2027-07-19 19:00', { court: 2 })
  const scanned = await emailedCode(ana, person.email)

  await ben.goto(`/staff/bookings/${code}`)
  await expect(ben.getByRole('button', { name: 'Record a refund' })).toBeVisible()
  await expect(ben.getByRole('button', { name: 'Reverse the approval' })).toHaveCount(0)
  expect(await asks(ben, 'POST', `/api/staff/bookings/${code}/reverse`, { reason: 'Wrong payment' })).toBe('403 Only the owner can do this.')
  await ben.goto('/staff')
  await expect(inQueue(ben, 'Ana Reyes')).toHaveCount(0)

  await carla.page.goto(`/staff/bookings/${code}`)
  await carla.page.getByRole('button', { name: 'Reverse the approval' }).click()
  const panel = carla.page.getByRole('dialog', { name: 'Reverse the approval' })
  await panel.getByRole('button', { name: 'Reverse the approval' }).click() // without a reason
  await expect(panel.getByLabel('Reason')).toHaveAttribute('aria-invalid', 'true')
  expect(sql('select state from booking')).toBe('confirmed')
  await reverse(carla, code, 'The money was for another booking')

  await expect(inQueue(ben, 'Ana Reyes')).toBeVisible()
  await expect(hour(await visit(), '7 PM')).toContainText('4 free')
  await expect(h1(ana)).toHaveText("We're checking your payment")
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment', 'Court 2 is yours', 'We are checking your payment again'])
  await ben.goto('/staff/check-in')
  for (const typed of [scanned, code]) await expect(await typeCode(ben, typed)).toContainText('Not approved')
  await expect(card(carla.page, 'Papers')).toContainText(/Credit memo 0*1\b/)
  expect(await salesOf(carla)).toEqual([
    ['Invoice', '000001', '', 'Ana Reyes', '400.00'],
    ['Credit memo', '000001', '000001', 'Ana Reyes', '-400.00'],
  ])
})

test('[SC-6] fixing a mistake: a wrong approval is reversed and the log keeps both; the invoice stays, with a credit memo and a new number; a refund has amount, date and reference number; a walk-in by mistake is reversed and rejected, and its hour is free again', async ({ visit }) => {
  const { carla, ben } = await begin(visit)
  const { page } = carla
  const { person, code } = await buysOnline(visit, ben, 'Ana Reyes', '2027-07-19 19:00', { court: 2 })

  // 1. and 2.
  await reverse(carla, code, 'Ben approved the wrong payment')
  await page.goto('/staff/log')
  const entry = (action: string) => page.locator('.log li').filter({ hasText: action })
  await expect(entry('Payment approved')).toContainText('Ben')
  await expect(entry('Payment reversed')).toContainText('Carla')
  await expect(entry('Payment reversed')).toContainText('Reason: Ben approved the wrong payment')
  await ben.goto('/staff')
  await approve(ben, 'Ana Reyes') // now her money is there
  await expect.poll(async () => (await papers(person.email)).map(({ name }) => name)).toEqual(['invoice-000001.pdf', 'invoice-000002.pdf'])
  expect(await salesOf(carla)).toEqual([
    ['Invoice', '000001', '', 'Ana Reyes', '400.00'],
    ['Credit memo', '000001', '000001', 'Ana Reyes', '-400.00'],
    ['Invoice', '000002', '', 'Ana Reyes', '400.00'],
  ])

  // 3.
  await ben.goto(`/staff/bookings/${code}`)
  await ben.getByRole('button', { name: 'Record a refund' }).click()
  await (await moneyBack(ben, 'Ana Reyes', { amount: '150', day: '2027-07-19', reference: '9001223344' })).click()
  await expect(ben.getByText('The refund of ₱150.00 to Ana Reyes is recorded.')).toBeVisible()
  await expect(card(ben, 'Money')).toContainText('Sent back₱150.00')
  for (const part of ['Refund recorded', '₱150.00', '19 July 2027', '9001223344']) await expect(card(ben, 'History')).toContainText(part)
  expect((await salesOf(carla)).at(-1)).toEqual(['Credit memo', '000002', '000002', 'Ana Reyes', '-150.00'])

  // 4.
  await ben.goto('/staff')
  const walkIn = await sells(ben, { name: 'Leo Reyes', hours: ['9 PM'], court: 3 })
  const free = async (text: string) => expect(hour(await visit(), '9 PM')).toContainText(text)
  await free('4 free')
  await reverse(carla, walkIn, 'Ben entered it by mistake')
  await free('4 free')
  await ben.goto('/staff')
  await chooseReason(ben, 'Leo Reyes', 'Money did not arrive')
  await rejectButton(ben).click()
  await expect(ben.getByText('Rejected: Leo Reyes')).toBeVisible()
  await free('5 free')
  expect((await salesOf(carla)).slice(-2)).toEqual([
    ['Invoice', '000003', '', 'Leo Reyes', '400.00'],
    ['Credit memo', '000003', '000003', 'Leo Reyes', '-400.00'],
  ])
})
