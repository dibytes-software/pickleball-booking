import { buysOnline, card, moneyBack, papers, sells } from './desk'
import { expect, test } from './players'
import { newSystem, setClock } from './program'
import { atDesk } from './staff'

// 2 to 4 March 2027. Both tests count everything there is, so each one begins on a new system.

test('[FR-37, FR-40, GV-41] three approvals before the permit: the emails hold payment receipts with the required words; a paper number takes a booking off the missing list and counts only once; with two numbers typed exactly one booking is left', async ({ visit }) => {
  await newSystem('2027-03-02 17:00')
  const ben = await atDesk(visit)
  const ana = await buysOnline(visit, ben, 'Ana Zettel', '2027-03-02 19:00', { court: 2 })
  await buysOnline(visit, ben, 'Leo Zettel', '2027-03-02 19:00', { court: 3 })
  await buysOnline(visit, ben, 'Ramon Zettel', '2027-03-02 19:00', { court: 4 })
  await expect.poll(async () => (await papers(ana.person.email)).map(({ name }) => name)).toEqual(['payment-receipt.pdf'])
  const [{ words }] = await papers(ana.person.email)
  expect(words).toContain('Payment receipt')
  expect(words).toContain('THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX')
  expect(words).toContain('Total ₱400.00')
  expect(words).not.toMatch(/No\. \d/)

  await ben.goto('/staff/money')
  const missing = card(ben, 'Missing paper numbers')
  const lines = missing.getByRole('listitem')
  const type = async (name: string, number: string) => {
    await missing.getByLabel(`Paper number for ${name}`).fill(number)
    await missing.getByRole('button', { name: `Save the number for ${name}` }).click()
  }
  await expect(lines).toHaveCount(3)
  await type('Ana Zettel', '000123')
  await expect(missing.getByRole('status')).toHaveText('000123 is saved for Ana Zettel.')
  await expect(lines).toHaveCount(2)
  await type('Leo Zettel', '000123')
  await expect(missing).toContainText('Paper invoice 000123 already belongs to another booking.')
  await type('Leo Zettel', '000124')
  await expect(missing.getByRole('status')).toHaveText('000124 is saved for Leo Zettel.')

  await ben.reload()
  await expect(lines).toHaveCount(1)
  await expect(lines).toContainText('Ramon Zettel')
})

test('[FR-48] the closing totals of 3 March: cash ₱1,500.00, GCash ₱685.71 in and ₱400.00 out, Maya ₱320.00, bank ₱0.00, net ₱2,105.71', async ({ visit }) => {
  await newSystem('2027-03-03 14:50')
  const ben = await atDesk(visit)
  const evening = { hours: ['7 PM'] }
  await sells(ben, { ...evening, name: 'Ana Kasse', court: 1 })
  await sells(ben, { ...evening, name: 'Leo Kasse', court: 2 })
  await sells(ben, { name: 'Mia Kasse', hours: ['3 PM', '4 PM'], court: 1 })
  await sells(ben, { ...evening, name: 'Ramon Kasse', court: 3, method: 'GCash', reference: '7021334775001', card: ['senior', 'QC-0012345'] })
  await sells(ben, { ...evening, name: 'Mia Pista', court: 4, method: 'Maya', reference: '7021334775002', card: ['athlete', 'NA-0042'] })
  const code = await sells(ben, { ...evening, name: 'Leo Pista', court: 5, method: 'GCash', reference: '7021334775003' })
  await ben.goto(`/staff/bookings/${code}`)
  await ben.getByRole('button', { name: 'Record a refund' }).click()
  await (await moneyBack(ben, 'Leo Pista', { amount: '400', day: '2027-03-03', reference: '9001223344' })).click()
  await expect(ben.getByText('The refund of ₱400.00 to Leo Pista is recorded.')).toBeVisible()

  await setClock('2027-03-04 09:00')
  const later = await atDesk(visit, 'Ben', '/staff/money')
  await later.getByLabel('Go to a day').fill('2027-03-03')
  await expect(later.getByRole('table', { name: 'Money on Wed 3 Mar' }).getByRole('row')).toHaveText([
    'Paid byCame inWent outNet',
    'Cash₱1,500.00₱0.00₱1,500.00',
    'GCash₱685.71₱400.00₱285.71',
    'Maya₱320.00₱0.00₱320.00',
    'Bank₱0.00₱0.00₱0.00',
    'All₱2,505.71₱400.00₱2,105.71',
  ])
})
