import { mkdirSync, writeFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { evening } from './evening'
import { bookAddress, fillProof, hold, holdButton, hour, proofButton, someone, test, typeDetails } from './players'
import { setClock } from './program'
import { asOwner, atDesk, chooseReason, inQueue, openPayment, payment, pressWithCode, rejectButton, startInvoices } from './staff'

// The persona walk of the design review: pictures and notes for a person to judge. Not a test, and never merged.

const OUT = 'design-scan/walk'
mkdirSync(OUT, { recursive: true })
const calm = async (page: Page) => {
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(700)
}
/** What fits on the screen, as the person sees it. */
const see = async (page: Page, name: string) => {
  await calm(page)
  await page.screenshot({ path: `${OUT}/${name}.png` })
}
const whole = async (page: Page, name: string) => {
  await calm(page)
  await page.screenshot({ path: `${OUT}/${name}.png`, fullPage: true })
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

/** Every stop of the Tab key: what a screen reader calls it, and whether the focus shows. */
async function stops(page: Page, most = 60) {
  const seen: string[] = []
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  for (let press = 0; press < most; press++) {
    await page.keyboard.press('Tab')
    const one = await page.evaluate(() => {
      const el = document.activeElement as HTMLElement | null
      if (!el || el === document.body) return ''
      const label = (el as HTMLInputElement).labels?.[0]
      const box = el.getBoundingClientRect()
      const name = el.getAttribute('aria-label') ?? label?.textContent ?? el.textContent ?? ''
      return `${el.tagName.toLowerCase()} "${name.trim().replace(/\s+/g, ' ').slice(0, 70)}" at ${Math.round(box.left)},${Math.round(box.top)} outline ${getComputedStyle(el).outlineStyle}`
    })
    if (!one) break
    seen.push(`${press + 1}. ${one}`)
  }
  return seen.join('\n')
}
const listen = async (page: Page, name: string) => note(`reader-${name}`, `${await page.locator('body').ariaSnapshot()}\n\nTAB\n${await stops(page)}`)

test('walk', async ({ visit }) => {
  test.setTimeout(12 * 60_000)
  const { ben, booked, checking, paying, reused, record } = await evening(visit)

  // ---- a first-time player on a cheap phone, from a link on Facebook
  const ana = await visit('/', PHONE)
  await see(ana, 'a01-first-view')
  note('a01-main-button', await ana.getByRole('link', { name: /^Book / }).boundingBox())
  await step('a02', async () => {
    await hour(ana, '8 PM').click()
    await see(ana, 'a02-two-hours')
    await hour(ana, '10 PM').click()
    await whole(ana, 'a03-far-hour')
    await ana.getByRole('button', { name: 'Another day' }).click()
    await whole(ana, 'a04-another-day')
  })
  await step('a05', async () => {
    await ana.goto(bookAddress('2027-03-05 21:00', 5))
    await see(ana, 'a05-details')
    await holdButton(ana).click()
    await whole(ana, 'a06-details-empty')
    await ana.getByLabel('Senior, PWD or athlete ID, 20% off').check()
    await whole(ana, 'a07-details-discount')
    await ana.getByLabel('Senior, PWD or athlete ID, 20% off').uncheck()
    const leo = await visit(bookAddress('2027-03-05 21:00', 5))
    await hold(leo, someone('Leo'))
    await typeDetails(ana, someone('Ana'))
    await holdButton(ana).click()
    await expect(ana.getByRole('dialog')).toBeVisible()
    await see(ana, 'a08-someone-was-faster')
    await ana.getByRole('dialog').getByRole('button').first().click()
    await expect(ana.getByRole('timer')).toBeVisible()
    await see(ana, 'a09-pay')
    await ana.getByRole('button', { name: 'Copy the amount' }).click()
    await ana.getByRole('button', { name: 'Maya', exact: true }).click()
    await see(ana, 'a10-pay-copied-maya')
    await proofButton(ana).click()
    await whole(ana, 'a11-proof-empty')
    await fillProof(ana)
    await whole(ana, 'a12-proof-filled')
    await proofButton(ana).click()
    await expect(ana.getByRole('heading', { level: 1 })).toHaveText("We're checking your payment")
    await see(ana, 'a13-checking')
  })
  await step('a14', async () => {
    await see(await visit(booked, PHONE), 'a14-yours')
    await whole(await visit('/booking', PHONE), 'a15-no-link')
    await whole(await visit('/nothing-here', PHONE), 'a16-not-found')
    await whole(await visit('/?day=2027-03-06', PHONE), 'a17-tomorrow')
  })

  // ---- does the press of a court move at all, with motion allowed?
  await step('motion', async () => {
    const said: Record<string, unknown> = {}
    for (const reducedMotion of ['no-preference', 'reduce'] as const) {
      const page = await visit('/', { reducedMotion })
      const court = page.locator('[data-court=any]')
      await court.waitFor()
      await page.evaluate(() => {
        const seen: string[] = []
        Object.assign(window, { seen })
        for (const kind of ['transitionrun', 'transitionend', 'transitioncancel'] as const) {
          document.addEventListener(kind, (event) => seen.push(`${kind} ${event.propertyName} ${event.elapsedTime.toFixed(3)}s at ${Math.round(performance.now())}`), true)
        }
      })
      const seen = () => page.evaluate(() => (window as unknown as { seen: string[] }).seen.splice(0))
      const running = () => court.evaluate((el) => el.getAnimations().map((one) => `${(one as CSSTransition).transitionProperty} ${one.playState}`))
      await court.click()
      const rightAfter = await running()
      await page.waitForTimeout(300)
      const quick = await seen()
      await court.hover()
      await page.mouse.down()
      const whileDown = await running()
      await page.waitForTimeout(200)
      const pressed = await court.evaluate((el) => getComputedStyle(el).transform)
      await page.mouse.up()
      await page.waitForTimeout(300)
      said[reducedMotion] = { rightAfter, quick, whileDown, pressed, slow: await seen() }
    }
    note('motion', said)
  })

  // ---- Ben at the counter, 1280 x 800
  await step('b01', async () => {
    await ben.goto('/staff')
    await see(ben, 'b01-desk')
    await ben.goto(reused)
    await see(ben, 'b02-warning')
    await ben.getByRole('button', { name: 'Money arrived, approve' }).click()
    await see(ben, 'b03-warning-without-reason')
    await chooseReason(ben, 'Leo Seis', 'Wrong amount')
    await see(ben, 'b04-reject')
    await openPayment(ben, 'Maria Ana')
    await ben.getByRole('button', { name: /Enlarge/ }).click()
    await see(ben, 'b05-screenshot-large')
    await ben.keyboard.press('Escape')
  })
  await step('b06', async () => {
    await ben.goto('/staff?panel=walk-in')
    await whole(ben, 'b06-walk-in')
    await ben.getByRole('button', { name: /is paid, book/ }).click()
    await whole(ben, 'b07-walk-in-no-name')
    await ben.goto('/staff?panel=block')
    await ben.getByRole('dialog').getByRole('button', { name: 'Court 3' }).click()
    await ben.getByLabel('Reason').fill('Rain')
    await ben.getByRole('button', { name: 'Show what it hits' }).click()
    await expect(ben.getByRole('dialog')).toContainText('loses its hours')
    await whole(ben, 'b08-block-hits')
  })
  await step('b09', async () => {
    const code = record.split('/').at(-1)!
    for (const [name, typed] of [['b09-door-yes', code], ['b10-door-again', code], ['b11-door-unknown', 'ZZZ-ZZZ']]) {
      await ben.goto('/staff/check-in')
      await ben.getByLabel('Booking code').fill(typed)
      await ben.getByRole('button', { name: 'Check in', exact: true }).click()
      await expect(ben.locator('.answer .title')).toBeVisible()
      await see(ben, name)
    }
    await ben.goto('/staff/bookings?q=nobody')
    await see(ben, 'b12-bookings-none')
    await ben.goto(`${record}?panel=move`)
    await whole(ben, 'b13-record-move')
    await ben.goto('/staff/to-settle')
    await ben.getByRole('button', { name: 'Refund' }).first().click()
    await whole(ben, 'b14-refund')
  })
  await step('b15', async () => {
    await ben.goto('/staff')
    await expect(inQueue(ben, 'Leo Seis')).toBeVisible()
    await ben.context().setOffline(true)
    await expect(ben.getByText(/No connection/).first()).toBeVisible({ timeout: 20_000 })
    await see(ben, 'b15-offline')
    await ben.context().setOffline(false)
    await ben.setViewportSize({ width: 768, height: 1024 })
    await ben.goto(reused)
    await see(ben, 'b16-tablet-payment')
    await ben.goto('/staff')
    await see(ben, 'b17-tablet-list')
    await ben.setViewportSize({ width: 390, height: 844 })
    await see(ben, 'b18-phone-list')
    await ben.goto('/staff/check-in')
    await see(ben, 'b19-phone-door')
    await ben.setViewportSize({ width: 1280, height: 800 })
  })

  // ---- without eyes, and with the keyboard alone
  await step('reader-player', async () => {
    for (const [name, address] of [['home', '/'], ['book', bookAddress('2027-03-05 22:00', 2)], ['pay', paying], ['checking', checking], ['yours', booked], ['about', '/about']]) {
      await listen(await visit(address), name)
    }
  })
  await step('reader-staff', async () => {
    for (const [name, address] of [['desk', '/staff'], ['desk-warning', reused], ['check-in', '/staff/check-in'], ['bookings', '/staff/bookings'], ['record', record], ['to-settle', '/staff/to-settle'], ['money', '/staff/money']]) {
      await ben.goto(address)
      await calm(ben)
      await listen(ben, name)
    }
  })

  // ---- 400% zoom of a 1280 x 800 screen, and forced colours
  await step('zoom', async () => {
    const small = { viewport: { width: 320, height: 200 } }
    const notes: string[] = []
    const look = async (page: Page, name: string) => {
      await see(page, `z-${name}-first`)
      notes.push(`${name}: ${await page.evaluate(() => `${document.documentElement.scrollWidth} wide, ${document.documentElement.scrollHeight} high`)}`)
    }
    for (const [name, address] of [['home', '/'], ['pay', paying], ['yours', booked]]) await look(await visit(address, small), name)
    await ben.setViewportSize(small.viewport)
    for (const [name, address] of [['desk', '/staff'], ['payment', reused], ['money', '/staff/money']]) {
      await ben.goto(address)
      await look(ben, name)
    }
    note('zoom', notes.join('\n'))
    await ben.setViewportSize({ width: 1280, height: 800 })
  })
  await step('forced', async () => {
    for (const [name, address] of [['home', '/'], ['pay', paying], ['checking', checking], ['yours', booked]]) {
      const page = await visit(address, { viewport: { width: 390, height: 844 }, forcedColors: 'active', colorScheme: 'dark' })
      await whole(page, `f-${name}`)
    }
    await ben.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' })
    for (const [name, address] of [['desk', reused], ['bookings', '/staff/bookings'], ['walk-in', '/staff?panel=walk-in']]) {
      await ben.goto(address)
      await whole(ben, `f-${name}`)
    }
    await ben.emulateMedia({ forcedColors: null, colorScheme: null })
  })

  // ---- Carla with the bookkeeper's lists
  const carla = await asOwner(visit, '/staff/money')
  const { page } = carla
  await step('c01', async () => {
    await see(page, 'c01-money-first')
    await whole(page, 'c02-money')
    for (const part of ['certificate', 'courts', 'opening_hours', 'prices', 'accounts', 'staff']) {
      await page.goto(`/staff/settings?part=${part}`)
      await whole(page, `c03-settings-${part}`)
    }
    await page.goto('/staff/privacy')
    await page.getByLabel('Email').fill('nobody@example.com')
    await page.locator('form button[type=submit]').first().click()
    await whole(page, 'c04-privacy-nobody')
    await page.goto('/staff/password')
    await whole(page, 'c05-password')
    await page.setViewportSize({ width: 390, height: 844 })
    for (const part of ['prices', 'opening_hours', 'staff']) {
      await page.goto(`/staff/settings?part=${part}`)
      await whole(page, `c06-phone-settings-${part}`)
    }
    await page.setViewportSize({ width: 1280, height: 800 })
  })
  await step('c07', async () => {
    await startInvoices(carla)
    await whole(page, 'c07-bir-on')
    await page.goto('/staff/bir')
    await page.getByLabel('Permit number').fill('PTI-039-2027-0457')
    await pressWithCode(carla, 'Save numbers')
    await whole(page, 'c08-bir-code')
  })

  // ---- last, because the clock goes on
  await step('a20', async () => {
    const mia = await visit(bookAddress('2027-03-05 22:00', 3), PHONE)
    await hold(mia, someone('Mia'))
    const sends = async (name: string, court: number) => {
      const player = await visit(bookAddress('2027-03-05 22:00', court), PHONE)
      await hold(player, { ...someone('Leo'), name })
      await fillProof(player)
      await proofButton(player).click()
      await expect(player.getByRole('heading', { level: 1 })).toHaveText("We're checking your payment")
      return player
    }
    const rejected = await sends('Leo Ocho', 2)
    const closed = await sends('Leo Nueve', 5)
    await ben.close()
    const late = await atDesk(visit, 'Mia')
    await chooseReason(late, 'Leo Ocho', 'Money did not arrive')
    await rejectButton(late).click()
    await expect(payment(late)).toContainText('Rejected: Leo Ocho')
    await see(late, 'b20-rejected-take-back')
    await whole(rejected, 'a18-rejected')
    await late.goto('/staff?panel=block')
    const panel = late.getByRole('dialog')
    await panel.getByRole('button', { name: 'Court 5' }).click()
    await panel.getByRole('group', { name: 'From' }).getByLabel('Hour').selectOption('22')
    await panel.getByLabel('Reason').fill('Rain')
    await panel.getByRole('button', { name: 'Show what it hits' }).click()
    await panel.getByRole('button', { name: /^Close, and take/ }).click()
    await expect(closed.getByRole('heading', { level: 1 })).not.toHaveText("We're checking your payment", { timeout: 15_000 })
    await whole(closed, 'a19-court-closed')
    await setClock('2027-03-05 18:50')
    await expect(mia.getByRole('heading', { level: 1 })).toHaveText('Your 15 minutes are over', { timeout: 20_000 })
    await whole(mia, 'a20-ran-out')
  })
})
