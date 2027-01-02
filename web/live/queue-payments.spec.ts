import type { Page } from '@playwright/test'
import { enter, reach } from '../tests/reach'
import { buysOnline, card, codeOn, subjects } from './desk'
import { expect, h1, hour, test } from './players'
import { outbox, setClock } from './program'
import { approve, approveButton, asOwner, atDesk, atDeskByKeys, chooseReason, inQueue, openPayment, payment, paysOnline, receipt, rejectButton } from './staff'

// 3 to 6 May 2027 belong to this file, and 3 to 7 December, because two rows name 3 Dec.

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
    'Ana Uno₱400.00GCash, Court 2, 8 to 9 PMwaits 7 min',
    'Leo Uno₱400.00GCash, Court 3, 9 to 10 PMwaits 6 min',
    'Ramon Uno₱400.00GCash, Court 4, 6 to 7 PMUrgent, 5 min',
  ]
  await expect(inQueue(ben, 'Uno')).toHaveText(before)

  await ben.evaluate(() => Object.assign(window, { sameDocument: true }))
  await paysOnline(visit, 'Mia Uno', '2027-05-03 22:00', { court: 5 })
  await ben.waitForFunction(() => document.querySelector('.queue')?.textContent?.includes('Mia Uno'), undefined, { timeout: 5000 })
  await expect(inQueue(ben, 'Uno')).toHaveText([...before, 'Mia Uno₱400.00GCash, Court 5, 10 to 11 PMjust now'])
  expect(await ben.evaluate(() => 'sameDocument' in window)).toBe(true)
})

