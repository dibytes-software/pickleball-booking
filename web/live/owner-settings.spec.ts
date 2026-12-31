import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { bookAddress, expect, h1, hold, hour, test } from './players'
import { newSystem, sql } from './program'
import { approve, asOwner, atDesk, paysOnline, pressWithCode, signInWithCode } from './staff'

// Monday 12 July to Tuesday 20 July 2027, each test on a new system with the test venue.

/** The lines of the open part of the settings: courts, accounts or staff. */
const line = (page: Page, text: string | RegExp) => page.locator('.parts .lines li').filter({ hasText: text })
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const priceGroup = (page: Page, price: string) => page.getByRole('group', { name: `${price} an hour` })

test('[FR-44] Court 3 has a booking tomorrow: Carla cannot switch it off, and the app shows that booking', async ({ visit }) => {
  await newSystem('2027-07-12 09:00')
  await paysOnline(visit, 'Ana Reyes', '2027-07-13 19:00', { court: 3 })
  const ben = await atDesk(visit)
  await approve(ben, 'Ana Reyes')
  const { page } = await asOwner(visit, '/staff/settings?part=courts')
  await press(page, 'Change Court 3')
  await page.getByLabel('Players can book this court').uncheck()
  await press(page, 'Save court')
  await expect(page.getByRole('alert')).toHaveText('Court 3 has 1 coming booking. Move it first, then switch the court off.')
  await expect(page.getByText(/^Ana Reyes, .*7\sto\s8\sPM$/)).toBeVisible()
  await page.reload()
  await expect(line(page, 'Court 3')).not.toContainText('Switched off')
  await expect(hour(await visit('/?day=2027-07-13'), '8 PM')).toContainText('5 free')

  await press(page, 'Change Court 3')
  await page.getByLabel('Players can book this court').uncheck()
  await press(page, 'Save court')
  await page.getByRole('link', { name: 'Open the booking of Ana Reyes' }).click()
  await press(page, 'Leave') // the box without its tick is not saved
  await expect(h1(page)).toHaveText('Ana Reyes')
  await expect(page.getByRole('main')).toContainText('Court 3')
})

test('[FR-45] Carla sets the prices and marks a holiday: Friday 7 PM costs ₱400.00, Saturday and the marked day ₱450.00; after a price change the booking already held still costs ₱400.00 and the next one ₱500.00', async ({ visit }) => {
  await newSystem('2027-07-14 09:00')
  sql('update price set amount = 100')
  const { page } = await asOwner(visit, '/staff/settings?part=prices')
  for (const [days, price] of [['Weekdays', '400'], ['Weekends', '450']]) {
    await page.getByLabel('Days', { exact: true }).selectOption(days)
    await page.getByLabel('Price', { exact: true }).fill(price)
    await press(page, 'Fill in')
  }
  await press(page, 'Save prices')
  await expect(page.getByText('Saved.')).toBeVisible()
  await page.getByLabel('Day', { exact: true }).fill('2027-07-20') // a Tuesday
  await page.getByLabel('Note').fill('Made-up holiday')
  await press(page, 'Mark this day')
  await expect(page.getByText('Tue 20 Jul is marked.')).toBeVisible()

  const FRIDAY = '2027-07-16'
  for (const [day, price, other] of [[FRIDAY, '₱400', '₱450'], ['2027-07-17', '₱450', '₱400'], ['2027-07-20', '₱450', '₱400'], ['2027-07-21', '₱400', '₱450']]) {
    const player = await visit(`/?day=${day}`)
    await expect(priceGroup(player, price).getByRole('button', { name: /^7 ?PM/ })).toBeVisible()
    await expect(priceGroup(player, other)).toHaveCount(0)
  }

  const leo = await visit(bookAddress(`${FRIDAY} 19:00`, 1))
  await hold(leo)
  await expect(leo.getByRole('main')).toContainText('₱400.00')
  await page.getByLabel('Weekdays from 7 PM, price in pesos').fill('500')
  await press(page, 'Save prices')
  await expect(page.getByText('Saved.')).toBeVisible()
  await expect(priceGroup(await visit(`/?day=${FRIDAY}`), '₱500').getByRole('button', { name: /^7 ?PM/ })).toBeVisible()
  await leo.reload()
  await expect(leo.getByRole('main')).toContainText('₱400.00')
  const next = await visit(bookAddress(`${FRIDAY} 19:00`, 2))
  await hold(next)
  await expect(next.getByRole('main')).toContainText('₱500.00')
  await expect(next.getByRole('main')).not.toContainText('₱400.00')
})

