import type { QueryClient } from '@tanstack/react-query'
import type { Desk, Me } from '@/lib/api'
import { serverNow, setServerTime } from '@/lib/clock'
import { meQuery } from '@/lib/queries'
import { deskQuery } from './desk/queries'

// A reload of the desk without a connection still shows the last list and tonight's courts (FR-30). Two things are
// kept for that. The last answer stays in this tab's sessionStorage; no screenshot is in it. The app's own files stay
// in the cache "shell", for public/sw.js. Both go when the person signs out or the server no longer knows them.
const LAST = 'last-desk'
const SHELL = 'shell'
const TEXTURES = ['felt', 'green', 'navy', 'gold', 'cream'].map((name) => `${location.origin}/media/${name}.webp`)

type Last = { me: Me; desk: Desk; at: number }

/** After every answer of the desk. */
export function keepLast(last: Last) {
  sessionStorage.setItem(LAST, JSON.stringify(last))
  keepShell()
}

/** The page opened without a connection: the last answer comes back with its old time, so the page says how old it is. */
export function restoreLast(client: QueryClient) {
  const last = JSON.parse(sessionStorage.getItem(LAST) ?? 'null') as Last | null
  if (!last) return
  setServerTime(last.desk.now, last.at)
  if (Date.parse(last.me.signed_in_until) < serverNow()) return forget(client)
  client.setQueryData(meQuery.queryKey, last.me, { updatedAt: last.at })
  client.setQueryData(deskQuery().queryKey, last.desk, { updatedAt: last.at })
}

/** Nothing that this person has seen stays, neither in memory nor on the device. */
export function forget(client: QueryClient) {
  client.clear()
  sessionStorage.removeItem(LAST)
  stop()
  if ('caches' in window) void caches.delete(SHELL)
}

let watch: PerformanceObserver | undefined
const stored = new Set<string>()
const stop = () => {
  watch?.disconnect()
  watch = undefined
  stored.clear()
}

/** Stores the page and every file it has loaded so far or loads later, such as letters. The textures go by name: the
 *  browser does not always report them, and then the desk had no ground after a reload without a connection. */
function keepShell() {
  if (watch || !('serviceWorker' in navigator)) return
  watch = new PerformanceObserver((list) => {
    const files = new Set([...TEXTURES, ...list.getEntries().map(({ name }) => name)]) // the cache refuses a list with doubles
    const fresh = [...files].filter((name) => /^\/(assets|media)\//.test(new URL(name).pathname) && !stored.has(name))
    for (const name of fresh) stored.add(name)
    // when the connection goes meanwhile, the next answer of the desk starts this again
    if (fresh.length > 0) store(fresh).catch(stop)
  })
  watch.observe({ type: 'resource', buffered: true })
}

async function store(files: string[]) {
  await navigator.serviceWorker.register('/sw.js', { scope: '/staff' })
  await navigator.serviceWorker.ready
  const shell = await caches.open(SHELL)
  await shell.addAll(files)
  // A page of a newer version would look for files that are not here. The next reload brings that version.
  const page = await fetch('/staff')
  const running = document.querySelector('script[type="module"]')?.getAttribute('src')
  if (running && (await page.clone().text()).includes(running)) await shell.put('/staff', page)
  if (!watch) await caches.delete(SHELL) // somebody signed out while this was running
}
