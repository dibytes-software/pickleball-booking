import type { Bir, BirRequest, PersonFound } from '../src/lib/api'
import { problem, venue } from './fixtures'
import { type Api, expect, refuse, test } from './harness'
import { carla, line, settings } from './owner.fixtures'

const owner = (api: Api) => api.on('GET /api/venue', venue()).on('GET /api/staff/me', carla()).on('GET /api/staff/settings', settings())
const papers = { certificate_number: 'AC-000123', certificate_date: '2027-02-15', permit_number: 'PTU-456', permit_date: '2027-02-26', range_from: 1, range_to: 999_999 }
const numbers: Bir = { ...papers, last_invoice: 0, last_credit_memo: 0, invoices_since: null }

test('numbers from the BIR are saved one by one, and an empty field is sent as none', async ({ page, api }) => {
  const none = { ...numbers, certificate_number: null, certificate_date: null, permit_number: null, permit_date: null }
  owner(api).on('GET /api/staff/bir', none).on('PUT /api/staff/bir', { ...none, certificate_number: 'AC-000123', certificate_date: '2027-02-15' })
  await page.goto('/staff/bir')
  await expect(page.getByRole('button', { name: 'Start emailed invoices' })).toHaveCount(0)
  await page.getByLabel('Certificate number').fill(' AC-000123 ')
  await page.getByLabel('Certificate date').fill('2027-02-15')
  await page.getByRole('button', { name: 'Save numbers' }).click()
  await expect(page.getByText('Saved.')).toBeVisible()
  await expect(page.getByText('AC-000123, Mon 15 Feb 2027')).toBeVisible()
  const sent: BirRequest = { certificate_number: 'AC-000123', certificate_date: '2027-02-15', permit_number: null, permit_date: null, range_from: 1, range_to: 999_999, confirm: false }
  expect(api.called('PUT /api/staff/bir')[0].postDataJSON()).toEqual(sent)
})

test('emailed invoices start only after a clear yes and the second step', async ({ page, api }) => {
  owner(api).on('GET /api/staff/bir', numbers).on('PUT /api/staff/bir', refuse(403, problem('code_needed', 'Please type the code from your authenticator app.')))
  await page.goto('/staff/bir')
  const start = page.getByRole('button', { name: 'Start emailed invoices' })
  await start.click()
  await expect(page.getByText('Tick the box when the numbers above are right.')).toBeVisible()
  expect(api.called('PUT /api/staff/bir')).toHaveLength(0)
  await page.getByLabel(/^Yes, the BIR has approved/).check()
  await start.click()
  await expect(page.getByLabel('Code')).toBeFocused()
  api.on('PUT /api/staff/bir', { ...numbers, invoices_since: '2027-03-03T09:15:00Z' })
  await page.keyboard.type('123456')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: 'Emailed invoices are on' })).toBeVisible()
  await expect(start).toHaveCount(0)
  const last = api.called('PUT /api/staff/bir')[1]
  expect(last.postDataJSON()).toEqual({ ...papers, confirm: true })
  expect(last.headers()['second-step']).toBe('123456')
})

test('the filter of the log stands in the address, and older pages keep it', async ({ page, api }) => {
  const entry = { id: 7, at: '2027-03-03T09:12:00Z', who: 'Ben', action: 'payment.approved', sentence: 'Payment approved', code: 'KT7-42Q', old_value: null, new_value: null, reason: null }
  owner(api).on('GET /api/staff/log', { rows: [entry], next: '7' })
  await page.goto('/staff/log')
  await expect(page.getByRole('navigation', { name: 'Main' }).locator('[aria-current]')).toHaveText(['Settings'])
  await expect(page.getByRole('link', { name: 'All settings' })).toHaveAttribute('href', '/staff/settings')
  await page.getByLabel('Who').selectOption('Ben')
  await page.getByLabel('Kind').selectOption('Payments')
  await page.getByLabel('From').fill('2027-03-03')
  await page.getByLabel('To', { exact: true }).fill('2027-03-01')
  await page.getByRole('button', { name: 'Filter' }).click()
  await expect(page.getByText('The last day comes before the first one.')).toBeVisible()
  await expect(page).toHaveURL('/staff/log')
  await page.getByLabel('To', { exact: true }).fill('')
  await page.getByRole('button', { name: 'Filter' }).click()
  await expect(page).toHaveURL('/staff/log?from=2027-03-03&who=Ben&action=payment')
  await page.getByRole('link', { name: 'Older' }).click()
  await expect(page).toHaveURL('/staff/log?from=2027-03-03&who=Ben&action=payment&after=7')
  await expect(page.getByLabel('Who')).toHaveValue('Ben')
  await expect.poll(() => new URL(api.called('GET /api/staff/log').at(-1)!.url()).search).toBe('?from=2027-03-03&who=Ben&action=payment&after=7')
  await page.getByRole('link', { name: 'Newest' }).click()
  await expect(page).toHaveURL('/staff/log?from=2027-03-03&who=Ben&action=payment')
  await page.getByRole('link', { name: 'Show everything' }).click()
  await expect(page).toHaveURL('/staff/log')
  await expect(page.getByLabel('Kind')).toHaveValue('')
})

test('a person is found, deleted after a yes, and never stands in the address', async ({ page, api }) => {
  const found: PersonFound = { bookings: [line('Ana Reyes', '2027-02-10', 8)], pictures: 1, emails: 3, stays: ['The name on 1 booking.'] }
  owner(api).on('POST /api/staff/privacy/find', found).on('POST /api/staff/privacy/delete', { cleared: { bookings: 1, pictures: 1, emails: 3 }, stays: found.stays })
  await page.goto('/staff/privacy')
  await page.getByLabel('Email', { exact: true }).fill('ana')
  await page.getByRole('button', { name: 'Find' }).click()
  await expect(page.getByText('This address is not complete.')).toBeVisible()
  await page.getByLabel('Email', { exact: true }).fill('')
  await page.getByLabel('Or mobile number').fill('0917 000 0001')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: 'What the app keeps' })).toBeFocused()
  expect(api.called('POST /api/staff/privacy/find')[0].postDataJSON()).toEqual({ mobile: '09170000001' })
  await page.getByRole('button', { name: 'Delete personal data' }).click()
  await expect(page.getByText('Tick the box when this is the right person.')).toBeVisible()
  expect(api.called('POST /api/staff/privacy/delete')).toHaveLength(0)
  await page.getByLabel(/^Yes, this is the person/).check()
  await page.getByRole('button', { name: 'Delete personal data' }).click()
  await expect(page.getByRole('heading', { name: 'The data is deleted' })).toBeFocused()
  expect(api.called('POST /api/staff/privacy/delete')[0].postDataJSON()).toEqual({ mobile: '09170000001' })
  await expect(page).toHaveURL('/staff/privacy')
})

// The download itself is in web/live/privacy-leaving.spec.ts: the stand-in for the server does not see it.
test('everything in one file asks for a code first', async ({ page, api }) => {
  const ask = 'POST /api/staff/downloads/everything'
  owner(api).on(ask, refuse(403, problem('code_needed', 'Please type the code from your authenticator app.')))
  await page.goto('/staff/privacy')
  await page.getByRole('button', { name: 'Download everything' }).click()
  await expect(page.getByLabel('Code')).toBeFocused()
  api.on(ask, {})
  await page.keyboard.type('123456')
  await page.keyboard.press('Enter')
  await expect(page.getByText('The download begins in a few minutes.')).toBeVisible()
  expect(api.called(ask)[1].headers()['second-step']).toBe('123456')
  await expect(page).toHaveURL('/staff/privacy')
})
