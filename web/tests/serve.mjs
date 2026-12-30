// Serves dist/ the way the real server does (crates/server/src/pages.rs): compressed, with its content policy and its
// cache times, and index.html for every page. The API is not here; the tests answer it (harness.ts).
// usage: node tests/serve.mjs [port]
import { readdirSync, readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { brotliCompressSync, constants } from 'node:zlib'

const dist = fileURLToPath(new URL('../dist/', import.meta.url))
const types = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css',
  '.woff2': 'font/woff2', '.webp': 'image/webp', '.txt': 'text/plain',
}
// as CONTENT_POLICY in crates/server/src/people/access/outside.rs
const policy =
  "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self' data: blob:; connect-src 'self'; " +
  "manifest-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"

const kept = (name) => {
  if (name === 'index.html') return 'no-cache'
  return name.startsWith('assets/') ? 'public, max-age=31536000, immutable' : 'public, max-age=3600'
}
const readied = (name) => {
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
const files = new Map(
  names.map((one) => {
    const name = join(one.parentPath, one.name).slice(dist.length).replaceAll('\\', '/')
    return [`/${name}`, readied(name)]
  }),
)

createServer((request, response) => {
  const { pathname } = new URL(request.url, 'http://localhost')
  const file = files.get(extname(pathname) ? pathname : '/index.html')
  if (!file) return response.writeHead(404).end()
  return response.writeHead(200, file.headers).end(file.content)
}).listen(Number(process.argv[2] ?? 4173))
