import type { Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import type { MoneyDay } from '../src/lib/api'
import { me, problem, venue } from './fixtures'
import { type Api, expect, refuse, test } from './harness'
import { carla, line, settings } from './owner.fixtures'

const day = (date: string): MoneyDay => ({ day: date, methods: [{ method: 'cash', came_in: '100.00', went_out: '400.00' }], came_in: '100.00', went_out: '400.00', net: '-300.00' })
const clerk = (api: Api) =>
  api
    .on('GET /api/venue', venue())
    .on('GET /api/staff/me', me())
    .on('GET /api/staff/money/2027-03-03', day('2027-03-03'))
    .on('GET /api/staff/money/2027-03-02', day('2027-03-02'))
    .on('GET /api/staff/paper-missing', {
      rows: [line('Ana Reyes', '2027-03-03', 7), line('Leo Cruz', '2027-03-03', 8, { code: 'LC8-2PX' }), line('Mia Santos', '2027-03-03', 9, { code: 'MS4-7KD' })],
      next: null,
    })

test('missing paper numbers are typed one after the other with the keyboard', async ({ page, api }) => {
  clerk(api)
    .on('POST /api/staff/bookings/KT7-42Q/paper-number', {})
    .on('POST /api/staff/bookings/LC8-2PX/paper-number', () => refuse(409, problem('number_used', 'Paper invoice 000124 already belongs to another booking.')))
    .on('POST /api/staff/bookings/MS4-7KD/paper-number', {})
  await page.goto('/staff/money')
  await page.getByLabel('Date on the paper invoices').fill('2027-03-02')
  await page.getByLabel(/^Paper number for Ana Reyes/).focus()
  await page.keyboard.type('000124')
  await page.keyboard.press('Enter')
  const leo = page.getByLabel(/^Paper number for Leo Cruz/)
  await expect(leo).toBeFocused()
  await expect(page.getByLabel(/^Paper number for Ana Reyes/)).toHaveCount(0)
  await page.keyboard.type('000124')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Paper invoice 000124 already belongs to another booking.')).toBeVisible()
  await expect(leo).toBeFocused()
  await expect(leo).toHaveValue('000124')
  api.on('POST /api/staff/bookings/LC8-2PX/paper-number', {}).on('GET /api/staff/paper-missing', { rows: [], next: null })
  await leo.fill('000125')
  await page.keyboard.press('Enter')
  await expect(page.getByLabel(/^Paper number for Mia Santos/)).toBeFocused()
  await page.keyboard.type('000126')
  await page.keyboard.press('Enter')
  await expect(page.getByText('None. Every paid booking has its invoice number.')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Missing paper numbers' })).toBeFocused()
  expect(api.called('POST /api/staff/bookings/KT7-42Q/paper-number')[0].postDataJSON()).toEqual({ number: '000124', date: '2027-03-02' })
})

test('staff begin with a later missing number, and saving it keeps the lines before it', async ({ page, api }) => {
  clerk(api)
    .on('GET /api/staff/paper-missing', (request) =>
      request.url().endsWith('?after=50')
        ? { rows: [line('Leo Cruz', '2027-03-03', 8, { code: 'LC8-2PX' }), line('Mia Santos', '2027-03-03', 9, { code: 'MS4-7KD' })], next: null }
        : { rows: [line('Ana Reyes', '2027-03-03', 7)], next: '50' },
    )
    .on('POST /api/staff/bookings/LC8-2PX/paper-number', {})
  await page.goto('/staff/money')
  await page.getByRole('button', { name: 'Show 50 more' }).click()
  const leo = page.getByLabel(/^Paper number for Leo Cruz/)
  await leo.fill('000125')
  await leo.press('Enter')
  await expect(page.getByLabel(/^Paper number for Mia Santos/)).toBeFocused()
  await expect(leo).toHaveCount(0)
  await expect(page.getByLabel(/^Paper number for Ana Reyes/)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Show 50 more' })).toHaveCount(0)
})

test('a line that is saved while more lines are on their way does not come back', async ({ page, api }) => {
  const ana = line('Ana Reyes', '2027-03-03', 7, { code: 'AR2-9QX' })
  const leo = line('Leo Cruz', '2027-03-03', 8, { code: 'LC8-2PX' })
  let arrive = () => {}
  const late = new Promise<void>((done) => (arrive = done))
  let saved = false
  clerk(api)
    .on('GET /api/staff/paper-missing', async (request) => {
      if (!request.url().endsWith('?after=50')) return { rows: saved ? [leo] : [ana, leo], next: '50' }
      await late
      return { rows: [line('Mia Santos', '2027-03-03', 9, { code: 'MS4-7KD' })], next: null }
    })
    .on('POST /api/staff/bookings/AR2-9QX/paper-number', () => {
      saved = true
      return {}
    })
  await page.goto('/staff/money')
  const more = page.getByRole('button', { name: 'Show 50 more' })
  await more.click()
  const first = page.getByLabel(/^Paper number for Ana Reyes/)
  await first.fill('000125')
  await first.press('Enter')
  await expect(first).toHaveCount(0)
  arrive()
  await more.click()
  await expect(page.getByLabel(/^Paper number for Mia Santos/)).toBeVisible()
  await expect(first).toHaveCount(0)
})

test('the day stands in the address, and moving ends at today', async ({ page, api }) => {
  clerk(api)
  await page.goto('/staff/money?day=2030-01-01')
  await expect(page.getByRole('heading', { level: 2 }).first()).toHaveText('Wed 3 Mar, today')
  await expect(page.getByRole('button', { name: 'Day after' })).toBeDisabled()
  await expect(page.getByRole('row', { name: 'Cash ₱100.00 ₱400.00 -₱300.00' })).toBeVisible()
  await page.getByRole('button', { name: 'Day before' }).click()
  await expect(page).toHaveURL('/staff/money?day=2027-03-02')
  await expect(page.getByRole('heading', { level: 2 }).first()).toHaveText('Tue 2 Mar')
  await page.getByRole('button', { name: 'Day after' }).click()
  await expect(page).toHaveURL('/staff/money?day=2027-03-03')
})

test('a clerk gets no goals and no lists, and the page does not ask for them', async ({ page, api }) => {
  clerk(api)
  await page.goto('/staff/money')
  await expect(page.getByLabel(/^Paper number for Ana Reyes/)).toBeVisible()
  await expect(page.getByText('Four goals')).toHaveCount(0)
  expect(api.called('GET /api/staff/success')).toHaveLength(0)
})

test('many missing paper numbers push nothing down beside them, and on a phone they come before the lists', async ({ page, api }) => {
  const many = Array.from({ length: 8 }, (_, i) => line(`Ana ${i}`, '2027-03-03', 7, { code: `AN${i}-7KD` }))
  clerk(api)
    .on('GET /api/staff/me', carla())
    .on('GET /api/staff/success', { from: '2027-03-01', to: '2027-03-03', numbers: [] })
    .on('GET /api/staff/paper-missing', { rows: many, next: null })
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/staff/money')
  await expect(page.getByLabel(/^Paper number for Ana/)).toHaveCount(8)
  await expect(page.getByRole('row', { name: /^All/ })).toBeVisible()
  const top = async (name: string) => (await page.getByRole('heading', { name }).boundingBox())!.y
  expect(await top('Missing paper numbers')).toBeLessThan(200)
  expect(await top('Lists for the bookkeeper')).toBeLessThan(800)
  await page.setViewportSize({ width: 360, height: 740 })
  expect(await top('Missing paper numbers')).toBeLessThan(await top('Lists for the bookkeeper'))
})

test('a list for the bookkeeper is asked for with its days and named after them', async ({ page, api }) => {
  clerk(api).on('GET /api/staff/me', carla()).on('GET /api/staff/success', { from: '2027-03-01', to: '2027-03-03', numbers: [] }).on('GET /api/staff/downloads/discounts.csv', { made: 'up' })
  await page.goto('/staff/money')
  await page.getByLabel('From', { exact: true }).fill('2027-02-03')
  await page.getByLabel('To', { exact: true }).fill('2027-01-31')
  await expect(page.getByText('The last day comes before the first one.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Download Discount sales' })).toBeDisabled()
  await page.getByRole('button', { name: 'Last month' }).click()
  const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Download Discount sales' }).click()])
  expect(download.suggestedFilename()).toBe('discounts-2027-02-01-to-2027-02-28.csv')
  expect(await readFile(await download.path(), 'utf8')).toBe('{"made":"up"}')
  expect(new URL(api.called('GET /api/staff/downloads/discounts.csv')[0].url()).search).toBe('?from=2027-02-01&to=2027-02-28')
})

test('the list with ID numbers asks for a code first', async ({ page, api }) => {
  const list = 'GET /api/staff/downloads/discounts.csv'
  const no = 'This code is not right, or it was used already. Please wait for the next one and type it.'
  clerk(api)
    .on('GET /api/staff/me', carla())
    .on('GET /api/staff/success', { from: '2027-03-01', to: '2027-03-03', numbers: [] })
    .on(list, () => refuse(403, problem('code_needed', no)))
  await page.goto('/staff/money')
  const button = page.getByRole('button', { name: 'Download Discount sales' })
  const code = page.getByLabel('Code', { exact: true })
  await button.click()
  await expect(code).toBeFocused()
  await expect(page.getByText(no)).toHaveCount(0) // nobody has typed one yet
  await code.fill('111 111')
  await button.click()
  await expect(page.getByText(no)).toHaveCount(1)
  await expect(code).toBeFocused()
  await expect(code).toHaveValue('111 111')
  api.on(list, { made: 'up' })
  await code.fill('123 456')
  const [download] = await Promise.all([page.waitForEvent('download'), page.keyboard.press('Enter')])
  expect(download.suggestedFilename()).toBe('discounts-2027-03-01-to-2027-03-03.csv')
  expect(api.called(list).map((asked) => asked.headers()['second-step'])).toEqual([undefined, '111111', '123456'])
  await expect(code).toHaveCount(0)
})

test('the sales list on paper has the rows of the file and their total, on A4 in landscape, and nothing else of the page', async ({ page, api }) => {
  const names = 'Date,Document,Number,Corrects invoice,Paper invoice number,Paper invoice date,Customer,TIN,Address,Description,Price before VAT,Discount,Net sales,Sales with VAT,Sales free of VAT,VAT,Total,Booking code'
  const sale = '2027-02-01,Invoice,000001,,,,"Reyes, Ana ""Annie""",123-456-789-00000,"1 Sample Street\nMakati",Court 2,357.14,0.00,357.14,357.14,0.00,42.86,400.00,KT7-42Q'
  const back = (number: number) => `2027-02-02,Credit memo,${String(number).padStart(6, '0')},000001,,,'=1+1,,,Rain,-133.93,0.00,-133.93,-133.93,0.00,-16.07,-150.00,WMW-MWM`
  clerk(api)
    .on('GET /api/staff/me', carla())
    .on('GET /api/staff/success', { from: '2027-03-01', to: '2027-03-03', numbers: [] })
    .on('GET /api/staff/settings', settings())
    .on('GET /api/staff/downloads/sales.csv', () => `\uFEFF${[names, sale, ...Array.from({ length: 520 }, (_, i) => back(i + 1))].join('\n')}\n`)
  await page.goto('/staff/money')
  await page.getByLabel('To', { exact: true }).fill('2027-02-28')
  await page.getByLabel('From', { exact: true }).fill('2027-01-28')
  const print = page.getByRole('button', { name: 'Print Sales list on paper' })
  await expect(print).toBeDisabled()
  await expect(page.getByRole('button', { name: 'Download Sales' })).toBeEnabled()
  await page.getByLabel('From', { exact: true }).fill('2027-01-29')
  await expect(print).toBeEnabled()
  await page.getByLabel('From', { exact: true }).fill('2027-02-01')
  const asked = page.evaluate(() => new Promise<void>((done) => (window.print = () => done())))
  await print.click()
  await asked
  expect(new URL(api.called('GET /api/staff/downloads/sales.csv')[0].url()).search).toBe('?from=2027-02-01&to=2027-02-28')
  const list = page.locator('.on-paper')
  await expect(list).toBeHidden()
  await expect(page.getByText('The file is on your device.')).toHaveCount(0)

  await page.emulateMedia({ media: 'print' })
  await expect(list).toBeVisible()
  await expect(page.locator('#root')).toBeHidden()
  const rows = await list.locator('tr').evaluateAll((all) => all.map((row) => [...row.children].map((cell) => cell.textContent)))
  // two tables with two lines of heading each, 521 documents and the total
  expect(rows).toHaveLength(526)
  expect(rows[503]).toEqual(names.split(','))
  expect(rows[0]).toEqual(['Sample Venue, Sample Sports Ventures Inc.TIN 000-000-000-00000Sales list, Mon 1 Feb 2027 to Sun 28 Feb 2027'])
  expect(rows[1]).toEqual(names.split(','))
  expect(rows[2].slice(6, 10)).toEqual(['Reyes, Ana "Annie"', '123-456-789-00000', '1 Sample Street\nMakati', 'Court 2'])
  expect(rows[3]).toEqual(back(1).split(','))
  expect(rows[525]).toEqual(['Total', '', '', '', '', '', '', '', '', '', '-69286.46', '0.00', '-69286.46', '-69286.46', '0.00', '-8313.54', '-77600.00', ''])
  // on the 281 mm of the paper a booking code has one line; the widest of all breaks, because the edge would cut it off
  await page.setViewportSize({ width: 1062, height: 700 })
  const codes = list.locator('td:nth-child(18)').evaluateAll((all) =>
    all.slice(0, 2).map((cell) => {
      const text = document.createRange()
      text.selectNodeContents(cell)
      return { lines: text.getClientRects().length, cut: cell.scrollWidth > cell.clientWidth }
    }),
  )
  expect(await codes).toEqual([{ lines: 1, cut: false }, { lines: 2, cut: false }])
  // the page itself says A4 in landscape
  const pdf = (await page.pdf({ preferCSSPageSize: true })).toString('latin1')
  const sizes = [...pdf.matchAll(/\/MediaBox \[0 0 ([\d.]+) ([\d.]+)/g)].map(([, width, height]) => [Number(width), Number(height)])
  expect(sizes.length).toBeGreaterThan(1)
  expect(sizes.filter(([width, height]) => Math.abs(width - 842) > 2 || Math.abs(height - 595) > 2)).toEqual([])
})

const NAMES = 'Date,Document,Number,Corrects invoice,Paper invoice number,Paper invoice date,Customer,TIN,Address,Description,Price before VAT,Discount,Net sales,Sales with VAT,Sales free of VAT,VAT,Total,Booking code'
const onPaper = (number: string, name: string) => `2027-03-01,Paper invoice,${number},,${number},,${name},,,Court 2,357.14,0.00,357.14,357.14,0.00,42.86,400.00,KT7-42Q`
const prints = async (page: Page) => {
  const asked = page.evaluate(() => new Promise<void>((done) => (window.print = () => done())))
  await page.getByRole('button', { name: 'Print Sales list on paper' }).click()
  await asked
  return page.locator('.on-paper tbody tr').evaluateAll((all) => all.map((row) => [row.children[2].textContent, row.children[6].textContent, row.children[16].textContent].join('|')))
}

test('a sales list that is printed again has only the rows of the new file', async ({ page, api }) => {
  let typed = ''
  clerk(api)
    .on('GET /api/staff/me', carla())
    .on('GET /api/staff/success', { from: '2027-03-01', to: '2027-03-03', numbers: [] })
    .on('GET /api/staff/settings', settings())
    .on('GET /api/staff/downloads/sales.csv', () => `\uFEFF${[NAMES, onPaper('', 'Ana'), onPaper(typed, 'Mia'), onPaper('', 'Leo')].join('\n')}\n`)
  await page.goto('/staff/money')
  expect(await prints(page)).toEqual(['|Ana|400.00', '|Mia|400.00', '|Leo|400.00', '||1200.00'])
  typed = '000204' // Ben has typed the second of the three missing numbers meanwhile
  expect(await prints(page)).toEqual(['|Ana|400.00', '000204|Mia|400.00', '|Leo|400.00', '||1200.00'])
})

test('names on the printed sales list stay text in their own cell, and the list goes with the page', async ({ page, api }) => {
  const names = ['<img src=x onerror="document.title=1">', '<script>document.title=2</script>', 'Ana,400.00\n2027-03-01,Invoice,000009', "'=1+1"]
  clerk(api)
    .on('POST /api/staff/bookings/find', { rows: [], next: null })
    .on('GET /api/staff/me', carla())
    .on('GET /api/staff/success', { from: '2027-03-01', to: '2027-03-03', numbers: [] })
    .on('GET /api/staff/settings', settings())
    .on('GET /api/staff/downloads/sales.csv', () => `\uFEFF${[NAMES, ...names.map((name, i) => onPaper(`00020${i}`, `"${name.replaceAll('"', '""')}"`))].join('\n')}\n`)
  await page.goto('/staff/money')
  await expect(page).toHaveTitle('Money')
  expect(await prints(page)).toEqual([...names.map((name, i) => `00020${i}|${name}|400.00`), '||1600.00'])
  await expect(page.locator('.on-paper :is(img, script, a)')).toHaveCount(0)
  await expect(page).toHaveTitle('Money')
  await page.getByRole('link', { name: 'Bookings', exact: true }).click()
  await expect(page.locator('.on-paper')).toHaveCount(0)
})
