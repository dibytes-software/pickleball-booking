import type { Page } from '@playwright/test'
import type { DoorAnswer } from '../src/lib/api'
import { noCamera, showToCamera } from './camera'
import { bookingLine, door, REASON_NEEDED, senior } from './desk.fixtures'
import { me, slot, venue } from './fixtures'
import { never, noConnection, refuse, type Api } from './harness'
import { screens, type State } from './look'

const CHECK_IN = 'POST /api/staff/check-in'
const staff = (api: Api) => api.on('GET /api/venue', venue()).on('GET /api/staff/me', me())
const type = async (page: Page) => {
  await page.getByLabel('Booking code').fill('kt7 42q')
  await page.getByRole('button', { name: 'Check in', exact: true }).click()
}
/** Typed by hand, without a camera. */
const answered = (name: string, answer: DoorAnswer, says: string): State => ({
  name,
  path: '/staff/check-in',
  prepare: (api) => staff(api).on(CHECK_IN, answer),
  before: (page) => noCamera(page, 'NotFoundError'),
  open: type,
  says,
})

screens([
  {
    name: 'check-in',
    path: '/staff/check-in',
    prepare: staff,
    before: (page) => showToCamera(page, ''),
    open: async (page) => {
      await page.waitForFunction(() => (document.querySelector('video')?.videoWidth ?? 0) > 0)
    },
    says: 'Hold the QR code in front of the camera, or type the booking code.',
  },
  {
    name: 'check-in-camera-refused',
    path: '/staff/check-in',
    prepare: staff,
    before: (page) => noCamera(page, 'NotAllowedError'),
    says: 'The browser may not use the camera.',
  },
  answered('check-in-yes', door('in', 'Court 2, 7 to 8 PM, Ana Reyes, paid', bookingLine({ checked_in_at: '2027-03-03T10:52:00Z' })), 'Checked in'),
  answered('check-in-card', senior(), 'Look at the card first'),
  {
    ...answered('check-in-no-card', senior(), 'Without the card: ₱114.29 to pay'),
    before: (page) => noCamera(page, 'NotFoundError'),
    open: async (page) => {
      await type(page)
      await page.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
      await page.getByRole('button', { name: 'Maya' }).click()
    },
  },
  {
    ...answered('check-in-no-card-paper', senior('A-000123'), 'Paper invoice that is cancelled, as on the paper'),
    open: async (page) => {
      await type(page)
      await page.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
    },
  },
  {
    ...answered('check-in-no-card-used-before', senior(), 'This reference number was used on 3 Dec.'),
    prepare: (api) => staff(api).on(CHECK_IN, senior()).on('POST /api/staff/bookings/KT7-42Q/no-card', () => refuse(400, REASON_NEEDED)),
    open: async (page) => {
      await type(page)
      await page.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
      await page.getByRole('button', { name: 'GCash' }).click()
      await page.getByLabel('Reference number').fill('5021 334 771 209')
      await page.getByRole('button', { name: '₱114.29 is paid, check in' }).click()
    },
  },
  answered('check-in-already', door('already_in', 'Already checked in at 6:52 PM by Ben'), 'Already checked in at 6:52 PM by Ben'),
  answered('check-in-wrong-day', door('wrong_day', 'This is for Sun 7 Mar, 1 PM', bookingLine({ slot: slot('2027-03-07', 13, 2) })), 'This is for Sun 7 Mar, 1 PM'),
  answered('check-in-ended', door('ended', 'This booking ended at 8 PM'), 'This booking ended at 8 PM'),
  answered('check-in-replaced', door('replaced', 'This code was replaced'), 'This code was replaced'),
  answered('check-in-not-approved', door('not_approved', 'Not approved', bookingLine({ state: 'to_check' })), 'Not approved'),
  answered('check-in-not-found', door('not_found', 'Not found', null), 'Not found'),
  {
    name: 'check-in-waiting',
    path: '/staff/check-in',
    prepare: (api) => staff(api).on(CHECK_IN, never),
    before: (page) => noCamera(page, 'NotFoundError'),
    open: type,
    says: 'Looking for the booking',
  },
  {
    name: 'check-in-no-connection',
    path: '/staff/check-in',
    prepare: (api) => staff(api).on(CHECK_IN, noConnection),
    before: (page) => noCamera(page, 'NotFoundError'),
    open: type,
    says: 'No connection. Check it and try again.',
  },
])
