import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { bookAddress, bookingCode, expect, h1, hold, hour, linkIn, readQr, someone, subjects, test } from './players'
import { outbox, report, setClock, switchMail } from './program'
import { approve, atDesk, inQueue, paysOnline, sendsReceipt } from './staff'

// 8 to 19 March 2027 belong to this file.

// also after a test that stopped halfway
test.afterEach(() => switchMail(true))

async function saves(page: Page, button: string) {
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: button }).click()
  const file = await download
  return { name: file.suggestedFilename(), bytes: readFileSync(await file.path()) }
}

test('[FR-12] a link that cannot be guessed opens one booking; within 10 seconds of the approval it says "Court 2 is yours" without a reload', async ({ visit }) => {
  await setClock('2027-03-08 17:00')
  const { page: ana, person } = await paysOnline(visit, 'Ana Bautista', '2027-03-08 19:00', { court: 2 })
  const { person: leo } = await paysOnline(visit, 'Leo Bautista', '2027-03-08 20:00', { court: 3 })
  await expect.poll(async () => [...(await subjects(person.email)), ...(await subjects(leo.email))]).toHaveLength(2)
  const [link, another] = [linkIn((await outbox(person.email))[0]), linkIn((await outbox(leo.email))[0])]
  expect(link).not.toBe(another)
  expect(link).toMatch(/#[A-Z0-9]{3}-[A-Z0-9]{3}\.[\w-]{43}$/) // the booking code, and 256 bits by chance

  // from the email on another phone: where it stands, and nothing about Leo
  const phone = await visit(link)
  await expect(h1(phone)).toHaveText("We're checking your payment")
  await expect(phone.getByRole('main')).toContainText('Tonight7 to 8 PMYou sent₱400.00')
  await expect(phone.getByRole('main')).not.toContainText('Court 3')
  // the right code with one letter of the secret changed, and there is nothing to see
  const stranger = await visit(link.replace(/\.[\w-](?=[\w-]{42}$)/, (start) => (start === '.A' ? '.B' : '.A')))
  await expect(h1(stranger)).toHaveText('We cannot find this booking')
  await expect(stranger.getByRole('main')).not.toContainText('Court')

  await ana.evaluate(() => Object.assign(window, { sameDocument: true }))
  const ben = await atDesk(visit)
  await approve(ben, person.name)
  await expect(h1(ana)).toHaveText('Court 2 is yours', { timeout: 10_000 })
  expect(await ana.evaluate(() => 'sameDocument' in window)).toBe(true)

  const code = await bookingCode(ana)
  await expect(ana.getByRole('main')).toContainText('Tonight, 7 to 8 PM')
  await expect(ana.getByRole('img', { name: `QR code for the door, booking code ${code}` })).toBeVisible()
  const receipt = await saves(ana, 'Save payment receipt')
  expect(receipt.name).toBe('payment-receipt.pdf')
  expect(receipt.bytes.subarray(0, 5).toString()).toBe('%PDF-')

  // the QR code opens the door: Ben's scanner types what is in it and presses Enter
  const picture = await saves(ana, 'Save to photos')
  expect(picture.name).toBe(`${code}.png`)
  const scan = ben.getByLabel('Scan a QR code or type a booking code')
  await scan.fill(await readQr(ana, picture.bytes))
  await scan.press('Enter')
  await expect(ben.getByRole('heading', { name: 'Checked in' })).toBeVisible()
  await expect(ben.getByText('Court 2, 7 to 8 PM, Ana Bautista, paid')).toBeVisible()
})

test('[FR-11] proof after the 15 minutes: the free court is hers again and waits since 7:17 PM; Leo keeps what he holds, and after play has started it is too late; both go on To settle', async ({ visit }) => {
  const holds = async (name: string, from: string, court: number) => {
    const page = await visit(bookAddress(from, court))
    await hold(page, { ...someone('Ana'), name })
    return page
  }
  await setClock('2027-03-09 18:50')
  const started = await holds('Ana Flores', '2027-03-09 19:00', 4)
  await setClock('2027-03-09 19:00')
  const free = await holds('Ana Garcia', '2027-03-09 21:00', 2)
  const gone = await holds('Ana Hizon', '2027-03-09 21:00', 3)

  // the court is empty, but play has started
  await setClock('2027-03-09 19:06')
  await started.reload()
  await expect(h1(started)).toHaveText('Your 15 minutes are over')
  await sendsReceipt(started, '7001 442 118360')
  await expect(h1(started)).toHaveText('We could not keep the court for you')

  await setClock('2027-03-09 19:16')
  const leo = await holds('Leo Hizon', '2027-03-09 21:00', 3)
  await setClock('2027-03-09 19:17', false)
  for (const page of [free, gone]) {
    await page.reload()
    await expect(h1(page)).toHaveText('Your 15 minutes are over')
    await expect(page.getByText('Send your proof below. If the hours are still free, they are yours again.')).toBeVisible()
  }
  await sendsReceipt(free, '7001 442 118361')
  await expect(h1(free)).toHaveText("We're checking your payment")
  await expect(free.getByRole('main')).toContainText('Tonight9 to 10 PMYou sent₱400.00Sent at7:17 PM')
  await sendsReceipt(gone, '7001 442 118362')
  await expect(h1(gone)).toHaveText('We could not keep the court for you')
  await expect(gone.getByText('Court 3 on Tue 9 Mar, 9 to 10 PM, was taken meanwhile, or play had started. We have ₱400.00 of yours.')).toBeVisible()
  await expect(leo.getByRole('timer')).toBeVisible()
  await expect(hour(await visit(), '9 PM')).toContainText('3 free')

  await setClock('2027-03-09 19:20', false)
  const ben = await atDesk(visit)
  await expect(inQueue(ben, 'Ana Garcia')).toContainText('Court 2, 9 to 10 PM3 min')
  await expect(inQueue(ben, 'Ana Flores')).toHaveCount(0)
  await expect(inQueue(ben, 'Ana Hizon')).toHaveCount(0)
  await ben.getByRole('link', { name: 'To settle', exact: true }).click()
  for (const [name, slot] of [['Ana Flores', 'Court 4, Tue 9 Mar, 7 to 8 PM'], ['Ana Hizon', 'Court 3, Tue 9 Mar, 9 to 10 PM']]) {
    const entry = ben.getByRole('listitem').filter({ hasText: name })
    await expect(entry).toContainText('₱400.00')
    await expect(entry).toContainText(`The proof came late, and the hours were gone. It was ${slot}.`)
  }
})

test('[FR-57] the mail service is down for 20 minutes: bookings go on, and then every email goes out once; the booking says what became of each', async ({ visit }) => {
  await setClock('2027-03-10 17:00')
  await switchMail(false)
  const { page: ana, person } = await paysOnline(visit, 'Ana Mendoza', '2027-03-10 19:00', { court: 2 })
  const { page: leos, person: leo } = await paysOnline(visit, 'Leo Mendoza', '2027-03-10 19:00', { court: 3 })
  const ben = await atDesk(visit)
  await approve(ben, person.name)
  await expect(h1(ana)).toHaveText('Court 2 is yours')
  const record = `/staff/bookings/${await bookingCode(ana)}`
  const emails = ben.getByRole('list', { name: 'Emails' }).getByRole('listitem')
  await ben.goto(record)
  await expect(emails).toHaveText([/^We are checking your payment: goes out soon, /, /^The court is yours: goes out soon, /])
  expect([...(await subjects(person.email)), ...(await subjects(leo.email))]).toEqual([])

  await switchMail(true)
  await setClock('2027-03-10 17:20')
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment', 'Court 2 is yours'])
  await expect.poll(() => subjects(leo.email)).toEqual(['We are checking your payment'])
  await ben.reload()
  await expect(emails).toHaveText([/^We are checking your payment: sent, 5:2\d PM$/, /^The court is yours: sent, 5:2\d PM$/])

  // Resend reports later what became of them
  const [first, second] = await outbox(person.email)
  await report(first, 'email.delivered')
  await report(second, 'email.bounced')
  await ben.reload()
  await expect(emails).toHaveText([/^We are checking your payment: arrived, /, /^The court is yours: did not arrive, /])

  // three days without the mail service: the app gives up and says so
  await switchMail(false)
  await ben.goto('/staff')
  await approve(ben, leo.name)
  await expect(h1(leos)).toHaveText('Court 3 is yours')
  const leosRecord = `/staff/bookings/${await bookingCode(leos)}`
  await setClock('2027-03-13 16:45')
  const mia = await atDesk(visit, 'Mia', leosRecord)
  const last = mia.getByRole('list', { name: 'Emails' }).getByRole('listitem').last()
  await expect(last).toHaveText(/^The court is yours: goes out soon, /)
  await setClock('2027-03-13 17:30')
  await expect(async () => {
    await mia.reload()
    await expect(last).toHaveText(/^The court is yours: could not be sent, /, { timeout: 1000 })
  }).toPass({ timeout: 15_000 })
  expect(await subjects(person.email)).toHaveLength(2)
  expect(await subjects(leo.email)).toHaveLength(1)
})
