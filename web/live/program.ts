import { execFileSync, spawn } from 'node:child_process'
import { existsSync, openSync, readFileSync, readlinkSync, writeFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'

const app = process.env.PUBLIC_URL ?? 'http://localhost:8080'
// ops/test/stand-ins.mjs, in place of Resend and the watcher
const standIns = process.env.RESEND_URL ?? 'http://localhost:8025'

export type Mail = {
  id: string
  at: string
  to: string[]
  subject: string
  html?: string
  text?: string
  attachments?: { filename: string; content: string }[]
}
export type Signal = { name: string; ok: boolean; at: string }

async function ask(url: string, body?: object) {
  // The program takes changes only from its own pages, and knows them by this address.
  const headers = { 'content-type': 'application/json', origin: app }
  const answer = await fetch(url, body && { method: 'POST', headers, body: JSON.stringify(body) })
  if (!answer.ok) throw new Error(`${url} answered ${answer.status}`)
  return answer
}

/** Sets the program's clock to a moment in Manila, "2027-03-03 19:00". It goes on from there, or stands still. */
export const setClock = (manila: string, runs = true) => moveClock(momentIn(manila), runs)
/** The same with a moment as the program writes it. */
export const moveClock = (at: string, runs = true) => ask(`${app}/test/clock`, { at, runs })
/** What the program's clock says now. */
export const programTime = async (): Promise<string> => (await (await ask(`${app}/api/venue`)).json()).now
export const momentIn = (manila: string) => new Date(`${manila.replace(' ', 'T')}+08:00`).toISOString()

/** The same moment for the browser, so that countdowns on the page agree with the program. Before `goto`. */
export const setPageClock = (page: Page, manila: string) => page.clock.install({ time: new Date(momentIn(manila)) })

/** Emails that left the program, oldest first. The program sends within seconds, so wait: `expect.poll(() => outbox(to))`. */
export const outbox = async (to = ''): Promise<Mail[]> => (await ask(`${standIns}/outbox?to=${encodeURIComponent(to)}`)).json()

/** From now on Resend refuses every email, or takes them again. */
export const switchMail = (on: boolean) => ask(`${standIns}/${on ? 'up' : 'down'}`, {})

/** What the program told the watcher, oldest first. */
export const signals = async (): Promise<Signal[]> => (await ask(`${standIns}/signals`)).json()

/** Forgets emails and signals and takes emails again. The database stays as it is. */
export const forget = () => ask(`${standIns}/reset`, {})

const logs = new URL('../../results/app/', import.meta.url)

/** The program and its settings. The runner is Linux, so /proc knows how it was started. */
function running() {
  const pid = Number(readFileSync(new URL('app.pid', logs), 'utf8'))
  const lines = readFileSync(`/proc/${pid}/environ`, 'utf8').split('\0').filter(Boolean)
  const env = Object.fromEntries(lines.map((line) => [line.slice(0, line.indexOf('=')), line.slice(line.indexOf('=') + 1)]))
  return { pid, program: readlinkSync(`/proc/${pid}/exe`), env }
}

/** Runs another command of the program beside it, at the same time of day, and gives what it prints:
 *  `command('owner', '--name', 'Carla', '--email', 'carla@example.com')`. */
export async function command(...words: string[]) {
  const { program, env } = running()
  return execFileSync(program, words, { env: { ...env, TEST_CLOCK: await programTime() }, encoding: 'utf8' })
}

/** Stops the program the way the host does. Gives what starts it again on the same database, at this moment. */
async function stop() {
  const { pid, program, env } = running()
  process.kill(pid)
  await expect.poll(() => existsSync(`/proc/${pid}`), 'the program stops').toBe(false)
  const start = async (at: string) => {
    const log = openSync(new URL('app.log', logs), 'a')
    const next = spawn(program, ['serve'], { env: { ...env, TEST_CLOCK: at }, detached: true, stdio: ['ignore', log, log] })
    next.unref()
    writeFileSync(new URL('app.pid', logs), String(next.pid))
    await expect.poll(() => fetch(`${app}/healthz`).then((answer) => answer.ok, () => false), 'the program answers again').toBe(true)
  }
  return { program, env, start }
}

/** The program ends and starts again. Its clock goes on. */
export async function restart() {
  const at = await programTime()
  await (await stop()).start(at)
}

const DATABASE = process.env.DATABASE_OWNER_URL ?? 'postgres://postgres:ci-only@localhost:5432/booking'
const psql = (database: string, ...what: string[]) =>
  execFileSync('psql', [database, '-qAt', '-v', 'ON_ERROR_STOP=1', ...what], { cwd: new URL('../../', import.meta.url), encoding: 'utf8' }).trim()

/** Runs SQL as the owner of the tables, for what no page can do, and gives what psql prints: values apart by |. */
export const sql = (text: string) => psql(DATABASE, '-c', text)

/** The program on a new database, at this moment in Manila, with the test venue of venue.sql or with nothing at all as
 *  on the first day. Everything from before is gone, so a test that calls it does so first. */
export async function newSystem(manila: string, { venue = true } = {}) {
  const { program, env, start } = await stop()
  const name = new URL(DATABASE).pathname.slice(1)
  psql(DATABASE.replace(/[^/]+$/, 'postgres'), '-c', `drop database ${name} with (force)`, '-c', `create database ${name}`)
  execFileSync(program, ['migrate'], { env: { ...env, DATABASE_OWNER_URL: DATABASE } })
  if (venue) psql(DATABASE, '-f', 'web/live/venue.sql')
  await forget()
  await start(momentIn(manila))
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

/** The words of a PDF, such as an attachment: `textOf(Buffer.from(file.content, 'base64'))`. */
export const textOf = (pdf: Buffer) => execFileSync('pdftotext', ['-layout', '-', '-'], { input: pdf, encoding: 'utf8' })
