import type { Page } from '@playwright/test'
import type { QuoteRequest } from '../src/lib/api'
import { confirmed, held, holdAnswer, quote, TODAY, toCheck, tonight, venue } from './fixtures'
import { expect, test, type Api } from './harness'

/** Presses Tab until this has the focus. Whatever has the focus on the way has to show it. */
async function reach(page: Page, name: string) {
  for (let press = 0; press < 40; press++) {
    await page.keyboard.press('Tab')
    const { text, visible } = await page.locator(':focus').evaluate((element) => {
      const label = (element as HTMLInputElement).labels?.[0]
      const shown = label && element.matches('.sr-only') ? label : element
      return {
        text: (element.getAttribute('aria-label') ?? label?.textContent ?? element.textContent ?? '').trim(),
        visible: getComputedStyle(shown).outlineStyle !== 'none',
      }
    })
    expect(visible, `the focus on "${text}" can be seen`).toBe(true)
    if (text === name) return
  }
  throw new Error(`Tab does not reach "${name}"`)
}

/** SC-1 as Ana lives it, from the first page to the QR code, without a mouse. The answers are canned. */
async function book(page: Page, api: Api) {
  const { keyboard } = page
  const h1 = page.getByRole('heading', { level: 1 })
  api
    .on('GET /api/venue', venue())
    .on(`GET /api/days/${TODAY}`, tonight())
    .on('POST /api/quote', (request) => quote(request.postDataJSON() as QuoteRequest))
    .on('POST /api/bookings', holdAnswer())
    .on('GET /api/booking', held())
    .on('POST /api/booking/proof', () => {
      api.on('GET /api/booking', toCheck())
      return toCheck()
    })
  await page.goto('/')
  await page.getByText('Book Court 2').waitFor()
  await reach(page, 'Court 5')
  await keyboard.press('Space')
  await reach(page, 'Book Court 5')
  await keyboard.press('Enter')

  await expect(h1).toBeFocused()
  await reach(page, 'Name')
  await keyboard.type('Ana Reyes')
  await reach(page, 'Email')
  await keyboard.type('ana@example.com')
  await reach(page, 'Mobile number')
  await keyboard.type('0917 000 0001')
  await keyboard.press('Enter')

  await expect(page.getByRole('timer')).toBeVisible()
  await reach(page, 'Copy the amount')
  await keyboard.press('Enter')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('400.00')
  await reach(page, 'Add your screenshot')
  const chooser = page.waitForEvent('filechooser')
  await keyboard.press('Enter')
  await (await chooser).setFiles({ name: 'screenshot.png', mimeType: 'image/png', buffer: Buffer.from('a picture') })
  await reach(page, 'Reference number')
  await keyboard.type('5021334771209')
  await keyboard.press('Enter')
  await expect(h1).toHaveText("We're checking your payment")

  api.on('GET /api/booking', confirmed())
  await page.clock.runFor(10_000)
  await expect(h1).toHaveText('Court 2 is yours')
  const download = page.waitForEvent('download')
  await reach(page, 'Save to photos')
  await keyboard.press('Enter')
  expect((await download).suggestedFilename()).toBe('KT7-42Q.png')
}

test('[NFR-13] keyboard only: SC-1', ({ page, api }) => book(page, api))

test('[design-motion] with reduced motion booking works the same with the keyboard', async ({ page, api }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await book(page, api)
})
