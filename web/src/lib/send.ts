import { useMutation, type UseMutationOptions } from '@tanstack/react-query'
import { useState } from 'react'
import { api, ApiError, type Asking } from './http'

export type Sending = Omit<Asking, 'method' | 'key' | 'background'> & { path: string; method?: 'POST' | 'PUT' | 'DELETE' }

/** Two files with the same name, size and date are the same file for this purpose. */
const contentOf = ({ path, method, body }: Sending) => {
  const parts = body instanceof FormData ? [...body].map(([name, value]) => [name, partOf(value)]) : body
  return JSON.stringify([path, method, parts])
}
const partOf = (value: FormDataEntryValue) =>
  value instanceof File ? [value.name, value.size, value.lastModified] : value

/** One Idempotency-Key for one content: the same for a second tap and after a lost connection, so that it counts once.
 *  A changed form, or one that the server refused, gets a new one. */
export function formKeys() {
  let content = ''
  let key = ''
  return {
    keyFor(sending: Sending) {
      const now = contentOf(sending)
      if (now !== content || !key) key = crypto.randomUUID()
      content = now
      return key
    },
    refused() {
      key = ''
    },
  }
}

/** For everything that changes something: `const send = useSend<HoldAnswer>()`, then
 *  `send.mutate({ path: '/api/bookings', body })`. `send.error` is an ApiError. */
export function useSend<Answer>(options: Omit<UseMutationOptions<Answer, ApiError, Sending>, 'mutationFn'> = {}) {
  const [keys] = useState(formKeys)
  return useMutation<Answer, ApiError, Sending>({
    ...options,
    mutationFn: async (sending) => {
      try {
        return await api<Answer>(sending.path, { method: 'POST', ...sending, key: keys.keyFor(sending) })
      } catch (error) {
        if (error instanceof ApiError && error.status >= 400 && error.status < 500) keys.refused()
        throw error
      }
    },
  })
}
