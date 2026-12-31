import { buysOnline, rain, scanned, subjects, toSettle, walkIn } from './desk'
import { bookAddress, chooseHours, expect, h1, hold, holdButton, hour, someone, test, typeDetails } from './players'
import { outbox, setClock } from './program'
import { atDesk } from './staff'

// 10 to 14 May 2027, Monday to Friday, belong to this file.

test('[FR-23, SC-4] Court 1, 3 to 4 PM, paid in cash is confirmed at once, and nobody can take it online; its code opens the booking on the phone; when Ana was a second faster, Ben is refused and sees the free courts', async ({ visit }) => {
  await setClock('2027-05-10 14:58')
  const three = '2027-05-10 15:00'
  const mia = await visit(bookAddress(three, 1))
  await typeDetails(mia, someone('Mia'))
  const ben = await atDesk(visit)
  const book = await walkIn(ben, { name: 'Leo Vier', hours: ['3 PM'], court: 1 })
  await expect(book).toHaveText('₱300.00 is paid, book Court 1, 3 to 4 PM')
  await book.click()
  const done = ben.getByRole('dialog', { name: 'Leo Vier is booked' })
  await expect(done.getByRole('status')).toHaveText('Court 1, 3 to 4 PM, ₱300.00 paid.')

  // gone from the first page, and refused to somebody who had it open already
  const player = await visit()
  await chooseHours(player, '3 PM')
  await expect(hour(player, '3 PM')).toContainText('4 free')
  await expect(player.getByRole('button', { name: 'Court 2' })).toBeVisible()
  await expect(player.getByRole('button', { name: 'Court 1' })).toHaveCount(0)
  await holdButton(mia).click()
  await expect(mia.getByText('Court 1 at 3 PM is taken')).toBeVisible()

  // Leo has no email address, so his phone reads the code on the counter's screen
  const code = done.getByRole('img', { name: "QR code of the booking's private link" })
  const phone = await visit(await scanned(ben, await code.screenshot()))
  await expect(h1(phone)).toHaveText('Court 1 is yours')
  await expect(phone.getByText('Today, 3 to 4 PM')).toBeVisible()
  await done.getByRole('button', { name: 'Done' }).click()

  // Ben has Court 2 chosen, and his picture of the courts is a second old
  const late = await walkIn(ben, { name: 'Ramon Vier', hours: ['3 PM'], court: 2 })
  await ben.route('**/api/staff/desk*', () => {})
  await hold(await visit(bookAddress(three, 2)), someone('Ana'))
  await late.click()
  const panel = ben.getByRole('dialog', { name: 'Add a walk-in' })
  await expect(panel.getByRole('alert')).toHaveText('This time is taken. Free then: Court 3, Court 4, Court 5.')
})

test("[FR-30, screen-offline-desk] the network is cut at 5:12 PM: the desk says so and still shows tonight's courts, also after a reload, and its buttons are off until the connection is back", async ({ visit }) => {
  await setClock('2027-05-11 17:11')
  const ben = await atDesk(visit)
  await buysOnline(visit, ben, 'Ana Vier', '2027-05-11 19:00', { court: 2 })
  const tonight = ben.getByRole('list', { name: 'Court 2' }).getByRole('link', { name: 'Ana Vier' })
  const old = ben.getByText('No connection. Last updated 5:12 PM.')
  const button = ben.getByRole('button', { name: 'Add a walk-in' })
  await setClock('2027-05-11 17:12')
  await ben.waitForResponse('**/api/staff/desk*')
  await expect(tonight).toContainText('Paid')
  // the browser keeps the page for a reload without a connection
  await expect.poll(() => ben.evaluate(async () => (await caches.match('/media/felt.webp')) !== undefined)).toBe(true)

  await ben.context().setOffline(true)
  await expect(old).toBeVisible()
  await ben.clock.fastForward('20:00')
  for (const reload of [false, true]) {
    if (reload) await ben.reload()
    await expect(old).toBeVisible()
    await expect(tonight).toContainText('Paid')
    await expect(button).toBeDisabled()
    await expect(ben.getByRole('button', { name: 'Block courts' })).toBeDisabled()
  }

  await ben.context().setOffline(false)
  await expect(old).toHaveCount(0)
  await expect(button).toBeEnabled()
})

/** The list of Thursday 13 May, for one person or for everybody. */
const morningLists = async (to = '') => (await outbox(to)).filter(({ subject }) => subject === "Today's bookings, Thu 13 May")

