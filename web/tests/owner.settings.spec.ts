import type { Page } from '@playwright/test'
import type { PricesRequest, Settings, VenueDetails } from '../src/lib/api'
import { problem, TODAY, tonight, venue } from './fixtures'
import { type Api, expect, refuse, test } from './harness'
import { carla, firstDay, settings } from './owner.fixtures'

const owner = (api: Api, answer: Settings = settings()) =>
  api.on('GET /api/venue', venue()).on('GET /api/staff/me', carla()).on('GET /api/staff/settings', answer)
const press = (page: Page, name: string | RegExp) => page.getByRole('button', { name, exact: typeof name === 'string' }).click()
const heading = (page: Page) => page.getByRole('heading', { level: 2 }).filter({ visible: true }).first()

test('[screen-setup] one step at a time: a step that is saved leads to the next, going back loses nothing', async ({ page, api }) => {
  owner(api, firstDay('nothing')).on('PUT /api/staff/settings/venue', firstDay('venue'))
  await page.goto('/staff/setup')
  await expect(heading(page)).toHaveText('Venue and tax')
  await expect(page.getByRole('link', { name: '1. Venue and tax Missing' })).toHaveAttribute('aria-current', 'step')
  const venueDetails = settings().venue!
  await page.getByLabel('Name of the venue').fill(venueDetails.trade_name)
  await page.getByRole('link', { name: '3. Courts Missing' }).click()
  await expect(heading(page)).toHaveText('Courts')
  await expect(heading(page)).toBeFocused()
  await page.getByLabel('Name of the court').fill('Court 1')
  await page.getByRole('link', { name: '1. Venue and tax Missing' }).click()
  await expect(page.getByLabel('Name of the venue')).toHaveValue(venueDetails.trade_name)
  await page.getByLabel('Address', { exact: true }).fill(venueDetails.public_address)
  await page.getByLabel('Phone').fill(venueDetails.phone)
  await page.getByLabel('Email').fill(venueDetails.email)
  await page.getByLabel('How to complain').fill(venueDetails.how_to_complain)
  await page.getByLabel('Registered name').fill(venueDetails.registered_name)
  await page.getByLabel('Registered address').fill(venueDetails.registered_address)
  await page.getByLabel('TIN, first 9 digits').fill('000-000-000')
  await page.getByLabel('Branch code').fill(venueDetails.branch_code)
  await press(page, 'Continue')
  await expect(heading(page)).toHaveText('BIR certificate')
  await expect(page.getByRole('link', { name: '1. Venue and tax Done' })).toBeVisible()
  expect(api.called('PUT /api/staff/settings/venue')[0].postDataJSON()).toEqual({ ...venueDetails, certificate_picture_id: null } satisfies VenueDetails)
  await page.getByRole('link', { name: '3. Courts Missing' }).click()
  await expect(page.getByLabel('Name of the court')).toHaveValue('Court 1')
})

