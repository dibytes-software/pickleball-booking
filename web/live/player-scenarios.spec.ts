import type { Page } from '@playwright/test'
import { reach } from '../tests/reach'
import { bookAddress, bookingCode, chooseHours, chosenHours, expect, h1, hold, holdButton, hour, readQr, someone, subjects, test, typeDetails } from './players'
import { outbox, setClock, textOf } from './program'
import { approve, approveButton, asOwner, atDesk, CERTIFICATE, download, inQueue, PASSWORD, PERMIT, receipt, sendsReceipt, startInvoices } from './staff'

// 21 to 29 April 2027 belong to this file. The rows of a scenario prove its details; here it is walked from end to end.
// The last test starts emailed invoices, and there is no way back.

const timer = (page: Page) => page.getByRole('timer')
const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText())
const NO_REFUND = 'No refund or change if you cannot come. If we close the court, pick a new time or get your money back.'

/** SC-1, every step of it, on a Wednesday in April 2027. `paper` is what her page says about the paper in the end. Gives
 *  her page, and the paper from the second of exactly two emails with the words of that email. */
async function anasEvening(visit: (address?: string) => Promise<Page>, date: number, name: string, reference: string, paper: string) {
  await setClock(`2027-04-${date} 17:00`)
  const person = { ...someone('Ana'), name }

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
  await ana.getByRole('button', { name: 'Save the GCash QR code' }).click()
  expect((await code).suggestedFilename()).toBe('GCash-qr.jpg')

  // 4. she has paid
  await sendsReceipt(ana, reference)
  await expect(h1(ana)).toHaveText("We're checking your payment")
  await expect(timer(ana)).toHaveCount(0)
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment'])

  // 5. Ben sees the money and approves
  const ben = await atDesk(visit)
  await approve(ben, person.name)
  await expect(ben.getByText(`Approved: ${name}, Court 2, 7 to 8 PM. The email goes out now.`)).toBeVisible()
  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await expect(ana.getByText(paper, { exact: true })).toBeVisible()
  await expect.poll(() => subjects(person.email)).toHaveLength(2)

  // saved: the booking, the payment, who approved it and when
  await ben.goto(`/staff/bookings/${await bookingCode(ana)}`)
  await expect(ben.getByRole('heading', { name: person.name })).toBeVisible()
  await expect(ben.getByRole('main')).toContainText(`Court 2, Wed ${date} Apr, 7 to 8 PM, ₱400.00`)
  await expect(ben.getByRole('main')).toContainText(`Amount due₱400.00Arrived₱400.00Reference number${reference}`)
  await expect(ben.getByRole('main')).toContainText(/Approved by Ben, 5:0\d PM\./)

  // told twice, and never again: the next morning's list has left the program, and nothing for her
  await setClock(`2027-04-${date + 1} 05:00`)
  await expect.poll(async () => (await subjects('ben@example.com')).join())
    .toMatch(new RegExp(`Today's bookings, [^,]*${date + 1} Apr`))
  const mails = await outbox(person.email)
  expect(mails.map((mail) => mail.subject)).toEqual(['We are checking your payment', 'Court 2 is yours'])
  expect(mails.map((mail) => mail.reply_to)).toEqual(['desk@example.com', 'desk@example.com'])
  const [door, pdf, ...more] = mails[1].attachments!
  expect(more).toEqual([])
  expect(await readQr(ana, Buffer.from(door.content, 'base64'))).toMatch(/^\S{20,}$/)
  return { ana, email: mails[1].text, file: pdf.filename, words: textOf(Buffer.from(pdf.content, 'base64')) }
}

test("[SC-1] [FR-56] Ana books tonight's court and Ben approves: exactly two emails, the second with a payment receipt until the BIR permit is there", async ({ visit }) => {
  const says = 'Your payment receipt is in your email. The paper invoice waits for you at the counter.'
  const { email, file, words } = await anasEvening(visit, 21, 'Ana Castro', '7001 442 118350', says)
  expect(email).toContain('It is not a tax invoice. Your paper invoice waits for you at the counter.')
  expect(file).toBe('payment-receipt.pdf')
  expect(words).toContain('THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX')
  expect(words).toContain('Ana Castro')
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
  await ben.getByLabel('Email').waitFor()
  await reach(ben, 'Email')
  await ben.keyboard.type('ben@example.com')
  await reach(ben, 'Password')
  await ben.keyboard.type(PASSWORD)
  await ben.keyboard.press('Enter')
  await inQueue(ben, person.name).waitFor()
  await reach(ben, /^Ana Domingo/)
  await ben.keyboard.press('Enter')
  await expect(ben.getByRole('heading', { name: person.name })).toBeFocused()
  await approveButton(ben).waitFor()
  await reach(ben, 'Money arrived, approve')
  await ben.keyboard.press('Enter')
  await expect(ben.getByText('Approved: Ana Domingo, Court 2, 7 to 8 PM.')).toBeVisible()

  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await expect(h1(ana)).toBeFocused()
  const saved = ana.waitForEvent('download')
  await reach(ana, 'Save to photos')
  await ana.keyboard.press('Enter')
  expect((await saved).suggestedFilename()).toMatch(/^[A-Z0-9]{3}-[A-Z0-9]{3}\.png$/)
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment', 'Court 2 is yours'])
})

