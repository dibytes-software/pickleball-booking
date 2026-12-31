import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { sells } from './desk'
import { bookAddress, expect, hold, sendProof, someone, test } from './players'
import { newSystem, rowsOf } from './program'
import { approve, asOwner, atDesk, download, payment } from './staff'

// Monday 19 July 2027, on a new system with the test venue.

/** What the cells show when LibreOffice Calc opens this .csv file. It is told to run formulas, which it asks about on a
 *  screen: the last value. The others: comma, quotation mark, UTF-8, from line 1. */
function inSpreadsheet(folder: string, name: string, csv: string) {
  const [file, filter] = [`${folder}/${name}`, 'Text - txt - csv (StarCalc)']
  writeFileSync(file, csv)
  const how = ['--headless', `--infilter=${filter}:44,34,76,1,,0,false,false,true,false,false,0,true`, '--convert-to', `csv:${filter}:44,34,76`]
  execFileSync('soffice', [...how, '--outdir', `${folder}/shown`, file], { stdio: 'pipe' })
  return rowsOf(readFileSync(`${folder}/shown/${name}`))
}

test('[FR-50] a player is called =1+1: when the lists for the bookkeeper are opened in a spreadsheet, the cell shows the name with an apostrophe in front, and no formula runs', async ({ visit }, info) => {
  test.setTimeout(120_000)
  await newSystem('2027-07-19 17:00')
  const player = await visit(bookAddress('2027-07-19 19:00', 2))
  await hold(player, { ...someone('Ana'), name: '=1+1' })
  await sendProof(player)
  const ben = await atDesk(visit)
  await approve(ben, '=1+1')
  await expect(payment(ben)).toContainText('Approved: =1+1')
  await sells(ben, { name: '=1+1', hours: ['8 PM'], court: 3, card: ['senior', 'QC-0012345'] })

  const carla = await asOwner(visit, '/staff/money')
  const folder = info.outputPath('lists')
  mkdirSync(folder, { recursive: true })
  for (const [list, column, lines] of [['Bookings', 'Name', 2], ['Payments', 'Name', 2], ['Sales', 'Customer', 2], ['Discount sales', 'Name', 1]] as const) {
    // only the list with ID numbers asks for a code
    const { name, bytes } = await download(list === 'Discount sales' ? carla : carla.page, `Download ${list}`)
    const names = (csv: string) => inSpreadsheet(folder, name, csv).map((row) => row[column])
    // The apostrophe in front keeps the text a text. A .csv file has no other way to say so, and the cell shows it.
    expect(names(bytes.toString()), list).toEqual(Array(lines).fill("'=1+1"))
    // Without it the same spreadsheet runs the formula, so this test would see one.
    expect(names(bytes.toString().replaceAll("'=1+1", '=1+1')), list).toEqual(Array(lines).fill('2'))
  }
})
