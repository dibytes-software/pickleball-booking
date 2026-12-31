import { noCamera } from '../tests/camera'
import { buysOnline, card, emailedCode, invoicesOn, moneyBack, newTime, scan, sells, typeCode, walkIn } from './desk'
import { expect, h1, linkIn, subjects, test } from './players'
import { outbox, setClock, textOf } from './program'
import { atDesk, download, paysOnline } from './staff'

// 31 May to 2 June 2027, Monday to Wednesday, belong to this file. The permit is in since 2 March.

test.beforeEach(({ visit }) => invoicesOn(visit))

test('[FR-29] "Did not come" is refused at 6:59 PM; at 7:20 PM Ben\'s name and the time are noted, money and invoice stay as they are, and he can undo it', async ({ visit }) => {
  await setClock('2027-05-31 18:30')
  const ben = await atDesk(visit)
  await ben.goto(`/staff/bookings/${await sells(ben, { name: 'Leo Tarde', hours: ['7 PM'], court: 2 })}`)
  const mark = ben.getByRole('button', { name: 'Did not come', exact: true })
  const [money, papers] = [card(ben, 'Money'), card(ben, 'Papers')]
  await expect(papers).toContainText('Invoice')
  await expect(mark).toHaveCount(0)

  await setClock('2027-05-31 19:00')
  await ben.reload()
  await expect(mark).toBeVisible()
  await setClock('2027-05-31 18:59', false) // the button is there, and the server says that it is too early
  await mark.click()
  await expect(ben.getByText('Play has not started yet.')).toBeVisible()

  await setClock('2027-05-31 19:20', false)
  await ben.reload()
  const before = [await money.textContent(), await papers.textContent()]
  await mark.click()
  await expect(ben.getByText('Marked as did not come at 7:20 PM.')).toBeVisible()
  await expect(card(ben, 'History').getByRole('listitem').first()).toHaveText(/^Marked "Did not come"7:20 PM, Ben$/)
  expect([await money.textContent(), await papers.textContent()]).toEqual(before)

  await ben.getByRole('button', { name: 'Undo "Did not come"' }).click()
  await expect(mark).toBeVisible()
  await expect(ben.getByText('Marked as did not come')).toHaveCount(0)
})

