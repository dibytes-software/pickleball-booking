import { buysOnline, card, invoicesOn, look, moneyBack, papers, sells, subjects, walkIn } from './desk'
import { expect, h1, test } from './players'
import { rowsOf, setClock, sql } from './program'
import { approve, approveButton, asOwner, atDesk, CERTIFICATE, chooseReason, download, inQueue, openPayment, payment, paysOnline, PERMIT, rejectButton } from './staff'

// 4 March and 24 to 26 May 2027 belong to this file. The permit is in since 2 March. An invoice never has an earlier date
// than the one before it, so the tests stand in the order of their days. On 3 March the hours from 3 to 5 PM and 7 PM are
// sold out in papers-before-permit.spec.ts.

test.beforeEach(({ visit }) => invoicesOn(visit))

/** The only PDF that somebody got, and the number in its name. */
async function invoiceOf(email: string) {
  await expect.poll(async () => (await papers(email)).map(({ name }) => name)).toEqual([expect.stringMatching(/^invoice-\d{6}\.pdf$/)])
  const [{ name, words }] = await papers(email)
  return { number: name.slice('invoice-'.length, -'.pdf'.length), words }
}

test('[FR-39, GV-43] on 4 March a sale of 3 March with paper invoice 000124 gets an invoice that cites it; an hour that belongs to somebody else is refused', async ({ visit }) => {
  await setClock('2027-03-04 10:00')
  const ben = await atDesk(visit)
  const email = 'ana.papel@example.com'
  await sells(ben, { name: 'Ana Papel', email, hours: ['8 PM'], court: 2, paper: ['000124', '2027-03-03'] })
  const { number, words } = await invoiceOf(email)
  for (const part of [`No. ${number}`, '4 March 2027', 'First written on paper Paper invoice 000124 of 3 March 2027', 'Court 2, Wed 3 March 2027, 8 to 9 PM', 'Total ₱400.00'])
    expect(words).toContain(part)

  // Ben types the next one, and Mia is faster with Court 3 at the same hour
  const late = await walkIn(ben, { name: 'Leo Papel', hours: ['8 PM'], court: 3, paper: ['000125', '2027-03-03'] })
  await ben.route('**/api/staff/desk*', () => {})
  await sells(await atDesk(visit, 'Mia'), { name: 'Ramon Papel', hours: ['8 PM'], court: 3, paper: ['000126', '2027-03-03'] })
  await late.click()
  await expect(ben.getByRole('dialog', { name: 'Add a walk-in' }).getByRole('alert')).toContainText('This time is taken.')
  await look(ben, 'Leo Papel')
  await expect(ben.getByRole('heading', { name: 'Nothing found for Leo Papel' })).toBeVisible()
})

test('[FR-34] Ben approves ₱400.00: the PDF in Ana\'s email has every item of "What the invoice shows", ₱357.14 before VAT, ₱42.86 VAT and ₱400.00 in all; walk-ins get theirs the same way, for a company and for a senior; a copy says REPRINT', async ({ visit }) => {
  await setClock('2027-05-24 17:00')
  const ben = await atDesk(visit)
  const reference = '7021334776001'
  const { code, person: ana } = await buysOnline(visit, ben, 'Ana Papier', '2027-05-24 19:00', { court: 2, reference })
  const hers = await invoiceOf(ana.email)
  const everywhere = [
    'Test Courts Inc.',
    'VAT Reg TIN 123-456-789-00000',
    '1 Sample Street, Makati City',
    '24 May 2027',
    `Certificate number ${CERTIFICATE} of 2 March 2027, numbers 000001 to 999999.`,
    `Permit number ${PERMIT}.`,
  ]
  const amounts = ['Price before VAT ₱357.14', 'Sales with VAT ₱357.14', 'Sales free of VAT ₱0.00', 'Zero-rated sales ₱0.00', 'VAT, 12% ₱42.86', 'Total ₱400.00']
  for (const part of [
    ...everywhere,
    ...amounts,
    'Discount ₱0.00',
    'Invoice',
    `No. ${hers.number}`,
    'Buyer Ana Papier',
    'Court 2, Mon 24 May 2027, 7 to 8 PM 1 ₱400.00 ₱400.00',
    `Payment received ₱400.00 by GCash, 24 May 2027, reference number ${reference}`,
  ])
    expect(hers.words).toContain(part)
  expect(hers.words).toMatch(/Test Courts(?! Inc\.)/) // the trade name, beside the registered one
  expect(hers.words).not.toContain('REPRINT')

  const company = 'leo.papier@example.com'
  const book = await walkIn(ben, { name: 'Leo Papier', email: company, hours: ['7 PM'], court: 3 })
  const panel = ben.getByRole('dialog', { name: 'Add a walk-in' })
  await panel.getByLabel("Invoice in a company's name").check()
  await panel.getByLabel('Company name').fill('Sample Trading Corp.')
  await panel.getByLabel('Company address').fill('2 Sample Street, Pasig City')
  await panel.getByLabel('TIN').fill('987-654-321-00001')
  await book.click()
  const his = await invoiceOf(company)
  for (const part of [...everywhere, ...amounts, `No. ${his.number}`, 'Leo Papier Sample Trading Corp. 2 Sample Street, Pasig City TIN 987-654-321-00001', '₱400.00 by Cash, 24 May 2027'])
    expect(his.words).toContain(part)

  await ben.goto('/staff')
  const senior = 'ramon.papier@example.com'
  await sells(ben, { name: 'Ramon Papier', email: senior, hours: ['7 PM'], court: 4, card: ['senior', 'QC-0012345'] })
  const third = await invoiceOf(senior)
  for (const part of [
    ...everywhere,
    'Discount Senior citizen, ID number QC-0012345',
    '20% off the price before VAT: ₱71.43',
    'VAT-exempt: this sale is free of VAT.',
    'Sales free of VAT ₱285.71',
    'VAT, 12% ₱0.00',
    'Total ₱285.71',
  ])
    expect(third.words).toContain(part)

  await ben.goto(`/staff/bookings/${code}`)
  await ben.getByRole('button', { name: 'Send the last email again' }).click()
  await expect.poll(async () => (await papers(ana.email)).length).toBe(2)
  const copy = (await papers(ana.email))[1]
  expect(copy.name).toBe(`invoice-${hers.number}.pdf`)
  expect(copy.words).toContain('REPRINT')
})

