import { existsSync, readFileSync } from 'node:fs'
import { expect, h1, linkIn, subjects, test } from './players'
import { command, fillVenue, newSystem, otherDatabase, outbox, report, restart, sql } from './program'
import { approve, atDesk, connectApp, inQueue, payment, paysOnline, signIn, signInWithCode, type Visit } from './staff'

// One program, two venues, each with an address and a database of its own. 3 and 4 November 2027 belong to this file.
// Browsers find every name that ends in .localhost on this computer.

const first = process.env.PUBLIC_URL ?? 'http://localhost:8080'
const second = first.replace('localhost', 'second.localhost')
const NAME = `venue_${new URL(second).host.replace(/\W/g, '_')}`
const its = (text: string) => sql(text, otherDatabase(NAME))

const addSecond = () => command('add-venue', '--address', second, '--name', 'Carla', '--email', 'carla@example.com')
const root = new URL('../../', import.meta.url)

test('[FR-64] the command adds a venue: after a restart it starts empty at its own address, its owner gets in with the link, and the first venue keeps its bookings', async ({ visit }) => {
  await newSystem('2027-11-03 17:00')
  await paysOnline(visit, 'Ana Before', '2027-11-03 20:00', { court: 2 })
  const nobody = await visit(second)
  await expect(nobody.getByText('There is no venue at this address.')).toBeVisible()

  await addSecond()
  const link = (await addSecond()).match(/http\S+\/staff\/password#[\w-]+/)![0] // a second time changes nothing but the link
  expect(link.startsWith(`${second}/`), link).toBe(true)
  await expect(command('owner', '--venue', 'http://third.localhost:8080', '--name', 'Eva', '--email', 'eva@example.com')).rejects.toThrow('There is no venue at')
  await restart()

  await expect(h1(await visit(second))).toHaveText('Booking is not open yet')
  const carla = await visit(link)
  await carla.setViewportSize({ width: 1280, height: 800 })
  const { code } = await connectApp(carla)
  await signInWithCode(carla, await code())
  await expect(h1(carla)).toHaveText('First-day setup')
  expect(new URL(carla.url()).origin).toBe(second)

  await expect(inQueue(await atDesk(visit), 'Ana Before')).toHaveCount(1)
  expect(its('select count(*) from booking')).toBe('0')
})

test('[FR-63, NFR-32] the same hour is sold at two venues: each has its own queue, sign-in, invoices, emails and copies, and a private link of one opens nothing at the other', async ({ visit }) => {
  await newSystem('2027-11-04 17:00')
  sql(`drop database if exists ${NAME} with (force)`)
  // As after an "add-venue" that was cut off: the next new version makes the database and its tables.
  sql(`insert into other_venue (database, address) values ('${NAME}', '${second}')`)
  await command('migrate')
  fillVenue(otherDatabase(NAME))
  its("update venue set trade_name = 'South Courts', email = 'south@example.com'")
  await restart()
  const there: Visit = (address = '/') => visit(second + address)

  const north = await paysOnline(visit, 'Ana North', '2027-11-04 20:00', { court: 2 })
  const south = await paysOnline(there, 'Ana South', '2027-11-04 20:00', { court: 2 })

  // One browser, both venues: signed in at the first, Ben is still a stranger at the second.
  const ben = await atDesk(visit)
  const other = await ben.context().newPage()
  await other.goto(`${second}/staff`)
  await expect(h1(other)).toHaveText('Sign in')
  await signIn(other, 'Ben')
  for (const [page, mine, theirs] of [[ben, 'Ana North', 'Ana South'], [other, 'Ana South', 'Ana North']] as const) {
    await expect(inQueue(page, mine)).toHaveCount(1)
    await expect(inQueue(page, theirs)).toHaveCount(0)
    await approve(page, mine)
    await expect(payment(page)).toContainText(`Approved: ${mine}`)
  }

  // The same booking code or staff number means nothing at the other address.
  const mails = { north: await sentTo(north.person.email), south: await sentTo(south.person.email) }
  expect([mails.north.from, mails.south.from]).toEqual(['Test Courts <courts@example.com>', '"South Courts" <courts@example.com>'])
  expect(mails.south.reply_to).toBe('south@example.com')
  const links = [linkIn(mails.north), linkIn(mails.south)]
  expect(links.map((link) => new URL(link).origin)).toEqual([first, second])
  await expect(h1(await visit(links[1]))).toHaveText('Court 2 is yours')
  await expect(h1(await visit(links[1].replace(second, first)))).not.toHaveText('Court 2 is yours')
  await expect(h1(await visit(links[0].replace(first, second)))).not.toHaveText('Court 2 is yours')

  // Resend calls one address for all of them.
  await report(mails.south, 'email.bounced')
  const bounced = "select count(*) from email where state = 'did_not_arrive'"
  await expect.poll(() => [sql(bounced), its(bounced)]).toEqual(['0', '1'])

  await expect.poll(() => existsSync(new URL(`results/outside/${NAME}/hourly`, root)), 'copies of the second venue').toBe(true)
  await command('check', 'emails', '--venue', second)
  expect(readFileSync(new URL('results/app/app.log', root), 'utf8')).toContain(`"venue":"${NAME}"`)
})

/** The email after the approval. */
async function sentTo(email: string) {
  await expect.poll(async () => (await subjects(email)).length, `emails to ${email}`).toBe(2)
  return (await outbox(email))[1]
}
