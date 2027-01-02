import { mkdirSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { AxeBuilder } from '@axe-core/playwright'
import type { Page } from '@playwright/test'
import { expect, settled, test, type Api } from './harness'

// Every page and every state is opened on purpose, at three widths, looked at by these rules and photographed.
// The pictures are in the run's artifact "screens".

const design = readFileSync(new URL('../../DESIGN.md', import.meta.url), 'utf8')
const [, front] = design.split(/^---$/m)
const COLORS = [...front.matchAll(/^ {2}[a-z-]+: '(#[0-9a-f]{6})'$/gm)].map(([, hex]) => hex)
const AVOID = [...front.matchAll(/^ {2}[A-Z][\w -]+: \[(.+)\]$/gm)].flatMap(([, words]) => words.split(', '))
if (COLORS.length < 20 || AVOID.length < 10) throw new Error('DESIGN.md no longer reads as this test expects')

/** Runs inside the page and returns one sentence for each thing that is not Baize. */
function faults({ colors, avoid, touch }: { colors: string[]; avoid: string[]; touch: boolean }) {
  const found = new Set<string>()
  const root = document.querySelector('dialog:modal') ?? document.body
  const name = (el: Element) => `<${el.tagName.toLowerCase()} class="${el.getAttribute('class') ?? ''}"> "${(el.textContent ?? '').trim().slice(0, 30)}"`
  const say = (what: string, el?: Element) => found.add(el ? `${what}: ${name(el)}` : what)
  const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!
  const rgba = (css: string) => {
    canvas.clearRect(0, 0, 1, 1)
    canvas.fillStyle = css
    canvas.fillRect(0, 0, 1, 1)
    return [...canvas.getImageData(0, 0, 1, 1).data]
  }
  const palette = colors.map(rgba)
  const isToken = (color: number[]) => palette.some((token) => token.every((part, index) => Math.abs(part - color[index]) <= 3))
  const golds = ['#c59940', '#a47822', '#e5ba5f', '#b68a33'].map(rgba)
  const isGold = (color: number[]) => golds.some((gold) => gold.every((part, index) => Math.abs(part - color[index]) <= 3))
  const shown = (el: Element) => el.checkVisibility({ visibilityProperty: true }) && el.getBoundingClientRect().width > 1
  const all = [...root.querySelectorAll('*')].filter(shown)

  if (document.documentElement.scrollWidth > innerWidth) say(`the page is ${document.documentElement.scrollWidth}px wide in ${innerWidth}px`)
  const headings = [...document.querySelectorAll('h1')].filter((el) => el.checkVisibility()) // also one that only a screen reader finds
  if (headings.length !== 1) say(`${headings.length} h1 on the page`)
  if ([...root.querySelectorAll('[data-primary]')].filter(shown).length > 1) say('more than one main button')
  const foil = [...document.querySelectorAll('.bz-foil')].filter(shown)
  if (foil.length > 1) say('foil more than once')
  for (const card of [...root.querySelectorAll('.bz-card:not(.sheet)')].filter(shown)) {
    const { paddingLeft, paddingRight } = getComputedStyle(card)
    const room = card.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight)
    for (const part of card.children) {
      const width = (part as HTMLElement).offsetWidth
      if (width > room + 1) say(`${Math.round(width - room)}px wider than its card`, part)
    }
  }
  for (const el of foil) if (parseFloat(getComputedStyle(el).fontSize) < 24) say('foil smaller than 24px', el)

  const sizes = new Set(['14px', '15px', '16px', '24px', '30px', '36px', '44px', '56px'])
  const spaces = [0, 4, 8, 14, 22, 40, 64]
  const pesoFaces = new Set([...document.fonts].filter((face) => face.status === 'loaded' && face.unicodeRange === 'U+20B1').map((face) => face.family.replaceAll('"', '')))
  // these carry measures of Baize's own, which baize.test.ts compares word for word
  const ownMeasures = '.bz-letter, .bz-ledger, .bz-ledger *, .bz-envelope, .bz-field :is(input, select, textarea), .sr-only, option'
  for (const el of all) {
    const style = getComputedStyle(el)
    const back = rgba(style.backgroundColor)
    if (back[3] === 255 && !isToken(back)) say(`background ${style.backgroundColor} is not a token`, el)
    for (const part of [undefined, '::before', '::after']) {
      const { transitionProperty, transitionDuration, animationName } = getComputedStyle(el, part)
      const lasts = transitionDuration.split(', ').filter((time) => time !== '0s')
      if (lasts.length > 0 && (transitionProperty !== 'transform' || lasts.some((time) => time !== '0.08s'))) say(`${transitionProperty} moves for ${transitionDuration}, not only the press`, el)
      if (animationName !== 'none') say(`the animation ${animationName}`, el)
    }
    const corner = parseFloat(style.borderTopLeftRadius)
    if (![0, 3, 10].includes(corner) && !el.matches('.bz-check input')) say(`corner of ${corner}px`, el)
    if (!el.matches(ownMeasures)) {
      for (const key of ['paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft', 'marginTop', 'marginBottom', 'rowGap', 'columnGap'] as const) {
        const size = Math.abs(parseFloat(style[key]) || 0)
        if (!spaces.some((space) => Math.abs(space - size) < 0.6)) say(`${key} of ${style[key]}`, el)
      }
    }
    const words = [...el.childNodes].filter((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim())
    if (words.length === 0) continue
    if (!/^"?(Newsreader|Montserrat)/.test(style.fontFamily)) say(`typeface ${style.fontFamily}`, el)
    if (!sizes.has(style.fontSize)) say(`letters of ${style.fontSize}`, el)
    const [face] = style.fontFamily.replaceAll('"', '').split(',')
    if (words.some((node) => node.textContent!.includes('₱')) && !pesoFaces.has(face)) say(`the peso sign does not come from our file of ${face}`, el)
    const ink = rgba(style.color)
    if (!el.matches('.bz-foil')) {
      if (isGold(ink)) say('words in gold', el)
      if (ink[3] === 255 && !isToken(ink)) say(`words in ${style.color}, not a token`, el)
    }
    if (el.matches('option')) continue
    // covered or cut off: what lies at the middle of the words has to be the words
    el.scrollIntoView({ block: 'center' })
    const range = document.createRange()
    for (const node of words) {
      range.selectNodeContents(node)
      for (let line = 0; line < range.getClientRects().length; line++) {
        let box = range.getClientRects()[line]
        if (box.top < 0 || box.bottom > innerHeight) {
          scrollBy(0, box.top - innerHeight / 2) // a text taller than the window
          box = range.getClientRects()[line]
        }
        const top = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)
        if (top && !el.contains(top) && !top.contains(el)) say(`covered by ${name(top)}`, el)
        if (box.left < 0 || (box.right > innerWidth && !el.closest('.sheet, [data-scrolls]'))) say('words reach over the edge', el)
      }
    }
  }

  for (const el of root.querySelectorAll('a, button, input, select, textarea, summary, [tabindex="0"]')) {
    if (!shown(el) || (el.matches('a') && el.closest('p'))) continue
    const box = (el.matches('input[type=checkbox]') ? (el.closest('label') ?? el) : el).getBoundingClientRect()
    if (touch && box.height < 44) say(`${Math.round(box.height)}px high to press`, el)
  }
  for (const link of root.querySelectorAll<HTMLAnchorElement>('nav a')) {
    if (link.pathname + link.search === location.pathname + location.search && [null, 'false'].includes(link.ariaCurrent)) say('leads to this very page, without aria-current', link)
  }
  const text = document.body.innerText.replaceAll('\u00a0', ' ')
  const never = (what: string, pattern: string, flags = 'gi') => {
    for (const [said] of text.matchAll(new RegExp(`.{0,20}(?:${pattern}).{0,15}`, flags))) say(`${what} in "${said}"`)
  }
  for (const word of avoid) never(`"${word}" is not a word of the glossary`, `\\b${word}s?\\b`)
  // "₱1,200.00". Whole pesos only where hours are chosen, before anything is paid (DESIGN.md, Voice & terms).
  never('pesos not like ₱1,200.00', `₱(?!\\d{1,3}(,\\d{3})*${location.pathname === '/' ? '(\\.\\d\\d)?' : '\\.\\d\\d'}(?![\\d,.]*\\d))`)
  never('an amount without the peso sign', '(?<![₱\\d.,])\\d[\\d,]*\\.\\d\\d(?![\\d.])')
  // "Sat 6 Mar, 7 to 8 PM" and "5:12 PM". SC-3 itself writes "used on 3 Dec".
  const short = 'jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec'
  const long = 'january|february|march|april|june|july|august|september|october|november|december'
  never('a date not like Sat 6 Mar', `(?<!\\b(?:sun|mon|tue|wed|thu|fri|sat) |used on |(?:,| and) on )\\b\\d{1,2} (?:${short})\\b|\\b\\d{1,2}(?:st|nd|rd|th)? (?:${long})\\b|\\b(?:${short}|${long}) \\d{1,2}\\b|\\d{4}-\\d\\d-\\d\\d|\\d{1,2}/\\d{1,2}/\\d{2,4}`)
  never('a time not like 5:12 PM', '\\d ?(?:[ap]m\\b|[ap]\\.m\\.)|\\d ?[AP]M ?- ?\\d', 'g')
  if (!document.querySelector('[role=timer]')) never('a time without AM or PM', '\\b\\d{1,2}:\\d\\d\\b(?! [AP]M)')
  for (const [sign] of text.matchAll(/.{0,20}(?:[!–—]|\p{Extended_Pictographic}).{0,10}/gu)) say(`sign that we do not use in "${sign}"`)
  if (/\b(undefined|null|NaN|Invalid Date|\[object)\b/.test(text)) say('a raw value of the program is on the page')
  const moving = document.getAnimations().filter((animation) => animation.playState === 'running')
  if (moving.length > 0) say('something moves by itself')
  scrollTo(0, 0)
  return [...found]
}

export const lookAt = (page: Page) =>
  page.evaluate(faults, { colors: COLORS, avoid: AVOID, touch: (page.viewportSize()?.width ?? 0) <= 1024 })

/** The automatic accessibility check. Any finding fails, not only the serious ones. */
export async function usable(page: Page) {
  const { violations } = await new AxeBuilder({ page }).analyze()
  expect(violations.map((one) => `${one.id} (${one.impact}): ${one.nodes.map((node) => node.target.join(' ')).join(', ')}`)).toEqual([])
}

const WIDTHS = [
  { width: 360, height: 740 },
  { width: 768, height: 1024 },
  { width: 1280, height: 800 },
]
const PICTURES = new URL('../screens/', import.meta.url)

export type State = {
  /** Name of the picture, such as "home-full". */
  name: string
  path: string
  /** Fills in what the server says. */
  prepare: (api: Api) => unknown
  /** What has to be in place before the page opens, such as a camera or a picture. */
  before?: (page: Page) => Promise<unknown>
  /** Presses that lead to the state. */
  open?: (page: Page) => Promise<unknown>
  /** Words that must be on the page, so that no picture shows the wrong state. */
  says: string | RegExp
}

/** One test for each state and width. Put yours in tests/<part>.screens.spec.ts. */
export function screens(states: State[]) {
  for (const state of states) for (const size of WIDTHS) screen(state, size)
}

function screen({ name, path, prepare, before, open, says }: State, size: (typeof WIDTHS)[number]) {
  const picture = `${name}-${size.width}`
  test(`[design-conformance] [design-floor] [design-motion] [NFR-12] [NFR-13] [NFR-15] ${picture}`, async ({ page, api }) => {
    await prepare(api)
    await before?.(page)
    await page.goto(path)
    await open?.(page) // on a phone, whatever width follows
    await expect(page.getByText(says).filter({ visible: true }).first()).toBeVisible()
    await page.setViewportSize(size)
    await settled(page)
    mkdirSync(PICTURES, { recursive: true })
    await page.screenshot({ path: fileURLToPath(new URL(`${picture}.png`, PICTURES)), fullPage: true })
    expect.soft(await lookAt(page)).toEqual([])
    await usable(page)
    // the rules above looked with motion allowed
    await page.emulateMedia({ reducedMotion: 'reduce' })
    expect(await page.evaluate(() => [...document.querySelectorAll('*')].filter((el) => /[1-9]/.test(getComputedStyle(el).transitionDuration)).length)).toBe(0)
  })
}
