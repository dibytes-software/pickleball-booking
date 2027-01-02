import { bookAddress, expect, h1, hold, hour, test } from './players'
import { newSystem, outbox, rowsOf, sql } from './program'
import { connectApp, download, SETUP_CODE, signInWithCode } from './staff'

// Thursday 1 July 2027 on a new system: an empty database, as on the day when the program is put in place.

type Visit = Parameters<Parameters<typeof test>[2]>[0]['visit']

/** Carla knows the setup code: she makes the first account on the page, connects her phone and signs in for the first time. */
async function firstSignIn(visit: Visit) {
  const page = await visit()
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.getByRole('link', { name: 'Make the first account' }).click()
  await page.getByLabel('Your name').fill('Carla')
  await page.getByLabel('Your email').fill('carla@example.com')
  await page.getByLabel('Setup code').fill('not the right one')
  await page.getByRole('button', { name: 'Go on' }).click()
  await expect(page.getByText('This is not the setup code.')).toBeVisible()
  await page.getByLabel('Setup code').fill(SETUP_CODE)
  await page.getByRole('button', { name: 'Go on' }).click()
  await expect(h1(page)).toHaveText('Choose a password')
  const { code } = await connectApp(page)
  await signInWithCode(page, await code())
  await expect(h1(page)).toHaveText('Venues')
  await page.getByRole('link', { name: 'Set up your own venue' }).click()
  await expect(h1(page)).toHaveText('First-day setup')
  await expect(page).toHaveURL(/\/staff\/setup$/)
  return page
}

const CLOSED = 'Set up a venue'

/** Every table that has a line in it. */
const filled = () =>
  sql(`select string_agg(name, ' ' order by name) from (
    select table_name as name, (xpath('/row/n/text()', query_to_xml(format('select count(*) as n from %I', table_name), false, true, '')))[1]::text::int as lines
    from information_schema.tables where table_schema = 'public' and table_type = 'BASE TABLE') t where lines > 0`).split(' ')

test('[fresh-empty, FR-59] a new system holds no court, price, player, booking or sample: every list is empty, "/" leads to the setup instead of to courts, and whoever has the setup code makes the first account there', async ({ visit }) => {
  await newSystem('2027-07-01 08:00', { venue: false })
  // which tables exist, where the log and the numbers of the invoices begin, when the program did its own work and copies
  const own = new Set(['_sqlx_migrations', 'activity_log_start', 'copy_made', 'job_run', 'number_series'])
  expect(filled().filter((table) => !own.has(table))).toEqual([])
  expect(sql('select max(last_number) from number_series')).toBe('0')
  await expect(h1(await visit())).toHaveText(CLOSED)

  const page = await firstSignIn(visit)
  await page.goto('/staff')
  await expect(page.getByText('All payments are checked. New ones show up here by themselves.')).toBeVisible()
  await expect(page.getByText('The venue is closed on this day, and nothing is booked.')).toBeVisible()
  await page.goto('/staff/bookings')
  await expect(page.getByRole('heading', { name: 'No bookings here' })).toBeVisible()
  await page.goto('/staff/to-settle')
  await expect(page.getByRole('heading', { name: 'Nothing to settle' })).toBeVisible()

  await page.goto('/staff/money')
  await expect(page.getByText('None. Every paid booking has its invoice number.')).toBeVisible()
  await expect(page.getByRole('row', { name: /^All/ })).toHaveText('All₱0.00₱0.00₱0.00')
  for (const list of ['Sales', 'Discount sales', 'Bookings', 'Payments']) {
    expect(rowsOf((await download(page, `Download ${list}`)).bytes), list).toEqual([])
  }

  const lines = page.locator('.parts .lines li')
  for (const part of ['courts', 'accounts']) {
    await page.goto(`/staff/settings?part=${part}`)
    await expect(page.getByRole('button', { name: part === 'courts' ? 'Add court' : 'Add account' })).toBeVisible()
    await expect(lines).toHaveCount(0)
  }
  await page.goto('/staff/settings?part=prices')
  await expect(page.getByText('Set the opening hours first.')).toBeVisible()
  await page.goto('/staff/settings?part=staff')
  await expect(lines).toHaveCount(1)
  await expect(lines).toContainText('Carla, owner')
  await page.goto('/staff/log?action=booking')
  await expect(page.getByText('Nothing here.')).toBeVisible()
})

const STEPS = ['Venue and tax', 'BIR certificate', 'Courts', 'Opening hours', 'Prices', 'Payment accounts', 'Staff']

