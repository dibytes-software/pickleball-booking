import type { Page } from '@playwright/test'
import type { ApproveRequest, BlockRequest, RejectRequest, WalkInRequest } from '../src/lib/api'
import { momentOf } from '../src/lib/format'
import { ANA, block, counter, decided, desk, deskDay, door, hits, LEO, line, MIA, payment, RAMON, REASON_NEEDED, record, reused, USED, walkedIn } from './desk.fixtures'
import { problem, TODAY } from './fixtures'
import { expect, noConnection, refuse, test } from './harness'

// What the desk does. How it looks is in desk.screens.spec.ts.

const DESK = 'GET /api/staff/desk'
const APPROVE = 'POST /api/staff/payments/p1/approve'
const WIDE = { width: 1280, height: 800 }
const lines = (page: Page) => page.locator('.queue li b')
const card = (page: Page) => page.locator('.pay')
const approve = (page: Page) => page.getByRole('button', { name: 'Money arrived, approve' })

test.beforeEach(({ page }) => page.setViewportSize(WIDE))

const AGAIN = [...USED, { what: 'number' as const, code: 'QW3-7TN', day: '2027-03-01' }]
const OFTEN = [...AGAIN, ...['AA2-2AA', 'BB3-3BB'].map((code) => ({ what: 'number' as const, code, day: '2027-03-02' }))]
for (const [often, used_before] of [['once', USED], ['twice', AGAIN]] as const) test(`[screen-desk] the queue, the open payment with its screenshot and five courts are in view at 1280 by 800, with a number used ${often} before`, async ({ page, api }) => {
  counter(api).on('GET /api/staff/payments/p1', { ...reused(), used_before, paper_invoice: true })
  await page.goto('/staff')
  await expect(card(page).getByRole('heading', { name: 'Leo Santos' })).toBeVisible()
  for (const what of [
    lines(page).last(),
    card(page).locator('.shot'),
    approve(page),
    page.getByRole('button', { name: 'Reject with a reason' }),
    page.getByRole('list', { name: 'Court 5' }),
  ]) {
    const box = await what.boundingBox()
    expect(box && box.y >= 0 && box.y + box.height, String(what)).toBeLessThanOrEqual(800)
  }
  expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBeLessThanOrEqual(800)
})

test('[screen-desk] on a phone the courts open at the present hour', async ({ page, api }) => {
  await page.setViewportSize({ width: 360, height: 740 })
  counter(api)
  await page.goto('/staff')
  await page.locator('.lanes').scrollIntoViewIfNeeded() // down to the courts; sideways nothing moves
  await expect(page.locator('.hrs > .at')).toBeInViewport({ ratio: 1 })
})

test('[screen-desk] oldest first, and an urgent payment is marked where it stands', async ({ page, api }) => {
  counter(api).on(DESK, desk([LEO, { ...RAMON, sent_at: LEO.sent_at }, MIA, ANA]))
  await page.goto('/staff')
  await expect(lines(page)).toHaveText(['Leo Santos', 'Ramon Lim', 'Mia Cruz', 'Ana Reyes'])
  await expect(page.locator('.queue li').nth(2)).toContainText('Urgent, 11 min')
  await expect(page.locator('.queue .mark').filter({ hasText: 'Urgent, 11 min' })).toHaveCSS('border-top-width', '2px')
  await expect(page.locator('.queue li').nth(1)).not.toContainText('Urgent')
  // a screen reader reads a line in one go: who, how much, how, where and when, and how long it waits
  await expect(page.locator('.queue li a').first()).toHaveAccessibleName('Leo Santos ₱400.00 GCash, Court 4, 6 to 7 PM Urgent, 14 min')
  await expect(page.locator('.queue li a').last()).toHaveAccessibleName('Ana Reyes ₱400.00 GCash, Court 2, 7 to 8 PM waits 6 min')
})

test('with forced colours the open payment and the page one is on still differ from the others', async ({ page, api }) => {
  await page.emulateMedia({ forcedColors: 'active' })
  counter(api).on(DESK, desk([MIA, ANA]))
  await page.goto('/staff')
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeVisible()
  const [open, waiting] = await page.locator('.queue li a').evaluateAll((all) => all.map((link) => getComputedStyle(link).backgroundColor))
  expect(open).not.toBe(waiting)
  const foot = (name: string) => page.getByRole('link', { name, exact: true }).evaluate((link) => getComputedStyle(link).borderBottomColor)
  expect(await foot('Desk')).not.toBe(await foot('Money'))
})

