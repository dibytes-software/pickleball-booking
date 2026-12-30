import { randomInt } from 'node:crypto'
import type { Page } from '@playwright/test'
import { decodeQR } from 'qr/decode.js'
import { bookAddress, chooseHours, expect, h1, hold, proofButton, someone } from './players'

/** Ben, Mia and Carla have it in the test venue, web/live/venue.sql. */
export const PASSWORD = 'made-up for the live tests'

type Visit = (address?: string) => Promise<Page>

/** Email and password on /staff/sign-in. Clerks are in then; Carla is asked for her code next. */
export async function signIn(page: Page, who: 'Ben' | 'Mia' | 'Carla') {
  await page.getByLabel('Email').fill(`${who.toLowerCase()}@example.com`)
  await page.getByLabel('Password', { exact: true }).fill(PASSWORD)
  await page.getByRole('button', { name: 'Sign in' }).click()
}

/** A clerk at the computer on the desk. The sign-in page leads on to `address`. Each person has one session: signing in
 *  a second time ends the first one, and so does a clock that is set more than an hour ahead. */
export async function atDesk(visit: Visit, who: 'Ben' | 'Mia' = 'Ben', address = '/staff') {
  const page = await visit(address)
  await page.setViewportSize({ width: 1280, height: 800 })
  await signIn(page, who)
  await expect(page.getByRole('navigation', { name: 'Main' })).toContainText(who)
  return page
}

/** The screenshot of an invented wallet. Another reference number makes another picture. */
export async function receipt(page: Page, reference: string) {
  const wallet = await page.context().newPage()
  await wallet.setContent(`<body style="font: 26px sans-serif"><p>Sent to Test Courts Inc.<p style="font-size: 80px; word-break: break-all">${reference}`)
  const picture = await wallet.screenshot()
  await wallet.close()
  return picture
}

type Proof = { court: number; hours?: number; reference?: string; picture?: Buffer }

/** Somebody books on the first page's way and sends proof. Gives the page of the booking. Each test gives its people
 *  a family name of their own, because the queue also holds what other tests left there. */
export async function paysOnline(visit: Visit, name: string, from: string, { court, hours, reference = String(randomInt(1e12, 1e13)), picture }: Proof) {
  const person = { ...someone(name.split(' ')[0]), name }
  const page = await visit(bookAddress(from, court, hours))
  await hold(page, person)
  const buffer = picture ?? (await receipt(page, reference))
  await page.getByLabel('Add your screenshot').setInputFiles({ name: 'screenshot.png', mimeType: 'image/png', buffer })
  await page.getByLabel('Reference number').fill(reference)
  await proofButton(page).click()
  await expect(h1(page)).toHaveText("We're checking your payment")
  return { page, person, reference }
}

export const inQueue = (page: Page, name: string) => page.locator('.queue li').filter({ hasText: name })
/** The payment that lies open on the desk. */
export const payment = (page: Page) => page.locator('.pay')
export const approveButton = (page: Page) => page.getByRole('button', { name: 'Money arrived, approve' })

export async function openPayment(page: Page, name: string) {
  await inQueue(page, name).getByRole('link').click()
  await expect(payment(page).getByRole('heading', { name })).toBeVisible()
}

/** Opens the payment and types what arrived. */
export async function approve(page: Page, name: string, arrived = '400') {
  await openPayment(page, name)
  await page.getByLabel('What arrived').fill(arrived)
  await approveButton(page).click()
}

/** Opens the payment and chooses why it is rejected. Then press `rejectButton`. */
export async function chooseReason(page: Page, name: string, reason: string) {
  await openPayment(page, name)
  await page.getByRole('button', { name: 'Reject with a reason' }).click()
  await page.getByLabel('Why it is rejected').selectOption(reason)
}
export const rejectButton = (page: Page) => page.getByRole('button', { name: 'Reject and tell the player' })

/** Somebody books online, and the clerk approves on the desk. `code` is the booking code on the player's page. */
export async function buysOnline(visit: Visit, clerk: Page, name: string, from: string, { arrived, ...proof }: Proof & { arrived?: string }) {
  const booked = await paysOnline(visit, name, from, proof)
  await approve(clerk, name, arrived)
  await expect(h1(booked.page)).toHaveText(`Court ${proof.court} is yours`)
  const alt = await booked.page.getByRole('img', { name: 'QR code for the door' }).getAttribute('alt')
  return { ...booked, code: alt!.split(' ').at(-1)! }
}

/** What a phone reads when it is held up to this picture of a QR code. */
export async function scanned(page: Page, picture: Buffer) {
  const { data, ...size } = await page.evaluate(async (base64) => {
    const bytes = Uint8Array.from(atob(base64), (sign) => sign.charCodeAt(0))
    const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
    const { width, height } = image
    const paper = new OffscreenCanvas(width, height).getContext('2d')!
    paper.drawImage(image, 0, 0)
    return { width, height, data: [...paper.getImageData(0, 0, width, height).data] }
  }, picture.toString('base64'))
  return decodeQR({ ...size, data: Uint8Array.from(data) })
}

type WalkIn = { name: string; hours: string[]; court: number; email?: string; method?: string; reference?: string }

/** Opens the panel for a walk-in and fills it in. Gives the panel; its button names the price, the court and the hours. */
export async function walkIn(page: Page, { name, hours, court, email = '', method = 'Cash', reference }: WalkIn) {
  await page.getByRole('button', { name: 'Add a walk-in' }).click()
  const panel = page.getByRole('dialog', { name: 'Add a walk-in' })
  await chooseHours(panel, ...hours)
  await panel.getByRole('button', { name: `Court ${court}` }).click()
  await panel.getByLabel('Name', { exact: true }).fill(name)
  await panel.getByLabel('Email, if any').fill(email)
  await panel.getByRole('button', { name: method, exact: true }).click()
  if (reference) await panel.getByLabel('Reference number').fill(reference)
  return panel
}