test('[screen-setup] it goes on at the first step that is missing and ends with booking open', async ({ page, api }) => {
  owner(api, firstDay('accounts'))
    .on('POST /api/staff/settings/staff', firstDay('staff'))
    .on('POST /api/staff/setup/finish', settings())
  await page.goto('/staff/setup')
  await expect(heading(page)).toHaveText('Staff')
  await press(page, 'Add a person')
  const typed = page.getByRole('textbox') // the fields of the other steps are hidden
  await expect(typed.and(page.getByLabel('Name', { exact: true }))).toBeFocused()
  await typed.and(page.getByLabel('Name', { exact: true })).fill('Ben')
  await typed.and(page.getByLabel('Email', { exact: true })).fill('ben@example.com')
  await press(page, 'Send invitation')
  await expect(page.getByText('The invitation is on its way.')).toBeVisible()
  await press(page, 'Continue')
  await expect(heading(page)).toHaveText('Open booking')
  await press(page, 'Open booking')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Booking is open')
  await expect(page.getByRole('heading', { level: 1 })).toBeFocused()
  expect(api.called('POST /api/staff/settings/staff')[0].postDataJSON()).toEqual({ name: 'Ben', email: 'ben@example.com', role: 'clerk', active: true })
  // the styles of the staff pages are here now, and leave the foot of the first page where it is
  api.on(`GET /api/days/${TODAY}`, tonight())
  await page.getByRole('link', { name: 'See what players see' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Play tonight')
  await expect(page.getByRole('contentinfo')).toHaveCSS('position', 'static')
})

test('[screen-settings] leaving with unsaved changes asks first, and "Stay here" keeps the entry', async ({ page, api }) => {
  owner(api).on('PUT /api/staff/settings/venue', settings())
  await page.goto('/staff/settings?part=venue')
  await page.getByLabel('Phone').fill('0917 000 0001')
  await page.getByRole('link', { name: 'All settings' }).click() // a phone shows the list or the part
  await expect(page.getByRole('dialog', { name: 'Leave without saving?' })).toBeVisible()
  await press(page, 'Stay here')
  await expect(page.getByLabel('Phone')).toHaveValue('0917 000 0001')
  await press(page, 'Save changes')
  await expect(page.getByText('Saved.')).toBeVisible()
  await page.getByRole('link', { name: 'All settings' }).click()
  await page.getByRole('link', { name: 'Courts' }).click()
  await expect(heading(page)).toHaveText('Courts')
})

test('[screen-settings] a change that needs the second step asks for the code in place and keeps the entry', async ({ page, api }) => {
  owner(api).on('PUT /api/staff/settings/accounts/1', (request) => {
    const code = request.headers()['second-step']
    if (code === '654321') return settings()
    return refuse(403, problem('code_needed', code ? 'This code is not right.' : 'Please type the code from your authenticator app.'))
  })
  await page.goto('/staff/settings?part=accounts')
  await press(page, /^Change GCash/)
  await page.getByLabel('Account number').fill('0917 000 0002')
  await press(page, 'Save account')
  const code = page.getByLabel('Code')
  await expect(code).toBeFocused()
  await code.fill('123 456')
  await page.keyboard.press('Enter')
  await expect(page.getByText('This code is not right.')).toBeVisible()
  await expect(page.getByLabel('Account number')).toHaveValue('0917 000 0002')
  await code.fill('654 321')
  await page.keyboard.press('Enter')
  await expect(page.getByText('The account is saved.')).toBeVisible()
  await expect(page.getByRole('button', { name: /^Change GCash/ })).toBeFocused()
  const sent = api.called('PUT /api/staff/settings/accounts/1')
  expect(sent.map((request) => request.headers()['second-step'])).toEqual([undefined, '123456', '654321'])
  expect(sent[2].postDataJSON()).toEqual({ method: 'gcash', bank_name: null, account_name: 'Sample Venue', account_number: '0917 000 0002', qr_picture_id: 'q1', active: true })
})

test('[screen-settings] prices are typed by hour, for weekdays and weekends, or filled in for several hours', async ({ page, api }) => {
  owner(api).on('PUT /api/staff/settings/prices', settings())
  await page.goto('/staff/settings?part=prices')
  await page.getByLabel('Weekends from 7 PM, price in pesos').fill('₱1,250')
  const fill = page.getByRole('group', { name: 'Fill in several hours at once' })
  await fill.getByLabel('From').selectOption('9 PM')
  await fill.getByLabel('Price').fill('350.5')
  await page.keyboard.press('Enter')
  await expect(page.getByText('2 prices are filled in.')).toBeVisible()
  expect(api.called('PUT /api/staff/settings/prices')).toHaveLength(0)
  await press(page, 'Save prices')
  await expect(page.getByText('Saved.')).toBeVisible()
  const { weekday, weekend }: PricesRequest = api.called('PUT /api/staff/settings/prices')[0].postDataJSON()
  expect([weekday[5], weekday[6], weekday[20], weekday[21], weekday[22], weekday[23]]).toEqual([null, '300.00', '400.00', '350.50', '350.50', null])
  expect([weekend[18], weekend[19]]).toEqual(['450.00', '1250.00'])
})

test('[screen-settings] a new picture is saved with the form, not before', async ({ page, api }) => {
  owner(api).on('POST /api/staff/settings/pictures', { id: 'c2', width: 1, height: 1 }).on('PUT /api/staff/settings/venue', settings())
  await page.goto('/staff/settings?part=certificate')
  await page.locator('input[type=file]').setInputFiles({ name: 'certificate.png', mimeType: 'image/png', buffer: Buffer.from('made-up picture') })
  await expect(page.getByText('It counts as soon as you save.')).toBeVisible()
  expect(api.called('POST /api/staff/settings/pictures')[0].postData()).toContain('certificate')
  expect(api.called('PUT /api/staff/settings/venue')).toHaveLength(0)
  await press(page, 'Save changes')
  await expect(page.getByText('Saved.')).toBeVisible()
  expect(api.called('PUT /api/staff/settings/venue')[0].postDataJSON()).toEqual({ ...settings().venue, certificate_picture_id: 'c2' })
})

test('[screen-settings] marked days are added and taken away in one press each', async ({ page, api }) => {
  const labor = { day: '2027-05-01', note: 'Labor Day' }
  const before = settings().marked_dates
  owner(api).on('PUT /api/staff/settings/marked-dates', (request) => settings({ marked_dates: request.postDataJSON().dates }))
  await page.goto('/staff/settings?part=prices')
  await page.getByLabel('Day', { exact: true }).fill(labor.day)
  await page.getByLabel('Note').fill(labor.note)
  await page.keyboard.press('Enter')
  await expect(page.getByText('Sat 1 May is marked.')).toBeVisible()
  await press(page, 'Take away Thu 25 Mar')
  await expect(page.getByText('Thu 25 Mar is no longer marked.')).toBeVisible()
  const sent = api.called('PUT /api/staff/settings/marked-dates').map((request) => request.postDataJSON().dates)
  expect(sent).toEqual([[...before, labor], [...before.slice(1), labor]])
})
