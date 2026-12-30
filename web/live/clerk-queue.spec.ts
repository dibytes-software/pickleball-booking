import { expect, h1, hour, test } from './players'
import { invoicesSince, outbox, setClock } from './program'
import { approve, atDesk, chooseReason, inQueue, payment, paysOnline, rejectButton } from './staff'

// 3 to 7 May 2027, Monday to Friday, belong to this file.

const subjects = async (to: string) => (await outbox(to)).map((mail) => mail.subject)

test('[FR-15] the proofs of 5:01, 5:02 and 5:03 PM stand in this order, the urgent one is marked in its place, and a new one appears within 5 seconds', async ({ visit }) => {
  await setClock('2027-05-03 17:01', false)
  await paysOnline(visit, 'Ana Uno', '2027-05-03 20:00', { court: 2 })
  await setClock('2027-05-03 17:02', false)
  await paysOnline(visit, 'Leo Uno', '2027-05-03 21:00', { court: 3 })
  await setClock('2027-05-03 17:03', false)
  await paysOnline(visit, 'Ramon Uno', '2027-05-03 18:00', { court: 4 })

  await setClock('2027-05-03 17:08:20', false)
  const ben = await atDesk(visit)
  const before = [
    'Ana Uno₱400.00Court 2, 8 to 9 PM7 min',
    'Leo Uno₱400.00Court 3, 9 to 10 PM6 min',
    'Ramon Uno₱400.00Court 4, 6 to 7 PMUrgent, 5 min',
  ]
  await expect(inQueue(ben, 'Uno')).toHaveText(before)

  await ben.evaluate(() => Object.assign(window, { sameDocument: true }))
  await paysOnline(visit, 'Mia Uno', '2027-05-03 22:00', { court: 5 })
  await ben.waitForFunction(() => document.querySelector('.queue')?.textContent?.includes('Mia Uno'), undefined, { timeout: 5000 })
  await expect(inQueue(ben, 'Uno')).toHaveText([...before, 'Mia Uno₱400.00Court 5, 10 to 11 PMjust now'])
  expect(await ben.evaluate(() => 'sameDocument' in window)).toBe(true)
})

test('[FR-19] rejected with "Money did not arrive": the hour is free at once and Ana reads why; taken back, the payment is in the queue again with the same hour', async ({ visit }) => {
  await setClock('2027-05-04 17:00')
  const { page: ana, person } = await paysOnline(visit, 'Ana Dos', '2027-05-04 19:00', { court: 2 })
  await expect(hour(await visit(), '7 PM')).toContainText('4 free')

  const ben = await atDesk(visit)
  await chooseReason(ben, 'Ana Dos', 'Money did not arrive')
  await rejectButton(ben).click()
  await expect(payment(ben)).toContainText('Rejected: Ana Dos. Court 2, 7 to 8 PM is free again')
  await expect(inQueue(ben, 'Ana Dos')).toHaveCount(0)
  await expect(hour(await visit(), '7 PM')).toContainText('5 free')
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment', 'We could not accept your payment'])
  expect((await outbox(person.email))[1].text).toContain('Reason: The money did not arrive')
  await expect(h1(ana)).toHaveText('We could not accept your payment')

  await ben.getByRole('button', { name: 'Take it back' }).click()
  await expect(inQueue(ben, 'Ana Dos')).toContainText('Court 2, 7 to 8 PM')
  await expect(hour(await visit(), '7 PM')).toContainText('4 free')
  await expect(h1(ana)).toHaveText("We're checking your payment")
})

test('[FR-20] Ben approves what Mia has open too: her rejection is refused with "Already approved by Ben, 5:12 PM", and there is one invoice and one email', async ({ visit }) => {
  invoicesSince('2027-05-01 00:00')
  await setClock('2027-05-05 17:06')
  const { page: ana, person } = await paysOnline(visit, 'Ana Tres', '2027-05-05 19:00', { court: 2 })

  await setClock('2027-05-05 17:12', false)
  const ben = await atDesk(visit, 'Ben')
  const mia = await atDesk(visit, 'Mia')
  await chooseReason(mia, 'Ana Tres', 'Money did not arrive')
  // her list is a few seconds old: the next one is still on its way
  await mia.route('**/api/staff/desk*', () => {})
  await approve(ben, 'Ana Tres')
  await expect(payment(ben)).toContainText('Approved: Ana Tres, Court 2, 7 to 8 PM.')
  await rejectButton(mia).click()
  await expect(payment(mia)).toContainText('Already approved by Ben, 5:12 PM. Nothing was changed.')

  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await expect(ana.getByRole('button', { name: /^Save invoice \d+$/ })).toHaveCount(1)
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment', 'Court 2 is yours'])
  const files = (await outbox(person.email)).flatMap((mail) => mail.attachments ?? []).map((file) => file.filename)
  expect(files).toEqual(['qr-code.png', expect.stringMatching(/^invoice-\d{6}\.pdf$/)])
})