test('[SC-13] a senior books: ₱400.00 drops to ₱285.71 before he pays; at the door Ben looks at the card, no other ID counts, and without it he pays ₱114.29 more', async ({ visit }) => {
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
    await expect(h1(ramon)).toHaveText("We're checking your payment")
    await approve(ben, name, '285.71')
    await expect(h1(ramon)).toHaveText(`Court ${court} is yours`)
    codes.push(await bookingCode(ramon))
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
  await expect(ben.getByRole('status')).toContainText('Only the senior citizen card counts, no other ID.')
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

test('[SC-2] nothing paid: free after 15 minutes; paid at minute 14 and sent at minute 17: hers if it is free, otherwise Ben sends the money back or gives a new time', async ({ visit }) => {
  const nine = '2027-04-26 21:00'
  await setClock('2027-04-26 19:00')
  const [ana, leo, mia] = [{ ...someone('Ana'), name: 'Ana Rivera' }, { ...someone('Leo'), name: 'Leo Rivera' }, { ...someone('Mia'), name: 'Mia Rivera' }]
  const pages = []
  for (const [court, person] of [[1, ana], [2, leo], [3, mia]] as const) {
    const page = await visit(bookAddress(nine, court))
    await hold(page, person)
    pages.push(page)
  }
  const [anas, leos, mias] = pages
  await expect(hour(await visit(), '9 PM')).toContainText('2 free')

  // 1. nobody did anything for 15 minutes
  await setClock('2027-04-26 19:16')
  await expect(h1(anas)).toHaveText('Your 15 minutes are over', { timeout: 15_000 })
  await expect(anas.getByText('Court 1, tonight, 9 to 10 PM, is free for everyone again.')).toBeVisible()
  const others = await visit()
  await expect(hour(others, '9 PM')).toContainText('5 free')
  for (const court of [2, 3]) await hold(await visit(bookAddress(nine, court)))

  // 2. all three had paid at minute 14 and send their proof at minute 17
  await setClock('2027-04-26 19:17')
  await sendsReceipt(anas, '7001 442 118354')
  await expect(h1(anas)).toHaveText("We're checking your payment")
  for (const [page, reference] of [[leos, '7001 442 118355'], [mias, '7001 442 118356']] as const) {
    await expect(h1(page)).toHaveText('Your 15 minutes are over', { timeout: 15_000 })
    await sendsReceipt(page, reference)
    await expect(h1(page)).toHaveText('We could not keep the court for you')
  }

  // Ana's court was free, so she stands in Ben's queue
  const ben = await atDesk(visit)
  await expect(inQueue(ben, leo.name)).toHaveCount(0)
  await approve(ben, ana.name)
  await expect(h1(anas)).toHaveText('Court 1 is yours')

  // the other two paid for hours that are gone
  await ben.getByRole('link', { name: 'To settle', exact: true }).click()
  const entry = (name: string) => ben.getByRole('listitem').filter({ hasText: name })
  for (const [court, person] of [[2, leo], [3, mia]] as const) {
    await expect(entry(person.name)).toContainText('₱400.00')
    await expect(entry(person.name)).toContainText(`The proof came late, and the hours were gone. It was Court ${court}, Mon 26 Apr, 9 to 10 PM.`)
  }
  await entry(leo.name).getByRole('button', { name: 'Refund' }).click()
  await expect(ben.getByLabel('Amount sent back')).toHaveValue('400.00')
  await ben.getByLabel('Reference number').fill('8002 117 004411')
  await ben.getByLabel('Reason').fill('Somebody else had the court')
  await ben.getByRole('button', { name: 'The money is sent, record it' }).click()
  await expect(ben.getByText('The refund of ₱400.00 to Leo Rivera is recorded.')).toBeVisible()
  await expect(entry(leo.name)).toHaveCount(0)
  await expect(h1(leos)).toHaveText('We sent your money back')
  await expect.poll(() => subjects(leo.email)).toEqual(['We are checking your payment', 'We sent your money back'])
  expect((await outbox(leo.email))[1].text).toMatch(/₱400\.00[\s\S]*8002 117 004411/)

  await entry(mia.name).getByRole('button', { name: 'New time' }).click()
  await hour(ben, '10 PM').click()
  await ben.getByRole('button', { name: 'Move to Court 1, 10 to 11 PM' }).click()
  await expect(ben.getByText('Mia Rivera plays on Court 1, 10 to 11 PM now.')).toBeVisible()
  await expect(entry(mia.name)).toHaveCount(0)
  // nobody has looked at her money yet
  await expect(h1(mias)).toHaveText("We're checking your payment")
  await ben.goto('/staff')
  await approve(ben, mia.name)
  await expect(h1(mias)).toHaveText('Court 1 is yours')
  await expect(mias.getByRole('main')).toContainText('Tonight, 10 to 11 PM')
})

test("[SC-1] Ana books tonight's court with the permit there: exactly two emails, the second with the BIR invoice", async ({ visit }) => {
  await setClock('2027-04-28 16:30')
  await startInvoices(await asOwner(visit))
  const { ana, email, file, words } = await anasEvening(visit, 28, 'Ana Ocampo', '7001 442 118357', 'Your invoice is in your email')
  expect(email).toContain('Your invoice is attached.')
  expect(file).toBe('invoice-000001.pdf')
  for (const item of ['No. 000001', CERTIFICATE, PERMIT, 'Ana Ocampo', 'Court 2', '7001 442 118357', '357.14', '42.86', '400.00']) expect(words).toContain(item)
  // the same invoice on her page
  expect(textOf((await download(ana, 'Save invoice 1')).bytes)).toBe(words)
})
