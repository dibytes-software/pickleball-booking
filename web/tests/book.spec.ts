import type { Page, Request } from '@playwright/test'
import type { HoldRequest, QuoteRequest } from '../src/lib/api'
import { held, holdAnswer, problem, quote, SECRET, TODAY, tonight, venue, without } from './fixtures'
import { expect, noConnection, refuse, test, type Api } from './harness'

const tonightAt7 = '/book?from=2027-03-03T11:00:00Z&hours=1&court=2'
const HOLD = 'POST /api/bookings'
const ready = (api: Api) =>
  api
    .on('GET /api/venue', venue())
    .on(`GET /api/days/${TODAY}`, tonight())
    .on('GET /api/days/2027-03-04', tonight())
    .on('GET /api/booking', held())
    .on('POST /api/quote', (request) => quote(request.postDataJSON() as QuoteRequest))
    .on(HOLD, holdAnswer())

const button = (page: Page) => page.getByRole('button', { name: 'Hold my court for 15 minutes' })
async function fill(page: Page) {
  await page.getByLabel('Name', { exact: true }).fill('Ana Reyes')
  await page.getByLabel('Email').fill('ana@example.com')
  await page.getByLabel('Mobile number').fill('0917 000 0001')
}
const keyOf = (request: Request) => request.headers()['idempotency-key']
const sent = (request: Request) => request.postDataJSON() as HoldRequest

test('[screen-details] [FR-4] labels stay, phones show the right keyboard, and a wrong entry is explained where it stands', async ({ page, api }) => {
  ready(api)
  await page.goto(tonightAt7)
  const email = page.getByLabel('Email')
  await expect(page.getByLabel('Name', { exact: true })).toHaveAttribute('autocomplete', 'name')
  await expect(email).toHaveAttribute('type', 'email')
  await expect(email).toHaveAttribute('autocomplete', 'email')
  await expect(page.getByLabel('Mobile number')).toHaveAttribute('type', 'tel')
  await expect(page.getByLabel('Mobile number')).toHaveAttribute('autocomplete', 'tel')
  await fill(page)
  await email.fill('ana@')
  await button(page).click()
  await expect(email).toBeFocused()
  await expect(email).toHaveAttribute('aria-invalid', 'true')
  await expect(email).toHaveAccessibleDescription(/^This address is not complete\./)
  for (const label of ['Name', 'Email', 'Mobile number']) await expect(page.getByText(label, { exact: true })).toBeVisible()
  await expect(email).toHaveValue('ana@')
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Ana Reyes')
  await expect(page.getByText(/Email and mobile number are deleted 6 months after you play/)).toBeVisible()
  expect(api.called(HOLD)).toEqual([])
})

test('[screen-details] the fields of a card and of a company keep their labels too, with the right keyboard', async ({ page, api }) => {
  ready(api)
  await page.goto(tonightAt7)
  const keeps = async (label: string, typed: string, autocomplete: string) => {
    const field = page.getByLabel(label, { exact: true })
    await expect(field).toHaveAttribute('autocomplete', autocomplete)
    await field.fill(typed)
    await expect(page.getByText(label, { exact: true })).toBeVisible()
  }
  const card = page.getByLabel('Senior, PWD or athlete ID, 20% off')
  await card.check()
  await keeps('ID number', 'SC-12345', 'off')
  await expect(page.getByLabel('ID number')).toHaveAttribute('autocapitalize', 'characters')
  await card.uncheck()
  await page.getByLabel("Invoice in a company's name").check()
  await keeps('Company name', 'Sample Trading Corp.', 'organization')
  await keeps('Company address', '5 Sample Avenue, Pasig', 'street-address')
  await keeps('TIN', '123-456-789-000', 'off')
  await expect(page.getByLabel('TIN')).toHaveAttribute('inputmode', 'numeric')
})

test('[screen-details] what the server finds wrong stands under the field too', async ({ page, api }) => {
  ready(api).on(HOLD, () => refuse(400, problem('check_fields', 'Check the marked fields.', { fields: { mobile: 'This number is not in use.' } })))
  await page.goto(tonightAt7)
  await fill(page)
  await button(page).click()
  await expect(page.getByLabel('Mobile number')).toHaveAccessibleDescription('This number is not in use.')
  await expect(page.getByLabel('Mobile number')).toBeFocused()
})

test('[FR-3] the total of 3 to 5 PM stands at the top, the refund rule right above the button', async ({ page, api }) => {
  ready(api)
  await page.goto('/book?from=2027-03-04T07:00:00Z&hours=2&court=2')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Court 2,3 to 5 PM')
  await expect(page.getByText('Tomorrow, ₱700.00')).toBeVisible()
  const rule = page.getByText('No refund or change if you cannot come. If we close the court, pick a new time or get your money back.')
  await expect(rule).toBeVisible()
  expect(await rule.evaluate((text) => text.nextElementSibling?.textContent)).toBe('Hold my court for 15 minutes')
})

