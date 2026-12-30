// WRITTEN, NEVER RUN. This file relies on:
// - ./players.ts and `programTime` in ./program.ts, both from part/live-player;
// - the people of testkit.sql: Ben and Mia have no password there, so `atWork` asks for one by email the first time;
// - `owner`: Linux, one runner and one program for all tests. It reads results/app/app.pid, starts the same program with
//   the same settings as "owner --name Carla …", and needs psql and DATABASE_URL, because that command runs by the
//   computer's clock and the tests play in 2027. The ten backup codes of Carla lie in results/app/carla.json for one run;
// - a sign-in ends after an hour without use (SESSION_IDLE) and when the same person signs in again: call `atWork` anew
//   after a jump of the clock.

import { execFileSync } from 'node:child_process'
import { createHmac, randomInt } from 'node:crypto'
import { existsSync, readFileSync, readlinkSync, writeFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { decodeQR } from 'qr/decode.js'
import { bookAddress, h1, hold, proofButton, someone, type Person } from './players'
import { outbox, programTime } from './program'

type Visit = (address?: string) => Promise<Page>

const PASSWORD = 'four nets under a tin roof' // made up, like the people

/** Ben or Mia at the counter's laptop, signed in on a browser of their own. Whoever has no password yet asks for one
 *  and uses the link from the email. Signing in ends the session that the same person had before. */
export async function atWork(visit: Visit, name: 'Ben' | 'Mia', address = '/staff') {
  const email = `${name.toLowerCase()}@example.com`
  const page = await visit(address)
  await page.setViewportSize({ width: 1280, height: 800 })
  const bar = page.getByRole('navigation', { name: 'Main' })
  const signIn = async () => {
    await page.getByLabel('Email').fill(email)
    await page.getByLabel('Password', { exact: true }).fill(PASSWORD)
    await page.getByRole('button', { name: 'Sign in' }).click()
    await expect(bar.or(page.locator('form .warn'))).toBeVisible()
  }
  await signIn()
  if (await bar.isVisible()) return page

  const before = (await outbox(email)).length
  await page.getByRole('link', { name: 'I forgot my password' }).click()
  await page.getByLabel('Email').fill(email)
  await page.getByRole('button', { name: 'Send me a link' }).click()
  await expect(h1(page)).toHaveText('Look in your mailbox')
  await expect.poll(async () => (await outbox(email)).length).toBeGreaterThan(before)
  const link = /\/staff\/password#[\w-]+/.exec((await outbox(email)).at(-1)?.text ?? '')
  await page.goto(link![0])
  await page.getByLabel('New password').fill(PASSWORD)
  await page.getByRole('button', { name: 'Save password' }).click()
  await expect(h1(page)).toHaveText('Your password is saved')
  await page.goto(address)
  await signIn()
  await expect(bar).toBeVisible()
  return page
}

const CODES = new URL('../../results/app/carla.json', import.meta.url) // made up for one run, like her password

/** Carla, the owner, on the counter's laptop. The first time she uses the invitation that the program prints and connects
 *  an authenticator app; every sign-in after that takes one of her ten backup codes. */
export async function owner(visit: Visit, address = '/staff') {
  if (!existsSync(CODES)) await invite(await visit('/about'))
  const [code, ...left] = JSON.parse(readFileSync(CODES, 'utf8')) as string[]
  writeFileSync(CODES, JSON.stringify(left))
  const page = await visit(address)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.getByLabel('Email').fill('carla@example.com')
  await page.getByLabel('Password', { exact: true }).fill(PASSWORD)
  await page.getByRole('button', { name: 'Sign in' }).click()
  await page.getByLabel('Code').fill(code)
  await page.getByRole('button', { name: 'Sign in' }).click()
  await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible()
  return page
}

async function invite(page: Page) {
  const pid = readFileSync(new URL('../../results/app/app.pid', import.meta.url), 'utf8').trim()
  const lines = readFileSync(`/proc/${pid}/environ`, 'utf8').split('\0').filter(Boolean)
  const env = Object.fromEntries(lines.map((line) => [line.slice(0, line.indexOf('=')), line.slice(line.indexOf('=') + 1)]))
  const said = execFileSync(readlinkSync(`/proc/${pid}/exe`), ['owner', '--name', 'Carla', '--email', 'carla@example.com'], { env, encoding: 'utf8' })
  // this command runs by the computer's clock, and the tests play in another year
  execFileSync('psql', [process.env.DATABASE_URL!, '-qc', "update staff_link set ends_at = ends_at + interval '3 years' where purpose = 'invite'"])
  await page.goto(/\/staff\/password#\S+/.exec(said)![0])
  await page.getByLabel('New password').fill(PASSWORD)
  const key = await page.locator('.copy .figure').innerText()
  await page.getByLabel('Code that the app shows now').fill(codeOf(key.replace(/\s/g, ''), Date.parse(await programTime())))
  await page.getByRole('button', { name: 'Save password' }).click()
  await expect(h1(page)).toHaveText('Keep your backup codes')
  writeFileSync(CODES, JSON.stringify(await page.locator('.codes li').allInnerTexts()))
}

/** What an authenticator app shows for this key (RFC 6238: six digits, a new code every 30 seconds). */
function codeOf(key: string, now: number) {
  const bits = [...key].map((letter) => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(letter).toString(2).padStart(5, '0')).join('')
  const secret = Buffer.from(bits.match(/.{8}/g)!.map((byte) => Number.parseInt(byte, 2)))
  const step = Buffer.alloc(8)
  step.writeBigUInt64BE(BigInt(Math.floor(now / 30_000)))
  const hash = createHmac('sha1', secret).update(step).digest()
  return String((hash.readUInt32BE(hash[19] & 15) & 0x7fffffff) % 1e6).padStart(6, '0')
}

/** Somebody whose name nobody else in the queue has, whatever other tests left there. */
export const guest = (name: string): Person => ({ ...someone(name), name: `${name} ${String.fromCharCode(...Array.from({ length: 5 }, () => randomInt(97, 123)))}` })

/** A made-up receipt that looks like no other one: a pattern of big light and dark squares. */
const receipt = async (page: Page) => {
  const data = await page.evaluate(() => {
    const canvas = Object.assign(document.createElement('canvas'), { width: 270, height: 480 })
    const pen = canvas.getContext('2d')!
    for (let y = 0; y < 480; y += 30) {
      for (let x = 0; x < 270; x += 30) {
        pen.fillStyle = `hsl(${Math.random() * 360} 60% ${Math.random() * 100}%)`
        pen.fillRect(x, y, 30, 30)
      }
    }
    return canvas.toDataURL('image/png')
  })
  return Buffer.from(data.split(',')[1], 'base64')
}

export type Proof = { reference?: string; picture?: Buffer }

/** A player holds a court, pays and sends proof. Gives their page back, which waits for the counter's answer. */
export async function sendsProof(visit: Visit, person: Person, from: string, court: number, { reference = String(randomInt(1e12, 1e13)), picture }: Proof = {}, hours = 1) {
  const page = await visit(bookAddress(from, court, hours))
  await hold(page, person)
  const buffer = picture ?? (await receipt(page))
  await page.getByLabel('Add your screenshot').setInputFiles({ name: 'receipt.png', mimeType: 'image/png', buffer })
  await page.getByLabel('Reference number').fill(reference)
  await proofButton(page).click()
  await expect(h1(page)).toHaveText("We're checking your payment")
  return { page, reference, picture: buffer }
}

export const inQueue = (desk: Page, { name }: Person) => desk.locator('.queue li').filter({ hasText: name })

/** Opens somebody's payment on the desk and gives the card with everything about it. */
export async function openPayment(desk: Page, person: Person) {
  await inQueue(desk, person).getByRole('link').click()
  await expect(desk.locator('.pay').getByRole('heading', { name: person.name })).toBeVisible()
  await expect(desk.getByLabel('What arrived')).toBeVisible()
  return desk.locator('.pay')
}

export async function approve(desk: Page, person: Person) {
  const card = await openPayment(desk, person)
  const code = await card.getByRole('link', { name: /^[A-Z0-9]{3}-[A-Z0-9]{3}$/ }).first().innerText()
  await card.getByRole('button', { name: 'Money arrived, approve' }).click()
  await expect(desk.getByText(`Approved: ${person.name}`)).toBeVisible()
  return code
}

/** What is in the QR code that the player's page shows: a handheld scanner types this. */
export async function doorCode(player: Page) {
  const picture = player.getByRole('img', { name: /^QR code for the door/ })
  await expect(picture).toBeVisible()
  const { data, ...size } = await picture.evaluate(async (image: HTMLImageElement) => {
    await image.decode()
    const canvas = Object.assign(document.createElement('canvas'), { width: image.naturalWidth, height: image.naturalHeight })
    const pen = canvas.getContext('2d')!
    pen.drawImage(image, 0, 0)
    return { width: canvas.width, height: canvas.height, data: [...pen.getImageData(0, 0, canvas.width, canvas.height).data] }
  })
  return decodeQR({ ...size, data: Uint8ClampedArray.from(data) })
}

/** Types a code at the door, or what a scanner reads, and gives the answer. */
export async function atTheDoor(page: Page, code: string) {
  if (!page.url().endsWith('/staff/check-in')) await page.getByRole('link', { name: 'Check-in' }).click()
  await page.getByLabel('Booking code').fill(code)
  await page.getByRole('button', { name: 'Check in', exact: true }).click()
  await expect(page.getByText('Looking for the booking')).toHaveCount(0)
  return page.locator('.answer')
}
