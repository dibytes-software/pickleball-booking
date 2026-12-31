import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'
import { expect, test } from './players'
import { rowsOf, setClock, sql } from './program'
import { approve, asOwner, atDesk, payment, paysOnline, pressWithCode } from './staff'

const BOOKS = `
  select 'bookings', count(*), sum(total) from booking
  union all select 'payments', count(*), sum(amount_arrived) from payment
  union all select kind, count(*), sum(total) from sales_document group by kind
  order by 1`

test('[FR-62] the owner downloads everything, and it loads into an empty PostgreSQL 18 with the same bookings, payments and invoices', async ({ visit }, info) => {
  await setClock('2027-06-07 10:00')
  await paysOnline(visit, 'Ana Dela Torre', '2027-06-07 19:00', { court: 1 })
  const ben = await atDesk(visit)
  await approve(ben, 'Ana Dela Torre')
  await expect(payment(ben)).toContainText('Approved: Ana Dela Torre')
  // the PDF is made up to 2 seconds later
  await expect.poll(() => sql('select count(*) from document_file')).not.toBe('0')

  const withoutFile = 'select count(*) from sales_document d where not exists (select from document_file f where f.document_id = d.id)'
  await expect.poll(() => sql(withoutFile), 'the program makes the PDF of each paper').toBe('0')

  const carla = await asOwner(visit, '/staff/privacy')
  const [file] = await Promise.all([carla.page.waitForEvent('download'), pressWithCode(carla, 'Download everything')])
  expect(file.suggestedFilename()).toBe('everything-2027-06-07.zip')
  const folder = info.outputPath('everything')
  await file.saveAs(`${folder}.zip`)
  execFileSync('unzip', ['-q', `${folder}.zip`, '-d', folder])

  // As the note inside says.
  const empty = (process.env.DATABASE_OWNER_URL ?? 'postgres://postgres:ci-only@localhost:5432/booking').replace(/[^/]+$/, 'everything')
  sql('drop database if exists everything')
  sql('create database everything')
  const command = readFileSync(`${folder}/READ-ME.txt`, 'utf8').match(/^ *(pg_restore .*)<address of the database>(.*)$/m)
  if (!command) throw new Error('the note does not say how to load it')
  execFileSync('bash', ['-c', `${command[1]}"$1"${command[2]}`, 'bash', empty], { cwd: folder })
  const books = execFileSync('psql', [empty, '-qAt', '-c', BOOKS], { encoding: 'utf8' }).trim()
  expect(books).toBe(sql(BOOKS))
  expect(books).toMatch(/^bookings\|[1-9]/m)
  expect(books).toMatch(/^payment_receipt\|[1-9]/m)

  const bookings = rowsOf(readFileSync(`${folder}/spreadsheets/bookings.csv`))
  expect(bookings.map((row) => row.Name)).toContain('Ana Dela Torre')
  // Every paper is there as a file, so the copy of the database goes without them.
  const papers = readdirSync(`${folder}/files`).filter((name) => name.endsWith('.pdf'))
  expect(String(papers.length)).toBe(sql('select count(*) from sales_document'))
  expect(execFileSync('psql', [empty, '-qAt', '-c', 'select count(*) from document_file'], { encoding: 'utf8' }).trim()).toBe('0')
})
