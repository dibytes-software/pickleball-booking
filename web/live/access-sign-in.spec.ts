import type { Page } from '@playwright/test'
import { bookAddress, expect, h1, hold, test } from './players'
import { momentIn, moveClock, newSystem, outbox, setClock, sql } from './program'
import { approve, asOwner, atDesk, connectApp, emailedLink, ownerLink, PASSWORD, payment, paysOnline, pressWithCode, signIn, signInWithCode } from './staff'

// 5 to 9 July 2027, each test on a new system with the test venue.

const NEW = 'a second made-up one for tests'
const WRONG = 'The email or the password is not right.'
const LOCKED = 'Five wrong tries. Please wait 15 minutes, then try again.'

/** A person at a computer in front of the sign-in page. */
async function atDoor(visit: (address?: string) => Promise<Page>, address = '/staff/sign-in') {
  const page = await visit(address)
  await page.setViewportSize({ width: 1280, height: 800 })
  return page
}
const isIn = (page: Page, who: string) => expect(page.getByRole('navigation', { name: 'Main' })).toContainText(who)
const isOut = (page: Page) => expect(h1(page)).toHaveText('Sign in')
const code = (page: Page) => page.getByLabel('Code', { exact: true })

/** Asks for a link on the sign-in page, as somebody who has forgotten the password. */
async function forgets(page: Page, who: string) {
  await page.goto('/staff/sign-in')
  await page.getByRole('link', { name: 'I forgot my password' }).click()
  await expect(h1(page)).toHaveText('Get a new password') // the page before has a field "Email" too
  await page.getByLabel('Email').fill(`${who.toLowerCase()}@example.com`)
  await page.getByRole('button', { name: 'Send me a link' }).click()
  await expect(h1(page)).toHaveText('Look in your mailbox')
}

async function choosesPassword(page: Page, password: string) {
  await page.getByLabel('New password').fill(password)
  await page.getByRole('button', { name: 'Save password' }).click()
  await expect(h1(page)).toHaveText('Your password is saved')
}

test('[FR-53] Ben signs in with email and password, Carla also with a code or a backup code; a second device ends the first; after 1 hour without use and after 12 hours in any case Ben signs in again', async ({ visit }) => {
  await newSystem('2027-07-05 08:00')
  const carla = await atDoor(visit, await ownerLink())
  const { code: next, backupCodes } = await connectApp(carla)
  await signIn(carla, 'Carla')
  await expect(code(carla)).toBeVisible()
  await isOut(carla)
  await code(carla).fill(await next())
  await carla.getByRole('button', { name: 'Sign in' }).click()
  await isIn(carla, 'Carla')
  const againWithBackupCode = async () => {
    await carla.getByRole('button', { name: 'Sign out' }).click()
    await isOut(carla)
    await signInWithCode(carla, backupCodes[0])
  }
  await againWithBackupCode()
  await isIn(carla, 'Carla')
  await againWithBackupCode() // each one works once
  await expect(carla.getByText('This code is not right, or it was used already.')).toBeVisible()
  await isOut(carla)

  await setClock('2027-07-05 09:00', false)
  const first = await atDesk(visit)
  const ben = await atDesk(visit, 'Ben', '/staff/bookings')
  await first.goto('/staff/bookings')
  await isOut(first)

  // The desk lies open and asks for news every 5 seconds, which is no use of it.
  await ben.goto('/staff')
  await isIn(ben, 'Ben')
  await setClock('2027-07-05 09:59:59', false)
  await ben.goto('/staff')
  await isIn(ben, 'Ben')
  await setClock('2027-07-05 10:00', false)
  await ben.goto('/staff')
  await isOut(ben)

  await setClock('2027-07-06 08:00', false)
  await signIn(ben, 'Ben')
  await isIn(ben, 'Ben')
  const works = async () => {
    await ben.goto('/staff/bookings')
    await expect(ben.getByRole('heading', { name: 'No bookings here' })).toBeVisible()
  }
  for (let minutes = 50; minutes < 12 * 60; minutes += 50) {
    await moveClock(new Date(Date.parse(momentIn('2027-07-06 08:00')) + minutes * 60_000).toISOString(), false)
    await works()
  }
  await setClock('2027-07-06 19:59:59', false)
  await works()
  await setClock('2027-07-06 20:00', false)
  await ben.goto('/staff/bookings')
  await isOut(ben)
})

