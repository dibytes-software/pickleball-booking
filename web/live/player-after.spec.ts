import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { expect, h1, linkIn, readQr, subjects, test } from './players'
import { outbox, setClock } from './program'
import { approve, atDesk, paysOnline } from './staff'

// 8 to 19 March 2027 belong to this file.

async function saves(page: Page, button: string) {
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: button }).click()
  const file = await download
  return { name: file.suggestedFilename(), bytes: readFileSync(await file.path()) }
}

test('[FR-12] a link that cannot be guessed opens one booking; within 10 seconds of the approval it says "Court 2 is yours" without a reload', async ({ visit }) => {
  await setClock('2027-03-08 17:00')
  const { page: ana, person } = await paysOnline(visit, 'Ana Bautista', '2027-03-08 19:00', { court: 2 })
  const { person: leo } = await paysOnline(visit, 'Leo Bautista', '2027-03-08 20:00', { court: 3 })
  await expect.poll(async () => [...(await subjects(person.email)), ...(await subjects(leo.email))]).toHaveLength(2)
  const [link, another] = [linkIn((await outbox(person.email))[0]), linkIn((await outbox(leo.email))[0])]
  expect(link).not.toBe(another)
  expect(link.split('#')[1]).toMatch(/^[\w-]{43}$/) // 256 bits by chance: nobody guesses that

  // from the email on another phone: where it stands, and nothing about Leo
  const phone = await visit(link)
  await expect(h1(phone)).toHaveText("We're checking your payment")
  await expect(phone.getByRole('main')).toContainText('Tonight7 to 8 PMYou sent₱400.00')
  await expect(phone.getByRole('main')).not.toContainText('Court 3')
  // one letter off, and there is nothing to see
  const stranger = await visit(link.replace(/#./, (start) => (start === '#A' ? '#B' : '#A')))
  await expect(h1(stranger)).toHaveText('We cannot find this booking')
  await expect(stranger.getByRole('main')).not.toContainText('Court')

  await ana.evaluate(() => Object.assign(window, { sameDocument: true }))
  const ben = await atDesk(visit)
  await approve(ben, person.name)
  await expect(h1(ana)).toHaveText('Court 2 is yours', { timeout: 10_000 })
  expect(await ana.evaluate(() => 'sameDocument' in window)).toBe(true)

  const code = (await ana.getByText(/^[A-Z0-9]{3}-[A-Z0-9]{3}$/).textContent())!
  await expect(ana.getByRole('main')).toContainText('Tonight, 7 to 8 PM')
  await expect(ana.getByRole('img', { name: `QR code for the door, booking code ${code}` })).toBeVisible()
  const receipt = await saves(ana, 'Save payment receipt')
  expect(receipt.name).toBe('payment-receipt.pdf')
  expect(receipt.bytes.subarray(0, 5).toString()).toBe('%PDF-')

  // the QR code opens the door: Ben's scanner types what is in it and presses Enter
  const picture = await saves(ana, 'Save to photos')
  expect(picture.name).toBe(`${code}.png`)
  const scan = ben.getByLabel('Scan a QR code or type a booking code')
  await scan.fill(await readQr(ana, picture.bytes))
  await scan.press('Enter')
  await expect(ben.getByRole('heading', { name: 'Checked in' })).toBeVisible()
  await expect(ben.getByText('Court 2, 7 to 8 PM, Ana Bautista, paid')).toBeVisible()
})
