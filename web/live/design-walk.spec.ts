import { mkdirSync, writeFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { evening } from './evening'
import { bookAddress, fillProof, hold, holdButton, proofButton, someone, test, typeDetails } from './players'
import { setClock } from './program'
import { asOwner, atDesk, chooseReason, openPayment, payment, rejectButton } from './staff'

// The second persona walk of the design review: pictures that were wrong the first time, and somebody who is
// interrupted and comes back. Not a test, and never merged.

const OUT = 'design-scan/walk'
mkdirSync(OUT, { recursive: true })
const see = async (page: Page, name: string, fullPage = false) => {
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(700)
  await page.screenshot({ path: `${OUT}/${name}.png`, fullPage })
}
const note = (name: string, text: unknown) => writeFileSync(`${OUT}/${name}.txt`, typeof text === 'string' ? text : JSON.stringify(text, null, 1))
/** Tries a step; what fails is written down and the walk goes on. */
const step = async (name: string, act: () => Promise<unknown>) => {
  try {
    await act()
  } catch (error) {
    note(`FAILED-${name}`, String(error).slice(0, 1500))
  }
}
const PHONE = { viewport: { width: 360, height: 640 }, isMobile: true, hasTouch: true }
const FORCED = { forcedColors: 'active', colorScheme: 'dark' } as const

test('walk', async ({ visit }) => {
  test.setTimeout(12 * 60_000)
  const { ben, booked, checking, paying, reused, record } = await evening(visit)

  // ---- forced colours: only a page whose own words really have the system's colour is a valid picture
  const forced = async (page: Page, name: string) => {
    await page.emulateMedia({ forcedColors: null })
    await page.emulateMedia(FORCED)
    await page.waitForTimeout(300)
    const colours = await page.evaluate(() => {
      const probe = document.createElement('p')
      probe.style.color = 'rgb(1, 2, 3)'
      document.body.append(probe)
      const said = { matches: matchMedia('(forced-colors: active)').matches, probe: getComputedStyle(probe).color, heading: getComputedStyle(document.querySelector('h1')!).color }
      probe.remove()
      return said
    })
    forcedNotes[name] = colours
    await see(page, `f-${name}`, true)
  }
  const forcedNotes: Record<string, unknown> = {}
  await step('forced', async () => {
    for (const [name, address] of [['home', '/'], ['pay', paying], ['checking', checking], ['yours', booked], ['book', bookAddress('2027-03-05 22:00', 2)]]) {
      await forced(await visit(address, { viewport: { width: 390, height: 844 }, ...FORCED }), name)
    }
    for (const [name, address] of [['desk', reused], ['bookings', '/staff/bookings'], ['walk-in', '/staff?panel=walk-in'], ['record', record]]) {
      await ben.goto(address)
      await forced(ben, name)
    }
    await ben.emulateMedia({ forcedColors: null, colorScheme: null })
  })
  note('forced', forcedNotes)

  // ---- interrupted and back: Ana's bus comes while she books
  await step('i01', async () => {
    const ana = await visit(bookAddress('2027-03-05 22:00', 3), PHONE)
    await typeDetails(ana, someone('Ana'))
    await ana.getByRole('link', { name: 'How we use your details' }).click()
    await see(ana, 'i01-privacy')
    await ana.goBack()
    await see(ana, 'i02-back-to-details')
    note('i02-kept', { name: await ana.getByLabel('Name').inputValue(), email: await ana.getByLabel('Email').inputValue() })
    if (!(await ana.getByLabel('Name').inputValue())) await typeDetails(ana, someone('Ana'))
    await holdButton(ana).click()
    await expect(ana.getByRole('timer')).toBeVisible()
    await fillProof(ana)
    await see(ana, 'i03-paid-and-typed', true)
    await ana.reload()
    await expect(ana.getByRole('timer')).toBeVisible()
    await see(ana, 'i04-after-reload', true)
    // she taps the venue's name, as people do to start again
    await ana.getByRole('link', { name: 'Test Courts' }).click()
    await expect(ana.getByRole('heading', { level: 1 })).toHaveText(/Play/)
    await see(ana, 'i05-home-while-held', true)
    await ana.getByRole('link', { name: 'My booking' }).click()
    await expect(ana.getByRole('timer')).toBeVisible()
    await see(ana, 'i06-my-booking')
    // the wallet app pushed the browser out of memory, or the link was opened inside Facebook: a new tab
    const later = await ana.context().newPage()
    await later.goto('/')
    await see(later, 'i07-new-tab-home')
    await later.getByRole('link', { name: 'My booking' }).click()
    await see(later, 'i08-new-tab-my-booking', true)
    await ana.getByRole('link', { name: 'Cancel' }).click()
    await see(ana, 'i09-after-cancel')
  })

  // ---- Ben is interrupted by somebody at the counter
  await step('i10', async () => {
    await ben.setViewportSize({ width: 1280, height: 800 })
    await ben.goto(reused)
    await ben.getByLabel('To approve anyway, write why').fill('Paid twice, the second is for Saturday')
    await openPayment(ben, 'Leo Seis')
    await openPayment(ben, 'Ramon Siete')
    await see(ben, 'i10-ben-back-at-the-payment')
    note('i10-kept', { why: await ben.getByLabel('To approve anyway, write why').inputValue() })
    await ben.goto('/staff')
    await ben.getByRole('button', { name: 'Add a walk-in' }).click()
    await ben.getByRole('dialog').getByLabel('Name', { exact: true }).fill('Mia')
    await openPayment(ben, 'Leo Seis')
    await see(ben, 'i11-payment-while-walk-in')
  })

  // ---- moving a booking that is paid and not checked in
  await step('b13', async () => {
    await ben.goto('/staff/bookings?q=Leo Dos')
    await ben.getByRole('link', { name: 'Leo Dos' }).first().click()
    await see(ben, 'b13-record-paid', true)
    const move = ben.getByRole('button', { name: /Move/ }).or(ben.getByRole('link', { name: /Move/ })).first()
    await move.click()
    await see(ben, 'b13-record-move', true)
  })

  // ---- Carla looks at the log and the record as the owner
  await step('c10', async () => {
    const { page } = await asOwner(visit, '/staff/log')
    await see(page, 'c10-log', true)
    await page.goto(record)
    await see(page, 'c11-record-owner', true)
  })

  // ---- last, because the clock goes on
  await step('a18', async () => {
    const player = await visit(bookAddress('2027-03-05 22:00', 2), PHONE)
    await hold(player, { ...someone('Leo'), name: 'Leo Ocho' })
    await fillProof(player)
    await proofButton(player).click()
    await expect(player.getByRole('heading', { level: 1 })).toHaveText("We're checking your payment")
    await ben.close()
    const late = await atDesk(visit, 'Mia')
    await chooseReason(late, 'Leo Ocho', 'Money did not arrive')
    await rejectButton(late).click()
    await expect(payment(late)).toContainText('Rejected: Leo Ocho')
    await expect(player.getByRole('heading', { level: 1 })).toHaveText('We could not accept your payment', { timeout: 40_000 })
    await see(player, 'a18-rejected', true)
    await setClock('2027-03-05 18:34')
    await see(player, 'a18-rejected-later', true)
  })
})