test('[SC-7, FR-43] the setup asks an owner on the first day for every part; with one step missing booking stays closed and the step is named; after the last one booking opens', async ({ visit }) => {
  test.setTimeout(120_000)
  await newSystem('2027-07-01 08:00', { venue: false })
  const page = await firstSignIn(visit)
  const player = await visit()
  const steps = page.getByRole('navigation', { name: 'Steps' })
  // the steps that were done stay on the page, hidden
  const card = page.locator('.steps .bz-card:visible')
  const next = () => card.getByRole('button', { name: 'Continue' }).click()
  const picture = async (label: string) => {
    await card.getByLabel(label).setInputFiles({ name: 'picture.png', mimeType: 'image/png', buffer: await player.screenshot() })
    await expect(card.getByText('The picture is here. It counts as soon as you save.')).toBeVisible()
  }

  /** The first steps are done, the others are missing: the last card names them, and players find the door closed. */
  const closedAfter = async (done: number) => {
    await steps.getByRole('link', { name: 'Open booking' }).click()
    await expect(steps.getByRole('listitem')).toHaveText([...STEPS.map((name, i) => `${i + 1}. ${name}${i < done ? 'Done' : 'Missing'}`), '8. Open booking'])
    await expect(card).toContainText(`Still missing: ${STEPS.slice(done).join(', ')}. Booking can open when all of them are done.`)
    await expect(card.getByRole('button', { name: 'Open booking' })).toBeDisabled()
    await player.reload()
    await expect(h1(player)).toHaveText(CLOSED)
    await steps.getByRole('link', { name: STEPS[done] }).click()
    await expect(card.getByRole('heading', { level: 2, name: STEPS[done] })).toBeVisible()
  }

  await closedAfter(0)
  for (const [label, words] of Object.entries({
    'Name of the venue': 'Baseline Courts',
    Address: '12 Sample Street, Quezon City',
    Phone: '0917 000 0000',
    Email: 'desk@example.com',
    'How to complain': 'Write to desk@example.com or call us.',
    'Registered name': 'Baseline Courts Inc.',
    'Registered address': '12 Sample Street, Quezon City',
    'TIN, first 9 digits': '123-456-789',
    'Branch code': '00000',
  })) {
    await card.getByLabel(label, { exact: true }).fill(words)
  }
  await picture('Add a photo of the courts')
  await next()
  await expect(card.getByRole('heading', { level: 2, name: 'BIR certificate' })).toBeVisible()

  await closedAfter(1)
  await picture('Add the picture')
  await next()
  await expect(card.getByRole('heading', { level: 2, name: 'Courts' })).toBeVisible()

  await closedAfter(2)
  await card.getByLabel('Name of the court').fill('Court 1')
  await card.getByRole('button', { name: 'Add court' }).click()
  await card.getByRole('button', { name: 'Add a court' }).click()
  await card.getByLabel('Name of the court').fill('Court 2')
  await card.getByRole('button', { name: 'Add court' }).click()
  await expect(card.getByRole('listitem')).toHaveText([/Court 1/, /Court 2/])
  await next()

  await closedAfter(3)
  await card.getByLabel('Sunday closes at').selectOption('10 PM')
  await next()
  await expect(card.getByRole('heading', { level: 2, name: 'Prices' })).toBeVisible()

  await closedAfter(4)
  for (const [days, price] of [['Weekdays', '400'], ['Weekends', '450']]) {
    await card.getByLabel('Days', { exact: true }).selectOption(days)
    await card.getByLabel('Price', { exact: true }).fill(price)
    await card.getByRole('button', { name: 'Fill in' }).click()
    await expect(card.getByText('17 prices are filled in. Save when all are right.')).toBeVisible()
  }
  await next()
  await expect(card.getByRole('heading', { level: 2, name: 'Payment accounts' })).toBeVisible()

  await closedAfter(5)
  await card.getByLabel('Name on the account').fill('Baseline Courts Inc.')
  await card.getByLabel('Account number').fill('0917 000 0001')
  await picture('Add the QR picture')
  await card.getByRole('button', { name: 'Add account' }).click()
  await expect(card.getByText('The account is added.')).toBeVisible()
  await next()

  await closedAfter(6)
  await card.getByRole('button', { name: 'Add a person' }).click()
  await card.getByLabel('Name', { exact: true }).fill('Ben')
  await card.getByLabel('Email', { exact: true }).fill('ben@example.com')
  await card.getByRole('button', { name: 'Send invitation' }).click()
  await expect(card.getByText('The invitation is on its way.')).toBeVisible()
  await next()

  await expect(card).toContainText('Everything is in.')
  await player.reload()
  await expect(h1(player)).toHaveText(CLOSED)
  await card.getByRole('button', { name: 'Open booking' }).click()
  await expect(h1(page)).toHaveText('Booking is open')

  await player.reload()
  await expect(hour(player, '7 PM')).toContainText('2 free')
  await hold(await visit(bookAddress('2027-07-01 19:00', 1)))
  await expect(hour(await visit(), '7 PM')).toContainText('1 free')
  await expect.poll(async () => (await outbox('ben@example.com')).length).toBe(1)
})
