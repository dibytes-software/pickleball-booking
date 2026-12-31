import { readFile } from 'node:fs/promises'
import type { MoneyDay } from '../src/lib/api'
import { me, problem, venue } from './fixtures'
import { type Api, expect, refuse, test } from './harness'
import { carla, line } from './owner.fixtures'

const day = (date: string): MoneyDay => ({ day: date, methods: [{ method: 'cash', came_in: '100.00', went_out: '400.00' }], came_in: '100.00', went_out: '400.00', net: '-300.00' })
const clerk = (api: Api) =>
  api
    .on('GET /api/venue', venue())
    .on('GET /api/staff/me', me())
    .on('GET /api/staff/money/2027-03-03', day('2027-03-03'))
    .on('GET /api/staff/money/2027-03-02', day('2027-03-02'))
    .on('GET /api/staff/paper-missing', {
      rows: [line('Ana Reyes', '2027-03-03', 7), line('Leo Cruz', '2027-03-03', 8, { code: 'LC8-2PX' }), line('Mia Santos', '2027-03-03', 9, { code: 'MS4-7KD' })],
      next: null,
    })

test('missing paper numbers are typed one after the other with the keyboard', async ({ page, api }) => {
  clerk(api)
    .on('POST /api/staff/bookings/KT7-42Q/paper-number', {})
    .on('POST /api/staff/bookings/LC8-2PX/paper-number', () => refuse(409, problem('number_used', 'Paper invoice 000124 already belongs to another booking.')))
    .on('POST /api/staff/bookings/MS4-7KD/paper-number', {})
  await page.goto('/staff/money')
  await page.getByLabel('Date on the paper invoices').fill('2027-03-02')
  await page.getByLabel(/^Paper number for Ana Reyes/).focus()
  await page.keyboard.type('000124')
  await page.keyboard.press('Enter')
  const leo = page.getByLabel(/^Paper number for Leo Cruz/)
  await expect(leo).toBeFocused()
  await expect(page.getByLabel(/^Paper number for Ana Reyes/)).toHaveCount(0)
  await page.keyboard.type('000124')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Paper invoice 000124 already belongs to another booking.')).toBeVisible()
  await expect(leo).toBeFocused()
  await expect(leo).toHaveValue('000124')
  api.on('POST /api/staff/bookings/LC8-2PX/paper-number', {}).on('GET /api/staff/paper-missing', { rows: [], next: null })
  await leo.fill('000125')
  await page.keyboard.press('Enter')
  await expect(page.getByLabel(/^Paper number for Mia Santos/)).toBeFocused()
  await page.keyboard.type('000126')
  await page.keyboard.press('Enter')
  await expect(page.getByText('None. Every paid booking has its invoice number.')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Missing paper numbers' })).toBeFocused()
  expect(api.called('POST /api/staff/bookings/KT7-42Q/paper-number')[0].postDataJSON()).toEqual({ number: '000124', date: '2027-03-02' })
})

test('the day stands in the address, and moving ends at today', async ({ page, api }) => {
  clerk(api)
  await page.goto('/staff/money?day=2030-01-01')
  await expect(page.getByRole('heading', { level: 2 }).first()).toHaveText('Wed 3 Mar, today')
  await expect(page.getByRole('button', { name: 'Day after' })).toBeDisabled()
  await expect(page.getByRole('row', { name: 'Cash ₱100.00 ₱400.00 -₱300.00' })).toBeVisible()
  await page.getByRole('button', { name: 'Day before' }).click()
  await expect(page).toHaveURL('/staff/money?day=2027-03-02')
  await expect(page.getByRole('heading', { level: 2 }).first()).toHaveText('Tue 2 Mar')
  await page.getByRole('button', { name: 'Day after' }).click()
  await expect(page).toHaveURL('/staff/money?day=2027-03-03')
})

test('a clerk gets no goals and no lists, and the page does not ask for them', async ({ page, api }) => {
  clerk(api)
  await page.goto('/staff/money')
  await expect(page.getByLabel(/^Paper number for Ana Reyes/)).toBeVisible()
  await expect(page.getByText('Four goals')).toHaveCount(0)
  expect(api.called('GET /api/staff/success')).toHaveLength(0)
})

test('a list for the bookkeeper is asked for with its days and named after them', async ({ page, api }) => {
  clerk(api).on('GET /api/staff/me', carla()).on('GET /api/staff/success', { from: '2027-03-01', to: '2027-03-03', numbers: [] }).on('GET /api/staff/downloads/discounts.csv', { made: 'up' })
  await page.goto('/staff/money')
  await page.getByLabel('From', { exact: true }).fill('2027-02-01')
  await page.getByLabel('To', { exact: true }).fill('2027-01-31')
  await expect(page.getByText('The last day comes before the first one.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Download Discount sales' })).toBeDisabled()
  await page.getByLabel('To', { exact: true }).fill('2027-02-28')
  const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Download Discount sales' }).click()])
  expect(download.suggestedFilename()).toBe('discounts-2027-02-01-to-2027-02-28.csv')
  expect(await readFile(await download.path(), 'utf8')).toBe('{"made":"up"}')
  expect(new URL(api.called('GET /api/staff/downloads/discounts.csv')[0].url()).search).toBe('?from=2027-02-01&to=2027-02-28')
})

test('the sales list to print is a PDF of the days that are chosen for the files', async ({ page, api }) => {
  clerk(api).on('GET /api/staff/me', carla()).on('GET /api/staff/success', { from: '2027-03-01', to: '2027-03-03', numbers: [] }).on('GET /api/staff/downloads/sales.pdf', { made: 'up' })
  await page.goto('/staff/money')
  await page.getByLabel('From', { exact: true }).fill('2027-02-01')
  await page.getByLabel('To', { exact: true }).fill('2027-02-28')
  const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Download Printable sales list' }).click()])
  expect(download.suggestedFilename()).toBe('sales-2027-02-01-to-2027-02-28.pdf')
  expect(new URL(api.called('GET /api/staff/downloads/sales.pdf')[0].url()).search).toBe('?from=2027-02-01&to=2027-02-28')
})