test('[screen-desk] a new proof appears by itself and moves nothing that the clerk is reading', async ({ page, api }) => {
  counter(api).on(DESK, desk([MIA, ANA]))
  await page.goto('/staff')
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeVisible()
  await page.getByLabel('What arrived').fill('850')
  const before = await card(page).boundingBox()
  api.on(DESK, desk([LEO, MIA, ANA, line('p9', 'Carla Diaz', { code: 'CD3-4EF' })]))
  await page.clock.runFor(5500)
  await expect(lines(page)).toHaveText(['Leo Santos', 'Mia Cruz', 'Ana Reyes', 'Carla Diaz'])
  await expect(page).toHaveTitle(/^4 to check/)
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeVisible()
  await expect(page.getByLabel('What arrived')).toHaveValue('850')
  expect(await card(page).boundingBox()).toEqual(before)
  expect(api.called(DESK).every((request) => request.headers().background === '1')).toBe(true)
})

test('[screen-desk] approving sends what arrived once, and the next oldest opens with the focus on it', async ({ page, api }) => {
  counter(api).on(APPROVE, () => {
    api.on(DESK, desk([MIA, ANA, RAMON]))
    return decided(LEO, 'approved')
  })
  await page.goto('/staff')
  await expect(page.getByLabel('What arrived')).toHaveValue('400.00')
  await page.getByLabel('What arrived').fill('₱1,400')
  await approve(page).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  await expect(card(page).locator('.said')).toContainText('Approved: Leo Santos, Court 4, 6 to 7 PM. The email goes out now. The extra money stands on To settle.')
  await expect(lines(page)).toHaveText(['Mia Cruz', 'Ana Reyes', 'Ramon Lim'])
  const sent = api.called(APPROVE)
  expect(sent.map((request) => request.postDataJSON() as ApproveRequest)).toEqual([{ amount_arrived: '1400.00' }])
  expect(sent[0].headers()['idempotency-key']).toMatch(/^[0-9a-f-]{36}$/)
})

test('[screen-desk] a double press approves one payment: the next one, in the same place, waits a second', async ({ page, api }) => {
  const NEXT = 'POST /api/staff/payments/p2/approve'
  counter(api)
    .on(APPROVE, () => {
      api.on(DESK, desk([MIA, ANA, RAMON]))
      return decided(LEO, 'approved')
    })
    .on(NEXT, decided(MIA, 'approved'))
  await page.goto('/staff')
  await approve(page).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  const { x, y, width, height } = (await approve(page).boundingBox())!
  await page.mouse.click(x + width / 2, y + height / 2)
  await expect(approve(page)).toBeEnabled()
  expect(api.called(NEXT)).toEqual([])
  await page.mouse.click(x + width / 2, y + height / 2)
  await expect.poll(() => api.called(NEXT).length).toBe(1)
})

test('[screen-desk] six courts are in view, also after a decision, and the next screenshot is as large as the last', async ({ page, api }) => {
  const day = deskDay()
  const six = (queue = [LEO, MIA, ANA, RAMON]) => desk(queue, { day: { ...day, courts: [...day.courts, { id: 6, name: 'Court 6' }] } })
  counter(api).on(DESK, six())
  for (const [what, end] of [['approve', 'approved'], ['reject', 'rejected']] as const) {
    api.on(`POST /api/staff/payments/p1/${what}`, () => {
      api.on(DESK, six([MIA, ANA, RAMON]))
      return { ...decided(LEO, end), paper_invoice: true }
    })
    api.on(DESK, six())
    await page.goto('/staff')
    await expect(card(page).getByRole('heading', { name: 'Leo Santos' })).toBeVisible()
    const shot = async () => (await card(page).locator('.shot').boundingBox())!.height
    const before = await shot()
    if (what === 'approve') await approve(page).click()
    else {
      await page.getByRole('button', { name: 'Reject with a reason' }).click()
      await page.getByLabel('Why it is rejected').selectOption('Used before')
      await page.getByRole('button', { name: 'Reject and tell the player' }).click()
    }
    await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
    expect(await shot(), end).toBeGreaterThanOrEqual(before)
    const last = (await page.getByRole('list', { name: 'Court 6' }).boundingBox())!
    expect(last.y + last.height, end).toBeLessThanOrEqual(800)
  }
})

