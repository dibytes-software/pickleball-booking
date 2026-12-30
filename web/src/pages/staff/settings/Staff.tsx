import { z } from 'zod'
import type { StaffLine, StaffRequest } from '@/lib/api'
import { between, email } from '@/lib/fields'
import { dayOf, shortDay, time } from '@/lib/format'
import { Check, Field } from '@/ui/Field'
import { Mark } from '@/ui/pieces'
import { CancelButton, Lines } from './Lines'
import { PartForm } from './PartForm'
import type { PartProps } from './settings'

const PERSON = z.object({
  name: between(2, 80, 'Type the name, 2 to 80 characters.'),
  email,
  role: z.enum(['clerk', 'owner']),
  active: z.string().optional().transform(Boolean),
})
const ROLES = { clerk: 'Clerk', owner: 'Owner' }

/** Everyone who signs in, each with an account of their own. */
export const Staff = ({ settings, next, done }: PartProps) => (
  <>
    <p>Each person signs in with an account of their own, so that the activity log can say who did what. Clerks do not see the settings.</p>
    {done === false && <p>Add at least one more person before booking opens, a clerk or a second owner.</p>}
    <Lines
      items={settings.staff}
      nameOf={(person) => person.name}
      renderLine={(person) => (
        <>
          <b>{person.name}</b>, {ROLES[person.role].toLowerCase()} {person.invited && <Mark>Invited</Mark>} {!person.active && <Mark>Switched off</Mark>}
          <span className="block email">{person.email ?? 'No email'}</span>
          {person.last_seen_at && (
            <span className="small block">
              Last seen {shortDay(dayOf(person.last_seen_at))}, {time(person.last_seen_at)}
            </span>
          )}
        </>
      )}
      add="Add a person"
      renderForm={(person, close) => <PersonForm person={person} close={close} />}
      next={done ? next : undefined}
    />
  </>
)

function PersonForm({ person, close }: { person?: StaffLine; close: (said?: string) => void }) {
  return (
    <div className="grid gap-frame">
      <PartForm
        schema={PERSON}
        request={({ active, ...typed }) => ({
          path: person ? `/api/staff/settings/staff/${person.id}` : '/api/staff/settings/staff',
          method: person ? 'PUT' : 'POST',
          body: { ...typed, active: person ? active : true } satisfies StaffRequest,
        })}
        save={person ? 'Save person' : 'Send invitation'}
        busy={person ? 'Saving' : 'Sending'}
        onSaved={() => close(person ? 'The person is saved.' : 'The invitation is on its way.')}
        beside={<CancelButton close={close} />}
      >
        {(errors) => (
          <>
            <Field label="Name" name="name" autoComplete="off" defaultValue={person?.name} error={errors.name} />
            <Field label="Email" name="email" type="email" autoComplete="off" defaultValue={person?.email ?? ''} error={errors.email} hint={person ? undefined : 'We send a link to this address. With it the person chooses a password.'} />
            <Field as="select" label="Works as" name="role" defaultValue={person?.role ?? 'clerk'} error={errors.role}>
              <option value="clerk">Clerk</option>
              <option value="owner">Owner</option>
            </Field>
            {person && (
              <Check name="active" defaultChecked={person.active}>
                This person can sign in
              </Check>
            )}
          </>
        )}
      </PartForm>
      {person?.active && person.email && <NewLink person={person} close={close} />}
    </div>
  )
}

const NewLink = ({ person, close }: { person: StaffLine; close: (said: string) => void }) => (
  <>
    <hr className="bz-rule" />
    <PartForm
      quiet
      schema={z.unknown()}
      request={() => ({ path: `/api/staff/settings/staff/${person.id}/invite` })}
      save="Send a new link"
      busy="Sending"
      onSaved={() => close(`A new link is on its way to ${person.name}.`)}
    >
      {() => (
        <p className="small">
          {person.role === 'owner'
            ? 'For a lost phone or a new start: the link sets a new password and connects a new authenticator app.'
            : 'When the invitation was lost or is too old. The link sets a new password.'}
        </p>
      )}
    </PartForm>
  </>
)
