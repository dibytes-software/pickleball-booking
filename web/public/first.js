// The first page needs the venue, today's hours and the photo. Asked for here, they arrive while the app itself is still
// on its way; lib/http.ts takes the answers. A small file of its own, because our content policy allows no script in the
// page and the app would come too late.
const askEarly = (path) => {
  const answer = fetch(path, { cache: 'no-store', signal: AbortSignal.timeout(15_000) })
  answer.catch(() => undefined) // whoever takes the answer sees the failure
  return answer
}
const photoEarly = async (answer) => {
  const venue = answer.ok && (await answer.clone().json())
  if (!venue?.open) return
  const link = document.createElement('link')
  link.rel = 'preload'
  link.as = 'image'
  link.fetchPriority = 'high'
  link.href = venue.photo ? `/api/pictures/${venue.photo.id}` : '/media/venue-photo.webp' // as in Home.tsx
  document.head.append(link)
}
if (location.pathname === '/' && !globalThis.asked) {
  const today = new Date(Date.now() + 8 * 3_600_000).toISOString().slice(0, 10) // in Manila
  globalThis.asked = new Map(['/api/venue', `/api/days/${today}`].map((path) => [path, askEarly(path)]))
  globalThis.asked.get('/api/venue').then(photoEarly).catch(() => undefined) // the app says what is wrong
}
