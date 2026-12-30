import { bookAddress, expect, hold, someone, subjects, test } from './players'
import { outbox, setClock, textOf } from './program'
import { approve, asOwner, paysOnline, sendsReceipt, startInvoices } from './staff'

// 2 to 5 August 2027. After the second test emailed invoices are on, and there is no way back.

const alerts = async () => (await outbox('carla@example.com')).filter(({ subject }) => subject === 'A payment has waited 30 minutes')

test("[FR-21] a proof has waited 30 minutes: the owner's mailbox holds exactly one alert, and no second one on the next two mornings", async ({ visit }) => {
  test.slow() // three times the program has to notice a new hour by itself
  await setClock('2027-08-02 17:00')
  await asOwner(visit) // from now on she gets emails
  await paysOnline(visit, 'Ana Luna', '2027-08-02 19:00', { court: 2 })
  expect(await alerts()).toEqual([])

  await setClock('2027-08-02 17:31')
  await expect.poll(alerts).toHaveLength(1)
  expect((await alerts())[0].text).toMatch(/₱400\.00[\s\S]*Ana Luna[\s\S]*Court 2/)

  // Nobody decides. The list of the day leaves the program each morning, and nothing else about Ana.
  for (const day of [3, 4]) {
    await setClock(`2027-08-0${day} 05:00`)
    await expect.poll(async () => (await subjects('carla@example.com')).join()).toMatch(new RegExp(`Today's bookings, [^,]*${day} Aug`))
  }
  expect(await alerts()).toHaveLength(1)
})

test('[FR-14] with a company name, address and TIN typed, the invoice shows all three', async ({ visit }) => {
  await setClock('2027-08-05 17:00')
  const carla = await asOwner(visit)
  await startInvoices(carla)
  const person = { ...someone('Ana'), name: 'Ana Abad' }
  const ana = await visit(bookAddress('2027-08-05 19:00', 2))
  await ana.getByLabel("Invoice in a company's name").check()
  await ana.getByLabel('Company name').fill('Sample Trading Corp.')
  await ana.getByLabel('Company address').fill('5 Sample Avenue, Pasig City')
  await ana.getByLabel('TIN').fill('123-456-789-00000')
  await hold(ana, person)
  await sendsReceipt(ana, '7001 442 118360')

  await carla.page.goto('/staff')
  await approve(carla.page, person.name)
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment', 'Court 2 is yours'])
  const invoice = (await outbox(person.email))[1].attachments!.find(({ filename }) => filename === 'invoice-000001.pdf')!
  const words = textOf(Buffer.from(invoice.content, 'base64'))
  for (const line of ['Sample Trading Corp.', '5 Sample Avenue, Pasig City', 'TIN 123-456-789-00000']) expect(words).toContain(line)
})
