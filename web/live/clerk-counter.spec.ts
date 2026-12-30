import { bookAddress, chooseHours, expect, h1, hold, holdButton, hour, someone, test, typeDetails } from './players'
import { outbox, setClock } from './program'
import { atDesk, buysOnline, scanned, walkIn } from './staff'

// 10 to 14 May 2027, Monday to Friday, belong to this file.

test('[FR-23, SC-4] Court 1, 3 to 4 PM, paid in cash is confirmed at once, and nobody can take it online; its code opens the booking on the phone; when Ana was a second faster, Ben is refused and sees the free courts', async ({ visit }) => {
  await setClock('2027-05-10 14:58')
  const three = '2027-05-10 15:00'
  const mia = await visit(bookAddress(three, 1))
  await typeDetails(mia, someone('Mia'))
  const ben = await atDesk(visit)
  const panel = await walkIn(ben, { name: 'Leo Vier', hours: ['3 PM'], court: 1 })
  await panel.getByRole('button', { name: '₱300.00 is paid, book Court 1, 3 to 4 PM' }).click()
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
  await late.getByRole('button', { name: '₱300.00 is paid, book Court 2, 3 to 4 PM' }).click()
  await expect(late.getByRole('alert')).toHaveText('This time is taken. Free then: Court 3, Court 4, Court 5.')
  await expect(ben.getByRole('dialog', { name: 'Ramon Vier is booked' })).toHaveCount(0)
})

test("[FR-30] the network is cut at 5:12 PM: the desk says so, still shows tonight's courts, and its buttons are off until the connection is back", async ({ visit }) => {
  await setClock('2027-05-11 17:11')
  const ben = await atDesk(visit)
  await buysOnline(visit, ben, 'Ana Vier', '2027-05-11 19:00', { court: 2 })
  const tonight = ben.getByRole('list', { name: 'Court 2' }).getByRole('link', { name: 'Ana Vier' })
  const old = ben.getByText('No connection. Last updated 5:12 PM.')
  const button = ben.getByRole('button', { name: 'Add a walk-in' })
  await setClock('2027-05-11 17:12')
  await ben.waitForResponse('**/api/staff/desk*')
  await expect(tonight).toContainText('Paid')

  await ben.context().setOffline(true)
  await expect(old).toBeVisible()
  await ben.clock.fastForward('20:00')
  await expect(old).toBeVisible()
  await expect(tonight).toContainText('Paid')
  await expect(button).toBeDisabled()
  await expect(ben.getByRole('button', { name: 'Block courts' })).toBeDisabled()

  await ben.context().setOffline(false)
  await expect(old).toHaveCount(0)
  await expect(button).toBeEnabled()
})

test('[FR-58] opening is at 6 AM: at 5 AM everybody who works here gets every booking of the day in order of time', async ({ visit }) => {
  await setClock('2027-05-12 17:00')
  const ben = await atDesk(visit)
  const day = (time: string) => `2027-05-13 ${time}`
  const leo = await buysOnline(visit, ben, 'Leo Morgen', day('19:00'), { court: 3, hours: 2, arrived: '800' })
  const mia = await buysOnline(visit, ben, 'Mia Morgen', day('07:00'), { court: 1, arrived: '300' })
  const ana = await buysOnline(visit, ben, 'Ana Morgen', day('19:00'), { court: 2 })
  await buysOnline(visit, ben, 'Ramon Morgen', '2027-05-14 07:00', { court: 1, arrived: '300' })

  const lists = async (to = '') => (await outbox(to)).filter(({ subject }) => subject === "Today's bookings, Thu 13 May")
  await setClock(day('04:59:59'), false)
  await ben.waitForTimeout(7000) // the program looks every 5 seconds
  expect(await lists()).toEqual([])
  await setClock(day('05:00'), false)
  for (const name of ['ben', 'mia', 'carla']) {
    await expect.poll(async () => (await lists(`${name}@example.com`)).length, { timeout: 15_000 }).toBe(1)
    const [{ text = '' }] = await lists(`${name}@example.com`)
    expect(text.split('\n').filter((line) => /^Court \d/.test(line))).toEqual([
      `Court 1, 7 to 8 AM, Mia Morgen, ${mia.code}`,
      `Court 2, 7 to 8 PM, Ana Morgen, ${ana.code}`,
      `Court 3, 7 to 9 PM, Leo Morgen, ${leo.code}`,
    ])
  }
})
