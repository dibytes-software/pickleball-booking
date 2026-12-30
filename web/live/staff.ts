import { randomInt } from 'node:crypto'
import type { Page } from '@playwright/test'
import { bookAddress, expect, h1, hold, proofButton, someone } from './players'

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

/** Adds what the wallet shows and its number, and presses "Send proof". */
export async function sendsReceipt(page: Page, reference: string, buffer?: Buffer) {
  const screenshot = { name: 'screenshot.png', mimeType: 'image/png', buffer: buffer ?? (await receipt(page, reference)) }
  await page.getByLabel('Add your screenshot').setInputFiles(screenshot)
  await page.getByLabel('Reference number').fill(reference)
  await proofButton(page).click()
}

type Proof = { court: number; hours?: number; reference?: string; picture?: Buffer }

/** Somebody books on the first page's way and sends proof. Gives the page of the booking. Each test gives its people
 *  a family name of their own, because the queue also holds what other tests left there. */
export async function paysOnline(visit: Visit, name: string, from: string, { court, hours, reference = String(randomInt(1e12, 1e13)), picture }: Proof) {
  const person = { ...someone(name.split(' ')[0]), name }
  const page = await visit(bookAddress(from, court, hours))
  await hold(page, person)
  await sendsReceipt(page, reference, picture)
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

/** Opens the payment and chooses why it is rejected; `reject` presses the button too. */
export async function chooseReason(page: Page, name: string, reason: string) {
  await openPayment(page, name)
  await page.getByRole('button', { name: 'Reject with a reason' }).click()
  await page.getByLabel('Why it is rejected').selectOption(reason)
}
export const rejectButton = (page: Page) => page.getByRole('button', { name: 'Reject and tell the player' })