test('[FR-35] two clerks approve at the same moment and a third approval is stopped halfway: the sales list has every invoice number once and none is missing, and credit memos count in their own series', async ({ visit }) => {
  test.setTimeout(120_000)
  await setClock('2027-05-25 17:00')
  const { person: ramon } = await paysOnline(visit, 'Ramon Numero', '2027-05-25 19:00', { court: 4 })
  await paysOnline(visit, 'Ana Numero', '2027-05-25 19:00', { court: 2 })
  await paysOnline(visit, 'Leo Numero', '2027-05-25 19:00', { court: 3 })
  const [ben, mia] = [await atDesk(visit, 'Ben'), await atDesk(visit, 'Mia')]
  await openPayment(ben, 'Ana Numero')
  await openPayment(mia, 'Leo Numero')
  await Promise.all([ben, mia].map((page) => approveButton(page).click()))
  await expect(payment(ben)).toContainText('Approved: Ana Numero')
  await expect(payment(mia)).toContainText('Approved: Leo Numero')

  // the third one has its number already when the database refuses its email
  sql(`alter table email add constraint stopped check (to_address <> '${ramon.email}') not valid`)
  try {
    await approve(ben, 'Ramon Numero')
    await expect(payment(ben)).toContainText('Something went wrong on our side. Nothing was changed.')
  } finally {
    sql('alter table email drop constraint stopped')
  }
  await expect(inQueue(ben, 'Ramon Numero')).toBeVisible()
  await approveButton(ben).click()
  await expect(payment(ben)).toContainText('Approved: Ramon Numero')

  // two refunds for two credit memos
  for (const name of ['Ana Numero', 'Leo Numero']) {
    await look(ben, name)
    await ben.getByRole('list', { name: 'Bookings' }).getByRole('link', { name }).click()
    await ben.getByRole('button', { name: 'Record a refund' }).click()
    await (await moneyBack(ben, name, { amount: '400', day: '2027-05-25', reference: `900122${name.length}` })).click()
    await expect(ben.getByText(`The refund of ₱400.00 to ${name} is recorded.`)).toBeVisible()
  }

  const { page: carla } = await asOwner(visit, '/staff/money')
  await carla.getByLabel('From').fill('2027-03-01')
  const sales = rowsOf((await download(carla, 'Download Sales')).bytes)
  const numbers = (document: string, only = '') =>
    sales.filter((row) => row.Document === document && row.Customer.endsWith(only)).map((row) => Number(row.Number)).toSorted((a, b) => a - b)
  for (const document of ['Invoice', 'Credit memo']) {
    const all = numbers(document)
    expect(all, `every number of the series "${document}"`).toEqual(all.map((_, i) => i + 1))
  }
  const [first, ...rest] = numbers('Invoice', ' Numero')
  expect(rest).toEqual([first + 1, first + 2])
  expect(numbers('Credit memo', ' Numero')).toHaveLength(2)
})

test('[FR-20] Ben and Mia have the same payment open: Ben approves, Mia\'s rejection is refused with "Already approved by Ben, 5:12 PM", and there is one invoice and one email', async ({ visit }) => {
  await setClock('2027-05-26 17:06')
  const { page: ana, person } = await paysOnline(visit, 'Ana Doppel', '2027-05-26 19:00', { court: 2 })
  await setClock('2027-05-26 17:12', false)
  const ben = await atDesk(visit, 'Ben')
  const mia = await atDesk(visit, 'Mia')
  await chooseReason(mia, 'Ana Doppel', 'Money did not arrive')
  await mia.route('**/api/staff/desk*', () => {}) // her list is a few seconds old
  await approve(ben, 'Ana Doppel')
  await expect(payment(ben)).toContainText('Approved: Ana Doppel')
  await rejectButton(mia).click()
  await expect(payment(mia)).toContainText('Already approved by Ben, 5:12 PM')

  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await invoiceOf(person.email)
  expect(await subjects(person.email)).toEqual(['We are checking your payment', 'Court 2 is yours'])
  // also in the booking itself, where an email that still waits would show
  await look(ben, 'Ana Doppel')
  await ben.getByRole('list', { name: 'Bookings' }).getByRole('link', { name: 'Ana Doppel' }).click()
  await expect(card(ben, 'Papers').getByRole('listitem')).toHaveCount(1)
  await expect(ben.getByRole('list', { name: 'Emails' }).getByRole('listitem')).toHaveCount(2)
})