test('[SC-5, FR-25, FR-26] at the door: Ana\'s code is good once and can be undone; without a camera her booking code or her name do the same; a wrong day, a replaced code and a payment not approved each say so; a senior has to show the senior citizen card or pays ₱114.29 for a new invoice', async ({ visit }) => {
  test.setTimeout(120_000)
  await setClock('2027-06-01 17:00')
  const ben = await atDesk(visit)
  const ana = await buysOnline(visit, ben, 'Ana Puerta', '2027-06-01 19:00', { court: 2 })
  const leo = await buysOnline(visit, ben, 'Leo Puerta', '2027-06-02 19:00', { court: 2 })
  const ramon = await buysOnline(visit, ben, 'Ramon Puerta', '2027-06-01 19:00', { court: 3, card: 'QC-0012345', arrived: '285.71' })
  const { person: mia } = await paysOnline(visit, 'Mia Puerta', '2027-06-01 20:00', { court: 4 })
  const [hers, old, his] = [await emailedCode(ben, ana.person.email), await emailedCode(ben, leo.person.email), await emailedCode(ben, ramon.person.email)]
  await ben.goto(`/staff/bookings/${leo.code}`)
  await ben.getByRole('button', { name: 'Move', exact: true }).click()
  await (await newTime(ben, 'Leo Puerta', { day: '2027-06-02', at: '7 PM', court: 3 })).click()
  const moved = await emailedCode(ben, leo.person.email, 2)

  await setClock('2027-06-01 18:52', false)
  const door = await atDesk(visit, 'Ben', '/staff/check-in')
  await door.setViewportSize({ width: 360, height: 740 })
  const undo = door.getByRole('button', { name: 'Undo the check-in' })
  // The button says "Undoing" until the server answers. Whoever leaves the page before that stops the request.
  const takeBack = async () => {
    await Promise.all([door.waitForResponse('**/undo-check-in'), undo.click()])
    await expect(undo).toHaveCount(0)
  }
  const paid = 'Court 2, 7 to 8 PM, Ana Puerta, paid'
  await expect(await scan(door, hers)).toContainText(paid)
  await takeBack()

  // the camera fails
  await noCamera(door, 'NotFoundError')
  await door.goto('/staff/check-in')
  await expect(door.getByText('There is no camera to use here. Type the code.')).toBeVisible()
  await expect(await typeCode(door, ana.code)).toContainText(paid)
  await takeBack()
  await door.goto('/staff/bookings')
  await door.getByLabel('Find a booking').fill('Ana Puerta')
  await door.getByRole('list', { name: 'Bookings' }).getByRole('link', { name: ana.code }).click()
  await door.getByRole('link', { name: 'Check in', exact: true }).click()
  await expect(door.locator('.answer')).toContainText(paid)

  // each no says why
  await setClock('2027-06-01 18:55', false)
  await expect(await scan(door, hers)).toContainText('Already checked in at 6:52 PM by Ben')
  await expect(await scan(door, old)).toContainText('This code was replaced')
  await expect(await scan(door, moved)).toContainText('This is for Wed 2 Jun, 7 PM')
  const [checking] = await outbox(mia.email)
  await expect(await typeCode(door, checking.text!.match(/\b[A-Z\d]{3}-[A-Z\d]{3}\b/)![0])).toContainText('Not approved')

  // a discount: first the card
  const answer = await scan(door, his)
  await expect(answer.getByRole('heading')).toHaveText('Look at the card first')
  await expect(answer).toContainText('Senior citizen')
  await expect(answer).toContainText('QC-0012345')
  await expect(answer).toContainText('Only the senior citizen card counts, no other ID.')
  await answer.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
  await answer.getByRole('button', { name: '₱114.29 is paid, check in' }).click()
  await expect(answer).toContainText('Court 3, 7 to 8 PM, Ramon Puerta, paid')
  await door.goto(`/staff/bookings/${ramon.code}`)
  const papers = card(door, 'Papers').getByRole('listitem')
  await expect(papers).toHaveCount(3)
  await expect(papers.filter({ hasText: /^Credit memo/ })).toContainText('₱285.71')
  await expect(papers.filter({ hasText: /^Invoice.*₱400\.00$/ })).toHaveCount(1)
})

test('[FR-28] Ben corrects the address of a paid booking: the old private link says that it was replaced and shows no address, the new one is in an email to the right address, and only the new QR code checks in', async ({ visit }) => {
  await setClock('2027-06-02 14:00')
  const ben = await atDesk(visit)
  const { page: open, person, code } = await buysOnline(visit, ben, 'Ana Neu', '2027-06-02 15:00', { court: 1, arrived: '300' })
  const old = await emailedCode(ben, person.email)
  const right = person.email.replace('.com', '.org')
  await ben.goto(`/staff/bookings/${code}`)
  await ben.getByRole('button', { name: 'Correct the details' }).click()
  await ben.getByLabel('Email, if any').fill(right)
  await ben.getByRole('button', { name: 'Save the details' }).click()
  await expect(ben.getByText('The contact details are corrected.')).toContainText('new private link')

  // on the page that was open, and from the email that somebody else got
  for (const page of [open, await visit(linkIn((await outbox(person.email))[0]))]) {
    await expect(h1(page)).toHaveText('This link was replaced')
    await expect(page.getByRole('main')).toContainText('The new link is in the email to the corrected address.')
    await expect(page.getByRole('main')).not.toContainText(/@|Ana|Court 1/)
  }
  await expect.poll(() => subjects(right)).toEqual(['Your booking has a new link'])
  await expect(h1(await visit(linkIn((await outbox(right))[0])))).toHaveText('Court 1 is yours')

  const now = await emailedCode(ben, right)
  await setClock('2027-06-02 14:50', false)
  await expect(await scan(ben, old)).toContainText('This code was replaced')
  await expect(await scan(ben, now)).toContainText('Court 1, 3 to 4 PM, Ana Neu, paid')

  // that address was wrong too, and she has no other
  await ben.goto(`/staff/bookings/${code}`)
  await ben.getByRole('button', { name: 'Correct the details' }).click()
  await ben.getByLabel('Email, if any').fill('')
  await ben.getByRole('button', { name: 'Save the details' }).click()
  await expect(ben.getByText('The contact details are corrected.')).toContainText('The old link and QR code stop working.')
  await expect(h1(await visit(linkIn((await outbox(right))[0])))).toHaveText('This link was replaced')
})

