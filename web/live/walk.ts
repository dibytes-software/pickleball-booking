import { mkdirSync, writeFileSync } from 'node:fs'
import { test, type Locator, type Page } from '@playwright/test'

// What the walks of the design review share. Not tests, and never merged.

export const OUT = 'design-scan/walk'
mkdirSync(OUT, { recursive: true })
const said: Record<string, unknown> = {}
export const note = (name: string, what: unknown) => {
  said[name] = what
  writeFileSync(`${OUT}/notes-${test.info().title.replace(/\W+/g, '-')}.json`, JSON.stringify(said, null, 1))
}
export const calm = async (page: Page) => {
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(700)
}
/** Times, phone numbers and amounts that go over a line end, and pages wider than the screen. */
const broken = (page: Page) =>
  page.evaluate(() => {
    const found: string[] = []
    const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
    while (texts.nextNode()) {
      const text = texts.currentNode as Text
      if (text.parentElement?.closest('.sr-only, .on-paper, option') || !text.parentElement?.checkVisibility()) continue
      for (const hit of text.data.matchAll(/\d{1,2}(:\d\d)?\s(to\s\d{1,2}(:\d\d)?\s)?(AM|PM)|0\d{3}\s\d{3}\s\d{4}|₱[\d,.]+/g)) {
        const range = document.createRange()
        range.setStart(text, hit.index)
        range.setEnd(text, hit.index + hit[0].length)
        const lines = new Set([...range.getClientRects()].map(({ top }) => Math.round(top)))
        if (lines.size > 1) found.push(`${hit[0]} | ${text.data.trim().slice(0, 80)}`)
      }
    }
    const wide = document.documentElement.scrollWidth - innerWidth
    return { ...(found.length > 0 && { broken: found }), ...(wide > 0 && { wide }) }
  })
/** What fits on the screen, as the person sees it. */
export const see = async (page: Page, name: string, fullPage = false) => {
  await calm(page)
  const layout = await broken(page)
  if (Object.keys(layout).length > 0) note(`LAYOUT ${name}`, layout)
  await page.screenshot({ path: `${OUT}/${name}.png`, fullPage })
}
export const whole = (page: Page, name: string) => see(page, name, true)
/** Tries a step; what fails is written down and the walk goes on. */
export const step = async (name: string, act: () => Promise<unknown>) => {
  try {
    await act()
  } catch (error) {
    note(`FAILED ${name}`, String(error).slice(0, 900))
  }
}
export const box = async (what: Locator) => {
  const at = await what.first().boundingBox({ timeout: 1000 }).catch(() => null) // null: it is not there
  return at && { top: Math.round(at.y), bottom: Math.round(at.y + at.height), left: Math.round(at.x), right: Math.round(at.x + at.width) }
}
export const size = (page: Page) => page.evaluate(() => ({ wide: document.documentElement.scrollWidth, high: document.documentElement.scrollHeight }))
/** The errors that stand under fields now. */
export const wrong = (page: Page) => page.locator('.wrong').allInnerTexts()
export const focused = (page: Page) =>
  page.evaluate(() => {
    const el = document.activeElement as HTMLInputElement | null
    return `${el?.tagName} ${el?.getAttribute('aria-label') ?? el?.labels?.[0]?.textContent ?? el?.textContent ?? ''}`.slice(0, 90)
  })
export const PHONE = { viewport: { width: 360, height: 640 }, isMobile: true, hasTouch: true }

async function stops(page: Page, most = 60) {
  const seen: string[] = []
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  for (let press = 0; press < most; press++) {
    await page.keyboard.press('Tab')
    const one = await page.evaluate(() => {
      const el = document.activeElement as HTMLInputElement | null
      if (!el || el === document.body) return ''
      const name = el.getAttribute('aria-label') ?? el.labels?.[0]?.textContent ?? el.textContent ?? ''
      const { left, top } = el.getBoundingClientRect()
      return `${el.tagName.toLowerCase()} "${name.trim().replace(/\s+/g, ' ').slice(0, 60)}" ${getComputedStyle(el).outlineStyle} at ${Math.round(left)},${Math.round(top + scrollY)}`
    })
    if (!one) break
    seen.push(one)
  }
  return seen
}
export const listen = async (page: Page, name: string) => {
  await calm(page)
  writeFileSync(`${OUT}/reader-${name}.txt`, `${await page.locator('body').ariaSnapshot()}\n\nTAB\n${(await stops(page)).join('\n')}`)
}
/** Forced colours. A full-page picture changes the window and loses them, so the window is as tall as the page. */
export const forced = async (page: Page, name: string, width: number) => {
  await page.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' })
  await calm(page)
  await page.setViewportSize({ width, height: (await size(page)).high })
  await page.emulateMedia({ forcedColors: null })
  await page.emulateMedia({ forcedColors: 'active' })
  await see(page, `f-${name}`)
}
