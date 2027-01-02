import { existsSync, readFileSync } from 'node:fs'
import { expect, h1, linkIn, subjects, test } from './players'
import { command, fillVenue, newSystem, otherDatabase, outbox, report, sql } from './program'
import { approve, asOwner, atDesk, connectApp, inQueue, payment, paysOnline, pressWithCode, signIn, signInWithCode, type Visit } from './staff'

// One program, two venues, each with an address and a database of its own. 3 and 4 November 2027 belong to this file.
// Browsers find every name that ends in .localhost on this computer.

const first = process.env.PUBLIC_URL ?? 'http://localhost:8080'
const second = first.replace('localhost', 'second.localhost')
const at = new URL(second).host
const root = new URL('../../', import.meta.url)
const linesOf = (venue: string) => readFileSync(new URL('results/app/app.log', root), 'utf8').split(`"venue":"${venue}"`).length

test('[FR-64, FR-65] the owner adds a venue on a page: within seconds it starts empty at its own address, without a restart, its owner gets in with the link, and the first venue keeps its bookings', async ({ visit }) => {
  await newSystem('2027-11-03 17:00', { places: 2 })
  await paysOnline(visit, 'Ana Before', '2027-11-03 20:00', { court: 2 })

  const owner = await asOwner(visit, '/staff/settings')
  const { page } = owner
  await page.getByRole('link', { name: 'Venues for others' }).click()
  await expect(h1(page)).toHaveText('Venues')
  const typesOwner = async () => {
    await page.getByLabel('Name of its owner').fill('Carla')
    await page.getByLabel('Email of its owner').fill('carla@example.com')
  }
  const link = () => page.locator('.copy').filter({ hasText: 'Link for its owner' }).locator('div > span').last().innerText()

  await page.getByLabel('Address').fill('Second')
  await expect(page.getByText(`Players open ${at}.`)).toBeVisible()
  await typesOwner()
  await pressWithCode(owner, 'Add this venue')
  await expect(page.getByText(`${at} is ready for its setup.`)).toBeVisible()
  const lost = await link()
  expect(lost.startsWith(`${second}/staff/password#`), lost).toBe(true)

  // The link got lost. And there was room for one venue only.
  await page.getByRole('button', { name: 'Add another venue' }).click()
  await expect(page.getByRole('heading', { name: 'Every place is taken' })).toBeVisible()
  await page.getByRole('button', { name: `New link for ${at}` }).click()
  await typesOwner()
  await pressWithCode(owner, 'Make a new link')
  await expect(page.getByText(`${at} is ready for its setup.`)).toBeVisible()
  const invited = await link()
  await expect(h1(await visit(lost))).toHaveText('This link has ended')

  await expect(h1(await visit(second))).toHaveText('This venue is being set up')
  const nobody = await visit(first.replace('localhost', 'third.localhost'))
  await expect(nobody.getByText('There is no venue at this address.')).toBeVisible()
  const carla = await visit(invited)
  await carla.setViewportSize({ width: 1280, height: 800 })
  const { code } = await connectApp(carla)
  await signInWithCode(carla, await code())
  await expect(h1(carla)).toHaveText('First-day setup')
  expect(new URL(carla.url()).origin).toBe(second)
  await carla.goto(`${second}/staff/venues`) // only the first venue has this page
  await expect(carla).toHaveURL(`${second}/staff`)

  await page.reload()
  await expect(page.getByRole('listitem').filter({ hasText: at })).toContainText('Being set up')
  await expect(inQueue(await atDesk(visit), 'Ana Before')).toHaveCount(1)
  expect(sql('select count(*) from booking', otherDatabase(sql('select database from other_venue')))).toBe('0')
})

test('[FR-63, NFR-32] the same hour is sold at two venues: each has its own queue, sign-in, papers, emails and copies, and a private link of one opens nothing at the other', async ({ visit }) => {
  await newSystem('2027-11-04 17:00', { places: 2 })
  // What the page does, without an owner: the test venue has its own people.
  const name = sql(`select open_venue('${second}')`)
  const its = (text: string) => sql(text, otherDatabase(name))
  fillVenue(otherDatabase(name))
  its("update venue set trade_name = 'South Courts', email = 'south@example.com'")
  const there: Visit = (address = '/') => visit(second + address)
  // until then the first venue answers here, as an only one does at every address
  await expect(async () => expect((await there()).getByText('South Courts').first()).toBeVisible({ timeout: 2000 })).toPass()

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
  const papers = 'select count(*) from sales_document'
  expect([sql(papers), its(papers)]).toEqual(['1', '1'])

  // The same booking code or staff number means nothing at the other address.
  const mails = { north: await sentTo(north.person.email), south: await sentTo(south.person.email) }
  expect([mails.north.from, mails.south.from]).toEqual(['Test Courts <courts@example.com>', `"South Courts, ${at}" <courts@example.com>`])
  expect(mails.south.reply_to).toBe('south@example.com')
  const links = [linkIn(mails.north), linkIn(mails.south)]
  expect(links.map((link) => new URL(link).origin)).toEqual([first, second])
  await expect(h1(await visit(links[1]))).toHaveText('Court 2 is yours')
  await expect(h1(await visit(links[1].replace(second, first)))).toHaveText('We cannot find this booking')
  await expect(h1(await visit(links[0].replace(first, second)))).toHaveText('We cannot find this booking')

  // Resend calls one address for all of them.
  await report(mails.south, 'email.bounced')
  const bounced = "select count(*) from email where state = 'did_not_arrive'"
  await expect.poll(() => [sql(bounced), its(bounced)]).toEqual(['0', '1'])

  await expect.poll(() => existsSync(new URL(`results/outside/${name}/hourly`, root)), 'copies of the second venue').toBe(true)
  await command('check', 'emails', '--venue', second)
  expect(linesOf(name), 'lines in the log that name the second venue').toBeGreaterThan(1)
})

/** The email after the approval. */
async function sentTo(email: string) {
  await expect.poll(async () => (await subjects(email)).length, `emails to ${email}`).toBe(2)
  return (await outbox(email))[1]
}
