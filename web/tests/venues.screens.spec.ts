import type { Page } from '@playwright/test'
import type { VenueLine, Venues } from '../src/lib/api'
import { me, problem, venue } from './fixtures'
import { type Api, expect, never, noConnection, refuse, test } from './harness'
import { screens, type State } from './look'
import { carla, LINK, ownerInvited } from './owner.fixtures'

// The page "Venues" of the first venue, and the page that makes its first owner.

const NORTH = 'https://north.booking.example'
const line = (changes: Partial<VenueLine> = {}): VenueLine => ({
  address: NORTH, database: 'venue_1a2b3c4d5e', trade_name: null, state: 'waits_for_owner', ...changes,
})
const all: VenueLine[] = [
  line({ state: 'opening' }),
  line({ address: 'https://south.booking.example', database: 'venue_2b3c4d5e6f' }),
  line({ address: 'https://courts-of-a-very-long-name-in-quezon-city.example.com', database: 'venue_3c4d5e6f7a', trade_name: 'Smash Point Pickleball Club of Quezon City', state: 'setup' }),
  line({ address: 'https://east.booking.example', database: 'venue_4d5e6f7a8b', trade_name: 'East Courts', state: 'open' }),
  line({ address: 'https://west.booking.example', database: 'venue_5e6f7a8b9c', trade_name: null, state: 'away' }),
]
const list = (venues: VenueLine[] = [], places = 8): Venues => ({ home: 'booking.example', places, venues })

/** Carla, whose own venue takes no bookings: she only looks after others. */
const keeper = () => carla({ home: true, setup_missing: ['venue', 'courts'] })
const at = (answer: object = list()) => (api: Api) =>
  api.on('GET /api/venue', venue({ open: false, home: true, trade_name: '' })).on('GET /api/staff/me', keeper()).on('GET /api/staff/venues', answer)
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const typed = async (page: Page, address = 'north') => {
  await page.getByLabel('Address').fill(address)
  await page.getByLabel('Name of its owner').fill('Dana')
  await page.getByLabel('Email of its owner').fill('dana@example.com')
  await press(page, 'Add this venue')
}
const ADDED = { address: NORTH, link: `${NORTH}/staff/password#${LINK}` }
/** The list after the venue was added. */
const after = (state: VenueLine['state'], answer: object = ADDED) => (api: Api) => {
  let there = false
  at(() => list(there ? [line({ state })] : []))(api).on('POST /api/staff/venues', () => {
    there = true
    return answer
  })
}
const refused = (status: number, code: string, message: string, fields?: Record<string, string>) => (api: Api) =>
  at()(api).on('POST /api/staff/venues', () => refuse(status, problem(code, message, { fields })))

const page = (name: string, says: State['says'], more: Partial<State> = {}): State => ({
  name: `venues-${name}`, path: '/staff/venues', prepare: at(), says, ...more,
})
const first = (name: string, says: State['says'], more: Partial<State> = {}): State => ({
  name: `first-${name}`, path: '/staff/first', prepare: (api) => api.on('GET /api/venue', venue({ open: false, home: true, no_owner: true, trade_name: '' })), says, ...more,
})
const typesCode = async (on: Page) => {
  await on.getByLabel('Setup code').fill('made-up-setup-code')
  await on.getByLabel('Your name').fill('Carla')
  await on.getByLabel('Your email').fill('carla@example.com')
  await press(on, 'Go on')
}

screens([
  page('none-yet', 'None yet.'),
  page('all-states', 'Smash Point', { prepare: at(list(all, 1)) }),
  page('no-place', 'Every place is taken', { prepare: at(list(all, 0)) }),
  page('loading', 'Venues', { prepare: at(never) }),
  page('no-connection', 'We could not load this', { prepare: at(noConnection), open: (on) => on.clock.runFor(2000) }),
  page('clerk', 'Only the owner can open this page', { prepare: (api) => at()(api).on('GET /api/staff/me', me({ home: true })) }),
  page('wrong-fields', 'Type the name, 2 to 80 characters.', { open: (on) => press(on, 'Add this venue') }),
  page('own-address', 'First this address has to lead here', { open: (on) => on.getByLabel('Address').fill('courts.example.com') }),
  page('adding', 'Adding', { prepare: (api) => at()(api).on('POST /api/staff/venues', never), open: typed }),
  page('asks-code', 'This change needs your second step', { prepare: refused(403, 'code_needed', 'Please type the code from your authenticator app.'), open: typed }),
  page('address-refused', 'This is the address of this page.', {
    prepare: refused(400, 'check_fields', 'Please check the marked fields.', { address: 'This is the address of this page. Type another name.' }),
    open: typed,
  }),
  page('has-owner', 'This venue has an owner already.', {
    prepare: refused(409, 'owner_exists', 'This venue has an owner already. Owners add other people under Settings, Staff.'),
    open: typed,
  }),
  page('added-opening', 'north.booking.example opens in a few seconds.', { prepare: after('opening'), open: typed }),
  page('added', 'north.booking.example is ready for its setup.', { prepare: after('waits_for_owner'), open: typed }),
  page('new-link', 'The link of before stops working.', { prepare: at(list(all)), open: (on) => press(on, 'New link for south.booking.example') }),

  first('owner', 'Make the first account'),
  first('wrong-code', 'This is not the setup code.', {
    prepare: (api) =>
      api.on('GET /api/venue', venue({ open: false, home: true, no_owner: true })).on('POST /api/staff/first', () =>
        refuse(400, problem('check_fields', 'Please check the marked fields.', { fields: { code: 'This is not the setup code.' } })),
      ),
    open: typesCode,
  }),
])

