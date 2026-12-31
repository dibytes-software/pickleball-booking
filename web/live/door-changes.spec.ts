import { buysOnline, card, emailedCode, invoicesOn, moneyBack, newTime, papers, rain, scan, subjects, toSettle } from './desk'
import { bookAddress, expect, h1, hold, someone, test } from './players'
import { outbox, setClock, sql } from './program'
import { atDesk } from './staff'

// 25 to 29 May 2027, Tuesday to Saturday, belong to this file. The permit is in since 2 March.

test.beforeEach(({ visit }) => invoicesOn(visit))

/** 5,000 paid bookings of the 100 days before 25 May, made the way of ops/test/sales.sql. All names are invented. */
const MANY = `
  create temp table made as
  select i, '2027-05-24'::date - i / 50 as day, 6 + i % 50 / 5 as hour, 1 + i % 5 as court,
    (array['Ana', 'Ben', 'Mia', 'Carla', 'Leo', 'Ramon'])[1 + i % 6] || ' ' || (array['Cruz', 'Santos', 'Reyes', 'Garcia', 'Lim'])[1 + i % 5] as name,
    ('00000000-0000-7000-8000-b' || lpad(i::text, 11, '0'))::uuid as booking, ('00000000-0000-7000-8000-a' || lpad(i::text, 11, '0'))::uuid as payment
  from generate_series(0, 4999) i;
  insert into booking (id, code, link_secret, state, channel, name, email, email_key, mobile, mobile_key, court_id, starts_at, ends_at, play_day,
      listed, before_vat, vat, total, made_at)
    select booking, 'M' || lpad(i::text, 5, '0'), sha256(i::text::bytea), 'confirmed', 'online', name, 'player' || i || '@example.com',
      'player' || i || '@example.com', '0917 555 ' || lpad(i::text, 4, '0'), '63917555' || lpad(i::text, 4, '0'), court,
      (day + make_time(hour, 0, 0)) at time zone 'Asia/Manila', (day + make_time(hour + 1, 0, 0)) at time zone 'Asia/Manila', day,
      300, 267.86, 32.14, 300, (day + time '05:00') at time zone 'Asia/Manila'
    from made;
  insert into booking_line (booking_id, starts_at, court_id, price)
    select booking, (day + make_time(hour, 0, 0)) at time zone 'Asia/Manila', court, 300 from made;
  insert into payment (id, booking_id, method, reference_number, reference_key, amount_due, amount_arrived, arrived_on, sent_at, decision, decided_by, decided_at)
    select payment, booking, 'gcash', '9000000' || lpad(i::text, 6, '0'), '9000000' || lpad(i::text, 6, '0'), 300, 300, day,
      (day + time '05:05') at time zone 'Asia/Manila', 'approved', 1, (day + time '05:10') at time zone 'Asia/Manila'
    from made;
  select count(*) from booking`

test('[FR-27] among more than 5,000 bookings Ben types part of "Ana Cruz", her mobile number, her code or her reference number, and her booking is there within 1 second', async ({ visit }) => {
  await setClock('2027-05-25 12:00')
  const ben = await atDesk(visit)
  const { code, person, reference } = await buysOnline(visit, ben, 'Ana Cruz', '2027-05-25 19:00', { court: 2 })
  expect(Number(sql(MANY))).toBeGreaterThan(5000)

  await ben.getByRole('link', { name: 'Bookings' }).click()
  const search = ben.getByLabel('Find a booking')
  const found = ben.getByRole('list', { name: 'Bookings' }).getByRole('link', { name: code })
  for (const typed of ['na Cru', person.mobile, code, reference]) {
    await search.fill('nobody is called this')
    await expect(ben.getByRole('heading', { name: 'Nothing found for nobody is called this' })).toBeVisible()
    await search.fill(typed)
    await found.waitFor({ timeout: 1000 })
    await expect(found).toContainText('Ana Cruz')
  }
})

test('[FR-32] a paid booking moves to Saturday, 7 to 8 PM: a taken hour is refused and the old place stays; then there is nothing more to pay, Ana gets a new code by email, and the old one was replaced', async ({ visit }) => {
  await setClock('2027-05-26 14:00')
  const ben = await atDesk(visit)
  const { page: ana, person, code } = await buysOnline(visit, ben, 'Ana Mudanza', '2027-05-26 15:00', { court: 2, arrived: '300' })
  const old = await emailedCode(ben, person.email)
  await ben.goto(`/staff/bookings/${code}`)
  await ben.getByRole('button', { name: 'Move', exact: true }).click()
  const taken = await newTime(ben, 'Ana Mudanza', { day: '2027-05-29', at: '7 PM', court: 1 })
  await ben.route('**/api/staff/desk*', () => {}) // his picture of the courts is a second old
  await hold(await visit(bookAddress('2027-05-29 19:00', 1)), someone('Leo'))
  await taken.click()
  await expect(ben.getByRole('dialog', { name: 'A new time for Ana Mudanza' }).getByRole('alert')).toContainText('This time is taken.')
  await ben.unroute('**/api/staff/desk*')
  await ben.goto(`/staff/bookings/${code}`)
  const place = ben.getByText(`${code}, Court`)
  await expect(place).toContainText('Court 2, Wed 26 May, 3 to 4 PM, ₱300.00')
  await expect(h1(ana)).toHaveText('Court 2 is yours')

  await ben.getByRole('button', { name: 'Move', exact: true }).click()
  const move = await newTime(ben, 'Ana Mudanza', { day: '2027-05-29', at: '7 PM', court: 3 })
  await expect(ben.getByRole('dialog')).toContainText('The price stays at ₱300.00.')
  await expect(move).toHaveText('Move to Sat 29 May, Court 3, 7 to 8 PM')
  await move.click()
  await expect(ben.getByText('Ana Mudanza plays on Sat 29 May, Court 3, 7 to 8 PM now.')).toBeVisible()
  await expect(place).toContainText('Court 3, Sat 29 May, 7 to 8 PM, ₱300.00')
  await expect(h1(ana)).toHaveText('Court 3 is yours')

  const fresh = await emailedCode(ben, person.email, 2)
  const letter = (await outbox(person.email)).at(-1)
  expect(letter?.subject).toBe('Your new time')
  expect(letter?.text).toContain('There is nothing more to pay.')
  await expect(await scan(ben, old)).toContainText('This code was replaced')
  await expect(await scan(ben, fresh)).toContainText('This is for Sat 29 May, 7 PM')
})