test('[screen-desk] a number that was used before names the booking and its date, and approving asks why', async ({ page, api }) => {
  counter(api).on('GET /api/staff/payments/p1', reused()).on(APPROVE, decided(LEO, 'approved'))
  await page.goto('/staff')
  await expect(card(page).locator('.warn')).toContainText('This reference number was used on 3 Dec for booking M4P-9RD.')
  await expect(card(page).locator('.warn')).toHaveCSS('border-top-width', '3px')
  await expect(card(page).getByRole('link', { name: 'M4P-9RD' })).toHaveAttribute('href', '/staff/bookings/M4P-9RD')
  await approve(page).click()
  const why = page.getByLabel('To approve anyway, write why')
  await expect(why).toBeFocused()
  expect(api.called(APPROVE)).toEqual([])
  await why.fill('Paid twice by mistake, both arrived')
  await approve(page).click()
  await expect.poll(() => api.called(APPROVE).map((request) => request.postDataJSON() as ApproveRequest)).toEqual([
    { amount_arrived: '400.00', reuse_reason: 'Paid twice by mistake, both arrived' },
  ])
})

test('[screen-desk] several bookings with the same proof are named in one sentence, and after three only counted', async ({ page, api }) => {
  counter(api).on('GET /api/staff/payments/p1', { ...reused(), used_before: AGAIN })
  await page.goto('/staff')
  const warning = card(page).locator('.warn p')
  await expect(warning).toHaveText(['This reference number was used on 3 Dec for booking M4P-9RD and on 1 Mar for booking QW3-7TN.'])
  await expect(warning.getByRole('link')).toHaveText(['M4P-9RD', 'QW3-7TN'])
  api.on('GET /api/staff/payments/p1', { ...reused(), used_before: OFTEN })
  await page.reload()
  await expect(warning).toHaveText([
    'This reference number was used on 3 Dec for booking M4P-9RD, on 1 Mar for booking QW3-7TN, on 2 Mar for booking AA2-2AA and 1 more.',
  ])
  const fifth = await page.getByRole('list', { name: 'Court 5' }).boundingBox()
  expect(fifth && fifth.y + fifth.height).toBeLessThanOrEqual(WIDE.height)
})

test('[screen-desk, screen-offline-desk] before the permit the paper number is asked after the approval, waits for the connection, and says when it belongs to another booking', async ({ page, api }) => {
  const NUMBER = 'POST /api/staff/bookings/LE9-4QT/paper-number'
  counter(api)
    .on(APPROVE, { ...decided(LEO, 'approved'), paper_invoice: true })
    .on(NUMBER, () => refuse(409, problem('number_used', 'Paper invoice 000124 already belongs to another booking.')))
  await page.goto('/staff')
  await approve(page).click()
  const number = card(page).getByLabel('Number on the paper invoice, now or later')
  await expect(number).toBeVisible()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  expect(await page.evaluate(() => document.documentElement.scrollHeight), 'the courts stay in view').toBeLessThanOrEqual(800)
  api.on(DESK, noConnection)
  await page.clock.runFor(6000)
  await expect(page.getByRole('button', { name: 'Save number' })).toBeDisabled()
  api.on(DESK, desk([MIA, ANA, RAMON]))
  await page.clock.runFor(5500)
  await expect(page.getByRole('button', { name: 'Save number' })).toBeEnabled()
  await number.fill('000124')
  await page.keyboard.press('Enter')
  await expect(number).toHaveAccessibleDescription('Paper invoice 000124 already belongs to another booking.')
  api.on(NUMBER, record({ paper_number: '000125' }))
  await number.fill('000125')
  await page.getByRole('button', { name: 'Save number' }).click()
  await expect(card(page).locator('.said')).toContainText('Paper invoice 000125 belongs to this booking now.')
  expect(api.called(NUMBER).at(-1)!.postDataJSON()).toEqual({ number: '000125', date: TODAY })
})

test('[screen-desk] what somebody has typed is not lost without a question, and what stays or is saved asks nothing', async ({ page, api }) => {
  counter(api).on('GET /api/staff/payments/p1', reused()).on(APPROVE, decided(LEO, 'approved'))
  const question = page.getByRole('dialog', { name: 'Leave without saving?' })
  const [mia, why] = [page.getByRole('link', { name: /^Mia Cruz ₱/ }), page.getByLabel('To approve anyway, write why')]
  await page.goto('/staff?payment=p1')
  await why.fill('Paid twice by mistake')
  await page.getByRole('button', { name: 'Add a walk-in' }).click()
  const name = page.getByRole('dialog', { name: 'Add a walk-in' }).getByLabel('Name', { exact: true })
  await expect(name).toBeFocused()
  await name.fill('Ramon')
  await mia.click()
  await question.getByRole('button', { name: 'Stay here' }).click()
  await expect(name).toHaveValue('Ramon')
  await page.getByRole('button', { name: 'Cancel' }).click()
  await expect(name).toHaveCount(0)
  await expect(why).toHaveValue('Paid twice by mistake')
  await mia.click()
  await expect(question).toBeVisible()
  await question.getByRole('button', { name: 'Stay here' }).click()
  await approve(page).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  await expect(question).toHaveCount(0)
})