test('[FR-54] the fifth wrong password locks the account for 15 minutes; on day 30 a new one is asked for; a forgotten one is reset through the email link, for the owner only together with a code or a backup code', async ({ visit }) => {
  await newSystem('2027-07-08 08:00')
  const carla = await atDoor(visit, await ownerLink())
  const { code: next, backupCodes } = await connectApp(carla)

  await setClock('2027-07-08 09:00', false)
  const ben = await atDoor(visit)
  for (const said of [WRONG, WRONG, WRONG, WRONG, LOCKED]) {
    await signIn(ben, 'Ben', 'not the right one')
    await expect(ben.getByRole('alert')).toHaveText(said)
    await ben.reload()
  }
  await setClock('2027-07-08 09:14:59', false)
  await signIn(ben, 'Ben')
  await expect(ben.getByRole('alert')).toHaveText(LOCKED)
  await setClock('2027-07-08 09:15', false)
  await ben.reload()
  await signIn(ben, 'Ben')
  await isIn(ben, 'Ben')

  await ben.getByRole('button', { name: 'Sign out' }).click()
  await isOut(ben)
  await forgets(ben, 'Ben')
  await ben.goto(await emailedLink('Ben'))
  await choosesPassword(ben, NEW)
  await ben.getByRole('link', { name: 'Go to sign in' }).click()
  await signIn(ben, 'Ben')
  await expect(ben.getByRole('alert')).toHaveText(WRONG)
  await signIn(ben, 'Ben', NEW)
  await isIn(ben, 'Ben')

  // the email alone does not make anybody the owner
  await forgets(carla, 'Carla')
  await carla.goto(await emailedLink('Carla'))
  await carla.getByLabel('New password').fill(NEW)
  await carla.getByRole('button', { name: 'Save password' }).click()
  await expect(carla.getByText('Type the 6 digits from your authenticator app, or a backup code.')).toBeVisible()
  await code(carla).fill('000000')
  await carla.getByRole('button', { name: 'Save password' }).click()
  await expect(carla.getByText('This code is not right, or it was used already. Wait for the next one')).toBeVisible()
  await expect(h1(carla)).toHaveText('Choose a password')
  await code(carla).fill(await next())
  await choosesPassword(carla, NEW)

  await setClock('2027-07-08 09:20', false)
  await forgets(carla, 'Carla')
  await carla.goto(await emailedLink('Carla', 2))
  await code(carla).fill(backupCodes[0])
  await choosesPassword(carla, PASSWORD)
  await carla.getByRole('link', { name: 'Go to sign in' }).click()
  await signIn(carla, 'Carla', NEW)
  await expect(carla.getByRole('alert')).toHaveText(WRONG)
  await signIn(carla, 'Carla')
  await expect(code(carla)).toBeVisible()

  // Ben's is of 8 July: 6 August is day 29
  await setClock('2027-08-06 23:00', false)
  await ben.goto('/staff/sign-in')
  await signIn(ben, 'Ben', NEW)
  await isIn(ben, 'Ben')
  await setClock('2027-08-07 00:30', false)
  await ben.goto('/staff/sign-in')
  await signIn(ben, 'Ben', NEW)
  await expect(h1(ben)).toHaveText('Choose a new password')
  await expect(ben.getByText('Your password is 30 days old. Choose a new one to go on.')).toBeVisible()
  await ben.goto('/staff')
  await expect(h1(ben)).toHaveText('Choose a new password')
  await ben.getByLabel('Password until now').fill(NEW)
  await choosesPassword(ben, `${NEW}, the third`)
  await ben.getByRole('link', { name: 'Go to the desk' }).click()
  await isIn(ben, 'Ben')
})

