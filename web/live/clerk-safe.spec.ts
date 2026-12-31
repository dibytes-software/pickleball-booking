import type { Response } from '@playwright/test'
import { card } from './desk'
import { expect, h1, test } from './players'
import { setClock, sql, standIns } from './program'
import { asOwner, atDesk, chooseReason, inQueue, paysOnline, rejectButton } from './staff'

// 7 May 2027 belongs to this file.

test('[NFR-20, threat-listen-or-frame] headers on every answer, nothing from other companies, a cookie that no script and no other site can use, no page inside another site, and a forged approval that changes nothing', async ({ visit }) => {
  await setClock('2027-05-07 17:00')
  await paysOnline(visit, 'Ana Cinco', '2027-05-07 19:00', { court: 2 })
  const ben = await atDesk(visit)
  const site = new URL(ben.url()).origin

  // A route turns the browser's cache off. It keeps answers without Strict-Transport-Security, and ours are asked for here.
  await ben.route('**', (route) => route.continue())
  // The first page may still be storing its files for a lost connection, out of that cache. It is left before we look.
  await ben.goto('about:blank')
  // The program numbers its answers by time. A file that the browser had kept would show a number from before this one.
  const before = (await fetch(`${site}/staff`)).headers.get('x-request-id')!
  const seen: Response[] = []
  ben.on('response', (answer) => seen.push(answer))
  await ben.goto('/staff')
  await expect(inQueue(ben, 'Ana Cinco')).toBeVisible()
  const answered = new Set<string>()
  for (const answer of seen) {
    expect(new URL(answer.url()).origin).toBe(site)
    const headers = await answer.allHeaders()
    if (headers['x-request-id'] > before) answered.add(answer.request().resourceType())
    expect(headers, answer.url()).toMatchObject({
      'content-security-policy': expect.stringMatching(/^default-src 'none'; script-src 'self'; style-src 'self'; .*frame-ancestors 'none'$/),
      'strict-transport-security': 'max-age=31536000; includeSubDomains',
      'x-content-type-options': 'nosniff',
      'x-frame-options': 'DENY',
      'referrer-policy': 'no-referrer',
    })
  }
  expect([...answered]).toEqual(expect.arrayContaining(['document', 'script', 'stylesheet', 'fetch']))
  const plain = await fetch(`${site}/staff`, { headers: { 'x-forwarded-proto': 'http' }, redirect: 'manual' })
  expect(plain.status).toBe(308)

  const cookies = await ben.context().cookies()
  expect(cookies).toHaveLength(1)
  const [cookie] = cookies
  expect(cookie).toMatchObject({ name: '__Host-session', domain: new URL(site).hostname, path: '/', httpOnly: true, secure: true, sameSite: 'Strict' })
  expect(await ben.evaluate(() => document.cookie)).toBe('')

  // Ben opens another website, which shows our desk inside its own page. This one stands on the same computer: a site from
  // the internet may not reach into it at all, whatever our headers say, and that would prove nothing.
  const other = await ben.context().newPage()
  await other.goto(`${standIns}/signals`)
  const framed = other.waitForEvent('requestfailed', (request) => request.url() === `${site}/staff`)
  await other.evaluate((src) => document.body.append(Object.assign(document.createElement('iframe'), { src })), `${site}/staff`)
  expect((await framed).failure()?.errorText).toBe('net::ERR_BLOCKED_BY_RESPONSE')

  // The next one sends a form to ours. His browser keeps the cookie back.
  const payment = sql("select p.id from payment p join booking b on b.id = p.booking_id where b.name = 'Ana Cinco'")
  const approval = `${site}/api/staff/payments/${payment}/approve`
  const form = `<form method="post" enctype="text/plain" action="${approval}"><input name='{"amount_arrived":"400.00","x":"' value='"}'></form>`
  await other.route('http://evil.example/**', (route) => route.fulfill({ contentType: 'text/html', body: form }))
  await other.goto('http://evil.example/')
  const [forged] = await Promise.all([other.waitForResponse(approval), other.evaluate(() => document.forms[0].submit())])
  expect(forged.status()).toBe(403)
  expect((await forged.request().allHeaders()).cookie).toBeUndefined()

  // Even with the cookie the server refuses it, and only because of where it comes from.
  const send = (origin: string) => {
    const headers = { 'content-type': 'application/json', 'idempotency-key': crypto.randomUUID(), cookie: `${cookie.name}=${cookie.value}`, origin }
    return fetch(approval, { method: 'POST', headers, body: JSON.stringify({ amount_arrived: '400.00' }) })
  }
  expect((await send('http://evil.example')).status).toBe(403)
  expect(sql(`select b.state, p.decision is null from booking b join payment p on p.booking_id = b.id where p.id = '${payment}'`)).toBe('to_check|t')
  expect((await send(site)).status).toBe(200)
})

test("[threat-text-as-code] a name and a note with a script in them stand as plain text on the desk, on the player's page, in the record and in the log", async ({ visit }) => {
  const script = "<script>alert(1)</script>'; drop table booking; --"
  const name = `Ana ${script}`
  await setClock('2027-05-07 18:00')
  const { page: ana } = await paysOnline(visit, name, '2027-05-07 20:00', { court: 3 })

  const ben = await atDesk(visit)
  await expect(inQueue(ben, name)).toBeVisible()
  await chooseReason(ben, name, 'other') // looks for the name above the open payment too
  await ben.getByLabel(`What ${name} reads`).fill(script)
  await rejectButton(ben).click()

  await expect(h1(ana)).toHaveText('We could not accept your payment')
  await expect(ana.getByText(script, { exact: true })).toBeVisible()

  await ben.goto(`/staff/bookings/${sql("select code from booking where name like 'Ana <script>%'")}`)
  await expect(h1(ben)).toHaveText(name)
  await expect(card(ben, 'History')).toContainText(script)

  const { page: carla } = await asOwner(visit, '/staff/log')
  await expect(carla.locator('.log li').getByText(`Reason: ${script}`, { exact: true })).toBeVisible()
})
