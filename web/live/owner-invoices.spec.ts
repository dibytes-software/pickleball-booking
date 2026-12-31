import { expect, test, type Person } from './players'
import { newSystem, outbox, rowsOf, textOf } from './program'
import { approve, approveButton, asOwner, atDesk, CERTIFICATE, download, openPayment, payment, paysOnline, PERMIT, pressWithCode, startInvoices } from './staff'

// Monday 5 July 2027, on a new system with the test venue.

/** The paper in the email that tells the player about the approval. */
async function paperOf({ email }: Person) {
  const approval = async () => (await outbox(email)).find(({ subject }) => subject === 'Court 2 is yours')
  await expect.poll(approval, 'the email about the approval').toBeDefined()
  const [paper, ...more] = (await approval())?.attachments?.filter(({ filename }) => filename.endsWith('.pdf')) ?? []
  expect(more).toEqual([])
  return { name: paper.filename, text: textOf(Buffer.from(paper.content, 'base64')).replace(/\s+/g, ' ') }
}

test('[FR-38] with certificate, permit and number range typed and confirmed, the next approval emails an invoice with all of them; the sale before keeps its paper invoice; one number alone changes nothing', async ({ visit }) => {
  await newSystem('2027-07-05 10:00')
  const { person: ana } = await paysOnline(visit, 'Ana Una', '2027-07-05 19:00', { court: 2 })
  const { person: leo } = await paysOnline(visit, 'Leo Una', '2027-07-05 20:00', { court: 2 })
  const { person: ramon } = await paysOnline(visit, 'Ramon Una', '2027-07-05 21:00', { court: 2 })
  const ben = await atDesk(visit)
  await openPayment(ben, 'Ana Una')
  await ben.getByLabel('Paper invoice, now or later').fill('4711')
  await approveButton(ben).click()
  await expect(payment(ben)).toContainText('Approved: Ana Una')
  expect((await paperOf(ana)).name).toBe('payment-receipt.pdf')

  const carla = await asOwner(visit, '/staff/bir')
  const { page } = carla
  await page.getByLabel('Certificate number').fill(CERTIFICATE)
  await page.getByLabel('Certificate date').fill('2027-07-05')
  await page.getByLabel('First invoice number').fill('000001')
  await page.getByLabel('Last invoice number').fill('000500')
  await pressWithCode(carla, 'Save numbers')
  await expect(page.locator('dl')).toContainText(CERTIFICATE)
  await expect(page.locator('dl')).toContainText('Permit to useMissing')
  await expect(page.locator('dl')).toContainText('Invoice numbers000001 to 000500')
  await expect(page.getByRole('button', { name: 'Start emailed invoices' })).toHaveCount(0)
  await approve(ben, 'Leo Una')
  expect((await paperOf(leo)).name).toBe('payment-receipt.pdf')

  await startInvoices(carla)
  await approve(ben, 'Ramon Una')
  const { name, text } = await paperOf(ramon)
  expect(name).toBe('invoice-000001.pdf')
  expect(text).toContain('No. 000001')
  expect(text).toContain(`Certificate number ${CERTIFICATE} of 5 July 2027, numbers 000001 to 000500.`)
  expect(text).toContain(PERMIT)

  await page.goto('/staff/money')
  const sales = rowsOf((await download(page, 'Download Sales')).bytes)
  expect(sales.map((sale) => [sale.Customer, sale.Document, sale.Number, sale.Total])).toEqual([
    ['Ana Una', 'Paper invoice', '4711', '400.00'],
    ['Leo Una', 'Paper invoice', '', '400.00'],
    ['Ramon Una', 'Invoice', '000001', '400.00'],
  ])
  expect((await outbox(ana.email)).filter(({ attachments }) => attachments?.some(({ filename }) => filename.startsWith('invoice')))).toEqual([])
})
