import { useEffect, useState } from 'react'
import type { Moment } from './api'

// The phone's clock may be wrong, so every countdown runs on the server's time.
let ahead = 0

/** Called by the fetch client with the `now` of every answer. An answer that travelled longer carries an older `now`,
 *  so the latest time seen is the best one. A jump of more than five seconds means a clock was set.
 *  `at` is when the answer came, by this device's clock. */
export const setServerTime = (now: Moment, at = Date.now()) => {
  const seen = Date.parse(now) - at
  if (Number.isNaN(seen)) return
  ahead = Math.abs(seen - ahead) > 5000 ? seen : Math.max(ahead, seen)
}

/** A time of this device's clock, such as a query's dataUpdatedAt, by the server's clock. */
export const toServerTime = (local: number) => local + ahead
export const serverNow = () => toServerTime(Date.now())

/** The server's time, once a second (or less often). */
export function useNow(every = 1000) {
  const [now, setNow] = useState(serverNow)
  useEffect(() => {
    const timer = setInterval(() => setNow(serverNow()), every)
    return () => clearInterval(timer)
  }, [every])
  return now
}
