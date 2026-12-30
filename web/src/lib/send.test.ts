import { afterEach, expect, test, vi } from 'vitest'
import { api, ApiError } from './http'
import { formKeys } from './send'

afterEach(() => vi.unstubAllGlobals())

const hold = (email: string) => ({ path: '/api/bookings', body: { email } })
const proof = (name: string) => {
  const body = new FormData()
  body.set('picture', new File(['x'], name, { lastModified: 1 }))
  return { path: '/api/booking/proof', body }
}

test('[FR-5] [FR-10] the same form keeps its key, a changed or refused one gets a new key', () => {
  const keys = formKeys()
  const first = keys.keyFor(hold('ana@example.com'))
  expect(keys.keyFor(hold('ana@example.com'))).toBe(first)
  const changed = keys.keyFor(hold('ben@example.com'))
  expect(changed).not.toBe(first)
  keys.refused()
  expect(keys.keyFor(hold('ben@example.com'))).not.toBe(changed)
  const picture = keys.keyFor(proof('a.png'))
  expect(keys.keyFor(proof('a.png'))).toBe(picture)
  expect(keys.keyFor(proof('b.png'))).not.toBe(picture)
})

test('a problem from the server becomes an ApiError with its fields', async () => {
  const problem = { code: 'check_fields', message: 'Check the marked fields.', fields: { email: 'Add the rest.' } }
  vi.stubGlobal('fetch', async () => new Response(JSON.stringify(problem), { status: 400 }))
  const error = await api('/api/bookings').catch((reason: unknown) => reason)
  expect(error).toBeInstanceOf(ApiError)
  expect(error).toMatchObject({ status: 400, ...problem })
})

test('an answer that first.js asked for is used once, then the page asks for itself', async () => {
  vi.stubGlobal('asked', new Map([['/api/venue', Promise.resolve(Response.json({ trade_name: 'early' }))]]))
  vi.stubGlobal('fetch', async () => Response.json({ trade_name: 'asked again' }))
  expect(await api('/api/venue')).toEqual({ trade_name: 'early' })
  expect(await api('/api/venue')).toEqual({ trade_name: 'asked again' })
  vi.stubGlobal('asked', new Map([['/api/venue', Promise.reject(new TypeError('failed'))]]))
  await expect(api('/api/venue')).rejects.toMatchObject({ status: 0, code: 'offline' })
})

test('no answer, and an answer that is not ours, are told in words', async () => {
  vi.stubGlobal('fetch', async () => {
    throw new TypeError('failed')
  })
  await expect(api('/api/venue')).rejects.toMatchObject({ status: 0, code: 'offline' })
  vi.stubGlobal('fetch', async () => new Response('<html>', { status: 502 }))
  await expect(api('/api/venue')).rejects.toMatchObject({ status: 502, code: 'wrong' })
})

test('[NFR-16] nothing is kept in the cache, and the link goes in a header', async () => {
  const fetched = vi.fn(async (_path: string, _init: RequestInit) => new Response('{}'))
  vi.stubGlobal('fetch', fetched)
  await api('/api/booking', { as: 'Booking KT742Q.secret' })
  const [path, init] = fetched.mock.calls[0]
  expect(path).toBe('/api/booking')
  expect(init.cache).toBe('no-store')
  expect(new Headers(init.headers).get('Authorization')).toBe('Booking KT742Q.secret')
})
