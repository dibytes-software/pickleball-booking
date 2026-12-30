import type { Me } from '@/lib/api'

/** Where a person goes after signing in. `from` is the page that asked for it. */
export const nextPage = (me: Me, from = '/staff') => {
  if (me.password_due) return '/staff/password'
  return me.role === 'owner' && me.setup_missing.length > 0 ? '/staff/setup' : from
}