test('[FR-46] in the session of the owner the GCash number cannot be changed without a fresh code', async ({ visit }) => {
  await newSystem('2027-07-15 09:00')
  const carla = await asOwner(visit)
  const { page } = carla
  const old = await carla.code()
  await page.getByRole('button', { name: 'Sign out' }).click()
  await signInWithCode(page, old)
  await expect(page.getByRole('navigation', { name: 'Main' })).toContainText('Carla')

  const player = await visit(bookAddress('2027-07-15 19:00', 1))
  await hold(player)
  const numberIs = async (number: string) => {
    await player.reload()
    await expect(player.getByRole('main')).toContainText(number)
    expect(sql("select account_number from payment_account where method = 'gcash'")).toBe(number)
  }
  await page.goto('/staff/settings?part=accounts')
  await press(page, 'Change GCash 0917 000 0001')
  await page.getByLabel('Account number').fill('0917 999 9999')
  await press(page, 'Save account')
  await expect(page.getByText('This change needs your second step')).toBeVisible()
  await numberIs('0917 000 0001')
  await press(page, 'Save account')
  await expect(page.getByText('Type the 6 digits from your authenticator app, or a backup code.')).toBeVisible()
  await page.getByLabel('Code', { exact: true }).fill(old) // the one of signing in
  await press(page, 'Save account')
  await expect(page.getByText('This code is not right, or it was used already.')).toBeVisible()
  await numberIs('0917 000 0001')

  await page.getByLabel('Code', { exact: true }).fill(await carla.code())
  await press(page, 'Save account')
  await expect(page.getByText('The account is saved.')).toBeVisible()
  await numberIs('0917 999 9999')
})

test('[manage-core-records, screen-settings] Carla adds, changes and switches off a court, an account and a person, and changes opening hours and a price: after a reload each change is there, "/" and "/booking" show it, and the log holds the old and the new value', async ({ visit }) => {
  test.setTimeout(120_000)
  await newSystem('2027-07-12 09:00')
  const carla = await asOwner(visit)
  const { page } = carla
  const open = (part: string) => page.goto(`/staff/settings?part=${part}`)
  const tomorrow = await visit('/?day=2027-07-13')
  const evening = async (free: string) => {
    await tomorrow.reload()
    await expect(hour(tomorrow, '8 PM')).toContainText(free)
  }

  await open('courts')
  await press(page, 'Add a court')
  await page.getByLabel('Name of the court').fill('Court 6')
  await press(page, 'Add court')
  await expect(page.getByText('The court is added.')).toBeVisible()
  await open('courts')
  await expect(line(page, 'Court 6')).toBeVisible()
  await evening('6 free')
  const leo = await visit(bookAddress('2027-07-13 19:00', 6))
  await hold(leo)
  await expect(leo.getByRole('main')).toContainText('Court 6')
  await press(page, 'Change Court 6')
  await page.getByLabel('Name of the court').fill('Center Court')
  await press(page, 'Save court')
  await expect(page.getByText('The court is saved.')).toBeVisible()
  await press(page, 'Change Court 5')
  await page.getByLabel('Players can book this court').uncheck()
  await press(page, 'Save court')
  await expect(line(page, 'Court 5')).toContainText('Switched off')
  await open('courts')
  await expect(line(page, 'Center Court')).toBeVisible()
  await expect(line(page, 'Court 6')).toHaveCount(0)
  await expect(line(page, 'Court 5')).toContainText('Switched off')
  await evening('5 free')
  await expect(tomorrow.getByRole('button', { name: 'Center Court' })).toBeVisible()
  await expect(tomorrow.getByRole('button', { name: 'Court 5' })).toHaveCount(0)
  await leo.reload()
  await expect(leo.getByRole('main')).toContainText('Center Court')

  await open('accounts')
  const ways = leo.getByRole('group', { name: 'Way to pay' })
  await press(page, 'Add an account')
  await page.getByLabel('Kind of account').selectOption('Bank')
  await page.getByLabel('Name of the bank').fill('Other Bank')
  await page.getByLabel('Name on the account').fill('Test Courts Inc.')
  await page.getByLabel('Account number').fill('1111 2222')
  await pressWithCode(carla, 'Add account')
  await expect(page.getByText('The account is added.')).toBeVisible()
  await open('accounts')
  await expect(line(page, 'Other Bank')).toContainText('1111 2222')
  await leo.reload()
  await ways.getByRole('button', { name: 'Other Bank' }).click()
  await expect(leo.getByRole('main')).toContainText('1111 2222')
  await press(page, 'Change Other Bank 1111 2222')
  await page.getByLabel('Account number').fill('3333 4444')
  await pressWithCode(carla, 'Save account')
  await expect(page.getByText('The account is saved.')).toBeVisible()
  await open('accounts')
  await expect(line(page, 'Other Bank')).toContainText('3333 4444')
  await leo.reload()
  await ways.getByRole('button', { name: 'Other Bank' }).click()
  await expect(leo.getByRole('main')).toContainText('3333 4444')
  await press(page, 'Change Other Bank 3333 4444')
  await page.getByLabel('Players can pay to this account').uncheck()
  await pressWithCode(carla, 'Save account')
  await expect(page.getByText('The account is saved.')).toBeVisible()
  await open('accounts')
  await expect(line(page, 'Other Bank')).toContainText('Switched off')
  await leo.reload()
  await expect(ways.getByRole('button')).toHaveText(['GCash', 'Maya', 'Sample Bank'])

  await open('staff')
  await press(page, 'Add a person')
  await page.getByLabel('Name', { exact: true }).fill('Leo')
  await page.getByLabel('Email', { exact: true }).fill('leo@example.com')
  await pressWithCode(carla, 'Send invitation')
  await expect(page.getByText('The invitation is on its way.')).toBeVisible()
  await open('staff')
  await expect(line(page, 'leo@example.com')).toContainText('Leo, clerk')
  await press(page, 'Change Leo')
  await page.getByLabel('Name', { exact: true }).fill('Leo Cruz')
  await pressWithCode(carla, 'Save person')
  await expect(page.getByText('The person is saved.')).toBeVisible()
  await open('staff')
  await expect(line(page, 'leo@example.com')).toContainText('Leo Cruz, clerk')
  await press(page, 'Change Leo Cruz')
  await page.getByLabel('This person can sign in').uncheck()
  await pressWithCode(carla, 'Save person')
  await expect(page.getByText('The person is saved.')).toBeVisible()
  await open('staff')
  await expect(line(page, 'leo@example.com')).toContainText('Switched off')

  await expect(hour(tomorrow, '6 AM')).toBeVisible()
  await open('opening_hours')
  await page.getByLabel('Tuesday opens at').selectOption('8 AM')
  await press(page, 'Save changes')
  await expect(page.getByText('Saved.')).toBeVisible()
  await open('opening_hours')
  await expect(page.getByLabel('Tuesday opens at').locator('option:checked')).toHaveText('8 AM')
  await tomorrow.reload()
  await expect(hour(tomorrow, '8 AM')).toBeVisible()
  await expect(hour(tomorrow, '6 AM')).toHaveCount(0)
  await expect(hour(tomorrow, '7 AM')).toHaveCount(0)

  await open('prices')
  await page.getByLabel('Weekdays from 8 PM, price in pesos').fill('500')
  await press(page, 'Save prices')
  await expect(page.getByText('Saved.')).toBeVisible()
  await open('prices')
  await expect(page.getByLabel('Weekdays from 8 PM, price in pesos')).toHaveValue('500.00')
  await tomorrow.reload()
  await expect(priceGroup(tomorrow, '₱500').getByRole('button', { name: /^8 ?PM/ })).toBeVisible()

  await page.goto('/staff/log?who=Carla')
  for (const entry of [
    'Court added: switched on, name Court 6',
    /Court changed: .*name from Court 6 to Center Court/,
    'Court changed: switched off, Court 5',
    'Account added: ',
    'account number from 1111 2222 to 3333 4444',
    /Account changed: .*Other Bank.*switched off/,
    'Staff added: ',
    'Staff changed: name from Leo to Leo Cruz, person Leo',
    'Staff switched off: person Leo Cruz',
    'Opening hours changed: Tuesday from 6 AM to 11 PM to 8 AM to 11 PM',
    'Price changed: weekday 8 PM from ₱400.00 to ₱500.00',
  ]) {
    await expect(page.getByRole('listitem').filter({ hasText: entry }), String(entry)).toHaveCount(1)
  }
})