test('[screen-desk] rejecting shows what the player reads, and can be taken back', async ({ page, api }) => {
  counter(api)
    .on('POST /api/staff/payments/p1/reject', () => {
      api.on(DESK, desk([MIA, ANA, RAMON]))
      return decided(LEO, 'rejected')
    })
    .on('POST /api/staff/payments/p1/take-back', () => {
      api.on(DESK, desk())
      return payment(LEO)
    })
  await page.goto('/staff')
  await page.getByRole('button', { name: 'Reject with a reason' }).click()
  await expect(page.getByLabel('Why it is rejected')).toBeFocused()
  await page.getByRole('button', { name: 'Reject and tell the player' }).click()
  await expect(page.getByLabel('Why it is rejected')).toHaveAccessibleDescription('Choose the reason. The player reads it.')
  await page.getByLabel('Why it is rejected').selectOption('Reference number not found')
  await expect(card(page)).toContainText('Leo Santos reads: We could not find the reference number.')
  await page.getByRole('button', { name: 'Reject and tell the player' }).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  expect(api.called('POST /api/staff/payments/p1/reject').map((request) => request.postDataJSON() as RejectRequest)).toEqual([
    { reason: 'number_not_found', amount_arrived: '0.00' },
  ])
  await page.getByRole('button', { name: 'Take it back' }).click()
  await expect(card(page).getByRole('heading', { name: 'Leo Santos' })).toBeVisible()
  await expect(card(page).locator('.said')).toContainText('Taken back: Leo Santos')
  await expect(lines(page)).toHaveCount(4)
})

test('[screen-desk] somebody else was first: the decision is shown, nothing changes, the next one opens', async ({ page, api }) => {
  counter(api).on(APPROVE, () => {
    api.on(DESK, desk([MIA, ANA, RAMON]))
    return refuse(409, problem('decided', 'Already approved by Mia, 5:12 PM', { data: decided(LEO, 'approved', 'Mia', '2027-03-03T09:12:00Z') }))
  })
  await page.goto('/staff')
  await approve(page).click()
  await expect(card(page).locator('.said')).toHaveText('Already approved by Mia, 5:12 PM. Nothing was changed. Showing the next one.')
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
})

test('[screen-desk] decided elsewhere while it lies open: it stays until the clerk goes on', async ({ page, api }) => {
  counter(api)
  await page.goto('/staff')
  await expect(approve(page)).toBeVisible()
  api.on(DESK, desk([MIA, ANA, RAMON])).on('GET /api/staff/payments/p1', decided(LEO, 'approved', 'Mia', '2027-03-03T09:12:00Z'))
  await page.clock.runFor(5500)
  await expect(lines(page)).toHaveCount(3)
  await page.clock.runFor(5500)
  await expect(card(page)).toContainText('Already approved by Mia, 5:12 PM.')
  await expect(approve(page)).toHaveCount(0)
  await page.getByRole('button', { name: 'Show the next one' }).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeVisible()
})

test('[screen-desk] a wrong reference number is corrected in place', async ({ page, api }) => {
  counter(api).on('POST /api/staff/payments/p1/reference', payment(LEO, { reference_number: '5021334771200' }))
  await page.goto('/staff')
  await page.getByRole('button', { name: 'Correct' }).click()
  const field = page.getByLabel('Reference number on the screenshot')
  await expect(field).toBeFocused()
  await field.fill('5021 334 771 200')
  await field.press('Enter')
  await expect(card(page).locator('.reference')).toHaveText('5021334771200')
  await expect(field).toHaveCount(0)
})

test('[screen-desk] at 768 the open payment covers the list and has a way back', async ({ page, api }) => {
  counter(api)
  await page.setViewportSize({ width: 768, height: 1024 })
  await page.goto('/staff')
  await expect(card(page)).toBeHidden()
  await page.getByRole('link', { name: /Mia Cruz.*Urgent/ }).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  await expect(lines(page).first()).toBeHidden()
  await page.getByRole('link', { name: 'Back to the list' }).click()
  await expect(card(page)).toBeHidden()
  await expect(page.getByRole('heading', { level: 1 })).toBeFocused()
})

