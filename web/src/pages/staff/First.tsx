import { useNavigate } from 'react-router'
import { z } from 'zod'
import type { FirstAnswer, FirstRequest } from '@/lib/api'
import { email, personName } from '@/lib/fields'
import { Field } from '@/ui/Field'
import { Entrance } from './access/Entrance'
import { ChangeForm } from './ChangeForm'

const FIRST = z.object({ code: z.string().trim().min(1, 'Type the setup code.'), name: personName, email })

/** The first owner of the installation, whom nobody can invite. Goes straight on to choosing the password. */
export default function First() {
  const navigate = useNavigate()
  return (
    <Entrance title="Make the first account">
      <p>It belongs to the person who runs this site. With it you add venues and give each one to its owner.</p>
      <ChangeForm<typeof FIRST, FirstAnswer>
        className="bz-card bz-cream"
        schema={FIRST}
        request={(body) => ({ path: '/api/staff/first', body: body satisfies FirstRequest })}
        onSaved={({ link }) => void navigate({ pathname: '/staff/password', hash: new URL(link).hash }, { replace: true })}
        save="Go on"
        busy="Checking"
        saved=""
        wide
      >
        {(errors) => (
          <>
            <Field
              label="Setup code"
              name="code"
              type="password"
              autoComplete="off"
              error={errors.code}
              hint="Only you know it. It stands as SETUP_CODE in the settings of the app at Railway."
            />
            <Field label="Your name" name="name" autoComplete="name" error={errors.name} />
            <Field label="Your email" name="email" type="email" autoComplete="username" error={errors.email} hint="You sign in with it." />
          </>
        )}
      </ChangeForm>
    </Entrance>
  )
}
