// Loaded before design-scan.cjs, into the same process: `node --require ./live/design-browser.cjs …`.
// The scanner widens the letters with a <style> of its own to see whether words are cut off. Our content policy refuses
// that, and the scanner would report its own <style> as an error of every page. So the policy is off in its browser. The
// other live tests keep it on and fail when a page breaks it.
const { chromium } = require('playwright')

const launch = chromium.launch.bind(chromium)
chromium.launch = async (options) => {
  const browser = await launch(options)
  const newContext = browser.newContext.bind(browser)
  browser.newContext = (more) => newContext({ ...more, bypassCSP: true })
  return browser
}