test('[screen-desk] the scan field takes a code to the door page, and never through the address', async ({ page, api }) => {
  counter(api).on('POST /api/staff/check-in', door('in', 'Court 2, 7 to 8 PM, Ana Reyes, paid'))
  await page.goto('/staff')
  await page.getByLabel('Scan a QR code or type a booking code').fill('kt7 42q')
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL('/staff/check-in')
  await expect(page.getByText('Court 2, 7 to 8 PM, Ana Reyes, paid')).toBeVisible()
  expect(api.called('POST /api/staff/check-in').map((request) => request.postDataJSON())).toEqual([{ code: 'kt7 42q' }])
})

test.describe('with the worker of the counter', () => {
  test.use({ serviceWorkers: 'allow' })
  const kept = (page: Page) =>
    page.evaluate(async () => {
      const files = await Promise.all((await caches.keys()).map(async (name) => (await caches.open(name)).keys()))
      return { last: sessionStorage.length, files: files.flat().map((file) => new URL(file.url).pathname) }
    })
  const ready = async (page: Page, api: Parameters<typeof counter>[0]) => {
    counter(api)
    await page.goto('/staff')
    await expect.poll(async () => (await kept(page)).files, { timeout: 15_000 }).toEqual(expect.arrayContaining(['/staff', '/media/felt.webp']))
  }

  test('[screen-offline-desk] a reload without a connection shows the last list, its time and the courts', async ({ page, context, api }) => {
    await ready(page, api)
    api.cut()
    await context.setOffline(true)
    await page.reload()
    await expect(page.getByText(/^No connection\. Last updated 5:15 PM\./)).toBeVisible()
    await expect(page.getByRole('list', { name: 'Court 2' })).toContainText('Ana Reyes')
    await expect(lines(page)).toHaveCount(4)
    await expect(page.getByRole('button', { name: 'Add a walk-in' })).toBeDisabled()
  })

  test('[screen-offline-desk] the textures are kept although the browser reports none of them and other files twice', async ({ page, api }) => {
    await page.addInitScript(() => {
      const all = PerformanceObserverEntryList.prototype.getEntries
      PerformanceObserverEntryList.prototype.getEntries = function () {
        const reported = all.call(this).filter(({ name }) => !name.endsWith('.webp'))
        return [...reported, ...reported]
      }
    })
    await ready(page, api)
    expect((await kept(page)).files).toEqual(expect.arrayContaining(['green', 'navy', 'gold', 'cream'].map((name) => `/media/${name}.webp`)))
  })

  test('after signing out nothing of the desk is left on the device, and no answer was ever among the files', async ({ page, api }) => {
    await ready(page, api)
    const { last, files } = await kept(page)
    expect(last).toBe(1)
    expect(files.filter((name) => !/^\/(staff$|assets\/|media\/)/.test(name))).toEqual([])
    api.on('POST /api/staff/sign-out', {})
    await page.getByRole('button', { name: 'Sign out' }).click()
    await expect(page).toHaveURL('/staff/sign-in')
    await expect.poll(() => kept(page)).toEqual({ last: 0, files: [] })
  })
})

for (const width of [360, 1280]) {
  test(`[NFR-12] wider text spacing cuts nothing off in the courts, ${width} wide`, async ({ page, api }) => {
    await page.setViewportSize({ width, height: 800 })
    counter(api)
    await page.goto('/staff')
    const words = page.locator('.lane a > :not(.sr-only)')
    await expect(words.filter({ hasText: 'Did not come' })).toHaveCount(1)
    await page.evaluate(() => {
      const wider = new CSSStyleSheet()
      wider.replaceSync('* { line-height: 1.5 !important; letter-spacing: .12em !important; word-spacing: .16em !important }')
      document.adoptedStyleSheets = [wider]
    })
    const cut = await words.evaluateAll((all) => all.filter((one) => one.scrollWidth > one.clientWidth || one.scrollHeight > one.clientHeight).map((one) => one.textContent))
    expect(cut).toEqual([])
  })
}

