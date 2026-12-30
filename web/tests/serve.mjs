// Serves dist/ the way the real server will: small files, the content policy, and index.html for every page.
// The API is not here; the tests answer it (harness.ts). usage: node tests/serve.mjs [port]
import { readFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { extname, join, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'
import { brotliCompressSync } from 'node:zlib'

const dist = fileURLToPath(new URL('../dist/', import.meta.url))
const types = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css',
  '.woff2': 'font/woff2', '.webp': 'image/webp', '.txt': 'text/plain',
}
// as CONTENT_POLICY in crates/server/src/people/access/outside.rs
const policy =
  "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self' data: blob:; connect-src 'self'; " +
  "manifest-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"

const small = (name) => ['.html', '.js', '.css'].includes(extname(name))
const kept = new Map() // compressing takes a second and stops everything else, so each file is compressed once
const load = (name) => {
  if (!kept.has(name)) kept.set(name, readFile(join(dist, name)).then((content) => (small(name) ? brotliCompressSync(content) : content)))
  return kept.get(name)
}

createServer(async (request, response) => {
  const path = normalize(new URL(request.url, 'http://localhost').pathname)
  const name = extname(path) ? path : 'index.html'
  try {
    const content = await load(name)
    response.writeHead(200, {
      'Content-Type': types[extname(name)] ?? 'application/octet-stream',
      'Content-Security-Policy': policy,
      'Cache-Control': 'no-cache',
      ...(small(name) && { 'Content-Encoding': 'br' }),
    })
    response.end(content)
  } catch {
    response.writeHead(404).end()
  }
}).listen(Number(process.argv[2] ?? 4173))
