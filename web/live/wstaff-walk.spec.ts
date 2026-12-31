import { expect } from '@playwright/test'
import { look } from './desk'
import { evening } from './evening'
import { bookAddress, fillProof, hold, proofButton, someone, test } from './players'
import { newSystem, setClock, sql } from './program'
import { approve, asOwner, atDesk, chooseReason, inQueue, openPayment, payment, paysOnline, rejectButton, startInvoices } from './staff'
import { box, calm, focused, forced, listen, note, PHONE, see, size, step, whole, wrong } from './walk'

// The walk of the second look once more, for new pictures and to compare. Not a test, and never merged.

test.use({ actionTimeout: 10_000 })


test('walk: staff', async ({ visit }) => {
  test.setTimeout(12 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { ben, record, reused } = await evening(visit)
  const DESK = { width: 1280, height: 800 }
  /** Where the parts of the desk end. The screen is 800 high. */
  const desk = async () => ({
    courts: Object.fromEntries(
      await Promise.all((await ben.locator('ul.lane').all()).map(async (lane) => [await lane.getAttribute('aria-label'), (await box(lane))?.bottom])),
    ),
    queue: await Promise.all((await ben.locator('.queue li').all()).map(async (line) => (await box(line))?.bottom)),
    queueCard: await box(ben.locator('.queue')),
    pay: await box(payment(ben)),
    shot: await box(ben.locator('.shot .frame')),
    decide: await box(ben.locator('.decide')),
    page: await size(ben),
  })

  await step('D-04 D-10 D-11 D-28 desk', async () => {
    await ben.goto('/staff')
    await see(ben, 'desk')
    note('desk', await desk())
    await ben.goto(reused)
    await see(ben, 'desk-warning')
    note('desk with a warning', await desk())
    await ben.evaluate(() => {
      const wider = new CSSStyleSheet()
      wider.replaceSync('* { line-height: 1.5 !important; letter-spacing: 0.12em !important; word-spacing: 0.16em !important }')
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, wider]
    })
    await whole(ben, 'desk-wider-text')
  })

  await step('D-12 the reason to approve anyway', async () => {
    await ben.goto(reused)
    const why = ben.getByLabel('To approve anyway, write why')
    await why.fill('Paid twice, the second is for Saturday')
    await inQueue(ben, 'Leo Seis').getByRole('link').click()
    await expect(ben.getByRole('dialog')).toBeVisible()
    await see(ben, 'desk-leave-question')
    note('question', { words: await ben.getByRole('dialog').innerText(), focus: await focused(ben) })
    await ben.keyboard.press('Escape')
    note('after Escape', { kept: await why.inputValue(), focus: await focused(ben) })
    await ben.getByRole('button', { name: 'Add a walk-in' }).click()
    await ben.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click()
    note('after a panel in between', { kept: await why.inputValue() })
    await inQueue(ben, 'Leo Seis').getByRole('link').click()
    await ben.getByRole('button', { name: 'Leave', exact: true }).click()
    await expect(payment(ben).getByRole('heading', { name: 'Leo Seis' })).toBeVisible()
    note('after Leave', { page: ben.url().replace(/^https?:\/\/[^/]+/, ''), focus: await focused(ben) })
  })

  await step('D-13 D-12 D-09 D-27 walk-in', async () => {
    await ben.goto('/staff')
    await ben.getByRole('button', { name: 'Add a walk-in' }).click()
    await see(ben, 'walk-in-first-view')
    const panel = ben.getByRole('dialog')
    const main = panel.getByRole('button', { name: /is paid, book|^Book$/ })
    note('walk-in', { focus: await focused(ben), panel: await box(panel), main: await box(main), page: await size(ben) })
    await whole(ben, 'walk-in-whole')
    await ben.setViewportSize({ width: 1280, height: 1100 })
    await see(ben, 'walk-in-tall')
    note('walk-in on a screen 1100 high', { panel: await box(panel), main: await box(main) })
    await ben.setViewportSize(DESK)
    await main.click()
    await see(ben, 'walk-in-no-name')
    note('walk-in without a name', { wrong: await wrong(ben), focus: await focused(ben) })
    await panel.getByLabel('Name', { exact: true }).fill('Mia Diez')
    note('walk-in with a name', { wrong: await wrong(ben) })
    await inQueue(ben, 'Leo Seis').getByRole('link').click()
    await expect(ben.getByRole('dialog', { name: 'Leave without saving?' })).toBeVisible()
    await see(ben, 'walk-in-leave-question')
    await ben.getByRole('button', { name: 'Stay here' }).click()
    await calm(ben)
    note('walk-in after Stay here', { name: await panel.getByLabel('Name', { exact: true }).inputValue(), focus: await focused(ben) })
    // people in a hurry: the name and Enter, without looking down
    await panel.getByLabel('Name', { exact: true }).press('Enter')
    await ben.waitForTimeout(1500)
    await see(ben, 'walk-in-after-enter')
    note('walk-in after Enter', { panel: (await panel.innerText()).slice(0, 400) })
    // it was a mistake: what can Ben do about it?
    await panel.getByRole('link', { name: 'Open the booking' }).click()
    await whole(ben, 'walk-in-by-mistake')
    note('ways out of a walk-in booked by mistake', await ben.locator('main').getByRole('button').or(ben.locator('main').getByRole('link')).allInnerTexts())
  })
  await step('walk-in stops', async () => {
    await ben.goto('/staff?panel=walk-in')
    await listen(ben, 'walk-in')
    await ben.goto(reused)
    await listen(ben, 'desk')
  })

  await step('D-09 D-27 block', async () => {
    await ben.goto('/staff?panel=block')
    const panel = ben.getByRole('dialog')
    await panel.getByRole('button', { name: 'Court 3' }).click()
    await panel.getByRole('button', { name: 'Show what it hits' }).click()
    await see(ben, 'block-no-reason')
    note('block without a reason', { wrong: await wrong(ben) })
    await panel.getByLabel('Reason').fill('Rain')
    await panel.getByRole('button', { name: 'Show what it hits' }).click()
    await expect(panel).toContainText('loses its hours')
    await whole(ben, 'block-hits')
  })

  await step('D-09 D-15 D-19 D-20 record', async () => {
    await ben.goto(record)
    await whole(ben, 'record')
    await ben.goto(`${record}?panel=move`)
    await see(ben, 'record-move')
    await whole(ben, 'record-move-whole')
    await ben.goto('/staff/bookings?q=Ana')
    await see(ben, 'bookings')
    await look(ben, 'nobody')
    await see(ben, 'bookings-none')
    await ben.goto('/staff/to-settle')
    await whole(ben, 'to-settle')
    note('numbers to press', await ben.locator('a[href^="tel:"]').evaluateAll((all) => all.map((one) => `${one.textContent} ${one.getAttribute('href')}`)))
    await ben.getByRole('button', { name: 'Refund' }).first().click()
    await whole(ben, 'to-settle-refund')
  })

  await step('D-14 check-in', async () => {
    const code = record.split('/').at(-1)!
    for (const [name, typed] of [['door-yes', code], ['door-again', code], ['door-unknown', 'ZZZ-ZZZ']]) {
      await ben.goto('/staff/check-in')
      await ben.getByLabel('Booking code').fill(typed)
      await ben.getByRole('button', { name: 'Check in', exact: true }).click()
      await expect(ben.locator('.answer .title')).toBeVisible()
      await see(ben, name)
      note(name, await ben.locator('.answer').innerText())
    }
  })

  await step('D-17 D-21 phone and tablet', async () => {
    for (const [width, height] of [[390, 844], [360, 740], [320, 640], [768, 1024]]) {
      await ben.setViewportSize({ width, height })
      await ben.goto('/staff')
      await see(ben, `ben-desk-${width}`)
      note(`Ben's bar at ${width}`, { bar: await box(ben.locator('nav.top')), page: await size(ben) })
      await ben.goto(reused)
      await see(ben, `ben-payment-${width}`)
    }
    await ben.setViewportSize({ width: 390, height: 844 })
    await ben.goto('/staff/check-in')
    await see(ben, 'ben-door-390')
    await ben.goto('/staff?panel=walk-in')
    await whole(ben, 'ben-walk-in-390')
    await ben.setViewportSize(DESK)
  })

  await step('D-03 forced colours', async () => {
    for (const [name, address] of [['desk', reused], ['bookings', '/staff/bookings'], ['walk-in', '/staff?panel=walk-in'], ['record', record], ['door', '/staff/check-in']]) {
      await ben.setViewportSize(DESK)
      await ben.goto(address)
      await forced(ben, name, 1280)
    }
  })
  await ben.emulateMedia({ forcedColors: null, colorScheme: null })
  await ben.setViewportSize(DESK)

  await step('400 percent', async () => {
    await ben.setViewportSize({ width: 320, height: 200 })
    for (const [name, address] of [['desk', '/staff'], ['payment', reused], ['walk-in', '/staff?panel=walk-in']]) {
      await ben.goto(address)
      await see(ben, `z-${name}`)
      note(`zoom ${name}`, await size(ben))
    }
  })
  await ben.setViewportSize(DESK)

  await step('offline', async () => {
    await ben.goto('/staff')
    await expect(inQueue(ben, 'Leo Seis')).toBeVisible()
    await ben.context().setOffline(true)
    await expect(ben.getByText(/No connection/).first()).toBeVisible({ timeout: 20_000 })
    await see(ben, 'offline')
    note('desk without a connection', await desk())
  })
  await ben.context().setOffline(false)

  await step('D-18 four payments, and D-10 the sixth court', async () => {
    await paysOnline(visit, 'Ramon Diez', '2027-03-06 09:00', { court: 3 })
    await ben.goto('/staff')
    await expect(ben.locator('.queue li')).toHaveCount(4)
    await see(ben, 'desk-four')
    note('desk with four payments', await desk())
    sql("insert into court (name, position) values ('Court 6', 6)")
    await ben.goto('/staff')
    await expect(ben.locator('ul.lane')).toHaveCount(6)
    await see(ben, 'desk-six-courts')
    note('desk with six courts', await desk())
    await ben.goto(reused)
    await see(ben, 'desk-six-courts-warning')
    note('desk with six courts and a warning', await desk())
  })

  await step('D-11 after a decision', async () => {
    await approve(ben, 'Leo Seis')
    await expect(payment(ben)).toContainText('Approved: Leo Seis')
    await see(ben, 'desk-after-approval')
    note('desk after an approval, six courts', { ...(await desk()), focus: await focused(ben), words: await ben.locator('.said').innerText() })
    await chooseReason(ben, 'Ramon Diez', 'Money did not arrive')
    await see(ben, 'desk-rejecting')
    await rejectButton(ben).click()
    await expect(payment(ben)).toContainText('Rejected: Ramon Diez')
    await see(ben, 'desk-after-rejection')
    note('desk after a rejection, six courts', { ...(await desk()), focus: await focused(ben) })
    sql("delete from court where name = 'Court 6'")
    await openPayment(ben, 'Ramon Siete')
    await see(ben, 'desk-after-decision-five-courts')
    note('desk after a decision, five courts, warning open', await desk())
  })

  // ---- Carla
  const carla = await asOwner(visit, '/staff/money')
  const { page } = carla
  await step('D-15 D-16 D-25 D-26 owner', async () => {
    await see(page, 'money-first-view')
    await whole(page, 'money')
    await page.getByRole('button', { name: 'Last month' }).click()
    note('last month', { from: await page.getByLabel('From').inputValue(), to: await page.getByLabel('To', { exact: true }).inputValue() })
    for (const name of ['bir', 'log', 'privacy']) {
      await page.goto(`/staff/${name}`)
      await whole(page, name)
      note(`marked on ${name}`, await page.locator('nav [aria-current]:not([aria-current=false])').allInnerTexts())
    }
    for (const part of ['venue', 'courts', 'opening_hours', 'prices', 'accounts', 'staff', 'certificate']) {
      await page.goto(`/staff/settings?part=${part}`)
      await whole(page, `settings-${part}`)
    }
    await page.goto(record)
    await whole(page, 'record-owner')
  })
  await step('the owner on a phone', async () => {
    for (const [width, height] of [[390, 844], [360, 740]]) {
      await page.setViewportSize({ width, height })
      for (const [name, address] of [['money', '/staff/money'], ['settings', '/staff/settings'], ['bir', '/staff/bir'], ['log', '/staff/log'], ['desk', '/staff'], ['privacy', '/staff/privacy']]) {
        await page.goto(address)
        await see(page, `carla-${name}-${width}`)
        const rows = await page.locator('nav a').evaluateAll((all) => new Set(all.map((one) => Math.round(one.getBoundingClientRect().top))).size)
        note(`Carla's ${name} at ${width}`, { bar: await box(page.locator('nav.top')), rowsOfLinks: rows, heading: await box(page.locator('main h1, main h2')), page: await size(page) })
      }
    }
    await page.setViewportSize(DESK)
  })
  await step('forced colours, owner', async () => {
    for (const [name, address] of [['settings', '/staff/settings?part=prices'], ['money', '/staff/money']]) {
      await page.setViewportSize(DESK)
      await page.goto(address)
      await forced(page, name, 1280)
    }
    await page.emulateMedia({ forcedColors: null, colorScheme: null })
    await page.setViewportSize(DESK)
  })
  await step('after the permit', async () => {
    await startInvoices(carla)
    await whole(page, 'bir-on')
  })

  await step('D-27 the player reads it, last because the clock goes on', async () => {
    const player = await visit(bookAddress('2027-03-05 22:00', 2), PHONE)
    await hold(player, { ...someone('Leo'), name: 'Leo Ocho' })
    await fillProof(player)
    await proofButton(player).click()
    await expect(player.getByRole('heading', { level: 1 })).toHaveText("We're checking your payment")
    const mia = await visit(bookAddress('2027-03-05 22:00', 1), PHONE)
    await hold(mia, someone('Mia'))
    await ben.close()
    const late = await atDesk(visit, 'Mia')
    await chooseReason(late, 'Leo Ocho', 'Money did not arrive')
    await rejectButton(late).click()
    await expect(payment(late)).toContainText('Rejected: Leo Ocho')
    await see(late, 'desk-rejected-after-permit')
    await expect(player.getByRole('heading', { level: 1 })).toHaveText('We could not accept your payment', { timeout: 40_000 })
    await whole(player, 'rejected-360')
    await setClock('2027-03-05 18:50')
    await expect(mia.getByRole('heading', { level: 1 })).toHaveText('Your 15 minutes are over', { timeout: 30_000 })
    await whole(mia, 'ran-out-360')
  })
})
