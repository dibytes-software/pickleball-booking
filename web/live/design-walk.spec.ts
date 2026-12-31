import { mkdirSync, writeFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { evening } from './evening'
import { bookAddress, fillProof, holdButton, someone, test, typeDetails } from './players'

// The third persona walk of the design review: forced colours, and a player who is interrupted and comes back.
// Not a test, and never merged.

const OUT = 'design-scan/walk'
mkdirSync(OUT, { recursive: true })
const see = async (page: Page, name: string, fullPage = false) => {
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(700)
  await page.screenshot({ path: `${OUT}/${name}.png`, fullPage })
}
const note = (name: string, text: unknown) => writeFileSync(`${OUT}/${name}.txt`, JSON.stringify(text, null, 1))
/** Tries a step; what fails is written down and the walk goes on. */
const step = async (name: string, act: () => Promise<unknown>) => {
  try {
    await act()
  } catch (error) {
    note(`FAILED-${name}`, String(error).slice(0, 1500))
  }
}
const PHONE = { viewport: { width: 360, height: 640 }, isMobile: true, hasTouch: true }

test('walk', async ({ visit }) => {
  test.setTimeout(12 * 60_000)
  const { ben, booked, checking, paying, reused, record } = await evening(visit)

  // a full-page picture changes the size of the window and loses the forced colours, so the window is as tall as the page
  const forced = async (page: Page, name: string, width: number) => {
    await page.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' })
    await page.waitForTimeout(700)
    await page.setViewportSize({ width, height: await page.evaluate(() => document.documentElement.scrollHeight) })
    await page.emulateMedia({ forcedColors: null })
    await page.emulateMedia({ forcedColors: 'active' })
    await see(page, `f-${name}`)
  }
  await step('forced', async () => {
    for (const [name, address] of [['home', '/'], ['pay', paying], ['checking', checking], ['yours', booked], ['book', bookAddress('2027-03-05 22:00', 2)]]) {
      await forced(await visit(address, { viewport: { width: 390, height: 844 } }), name, 390)
    }
    for (const [name, address] of [['desk', reused], ['bookings', '/staff/bookings'], ['walk-in', '/staff?panel=walk-in'], ['record', record]]) {
      await ben.setViewportSize({ width: 1280, height: 800 })
      await ben.goto(address)
      await forced(ben, name, 1280)
    }
  })

  // ---- interrupted and back: Ana's bus comes while she books
  const kept: Record<string, unknown> = {}
  await step('i01', async () => {
    const ana = await visit(bookAddress('2027-03-05 22:00', 3), PHONE)
    const typed = async () =>
      Object.fromEntries(await ana.locator('form input:not([type=checkbox]):not([type=file])').evaluateAll((all) => all.map((one) => [(one as HTMLInputElement).name, (one as HTMLInputElement).value])))
    await typeDetails(ana, someone('Ana'))
    kept.before = await typed()
    await ana.getByRole('link', { name: 'How we use your details' }).click()
    await ana.goBack()
    await expect(holdButton(ana)).toBeVisible()
    kept.backFromPrivacy = await typed()
    await typeDetails(ana, someone('Ana'))
    await holdButton(ana).click()
    await expect(ana.getByRole('timer')).toBeVisible()
    await fillProof(ana)
    kept.proof = await typed()
    await see(ana, 'i03-paid-and-typed', true)
    await ana.reload()
    await expect(ana.getByRole('timer')).toBeVisible()
    kept.proofAfterReload = await typed()
    await see(ana, 'i04-after-reload', true)
    // she taps the venue's name, as people do to start again
    await ana.getByRole('link', { name: 'Test Courts' }).click()
    await expect(ana.getByRole('heading', { level: 1 })).toHaveText(/Play/)
    await see(ana, 'i05-home-while-held', true)
    await ana.getByRole('link', { name: 'My booking' }).click()
    await expect(ana.getByRole('timer')).toBeVisible()
    await see(ana, 'i06-my-booking')
    // the browser closed the tab while she was in the wallet app: a new tab
    const later = await ana.context().newPage()
    await later.goto('/')
    await later.getByRole('link', { name: 'My booking' }).click()
    await see(later, 'i08-new-tab-my-booking', true)
    await ana.getByRole('link', { name: 'Cancel' }).click()
    await expect(ana.getByRole('heading', { level: 1 })).toHaveText(/Play/)
    await see(ana, 'i09-after-cancel', true)
    // is the court free again after "Cancel"?
    await ben.setViewportSize({ width: 1280, height: 800 })
    await ben.emulateMedia({ forcedColors: null, colorScheme: null })
    await ben.goto('/staff')
    await see(ben, 'i10-desk-after-cancel')
  })
  note('kept', kept)
})
