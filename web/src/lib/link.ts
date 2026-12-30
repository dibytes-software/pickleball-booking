// The private link is /booking#<code>.<secret>. What stands after the # never leaves the browser in an address; it goes
// to the server in a header. "My booking" finds the way back with it as long as this tab is open.

const KEY = 'booking'

export const keepLink = (secret: string) => {
  try {
    sessionStorage.setItem(KEY, secret)
  } catch {
    // storage is switched off: the link in the address bar and in the email still work
  }
}
export const keptLink = () => {
  try {
    return sessionStorage.getItem(KEY) ?? ''
  } catch {
    return ''
  }
}
export const forgetLink = () => {
  try {
    sessionStorage.removeItem(KEY)
  } catch {
    // nothing was kept
  }
}
/** What stands after the # of a link. */
export const secretOf = (link: string) => link.slice(link.indexOf('#') + 1)
