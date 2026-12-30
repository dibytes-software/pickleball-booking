// Serves dist/ the way the real server does (crates/server/src/pages.rs): compressed, with its content policy and its
// cache times, and index.html for every page. usage: node tests/serve.ts [port]
import { readdirSync, readFileSync } from 'node:fs'
import { createServer, type IncomingMessage } from 'node:http'
import { extname, join } from 'node:path'
import { text } from 'node:stream/consumers'
import { fileURLToPath } from 'node:url'
import { brotliCompressSync, constants } from 'node:zlib'
import { held, quote, TODAY, tonight, venue } from './fixtures.ts'

const dist = fileURLToPath(new URL('../dist/', import.meta.url))
const types: Record<string, string> = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css',
  '.woff2': 'font/woff2', '.webp': 'image/webp', '.txt': 'text/plain',
}
// as CONTENT_POLICY in crates/server/src/people/access/outside.rs
const policy =
  "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self' data: blob:; connect-src 'self'; " +
  "manifest-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"

const kept = (name: string) => {
  if (name === 'index.html') return 'no-cache'
  return name.startsWith('assets/') ? 'public, max-age=31536000, immutable' : 'public, max-age=3600'
}
const readied = (name: string) => {
  const content = readFileSync(join(dist, name))
  const small = ['.html', '.js', '.css'].includes(extname(name))
  const headers = {
    'Content-Type': types[extname(name)] ?? 'application/octet-stream',
    'Content-Security-Policy': policy,
    'Cache-Control': kept(name),
    ...(small && { 'Content-Encoding': 'br' }),
  }
  // level 4, as tower-http does it
  return { headers, content: small ? brotliCompressSync(content, { params: { [constants.BROTLI_PARAM_QUALITY]: 4 } }) : content }
}

// Everything is ready before the first test asks: compressing stops the server, and four browsers would wait for it.
const names = readdirSync(dist, { recursive: true, withFileTypes: true }).filter((one) => one.isFile())
const files = new Map<string, ReturnType<typeof readied>>(
  names.map((one) => {
    const name = join(one.parentPath, one.name).slice(dist.length).replaceAll('\\', '/')
    return [`/${name}`, readied(name)]
  }),
)

// The tests answer the API themselves (harness.ts), all but the speed test: while a test does that, Playwright switches
// the browser's cache off, and the page would load its photo twice.
const answers: Record<string, (body: string) => object> = {
  'GET /api/venue': () => venue(),
  [`GET /api/days/${TODAY}`]: () => tonight(),
  'GET /api/booking': () => held(),
  'POST /api/quote': (body) => quote(JSON.parse(body)),
}
const answerFor = async (request: IncomingMessage) => answers[`${request.method} ${request.url}`]?.(await text(request))

createServer(async (request, response) => {
  const { pathname } = new URL(request.url ?? '/', 'http://localhost')
  if (pathname.startsWith('/api/')) {
    const answer = await answerFor(request)
    response.writeHead(answer ? 200 : 404, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' }).end(JSON.stringify(answer ?? {}))
    return
  }
  const file = files.get(extname(pathname) ? pathname : '/index.html')
  if (file) response.writeHead(200, file.headers).end(file.content)
  else response.writeHead(404).end()
}).listen(Number(process.argv[2] ?? 4173))
