// Stands in for Resend and for the watcher in tests. Nothing leaves the computer it runs on.
// usage: node ops/test/stand-ins.mjs [port, 8025]
//
// Resend    POST /emails               keeps the email and answers {"id"}, as Resend does; 409 for a used key with another email
//           GET  /emails               refused, as for a key with "Sending access"
//           GET  /outbox?to=<address>  the emails so far, oldest first, as they were sent: subject, html, text, attachments
//           POST /down, POST /up       from now on every email is refused with 503, or taken again
// Watcher   any  /watch/<name>[/fail]  keeps the signal
//           GET  /signals              [{"name", "ok", "at"}], oldest first
// Tests     POST /reset                forgets everything
import { randomUUID } from 'node:crypto'
import { createServer } from 'node:http'

let outbox = []
let signals = []
let down = false
// Resend sends once per key for 24 hours; so does this.
let sent = new Map()

const read = async (request) => {
  const parts = []
  for await (const part of request) parts.push(part)
  return Buffer.concat(parts).toString()
}

const take = async (request) => {
  if (down) return [503, { name: 'service_unavailable', message: 'Switched off by the test' }]
  if (!/^Bearer .+/.test(request.headers.authorization ?? '')) return [401, { name: 'missing_api_key', message: 'No key' }]
  const text = await read(request)
  const mail = JSON.parse(text)
  if (!mail.from || !mail.to || !mail.subject || !(mail.html || mail.text)) {
    return [422, { name: 'validation_error', message: 'from, to, subject and html or text are needed' }]
  }
  const key = request.headers['idempotency-key']
  const first = sent.get(key)
  if (first && first.text !== text) return [409, { name: 'invalid_idempotent_request', message: 'This key came with another email' }]
  if (first) return [200, { id: first.id }]
  const id = randomUUID()
  if (key) sent.set(key, { id, text })
  outbox = [...outbox, { ...mail, id, at: new Date().toISOString(), to: [mail.to].flat() }]
  return [200, { id }]
}

const answer = async (request) => {
  const url = new URL(request.url, 'http://stand-ins')
  const signal = url.pathname.match(/^\/watch\/([\w-]+)(\/fail)?$/)
  if (signal) {
    signals = [...signals, { name: signal[1], ok: !signal[2], at: new Date().toISOString() }]
    return [200, 'OK']
  }
  const to = url.searchParams.get('to')
  switch (`${request.method} ${url.pathname}`) {
    case 'POST /emails': return take(request)
    case 'GET /emails': return [401, { name: 'restricted_api_key', message: 'This API key is restricted to only send emails' }]
    case 'GET /outbox': return [200, outbox.filter((mail) => !to || mail.to.includes(to))]
    case 'GET /signals': return [200, signals]
    case 'POST /down': down = true; return [200, 'OK']
    case 'POST /up': down = false; return [200, 'OK']
    case 'POST /reset': outbox = []; signals = []; sent = new Map(); down = false; return [200, 'OK']
    default: return [404, 'Not a stand-in']
  }
}

const port = Number(process.argv[2] ?? 8025)
createServer(async (request, response) => {
  const [status, body] = await answer(request).catch((error) => [400, { message: error.message }])
  response.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(body))
}).listen(port, () => console.log(`stand-ins listen on ${port}`))