test('[FR-13] a senior pays ₱285.71 and an athlete ₱320.00, with the ID number', async ({ page, api }) => {
  ready(api)
  await page.goto(tonightAt7)
  await fill(page)
  await page.getByLabel('Senior, PWD or athlete ID, 20% off').check()
  await expect(page.getByText('Tonight, ₱285.71 instead of ₱400.00')).toBeVisible()
  await expect(page.locator('.bz-ledger')).toHaveText(/Price before VAT₱357\.1420% off₱71\.43VATnoneYou pay₱285\.71/)
  await page.getByLabel('Card').selectOption('National athlete or coach')
  await expect(page.locator('.bz-ledger')).toHaveText(/VAT₱34\.29You pay₱320\.00/)
  await button(page).click()
  await expect(page.getByLabel('ID number')).toBeFocused()
  expect(api.called(HOLD)).toEqual([])
  await page.getByLabel('ID number').fill('PSC-2027-014')
  await button(page).click()
  await expect(page).toHaveURL(`/booking#${SECRET}`)
  expect(sent(api.called(HOLD)[0])).toMatchObject({ discount: { kind: 'athlete', id_number: 'PSC-2027-014' }, company: null })
})

test('[FR-14] a company needs its TIN, and has no discount beside it', async ({ page, api }) => {
  ready(api)
  await page.goto(tonightAt7)
  await fill(page)
  await page.getByLabel("Invoice in a company's name").check()
  await expect(page.getByLabel('Senior, PWD or athlete ID, 20% off')).toBeDisabled()
  await expect(page.getByText("A booking has a discount or a company's name, not both.")).toBeVisible()
  await page.getByLabel('Company name').fill('Sample Trading Corp.')
  await page.getByLabel('Company address').fill('5 Sample Avenue, Pasig')
  await button(page).click()
  await expect(page.getByLabel('TIN')).toBeFocused()
  await expect(page.getByLabel('TIN')).toHaveAccessibleDescription(/^The TIN is needed/)
  await page.getByLabel('TIN').fill('123-456-789-000')
  await button(page).click()
  await expect(page).toHaveURL(`/booking#${SECRET}`)
  expect(sent(api.called(HOLD)[0])).toMatchObject({
    discount: null,
    company: { name: 'Sample Trading Corp.', address: '5 Sample Avenue, Pasig', tin: '123456789000' },
  })
})

test('[FR-5] two taps send the same key, and the link never stands in a query', async ({ page, api }) => {
  let answer: (said: unknown) => void = () => {}
  ready(api).on(HOLD, () => new Promise((resolve) => (answer = resolve)))
  await page.goto(tonightAt7)
  await fill(page)
  await button(page).evaluate((element: HTMLButtonElement) => {
    element.click()
    element.click()
  })
  await expect(page.getByRole('button', { name: 'Holding your court' })).toHaveAttribute('aria-disabled', 'true')
  await page.getByRole('button', { name: 'Holding your court' }).click({ force: true })
  const requests = api.called(HOLD)
  expect(new Set(requests.map(keyOf)).size).toBe(1)
  answer(holdAnswer())
  await expect(page).toHaveURL(`/booking#${SECRET}`)
  expect(api.calls.every(({ request }) => !request.url().includes(SECRET))).toBe(true)
})

test('[FR-5] after a lost connection the same form goes out with the same key, a changed one with a new key', async ({ page, api }) => {
  ready(api).on(HOLD, noConnection)
  await page.goto(tonightAt7)
  await fill(page)
  await button(page).click()
  await expect(page.getByRole('alert')).toContainText('No connection. Check it and try again.')
  await button(page).click()
  await expect.poll(() => api.called(HOLD).length).toBe(2)
  await expect(button(page)).toBeVisible()
  await page.getByLabel('Name', { exact: true }).fill('Ana B. Reyes')
  await button(page).click()
  await expect.poll(() => api.called(HOLD).length).toBe(3)
  const [first, second, third] = api.called(HOLD).map(keyOf)
  expect(second).toBe(first)
  expect(third).not.toBe(first)
})

test('[FR-6] whoever was slower is offered another court for the same hour, and nothing typed is lost', async ({ page, api }) => {
  const data = without(tonight(), 2)
  ready(api).on(HOLD, (request) => (sent(request).court_id === 2 ? refuse(409, problem('taken', 'Someone was faster.', { data })) : holdAnswer()))
  await page.goto(tonightAt7)
  await fill(page)
  await button(page).click()
  const letter = page.getByRole('dialog', { name: 'Someone was faster' })
  await expect(letter).toContainText('Court 2 at 7 PM is taken, Court 5 is still free.')
  await expect(letter.getByRole('link', { name: 'Other times' })).toHaveAttribute('href', `/?day=${TODAY}`)
  await letter.getByRole('button', { name: 'Take Court 5' }).click()
  await expect(page).toHaveURL(`/booking#${SECRET}`)
  const [first, second] = api.called(HOLD)
  expect(sent(second)).toEqual({ ...sent(first), court_id: 5 })
  expect(keyOf(second)).not.toBe(keyOf(first))
})
