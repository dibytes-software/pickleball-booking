import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { test, type Page } from '@playwright/test'
import type { HoldAnswer, HoldRequest } from '../src/lib/api'
import { momentOf } from '../src/lib/format'
import { speedTests } from '../tests/speed'
import { momentIn, setClock } from './program'

// A day of its own, so that no other test has taken the courts.
const DAY = '2027-03-17'
const EVENING = `${DAY} 17:15`

/** The test venue has a photo of one byte. These measurements need a real one: the stand-in that ships with the pages. */
test.beforeAll(() => {
  const photo = readFileSync(new URL('../public/media/venue-photo.webp', import.meta.url)).toString('hex')
  const sql = `update picture set bytes = '\\x${photo}', mime = 'image/webp', width = 840, height = 560 where id = (select photo_id from venue);`
  const database = process.env.DATABASE_OWNER_URL ?? 'postgres://postgres:ci-only@localhost:5432/booking'
  execFileSync('psql', [database, '-qv', 'ON_ERROR_STOP=1'], { input: sql })
})
test.beforeEach(() => setClock(EVENING))

/** Ana holds any free court at 7 PM. The answer brings the private link. */
async function hold(page: Page) {
  await page.goto('/')
  const wish: HoldRequest = {
    court_id: null, hours: [momentOf(DAY, 19)], company: null, discount: null,
    name: 'Ana Reyes', email: 'ana@example.com', mobile: '0917 000 0001',
  }
  const answer = await page.evaluate(async (body) => {
    const headers = { 'content-type': 'application/json', 'idempotency-key': crypto.randomUUID() }
    const got = await fetch('/api/bookings', { method: 'POST', headers, body: JSON.stringify(body) })
    return { status: got.status, body: (await got.json()) as HoldAnswer }
  }, wish)
  if (answer.status >= 300) throw new Error(`no hold, the program answered ${answer.status}`)
  return answer.body.link
}

speedTests({ evening: momentIn(EVENING), book: `/book?from=${momentOf(DAY, 20)}&hours=1`, booking: hold })
