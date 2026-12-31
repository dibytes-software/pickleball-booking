import type { Moment } from './api'
import { serverNow } from './clock'

// The private link is /booking#<code>.<secret>. What stands after the # never leaves the browser in an address; it goes
// to the server in a header. "My booking" finds the way back with it as long as this tab is open. The first email with
// the link goes out when the proof has arrived. Until then, and no longer than the hold runs, a new tab finds it too: in
// localStorage, as "<end of the hold> <link>".

const KEY = 'booking'

/** Storage may be switched off: the link in the address bar and in the email still work. */
const quietly = <T>(what: () => T) => {
  try {
    return what()
  } catch {
    return undefined
  }
}

/** `until` is the end of a hold that still waits for its proof, otherwise null. */
export const keepLink = (secret: string, until: Moment | null) =>
  quietly(() => {
    sessionStorage.setItem(KEY, secret)
    if (until) localStorage.setItem(KEY, `${until} ${secret}`)
    else forgetHeld(secret)
  })

/** The link of a hold that still runs. One that has run out leaves the device here. */
export const heldLink = () =>
  quietly(() => {
    const [until, secret] = (localStorage.getItem(KEY) ?? '').split(' ')
    if (Date.parse(until) > serverNow()) return secret
    localStorage.removeItem(KEY)
    return undefined
  })

export const keptLink = () => quietly(() => sessionStorage.getItem(KEY)) ?? heldLink() ?? ''

export const forgetLink = (secret: string) =>
  quietly(() => {
    sessionStorage.removeItem(KEY)
    forgetHeld(secret)
  })

/** Only this one: another tab may hold another court. */
const forgetHeld = (secret: string) => {
  if (localStorage.getItem(KEY)?.endsWith(` ${secret}`)) localStorage.removeItem(KEY)
}

/** What stands after the # of a link. */
export const secretOf = (link: string) => link.slice(link.indexOf('#') + 1)