test('[SC-15, FR-33] rain closes Courts 1 to 4: Ben sees who is hit before he saves, everybody may choose, Ana gets Saturday and a new code, Leo gets ₱400.00 back and not a centavo more, with a credit memo and an email, and Ramon, who never answers, stays on To settle', async ({ visit }) => {
  test.setTimeout(120_000)
  await setClock('2027-05-27 14:00')
  const ben = await atDesk(visit)
  const { person: ana } = await buysOnline(visit, ben, 'Ana Lluvia', '2027-05-27 19:00', { court: 1 })
  const { person: leo, code } = await buysOnline(visit, ben, 'Leo Lluvia', '2027-05-27 20:00', { court: 2 })
  const { person: ramon } = await buysOnline(visit, ben, 'Ramon Lluvia', '2027-05-27 18:00', { court: 4 })
  const old = await emailedCode(ben, ana.email)
  await expect.poll(async () => (await papers(leo.email)).length).toBe(1)
  const invoice = (await papers(leo.email))[0].name.replace(/\D/g, '')

  // 1. what it hits, before anything is saved
  const block = await rain(ben)
  await expect(block.locator('.hit')).toHaveText([/^Ramon Lluvia/, /^Ana Lluvia/, /^Leo Lluvia/])
  expect(await subjects(ana.email)).not.toContain('We closed your court')

  // 2. each of them reads that there is a choice
  await block.getByRole('button', { name: 'Close, and take the hours from 3 bookings' }).click()
  await expect(ben.getByRole('dialog', { name: 'Done' })).toContainText('₱1,200.00 now stands on To settle.')
  for (const { email } of [ana, leo, ramon]) {
    await expect.poll(async () => (await outbox(email)).at(-1)?.subject).toBe('We closed your court')
    expect((await outbox(email)).at(-1)?.text).toContain('you can have a new time or your money back')
  }

  // 3. Ana wants Saturday
  await ben.goto('/staff/to-settle')
  await toSettle(ben, 'Ana Lluvia').getByRole('button', { name: 'New time' }).click()
  await (await newTime(ben, 'Ana Lluvia', { day: '2027-05-29', at: '7 PM', court: 2 })).click()
  await expect(ben.getByText('Ana Lluvia plays on Sat 29 May, Court 2, 7 to 8 PM now.')).toBeVisible()
  await expect(toSettle(ben, 'Ana Lluvia')).toHaveCount(0)

  // 4. Leo wants the money: one centavo more is refused
  await toSettle(ben, 'Leo Lluvia').getByRole('button', { name: 'Refund' }).click()
  const record = await moneyBack(ben, 'Leo Lluvia', { amount: '400.01', day: '2027-05-27', reference: '9001223344' })
  await record.click()
  await expect(ben.getByRole('dialog')).toContainText('A refund cannot be more than what was paid')
  await ben.getByLabel('Amount sent back').fill('400.00')
  await record.click()
  await expect(ben.getByText('The refund of ₱400.00 to Leo Lluvia is recorded.')).toBeVisible()
  await expect(toSettle(ben, 'Leo Lluvia')).toHaveCount(0)
  await expect.poll(async () => (await outbox(leo.email)).at(-1)?.subject).toBe('We sent your money back')
  for (const part of ['₱400.00', '9001223344']) expect((await outbox(leo.email)).at(-1)?.text).toContain(part)
  const memo = (await papers(leo.email)).at(-1)!
  expect(memo.name).toMatch(/^credit-memo-\d{6}\.pdf$/)
  for (const part of [`Corrects Invoice ${invoice} of 27 May 2027 Reason: Leo Lluvia asked for the money`, 'Price before VAT ₱357.14', 'VAT, 12% ₱42.86', 'Total ₱400.00'])
    expect(memo.words).toContain(part)
  await ben.goto(`/staff/bookings/${code}`)
  await expect(card(ben, 'Papers').getByRole('listitem').filter({ hasText: 'Credit memo' })).toContainText('₱400.00')
  await expect(ben.getByRole('button', { name: 'Record a refund' })).toHaveCount(0) // nothing is left to send back

  // Ana's new code works, for Saturday, and the old one does not
  const fresh = await emailedCode(ben, ana.email, 2)
  await expect(await scan(ben, old)).toContainText('This code was replaced')
  await expect(await scan(ben, fresh)).toContainText('This is for Sat 29 May, 7 PM')

  // a week later
  await setClock('2027-06-03 15:00')
  const later = await atDesk(visit, 'Ben', '/staff/to-settle')
  await expect(toSettle(later, 'Ramon Lluvia')).toContainText('Waits 7 days')
  await expect(toSettle(later, 'Lluvia')).toHaveCount(1)
})
