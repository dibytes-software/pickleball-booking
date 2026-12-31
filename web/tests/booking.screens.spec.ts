import type { Page } from '@playwright/test'
import type { PlayerBooking } from '../src/lib/api'
import { confirmed, held, NOW, problem, ranOut, SECRET, toCheck, venue } from './fixtures'
import { never, noConnection, refuse, type Api } from './harness'
import { screens } from './look'

const path = `/booking#${SECRET}`
const shows = (booking: PlayerBooking) => (api: Api) => api.on('GET /api/venue', venue()).on('GET /api/booking', booking)
const PROOF = 'POST /api/booking/proof'

const screenshot = { name: 'screenshot.png', mimeType: 'image/png', buffer: Buffer.from('a picture') }
const sendProof = async (page: Page) => {
  await page.getByLabel('Add your screenshot').setInputFiles(screenshot)
  await page.getByLabel('Reference number').fill('5021 334 771209')
  await page.getByRole('button', { name: 'Send proof' }).click()
}

screens([
  { name: 'booking-pay', path, prepare: shows(held()), says: 'left to pay for Court 2, tonight, 7 to 8 PM' },
  { name: 'booking-pay-bank', path, prepare: shows(held()), open: (page) => page.getByRole('button', { name: 'Sample Bank' }).click(), says: '0012 3456 7890' },
  { name: 'booking-pay-wrong', path, prepare: shows(held()), open: (page) => page.getByRole('button', { name: 'Send proof' }).click(), says: 'Add the screenshot of your payment.' },
  { name: 'booking-pay-sending', path, prepare: (api) => shows(held())(api).on(PROOF, never), open: sendProof, says: 'Sending your proof' },
  { name: 'booking-pay-no-connection', path, prepare: (api) => shows(held())(api).on(PROOF, noConnection), open: sendProof, says: 'No connection. Check it and try again.' },
  { name: 'booking-ran-out', path, prepare: shows(ranOut()), says: 'Your 15 minutes are over' },
  { name: 'booking-hold-closed', path, prepare: shows(ranOut({ closed_by_venue: true, takes_proof: false })), says: 'We closed this court' },
  { name: 'booking-to-check', path, prepare: shows(toCheck()), says: "We're checking your payment" },
  { name: 'booking-confirmed', path, prepare: shows(confirmed()), says: 'KT7-42Q' },
  {
    name: 'booking-confirmed-receipt',
    path,
    prepare: shows(confirmed({ documents: [{ id: 'd1', kind: 'payment_receipt', number: null, issued_at: NOW, total: '400.00', corrects: null }] })),
    says: 'Your payment receipt is in your email. The paper invoice waits for you at the counter.',
  },
  {
    name: 'booking-rejected',
    path,
    prepare: shows(toCheck({ state: 'rejected', reject_reason: 'We did not find the reference number in our account.' })),
    says: 'We could not accept your payment',
  },
  { name: 'booking-no-court', path, prepare: shows(toCheck({ state: 'no_court', to_settle: '400.00' })), says: 'We could not keep the court for you' },
  { name: 'booking-closed', path, prepare: shows(toCheck({ state: 'no_court', to_settle: '400.00', closed_by_venue: true })), says: 'We closed this court' },
  {
    name: 'booking-refunded',
    path,
    prepare: shows(confirmed({ state: 'refunded', has_qr: false, documents: [{ id: 'd2', kind: 'credit_memo', number: 7, issued_at: NOW, total: '400.00', corrects: 118 }] })),
    says: 'We sent your money back',
  },
  { name: 'booking-loading', path, prepare: (api) => api.on('GET /api/venue', venue()).on('GET /api/booking', never), says: 'Loading' },
  { name: 'booking-not-loaded', path, prepare: (api) => api.on('GET /api/venue', venue()).on('GET /api/booking', noConnection), says: 'We could not load this' },
  {
    name: 'booking-wrong-link',
    path,
    prepare: (api) => api.on('GET /api/venue', venue()).on('GET /api/booking', () => refuse(404, problem('not_found', 'Not found.'))),
    says: 'We cannot find this booking',
  },
  {
    name: 'booking-replaced-link',
    path,
    prepare: (api) => api.on('GET /api/venue', venue()).on('GET /api/booking', () => refuse(410, problem('link_replaced', 'This link was replaced.'))),
    says: 'This link was replaced',
  },
  { name: 'booking-no-link', path: '/booking', prepare: (api) => api.on('GET /api/venue', venue()), says: 'Open the link from our email' },
])