test('[FR-51] Ben is signed in and Carla switches him off: his next click is refused', async ({ visit }) => {
  await newSystem('2027-07-09 08:00')
  const ben = await atDesk(visit, 'Ben', '/staff/bookings')
  await expect(h1(ben)).toHaveText('Bookings')
  const carla = await asOwner(visit, '/staff/settings?part=staff')
  await carla.page.getByRole('button', { name: 'Change Ben' }).click()
  await carla.page.getByLabel('This person can sign in').uncheck()
  await pressWithCode(carla, 'Save person')
  await expect(carla.page.getByText('The person is saved.')).toBeVisible()

  await ben.getByRole('link', { name: 'To settle' }).click()
  await isOut(ben)
  await signIn(ben, 'Ben')
  await expect(ben.getByRole('alert')).toHaveText(WRONG)
})

test('[SC-10] a new clerk gets a link and uses the desk the same day; forgets the password and gets a new link, and the old password stops working; is switched off and stopped at once on every device, while the old approvals keep the name', async ({ visit }) => {
  await newSystem('2027-07-09 09:00')
  const { page: ana } = await paysOnline(visit, 'Ana Reyes', '2027-07-09 19:00', { court: 2 })
  const carla = await asOwner(visit, '/staff/settings?part=staff')
  await carla.page.getByRole('button', { name: 'Add a person' }).click()
  await carla.page.getByLabel('Name', { exact: true }).fill('Leo')
  await carla.page.getByLabel('Email', { exact: true }).fill('leo@example.com')
  await pressWithCode(carla, 'Send invitation')
  await expect(carla.page.getByText('The invitation is on its way.')).toBeVisible()

  const leo = await atDoor(visit, await emailedLink('Leo'))
  await choosesPassword(leo, PASSWORD)
  await leo.getByRole('link', { name: 'Go to sign in' }).click()
  await signIn(leo, 'Leo')
  await isIn(leo, 'Leo')
  await approve(leo, 'Ana Reyes')
  await expect(payment(leo)).toContainText('Approved: Ana Reyes')
  await expect(h1(ana)).toHaveText('Court 2 is yours')

  const atHome = await atDoor(visit)
  await forgets(atHome, 'Leo')
  await atHome.goto(await emailedLink('Leo', 2))
  await choosesPassword(atHome, NEW)
  await leo.goto('/staff/bookings') // the new password ended the session with the old one
  await isOut(leo)
  await signIn(leo, 'Leo')
  await expect(leo.getByRole('alert')).toHaveText(WRONG)
  await signIn(leo, 'Leo', NEW)
  await isIn(leo, 'Leo')

  await carla.page.getByRole('button', { name: 'Change Leo' }).click()
  await carla.page.getByLabel('This person can sign in').uncheck()
  await pressWithCode(carla, 'Save person')
  await expect(carla.page.getByText('The person is saved.')).toBeVisible()
  await leo.goto('/staff')
  await isOut(leo)
  await atHome.goto('/staff/sign-in')
  for (const device of [leo, atHome]) {
    await signIn(device, 'Leo', NEW)
    await expect(device.getByRole('alert')).toHaveText(WRONG)
  }

  await carla.page.goto(`/staff/bookings/${sql('select code from booking')}`)
  await expect(h1(carla.page)).toHaveText('Ana Reyes')
  await expect(carla.page.getByRole('listitem').filter({ hasText: 'Payment approved' })).toContainText(', Leo')
})

const DAYS = '?from=2027-07-01&to=2027-07-09'
const staff = { name: 'Ramon', email: 'ramon@example.com', role: 'owner', active: true }
const account = { method: 'gcash', bank_name: null, account_name: 'Somebody Else', account_number: '0917 999 9999', qr_picture_id: null, active: true }
const venue = {
  trade_name: 'Other Courts', public_address: '2 Other Street', phone: '0917 999 9999', email: 'other@example.com', how_to_complain: 'Nowhere at all.', photo_id: null,
  registered_name: 'Other Inc.', registered_address: '2 Other Street', tin: '987654321', branch_code: '00001', certificate_picture_id: null,
}
const bir = { certificate_number: 'AC-1234', certificate_date: '2027-07-01', permit_number: 'PTI-1234', permit_date: '2027-07-01', range_from: 1, range_to: 500, confirm: true }
/** What only the owner may do, each with a form that would count if the owner sent it. That none is missing here shows
 *  the server's own test of the same row, which walks through its whole list of addresses. */
