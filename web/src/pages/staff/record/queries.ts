import { infiniteQueryOptions, queryOptions, useQueryClient } from '@tanstack/react-query'
import type { BookingRecord, Page } from '@/lib/api'
import { api } from '@/lib/http'

export const recordQuery = (code: string) =>
  queryOptions({
    queryKey: ['record', code],
    queryFn: ({ client, queryKey }) =>
      api<BookingRecord>(`/api/staff/bookings/${encodeURIComponent(code)}`, { background: client.getQueryData(queryKey) !== undefined }),
    refetchInterval: 20_000,
  })

/** A list that the server gives in pages of 50. What is asked goes in the body, because the host may keep addresses in
 *  its log, and names and mobile numbers are asked for. */
export const listQuery = <Row>(key: string, path: string, asked?: Record<string, string>) =>
  infiniteQueryOptions({
    queryKey: [key, asked],
    queryFn: ({ pageParam }) => {
      const words = Object.entries({ ...asked, after: pageParam }).filter(([, value]) => value)
      return asked
        ? api<Page<Row>>(path, { method: 'POST', body: Object.fromEntries(words) })
        : api<Page<Row>>(`${path}?${new URLSearchParams(words)}`)
    },
    initialPageParam: '',
    getNextPageParam: ({ next }) => next,
  })

/** Takes a booking as the server answered it, and has everything else that shows it asked again. */
export function useChanged() {
  const client = useQueryClient()
  return (record?: BookingRecord) => {
    if (record) client.setQueryData(recordQuery(record.booking.code).queryKey, record)
    for (const list of ['desk', 'payment', 'bookings', 'to-settle']) void client.invalidateQueries({ queryKey: [list] })
  }
}
