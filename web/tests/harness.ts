import { readFileSync, writeFileSync } from 'node:fs'
import { test as base, type Page, type Request, type Route } from '@playwright/test'
import type { ApiProblem } from '../src/lib/api'
import { NOW } from './fixtures'

/** What the server says to one address: a value (200), or a function that looks at the request. A text is a file. */
type Answer = object | ((request: Request) => unknown)

const QR = readFileSync(new URL('./qr.svg', import.meta.url))

/** Return these from an answer. */
export const refuse = (status: number, body: ApiProblem) => ({ [STATUS]: status, body })
/** 204, for what has nothing to say but that it is done. */
export const nothing = () => ({ [STATUS]: 204, body: undefined })
export const noConnection = () => ({ [STATUS]: 0, body: null })
export const never = () => new Promise<never>(() => {})
const STATUS = Symbol('status')

/** A folder for which of our lines the browser ran, for coverage.ts. Only .github/workflows/coverage.yml names one. */
const { COVERAGE } = process.env

export class Api {
  /** Every request the page made: "POST /api/bookings". */
  readonly calls: { name: string; request: Request }[] = []
  readonly unanswered: string[] = []
  private readonly answers = new Map<string, Answer>()

  /** `api.on('GET /api/venue', venue())`. A later answer to the same address replaces the first. */
  on(name: string, answer: Answer) {
    this.answers.set(name, answer)
    return this
  }

  /** The connection is gone for every address. */
  cut() {
    for (const name of this.answers.keys()) this.answers.set(name, noConnection)
  }

  called = (name: string) => this.calls.filter((call) => call.name === name).map((call) => call.request)

  readonly handle = async (route: Route) => {
    const request = route.request()
    const name = `${request.method()} ${new URL(request.url()).pathname}`
    this.calls.push({ name, request })
    const answer = this.answers.get(name)
    if (/\/(pictures\/[^/]+|qr\.png|picture)$/.test(name) && !answer) return route.fulfill({ body: QR, contentType: 'image/svg+xml' })
    if (!answer) {
      this.unanswered.push(name)
      return route.fulfill({ status: 500, json: { code: 'wrong', message: `No answer in this test for ${name}` } })
    }
    const said = (await (typeof answer === 'function' ? answer(request) : answer)) as { [STATUS]?: number; body?: unknown }
    if (typeof said === 'string') return route.fulfill({ body: said, contentType: 'text/csv; charset=utf-8' })
    if (said[STATUS] === 0) return route.abort('connectionfailed')
    if (said[STATUS]) return route.fulfill({ status: said[STATUS], json: said.body })
    return route.fulfill({ json: said })
  }
}

/** Gives each test an `api` to fill, sets the page's clock to NOW (it runs on) and fails when the page logs an error,
 *  breaks the content policy or asks for an address without an answer. */
export const test = base.extend<{ api: Api; calm: void }>({
  api: async ({ page }, use) => {
    const api = new Api()
    await page.route('**/api/**', api.handle)
    await page.clock.install({ time: new Date(NOW) })
    await use(api)
    if (api.unanswered.length > 0) throw new Error(`No answer for: ${[...new Set(api.unanswered)].join(', ')}`)
  },
  calm: [
    async ({ page }, use, { testId }) => {
      const errors: string[] = []
      page.on('pageerror', (error) => errors.push(String(error)))
      page.on('console', (line) => {
        // the browser itself reports every answer that is not 2xx; those are part of the tests
        if (line.type() === 'error' && !line.text().startsWith('Failed to load resource')) errors.push(line.text())
      })
      if (COVERAGE) await page.coverage.startJSCoverage({ resetOnNavigation: false })
      await use()
      if (COVERAGE && !page.isClosed()) {
        const ran = (await page.coverage.stopJSCoverage()).map(({ url, functions }) => ({ url: new URL(url).pathname, functions }))
        writeFileSync(`${COVERAGE}/${testId}.json`, JSON.stringify(ran))
      }
      if (errors.length > 0) throw new Error(`The page logged errors:\n${errors.join('\n')}`)
    },
    { auto: true },
  ],
})
export { expect } from '@playwright/test'

/** The page stands still: letters, pictures and textures are there. (A page that still loads has no textures of its own.) */
export const settled = (page: Page) =>
  page.evaluate(async () => {
    document.documentElement.classList.add('textures')
    const grains = ['felt', 'green', 'navy', 'gold', 'cream'].map((name) => Object.assign(new Image(), { src: `/media/${name}.webp` }))
    await Promise.allSettled([...document.images, ...grains].map((image) => image.decode()))
    await document.fonts.ready
  })
