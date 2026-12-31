// Only for a try on a runner, not to be merged: which way of starting a container makes the browser drop requests?
import { execFileSync } from 'node:child_process'
import { createServer } from 'node:http'
import { chromium } from '@playwright/test'

const run = (...words) => execFileSync(words[0], words.slice(1), { encoding: 'utf8' }).trim()
const pause = (ms) => new Promise((done) => setTimeout(done, ms))
// always more requests under way than the browser has connections, as when a page loads
createServer((request, answer) => setTimeout(() => answer.setHeader('content-type', 'text/html').end('ok'), request.url === '/' ? 0 : 100)).listen(8099)
const browser = await chromium.launch()
const page = await browser.newPage()
const failed = []
page.on('requestfailed', (request) => failed.push({ at: Date.now(), why: request.failure()?.errorText }))
await page.goto('http://localhost:8099/')
await page.evaluate(() => { for (let i = 0; i < 12; i++) void (async () => { for (;;) await fetch(`/${Math.random()}`).catch(() => {}) })() })

async function watch(name, act) {
  failed.length = 0
  const from = Date.now()
  act()
  const acted = Date.now() - from
  let tentative = []
  while (Date.now() - from < 6000) {
    if (run('ip', '-6', '-o', 'addr', 'show', 'tentative')) tentative.push(Date.now() - from)
    await pause(20)
  }
  console.log(name, JSON.stringify({ returned: acted, tentative: tentative.length ? [tentative[0], tentative.at(-1)] : [], dropped: failed.map(({ at, why }) => `${at - from} ${why}`) }))
}
const service = run('docker', 'ps', '-q', '--filter', 'publish=5432')
for (let i = 0; i < 4; i++) {
  await watch('nothing      ', () => {})
  await watch('own network  ', () => run('docker', 'run', '-d', '--name', 'bridged', '-e', 'POSTGRES_PASSWORD=x', '-p', '5434:5432', 'postgres:18'))
  await watch('  its removal', () => run('docker', 'rm', '-f', 'bridged'))
  await watch('host network ', () => run('docker', 'run', '-d', '--name', 'hosted', '--network', 'host', '-e', 'PGPORT=5434', '-e', 'POSTGRES_PASSWORD=x', 'postgres:18'))
  console.log('  answers:', run('psql', 'postgres://postgres:x@localhost:5434/postgres', '-qAt', '-c', 'show port'))
  await watch('  its removal', () => run('docker', 'rm', '-f', 'hosted'))
  await watch('restart      ', () => run('docker', 'restart', service))
}
await browser.close()
process.exit()