test('[screen-offline-desk] without a connection the courts stay, the time is told, and nothing can be changed until it is back', async ({ page, api }) => {
  const three = desk([MIA, ANA, RAMON])
  counter(api).on('POST /api/staff/payments/p1/reject', () => {
    api.on(DESK, three)
    return decided(LEO, 'rejected')
  })
  await page.goto('/staff')
  await page.getByRole('button', { name: 'Reject with a reason' }).click()
  await page.getByLabel('Why it is rejected').selectOption('Used before')
  await page.getByRole('button', { name: 'Reject and tell the player' }).click()
  await expect(card(page).getByRole('heading', { name: 'Mia Cruz' })).toBeFocused()
  await expect(approve(page)).toBeEnabled()
  api.on(DESK, noConnection)
  await page.clock.runFor(6000)
  await expect(page.getByText(/^No connection\. Last updated 5:15 PM\.$/)).toBeVisible()
  await expect(page.getByRole('list', { name: 'Court 4' })).toContainText('Tina Yu')
  for (const name of ['Take it back', 'Correct', 'Money arrived, approve', 'Reject with a reason', 'Block courts', 'Add a walk-in']) {
    await expect(page.getByRole('button', { name, exact: true }), name).toBeDisabled()
  }
  // what stays on changes no booking and no money
  await expect(page.getByRole('button', { disabled: false })).toHaveCount(3)
  for (const name of ['Sign out', 'Copy the reference number', 'Enlarge the screenshot from Mia Cruz']) await expect(page.getByRole('button', { name })).toBeEnabled()
  await expect(card(page)).toContainText('These buttons are off until the connection is back.')
  api.on(DESK, three)
  await page.clock.runFor(5500)
  await expect(approve(page)).toBeEnabled()
  await expect(page.getByText(/^No connection/)).toHaveCount(0)
  // the panels lie open when the connection goes
  for (const [opens, button, why] of [
    ['Add a walk-in', '₱400.00 is paid, book Court 3, 5 to 6 PM', 'No connection. Write the sale on paper and add it here later.'],
    ['Block courts', 'Show what it hits', 'These buttons are off until the connection is back.'],
  ]) {
    await page.getByRole('button', { name: opens }).click()
    const panel = page.getByRole('dialog', { name: opens })
    await expect(panel.getByRole('button', { name: button })).toBeEnabled()
    api.on(DESK, noConnection)
    await page.clock.runFor(6000)
    await expect(panel.getByRole('button', { name: button })).toBeDisabled()
    await expect(panel).toContainText(why)
    api.on(DESK, three)
    await page.clock.runFor(5500)
    await expect(panel.getByRole('button', { name: button })).toBeEnabled()
    await panel.getByRole('button', { name: 'Cancel' }).click()
  }
  // with nothing to check, the reason stands next to the two buttons that are left
  api.on(DESK, desk([]))
  await page.goto('/staff')
  await expect(page.getByRole('button', { name: 'Block courts' })).toBeEnabled()
  api.on(DESK, noConnection)
  await page.clock.runFor(6000)
  await expect(page.getByRole('button', { name: 'Block courts' })).toBeDisabled()
  await expect(page.getByText('These buttons are off until the connection is back.')).toBeVisible()
})

test('[screen-desk] a walk-in: the queue stays in view, the price comes from the server, and the link stands there as a QR code', async ({ page, api }) => {
  counter(api).on('POST /api/staff/walk-ins', walkedIn())
  await page.goto('/staff')
  await page.getByLabel('What arrived').fill('850')
  await page.getByRole('button', { name: 'Add a walk-in' }).click()
  const panel = page.getByRole('dialog', { name: 'Add a walk-in' })
  await expect(lines(page).first()).toBeInViewport()
  await expect(approve(page)).toBeHidden()
  // the running hour is free on court 3 only
  // in view from the start, because Enter in the name books it
  await expect(panel.getByLabel('Name', { exact: true })).toBeFocused()
  await expect(panel.getByRole('button', { name: '₱400.00 is paid, book Court 3, 5 to 6 PM' })).toBeInViewport({ ratio: 1 })
  await expect(panel.getByText('To collect, Cash')).toBeInViewport({ ratio: 1 })
  await panel.getByRole('button', { name: /^7 ?PM/ }).click()
  await panel.getByRole('button', { name: 'Court 5', exact: true }).click()
  await panel.getByLabel('Name', { exact: true }).fill('Ramon')
  await panel.getByRole('button', { name: 'GCash' }).click()
  await panel.getByLabel('Reference number').fill('5021 334 771 999')
  await panel.getByRole('button', { name: '₱400.00 is paid, book Court 5, 7 to 8 PM' }).click()
  await expect(page.getByRole('dialog', { name: 'Ramon is booked' })).toBeVisible()
  await expect(page.getByRole('img', { name: "QR code of the booking's private link" })).toBeVisible()
  expect(api.called('POST /api/staff/walk-ins').map((request) => request.postDataJSON() as WalkInRequest)).toEqual([
    {
      court_id: 5, hours: [momentOf(TODAY, 19)], name: 'Ramon', email: null, mobile: null, method: 'gcash',
      reference_number: '5021 334 771 999', discount: null, company: null, paper: null,
    },
  ])
  await page.getByRole('button', { name: 'Done' }).click()
  await expect(page.getByLabel('What arrived')).toHaveValue('850')
})

