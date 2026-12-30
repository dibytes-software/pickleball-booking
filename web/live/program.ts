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
export async function setClock(manila: string, runs = true) {
  await ask(`${app}/test/clock`, { at: momentIn(manila), runs })
}
/** What the program's clock says now. */
export const programTime = async (): Promise<string> => (await (await ask(`${app}/api/venue`)).json()).now
export const momentIn = (manila: string) => new Date(`${manila.replace(' ', 'T')}+08:00`).toISOString()

/** The same moment for the browser, so that countdowns on the page agree with the program. Before `goto`. */
export const setPageClock = (page: Page, manila: string) => page.clock.install({ time: new Date(momentIn(manila)) })

/** Runs SQL as the owner of the tables, for what no page can set up: another age, thousands of rows. Gives what psql prints. */
export const sql = (text: string) =>
  execFileSync('psql', [process.env.DATABASE_URL ?? 'postgres://postgres:ci-only@localhost:5432/booking', '-qAt', '-v', 'ON_ERROR_STOP=1', '-c', text], { encoding: 'utf8' }).trim()

/** Both BIR numbers are in since this moment in Manila, or not yet: null. A sale before it gets a payment receipt. */
export const invoicesSince = (manila: string | null) =>
  sql(`update venue set ${
    manila
      ? `certificate_number = 'AC-039-052027-000123', certificate_date = '2027-04-15', permit_number = 'PTI-039-2027-0456', permit_date = '2027-04-20', invoices_since = '${momentIn(manila)}'`
      : 'certificate_number = null, certificate_date = null, permit_number = null, permit_date = null, invoices_since = null'
  }`)

/** Emails that left the program, oldest first. The program sends within seconds, so wait: `expect.poll(() => outbox(to))`. */
export const outbox = async (to = ''): Promise<Mail[]> => (await ask(`${standIns}/outbox?to=${encodeURIComponent(to)}`)).json()

/** From now on Resend refuses every email, or takes them again. */
export const switchMail = (on: boolean) => ask(`${standIns}/${on ? 'up' : 'down'}`, {})

/** What the program told the watcher, oldest first. */
export const signals = async (): Promise<Signal[]> => (await ask(`${standIns}/signals`)).json()

/** Forgets emails and signals and takes emails again. The database stays as it is. */
export const forget = () => ask(`${standIns}/reset`, {})

/** Stops the program the way the host does and starts it again on the same database. The runner is Linux, so /proc knows
 *  how it was started. Afterwards its clock is the one of the computer: set it again. */
export async function restart() {
  const logs = new URL('../../results/app/', import.meta.url)
  const pid = Number(readFileSync(new URL('app.pid', logs), 'utf8'))
  const program = readlinkSync(`/proc/${pid}/exe`)
  const lines = readFileSync(`/proc/${pid}/environ`, 'utf8').split('\0').filter(Boolean)
  const env = Object.fromEntries(lines.map((line) => [line.slice(0, line.indexOf('=')), line.slice(line.indexOf('=') + 1)]))
  process.kill(pid)
  await expect.poll(() => existsSync(`/proc/${pid}`), 'the program stops').toBe(false)
  const log = openSync(new URL('app.log', logs), 'a')
  const next = spawn(program, ['serve'], { env, detached: true, stdio: ['ignore', log, log] })
  next.unref()
  writeFileSync(new URL('app.pid', logs), String(next.pid))
  await expect.poll(() => fetch(`${app}/healthz`).then((answer) => answer.ok, () => false), 'the program answers again').toBe(true)
}
