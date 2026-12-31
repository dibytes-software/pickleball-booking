import type { Page } from '@playwright/test'
import { bookAddress, chooseHours, chosenHours, expect, h1, hold, holdButton, hour, sendStraight, someone, test } from './players'
import { momentIn, setClock } from './program'

// 5 and 6 April 2027 belong to this file.

const width = (page: Page, name: string | RegExp) =>
  page.getByRole('img', { name }).evaluate((image: HTMLImageElement) => image.naturalWidth)

test('[FR-1] with 3 of 5 courts taken 7 PM shows "2 free"; with all 5 taken it shows "Full" and cannot be chosen', async ({ visit }) => {
  await setClock('2027-04-06 18:10')
  const taken = async (...courts: number[]) => {
    for (const court of courts) await hold(await visit(bookAddress('2027-04-06 19:00', court)))
  }
  await taken(1, 3, 4)
  const ana = await visit()
  await expect(h1(ana)).toHaveText('Play tonight')
  await expect(ana.getByRole('group', { name: '₱400 an hour' })).toBeVisible()
  await expect(hour(ana, '6 PM')).toContainText('Started')
  await expect(hour(ana, '6 PM')).toBeDisabled()
  await expect(hour(ana, '7 PM')).toContainText('2 free')
  await expect(hour(ana, '8 PM')).toContainText('5 free')
  // the next free hour and a free court are chosen before anything is tapped
  await expect(hour(ana, '7 PM')).toHaveAttribute('aria-pressed', 'true')
  await expect(ana.getByRole('group', { name: 'Court' }).getByRole('button')).toHaveText(['2', '5', 'Any'])
  await expect(ana.getByRole('button', { name: 'Court 2' })).toHaveAttribute('aria-pressed', 'true')
  await expect(ana.getByRole('link', { name: 'Book Court 2' })).toBeVisible()

  await taken(2, 5)
  await ana.reload()
  await expect(hour(ana, '7 PM')).toContainText('Full')
  await expect(hour(ana, '7 PM')).toBeDisabled()
  await hour(ana, '7 PM').click({ force: true })
  await expect(hour(ana, '7 PM')).toHaveAttribute('aria-pressed', 'false')
  await expect(hour(ana, '8 PM')).toHaveAttribute('aria-pressed', 'true')
})

test('[FR-2] day 30, Court 2 and 4 hours in a row lead to the details; day 31, a fifth hour, a gap and an hour past closing do not, and the server refuses them too', async ({ visit }) => {
  await setClock('2027-04-05 09:00') // a Monday
  const ana = await visit()
  await ana.getByRole('button', { name: 'Another day' }).click()
  const days = ana.getByRole('combobox', { name: 'Day' })
  await expect(days.getByRole('option').last()).toHaveText('Wed 5 May')
  await days.selectOption('Wed 5 May')
  await expect(h1(ana)).toHaveText('Play Wed 5 May')

  await chooseHours(ana, '7 PM')
  await hour(ana, '9 PM').click()
  await expect(hour(ana, '9 PM')).toHaveAttribute('aria-pressed', 'true')
  await expect(chosenHours(ana)).toHaveCount(1) // a gap: the choice starts over
  await expect(hour(ana, '10 PM')).toBeVisible()
  await expect(hour(ana, '11 PM')).toHaveCount(0)

  await chooseHours(ana, '6 PM', '7 PM', '8 PM', '9 PM')
  await hour(ana, '10 PM').click()
  await expect(ana.getByText('4 hours is the most for one booking.')).toBeVisible()
  await expect(chosenHours(ana)).toHaveCount(4)
  await expect(hour(ana, '10 PM')).toHaveAttribute('aria-pressed', 'false')

  await ana.getByRole('button', { name: 'Court 2' }).click()
  await ana.getByRole('link', { name: 'Book Court 2' }).click()
  await expect(h1(ana)).toHaveText('Court 2,6 to 10 PM')
  await expect(ana.getByText('Wed 5 May, ₱1,600.00')).toBeVisible()
  await expect(holdButton(ana)).toBeVisible()

  const straight = (...hours: string[]) =>
    sendStraight(ana, { ...someone('Ana'), court_id: 2, hours: hours.map(momentIn), company: null, discount: null })
  const evening = (...hours: number[]) => straight(...hours.map((at) => `2027-05-05 ${at}:00`))
  expect(await straight('2027-05-06 19:00')).toBe('400 hours: You can book up to 30 days ahead')
  expect(await evening(18, 19, 20, 21, 22)).toBe('400 hours: A booking has at most 4 hours')
  expect(await evening(19, 21)).toBe('400 hours: Choose hours in a row')
  expect(await evening(22, 23)).toBe('400 hours: The venue is closed at that time')

  const leo = await visit('/?day=2027-05-05')
  for (const label of ['6 PM', '7 PM', '8 PM', '9 PM', '10 PM']) await expect(hour(leo, label)).toContainText('5 free')
  await leo.goto('/?day=2027-05-06')
  await expect(h1(leo)).toHaveText('Play today')
  // what she chose is fine: day 30 and 4 hours are inside the limits
  await hold(ana, someone('Ana'))
})