test('[screen-desk] a walk-in with a number that was used before asks why, until the number changes', async ({ page, api }) => {
  const WALK_IN = 'POST /api/staff/walk-ins'
  const sent = () => api.called(WALK_IN).map((request) => (request.postDataJSON() as WalkInRequest).reuse_reason)
  counter(api).on(WALK_IN, () => refuse(400, REASON_NEEDED))
  await page.goto('/staff?panel=walk-in')
  const panel = page.getByRole('dialog', { name: 'Add a walk-in' })
  const [number, book] = [panel.getByRole('textbox', { name: 'Reference number' }), panel.getByRole('button', { name: /is paid, book/ })]
  await panel.getByLabel('Name', { exact: true }).fill('Ramon')
  await panel.getByRole('button', { name: 'GCash' }).click()
  await number.fill('5021 334 771 209')
  await book.click()
  const asks = panel.getByRole('group', { name: 'This reference number was used on 3 Dec for booking M4P-9RD.' })
  const why = asks.getByLabel('To approve anyway, write why')
  await expect(why).toBeFocused()
  await expect(asks.getByRole('link', { name: 'M4P-9RD' })).toHaveAttribute('href', '/staff/bookings/M4P-9RD')
  await expect(panel.getByText('This proof was used before.')).toHaveCount(0)

  await book.click()
  await expect(panel.getByText('Write the reason, 5 to 300 characters.')).toBeVisible()
  expect(sent()).toEqual([undefined])

  await number.fill('5021 334 771 999')
  await expect(asks).toHaveCount(0)
  await book.click()
  await why.fill('Paid twice, both arrived')
  api.on(WALK_IN, () => refuse(409, problem('taken', 'This time is taken.', { data: deskDay() })))
  await book.click()
  await expect(panel.getByText('This time is taken.')).toBeVisible()
  await expect(why).toHaveValue('Paid twice, both arrived')
  api.on(WALK_IN, walkedIn())
  await book.click()
  await expect(page.getByRole('dialog', { name: 'Ramon is booked' })).toBeVisible()
  expect(sent()).toEqual([undefined, undefined, 'Paid twice, both arrived', 'Paid twice, both arrived'])
})

for (const [width, height] of [[1280, 800], [1280, 600], [390, 844], [360, 640]]) {
  test(`[screen-desk] at ${width} by ${height} the foot of a walk-in stays in view and never covers what has the focus, also with a message in it`, async ({ page, api }) => {
    const message = 'This time is taken. Free then: Court 2, Court 3, Court 4, Court 5.'
    counter(api).on('POST /api/staff/walk-ins', () => refuse(409, problem('taken', message, { data: deskDay() })))
    await page.setViewportSize({ width, height })
    await page.goto('/staff?panel=walk-in')
    const panel = page.getByRole('dialog')
    const name = panel.getByLabel('Name', { exact: true })
    await name.fill('Ramon')
    await expect(panel.getByRole('button', { name: /is paid, book/ })).toBeInViewport({ ratio: 1 })
    await name.press('Enter')
    await expect(panel.getByText(message)).toBeInViewport({ ratio: 1 })
    const covered = () => page.evaluate(() => {
      const [on, foot] = [document.activeElement!, document.querySelector('.panel .foot')!]
      if (!on.closest('.panel') || foot.contains(on) || foot.compareDocumentPosition(on) & Node.DOCUMENT_POSITION_FOLLOWING) return ''
      return on.getBoundingClientRect().bottom > foot.getBoundingClientRect().top ? on.outerHTML.slice(0, 120) : ''
    })
    for (const key of ['Tab', 'Shift+Tab']) {
      await name.focus()
      for (let i = 0; i < 30; i++) {
        await page.keyboard.press(key)
        expect(await covered(), `${key} ${i}`).toBe('')
      }
    }
  })
}

