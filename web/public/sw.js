// Lets the counter's pages open without a connection. It only works for pages under /staff, always asks the network
// first, and never sees an answer of /api/. What it falls back on are the app's own files, never anybody's data:
// src/pages/staff/offline.ts puts them there and takes them away at sign-out.
addEventListener('install', () => skipWaiting())
addEventListener('fetch', (event) => {
  const { request } = event
  if (request.method !== 'GET' || new URL(request.url).pathname.startsWith('/api/')) return
  const kept = () => caches.match(request.mode === 'navigate' ? '/staff' : request.url)
  event.respondWith(fetch(request).catch(async () => (await kept()) ?? Response.error()))
})