test('[FR-58] opening is at 6 AM: at 5 AM everybody who works here gets every booking of the day in order of time', async ({ visit }) => {
  await setClock('2027-05-12 17:00')
  const ben = await atDesk(visit)
  const leo = await buysOnline(visit, ben, 'Leo Morgen', '2027-05-13 19:00', { court: 3, hours: 2, arrived: '800' })
  const mia = await buysOnline(visit, ben, 'Mia Morgen', '2027-05-13 07:00', { court: 1, arrived: '300' })
  const ana = await buysOnline(visit, ben, 'Ana Morgen', '2027-05-13 19:00', { court: 2 })
  await buysOnline(visit, ben, 'Ramon Morgen', '2027-05-14 07:00', { court: 1, arrived: '300' })

  await setClock('2027-05-13 04:59:59', false)
  await ben.waitForTimeout(7000) // the program looks every 5 seconds
  expect(await morningLists()).toEqual([])
  await setClock('2027-05-13 05:00', false)
  for (const name of ['ben', 'mia', 'carla']) {
    const mine = () => morningLists(`${name}@example.com`)
    await expect.poll(async () => (await mine()).length, `the list for ${name}`).toBe(1)
    const [{ text = '' }] = await mine()
    expect(text.split('\n').filter((line) => /^Court \d/.test(line))).toEqual([
      `Court 1, 7 to 8 AM, Mia Morgen, ${mia.code}`,
      `Court 2, 7 to 8 PM, Ana Morgen, ${ana.code}`,
      `Court 3, 7 to 9 PM, Leo Morgen, ${leo.code}`,
    ])
  }
})

test("[FR-24, FR-22, GV-30, GV-50] rain from 6 PM on Courts 1 to 4: every booking it hits is listed before anything is saved, then the players hear about it, the money stands on To settle and the hours are gone; an unpaid hold ends, and its page says the venue closed the court; without the block they are free again; a week later Leo's entry is still there", async ({ visit }) => {
  await setClock('2027-05-14 12:00')
  const ben = await atDesk(visit)
  const ana = await buysOnline(visit, ben, 'Ana Regen', '2027-05-14 19:00', { court: 1 })
  const leo = await buysOnline(visit, ben, 'Leo Regen', '2027-05-14 18:00', { court: 4 })
  await buysOnline(visit, ben, 'Mia Regen', '2027-05-14 19:00', { court: 5 })
  const unpaid = await visit(bookAddress('2027-05-14 19:00', 2))
  await hold(unpaid, { ...someone('Ramon'), name: 'Ramon Regen' })

  const block = await rain(ben)
  await expect(block.locator('.hit')).toHaveText([
    'Leo RegenCourt 4, 6 to 7 PM₱400.00',
    'Ana RegenCourt 1, 7 to 8 PM₱400.00',
    'Ramon RegenCourt 2, 7 to 8 PM, not paid yet₱0.00',
  ])
  // nothing is saved yet
  await expect(hour(await visit(), '7 PM')).toContainText('2 free')
  await expect(h1(ana.page)).toHaveText('Court 1 is yours')
  await expect(unpaid.getByRole('timer')).toBeVisible()

  await block.getByRole('button', { name: 'Close, and take the hours from 3 bookings' }).click()
  await expect(ben.getByRole('dialog', { name: 'Done' })).toContainText('₱800.00 now stands on To settle.')
  await expect(h1(unpaid)).toHaveText('We closed this court')
  for (const { person } of [ana, leo]) await expect.poll(() => subjects(person.email)).toContain('We closed your court')
  const wet = await visit()
  await expect(hour(wet, '6 PM')).toContainText('1 free')
  await expect(hour(wet, '7 PM')).toContainText('Full') // Mia plays on Court 5
  await ben.goto('/staff/to-settle')
  await expect(toSettle(ben, 'Ana Regen')).toContainText('₱400.00')
  await expect(toSettle(ben, 'Leo Regen')).toContainText('₱400.00')

  await ben.goto('/staff')
  await ben.getByRole('list', { name: 'Court 2' }).getByRole('link', { name: 'Closed: rain' }).click()
  await ben.getByRole('dialog', { name: 'Closed: rain' }).getByRole('button', { name: 'Remove the block' }).click()
  await expect(ben.getByRole('dialog', { name: 'Done' })).toBeVisible()
  const dry = await visit()
  await expect(hour(dry, '6 PM')).toContainText('5 free')
  await expect(hour(dry, '7 PM')).toContainText('4 free')

  await setClock('2027-05-21 13:00')
  const later = await atDesk(visit, 'Ben', '/staff/to-settle')
  await expect(toSettle(later, 'Leo Regen')).toContainText('The venue closed the court.')
  await expect(toSettle(later, 'Leo Regen')).toContainText('Waits 7 days')
})
