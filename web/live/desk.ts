import type { Page } from '@playwright/test'
import { decodeQR } from 'qr/decode.js'
import { showToCamera } from '../tests/camera'
import { chooseHours, expect, h1, hour } from './players'
import { outbox, setClock, sql, textOf } from './program'
import { approve, asOwner, paysOnline, startInvoices, type Owner, type Proof, type Visit } from './staff'

/** Somebody books online, and the clerk approves on the desk. `code` is the booking code on the player's page. */
export async function buysOnline(visit: Visit, clerk: Page, name: string, from: string, { arrived, ...proof }: Proof & { arrived?: string }) {
  const booked = await paysOnline(visit, name, from, proof)
  await approve(clerk, name, arrived)
  await expect(h1(booked.page)).toHaveText(`Court ${proof.court} is yours`)
  return { ...booked, code: await codeOn(booked.page) }
}

export async function codeOn(page: Page) {
  const alt = await page.getByRole('img', { name: 'QR code for the door' }).getAttribute('alt')
  return alt!.split(' ').at(-1)!
}

// ---- emails

export const subjects = async (to: string) => (await outbox(to)).map(({ subject }) => subject)

const attached = async (to: string, ending: string) =>
  (await outbox(to)).flatMap(({ attachments = [] }) => attachments).filter(({ filename }) => filename.endsWith(ending))

/** The PDFs that somebody got, oldest first: the name of the file, and its words with single spaces. */
export const papers = async (to: string) =>
  (await attached(to, '.pdf')).map(({ filename, content }) => ({
    name: filename,
    words: textOf(Buffer.from(content, 'base64')).replace(/\s+/g, ' '),
  }))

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

/** What is in the QR code that came by email: the first one, or the second one after a move. */
export async function emailedCode(page: Page, to: string, which = 1) {
  const codes = () => attached(to, 'qr-code.png')
  await expect.poll(async () => (await codes()).length, `QR codes for ${to}`).toBe(which)
  return scanned(page, Buffer.from((await codes())[which - 1].content, 'base64'))
}

// ---- walk-ins

type WalkIn = {
  name: string
  hours: string[]
  court: number
  email?: string
  method?: string
  reference?: string
  /** Kind of card and ID number, for a legal discount. */
  card?: [kind: string, id: string]
  /** The number of the paper invoice and the day of the sale, which is also the day of play. */
  paper?: [number: string, day: string]
}

/** Opens the panel for a walk-in and fills it in. Gives the button, which names the price, the court and the hours. */
export async function walkIn(page: Page, { name, hours, court, email = '', method = 'Cash', reference, card, paper }: WalkIn) {
  await page.getByRole('button', { name: 'Add a walk-in' }).click()
  const panel = page.getByRole('dialog', { name: 'Add a walk-in' })
  if (paper) {
    await panel.getByLabel('It was sold on paper while the app was down').check()
    await panel.getByLabel('Number on the paper invoice').fill(paper[0])
    await panel.getByLabel('Date on it').fill(paper[1])
    await panel.getByLabel('Day', { exact: true }).fill(paper[1])
  }
  await chooseHours(panel, ...hours)
  await panel.getByRole('button', { name: `Court ${court}`, exact: true }).click()
  await panel.getByLabel('Name', { exact: true }).fill(name)
  await panel.getByLabel('Email, if any').fill(email)
  if (card) {
    await panel.getByLabel('Senior, PWD or athlete ID, 20% off').check()
    await panel.getByLabel('Card', { exact: true }).selectOption(card[0])
    await panel.getByLabel('ID number').fill(card[1])
  }
  await panel.getByRole('button', { name: method, exact: true }).click()
  if (reference) await panel.getByLabel('Reference number').fill(reference)
  return panel.getByRole('button', { name: /is paid, book Court/ })
}

/** The whole sale at the counter. Gives the booking code. */
export async function sells(page: Page, sale: WalkIn) {
  await (await walkIn(page, sale)).click()
  const done = page.getByRole('dialog', { name: `${sale.name} is booked` })
  const booking = await done.getByRole('link', { name: 'Open the booking' }).getAttribute('href')
  await done.getByRole('button', { name: 'Done' }).click()
  return booking!.split('/').at(-1)!
}

