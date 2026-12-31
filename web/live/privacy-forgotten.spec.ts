import type { Page } from '@playwright/test'
import { look } from './desk'
import { bookAddress, bookingCode, expect, h1, hold, someone, subjects, test } from './players'
import { allRows, cleanUp, newSystem, setClock, sql } from './program'
import { approve, asOwner, atDesk, openPayment, payment, paysOnline, pressWithCode, receipt, startInvoices } from './staff'

/** Carla asks on "Personal data" what the app keeps about somebody. */
async function find(carla: Page, label: 'Email' | 'Or mobile number', typed: string) {
  await carla.goto('/staff/privacy')
  await carla.getByLabel(label).fill(typed)
  await carla.getByRole('button', { name: 'Find', exact: true }).click()
}
const screenshots = () => sql('select count(*) from screenshot')

test('[FR-60] Ana asks to be forgotten and Carla confirms: email, mobile number and screenshot are gone at once, and the invoice stays', async ({ visit }) => {
  test.slow() // a new system, and Carla with her authenticator app
  await newSystem('2027-08-10 17:00')
  const carla = await asOwner(visit)
  const { page } = carla
  await startInvoices(carla)
  const { page: ana, person } = await paysOnline(visit, 'Ana Ramos', '2027-08-10 19:00', { court: 2 })
  await page.goto('/staff')
  await approve(page, person.name)
  await expect(h1(ana)).toHaveText('Court 2 is yours')
  await expect.poll(() => subjects(person.email)).toHaveLength(2)
  const code = await bookingCode(ana)
  // and a hold for tomorrow, which no invoice belongs to
  await hold(await visit(bookAddress('2027-08-11 19:00', 3)), person)

  const mobile = new RegExp(person.mobile.slice(1).split('').join(' ?')) // however the spaces are set
  expect(allRows()).toContain(person.email)
  expect(allRows()).toMatch(mobile)
  expect(screenshots()).toBe('1')

  await find(page, 'Email', person.email)
  const main = page.getByRole('main')
  for (const goes of ['The email address and mobile number on 2 bookings, and the private links', '1 payment screenshot', 'The address and text of 2 emails']) {
    await expect(main.getByText(goes, { exact: true })).toBeVisible()
  }
  await page.getByLabel('Yes, this is the person who asked').check()
  await pressWithCode(carla, 'Delete personal data')
  await expect(page.getByRole('heading', { name: 'The data is deleted' })).toBeVisible()
  await expect(main).toContainText('Cleared: the contact on 2 bookings, 1 payment screenshot and 2 emails.')
  await expect(main).toContainText('The name on 1 paid booking, with invoices and receipts, until 31 December 2037. The tax rules ask for it.')

  // at once, and nowhere in the database any more
  expect(allRows()).not.toContain(person.email)
  expect(allRows()).not.toMatch(mobile)
  expect(screenshots()).toBe('0')
  for (const [label, typed] of [['Email', person.email], ['Or mobile number', person.mobile]] as const) {
    await find(page, label, typed)
    await expect(page.getByRole('heading', { name: 'Nothing found' })).toBeVisible()
  }
  await ana.reload()
  await expect(h1(ana)).toHaveText('We cannot find this booking')

  // what stays: her name with the invoice, and no name where there is none
  await page.goto(`/staff/bookings/${code}`)
  await expect(page.getByRole('heading', { name: 'Ana Ramos' })).toBeVisible()
  for (const words of ['No email address', 'No mobile number']) await expect(main.getByText(words, { exact: true })).toBeVisible()
  await expect(page.getByRole('link', { name: /^Invoice 1\b/ })).toBeVisible()
  await page.goto('/staff/bookings?day=2027-08-11')
  await expect(page.getByRole('list', { name: 'Bookings' })).toContainText('Name deleted')
  await expect(page.getByRole('list', { name: 'Bookings' })).not.toContainText('Ana')
})

test("[FR-61] the clean-up of the night: a hold that ran out 31 days ago and a screenshot from 6 months and 1 day ago are gone, and the picture's fingerprint still finds the same picture", async ({ visit }) => {
  test.slow() // four nights
  await newSystem('2027-03-01 19:00')
  await hold(await visit(bookAddress('2027-03-01 21:00', 2)), { ...someone('Leo'), name: 'Leo Vega' })
  const holds = async () => {
    const ben = await atDesk(visit)
    await look(ben, 'Leo Vega')
    return ben.getByRole('main')
  }
  await cleanUp('2027-03-31') // 30 days
  await expect(await holds()).toContainText('Hold ran out')
  await cleanUp('2027-04-01') // 31 days
  await expect(await holds()).toContainText('Nothing found for Leo Vega')

  await setClock('2027-08-31 17:00')
  let { page: carla } = await asOwner(visit)
  const picture = await receipt(carla, '7001 442 118361')
  const { page: ana, person } = await paysOnline(visit, 'Ana Vega', '2027-08-31 19:00', { court: 2, picture })
  await carla.goto('/staff')
  await approve(carla, person.name)
  await expect(h1(ana)).toHaveText('Court 2 is yours')

  await cleanUp('2028-02-29') // 6 months
  carla = (await asOwner(visit)).page
  await find(carla, 'Email', person.email)
  await expect(carla.getByText('1 payment screenshot', { exact: true })).toBeVisible()
  expect(screenshots()).toBe('1')
  await cleanUp('2028-03-01') // and 1 day
  carla = (await asOwner(visit)).page
  await find(carla, 'Email', person.email)
  await expect(carla.getByRole('heading', { name: 'Nothing found' })).toBeVisible()
  expect(screenshots()).toBe('0')

  // somebody sends that very picture again
  await setClock('2028-03-01 17:00')
  carla = (await asOwner(visit)).page
  await paysOnline(visit, 'Mia Vega', '2028-03-01 19:00', { court: 2, picture })
  await carla.goto('/staff')
  await openPayment(carla, 'Mia Vega')
  await expect(payment(carla)).toContainText('This picture was used on 31 Aug.')
})
