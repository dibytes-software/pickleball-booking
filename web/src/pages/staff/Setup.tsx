import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { Link, useNavigate, useSearchParams } from 'react-router'
import type { Settings } from '@/lib/api'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Card, Letter } from '@/ui/pieces'
import { Loading, Problem, Warning } from '@/ui/states'
import { LeaveGuard } from './LeaveGuard'
import { OwnerPage } from './OwnerPage'
import { Part, useFocusOnPart } from './settings/Part'
import { settingsQuery, stepName, STEPS, useSettingsSaved } from './settings/settings'

export default function Setup() {
  const settings = useQuery(settingsQuery)
  if (settings.data?.open) return <BookingIsOpen />
  return (
    <OwnerPage title="First-day setup">
      <h1 className="heading">First-day setup</h1>
      {settings.data ? (
        <LeaveGuard keepsParts>
          <Steps settings={settings.data} />
        </LeaveGuard>
      ) : settings.isError ? (
        <Problem query={settings} />
      ) : (
        <Loading on="cream" />
      )}
    </OwnerPage>
  )
}

const LAST = 'open'
const ORDER = [...STEPS.map(({ step }) => step), LAST] as const

/** One step at a time. All of them stay on the page, hidden, so that going back loses nothing that was typed. Each step
 *  is saved on the server, so the setup can go on later, on any device. */
function Steps({ settings }: { settings: Settings }) {
  const { setup_missing: missing } = settings
  const [search] = useSearchParams()
  const navigate = useNavigate()
  const [start] = useState(missing[0] ?? LAST)
  const now = ORDER.find((step) => step === search.get('step')) ?? start
  const box = useFocusOnPart<HTMLDivElement>(now)
  const place = ORDER.indexOf(now)
  const above = (
    <p className="line-up">
      <span className="label">
        Step {place + 1} of {ORDER.length}
      </span>
      {place > 0 && (
        <Link className="bz-link" to={`?step=${ORDER[place - 1]}`}>
          Back
        </Link>
      )}
    </p>
  )
  return (
    <div ref={box} className="parts steps">
      <nav aria-label="Steps">
        <ol className="grid content-start gap-2">
          {ORDER.map((step, count) => (
            <li key={step} className="grid">
              <Button asChild look={step === now ? 'up' : 'quiet'} className="part">
                <Link to={`?step=${step}`} aria-current={step === now ? 'step' : undefined}>
                  <span>
                    {count + 1}. {step === LAST ? 'Open booking' : stepName(step)}
                  </span>
                  {step !== LAST && <span className="small">{missing.includes(step) ? 'Missing' : 'Done'}</span>}
                </Link>
              </Button>
            </li>
          ))}
        </ol>
      </nav>
      <div>
        {STEPS.map(({ step }, count) => (
          <div key={step} hidden={step !== now}>
            <Part step={step} settings={settings} above={above} done={!missing.includes(step)} next={() => navigate(`?step=${ORDER[count + 1]}`)} />
          </div>
        ))}
        {now === LAST && (
          <Card on="cream">
            {above}
            <h2 className="heading" tabIndex={-1}>
              Open booking
            </h2>
            <OpenBooking missing={missing.map(stepName)} />
          </Card>
        )}
      </div>
    </div>
  )
}

function OpenBooking({ missing }: { missing: string[] }) {
  const keep = useSettingsSaved()
  const client = useQueryClient()
  const send = useSend<Settings>({
    onSuccess: keep,
    onError: () => client.invalidateQueries({ queryKey: settingsQuery.queryKey }), // another owner may have changed something
  })
  return (
    <>
      {missing.length > 0 ? (
        <p>Still missing: {missing.join(', ')}. Booking can open when all of them are done.</p>
      ) : (
        <p>Everything is in. As soon as you open booking, players see the free hours and can book. You can change every part later under Settings.</p>
      )}
      {send.error && <Warning>{send.error.message}</Warning>}
      <Button
        look="main-on-paper"
        className="justify-self-start"
        disabled={missing.length > 0}
        busy={send.isPending && 'Opening'}
        onClick={() => send.mutate({ path: '/api/staff/setup/finish' })}
      >
        Open booking
      </Button>
    </>
  )
}

const BookingIsOpen = () => (
  <OwnerPage key="open" title="Booking is open">
    <div className="justify-self-center">
      <Letter>
        <h1 className="heading">Booking is open</h1>
        <p>Players see the free hours now and can book. New bookings and payments wait for you at the desk.</p>
        <Button asChild look="main-on-paper" wide>
          <Link to="/staff">Go to the desk</Link>
        </Button>
        <Link className="bz-link tap" to="/">
          See what players see
        </Link>
        <Link className="bz-link tap" to="/staff/settings">
          Settings
        </Link>
      </Letter>
    </div>
  </OwnerPage>
)