test('[screen-desk] a sale on paper from an earlier day carries its number and its date', async ({ page, api }) => {
  counter(api)
    .on('POST /api/staff/walk-ins', walkedIn())
    .on(DESK, (request) => (request.url().includes('day=') ? desk(undefined, { day: deskDay({ day: '2027-03-02', taken: [] }) }) : desk()))
  await page.goto('/staff?panel=walk-in')
  const panel = page.getByRole('dialog')
  await panel.getByLabel('It was sold on paper while the app was down').check()
  await panel.getByLabel('Day', { exact: true }).fill('2027-03-02')
  await panel.getByRole('button', { name: /^9 ?AM/ }).click()
  await panel.getByRole('button', { name: /^10 ?AM/ }).click()
  await panel.getByLabel('Number on the paper invoice').fill('0042')
  await panel.getByLabel('Date on it').fill('2027-03-02')
  await panel.getByLabel('Name', { exact: true }).fill('Ana')
  await panel.getByRole('button', { name: /is paid, book Court 1, 9\sto\s11\sAM/ }).click()
  await expect.poll(() => api.called('POST /api/staff/walk-ins').length).toBe(1)
  const sent = api.called('POST /api/staff/walk-ins')[0].postDataJSON() as WalkInRequest
  expect(sent.paper).toEqual({ number: '0042', date: '2027-03-02' })
  expect(sent.hours).toEqual([momentOf('2027-03-02', 9), momentOf('2027-03-02', 10)])
  const asked = api.called('POST /api/staff/quote').at(-1)?.postDataJSON() as { paper: boolean }
  expect(asked.paper).toBe(true)
})

test('[screen-desk] a block shows what it hits before it asks for the yes, and shows the new list when that has changed', async ({ page, api }) => {
  const more = { ...hits(), hits: hits().hits.slice(0, 2), seen: 'seen-2' }
  counter(api)
    .on('POST /api/staff/blocks/look', hits())
    .on('POST /api/staff/blocks', () => refuse(409, problem('hits_changed', 'The bookings in this time have changed. Please look at the list again.', { data: more })))
  await page.goto('/staff')
  await page.getByRole('button', { name: 'Block courts' }).click()
  const panel = page.getByRole('dialog', { name: 'Block courts' })
  await panel.getByRole('button', { name: 'Show what it hits' }).click()
  await expect(panel).toContainText('Choose at least one court.')
  await expect(panel.getByLabel('Reason')).toHaveAccessibleDescription(/^Write the reason, 2 to 300 characters\./)
  await panel.getByLabel('Reason').fill('Rain')
  await panel.getByRole('button', { name: 'Court 2' }).click()
  await panel.getByRole('button', { name: 'Show what it hits' }).click()
  await expect(panel).toContainText('3 bookings lose their hours. Everybody who paid and gave an email hears about it at once.')
  await expect(panel).toContainText('Joy Lim')
  await expect(panel).toContainText('Goes to To settle₱800.00')
  expect(api.called('POST /api/staff/blocks')).toEqual([])
  await panel.getByRole('button', { name: 'Close, and take the hours from 3 bookings' }).click()
  await expect(panel).toContainText('The bookings in this time have changed.')
  await expect(panel).toContainText('2 bookings lose their hours.')
  api.on('POST /api/staff/blocks', block({ reason: 'Rain' }))
  await panel.getByRole('button', { name: 'Close, and take the hours from 2 bookings' }).click()
  await expect(page.getByRole('dialog', { name: 'Done' })).toContainText('Court 2 closed: Wed 3 Mar, 5 to 11 PM.')
  const sent = api.called('POST /api/staff/blocks').map((request) => request.postDataJSON() as BlockRequest)
  expect(sent.map(({ seen }) => seen)).toEqual(['seen-1', 'seen-2'])
  expect(sent[1]).toMatchObject({ court_ids: [2], starts_at: momentOf(TODAY, 17), ends_at: momentOf(TODAY, 23), reason: 'Rain' })
})

test('[screen-desk] a block that stands is made shorter, never longer, or removed', async ({ page, api }) => {
  counter(api).on('GET /api/staff/blocks/b1', block()).on('PUT /api/staff/blocks/b1', block())
  await page.goto('/staff')
  await page.getByRole('link', { name: /Closed: Net repair/ }).click()
  const panel = page.getByRole('dialog', { name: 'Closed: Net repair' })
  await expect(panel.getByRole('button', { name: 'Save the shorter block' })).toBeDisabled()
  await panel.getByRole('group', { name: 'Until' }).getByLabel('Hour').selectOption('6 PM')
  await panel.getByRole('button', { name: 'Save the shorter block' }).click()
  await expect(page.getByRole('dialog', { name: 'Done' })).toContainText('All other hours are open again.')
  expect(api.called('PUT /api/staff/blocks/b1').map((request) => request.postDataJSON() as object)).toEqual([
    { court_ids: [5], starts_at: momentOf(TODAY, 15), ends_at: momentOf(TODAY, 18) },
  ])
})
