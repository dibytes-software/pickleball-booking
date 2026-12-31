// The first page needs the venue, today's hours and the photo. Asked for here, they arrive while the app itself is still
// on its way; lib/http.ts takes the answers. A small file of its own, because our content policy allows no script in the
// page and the app would come too late.
const askEarly = (path, answer) => {
  answer.catch(() => undefined) // whoever takes the answer sees the failure
  globalThis.asked.set(path, answer)
}
const ask = (path) => fetch(path, { cache: 'no-store', signal: AbortSignal.timeout(15_000) })
const venueFirst = async () => {
  const answer = await ask('/api/venue')
  const venue = answer.ok && (await answer.clone().json().catch(() => undefined)) // the app says what is wrong
  if (!venue?.open) return answer
  if (!location.search.includes('day=')) {
    // today by the server's clock: a phone with a wrong date would ask for a day that the server refuses
    const path = `/api/days/${new Date(Date.parse(venue.now) + 8 * 3_600_000).toISOString().slice(0, 10)}` // in Manila
    askEarly(path, ask(path))
  }
  const link = document.createElement('link')
  link.rel = 'preload'
  link.as = 'image'
  link.fetchPriority = 'high'
  link.href = venue.photo ? `/api/pictures/${venue.photo.id}` : '/media/venue-photo.webp' // as in Home.tsx
  document.head.append(link)
  return answer
}
if (location.pathname === '/' && !globalThis.asked) {
  globalThis.asked = new Map()
  askEarly('/api/venue', venueFirst())
}
