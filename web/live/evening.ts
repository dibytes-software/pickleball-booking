import { expect, type Page } from '@playwright/test'
import { look } from './desk'
import { bookAddress, hold, someone } from './players'
import { outbox, setClock } from './program'
import { approve, atDesk, inQueue, payment, paysOnline } from './staff'

type Visit = (address?: string) => Promise<Page>

/** What a wallet shows after a transfer, invented. Two that differ in a few digits only count as the same picture. */
async function receipt(page: Page, amount: number, reference: string, at: string) {
  const wallet = await page.context().newPage()
  await wallet.setContent(`<body style="margin: 0; font: 17px/1.5 sans-serif; background: #eef1f6; color: #1b2433">
    <div style="background: #33507a; color: #fff; padding: 28px 24px 60px">Sample Wallet<br><b style="font-size: 24px">Money sent</b></div>
    <div style="background: #fff; margin: -36px 20px 0; padding: 24px; border-radius: 12px">
      To<br><b>Test Courts Inc.</b><br>0917 000 0001<hr>Amount<br><b style="font-size: 32px">PHP ${amount}.00</b><hr>
      Reference number<br><b style="font-size: 24px">${reference}</b><hr>5 Mar 2027<br><b style="font-size: 24px">${at}</b></div>`)
  const picture = await wallet.screenshot()
  await wallet.close()
  return picture
}

/** Friday 5 March 2027 after work, made on the pages themselves. Three people have booked online and are approved, one
 *  came to the counter, a net tears and takes a court away, three payments wait and somebody is just paying. Gives
 *  Ben's page and the addresses that only this evening knows. */
export async function evening(visit: Visit) {
  const pays = async (name: string, from: string, court: number, hours: number, amount: number, reference: string, at: string) =>
    paysOnline(visit, name, from, { court, hours, reference, picture: await receipt(await visit('/about'), amount, reference, at) })

  await setClock('2027-03-05 17:40')
  const { page: booked } = await pays('Ana Uno', '2027-03-05 19:00', 2, 1, 400, '5021 334 771209', '5:38 PM')
  await pays('Leo Dos', '2027-03-05 20:00', 3, 2, 800, '7188 902 145530', '5:21 PM')
  await pays('Ramon Tres', '2027-03-05 21:00', 4, 1, 400, '9604 617 228846', '5:09 PM')
  const ben = await atDesk(visit)
  for (const [name, arrived] of [['Ana Uno', '400'], ['Leo Dos', '800'], ['Ramon Tres', '400']]) {
    await approve(ben, name, arrived)
    await expect(payment(ben)).toContainText(`Approved: ${name}`)
  }

  await setClock('2027-03-05 18:02')
  await ben.goto('/staff?panel=walk-in')
  await ben.getByLabel('Name', { exact: true }).fill('Mia Cuatro')
  await ben.getByRole('button', { name: /is paid, book/ }).click()
  await ben.getByRole('link', { name: 'Open the booking' }).click()
  await ben.getByRole('link', { name: 'Check in', exact: true }).click()
  await expect(ben.getByRole('heading', { name: 'Checked in' })).toBeVisible()

  // the net of Court 4 tears, and the money of the booking on it goes to To settle
  await ben.goto('/staff?panel=block')
  const panel = ben.getByRole('dialog')
  await panel.getByRole('button', { name: 'Court 4' }).click()
  await panel.getByRole('group', { name: 'From' }).getByLabel('Hour').selectOption('21')
  await panel.getByLabel('Reason').fill('Net repair')
  await panel.getByRole('button', { name: 'Show what it hits' }).click()
  await panel.getByRole('button', { name: 'Close, and take the hours from 1 booking' }).click()
  await expect(panel).toContainText('now stands on To settle')

  // one of the three plays soon, and one has a reference number that was used before
  await setClock('2027-03-05 18:09')
  await pays('Maria Ana Josefina Cinco de la Segunda', '2027-03-05 21:00', 1, 1, 400, '3377 150 906412', '6:07 PM')
  await setClock('2027-03-05 18:14')
  await pays('Leo Seis', '2027-03-05 19:00', 5, 1, 400, '8240 589 317765', '6:12 PM')
  await setClock('2027-03-05 18:19')
  const { page: checking } = await pays('Ramon Siete', '2027-03-06 08:00', 2, 1, 450, '5021 334 771209', '6:16 PM')
  await setClock('2027-03-05 18:23')
  const paying = await visit(bookAddress('2027-03-05 20:00', 1))
  await hold(paying, someone('Ana'))

  await ben.goto('/staff')
  const reused = (await inQueue(ben, 'Ramon Siete').getByRole('link').getAttribute('href'))!
  await look(ben, 'Ana Uno')
  const record = (await ben.getByRole('link', { name: 'Ana Uno' }).first().getAttribute('href'))!
  return { ben, booked: booked.url(), checking: checking.url(), paying: paying.url(), reused, record }
}

const link = async () => (await outbox('mia@example.com')).at(-1)?.text?.match(/http\S+\/staff\/password#\S+/)?.[0]
/** Mia has forgotten her password: the link from her email. */
export async function passwordLink(visit: Visit) {
  const page = await visit('/staff/sign-in?forgot')
  await page.getByLabel('Email').fill('mia@example.com')
  await page.getByRole('button', { name: 'Send me a link' }).click()
  await expect.poll(link).toBeDefined()
  return (await link())!
}
