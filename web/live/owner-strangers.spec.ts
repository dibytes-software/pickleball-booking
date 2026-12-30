import { bookAddress, expect, fillProof, h1, hold, holdButton, hour, proofButton, someone, test, typeDetails } from './players'
import { newSystem, sql } from './program'
import { paysOnline } from './staff'

// Monday 12 July 2027, on a new system with the test venue and the limits of the live site.

const linkOf = (address: string) => address.slice(address.indexOf('#') + 1)

test('[SC-11] a stranger with an edited link gets "Not found" instead of a booking or a screenshot; a huge file and a program named photo.jpg are refused; nobody holds every court without paying', async ({ visit }) => {
  await newSystem('2027-07-12 17:00', { limits: 1 })
  const { page: ana } = await paysOnline(visit, 'Ana Reyes', '2027-07-12 19:00', { court: 2 })
  const leo = await visit(bookAddress('2027-07-12 20:00', 3))
  await hold(leo)
  const [hers, his] = [linkOf(ana.url()), linkOf(leo.url())]
  const [code, secret] = hers.split('.')

  // 1. Her link opens her booking anywhere. With one sign changed, or with the secret of his own link, it opens nothing.
  await expect(h1(await visit(`/booking#${hers}`))).toHaveText("We're checking your payment")
  const stranger = await visit()
  const nothing = { status: 404, message: 'Not found' }
  for (const edited of [`${code}.${secret.startsWith('A') ? 'B' : 'A'}${secret.slice(1)}`, `${code}.${his.split('.')[1]}`, code]) {
    const asked = stranger.waitForResponse('**/api/booking')
    await stranger.goto(`/booking#${edited}`)
    const answer = await asked
    expect({ status: answer.status(), message: (await answer.json()).message }).toEqual(nothing)
    await expect(h1(stranger)).toHaveText('We cannot find this booking')
    await expect(stranger.getByRole('main')).not.toContainText(/Ana|Court 2|₱/)
  }
  // The picture link that everybody gets shows the QR code of the venue, and never what a player sent.
  const pictures = '/api/pictures/'
  expect((await stranger.goto(`${pictures}00000000-0000-7000-8000-000000000002`))?.headers()['content-type']).toBe('image/jpeg')
  const payment = sql('select payment_id from screenshot')
  for (const edited of ['00000000-0000-7000-8000-000000000003', payment]) {
    expect((await stranger.goto(pictures + edited))?.status()).toBe(404)
    await expect(stranger.locator('body')).toContainText('Not found')
  }
  // The address that the staff's pages use says the same about a payment that is there and one that is not.
  for (const id of [payment, '00000000-0000-7000-8000-000000000003']) {
    expect((await stranger.goto(`/api/staff/payments/${id}/picture`))?.status()).toBe(401)
    await expect(stranger.locator('body')).toContainText('Please sign in.')
  }

  // 2. On the page, and past the page straight to the server.
  const proof = leo.getByRole('form', { name: 'Proof of your payment' })
  const sends = async (name: string, mimeType: string, buffer: Buffer) => {
    await leo.getByLabel('Add your screenshot').setInputFiles({ name, mimeType, buffer })
    await proofButton(leo).click()
  }
  await leo.getByLabel('Reference number').fill('5021 334 771209')
  await sends('huge.png', 'image/png', Buffer.alloc(20 * 1024 * 1024))
  await expect(proof).toContainText('This picture is larger than 10 MB. Take a new screenshot and add that one.')
  await sends('photo.jpg', 'image/jpeg', Buffer.from('MZ\x90\0 This program cannot be run in DOS mode.', 'latin1'))
  await expect(proof).toContainText('This is not a JPG, PNG or WebP picture. Send one of these.')
  const straight = await leo.evaluate(async (link) => {
    const body = new FormData()
    body.set('method', 'gcash')
    body.set('reference_number', '5021334771209')
    body.set('picture', new File([new Uint8Array(10 * 1024 * 1024 + 1)], 'huge.png', { type: 'image/png' }))
    const headers = { authorization: `Booking ${link}`, 'idempotency-key': crypto.randomUUID() }
    const answer = await fetch('/api/booking/proof', { method: 'POST', headers, body })
    return { status: answer.status, picture: (await answer.json()).fields.picture }
  }, his)
  expect(straight).toEqual({ status: 400, picture: 'This file is larger than 10 MB. Send a smaller picture.' })
  expect(sql('select count(*) from screenshot')).toBe('1') // Ana's
  await fillProof(leo)
  await proofButton(leo).click()
  await expect(h1(leo)).toHaveText("We're checking your payment")

  // 3. One internet connection, each time with another name, email and mobile number.
  const greedy = await visit()
  for (const [time, court] of [['21:00', 1], ['21:00', 2], ['21:00', 3], ['21:00', 4], ['21:00', 5], ['22:00', 1]] as const) {
    await greedy.goto(bookAddress(`2027-07-12 ${time}`, court))
    await hold(greedy)
  }
  await greedy.goto(bookAddress('2027-07-12 22:00', 2))
  await typeDetails(greedy, someone('Leo'))
  await holdButton(greedy).click()
  await expect(greedy.getByRole('alert')).toHaveText('Too many unpaid holds from this internet connection. Send proof for one of them, or wait until one runs out.')
  const mia = await visit()
  await expect(hour(mia, '10 PM')).toContainText('4 free')
  await mia.goto(bookAddress('2027-07-12 22:00', 2))
  await hold(mia, someone('Mia'))
})
