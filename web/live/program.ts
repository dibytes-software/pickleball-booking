import { execFileSync } from 'node:child_process'
import { createHmac, randomUUID } from 'node:crypto'
import { appendFileSync, existsSync, readFileSync, readlinkSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { expect, type Page } from '@playwright/test'

const app = process.env.PUBLIC_URL ?? 'http://localhost:8080'
// ops/test/stand-ins.mjs, in place of Resend and the watcher
export const standIns = process.env.RESEND_URL ?? 'http://localhost:8025'

export type Mail = {
  id: string
  at: string
  from: string
  to: string[]
  subject: string
  reply_to?: string
  html?: string
  text?: string
  attachments?: { filename: string; content: string }[]
  tags: { name: string; value: string }[]
}
export type Signal = { name: string; ok: boolean; at: string }

export async function ask(url: string, body?: object) {
  // The program takes changes only from its own pages, and knows them by this address. A kept connection would end with
  // the program at a restart(), and Node may not hear of it before the next request.
  const headers = { 'content-type': 'application/json', origin: app, connection: 'close' }
  const answer = await fetch(url, { headers, ...(body && { method: 'POST', body: JSON.stringify(body) }) })
  if (!answer.ok) throw new Error(`${url} answered ${answer.status}`)
  return answer
}

/** Sets the program's clock to a moment in Manila, "2027-03-03 19:00". It goes on from there, or stands still. */
export const setClock = (manila: string, runs = true) => moveClock(momentIn(manila), runs)
/** The same with a moment as the program writes it. */
export async function moveClock(at: string, runs = true) {
  saveMarks()
  await ask(`${app}/test/clock`, { at, runs })
}
/** What the program's clock says now. */
export const programTime = async (): Promise<string> => (await (await ask(`${app}/api/venue`)).json()).now
export const momentIn = (manila: string) => new Date(`${manila.replace(' ', 'T')}+08:00`).toISOString()

/** The same moment for the browser, so that countdowns on the page agree with the program. Before `goto`. */
export const setPageClock = (page: Page, manila: string) => page.clock.install({ time: new Date(momentIn(manila)) })

/** Emails that left the program, oldest first. The program sends within seconds, so wait: `expect.poll(() => outbox(to))`. */
export const outbox = async (to = ''): Promise<Mail[]> => (await ask(`${standIns}/outbox?to=${encodeURIComponent(to)}`)).json()

/** From now on Resend refuses every email, or takes them again. */
export const switchMail = (on: boolean) => ask(`${standIns}/${on ? 'up' : 'down'}`, {})

/** What Resend tells the program about an email later, with its signature. The key is the one in ops/test/settings.sh. */
export async function report(mail: Mail, type: 'email.delivered' | 'email.bounced') {
  const id = randomUUID()
  const at = String(Math.floor(Date.parse(await programTime()) / 1000))
  const tags = Object.fromEntries(mail.tags.map(({ name, value }) => [name, value]))
  const body = JSON.stringify({ type, data: { email_id: mail.id, tags } })
  const signature = createHmac('sha256', Buffer.from('bWFkZS11cC1mb3ItdGVzdHM=', 'base64')).update(`${id}.${at}.${body}`).digest('base64')
  const headers = { 'content-type': 'application/json', 'svix-id': id, 'svix-timestamp': at, 'svix-signature': `v1,${signature}` }
  const answer = await fetch(`${app}/hooks/resend`, { method: 'POST', headers, body })
  if (!answer.ok) throw new Error(`the report was refused: ${answer.status}`)
}

/** What the program told the watcher, oldest first. */
export const signals = async (): Promise<Signal[]> => (await ask(`${standIns}/signals`)).json()

/** Forgets emails and signals and takes emails again. The database stays as it is. */
export const forget = () => ask(`${standIns}/reset`, {})

const root = new URL('../../', import.meta.url)

/** The program that runs now. Only on Linux, as on the runner. */
function running() {
  const pid = readFileSync(new URL('results/app/app.pid', root), 'utf8').trim()
  return { pid, program: readlinkSync(`/proc/${pid}/exe`) }
}

/** Runs another command of the program beside it, at the same time of day, and gives what it prints:
 *  `command('check', 'emails')`. */
export async function command(...words: string[]) {
  const env = { ...process.env, TEST_CLOCK: await programTime() }
  return execFileSync('bash', ['-c', 'source ops/test/settings.sh; "$0" "$@"', running().program, ...words], { cwd: root, env, encoding: 'utf8' })
}

/** Stops the program the way the host does. */
async function stop() {
  const { pid, program } = running()
  process.kill(Number(pid))
  await expect.poll(() => existsSync(`/proc/${pid}`), 'the program stops').toBe(false)
  return program
}
const start = (program: string, at: string, how: object) =>
  execFileSync('bash', ['ops/test/start-app.sh', program], { cwd: root, env: { ...process.env, TEST_CLOCK: at, ...how }, stdio: 'ignore' })

/** Stops the program and starts it again on the same database. Its clock goes on. `database`: PostgreSQL restarts too. */
export async function restart({ database = false } = {}) {
  const at = await programTime()
  const program = await stop()
  if (database) {
    const container = execFileSync('docker', ['ps', '-q', '--filter', 'publish=5432'], { encoding: 'utf8' }).trim()
    execFileSync('docker', ['restart', container], { stdio: 'ignore' })
    await answers()
    // Its network card is new, and its address counts only after 2 seconds. At that moment a browser drops what it loads.
    await expect.poll(() => execFileSync('ip', ['-6', 'addr', 'show', 'tentative']).toString(), 'the network is as it stays').toBe('')
  }
  start(program, at, { MIGRATE: 'no' })
}

/** Puts another version of the program in place as Railway does: stop, bring the tables up to date, start. Gives the
 *  version that ran before. */
export async function putInPlace(version: string) {
  const at = await programTime()
  const before = await stop()
  start(version, at, {})
  return before
}

/** The clean-up of this night, which is due from 3 AM on. The program looks for it when it starts, and then once a minute. */
export async function cleanUp(day: string) {
  await setClock(`${day} 03:01`)
  await restart()
  const done = `select count(*) from job_run where name = 'clean_up' and period = '${day}' and done_at is not null`
  await expect.poll(() => sql(done), `the clean-up of ${day}`).toBe('1')
}

const DATABASE = process.env.DATABASE_OWNER_URL ?? 'postgres://postgres:ci-only@localhost:5432/booking'
const psql = (database: string, ...what: string[]) => execFileSync('psql', [database, '-qAt', '-v', 'ON_ERROR_STOP=1', ...what], { encoding: 'utf8', stdio: 'pipe' }).trim()

/** Runs SQL as the owner of the tables, for what no page can do, and gives what psql prints: values apart by |. */
export const sql = (text: string, database = DATABASE) => psql(database, '-c', text)
/** The address of another database beside the first one: `sql('select 1', otherDatabase('venue_second_example'))`. */
export const otherDatabase = (name: string) => DATABASE.replace(/[^/]+$/, name)
/** Puts the test venue of venue.sql into a database that has nothing but its tables. */
export const fillVenue = (database: string) =>
  execFileSync('psql', [database, '-qv', 'ON_ERROR_STOP=1', '-f', 'web/live/venue.sql'], { cwd: root, stdio: 'pipe' })
/** Waits until PostgreSQL takes questions, after a start. */
export const answers = (database = DATABASE) => expect(() => sql('select 1', database)).toPass({ timeout: 30_000 })
/** Notes what the database knows about people, before the clean-up of a later day or a new system takes it away.
 *  ops/test/logs.sh looks for all of it in the log. */
const saveMarks = () => appendFileSync(new URL('results/marks', root), `${psql(DATABASE, '-f', fileURLToPath(new URL('ops/test/marks.sql', root)))}\n`)
/** Every row of every table as text. */
export const allRows = () => execFileSync('pg_dump', ['--data-only', DATABASE], { encoding: 'utf8', maxBuffer: 2 ** 28 })

// ops/test/settings.sh gives the program this login
const APP_LOGIN = process.env.APP_DATABASE_URL ?? 'postgres://booking_app:madeupmadeupmadeup@localhost:5432/booking'
/** Runs SQL with the app's own login, which may do less. */
export const sqlAsApp = (text: string) => psql(APP_LOGIN, '-c', text)
/** Why the database refuses the app's own login to do this. It is an error when it does not refuse. */
export function refusalOf(text: string): string {
  let answer
  try {
    answer = sqlAsApp(text)
  } catch (error) {
    return (error as { stderr: string }).stderr
  }
  throw new Error(`the database did it: ${text} ${answer}`)
}

/** The program on a new database, at this moment in Manila, with the test venue of venue.sql, or with nothing at all as
 *  on the first day. Everything from before is gone, so a test that calls it does so first. `limits: 1` gives each
 *  internet connection the limits of the live site; the usual hundredfold lets many tests share a runner. `testCopy`
 *  makes it the copy for trying things out, which sends every email to Carla. `places: 2` has room for one more venue. */
export async function newSystem(manila: string, { venue = true, limits = 100, testCopy = false, places = 1 } = {}) {
  saveMarks()
  const program = await stop()
  const others = sql("select datname from pg_database where datname like 'venue\\_%'").split('\n').filter(Boolean)
  const name = new URL(DATABASE).pathname.slice(1)
  const drop = [...others, name].flatMap((one) => ['-c', `drop database ${one} with (force)`])
  psql(DATABASE.replace(/[^/]+$/, 'postgres'), ...drop, '-c', `create database ${name}`)
  await forget()
  start(program, momentIn(manila), {
    LIMIT_FACTOR: String(limits),
    PLACES: String(places),
    ...(venue && { VENUE_SQL: 'web/live/venue.sql' }),
    ...(testCopy && { TEST_COPY: 'true', MAIL_ONLY_TO: 'carla@example.com' }),
  })
}

/** The rows of a list for the bookkeeper. Each value has the name of its column. */
export function rowsOf(csv: Buffer): Record<string, string>[] {
  const rows: string[][] = [[]]
  for (const [, cell, end] of csv.toString('utf8').replace('\uFEFF', '').matchAll(/("(?:[^"]|"")*"|[^",\n]*)(,|\n|$)/g)) {
    rows[rows.length - 1].push(cell.startsWith('"') ? cell.slice(1, -1).replaceAll('""', '"') : cell)
    if (end === '\n') rows.push([])
  }
  const [names, ...more] = rows.slice(0, -1) // every line ends with a line break, so the last one is empty
  return more.map((row) => Object.fromEntries(names.map((name, i) => [name, row[i]])))
}

/** What one column of such a list adds up to, counted in centavos. */
export const sumOf = (rows: Record<string, string>[], column = 'Total') =>
  (rows.reduce((all, row) => all + Math.round(Number(row[column]) * 100), 0) / 100).toFixed(2)

/** The words of a PDF, such as an attachment: `textOf(Buffer.from(file.content, 'base64'))`. */
export const textOf = (pdf: Buffer) => execFileSync('pdftotext', ['-layout', '-', '-'], { input: pdf, encoding: 'utf8' })
