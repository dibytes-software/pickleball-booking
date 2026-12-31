import type { Locator, Page, Request } from '@playwright/test'
import { bookAddress, chooseHours, expect, h1, hold, holdButton, hour, sendProof, sendStraight, someone, test, typeDetails } from './players'
import { momentIn, setClock } from './program'

// 7 to 14 April 2027 belong to this file.

const timer = (page: Page) => page.getByRole('timer')
const faster = (page: Page) => page.getByRole('dialog', { name: 'Someone was faster' })
const box = async (part: Locator) => (await part.boundingBox())!
const discountBox = (page: Page) => page.getByLabel('Senior, PWD or athlete ID, 20% off')
const companyBox = (page: Page) => page.getByLabel("Invoice in a company's name")

test('[FR-3] 3 to 5 PM costs ₱700.00, said at the top, and the refund rule stands right above the button', async ({ visit }) => {
  await setClock('2027-04-07 09:00')
  const ana = await visit()
  await chooseHours(ana, '3 PM', '4 PM')
  await ana.getByRole('link', { name: 'Book Court 1' }).click()
  await expect(h1(ana)).toHaveText('Court 1,3 to 5 PM')
  const total = ana.getByText('Today, ₱700.00')
  const rule = ana.getByText('No refund or change if you cannot come. If we close the court, pick a new time or get your money back.')
  await expect(total).toBeInViewport({ ratio: 1 })
  expect((await box(total)).y).toBeLessThan((await box(ana.getByLabel('Name', { exact: true }))).y)
  const under = await box(rule)
  const gap = (await box(holdButton(ana))).y - (under.y + under.height)
  expect(gap).toBeGreaterThanOrEqual(0)
  expect(gap).toBeLessThan(30) // no room for anything between them
})

test('[FR-4] with "ana@" as the email nothing is held, and the field says what to fix', async ({ visit }) => {
  await setClock('2027-04-07 17:00')
  const ana = await visit(bookAddress('2027-04-07 19:00', 2))
  const person = someone('Ana')
  await typeDetails(ana, { ...person, email: 'ana@' })
  await expect(ana.locator('input[type=password]')).toHaveCount(0)
  await expect(ana.getByText(/We need your details to keep the court for you and to reach you\. Email and mobile number are deleted 6 months after you play\./)).toBeVisible()
  await holdButton(ana).click()
  const email = ana.getByLabel('Email')
  await expect(email).toBeFocused()
  await expect(email).toHaveAttribute('aria-invalid', 'true')
  await expect(email).toHaveAccessibleDescription(/^This address is not complete\. It looks like ana@example\.com\./)
  await expect(timer(ana)).toHaveCount(0)
  const form = { ...person, email: 'ana@', court_id: 2, hours: [momentIn('2027-04-07 19:00')], company: null, discount: null }
  expect(await sendStraight(ana, form)).toBe('400 check_fields: Please check the marked fields.')
  await expect(hour(await visit(), '7 PM')).toContainText('5 free')

  await email.fill(person.email)
  await holdButton(ana).click()
  await expect(timer(ana)).toBeVisible()
})

test('[FR-5, SC-1] a double tap whose requests both arrive makes one hold and one countdown', async ({ visit }) => {
  await setClock('2027-04-08 19:00')
  // Any court: a second hold would find another one, so nothing but the app itself can stop it
  const ana = await visit(bookAddress('2027-04-08 21:00'))
  const requests: Request[] = []
  ana.on('request', (request) => {
    if (request.method() === 'POST' && request.url().endsWith('/api/bookings')) requests.push(request)
  })
  await typeDetails(ana, someone('Ana'))
  await holdButton(ana).evaluate((button: HTMLButtonElement) => {
    button.click()
    button.click()
  })
  await expect(timer(ana)).toHaveCount(1)
  await expect(timer(ana)).toHaveText(/^1(5:00|4:\d\d)$/)
  expect(await Promise.all(requests.map(async (request) => (await request.response())?.status()))).toEqual([200, 200])
  await expect(hour(await visit(), '9 PM')).toContainText('4 free')
})

test('[FR-6, SC-1] two browsers press "Hold" for the same hour: one gets the countdown, the other sees "Someone was faster" and free times', async ({ visit }) => {
  await setClock('2027-04-09 17:00')
  const seven = '2027-04-09 19:00'
  for (const court of [1, 3, 4, 5]) await hold(await visit(bookAddress(seven, court)))
  const ana = await visit(bookAddress(seven, 2))
  const leo = await visit(bookAddress(seven, 2))
  await typeDetails(ana, someone('Ana'))
  await typeDetails(leo, someone('Leo'))
  await Promise.all([holdButton(ana).click(), holdButton(leo).click()])
  for (const page of [ana, leo]) await expect(timer(page).or(faster(page))).toBeVisible()
  const [first, slower] = (await timer(ana).isVisible()) ? [ana, leo] : [leo, ana]
  await expect(timer(first)).toBeVisible()
  await expect(faster(first)).toHaveCount(0)
  await expect(timer(slower)).toHaveCount(0)
  await expect(faster(slower)).toContainText(
    'Court 2 at 7 PM is taken, and so is every other court. Still free that day: 6 PM, 8 PM, 9 PM, 10 PM.',
  )
  await faster(slower).getByRole('link', { name: 'Other times' }).click()
  await expect(hour(slower, '7 PM')).toContainText('Full')
  await expect(hour(slower, '8 PM')).toContainText('5 free')
})