test('[screen-venues] the link stands on the page until the next venue is added, and the list asks again while one is opening', async ({ page: on, api }) => {
  let state: VenueLine['state'] = 'opening'
  after('opening')(api)
  let there = false
  api.on('GET /api/staff/venues', () => list(there ? [line({ state })] : [])).on('POST /api/staff/venues', () => {
    there = true
    return ADDED
  })
  await on.goto('/staff/venues')
  await expect(on.getByText('Players open north.booking.example.')).toBeVisible()
  await typed(on, ' South ')
  await expect(on.getByRole('heading', { name: 'The venue is added' })).toBeFocused()
  expect(api.called('POST /api/staff/venues')[0].postDataJSON()).toEqual({ address: 'south', name: 'Dana', email: 'dana@example.com' })
  await expect(on.getByText(ADDED.link)).toBeVisible()
  await expect(on.getByRole('link', { name: 'Open the link' })).toHaveCount(0)
  state = 'waits_for_owner'
  await on.clock.runFor(2500)
  await expect(on.getByRole('link', { name: 'Open the link' })).toHaveAttribute('href', ADDED.link)
  await press(on, 'Add another venue')
  await expect(on.getByText(ADDED.link)).toHaveCount(0)
  await expect(on.getByLabel('Address')).toHaveValue('')
})

test('[screen-venues] a new link goes to the venue whose button was pressed, and only the first venue has the page', async ({ page: on, api }) => {
  at(list(all))(api).on('POST /api/staff/venues', { address: all[1].address, link: `${all[1].address}/staff/password#${LINK}` })
  await on.goto('/staff/venues')
  await expect(on.getByRole('navigation', { name: 'Main' }).getByRole('link')).toHaveText(['Venues', 'Settings'])
  await expect(on.locator('.top [aria-current]')).toHaveText(['Venues'])
  await press(on, 'New link for south.booking.example')
  await expect(on.getByLabel('Name of its owner')).toBeFocused()
  await on.getByLabel('Name of its owner').fill('Dana')
  await on.getByLabel('Email of its owner').fill('dana@example.com')
  await press(on, 'Make a new link')
  await expect(on.getByRole('heading', { name: 'Here is the new link' })).toBeVisible()
  await expect(on.getByRole('status').filter({ hasText: 'south.booking.example is ready' })).toBeVisible()
  expect(api.called('POST /api/staff/venues')[0].postDataJSON()).toEqual({ address: 'south.booking.example', name: 'Dana', email: 'dana@example.com', again: true })

  api.on('GET /api/staff/me', carla()).on('GET /api/staff/desk', never)
  await on.goto('/staff/venues')
  await expect(on).toHaveURL('/staff')
})

test('[screen-venues] every step of the own setup is done, but booking is not open yet', async ({ page: on, api }) => {
  at()(api)
  api.on('GET /api/staff/me', carla({ home: true, setup_missing: [] }))
  await on.goto('/staff/venues')
  await expect(on.getByRole('navigation', { name: 'Main' }).getByRole('link')).toHaveText(['Venues', 'Settings'])
  await expect(on.getByRole('link', { name: 'Set up your own venue' })).toHaveAttribute('href', '/staff/setup')
  await expect(on.getByText('every address in front of booking.example has to lead here')).toBeVisible()
  api.on('GET /api/venue', venue({ open: false, trade_name: 'South Courts' }))
  await on.goto('/')
  await expect(on.getByRole('link', { name: 'Go on with the setup' })).toHaveAttribute('href', '/staff/setup')
})

test('[screen-first] the setup code leads straight to choosing the password', async ({ page: on, api }) => {
  api
    .on('GET /api/venue', venue({ open: false, home: true, no_owner: true }))
    .on('POST /api/staff/first', { link: `https://booking.example/staff/password#${LINK}` })
    .on('GET /api/staff/link', ownerInvited())
  await on.goto('/')
  await on.getByRole('link', { name: 'Make the first account' }).click()
  await typesCode(on)
  await expect(on.getByRole('heading', { level: 1 })).toHaveText('Choose a password')
  await expect.poll(() => api.called('GET /api/staff/link')[0]?.headers().authorization).toBe(`Link ${LINK}`) // the heading is there before the answer
})