test('[screen-settings, venue-photo] a new photo of the courts is saved by itself and says so, and however large it was, "/" shows it with at most 100 KB', async ({ visit }) => {
  await newSystem('2027-07-20 09:00')
  const carla = await asOwner(visit, '/staff/settings?part=venue')
  const { page } = carla
  const player = await visit()
  const photo = player.getByRole('img', { name: 'The courts of Test Courts' })
  const before = await photo.getAttribute('src')

  // as large and as full of detail as a phone makes it: the stand-in photo, side by side
  const wall = await page.context().newPage()
  await wall.setViewportSize({ width: 2400, height: 1600 })
  const tile = readFileSync(new URL('../public/media/venue-photo.webp', import.meta.url), 'base64')
  await wall.setContent(`<body style="background: url(data:image/webp;base64,${tile})">`)
  const large = await wall.screenshot({ type: 'jpeg', quality: 95 })
  await wall.close()
  expect(large.length).toBeGreaterThan(1024 * 1024)

  await page.getByLabel('Choose another photo of the courts').setInputFiles({ name: 'courts.jpg', mimeType: 'image/jpeg', buffer: large })
  await expect(page.getByText('The picture is here. It counts as soon as you save.')).toBeVisible()
  await player.reload()
  await expect(photo).toHaveAttribute('src', before!)
  await pressWithCode(carla, 'Save changes') // the tax details stand on the same part
  await expect(page.getByText('Saved.')).toBeVisible()

  await player.reload()
  await expect(photo).not.toHaveAttribute('src', before!)
  await expect.poll(() => photo.evaluate((image: HTMLImageElement) => image.naturalWidth), 'the new photo decodes').toBeGreaterThan(0)
  const small = await player.request.get((await photo.getAttribute('src'))!)
  expect(small.ok()).toBe(true)
  expect((await small.body()).length).toBeLessThanOrEqual(100 * 1024)
})
