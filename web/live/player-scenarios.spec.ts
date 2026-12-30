import type { Page } from '@playwright/test'
import { reach } from '../tests/reach'
import { bookAddress, chooseHours, chosenHours, expect, h1, hold, holdButton, hour, proofButton, readQr, someone, subjects, test, typeDetails } from './players'
import { outbox, setClock } from './program'
import { approve, atDesk, PASSWORD, receipt } from './staff'

// 21 to 28 April 2027 belong to this file. The rows of a scenario prove its details; here it is walked from end to end.

const timer = (page: Page) => page.getByRole('timer')
const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText())
const NO_REFUND = 'No refund or change if you cannot come. If we close the court, pick a new time or get your money back.'

/** She has paid in her wallet and sends what it shows. */
async function sendsReceipt(page: Page, reference: string) {
  const screenshot = { name: 'screenshot.png', mimeType: 'image/png', buffer: await receipt(page, reference) }
  await page.getByLabel('Add your screenshot').setInputFiles(screenshot)
  await page.getByLabel('Reference number').fill(reference)
  await proofButton(page).click()
  await expect(h1(page)).toHaveText("We're checking your payment")
}

test("[SC-1] [FR-56] Ana books tonight's court and Ben approves: exactly two emails, the second with a payment receipt until the BIR permit is there", async ({ visit }) => {
  await setClock('2027-04-21 17:00') // a Wednesday
  const person = { ...someone('Ana'), name: 'Ana Castro' }

  // 1. tonight, the next free hour and a free court; another day, hour or court, and the next hour too
  const ana = await visit()
  await expect(h1(ana)).toHaveText('Play tonight')
  await expect(hour(ana, '6 PM')).toHaveAttribute('aria-pressed', 'true')
  await expect(ana.getByRole('link', { name: 'Book Court 1' })).toBeVisible()
  await ana.getByRole('button', { name: 'Tomorrow' }).click()
  await expect(h1(ana)).toHaveText('Play tomorrow')
  await ana.getByRole('button', { name: 'Today' }).click()
  await chooseHours(ana, '7 PM', '8 PM')
  await expect(ana.getByText('₱800', { exact: true })).toBeVisible()
  await hour(ana, '8 PM').click()
  await expect(chosenHours(ana)).toHaveCount(1)
  await ana.getByRole('button', { name: 'Court 2' }).click()

  // 2. the total and the rule, then her details
  await ana.getByRole('link', { name: 'Book Court 2' }).click()
  await expect(ana.getByText('Tonight, ₱400.00')).toBeVisible()
  await expect(ana.getByText(NO_REFUND)).toBeVisible()
  await typeDetails(ana, person)

  // 3. hers for 15 minutes, with everything she needs to pay
  await holdButton(ana).click()
  await expect(timer(ana)).toHaveText(/^1[45]:\d\d$/)
  await ana.getByRole('button', { name: 'Copy the amount' }).click()
  expect(await clipboard(ana)).toBe('400.00')
  for (const account of ['Sample Bank', 'Maya', 'GCash']) {
    await ana.getByRole('button', { name: account, exact: true }).click()
    await ana.getByRole('button', { name: `Copy the ${account} number` }).click()
  }
  expect(await clipboard(ana)).toBe('09170000001')
  const code = ana.waitForEvent('download')
  await ana.getByRole('button', { name: 'Save the QR code to my photos' }).click()
  expect((await code).suggestedFilename()).toBe('GCash-qr.jpg')

  // 4. she has paid
  await sendsReceipt(ana, '7001 442 118350')
  await expect(timer(ana)).toHaveCount(0)
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment'])

  // 5. Ben sees the money and approves
  const ben = await atDesk(visit)
  await approve(ben, person.name)
  await expect(ben.getByText('Approved: Ana Castro, Court 2, 7 to 8 PM. The email goes out now.')).toBeVisible()
  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await expect(ana.getByText('Your payment receipt is in your email. The paper invoice waits for you at the counter.')).toBeVisible()
  await expect.poll(() => subjects(person.email)).toHaveLength(2)

  // told twice, and never again: the next morning's list has left the program, and nothing for her
  await setClock('2027-04-22 05:00')
  await expect.poll(async () => (await subjects('ben@example.com')).join()).toMatch(/Today's bookings, [^,]*22 Apr/)
  const mails = await outbox(person.email)
  expect(mails.map((mail) => mail.subject)).toEqual(['We are checking your payment', 'Court 2 is yours'])
  expect(mails.map((mail) => mail.reply_to)).toEqual(['desk@example.com', 'desk@example.com'])
  const [door, paper, ...more] = mails[1].attachments!
  expect(more).toEqual([])
  expect(paper.filename).toBe('payment-receipt.pdf')
  expect(Buffer.from(paper.content, 'base64').subarray(0, 5).toString()).toBe('%PDF-')
  expect(mails[1].text).toContain('It is not a tax invoice. Your paper invoice waits for you at the counter.')
  expect(await readQr(ana, Buffer.from(door.content, 'base64'))).toMatch(/^\S{20,}$/)
})

test('[NFR-13] keyboard only: SC-1', async ({ visit }) => {
  await setClock('2027-04-22 18:05')
  const person = { ...someone('Ana'), name: 'Ana Domingo' }
  const ana = await visit()
  await ana.getByText('Book Court 1').waitFor()
  await reach(ana, 'Court 2')
  await ana.keyboard.press('Space')
  await reach(ana, 'Book Court 2')
  await ana.keyboard.press('Enter')

  await expect(h1(ana)).toBeFocused()
  await expect(ana.getByText('Tonight, ₱400.00')).toBeVisible()
  await expect(ana.getByText(NO_REFUND)).toBeVisible()
  for (const [label, text] of [['Name', person.name], ['Email', person.email], ['Mobile number', person.mobile]]) {
    await reach(ana, label)
    await ana.keyboard.type(text)
  }
  await ana.keyboard.press('Enter')

  await expect(timer(ana)).toBeVisible()
  await reach(ana, 'Copy the amount')
  await ana.keyboard.press('Enter')
  await expect.poll(() => clipboard(ana)).toBe('400.00')
  const reference = '7001 442 118351'
  const picture = await receipt(ana, reference)
  await reach(ana, 'Add your screenshot')
  const chooser = ana.waitForEvent('filechooser')
  await ana.keyboard.press('Enter')
  await (await chooser).setFiles({ name: 'screenshot.png', mimeType: 'image/png', buffer: picture })
  await reach(ana, 'Reference number')
  await ana.keyboard.type(reference)
  await ana.keyboard.press('Enter')
  await expect(h1(ana)).toHaveText("We're checking your payment")

  // Ben has no mouse either
  const ben = await visit('/staff')
  await ben.setViewportSize({ width: 1280, height: 800 })
  await reach(ben, 'Email')
  await ben.keyboard.type('ben@example.com')
  await reach(ben, 'Password')
  await ben.keyboard.type(PASSWORD)
  await ben.keyboard.press('Enter')
  await reach(ben, /^Ana Domingo/)
  await ben.keyboard.press('Enter')
  await expect(ben.getByRole('heading', { name: person.name })).toBeFocused()
  await reach(ben, 'Money arrived, approve')
  await ben.keyboard.press('Enter')
  await expect(ben.getByText('Approved: Ana Domingo, Court 2, 7 to 8 PM.')).toBeVisible()

  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await expect(h1(ana)).toBeFocused()
  const download = ana.waitForEvent('download')
  await reach(ana, 'Save to photos')
  await ana.keyboard.press('Enter')
  expect((await download).suggestedFilename()).toMatch(/^[A-Z0-9]{3}-[A-Z0-9]{3}\.png$/)
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment', 'Court 2 is yours'])
})

test('[SC-13] a senior books: ₱400.00 drops to ₱285.71 before he pays; at the door Ben looks at the card, and without it he pays ₱114.29 more', async ({ visit }) => {
  await setClock('2027-04-23 17:00')
  const ben = await atDesk(visit)
  const codes: string[] = []
  for (const [court, name, reference] of [[3, 'Ramon Reyes', '7001 442 118352'], [4, 'Ramon Santos', '7001 442 118353']] as const) {
    const person = { ...someone('Ramon'), name }
    const ramon = await visit(bookAddress('2027-04-23 18:00', court))
    await expect(ramon.getByText('Tonight, ₱400.00')).toBeVisible()
    await ramon.getByLabel('Senior, PWD or athlete ID, 20% off').check()
    await ramon.getByLabel('Card').selectOption('Senior citizen')
    await ramon.getByLabel('ID number').fill('SC-12345')
    await expect(ramon.getByText('Tonight, ₱285.71 instead of ₱400.00')).toBeVisible()
    await hold(ramon, person)
    await expect(ramon.getByText('₱285.71', { exact: true })).toBeVisible()
    await sendsReceipt(ramon, reference)
    await approve(ben, name, '285.71')
    await expect(h1(ramon)).toHaveText(`Court ${court} is yours`)
    codes.push((await ramon.getByText(/^[A-Z0-9]{3}-[A-Z0-9]{3}$/).textContent())!)
    await expect.poll(async () => (await outbox(person.email)).at(-1)?.text).toContain('Please bring the card for your discount (Senior citizen). Without it, you pay ₱114.29 more at the door.')
  }

  const comes = async (code: string) => {
    await ben.goto('/staff')
    const scan = ben.getByLabel('Scan a QR code or type a booking code')
    await scan.fill(code)
    await scan.press('Enter')
    await expect(ben.getByRole('heading', { name: 'Look at the card first' })).toBeVisible()
  }
  // with the card
  await comes(codes[0])
  await expect(ben.getByRole('status')).toContainText('CardSenior citizenName on itRamon ReyesID numberSC-12345')
  await ben.getByRole('button', { name: 'The card is right, check in' }).click()
  await expect(ben.getByRole('heading', { name: 'Checked in' })).toBeVisible()
  await expect(ben.getByText('Court 3, 6 to 7 PM, Ramon Reyes, paid')).toBeVisible()

  // without it nobody is let in before the difference is paid
  await comes(codes[1])
  await ben.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
  await expect(ben.getByRole('heading', { name: 'Without the card: ₱114.29 to pay' })).toBeVisible()
  await expect(ben.getByRole('heading', { name: 'Checked in' })).toHaveCount(0)
  await ben.getByRole('button', { name: '₱114.29 is paid, check in' }).click()
  await expect(ben.getByRole('heading', { name: 'Checked in' })).toBeVisible()
  await expect(ben.getByText('Court 4, 6 to 7 PM, Ramon Santos, paid')).toBeVisible()
})
