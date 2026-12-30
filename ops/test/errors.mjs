// Causes errors on purpose, each with marked test data, and then looks for the marks in every answer and in the log.
// usage: node ops/test/errors.mjs <address of the app> <log file>
import { randomUUID } from 'node:crypto'
import { readFileSync } from 'node:fs'

const [site, logFile] = process.argv.slice(2)
const MARK = /zebedeo|987[ -]?6543|7777666555/i
const NAME = 'Zebedeo Marked'
const EMAIL = 'zebedeo@example.com'
const MOBILE = '0917 987 6543'

const found = []
const numbers = []
/** Sends it, notes whether the answer says anything back, and gives the answer. `expected`: the status, or several. */
async function cause(what, expected, path, { body, type, ...headers } = {}) {
  const more = body ? { origin: site, 'idempotency-key': randomUUID(), ...(type && { 'content-type': type }) } : {}
  const answer = await fetch(site + path, { method: body ? 'POST' : 'GET', headers: { ...more, ...headers }, body, redirect: 'manual' })
  const said = `${[...answer.headers].join('\n')}\n${await answer.text()}`
  if (![expected].flat().includes(answer.status)) found.push(`${what}: ${answer.status}, not ${expected}: ${said.slice(-200)}`)
  if (MARK.test(said)) found.push(`${what}: the answer repeats what was sent: ${said.match(MARK)[0]}`)
  numbers.push(answer.headers.get('x-request-id'))
  return answer
}
const json = (value) => ({ body: typeof value === 'string' ? value : JSON.stringify(value), type: 'application/json' })

// Zebedeo holds a court. The answer to that is his own data and no error, so it is not searched. The log is.
const { now } = await (await fetch(`${site}/api/venue`)).json()
const day = new Date(Date.parse(now) + (8 + 9 * 24) * 3_600_000).toISOString().slice(0, 10)
const { hours } = await (await fetch(`${site}/api/days/${day}`)).json()
const hour = hours.find((h) => h.free_courts.length)
const wish = {
  court_id: hour.free_courts[0], hours: [hour.starts_at], name: NAME, email: EMAIL, mobile: MOBILE, company: null, discount: null,
}
const hold = await fetch(`${site}/api/bookings`, {
  method: 'POST', body: JSON.stringify(wish),
  headers: { 'content-type': 'application/json', origin: site, 'idempotency-key': randomUUID() },
})
if (!hold.ok) throw new Error(`no hold: ${hold.status} ${await hold.text()}`)
const secret = (await hold.json()).link.split('#')[1]
const proof = (reference) => {
  const form = new FormData()
  form.set('method', 'gcash')
  form.set('reference_number', reference)
  form.set('picture', new Blob([`${NAME} is no picture`], { type: 'image/png' }), 'zebedeo.png')
  return { body: form, authorization: `Booking ${secret}` }
}

await cause('broken JSON', 400, '/api/bookings', json(`{"name":"${NAME}","mobile":"${MOBILE}","email":`))
await cause('JSON with the wrong kinds', 400, '/api/bookings', json({ ...wish, court_id: NAME, hours: MOBILE }))
await cause('fields that are refused', 400, '/api/bookings', json({ ...wish, email: 'zebedeo at example', mobile: '987 6543' }))
await cause('a character that no database takes', [400, 500], '/api/bookings', json({ ...wish, name: `${NAME}\0` }))
await cause('a wrong password', 401, '/api/staff/sign-in', json({ email: 'ben@example.com', password: `${NAME} 1234` }))
await cause('an unknown person', 401, '/api/staff/sign-in', json({ email: EMAIL, password: `${NAME} 1234` }))
await cause('an unknown booking link', 404, '/api/booking', { authorization: `Booking ${'zebedeo'.padEnd(43, 'A')}` })
await cause('an unknown staff link', 404, '/api/staff/link', { authorization: `Link ${'zebedeo'.padEnd(43, 'A')}` })
await cause('an unknown session', 401, '/api/staff/me', { cookie: '__Host-session=zebedeo' })
await cause('a picture that is none', 400, '/api/booking/proof', proof('7777666555123'))
await cause('a reference number that is refused', 400, '/api/booking/proof', proof('7777666555 zebedeo!'))
await cause('an address that does not exist', 404, `/api/zebedeo?mobile=${encodeURIComponent(MOBILE)}`)
await cause('a page that does not exist', [200, 404], `/zebedeo/${encodeURIComponent(EMAIL)}`)
await cause('a search by somebody who is not signed in', 401, `/api/staff/bookings?q=${encodeURIComponent(NAME)}`)

// Every one of these requests has to be in the log, or the search below would prove nothing.
let log = ''
for (let i = 0; i < 20; i++) {
  log = readFileSync(logFile, 'utf8')
  if (numbers.every((number) => number && log.includes(number))) break
  await new Promise((resolve) => setTimeout(resolve, 250))
}
for (const number of numbers) if (!number || !log.includes(number)) found.push(`request ${number} is not in the log`)
for (const line of log.split('\n')) if (MARK.test(line)) found.push(`in the log: ${line.slice(0, 300)}`)
console.log(found.length ? found.join('\n') : `${numbers.length} errors, no mark in the answers or in ${log.split('\n').length} log lines`)
process.exitCode = found.length ? 1 : 0
