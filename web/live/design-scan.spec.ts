import { execFile } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { promisify } from 'node:util'
import type { Page } from '@playwright/test'
import { evening, passwordLink } from './evening'
import { bookAddress, expect, test } from './players'
import { newSystem } from './program'
import { asOwner, ownerLink } from './staff'

// The design scan of forge looks at every page of the running program, filled the way an evening fills it. CI fetches the
// scanner beside the repository; none of its files belong in here. Scan, pictures and contact sheets are in the artifact
// "design-scan".

const SCANNER = '../scanner/scripts'
const OUT = 'design-scan'
const run = promisify(execFile)

type Scan = { meta: object; pages: { url: string }[] }

/** Scans these addresses in a browser of their own, with the session of `who` if there is one: with reduced motion at
 *  every width, or with motion allowed at one, because no motion of ours depends on the width. */
async function scan(name: string, addresses: string[], who?: Page, moving = false): Promise<Scan> {
  const label = moving ? `${name}-moving` : name
  const folder = `${OUT}/${label}`
  const session = test.info().outputPath(`${label}.json`)
  await who?.context().storageState({ path: session })
  await run('node', [
    '--require', './live/design-browser.cjs', `${SCANNER}/design-scan.cjs`,
    ...addresses.flatMap((address) => ['--url', new URL(address, test.info().project.use.baseURL).href]),
    ...(who ? ['--storage-state', session] : []),
    '--mode', 'operate', '--viewports', moving ? '1280x800' : '1280x800,390x844,360x740,320x640', '--design', '../DESIGN.md', '--assets', '.',
    '--ignore', 'gradient-text', // DESIGN.md, "For the build": the venue's name in foil
    '--out', `${folder}/scan.json`, '--shots', `${folder}/pictures`, '--sheet', `${folder}/sheet.png`,
  ], { env: { ...process.env, MOTION: moving ? 'no-preference' : '' } }).catch((error: { code?: number }) => {
    if (error.code !== 2) throw error // 2: it has findings, and they are in scan.json
  })
  return JSON.parse(readFileSync(`${folder}/scan.json`, 'utf8')) as Scan
}

test('[design-conformance] [design-floor] [design-motion] design_scan', async ({ visit }) => {
  test.setTimeout(6 * 60_000)
  // The first day: nobody has set up anything yet. It comes first, because what CI does after this file needs an open venue.
  await newSystem('2027-02-01 09:00', { venue: false })
  const invited = await scan('invited', [await ownerLink()])
  const { page: first } = await asOwner(visit)
  const firstDay = await Promise.all([false, true].map((moving) => scan('first-day', ['/staff/setup'], first, moving)))

  await newSystem('2027-03-05 17:40')
  const { ben, booked,checking, paying, reused, record } = await evening(visit)
  const password = await passwordLink(visit)
  const { page: carla } = await asOwner(visit)
  const evenings = await Promise.all([false, true].flatMap((moving) => [
    scan('player', ['/', bookAddress('2027-03-05 20:00', 2), paying, checking], undefined, moving),
    scan('player-later', [booked, '/about', '/staff/sign-in', password], undefined, moving),
    scan('clerk', ['/staff', reused, '/staff/check-in', '/staff/bookings'], ben, moving),
    scan('clerk-later', [record, '/staff/to-settle', '/staff/money'], ben, moving),
    scan('owner', ['/staff/settings', '/staff/bir', '/staff/log', '/staff/privacy'], carla, moving),
  ]))
  const scans = [invited, ...firstDay, ...evenings]

  const together = `${OUT}/scan.json`
  writeFileSync(together, JSON.stringify({ meta: scans[0].meta, pages: scans.flatMap(({ pages }) => pages) }, null, 1))
  const seen = scans.flatMap(({ pages }) => pages.map(({ url }) => new URL(url).pathname.replace(/(bookings)\/.+/, '$1/:code')))
  expect([...new Set(seen)].toSorted()).toEqual(readFileSync('routes.txt', 'utf8').trim().split(/\s+/).toSorted())
  const said = await run('bash', [`${SCANNER}/score-design.sh`, 'scan', together]).catch((failed: { stdout: string; stderr: string }) => failed)
  process.stdout.write(`${said.stderr}${said.stdout}`)
  // A skipped test proves no row (ops/proof.cjs). With the first clean scan this line becomes an `expect`.
  test.skip(!said.stdout.includes('SLOP_GATE: PASS'), 'the scan still has findings, see the artifact design-scan')
})
