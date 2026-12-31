import { expect } from '@playwright/test'
import { evening } from './evening'
import { bookAddress, fillProof, hold, holdButton, hour, proofButton, someone, test, typeDetails } from './players'
import { newSystem } from './program'
import { box, focused, forced, listen, note, PHONE, see, size, step, whole, wrong } from './walk'

// The walk of the second look once more, for new pictures and to compare. Not a test, and never merged.

test.use({ actionTimeout: 10_000 })

test('walk: players', async ({ visit }) => {
  test.setTimeout(10 * 60_000)
  await newSystem('2027-03-05 17:40')
  const { booked, checking, paying } = await evening(visit)

  await step('D-08 D-23 first page', async () => {
    for (const [width, height] of [[360, 640], [360, 740], [390, 844], [320, 640], [1280, 800]]) {
      const page = await visit('/', { viewport: { width, height } })
      await see(page, `home-${width}x${height}`)
      note(`home ${width}x${height}`, {
        main: await box(page.getByRole('link', { name: /^Book / })),
        days: await Promise.all((await page.locator('[data-day]').all()).map(box)),
        mine: await box(page.getByRole('link', { name: 'My booking' })),
        about: await box(page.getByRole('link', { name: /Prices, rules/ })),
        page: await size(page),
      })
      if (width === 1280) await whole(page, 'home-1280-whole')
    }
  })
  await step('hours', async () => {
    const page = await visit('/', PHONE)
    await hour(page, '8 PM').click()
    await whole(page, 'home-two-hours')
    await page.getByRole('button', { name: 'Another day' }).click()
    await whole(page, 'home-another-day')
    await whole(await visit('/?day=2027-03-06', PHONE), 'home-tomorrow')
  })

  await step('D-02 D-05 D-27 details', async () => {
    const page = await visit(bookAddress('2027-03-05 21:00', 5), PHONE)
    await see(page, 'book-first-view')
    await holdButton(page).click()
    await whole(page, 'book-empty')
    const errors: Record<string, unknown> = { empty: await wrong(page), focus: await focused(page) }
    const ana = someone('Ana')
    await page.getByLabel('Name', { exact: true }).fill(ana.name)
    errors.afterName = await wrong(page)
    await page.getByLabel('Email').fill('ana@')
    await holdButton(page).click()
    errors.halfEmail = await wrong(page)
    await page.getByLabel('Email').fill(ana.email)
    errors.afterEmail = await wrong(page)
    await page.getByLabel('Mobile number').fill(ana.mobile)
    errors.afterMobile = await wrong(page)
    note('book errors', errors)
    await whole(page, 'book-mended')
    const [other] = await Promise.all([page.context().waitForEvent('page'), page.getByRole('link', { name: 'How we use your details' }).click()])
    await other.waitForLoadState()
    await see(other, 'book-privacy-new-tab')
    note('book kept', { name: await page.getByLabel('Name', { exact: true }).inputValue(), email: (await page.getByLabel('Email').inputValue()) === ana.email })
    await other.close()
    await page.reload()
    note('book after a reload', { name: await page.getByLabel('Name', { exact: true }).inputValue() })
    await typeDetails(page, ana)
    await page.goBack().catch(() => null)
    note('book after Back', page.url())
    await page.goto(bookAddress('2027-03-05 21:00', 5))
    await page.getByLabel('Senior, PWD or athlete ID, 20% off').check()
    await whole(page, 'book-discount')
    await page.getByLabel('Senior, PWD or athlete ID, 20% off').uncheck()
    await hold(await visit(bookAddress('2027-03-05 21:00', 5)), someone('Leo'))
    await typeDetails(page, ana)
    await holdButton(page).click()
    await expect(page.getByRole('dialog')).toBeVisible()
    await see(page, 'book-someone-was-faster')
  })

  await step('D-01 D-02 D-06 D-07 D-21 D-22 pay', async () => {
    const page = await visit(bookAddress('2027-03-05 22:00', 3), PHONE)
    await hold(page, someone('Mia'))
    await see(page, 'pay-first-view')
    await whole(page, 'pay-whole')
    await proofButton(page).click()
    await whole(page, 'pay-empty')
    const errors: Record<string, unknown> = { empty: await wrong(page), focus: await focused(page) }
    await page.getByLabel('Add your screenshot').setInputFiles({ name: 'my-notes.txt', mimeType: 'text/plain', buffer: Buffer.from('no picture') })
    await proofButton(page).click()
    errors.noPicture = await wrong(page)
    await whole(page, 'pay-no-picture')
    await fillProof(page, '5021 334 771299')
    errors.mended = await wrong(page)
    note('pay errors', errors)
    await whole(page, 'pay-mended')
    await page.getByRole('button', { name: 'Copy the amount' }).click()
    await page.getByRole('button', { name: 'Maya', exact: true }).click()
    await see(page, 'pay-maya')
    // the browser closed the tab while she was in the wallet's app: another tab of the same browser
    const later = await page.context().newPage()
    await later.goto('/')
    await see(later, 'pay-lost-tab-home')
    await later.getByRole('link', { name: 'My booking' }).click()
    await expect(later.getByRole('timer')).toBeVisible()
    await see(later, 'pay-lost-tab-back')
    await page.getByRole('link', { name: 'See other courts' }).click()
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(/Play/)
    await whole(page, 'pay-see-other-courts')
    await page.close()
    await fillProof(later)
    await proofButton(later).click()
    await expect(later.getByRole('heading', { level: 1 })).toHaveText("We're checking your payment")
    const third = await later.context().newPage()
    await third.goto('/booking')
    await see(third, 'pay-new-tab-after-proof')
    note('what the browser keeps after the proof', await third.evaluate(() => JSON.stringify({ ...localStorage }).replace(/[\w-]{12,}/g, 'x')))
  })

  await step('D-24 D-25 after paying', async () => {
    await whole(await visit(booked, { viewport: { width: 360, height: 740 } }), 'yours-360')
    await whole(await visit(booked, { viewport: { width: 320, height: 640 } }), 'yours-320')
    await whole(await visit(checking, PHONE), 'checking-360')
    await whole(await visit(paying, { viewport: { width: 320, height: 640 } }), 'pay-320')
    await whole(await visit('/booking', PHONE), 'no-link')
    await whole(await visit('/nothing-here', PHONE), 'not-found')
    await whole(await visit('/about', { viewport: { width: 390, height: 844 } }), 'about-390')
    await whole(await visit('/about', { viewport: { width: 1280, height: 800 } }), 'about-1280')
  })

  await step('D-03 forced colours', async () => {
    for (const [name, address] of [['home', '/'], ['pay', paying], ['checking', checking], ['yours', booked], ['book', bookAddress('2027-03-05 22:00', 2)]]) {
      await forced(await visit(address, { viewport: { width: 390, height: 844 } }), name, 390)
    }
  })
  await step('400 percent', async () => {
    const small = { viewport: { width: 320, height: 200 } }
    for (const [name, address] of [['home', '/'], ['pay', paying], ['yours', booked]]) {
      const page = await visit(address, small)
      await see(page, `z-${name}`)
      note(`zoom ${name}`, await size(page))
    }
  })
  await step('reader', async () => {
    for (const [name, address] of [['home', '/'], ['book', bookAddress('2027-03-05 22:00', 2)], ['pay', paying], ['yours', booked], ['about', '/about']]) await listen(await visit(address), name)
  })

  await step('press', async () => {
    for (const reducedMotion of ['no-preference', 'reduce'] as const) {
      const page = await visit('/', { reducedMotion })
      const court = page.locator('[data-court=any]')
      await court.waitFor()
      await court.hover()
      const before = await page.evaluate(() => [...document.querySelectorAll('body *')].map((el) => el.getBoundingClientRect().top))
      await page.mouse.down()
      const during = await court.evaluate((el) => el.getAnimations().map((one) => `${(one as CSSTransition).transitionProperty} ${one.effect?.getTiming().duration} ms`))
      await page.waitForTimeout(200)
      const after = await page.evaluate(() => [...document.querySelectorAll('body *')].map((el) => el.getBoundingClientRect().top))
      const moved = after.map((top, at) => Math.round((top - before[at]) * 100) / 100).filter((by) => by !== 0)
      note(`press ${reducedMotion}`, { during, moved, transform: await court.evaluate((el) => getComputedStyle(el).transform) })
      await page.mouse.up()
    }
  })
})
