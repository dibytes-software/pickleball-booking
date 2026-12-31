import { quote, TODAY, tonight, venue } from './fixtures'
import type { QuoteRequest } from '../src/lib/api'
import { expect, test } from './harness'

test('[FR-47] one tap from the first page: name, address, phone, email, prices, certificate, complaints and privacy', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on(`GET /api/days/${TODAY}`, tonight())
  await page.goto('/')
  await expect(page.locator('[data-slot=venue-photo]')).toBeVisible()
  await page.getByRole('link', { name: 'Prices, rules and privacy' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('About us')
  await expect(page.getByText('Sample Sports Ventures Inc.').first()).toBeVisible()
  await expect(page.getByText('12 Sample Street, Quezon City')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Call the venue, 0917 000 0000' })).toHaveAttribute('href', 'tel:09170000000')
  await expect(page.getByRole('link', { name: 'hello@venue.example' }).first()).toHaveAttribute('href', 'mailto:hello@venue.example')
  await expect(page.getByText('One court, one hour, VAT included.')).toBeVisible()
  await expect(page.locator('.bz-ledger > div')).toHaveText(['Mon to Sun6 AM to 11 PM'])
  const prices = page.getByRole('table', { name: 'Prices' })
  await expect(prices.getByRole('row')).toHaveText([
    'WhenOne hour',
    'Monday to Friday6 AM to 4 PM₱300.00',
    'Monday to Friday4 PM to 11 PM₱400.00',
    'Weekends and holidays6 AM to 11 PM₱450.00',
  ])
  await expect(page.getByRole('img', { name: /^BIR certificate of registration/ })).toBeAttached()
  await expect(page.getByRole('heading', { name: 'How to complain' })).toBeAttached()
  await expect(page.getByText('Tell the counter, call us or write to us. We answer within 7 days.')).toBeAttached()
  await expect(page.getByRole('heading', { name: 'How we use your details' })).toBeAttached()
  await expect(page.getByText('If we corrected your name, the old and the new one stand in it')).toBeAttached()
})

test('days in a row with the same hours are one line, and "See free courts" leads to the first page', async ({ page, api }) => {
  const opening_hours = [2, 3, 4, 5, 6, 7].map((weekday) => ({ weekday, opens: weekday === 7 ? 8 : 6, closes: 23 }))
  api.on('GET /api/venue', venue({ opening_hours })).on(`GET /api/days/${TODAY}`, tonight())
  await page.goto('/about')
  await expect(page.locator('.bz-ledger > div')).toHaveText(['MonClosed', 'Tue to Sat6 AM to 11 PM', 'Sun8 AM to 11 PM'])
  await page.getByRole('link', { name: 'See free courts' }).click()
  await expect(page).toHaveURL('/')
})

test('[FR-4] "How we use your details" leads right to that part', async ({ page, api }) => {
  api
    .on('GET /api/venue', venue())
    .on(`GET /api/days/${TODAY}`, tonight())
    .on('POST /api/quote', (request) => quote(request.postDataJSON() as QuoteRequest))
  await page.context().route('**/api/**', api.handle) // the new tab asks too
  await page.goto('/book?from=2027-03-03T11:00:00Z&hours=1&court=2')
  const name = page.getByRole('textbox', { name: 'Name' })
  await name.fill('Ana Reyes')
  const opened = page.waitForEvent('popup')
  await page.getByRole('link', { name: 'How we use your details' }).click()
  const about = await opened
  const part = about.getByRole('heading', { name: 'How we use your details' })
  await expect(part).toBeInViewport()
  await expect(part).toBeFocused()
  await expect(name).toHaveValue('Ana Reyes') // what was typed is still there
})
