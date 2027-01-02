import type { Me } from '@/lib/api'

/** Where a person goes after signing in. `from` is the page that asked for it. The first venue may never take bookings
 *  itself: its owner comes to add venues for others, and finds the setup of the own one there. */
export const nextPage = (me: Me, from = '/staff') => {
  if (me.password_due) return '/staff/password'
  if (me.role !== 'owner' || me.setup_missing.length === 0) return from
  if (!me.home) return '/staff/setup'
  return from === '/staff' ? '/staff/venues' : from
}