test('[FR-19] rejected with "Money did not arrive": the hour is free at once and Ana reads why; taken back, the payment is in the queue again with the same hour', async ({ visit }) => {
  await setClock('2027-05-04 17:00')
  const { page: ana, person } = await paysOnline(visit, 'Ana Dos', '2027-05-04 19:00', { court: 2 })
  await expect(hour(await visit(), '7 PM')).toContainText('4 free')
  // Emails leave once a second. One about checking that is no longer true by then is rightly not sent.
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment'])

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

test('[FR-16] a wrong digit is corrected and the payment approved: it holds the right number, and the history shows the old one', async ({ visit }) => {
  await setClock('2027-05-05 17:00')
  const { page: ana } = await paysOnline(visit, 'Ana Tres', '2027-05-05 19:00', { court: 2, reference: '7021334771209' })
  const ben = await atDesk(visit)
  await openPayment(ben, 'Ana Tres')
  const open = payment(ben)
  await open.getByRole('button', { name: 'Correct' }).click()
  await open.getByLabel('Reference number on the screenshot').fill('7021334771208')
  await open.getByRole('button', { name: 'Save number' }).click()
  await expect(open.locator('.reference')).toHaveText('7021334771208')
  await approveButton(ben).click()
  await expect(open).toContainText('Approved: Ana Tres')

  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await ben.goto(`/staff/bookings/${await codeOn(ana)}`)
  await expect(card(ben, 'Money')).toContainText('7021334771208')
  await expect(card(ben, 'Money')).not.toContainText('7021334771209')
  await expect(card(ben, 'History')).toContainText('reference number from 7021334771209 to 7021334771208')
})

test('[FR-18] ₱300.00 of ₱400.00 is refused; with ₱400.00 Ana\'s page says "Court 2 is yours", the second email leaves, and the log names Ben and the time', async ({ visit }) => {
  await setClock('2027-05-06 17:12', false)
  const { page: ana, person } = await paysOnline(visit, 'Ana Quatro', '2027-05-06 19:00', { court: 2 })
  const ben = await atDesk(visit)
  await approve(ben, 'Ana Quatro', '300')
  await expect(payment(ben).getByRole('alert')).toContainText('Less than the amount due arrived')
  await expect(h1(ana)).toHaveText("We're checking your payment")

  await ben.getByLabel('What arrived').fill('400')
  await approveButton(ben).click()
  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment', 'Court 2 is yours'])

  const { page: log } = await asOwner(visit, '/staff/log')
  const entry = log.locator('.log li').filter({ hasText: await codeOn(ana) }).filter({ hasText: 'Payment approved' })
  await expect(entry).toContainText('Thu 6 May 2027, 5:12 PMBen')
  await expect(entry).toContainText('amount arrived ₱400.00')
})

test('[FR-17] a number used on 3 Dec and a picture used before: the warning names booking and date, nothing is approved until Ben writes why, and the log keeps the reason', async ({ visit }) => {
  await setClock('2027-12-03 17:00')
  const friday = await atDesk(visit)
  const [reference, picture] = ['6021334771201', await receipt(friday, '6021334771201')]
  const first = await buysOnline(visit, friday, 'Mia Vorher', '2027-12-03 19:00', { court: 2, reference, picture })

  await setClock('2027-12-06 17:00')
  await paysOnline(visit, 'Ana Danach', '2027-12-06 19:00', { court: 2, reference, picture: await receipt(friday, '7188250946635') })
  await paysOnline(visit, 'Leo Danach', '2027-12-06 19:00', { court: 3, picture })
  const ben = await atDesk(visit)
  const open = payment(ben)
  for (const [name, warning] of [
    ['Ana Danach', 'This reference number was used on 3 Dec.'],
    ['Leo Danach', 'This picture was used on 3 Dec.'],
  ]) {
    await openPayment(ben, name)
    await expect(open).toContainText(warning)
    await expect(open.getByRole('link', { name: first.code })).toBeVisible()
    await approveButton(ben).click()
    await expect(open).toContainText('Write the reason, 5 to 300 characters.')
    await expect(inQueue(ben, name)).toBeVisible()
    await open.getByLabel('To approve anyway, write why').fill(`${name} paid for both`)
    await approveButton(ben).click()
    await expect(open).toContainText(`Approved: ${name}`)
  }

  const { page: log } = await asOwner(visit, '/staff/log')
  for (const name of ['Ana Danach', 'Leo Danach']) {
    await expect(log.locator('.log li').filter({ hasText: `Reason: ${name} paid for both` })).toContainText('Payment approved')
  }
})

/** The payment of this person lies open, and the keyboard goes on from there. */
const lies = (page: Page, name: string) => expect(payment(page).getByRole('heading', { name })).toBeFocused()

/** Chooses why it is rejected, without a mouse: a list goes to what begins with the letters typed. */
async function why(page: Page, letters: string, reason: string) {
  await enter(page, 'Reject with a reason')
  await expect(page.getByLabel('Why it is rejected')).toBeFocused()
  await page.keyboard.type(letters)
  await expect(page.getByLabel('Why it is rejected')).toHaveValue(reason)
}

test('[SC-3, FR-28, NFR-13] Ben clears the queue: oldest first with urgent ones marked, one approved, one with a used number rejected, an email sent again to the corrected address with the change in the history, and two clerks at the same payment, keyboard only: SC-3', async ({ visit }) => {
  test.setTimeout(120_000)
  await setClock('2027-12-03 20:00')
  const reference = '6021334771299'
  await buysOnline(visit, await atDesk(visit), 'Ramon Reihe', '2027-12-03 21:00', { court: 1, reference })

  await setClock('2027-12-07 16:50')
  const { page: hers, person: ana } = await paysOnline(visit, 'Ana Reihe', '2027-12-07 20:00', { court: 2 })
  await setClock('2027-12-07 17:01')
  const { person: leo } = await paysOnline(visit, 'Leo Reihe', '2027-12-07 18:00', { court: 3, reference, picture: await receipt(hers, '7188250946999') })
  await setClock('2027-12-07 17:03')
  await paysOnline(visit, 'Mia Reihe', '2027-12-07 21:00', { court: 4 })

  // 1. oldest first, with how long each has waited; urgent after 10 minutes or when play starts within the hour
  await setClock('2027-12-07 17:05', false)
  const ben = await atDeskByKeys(visit)
  await expect(inQueue(ben, 'Reihe')).toHaveText([
    /^Ana Reihe₱400\.00GCash, Court 2, 8\sto\s9\sPMUrgent, 1[45] min$/,
    /^Leo Reihe₱400\.00GCash, Court 3, 6\sto\s7\sPMUrgent, [34] min$/,
    /^Mia Reihe₱400\.00GCash, Court 4, 9\sto\s10\sPMwaits [12] min$/,
  ])

  // 2. the screenshot beside the amount due and the reference number, and how soon play starts
  const open = payment(ben)
  await enter(ben, /^Ana Reihe/)
  await lies(ben, 'Ana Reihe')
  await expect(open).toContainText('plays in 2 h 55 min')
  await expect(open.getByRole('button', { name: 'Enlarge the screenshot from Ana Reihe' }).locator('img')).toHaveJSProperty('naturalWidth', 360)
  await expect(open).toContainText('Should be in GCash, 0917 000 0001')
  await expect(open).toContainText('₱400.00')
  await expect(open.locator('.reference')).toHaveText(/^\d{13}$/)

  // 3. approved, and the email goes out
  await enter(ben, 'Money arrived, approve')
  await expect.poll(() => subjects(ana.email)).toEqual(['We are checking your payment', 'Court 2 is yours'])

  // 4. the number of the next one was used before, so it needs a reason
  await expect(open).toContainText('Approved: Ana Reihe')
  await enter(ben, /^Leo Reihe/, 'Shift+Tab')
  await lies(ben, 'Leo Reihe')
  await expect(open).toContainText('This reference number was used on 3 Dec.')
  await enter(ben, 'Money arrived, approve')
  await expect(open).toContainText('Write the reason, 5 to 300 characters.')
  await expect(inQueue(ben, 'Leo Reihe')).toBeVisible()

  // 5. rejected: the hour is free, and Leo reads why
  await expect(hour(await visit(), '6 PM')).toContainText('4 free')
  await why(ben, 'Used', 'used_before')
  await enter(ben, 'Reject and tell the player')
  await expect(open).toContainText('Rejected: Leo Reihe.')
  await expect(hour(await visit(), '6 PM')).toContainText('5 free')
  await expect.poll(async () => (await outbox(leo.email)).at(-1)?.text).toContain('Reason: This proof was used before')

  // 6. Ana calls: her address has a typing mistake
  const right = ana.email.replace('.com', '.org')
  await enter(ben, 'Bookings', 'Shift+Tab')
  await ben.getByLabel('Find a booking').waitFor()
  await reach(ben, 'Find a booking')
  await ben.keyboard.type('Ana Reihe')
  await expect(ben.getByRole('list', { name: 'Bookings' }).getByRole('link')).toHaveText([new RegExp(await codeOn(hers))])
  await enter(ben, /^Ana Reihe/)
  await expect(ben.getByRole('heading', { name: 'Ana Reihe', level: 1 })).toBeFocused()
  await enter(ben, 'Correct the details')
  await reach(ben, 'Email, if any')
  await ben.keyboard.type(right) // Tab has selected the old one
  await enter(ben, 'Save the details')
  await expect(ben.getByText('The contact details are corrected.')).toBeFocused()
  await enter(ben, 'Send the last email again')
  await expect(ben.getByText('The last email goes out again')).toBeFocused()
  await expect.poll(() => subjects(right)).toEqual(['Your booking has a new link', 'Court 2 is yours'])
  await expect(card(ben, 'History')).toContainText('Contact corrected: corrected email, email from a…@example.com to a…@example.org')

  // 7. two clerks open the same payment, and the first decision counts
  await setClock('2027-12-07 17:12', false)
  await enter(ben, 'Desk', 'Shift+Tab')
  const mia = await atDeskByKeys(visit, 'Mia')
  for (const clerk of [ben, mia]) {
    await inQueue(clerk, 'Mia Reihe').waitFor()
    await enter(clerk, /^Mia Reihe/)
    await lies(clerk, 'Mia Reihe')
    await approveButton(clerk).waitFor()
  }
  await why(mia, 'Money', 'no_money')
  await mia.route('**/api/staff/desk*', () => {}) // her list is a few seconds old
  await enter(ben, 'Money arrived, approve')
  await expect(open).toContainText('Approved: Mia Reihe')
  await enter(mia, 'Reject and tell the player')
  await expect(payment(mia)).toContainText('Already approved by Ben, 5:12 PM')
})
