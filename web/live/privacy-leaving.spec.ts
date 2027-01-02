import { execFileSync } from 'node:child_process'
import { readdirSync, readFileSync } from 'node:fs'
import { bookAddress, expect, h1, hold, someone, subjects, test } from './players'
import { answers, cleanUp, newSystem, rowsOf, sql, textOf } from './program'
import { approve, asOwner, chooseReason, download, paysOnline, pressWithCode, rejectButton, startInvoices } from './staff'

// A PostgreSQL 18 of its own with nothing in it, as Carla gets one at another company. On the computer's own network: a
// network card of its own would change the network 2 seconds later, and the browser would drop what it is loading.
const EMPTY = 'postgres://postgres:ci-only@localhost:5434/postgres'
test.beforeAll(() => {
  execFileSync('docker', ['run', '-d', '--rm', '--name', 'elsewhere', '--network', 'host', '-e', 'PGPORT=5434', '-e', 'POSTGRES_PASSWORD=ci-only', 'postgres:18'])
})
test.afterAll(() => {
  execFileSync('docker', ['rm', '-f', 'elsewhere'])
})

const BOOKS = `
  select 'booking', state, count(*), sum(total) from booking group by state
  union all select 'payment', decision, count(*), sum(amount_arrived) from payment group by decision
  union all select 'paper', kind, count(*), sum(total) from sales_document group by kind
  order by 1, 2`

test('[SC-12] [FR-62] Carla downloads everything, and an empty PostgreSQL 18 has the same bookings, payments and invoices; later the personal data is deleted, and the tax records stay for 10 years', async ({ visit }, info) => {
  test.slow() // a new system, another database, two nights
  await newSystem('2027-08-16 17:00')
  const carla = await asOwner(visit)
  const { page } = carla
  await startInvoices(carla)
  const { page: ana, person } = await paysOnline(visit, 'Ana Solis', '2027-08-16 19:00', { court: 1 })
  const { page: leo, person: buyer } = await paysOnline(visit, 'Leo Solis', '2027-08-16 19:00', { court: 2, hours: 2 })
  const { page: ramon } = await paysOnline(visit, 'Ramon Solis', '2027-08-16 19:00', { court: 3 })
  await hold(await visit(bookAddress('2027-08-16 19:00', 4)), { ...someone('Mia'), name: 'Mia Solis' })
  await page.goto('/staff')
  await approve(page, 'Ana Solis')
  await expect(h1(ana)).toHaveText('Court 1 is yours')
  await approve(page, 'Leo Solis', '800')
  await expect(h1(leo)).toHaveText('Court 2 is yours')
  await chooseReason(page, 'Ramon Solis', 'Money did not arrive')
  await rejectButton(page).click()
  await expect(h1(ramon)).toHaveText('We could not accept your payment')
  for (const { email } of [person, buyer]) await expect.poll(() => subjects(email)).toHaveLength(2) // both invoices are made

  // 1. she downloads everything
  await page.goto('/staff/settings')
  await page.getByRole('link', { name: 'Personal data' }).click()
  const [file] = await Promise.all([page.waitForEvent('download'), pressWithCode(carla, 'Download everything')])
  expect(file.suggestedFilename()).toBe('everything-2027-08-16.zip')
  const folder = info.outputPath('everything')
  execFileSync('unzip', ['-q', await file.path(), '-d', folder])

  // every list, and every invoice as a PDF
  const sales = rowsOf(readFileSync(`${folder}/spreadsheets/sales.csv`))
  expect(sales.map((sale) => [sale.Customer, sale.Number, sale.Total])).toEqual([['Ana Solis', '000001', '400.00'], ['Leo Solis', '000002', '800.00']])
  expect(readdirSync(`${folder}/spreadsheets`).toSorted()).toEqual(['bookings.csv', 'discounts.csv', 'log.csv', 'payments.csv', 'sales.csv'])
  expect(readdirSync(`${folder}/files`).toSorted()).toEqual(['invoice-000001.pdf', 'invoice-000002.pdf'])
  expect(textOf(readFileSync(`${folder}/files/invoice-000002.pdf`))).toContain('Leo Solis')

  // the database, with exactly the commands that the file itself names
  const commands = readFileSync(`${folder}/READ-ME.txt`, 'utf8').match(/^ {2}psql .+$/gm) ?? []
  expect(commands).toHaveLength(1)
  await answers(EMPTY)
  execFileSync('bash', ['-ec', commands.join('\n').replaceAll('<address of the database>', EMPTY)], { cwd: folder })
  const books = sql(BOOKS)
  expect(books.split('\n')).toEqual([
    'booking|confirmed|2|1200.00',
    'booking|held|1|400.00',
    'booking|rejected|1|400.00',
    'paper|invoice|2|1200.00',
    'payment|approved|2|1200.00',
    expect.stringMatching(/^payment\|rejected\|1\|/),
  ])
  expect(sql(BOOKS, EMPTY)).toBe(books)
  expect(sql('select count(*) from document_file', EMPTY)).toBe('0') // the PDFs lie in files/ already
  const opens = 'select count(link_secret) + (select count(password_hash) from staff) from booking'
  expect(Number(sql(opens))).toBeGreaterThan(1)
  expect(sql(opens, EMPTY)).toBe('0') // whoever finds this file gets in nowhere

  // six months after the last game: nobody can be reached or found any more, and no private link works
  await cleanUp('2028-02-17')
  expect(sql('select count(*) from booking where email is not null or mobile is not null or link_secret is not null')).toBe('0')
  expect(sql('select count(*) from screenshot')).toBe('0')
  await ana.reload()
  await expect(h1(ana)).toHaveText('We cannot find this booking')

  // the last day of the legal period: the sales are all there
  await cleanUp('2037-12-31')
  const later = await asOwner(visit, '/staff/money')
  await later.page.getByLabel('From', { exact: true }).fill('2027-08-01')
  await later.page.getByLabel('To', { exact: true }).fill('2027-08-31')
  expect(rowsOf((await download(later.page, 'Download Sales')).bytes)).toEqual(sales)
})
