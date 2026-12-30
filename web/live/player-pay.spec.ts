import { readFileSync } from 'node:fs'
import { connect, createServer, type AddressInfo } from 'node:net'
import type { Page } from '@playwright/test'
import { bookAddress, expect, fillProof, h1, hold, holdButton, hour, proofButton, sendProof, someone, test, typeDetails } from './players'
import { momentIn, outbox, programTime, restart, setClock } from './program'

// 15 to 20 April 2027 belong to this file.

const timer = (page: Page) => page.getByRole('timer')
const subjects = async (to: string) => (await outbox(to)).map((mail) => mail.subject)

test('[FR-7] at 15:00 her page says without a reload that the hold ran out, and a second browser holds the hour at once', async ({ visit }) => {
  await setClock('2027-04-15 19:00')
  const nine = '2027-04-15 21:00'
  const ana = await visit(bookAddress(nine, 2))
  await hold(ana, someone('Ana'))
  await ana.evaluate(() => Object.assign(window, { sameDocument: true }))
  const leo = await visit(bookAddress(nine, 2))
  await typeDetails(leo, someone('Leo'))

  await setClock('2027-04-15 19:14:48')
  await holdButton(leo).click()
  const faster = leo.getByRole('dialog', { name: 'Someone was faster' })
  await expect(faster).toBeVisible() // still hers
  await leo.keyboard.press('Escape')
  await expect(faster).toHaveCount(0)
  await expect(timer(ana)).toHaveText(/^0:\d\d$/)

  await expect(h1(ana)).toHaveText('Your 15 minutes are over', { timeout: 15_000 })
  expect(Date.parse(await programTime())).toBeGreaterThanOrEqual(Date.parse(momentIn('2027-04-15 19:15')))
  await expect(ana.getByText('Court 2, tonight, 9 to 10 PM, is free for everyone again.')).toBeVisible()
  await expect(timer(ana)).toHaveCount(0)
  expect(await ana.evaluate(() => 'sameDocument' in window)).toBe(true)
  await holdButton(leo).click()
  await expect(h1(leo)).toContainText('left to pay for Court 2, tonight, 9 to 10 PM')
})

test('[FR-9] Copy puts 400.00 on the clipboard; GCash, Maya and bank show name and number, and the QR code can be saved', async ({ visit }) => {
  await setClock('2027-04-16 17:00')
  const ana = await visit(bookAddress('2027-04-16 19:00', 2))
  await hold(ana, someone('Ana'))
  const copied = async (what: string) => {
    await ana.getByRole('button', { name: `Copy the ${what}` }).click()
    await expect(ana.getByRole('status').filter({ hasText: `Copied: ${what}` })).toBeAttached()
    return ana.evaluate(() => navigator.clipboard.readText())
  }
  await ana.getByRole('button', { name: 'GCash', exact: true }).click()
  await expect(ana.getByText('₱400.00', { exact: true })).toBeVisible()
  expect(await copied('amount')).toBe('400.00')

  for (const [name, number] of [['GCash', '0917 000 0001'], ['Maya', '0917 000 0002'], ['Sample Bank', '0000 1111 22']]) {
    await ana.getByRole('button', { name, exact: true }).click()
    await expect(ana.getByText(number, { exact: true })).toBeVisible()
    const early = ana.getByRole('status').filter({ hasText: `Copied: ${name}` })
    expect(await early.count(), `"Copied" beside ${name} before anybody pressed Copy`).toBe(0)
    await expect(ana.getByText('in the name of Test Courts Inc.')).toBeVisible()
    expect(await copied(`${name} number`)).toBe(number.replaceAll(' ', ''))
  }

  await ana.getByRole('button', { name: 'GCash', exact: true }).click()
  const download = ana.waitForEvent('download')
  await ana.getByRole('button', { name: 'Save the QR code to my photos' }).click()
  const picture = await download
  expect(readFileSync(await picture.path())).toEqual(readFileSync(new URL('./qr.jpg', import.meta.url)))
  expect(picture.suggestedFilename()).toBe('GCash-qr.jpg') // the name says what is in it
})

