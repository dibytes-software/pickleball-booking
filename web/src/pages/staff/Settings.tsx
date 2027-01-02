import { useQuery } from '@tanstack/react-query'
import { useSyncExternalStore } from 'react'
import { Link, Navigate, useSearchParams } from 'react-router'
import type { Settings } from '@/lib/api'
import { Button } from '@/ui/Button'
import { Loading, Problem } from '@/ui/states'
import { useMe } from './Layout'
import { LeaveGuard } from './LeaveGuard'
import { OwnerPage } from './OwnerPage'
import { Part, useFocusOnPart } from './settings/Part'
import { settingsQuery, STEPS } from './settings/settings'

export default function SettingsPage() {
  const settings = useQuery(settingsQuery)
  return (
    <OwnerPage title="Settings">
      <h1 className="heading">Settings</h1>
      {settings.data ? (
        <LeaveGuard>
          <Parts settings={settings.data} />
        </LeaveGuard>
      ) : settings.isError ? (
        <Problem query={settings} />
      ) : (
        <Loading on="cream" />
      )}
    </OwnerPage>
  )
}

const VENUES = { to: '/staff/venues', name: 'Venues for others' }
const MORE = [
  { to: '/staff/bir', name: 'BIR papers and numbers' },
  { to: '/staff/log', name: 'Activity log' },
  { to: '/staff/privacy', name: 'Personal data' },
  { to: '/staff/password', name: 'My password' },
]

const WIDE = matchMedia('(min-width: 768px)')
const onWidth = (tell: () => void) => {
  WIDE.addEventListener('change', tell)
  return () => WIDE.removeEventListener('change', tell)
}

/** The list of parts and the open one. A phone shows one of the two; without ?part it is the list. */
function Parts({ settings }: { settings: Settings }) {
  const { home } = useMe()
  const [search] = useSearchParams()
  const open = STEPS.find(({ step }) => step === search.get('part'))?.step ?? null
  const box = useFocusOnPart<HTMLDivElement>(open)
  const wide = useSyncExternalStore(onWidth, () => WIDE.matches)
  if (!open && wide) return <Navigate to="?part=venue" replace />
  return (
    <div ref={box} className="parts" data-open={open ?? undefined}>
      {!settings.open && (
        <p className="warn">
          Booking is not open yet.{' '}
          <Link className="bz-link" to="/staff/setup">
            Go on with the first-day setup
          </Link>
        </p>
      )}
      <nav aria-label="Settings">
        {STEPS.map(({ step, name }) => (
          <Button key={step} asChild look={step === open ? 'up' : 'quiet'} className="part">
            <Link to={`?part=${step}`} aria-current={step === open ? 'page' : false}>
              {name}
            </Link>
          </Button>
        ))}
        <hr className="bz-rule" />
        {(home ? [VENUES, ...MORE] : MORE).map(({ to, name }) => (
          <Button key={to} asChild className="part">
            <Link to={to}>{name}</Link>
          </Button>
        ))}
      </nav>
      {open && (
        <div>
          <Link to="/staff/settings" className="bz-link tap">
            All settings
          </Link>
          <Part key={open} step={open} settings={settings} />
        </div>
      )}
    </div>
  )
}
