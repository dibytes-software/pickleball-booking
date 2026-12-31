import { randomInt } from 'node:crypto'
import { expect, test as base, type BrowserContextOptions, type Locator, type Page } from '@playwright/test'
import { decodeQR } from 'qr/decode.js'
import { momentIn, outbox, programTime, type Mail } from './program'

/** `visit()` opens the site as somebody new: a browser of their own, on an internet connection of their own as the host
 *  reports it, with a clock that agrees with the program's. So set the program's clock first.
 *  The test fails when a page logs an error or breaks the content policy. */
export const test = base.extend<{ visit: (address?: string, more?: BrowserContextOptions) => Promise<Page> }>({
  visit: async ({ browser }, give) => {
    const contexts: { close: () => Promise<void> }[] = []
    const errors: string[] = []
    await give(async (address = '/', more = {}) => {
      const connection = `10.${randomInt(256)}.${randomInt(256)}.${randomInt(256)}`
      const context = await browser.newContext({ extraHTTPHeaders: { 'x-real-ip': connection }, ...more })
      contexts.push(context)
      const page = await context.newPage()
      page.on('pageerror', (error) => errors.push(String(error)))
      page.on('console', (line) => {
        // the browser itself reports every answer that is not 2xx; those are part of the tests
        if (line.type() === 'error' && !line.text().startsWith('Failed to load resource')) errors.push(line.text())
      })
      await page.clock.install({ time: new Date(await programTime()) })
      await page.goto(address)
      return page
    })
    await Promise.all(contexts.map((context) => context.close()))
    expect(errors, 'errors that pages logged').toEqual([])
  },
})
export { expect } from '@playwright/test'

export type Person = { name: string; email: string; mobile: string }
/** Nobody else has this address or this number, so the limits for one person never meet another test. */
export function someone(name: string): Person {
  const digits = String(randomInt(1e8, 1e9))
  return { name, email: `${name.toLowerCase()}.${digits}@example.com`, mobile: `09${digits}` }
}

export const h1 = (page: Page) => page.getByRole('heading', { level: 1 })
/** The piece of an hour on the first page: `hour(page, '7 PM')`. */
export const hour = (page: Page | Locator, label: string) => page.getByRole('button', { name: new RegExp(`^${label.replace(' ', ' ?')}`) })
export const chosenHours = (page: Page | Locator) => page.getByRole('button', { name: /^\d+ ?[AP]M/, pressed: true })

/** Taps the hours on the first page until these and no others lie face up. */
export async function chooseHours(page: Page | Locator, ...labels: string[]) {
  const [first, ...more] = labels.map((label) => hour(page, label))
  await expect(first).toBeEnabled()
  if ((await first.getAttribute('aria-pressed')) === 'false') await first.click()
  await expect(first).toHaveAttribute('aria-pressed', 'true')
  // the hour that was chosen before was its neighbour and stayed: give it back
  if ((await chosenHours(page).count()) > 1) await chosenHours(page).first().click()
  for (const next of more) await next.click()
  await expect(chosenHours(page)).toHaveCount(labels.length)
  for (const one of [first, ...more]) await expect(one).toHaveAttribute('aria-pressed', 'true')
}

export async function typeDetails(page: Page, { name, email, mobile }: Person) {
  await page.getByLabel('Name', { exact: true }).fill(name)
  await page.getByLabel('Email').fill(email)
  await page.getByLabel('Mobile number').fill(mobile)
}
export const holdButton = (page: Page) => page.getByRole('button', { name: 'Hold my court for 15 minutes' })

/** The page for the details of these hours, as the first page links to it. Without `court`: any free one. */
export const bookAddress = (from: string, court?: number, hours = 1) =>
  `/book?${new URLSearchParams({ from: momentIn(from), hours: String(hours), ...(court && { court: String(court) }) })}`

/** What the server says to a form that goes past the checks of the page: "400 hours: Choose hours in a row". */
export const sendStraight = (page: Page, form: object) =>
  page.evaluate(async (body) => {
    const headers = { 'content-type': 'application/json', 'idempotency-key': crypto.randomUUID() }
    const answer = await fetch('/api/bookings', { method: 'POST', headers, body: JSON.stringify(body) })
    const said = await answer.json()
    return `${answer.status} ${said.code}: ${said.message}`
  }, form)

/** Somebody holds a court: `await hold(await visit(bookAddress('2027-04-07 19:00', 2)))`. */
export async function hold(page: Page, person = someone('Leo')) {
  await typeDetails(page, person)
  await holdButton(page).click()
  await expect(page.getByRole('timer')).toBeVisible()
}

/** Types a reference number and adds a screenshot, which is one of this very page. */
export async function fillProof(page: Page, reference = String(randomInt(1e12, 1e13))) {
  await page.getByLabel('Add your screenshot').setInputFiles({ name: 'screenshot.png', mimeType: 'image/png', buffer: await page.screenshot() })
  await page.getByLabel('Reference number').fill(reference)
}
export const proofButton = (page: Page) => page.getByRole('button', { name: 'Send proof' })
export async function sendProof(page: Page) {
  await fillProof(page)
  await proofButton(page).click()
  await expect(h1(page)).toHaveText("We're checking your payment")
}

/** The code on the page of a confirmed booking. */
export const bookingCode = async (page: Page) => (await page.getByText(/^[A-Z0-9]{3}-[A-Z0-9]{3}$/).textContent())!
export const subjects = async (to: string) => (await outbox(to)).map((mail) => mail.subject)
/** The private link in an email: "Open your booking", or "Set your password" for staff. */
export const linkIn = (mail: Mail) => mail.html!.match(/href="([^"]+\/(?:booking|staff\/password)#[^"]+)"/)![1]

/** What a scanner reads in a picture of a QR code. */
export async function readQr(page: Page, picture: Buffer) {
  const blank = await page.context().newPage()
  const { width, height, data } = await blank.evaluate(async (base64) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${base64}`)).blob())
    const paper = new OffscreenCanvas(image.width, image.height).getContext('2d')!
    paper.drawImage(image, 0, 0)
    const dots = paper.getImageData(0, 0, image.width, image.height).data
    return { width: image.width, height: image.height, data: [...dots] }
  }, picture.toString('base64'))
  await blank.close()
  return decodeQR({ width, height, data: Uint8Array.from(data) })
}
