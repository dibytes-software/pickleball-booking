// A player, a clerk and the owner for the drills, over the app's own addresses. All made up.
// usage: PUBLIC_URL=… node ops/test/people.mjs <what>
//   proof <days ahead>                   Leo books and sends his proof: "<booking code>"
//   sale <days ahead> <clerk's session>  the same, and Ben approves it: "<booking code> <private link part>"
//   set-up <invitation link>             the owner sets password and authenticator app: the key of that app
//   sign-in <key> <minutes ahead>        the owner signs in, with the app's clock set ahead because each code works once
import { createHmac, randomUUID } from 'node:crypto'
import { readFileSync } from 'node:fs'

const site = process.env.PUBLIC_URL
const PASSWORD = 'seven green courts at dusk'
const [what, ...given] = process.argv.slice(2)

async function ask(path, { body, form, ...headers } = {}) {
  const more = body || form ? { origin: site, 'idempotency-key': randomUUID(), ...(body && { 'content-type': 'application/json' }) } : {}
  const answer = await fetch(site + path, { method: body || form ? 'POST' : 'GET', headers: { ...more, ...headers }, body: form ?? (body && JSON.stringify(body)) })
  const text = await answer.text()
  if (!answer.ok) throw new Error(`${path}: ${answer.status} ${text.slice(0, 300)}`)
  return text.startsWith('{') ? JSON.parse(text) : text
}
const now = async () => Date.parse((await ask('/api/venue')).now)

/** What the authenticator app shows for this key at this moment (RFC 6238). */
function code(key, at) {
  const bits = [...key.replace(/[^A-Z2-7]/g, '')].map((c) => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(c).toString(2).padStart(5, '0')).join('')
  const secret = Buffer.from(bits.match(/.{8}/g).map((byte) => parseInt(byte, 2)))
  const step = Buffer.alloc(8)
  step.writeBigUInt64BE(BigInt(Math.floor(at / 30_000)))
  const mac = createHmac('sha1', secret).update(step).digest()
  return String((mac.readUInt32BE(mac.at(-1) & 15) & 0x7fffffff) % 1_000_000).padStart(6, '0')
}

async function proof(ahead) {
  const day = new Date((await now()) + (8 + 24 * Number(ahead)) * 3_600_000).toISOString().slice(0, 10)
  const wish = {
    court_id: 2, hours: [`${day}T19:00:00+08:00`], name: 'Leo Santos', email: `leo${ahead}@example.com`,
    mobile: '0917 556 0099', company: null, discount: null,
  }
  const { link, booking } = await ask('/api/bookings', { body: wish })
  const secret = link.split('#')[1]
  const form = new FormData()
  form.set('method', 'gcash')
  form.set('reference_number', `90011${String(ahead).padStart(8, '0')}`)
  form.set('picture', new Blob([readFileSync('web/public/media/venue-photo.webp')], { type: 'image/webp' }), 'proof.webp')
  await ask('/api/booking/proof', { form, authorization: `Booking ${secret}` })
  return { booking, secret }
}

const DO = {
  proof: async (ahead) => (await proof(ahead)).booking.code,
  async sale(ahead, session) {
    const { booking, secret } = await proof(ahead)
    const cookie = `__Host-session=${session}`
    const { to_check } = await ask('/api/staff/desk', { cookie })
    const line = to_check.find((payment) => payment.code === booking.code)
    const body = { amount_arrived: line.amount_due, reuse_reason: 'Every sale of a drill sends the same picture' }
    await ask(`/api/staff/payments/${line.id}/approve`, { cookie, body })
    return `${booking.code} ${secret}`
  },
  async 'set-up'(link) {
    const authorization = `Link ${link.split('#')[1]}`
    const { authenticator } = await ask('/api/staff/link', { authorization })
    await ask('/api/staff/link', { authorization, body: { password: PASSWORD, code: code(authenticator.key, await now()) } })
    return authenticator.key
  },
  async 'sign-in'(key, ahead) {
    const at = Date.now() + Number(ahead) * 60_000
    await ask('/test/clock', { body: { at: new Date(at).toISOString(), runs: true } })
    const me = await ask('/api/staff/sign-in', { body: { email: 'carla@example.com', password: PASSWORD, code: code(key, at) } })
    return me.name
  },
}
console.log(await DO[what](...given))
