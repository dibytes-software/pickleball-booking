import { queryOptions } from '@tanstack/react-query'
import type { Day, Desk, Id, PaymentRecord } from '@/lib/api'
import { api } from '@/lib/http'

/** The queue and today's courts, or with `day` the courts of another day. A failed question is not repeated at once:
 *  the next one comes in 5 seconds anyway, and the clerk should hear soon that the list is old. */
export const deskQuery = (day?: Day) =>
  queryOptions({
    queryKey: ['desk', day ?? 'today'],
    queryFn: () => api<Desk>(`/api/staff/desk${day ? `?day=${day}` : ''}`, { background: true }),
    refetchInterval: 5000,
    refetchIntervalInBackground: true, // the tab says how many payments wait
    retry: false,
  })

/** Opening a payment is something a person does; asking for it again is not. */
export const paymentQuery = (id: Id) =>
  queryOptions({
    queryKey: ['payment', id],
    queryFn: ({ client, queryKey }) =>
      api<PaymentRecord>(`/api/staff/payments/${id}`, { background: client.getQueryData(queryKey) !== undefined }),
  })

export const without = (desk: Desk, ids: Id[]): Desk => {
  const left = desk.to_check.filter(({ id }) => !ids.includes(id))
  return { ...desk, to_check: left, to_check_total: desk.to_check_total - (desk.to_check.length - left.length) }
}
