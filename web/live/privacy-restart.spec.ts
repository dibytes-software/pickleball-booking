import { existsSync } from 'node:fs'
import { bookingCode, expect, h1, linkIn, test } from './players'
import { newSystem, outbox, putInPlace, restart } from './program'
import { approve, asOwner, atDesk, PASSWORD, paysOnline, pressWithCode } from './staff'

/** The program of the last green run on main, from the cache of the drills. */
const BEFORE = 'before/pickleball-booking'

test('[persist-across-restart] a booking, a price and a new clerk made on the screens are still there after the program and the database were restarted, and after a new version was put in place', async ({ visit }) => {
  test.skip(!existsSync(new URL(`../../${BEFORE}`, import.meta.url)), 'no version before in the cache')
  test.slow() // a new system, a restart of everything, two changes of the version
  await newSystem('2027-08-24 10:00') // a Tuesday

  // a new price
  const carla = await asOwner(visit, '/staff/settings?part=prices')
  const { page } = carla
  await page.getByLabel('Weekdays from 7 PM, price in pesos').fill('420')
  await page.getByRole('button', { name: 'Save prices' }).click()
  await expect(page.getByText('Saved.', { exact: true })).toBeVisible()

  // a new clerk, who chooses a password with the link from the email
  await page.goto('/staff/settings?part=staff')
  await page.getByRole('button', { name: 'Add a person' }).click()
  await page.getByLabel('Name', { exact: true }).fill('Leo')
  await page.getByLabel('Email').fill('leo@example.com')
  await pressWithCode(carla, 'Send invitation')
  await expect(page.getByText('The invitation is on its way.')).toBeVisible()
  await expect.poll(() => outbox('leo@example.com')).toHaveLength(1)
  const leos = await visit(linkIn((await outbox('leo@example.com'))[0]))
  await leos.getByLabel('New password').fill(PASSWORD)
  await leos.getByRole('button', { name: 'Save password' }).click()
  await expect(h1(leos)).toHaveText('Your password is saved')

  // a booking at the new price, approved by the new clerk
  const { page: ana, person } = await paysOnline(visit, 'Ana Torres', '2027-08-24 19:00', { court: 2 })
  await approve(await atDesk(visit, 'Leo'), person.name, '420')
  await expect(h1(ana)).toHaveText('Court 2 is yours')
  const code = await bookingCode(ana)

  const allIsThere = async () => {
    const seven = (await visit()).getByRole('group', { name: '₱420 an hour' }).getByRole('button')
    await expect(seven).toHaveText(['7PM4 free'])
    await ana.reload()
    await expect(h1(ana)).toHaveText('Court 2 is yours')
    const leo = await atDesk(visit, 'Leo', `/staff/bookings/${code}`)
    await expect(leo.getByRole('main')).toContainText(`${code}, Court 2, Tue 24 Aug, 7 to 8 PM, ₱420.00`)
    await expect(leo.getByRole('main')).toContainText('Approved by Leo, ')
  }
  await allIsThere()
  await restart({ database: true })
  await allIsThere()
  // The version before runs on this database for a moment, and then this one is put in its place, as in an update.
  const version = await putInPlace(BEFORE)
  await putInPlace(version)
  await allIsThere()
})
