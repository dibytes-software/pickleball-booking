// The first page needs the venue, today's hours and the photo. Asked for here, they arrive while the app itself is still
// on its way; lib/http.ts takes the answers. A small file of its own, because our content policy allows no script in the
// page and the app would come too late.
if (location.pathname === '/' && !globalThis.asked) {
  const today = new Date(Date.now() + 8 * 3_600_000).toISOString().slice(0, 10) // in Manila
  const ask = (path) => {
    const answer = fetch(path, { cache: 'no-store', signal: AbortSignal.timeout(15_000) })
    answer.catch(() => undefined) // whoever takes the answer sees the failure
    return answer
  }
  const asked = new Map(['/api/venue', `/api/days/${today}`].map((path) => [path, ask(path)]))
  globalThis.asked = asked
  const showPhoto = async () => {
    const answer = await asked.get('/api/venue')
    const venue = answer.ok && (await answer.clone().json())
    if (!venue?.open) return
    const link = document.createElement('link')
    link.rel = 'preload'
    link.as = 'image'
    link.fetchPriority = 'high'
    link.href = venue.photo ? `/api/pictures/${venue.photo.id}` : '/media/venue-photo.webp'
    document.head.append(link)
  }
  showPhoto().catch(() => undefined) // the app asks again and says what is wrong
}
