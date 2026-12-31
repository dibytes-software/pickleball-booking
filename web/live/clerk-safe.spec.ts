import type { Response } from '@playwright/test'
import { expect, test } from './players'
import { setClock, sql } from './program'
import { atDesk, inQueue, paysOnline } from './staff'

// 7 May 2027 belongs to this file.

test('[NFR-20] headers on every answer, nothing from other companies, a cookie that no script and no other site can use, and a forged approval that changes nothing', async ({ visit }) => {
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

  // Ben opens another website, and that one sends a form to ours. His browser keeps the cookie back.
  const payment = sql("select p.id from payment p join booking b on b.id = p.booking_id where b.name = 'Ana Cinco'")
  const approval = `${site}/api/staff/payments/${payment}/approve`
  const other = await ben.context().newPage()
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
