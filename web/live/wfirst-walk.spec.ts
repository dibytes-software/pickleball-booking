import { expect, h1, hour, test } from './players'
import { newSystem } from './program'
import { connectApp, ownerLink, signInWithCode } from './staff'
import { note, see } from './walk'

// Thursday 1 July 2027 on a new system: an empty database, as on the day when the program is put in place.

type Visit = Parameters<Parameters<typeof test>[2]>[0]['visit']

/** Carla opens the link of the program's own command, connects her phone and signs in for the first time. */
async function firstSignIn(visit: Visit) {
  const page = await visit(await ownerLink())
  await page.setViewportSize({ width: 1280, height: 800 })
  const { code } = await connectApp(page)
  await signInWithCode(page, await code())
  await expect(h1(page)).toHaveText('First-day setup')
  await expect(page).toHaveURL(/\/staff\/setup$/)
  return page
}

const CLOSED = 'Booking is not open yet'

const STEPS = ['Venue and tax', 'BIR certificate', 'Courts', 'Opening hours', 'Prices', 'Payment accounts', 'Staff']

test('walk: the first page right after the setup', async ({ visit }) => {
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

  await see(page, 'first-open')
  await page.getByRole('link', { name: 'See what players see' }).click()
  await expect(hour(page, '7 PM')).toContainText('2 free')
  const foot = () =>
    page.locator('.foot').evaluate((el) => {
      const { position, borderTopWidth, backgroundColor } = getComputedStyle(el)
      const { top, bottom } = el.getBoundingClientRect()
      return { position, borderTopWidth, backgroundColor, top: Math.round(top), bottom: Math.round(bottom), screen: innerHeight, page: document.documentElement.scrollHeight }
    })
  for (const [width, height] of [[1280, 800], [1280, 700], [390, 844], [360, 640]]) {
    await page.setViewportSize({ width, height })
    await page.evaluate(() => scrollTo(0, 0))
    await see(page, `first-page-after-setup-${width}x${height}`)
    note(`after the setup ${width}x${height}`, await foot())
  }
  await page.reload()
  await expect(hour(page, '7 PM')).toContainText('2 free')
  await see(page, 'first-page-after-reload-360x640')
  note('after a reload 360x640', await foot())
  // the other way from the staff pages to the first page
  await page.goto('/staff')
  await page.getByRole('button', { name: 'Sign out' }).click()
  await expect(page).toHaveURL(/sign-in/)
  await page.getByRole('link', { name: 'Baseline Courts' }).click()
  await expect(hour(page, '7 PM')).toContainText('2 free')
  await see(page, 'first-page-after-sign-out-360x640')
  note('after signing out 360x640', await foot())
})