test('whoever was slower takes another court for the same hour with one press', async ({ visit }) => {
  await setClock('2027-04-09 17:00')
  const nine = '2027-04-09 21:00'
  const leo = await visit(bookAddress(nine, 2))
  await typeDetails(leo, someone('Leo'))
  await hold(await visit(bookAddress(nine, 2)), someone('Ana'))
  await holdButton(leo).click()
  await expect(faster(leo)).toContainText('Court 2 at 9 PM is taken, Court 1 is still free.')
  await faster(leo).getByRole('button', { name: 'Take Court 1' }).click()
  await expect(h1(leo)).toContainText('left to pay for Court 1, tonight, 9 to 10 PM')
})

test('[FR-8] a third unpaid hold with the same email or mobile number is refused and says why; after proof for one it works', async ({ visit }) => {
  await setClock('2027-04-12 17:00')
  const ana = someone('Ana')
  const first = await visit(bookAddress('2027-04-12 19:00', 1))
  await hold(first, ana)
  await hold(await visit(bookAddress('2027-04-12 20:00', 1)), ana)

  const third = await visit(bookAddress('2027-04-12 21:00', 1))
  const press = async () => {
    const answer = third.waitForResponse('**/api/bookings')
    await holdButton(third).click()
    return (await answer).status()
  }
  const why = third.getByRole('alert')
  const sentence = 'You already have 2 unpaid holds. Send proof for one of them, or wait until one runs out.'
  await typeDetails(third, { ...ana, email: ana.email.toUpperCase(), mobile: someone('Ana').mobile })
  expect(await press()).toBe(409)
  await expect(why).toHaveText(sentence)
  await typeDetails(third, { ...ana, email: someone('Ana').email, mobile: ana.mobile.replace(/^(\d{4})(\d{3})/, '$1 $2 ') })
  expect(await press()).toBe(409)
  await expect(why).toHaveText(sentence)
  await expect(hour(await visit(), '9 PM')).toContainText('5 free')

  await sendProof(first)
  expect(await press()).toBe(200)
  await expect(timer(third)).toBeVisible()
})

test('[FR-8] with 8 court hours that wait for a clerk, one more for the same person is refused, and the page says to wait or to ask at the desk', async ({ visit }) => {
  await setClock('2027-04-10 09:00')
  const ana = someone('Ana')
  for (const court of [1, 2]) {
    const page = await visit(bookAddress('2027-04-10 18:00', court, 4))
    await hold(page, ana)
    await sendProof(page)
  }
  const more = await visit(bookAddress('2027-04-10 17:00', 3))
  await typeDetails(more, ana)
  await holdButton(more).click()
  await expect(more.getByRole('alert')).toHaveText(
    'At most 8 of your court hours can wait for payment or for our check at a time. Please wait until we have checked your payment, or ask at the desk.',
  )
  await expect(timer(more)).toHaveCount(0)
  await expect(hour(await visit(), '5 PM')).toContainText('5 free')
})

test('[FR-13] a senior sees ₱400.00 drop to ₱285.71 before paying, an athlete ₱320.00; one discount only, and never without an ID number', async ({ visit }) => {
  await setClock('2027-04-13 17:00')
  const ramon = await visit(bookAddress('2027-04-13 19:00', 3))
  await expect(ramon.getByText('Tonight, ₱400.00')).toBeVisible()
  await typeDetails(ramon, someone('Ramon'))
  await discountBox(ramon).check()
  await expect(ramon.getByText('Tonight, ₱285.71 instead of ₱400.00')).toBeVisible()

  const idNumber = ramon.getByLabel('ID number')
  await holdButton(ramon).click()
  await expect(idNumber).toBeFocused()
  await expect(idNumber).toHaveAccessibleDescription(/^Type the ID number on the card, 3 to 40 letters, digits and dashes\./)
  await expect(timer(ramon)).toHaveCount(0)

  // another card takes the place of the first, it is never added to it
  const card = ramon.getByLabel('Card')
  await expect(card).toHaveCount(1)
  await expect(card).not.toHaveAttribute('multiple')
  for (const [kind, pays] of [['PWD', '285.71'], ['National athlete or coach', '320.00'], ['Medal of Valor', '320.00'], ['Senior citizen', '285.71']]) {
    await card.selectOption(kind)
    await expect(ramon.getByText(`Tonight, ₱${pays} instead of ₱400.00`)).toBeVisible()
  }
  await expect(companyBox(ramon)).toBeDisabled()

  await idNumber.fill('SC-12345')
  await holdButton(ramon).click()
  await expect(timer(ramon)).toBeVisible()
  await expect(ramon.getByText('₱285.71', { exact: true })).toBeVisible()

  const mia = await visit(bookAddress('2027-04-13 19:00', 4))
  await discountBox(mia).check()
  await mia.getByLabel('Card').selectOption('National athlete or coach')
  await mia.getByLabel('ID number').fill('PSC-2027-014')
  await hold(mia, someone('Mia'))
  await expect(mia.getByText('₱320.00', { exact: true })).toBeVisible()
})

test('[FR-14] a company name without a TIN: the TIN field says it is needed; with all three the court is held', async ({ visit }) => {
  await setClock('2027-04-14 17:00')
  const ana = await visit(bookAddress('2027-04-14 19:00', 2))
  await typeDetails(ana, someone('Ana'))
  await companyBox(ana).check()
  await expect(discountBox(ana)).toBeDisabled()
  await ana.getByLabel('Company name').fill('Sample Trading Corp.')
  await ana.getByLabel('Company address').fill('5 Sample Avenue, Pasig City')
  await holdButton(ana).click()
  const tin = ana.getByLabel('TIN')
  await expect(tin).toBeFocused()
  await expect(tin).toHaveAccessibleDescription('The TIN is needed for a company invoice: 9 to 14 digits.')
  await expect(timer(ana)).toHaveCount(0)
  await expect(hour(await visit(), '7 PM')).toContainText('5 free')
  await tin.fill('123-456-789-00000')
  await holdButton(ana).click()
  await expect(timer(ana)).toBeVisible()
})