/** A line between one browser and the program that really breaks, wherever `state` says. */
async function shakyLine(program: { hostname: string; port: string }) {
  const line = { state: 'up' as 'up' | 'breaks in the upload' | 'breaks before the answer' | 'dead' | 'only for the proof' }
  const server = createServer((browser) => {
    const app = connect(Number(program.port), program.hostname)
    let proof = 0 // bytes of the request with the proof that came up this connection
    const end = () => {
      browser.destroy()
      app.end()
    }
    const breaks = () => {
      line.state = 'dead'
      end()
    }
    browser.on('data', (sent) => {
      const part = sent as Buffer
      if (proof > 0 || part.includes('/api/booking/proof ')) proof += part.length
      if (line.state === 'dead' || (line.state === 'only for the proof' && proof === 0)) return end()
      const arrives = line.state === 'breaks in the upload' && proof > 5000 ? part.subarray(0, 5000 - proof) : part
      app.write(arrives)
      if (arrives !== part) breaks()
    })
    app.on('data', (part) => {
      if (line.state === 'breaks before the answer' && proof > 0) breaks()
      else browser.write(part)
    })
    for (const side of [browser, app]) side.on('error', end).on('close', end)
  })
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready))
  return Object.assign(line, { server: `http://127.0.0.1:${(server.address() as AddressInfo).port}`, close: () => server.close() })
}

test('[FR-10] the connection drops during the upload and once more before the answer; she presses again and exactly one proof is stored', async ({ visit, baseURL }) => {
  await setClock('2027-04-19 19:00')
  const line = await shakyLine(new URL(baseURL!))
  const person = someone('Ana')
  const ana = await visit(bookAddress('2027-04-19 21:00', 2), { proxy: { server: line.server } })
  await hold(ana, person)
  await fillProof(ana, '5021 334 771209')
  const lost = ana.getByRole('alert').filter({ hasText: 'No connection. Check it and try again.' })

  // the program gets the beginning of the picture and nothing more
  line.state = 'breaks in the upload'
  await proofButton(ana).click()
  await expect(lost).toBeVisible()
  expect(line.state).toBe('dead')
  await expect(timer(ana)).toBeVisible() // the clock runs on, and what she typed is still there
  await expect(ana.getByLabel('Reference number')).toHaveValue('5021 334 771209')

  // the program takes the proof, but its answer never arrives
  await setClock('2027-04-19 19:05')
  line.state = 'breaks before the answer'
  await proofButton(ana).click()
  await expect.poll(() => line.state).toBe('dead')
  await expect(lost).toBeVisible()
  await expect.poll(() => subjects(person.email)).toEqual(['We are checking your payment'])

  // she presses again, before her page could find out by itself
  await setClock('2027-04-19 19:08')
  line.state = 'only for the proof'
  await proofButton(ana).click()
  await expect(h1(ana)).toHaveText("We're checking your payment")
  line.state = 'up'
  await expect(timer(ana)).toHaveCount(0)
  await expect(ana.getByRole('main')).toContainText('You sent₱400.00Sent at7:05 PM') // the first one counts, not the second

  // the 15 minutes no longer matter: the hours stay taken, and no second proof has made a second email
  await setClock('2027-04-19 19:20')
  await expect(hour(await visit(), '9 PM')).toContainText('4 free')
  await ana.reload()
  await expect(h1(ana)).toHaveText("We're checking your payment")
  expect(await subjects(person.email)).toEqual(['We are checking your payment'])
  line.close()
})

test('[FR-59] a booking made on screen is still there after the program has restarted', async ({ visit }) => {
  await setClock('2027-04-20 17:00')
  const person = someone('Ana')
  const ana = await visit(bookAddress('2027-04-20 19:00', 2))
  await hold(ana, person)
  await sendProof(ana)
  await expect.poll(() => subjects(person.email)).toHaveLength(1)

  await restart()
  await setClock('2027-04-20 17:05')
  await ana.reload()
  await expect(h1(ana)).toHaveText("We're checking your payment")
  await expect(ana.getByRole('main')).toContainText('Court 2')
  await expect(ana.getByRole('main')).toContainText('Tonight7 to 8 PMYou sent₱400.00')
  await expect(hour(await visit(), '7 PM')).toContainText('4 free')
})
