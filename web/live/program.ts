import { execFileSync } from 'node:child_process'
import { createHmac, randomUUID } from 'node:crypto'
import { existsSync, readFileSync, readlinkSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'

const app = process.env.PUBLIC_URL ?? 'http://localhost:8080'
// ops/test/stand-ins.mjs, in place of Resend and the watcher
const standIns = process.env.RESEND_URL ?? 'http://localhost:8025'

export type Mail = {
  id: string
  at: string
  to: string[]
  subject: string
  reply_to?: string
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

/** Emails that left the program, oldest first. The program sends within seconds, so wait: `expect.poll(() => outbox(to))`. */
export const outbox = async (to = ''): Promise<Mail[]> => (await ask(`${standIns}/outbox?to=${encodeURIComponent(to)}`)).json()

/** From now on Resend refuses every email, or takes them again. */
export const switchMail = (on: boolean) => ask(`${standIns}/${on ? 'up' : 'down'}`, {})

/** What Resend tells the program about an email later, with its signature. The key is the one in ops/test/settings.sh. */
export async function report(mail: Mail, type: 'email.delivered' | 'email.bounced') {
  const id = randomUUID()
  const at = String(Math.floor(Date.parse(await programTime()) / 1000))
  const body = JSON.stringify({ type, data: { email_id: mail.id } })
  const signature = createHmac('sha256', Buffer.from('bWFkZS11cC1mb3ItdGVzdHM=', 'base64')).update(`${id}.${at}.${body}`).digest('base64')
  const headers = { 'content-type': 'application/json', 'svix-id': id, 'svix-timestamp': at, 'svix-signature': `v1,${signature}` }
  const answer = await fetch(`${app}/hooks/resend`, { method: 'POST', headers, body })
  if (!answer.ok) throw new Error(`the report was refused: ${answer.status}`)
}

/** What the program told the watcher, oldest first. */
export const signals = async (): Promise<Signal[]> => (await ask(`${standIns}/signals`)).json()

/** Forgets emails and signals and takes emails again. The database stays as it is. */
export const forget = () => ask(`${standIns}/reset`, {})

/** Stops the program the way the host does and starts it again on the same database. Afterwards its clock is the one of
 *  the computer: set it again. Only on Linux, as on the runner. */
export async function restart() {
  const pid = readFileSync(new URL('../../results/app/app.pid', import.meta.url), 'utf8').trim()
  const program = readlinkSync(`/proc/${pid}/exe`)
  process.kill(Number(pid))
  await expect.poll(() => existsSync(`/proc/${pid}`), 'the program stops').toBe(false)
  execFileSync('bash', ['../ops/test/start-app.sh', program], { env: { ...process.env, MIGRATE: 'no' }, stdio: 'ignore' })
}