// ---- closed courts

/** Fills in the panel for rain on Courts 1 to 4 from 6 PM and asks what it hits. Nothing is saved yet. */
export async function rain(page: Page) {
  await page.getByRole('button', { name: 'Block courts' }).click()
  const panel = page.getByRole('dialog', { name: 'Block courts' })
  for (const court of [1, 2, 3, 4]) await panel.getByRole('button', { name: `Court ${court}` }).click()
  await panel.getByRole('group', { name: 'From' }).getByLabel('Hour').selectOption('6 PM')
  await panel.getByLabel('Reason').fill('rain')
  await panel.getByRole('button', { name: 'Show what it hits' }).click()
  return panel
}

// ---- the page of a booking, and To settle

/** A card of a page by its heading, such as "Money", "Papers" or "History". */
export const card = (page: Page, heading: string) =>
  page.locator('.bz-card').filter({ has: page.getByRole('heading', { name: heading, exact: true }) })

/** Fills the open panel "A new time for …" and gives its button. */
export async function newTime(page: Page, name: string, { day, at, court }: { day: string; at: string; court: number }) {
  const panel = page.getByRole('dialog', { name: `A new time for ${name}` })
  await panel.getByLabel('Day', { exact: true }).fill(day)
  await hour(panel, at).click()
  await panel.getByRole('button', { name: `Court ${court}`, exact: true }).click()
  return panel.getByRole('button', { name: /^Move to / })
}

/** Fills the open panel "Money back to …" and gives its button. */
export async function moneyBack(page: Page, name: string, { amount, day, reference }: { amount: string; day: string; reference: string }) {
  const panel = page.getByRole('dialog', { name: `Money back to ${name}` })
  await panel.getByLabel('Amount sent back').fill(amount)
  await panel.getByRole('button', { name: 'GCash', exact: true }).click()
  await panel.getByLabel('Reference number').fill(reference)
  await panel.getByLabel('Sent on').fill(day)
  await panel.getByLabel('Reason').fill(`${name} asked for the money`)
  return panel.getByRole('button', { name: 'The money is sent, record it' })
}

/** Carla takes an approval back. The payment then waits in the queue again. */
export async function reverse({ page }: Owner, code: string, reason: string) {
  await page.goto(`/staff/bookings/${code}`)
  await page.getByRole('button', { name: 'Reverse the approval' }).click()
  const panel = page.getByRole('dialog', { name: 'Reverse the approval' })
  await panel.getByLabel('Reason').fill(reason)
  await panel.getByRole('button', { name: 'Reverse the approval' }).click()
  await expect(page.getByText('The approval is reversed. The payment waits at the desk again.')).toBeVisible()
}

/** The line of somebody on /staff/to-settle. */
export const toSettle = (page: Page, name: string) => page.getByRole('list', { name: 'To settle' }).getByRole('listitem').filter({ hasText: name })

// ---- the door

/** Holds this QR code in front of the camera on the page Check-in, and gives the place of the answer. */
export async function scan(page: Page, text: string) {
  await showToCamera(page, text)
  await page.goto('/staff/check-in')
  return answer(page)
}
/** Types a booking code there. */
export async function typeCode(page: Page, code: string) {
  await page.getByLabel('Booking code').fill(code)
  await page.getByRole('button', { name: 'Check in', exact: true }).click()
  return answer(page)
}
const answer = (page: Page) => page.locator('.answer')

// ---- the permit

/** From here on approvals make emailed invoices, for every moment since 2 March 2027. There is no way back, so only the
 *  files that run last ask for it. */
export async function invoicesOn(visit: Visit) {
  if (sql('select 1 from venue where invoices_since is not null')) return
  await setClock('2027-03-02 10:00')
  await startInvoices(await asOwner(visit))
}

/** Looks under Bookings. The words are typed, because no address holds them. */
export async function look(page: Page, words: string) {
  await page.goto('/staff/bookings')
  await page.getByLabel('Find a booking').fill(words)
}
