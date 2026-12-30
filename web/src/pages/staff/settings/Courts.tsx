import { Link } from 'react-router'
import { z } from 'zod'
import type { BookingLine, Court, CourtRequest } from '@/lib/api'
import { between } from '@/lib/fields'
import { when } from '@/lib/format'
import { Check, Field } from '@/ui/Field'
import { Mark } from '@/ui/pieces'
import { CancelButton, Lines } from './Lines'
import { PartForm } from './PartForm'
import type { PartProps } from './settings'

const COURT = z.object({
  name: between(1, 40, 'Type a name with 1 to 40 characters.'),
  active: z.string().optional().transform(Boolean),
})

export const Courts = ({ settings, next, done }: PartProps) => (
  <Lines
    items={settings.courts}
    nameOf={(court) => court.name}
    renderLine={(court) => (
      <>
        {court.name} {!court.active && <Mark>Switched off</Mark>}
      </>
    )}
    add="Add a court"
    renderForm={(court, close) => <CourtForm court={court} close={close} />}
    next={done ? next : undefined}
  />
)

function CourtForm({ court, close }: { court?: Court; close: (said?: string) => void }) {
  return (
    <PartForm
      schema={COURT}
      request={({ name, active }) => ({
        path: court ? `/api/staff/settings/courts/${court.id}` : '/api/staff/settings/courts',
        method: court ? 'PUT' : 'POST',
        body: { name, active: court ? active : true } satisfies CourtRequest,
      })}
      save={court ? 'Save court' : 'Add court'}
      onSaved={() => close(court ? 'The court is saved.' : 'The court is added.')}
      beside={<CancelButton close={close} />}
      renderMore={(error) => error.code === 'has_bookings' && <InTheWay bookings={error.data as BookingLine[]} />}
    >
      {(errors) => (
        <>
          <Field label="Name of the court" name="name" defaultValue={court?.name} error={errors.name} placeholder="Court 1" />
          {court && (
            <Check name="active" defaultChecked={court.active}>
              Players can book this court
            </Check>
          )}
        </>
      )}
    </PartForm>
  )
}

/** The coming bookings of a court that shall be switched off. */
const InTheWay = ({ bookings }: { bookings: BookingLine[] }) => (
  <ul className="lines">
    {bookings.map(({ code, name, slot }) => (
      <li key={code} className="line-up">
        <span>
          {name}, {when(slot.starts_at, slot.ends_at)}
        </span>
        <Link className="bz-link tap" to={`/staff/bookings/${code}`} aria-label={`Open the booking of ${name}`}>
          Open
        </Link>
      </li>
    ))}
  </ul>
)
