import type { Page } from '@playwright/test'
import type { Settings } from '../src/lib/api'
import { me, problem, venue } from './fixtures'
import { type Api, never, noConnection, refuse } from './harness'
import { screens, type State } from './look'
import { carla, firstDay, line, settings } from './owner.fixtures'

const owner = (answer: object = settings()) => (api: Api) =>
  api.on('GET /api/venue', venue()).on('GET /api/staff/me', carla()).on('GET /api/staff/settings', answer)
const press = (name: string | RegExp) => (page: Page) => page.getByRole('button', { name, exact: typeof name === 'string' }).click()
const CODE_NEEDED = refuse(403, problem('code_needed', 'Please type the code from your authenticator app.'))
const CODE_WRONG = refuse(403, problem('code_needed', 'This code is not right, or it was used already. Please wait for the next one.'))
const part = (name: string, says: State['says'], more: Partial<State> = {}): State => ({
  name: `settings-${name.replaceAll('_', '-')}`,
  path: `/staff/settings?part=${name}`,
  prepare: owner(),
  says,
  ...more,
})
/** A picture of one pixel. */
const PICTURE = { name: 'certificate.png', mimeType: 'image/png', buffer: Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=', 'base64') }

const parts: State[] = [
  { name: 'settings', path: '/staff/settings', prepare: owner(), says: 'Activity log' },
  { name: 'settings-loading', path: '/staff/settings?part=venue', prepare: owner(never), says: 'Settings' },
  { name: 'settings-no-connection', path: '/staff/settings?part=venue', prepare: owner(noConnection), open: (page) => page.clock.runFor(2000), says: 'We could not load this' },
  { name: 'settings-clerk', path: '/staff/settings', prepare: (api) => owner()(api).on('GET /api/staff/me', me()), says: 'Only the owner can open this page' },
  { name: 'settings-not-open', path: '/staff/settings?part=courts', prepare: owner(firstDay('courts')), says: 'Booking is not open yet.' },

  part('venue', 'What stands on invoices'),
  part('venue', 'Type the first 9 digits of the TIN.', {
    name: 'settings-venue-wrong-fields',
    open: async (page) => {
      await page.getByLabel('Name of the venue').fill('')
      await page.getByLabel('TIN, first 9 digits').fill('12')
      await press('Save changes')(page)
    },
  }),
  part('venue', 'This change needs your second step', {
    name: 'settings-venue-second-step',
    prepare: (api) => owner()(api).on('PUT /api/staff/settings/venue', () => CODE_NEEDED),
    open: press('Save changes'),
  }),
  part('venue', 'Saved.', {
    name: 'settings-venue-saved',
    prepare: (api) => owner()(api).on('PUT /api/staff/settings/venue', settings()),
    open: async (page) => {
      await page.getByLabel('Phone').fill('0917 000 0001')
      await press('Save changes')(page)
    },
  }),
  part('venue', 'Leave without saving?', {
    name: 'settings-venue-leaving',
    open: async (page) => {
      await page.getByLabel('Phone').fill('0917 000 0001')
      await page.getByRole('link', { name: 'Desk' }).click()
    },
  }),
  part('certificate', 'Choose another picture'),
  part('certificate', 'This is not a JPG, PNG or WebP picture. Send one of these.', {
    name: 'settings-certificate-refused',
    prepare: (api) =>
      owner()(api).on('POST /api/staff/settings/pictures', () =>
        refuse(400, problem('check_fields', 'Please check the marked fields.', { fields: { picture: 'This is not a JPG, PNG or WebP picture. Send one of these.' } })),
      ),
    open: (page) => page.locator('input[type=file]').setInputFiles(PICTURE),
  }),
  part('certificate', 'It counts as soon as you save.', {
    name: 'settings-certificate-added',
    prepare: (api) => owner()(api).on('POST /api/staff/settings/pictures', { id: 'c2', width: 1, height: 1 }),
    open: (page) => page.locator('input[type=file]').setInputFiles(PICTURE),
  }),

  part('courts', 'Switched off'),
  part('courts', 'Players can book this court', { name: 'settings-courts-change', open: press('Change Court 2') }),
  part('courts', 'Move them first', {
    name: 'settings-courts-has-bookings',
    prepare: (api) =>
      owner()(api).on('PUT /api/staff/settings/courts/2', () =>
        refuse(
          409,
          problem('has_bookings', 'Court 2 has 2 coming bookings. Move them first, then switch the court off.', {
            data: [line('Ana Reyes', '2027-03-03', 19), line('Maria Consolacion Villanueva-Bautista', '2027-03-06', 8, { code: 'MB3-9QT' })],
          }),
        ),
      ),
    open: async (page) => {
      await press('Change Court 2')(page)
      await page.getByLabel('Players can book this court').uncheck()
      await press('Save court')(page)
    },
  }),

  part('opening_hours', 'Use Monday for every day'),
  part('opening_hours', 'Tuesday has to close after it opens.', {
    name: 'settings-opening-hours-wrong',
    open: async (page) => {
      await page.getByLabel('Monday', { exact: true }).uncheck()
      await page.getByLabel('Tuesday opens at').selectOption('11 PM')
      await press('Save changes')(page)
    },
  }),

  part('prices', 'Bookings that exist keep their price.'),
  part('prices', 'Type an amount such as 400.00.', {
    name: 'settings-prices-wrong',
    open: async (page) => {
      await page.getByLabel('Weekdays from 7 AM, price in pesos').fill('')
      await page.getByLabel('Weekends from 8 AM, price in pesos').fill('0.50')
      await press('Save prices')(page)
    },
  }),
  part('prices', '7 prices are filled in. Save when all are right.', {
    name: 'settings-prices-filled',
    open: async (page) => {
      const fill = page.getByRole('group', { name: 'Fill in several hours at once' })
      await fill.getByLabel('From').selectOption('4 PM')
      await fill.getByLabel('Price').fill('420')
      await press('Fill in')(page)
    },
  }),
  part('prices', 'This day is marked already.', {
    name: 'settings-prices-marked-twice',
    open: async (page) => {
      await page.getByLabel('Day', { exact: true }).fill('2027-03-25')
      await press('Mark this day')(page)
    },
  }),

  part('accounts', 'Every owner gets an email when one of them changes.'),
  part('accounts', 'This code is not right', {
    name: 'settings-accounts-code-wrong',
    prepare: (api) => owner()(api).on('PUT /api/staff/settings/accounts/1', (request) => (request.headers()['second-step'] ? CODE_WRONG : CODE_NEEDED)),
    open: async (page) => {
      await press(/^Change GCash/)(page)
      await page.getByLabel('Account number').fill('0917 000 0002')
      await press('Save account')(page)
      await page.getByLabel('Code').fill('123456')
      await press('Save account')(page)
    },
  }),
  part('staff', 'Invited'),
  part('staff', 'connects a new authenticator app', { name: 'settings-staff-change', open: press('Change Carla') }),
  part('staff', 'We send a link to this address.', { name: 'settings-staff-add', open: press('Add a person') }),
]

const step = (name: string, done: Parameters<typeof firstDay>[0], says: State['says'], more: Partial<State> = {}): State => ({
  name: `setup-${name}`,
  path: '/staff/setup',
  prepare: owner(firstDay(done)),
  says,
  ...more,
})

const setup: State[] = [
  step('venue', 'nothing', 'Step 1 of 8'),
  step('certificate', 'venue', 'Add the picture'),
  step('certificate-too-early', 'nothing', 'Save the venue and its tax details first.', { path: '/staff/setup?step=certificate' }),
  step('courts', 'certificate', 'Add court'),
  step('opening-hours', 'courts', 'Use Monday for every day'),
  step('prices-too-early', 'courts', 'Set the opening hours first.', { path: '/staff/setup?step=prices' }),
  step('prices', 'opening_hours', 'Fill in several hours at once'),
  step('prices-missing', 'opening_hours', 'Type an amount such as 400.00.', { open: press('Continue') }),
  step('accounts', 'prices', 'Add account'),
  step('staff', 'accounts', 'Add at least one more person'),
  step('staff-done', 'staff', 'Continue', { path: '/staff/setup?step=staff' }),
  step('open-missing', 'prices', 'Still missing: Payment accounts, Staff.', { path: '/staff/setup?step=open' }),
  step('open', 'staff', 'Everything is in.'),
  step('open-refused', 'staff', 'Booking stays closed.', {
    prepare: (api) =>
      owner(firstDay('staff'))(api).on('POST /api/staff/setup/finish', () =>
        refuse(409, problem('setup_missing', 'Booking stays closed. Still missing: staff.', { data: ['staff'] satisfies Settings['setup_missing'] })),
      ),
    open: press('Open booking'),
  }),
  step('done', 'staff', 'Players see the free hours now', { prepare: owner(settings()) }),
  step('loading', 'nothing', 'First-day setup', { prepare: owner(never) }),
  step('no-connection', 'nothing', 'We could not load this', { prepare: owner(noConnection), open: (page) => page.clock.runFor(2000) }),
]

screens([...parts, ...setup])
