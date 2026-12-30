// 8 players at once take court hours. At the 100th answer the program and the database are cut off, in the middle of the
// others. Writes the code of every booking that was answered, because all of these must still be there afterwards.
// usage: node ops/test/hard-stop.mjs <address of the app> <its process number> <container of the database> <file for the codes>
import { execFileSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { writeFileSync } from 'node:fs'

const [app, pid, database, file] = process.argv.slice(2)
const day = (n) => new Date(Date.now() + (8 + 24 * n) * 3_600_000).toISOString().slice(0, 10)
const free = []
for (let n = 1; n <= 7; n++) {
  const { hours } = await (await fetch(`${app}/api/days/${day(n)}`)).json()
  for (const hour of hours) for (const court of hour.free_courts) free.push({ court, hour: hour.starts_at })
}
if (free.length < 200) throw new Error(`only ${free.length} free hours`)

const codes = []
let stopped = false
async function player() {
  while (!stopped) {
    const wish = free.shift()
    const n = String(free.length).padStart(4, '0')
    const body = {
      court_id: wish.court, hours: [wish.hour], name: 'Mia Lopez', email: `mia${n}@example.com`, mobile: `0918 555 ${n}`,
      company: null, discount: null,
    }
    const answer = await fetch(`${app}/api/bookings`, {
      method: 'POST',
      // each player on a phone connection of their own, because one connection may hold only 6 unpaid bookings
      headers: { 'content-type': 'application/json', origin: app, 'idempotency-key': randomUUID(), 'x-real-ip': `10.0.${free.length >> 8}.${free.length & 255}` },
      body: JSON.stringify(body),
    }).then(async (r) => [r.status, await r.json()]).catch((error) => [0, error])
    if (answer[0] >= 200 && answer[0] < 300) codes.push(answer[1].booking.code)
    else if (!stopped) throw new Error(`refused: ${answer[0]} ${JSON.stringify(answer[1])}`)
    if (codes.length >= 100 && !stopped) {
      stopped = true
      process.kill(Number(pid), 'SIGKILL')
      execFileSync('docker', ['kill', database], { stdio: 'ignore' })
    }
  }
}
await Promise.all(Array.from({ length: 8 }, player))
writeFileSync(file, codes.join('\n') + '\n')
console.log(`${codes.length} answers, then everything was cut off`)