const OWNERS_ACTIONS: [method: string, path: string, form?: object][] = [
  ['GET', '/settings'],
  ['PUT', '/settings/venue', venue],
  ['POST', '/settings/pictures', {}],
  ['POST', '/settings/courts', { name: 'Court 6', active: true }],
  ['PUT', '/settings/courts/1', { name: 'Closed', active: false }],
  ['PUT', '/settings/opening-hours', { days: [{ weekday: 1, opens: 8, closes: 9 }] }],
  ['PUT', '/settings/prices', { weekday: { 8: '1.00' }, weekend: { 8: '1.00' } }],
  ['PUT', '/settings/marked-dates', { dates: [{ day: '2027-07-12', note: 'Made up' }] }],
  ['POST', '/settings/accounts', account],
  ['PUT', '/settings/accounts/1', account],
  ['POST', '/settings/staff', staff],
  ['PUT', '/settings/staff/1', { ...staff, name: 'Ben', email: 'ben@example.com' }],
  ['POST', '/settings/staff/2/invite'],
  ['POST', '/setup/finish'],
  ['GET', '/log'],
  ['POST', '/privacy/find', { email: 'ana@example.com' }],
  ['POST', '/privacy/delete', { email: 'ana@example.com' }],
  ['GET', '/bir'],
  ['PUT', '/bir', bir],
  ['GET', '/bir/samples/invoice.pdf'],
  ['GET', '/bir/samples/credit-memo.pdf'],
  ['GET', '/bir/samples/payment-receipt.pdf'],
  ['GET', '/success?period=month'],
  ...['sales', 'discounts', 'bookings', 'payments', 'log'].map((list): [string, string] => ['GET', `/downloads/${list}.csv${DAYS}`]),
  ['GET', `/downloads/sales.pdf${DAYS}`],
  ['POST', '/downloads/everything'],
  ['GET', '/downloads/everything.zip'],
  ['POST', '/bookings/CODE/reverse', { reason: 'Made up' }],
  ['POST', '/bookings/CODE/correct-invoice', { name: 'Somebody Else', company: null, reason: 'Made up' }],
]

/** One line for each table with everything that stands in it, except what the program does by itself all the time. */
const everything = () =>
  sql(`select table_name, md5(query_to_xml(format('select * from %I t order by t::text', table_name), true, true, '')::text)
    from information_schema.tables where table_schema = 'public' and table_type = 'BASE TABLE' and table_name not in ('session', 'job_run') order by 1`)

test('[FR-52] with the session of a clerk every action of the owner is called directly: each is refused, and nothing changes', async ({ visit }) => {
  await newSystem('2027-07-09 08:00')
  const { page: ana, person } = await paysOnline(visit, 'Ana Reyes', '2027-07-09 19:00', { court: 2 })
  await hold(await visit(bookAddress('2027-07-09 20:00', 3)))
  const ben = await atDesk(visit)
  await approve(ben, 'Ana Reyes')
  await expect(h1(ana)).toHaveText('Court 2 is yours')
  const ways = OWNERS_ACTIONS.map(([method, path, form]) => ({ method, path: `/api/staff${path.replace('CODE', sql("select code from booking where state = 'confirmed'"))}`, form }))

  // the emails and the papers of the approval are written in the background
  await expect.poll(async () => (await outbox(person.email)).length).toBe(2)
  await expect.poll(() => sql("select count(*) from email where state = 'waiting'")).toBe('0')
  const before = everything()
  const answers = await ben.evaluate(
    (all) =>
      Promise.all(
        all.map(async ({ method, path, form }) => {
          const headers = { 'idempotency-key': crypto.randomUUID(), 'second-step': '123456', ...(form && { 'content-type': 'application/json' }) }
          const answer = await fetch(path, { method, headers, body: form && JSON.stringify(form) })
          return `${method} ${path}: ${answer.status} ${(await answer.json()).message}`
        }),
      ),
    ways,
  )
  expect(answers).toEqual(ways.map(({ method, path }) => `${method} ${path}: 403 Only the owner can do this.`))
  expect(everything()).toBe(before)
  await ben.goto('/staff/settings')
  await expect(ben.getByRole('heading', { name: 'Only the owner can open this page' })).toBeVisible()
})