test('[FR-17] the transfer that paid for Ramon is shown again: a walk-in with its number is refused until Ben writes why, and so is the difference when Ramon has no card', async ({ visit }) => {
  await setClock('2027-06-02 18:00')
  const ben = await atDesk(visit)
  const ramon = await buysOnline(visit, ben, 'Ramon Doble', '2027-06-02 20:00', { court: 4, card: 'QC-0012345', arrived: '285.71' })

  const book = await walkIn(ben, { name: 'Leo Doble', hours: ['8 PM'], court: 5, method: 'GCash', reference: ramon.reference })
  const warning = ben.getByRole('group', { name: 'This reference number was used on' })
  const why = ben.getByLabel('To approve anyway, write why')
  await book.click()
  await expect(warning.getByRole('link')).toHaveText([ramon.code])
  await why.fill('One transfer for both courts')
  await book.click()
  await expect(ben.getByRole('dialog', { name: 'Leo Doble is booked' })).toBeVisible()

  await noCamera(ben, 'NotFoundError')
  await ben.goto('/staff/check-in')
  const answer = await typeCode(ben, ramon.code)
  await answer.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
  await answer.getByRole('button', { name: 'GCash', exact: true }).click()
  await answer.getByLabel('Reference number').fill(ramon.reference)
  const pay = answer.getByRole('button', { name: '₱114.29 is paid, check in' })
  await pay.click()
  await expect(warning.getByRole('link')).toHaveCount(2) // his own booking, and Leo's
  await why.fill('He paid the rest in the same transfer')
  await pay.click()
  await expect(answer).toContainText('Court 4, 8 to 9 PM, Ramon Doble, paid')
})

test('[FR-26] Ramon got ₱50.00 back as goodwill and has no card: he pays the ₱114.29 of his discount and keeps the ₱50.00; a credit memo over ₱235.71 cancels what is left of the first invoice, and the new one is over ₱350.00', async ({ visit }) => {
  await setClock('2027-06-02 18:30')
  const ben = await atDesk(visit)
  const { page: his, code } = await buysOnline(visit, ben, 'Ramon Regalo', '2027-06-02 21:00', { court: 1, card: 'QC-0012345', arrived: '285.71' })
  await ben.goto(`/staff/bookings/${code}`)
  await ben.getByRole('button', { name: 'Record a refund' }).click()
  await (await moneyBack(ben, 'Ramon Regalo', { amount: '50', day: '2027-06-02', reference: '9001223355' })).click()
  await expect(ben.getByText('The refund of ₱50.00 to Ramon Regalo is recorded.')).toBeVisible()

  await noCamera(ben, 'NotFoundError')
  await ben.goto('/staff/check-in')
  const answer = await typeCode(ben, code)
  await answer.getByRole('button', { name: 'No card, ₱114.29 to pay' }).click()
  await answer.getByRole('button', { name: '₱114.29 is paid, check in' }).click()
  await expect(answer).toContainText('Court 1, 9 to 10 PM, Ramon Regalo, paid')

  // the PDFs on his own page, oldest first
  await his.reload()
  const save = his.getByRole('button', { name: /^Save (invoice|credit memo) \d/ })
  await expect(save).toHaveCount(4)
  const buttons = (await save.allInnerTexts()).map((name) => name.trim())
  expect(buttons.map((name) => name.replace(/ \d+$/, ''))).toEqual(['Save invoice', 'Save credit memo', 'Save credit memo', 'Save invoice'])
  const first = buttons[0].match(/\d+$/)![0].padStart(6, '0')
  const rest = [`Corrects Invoice ${first} of 2 June 2027 Reason: No card at the door`, 'Total ₱235.71']
  const full = ['Part of the price of Court 1, Wed 2 June 2027, 9 to 10 PM', 'Price before VAT ₱312.50', 'VAT, 12% ₱37.50', 'Total ₱350.00', '₱235.71', '₱114.29']
  for (const [at, parts] of [['Total ₱285.71'], ['Total ₱50.00'], rest, full].entries()) {
    const words = textOf((await download(his, buttons[at])).bytes).replace(/\s+/g, ' ')
    for (const part of parts) expect(words, buttons[at]).toContain(part)
  }
})