test('[FR-47] within 2 taps of the first page: name, address, phone, email, prices, certificate, complaints, privacy and photo', async ({ visit }) => {
  await setClock('2027-04-05 09:00')
  const page = await visit()
  await expect(page.getByRole('img', { name: 'The courts of Test Courts' })).toBeVisible()
  await expect.poll(() => width(page, 'The courts of Test Courts')).toBe(840)

  await page.getByRole('link', { name: 'Prices, rules and privacy' }).click()
  await expect(page.getByRole('heading', { name: 'Test Courts' })).toBeVisible()
  await expect(page.getByText('Test Courts Inc.').first()).toBeVisible()
  await expect(page.getByText('1 Sample Street, Makati City')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Call the venue, 0917 000 0000' })).toHaveAttribute('href', 'tel:09170000000')
  await expect(page.getByRole('link', { name: 'desk@example.com' }).first()).toHaveAttribute('href', 'mailto:desk@example.com')
  await expect(page.getByRole('table').getByRole('row')).toHaveText([
    'WhenOne hour',
    'Monday to Friday6 AM to 4 PM₱300.00',
    'Monday to Friday4 PM to 11 PM₱400.00',
    'Weekends and holidays6 AM to 11 PM₱450.00',
  ])
  await expect(page.getByRole('heading', { name: 'How to complain' })).toBeVisible()
  await expect(page.getByText('Write to desk@example.com or call us.')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'How we use your details' })).toBeVisible()
  await expect(page.getByText('Test Courts Inc. is responsible for your details.')).toBeVisible()

  const certificate = page.getByRole('img', { name: /^BIR certificate of registration of Test Courts/ })
  await certificate.scrollIntoViewIfNeeded()
  await expect.poll(() => width(page, /^BIR certificate/)).toBeGreaterThan(0)
  const large = page.waitForEvent('popup')
  await certificate.click()
  await expect((await large).locator('img')).toBeVisible()
})

test('no page of the player asks for anything that the program refuses, whatever date and time zone the phone has', async ({ visit }) => {
  await setClock('2027-04-06 20:10')
  const details = bookAddress('2027-04-06 21:00')
  const page = await visit(details, { timezoneId: 'Pacific/Honolulu' })
  await hold(page)
  const asked: string[] = []
  page.on('response', (answer) => asked.push(`${answer.status()} ${new URL(answer.url()).pathname}`))
  const addresses = ['/', '/about', details, page.url()]
  for (const wrong of ['2027-03-20 12:00', '2027-06-20 12:00']) {
    await page.clock.setSystemTime(new Date(momentIn(wrong)))
    for (const address of addresses) {
      await page.goto(address, { waitUntil: 'networkidle' })
      await expect(h1(page)).toBeVisible()
    }
  }
  expect(asked).toContain('200 /api/days/2027-04-06')
  expect(asked.filter((answer) => /^[45]/.test(answer))).toEqual([])
})
