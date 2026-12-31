import type { Page } from '@playwright/test'
import type { QuoteRequest } from '../src/lib/api'
import { fullDay, problem, quote, TODAY, tonight, venue, without } from './fixtures'
import { never, noConnection, refuse, type Api } from './harness'
import { screens } from './look'

const path = '/book?from=2027-03-03T11:00:00Z&hours=1&court=2'
const ready = (api: Api) =>
  api
    .on('GET /api/venue', venue())
    .on(`GET /api/days/${TODAY}`, tonight())
    .on('POST /api/quote', (request) => quote(request.postDataJSON() as QuoteRequest))

const fill = async (page: Page) => {
  await page.getByLabel('Name', { exact: true }).fill('Ana Reyes')
  await page.getByLabel('Email').fill('ana@example.com')
  await page.getByLabel('Mobile number').fill('0917 000 0001')
}
const hold = (page: Page) => page.getByRole('button', { name: 'Hold my court for 15 minutes' }).click()
const fillAndHold = async (page: Page) => {
  await fill(page)
  await hold(page)
}

screens([
  { name: 'book', path, prepare: ready, open: fill, says: 'Tonight, ₱400.00' },
  {
    name: 'book-discount',
    path,
    prepare: ready,
    open: (page) => page.getByLabel('Senior, PWD or athlete ID, 20% off').check(),
    says: 'Tonight, ₱285.71 instead of ₱400.00',
  },
  {
    name: 'book-company',
    path,
    prepare: ready,
    open: (page) => page.getByLabel("Invoice in a company's name").check(),
    says: "A booking has a discount or a company's name, not both.",
  },
  { name: 'book-loading', path, prepare: (api) => ready(api).on('GET /api/venue', never), says: 'Loading' },
  { name: 'book-wrong', path, prepare: ready, open: hold, says: 'Type your name, 2 to 80 characters.' },
  { name: 'book-holding', path, prepare: (api) => ready(api).on('POST /api/bookings', never), open: fillAndHold, says: 'Holding your court' },
  {
    name: 'book-taken',
    path,
    prepare: (api) =>
      ready(api).on('POST /api/bookings', () => refuse(409, problem('taken', 'Someone was faster.', { data: without(tonight(), 2) }))),
    open: fillAndHold,
    says: 'Court 2 at 7 PM is taken, Court 5 is still free.',
  },
  {
    name: 'book-all-taken',
    path,
    prepare: (api) => ready(api).on('POST /api/bookings', () => refuse(409, problem('taken', 'Someone was faster.', { data: fullDay() }))),
    open: fillAndHold,
    says: 'Court 2 at 7 PM is taken, and so is every other court.',
  },
  {
    name: 'book-two-holds',
    path,
    prepare: (api) =>
      ready(api).on('POST /api/bookings', () => refuse(409, problem('two_holds', 'You already hold 2 courts. Pay for one of them, or wait until one runs out.'))),
    open: fillAndHold,
    says: /^You already hold 2 courts/,
  },
  { name: 'book-no-connection', path, prepare: (api) => ready(api).on('POST /api/bookings', noConnection), open: fillAndHold, says: 'No connection. Check it and try again.' },
  { name: 'book-nothing-chosen', path: '/book', prepare: ready, says: 'Pick an hour first' },
])
