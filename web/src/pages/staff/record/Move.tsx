import { useQueryClient } from '@tanstack/react-query'
import { z } from 'zod'
import type { MoveRequest } from '@/lib/api'
import { useNow } from '@/lib/clock'
import { dayOf, peso, shortDay } from '@/lib/format'
import { useSlot } from '../desk/PickSlot'
import { Act, type ActProps } from './Act'

const NOTHING_TYPED = z.object({})

/** A new court or time with as many hours as are paid. The server says how many that are. */
export function Move({ record, hours, ...rest }: ActProps & { hours: number }) {
  const { code, name, slot, state, total } = record.booking
  const client = useQueryClient()
  const today = dayOf(useNow(60_000))
  const { fields, slot: next } = useSlot({ start: slot.day > today ? slot.day : today, count: hours, own: code })
  const same = state === 'confirmed' && next?.court.id === slot.court_id && String(next.hours) === String(slot.hours)
  const approved = record.payments.some(({ decision }) => decision?.what === 'approved')
  const to = next && `${next.day === today ? '' : `${shortDay(next.day)}, `}${next.label}`
  return (
    <Act
      {...rest}
      title={`A new time for ${name}`}
      schema={NOTHING_TYPED}
      request={() => next && { path: `/api/staff/bookings/${code}/move`, body: { court_id: next.court.id, hours: next.hours } satisfies MoveRequest }}
      said={() => `${name} plays on ${to} now.`}
      onRefused={(error) => error.code === 'taken' && client.invalidateQueries({ queryKey: ['desk'] })}
      ready={next !== undefined && !same}
      button={to ? `Move to ${to}` : 'Move'}
      busy="Moving"
    >
      {() => (
        <>
          {fields}
          {same && <p>The booking has this court and time already. Choose another one.</p>}
          <p>
            The price stays at {peso(total)}.{' '}
            {approved
              ? `The old QR code stops working. ${record.email ? 'A new one goes out by email.' : 'The private link shows the new one.'}`
              : 'The payment still has to be checked at the desk.'}
          </p>
        </>
      )}
    </Act>
  )
}
