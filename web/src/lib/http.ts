import type { ApiProblem } from './api'
import { setServerTime } from './clock'

/** Every failure of a request. `status` is 0 and `code` is "offline" when no answer came. */
export class ApiError extends Error {
  readonly status: number
  readonly code: string
  readonly fields: Record<string, string>
  readonly data: unknown

  constructor(status: number, problem: ApiProblem) {
    super(problem.message)
    this.name = 'ApiError'
    this.status = status
    this.code = problem.code
    this.fields = problem.fields ?? {}
    this.data = problem.data
  }
}

export type Asking = {
  method?: 'GET' | 'POST' | 'PUT' | 'DELETE'
  /** FormData goes out as it is, everything else as JSON. */
  body?: unknown
  /** "Booking <secret>" or "Link <token>". */
  as?: string
  /** Idempotency-Key; useSend makes it. Without one, a request changes nothing. */
  key?: string
  secondStep?: string
  /** The page asks by itself, nobody pressed anything. */
  background?: boolean
}

const offline = () => new ApiError(0, { code: 'offline', message: 'No connection. Check it and try again.' })
const unreadable = (status: number) =>
  new ApiError(status, { code: 'wrong', message: 'The answer did not arrive in one piece. Try again in a minute.' })

function headersOf({ body, as, key, secondStep, background }: Asking) {
  const headers = new Headers()
  if (body !== undefined && !(body instanceof FormData)) headers.set('Content-Type', 'application/json')
  if (as) headers.set('Authorization', as)
  if (key) headers.set('Idempotency-Key', key)
  if (secondStep) headers.set('Second-Step', secondStep)
  if (background) headers.set('Background', '1')
  return headers
}

function parse<T>(text: string, status: number): T {
  try {
    return JSON.parse(text) as T
  } catch {
    throw unreadable(status)
  }
}

declare global {
  /** What public/first.js asked for before the app was there. */
  var asked: Map<string, Promise<Response>> | undefined
}

/** The early answer to this question. It is used once, then the page asks for itself. */
function early(path: string) {
  const answer = globalThis.asked?.get(path)
  globalThis.asked?.delete(path)
  return answer
}

/** Sends one request and reads the whole answer. Nothing is ever kept in the browser's cache. */
async function ask(path: string, asking: Asking) {
  const { method = 'GET', body, key } = asking
  let answer: Response
  let content: Blob
  try {
    answer =
      (method === 'GET' && (await early(path))) ||
      (await fetch(path, {
        method,
        headers: headersOf(asking),
        body: body === undefined || body instanceof FormData ? body : JSON.stringify(body),
        cache: 'no-store',
        signal: AbortSignal.timeout(key ? 120_000 : 15_000), // what only asks is soon asked again
      }))
    content = await answer.blob()
  } catch {
    throw offline()
  }
  if (answer.ok) return { status: answer.status, content }
  const problem = parse<Partial<ApiProblem> | null>(await content.text(), answer.status)
  if (!problem?.code || !problem.message) throw unreadable(answer.status)
  throw new ApiError(answer.status, problem as ApiProblem)
}

export async function api<T>(path: string, asking: Asking = {}): Promise<T> {
  const { status, content } = await ask(path, asking)
  if (status === 204) return undefined as T
  const body = parse<T & { now?: string }>(await content.text(), status)
  if (typeof body?.now === 'string') setServerTime(body.now)
  return body
}

/** A picture or a PDF that needs the link or the staff's cookie. */
export const file = async (path: string, asking: Asking = {}) => (await ask(path, asking)).content
