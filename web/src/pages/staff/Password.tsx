import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useId, useState, type ReactNode } from 'react'
import { Link, useLocation, useNavigate } from 'react-router'
import { z } from 'zod'
import type { ChangePasswordRequest, LinkInfo, UseLinkAnswer, UseLinkRequest } from '@/lib/api'
import * as fields from '@/lib/fields'
import { api } from '@/lib/http'
import { meQuery } from '@/lib/queries'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Check, Field, useForm } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { Loading, Problem, Warning } from '@/ui/states'
import { Authenticator } from './access/Authenticator'
import { BackupCodes } from './access/BackupCodes'
import { Entrance } from './access/Entrance'
import { ChangeForm } from './ChangeForm'

/** With the link from an email, or for a person who is signed in. What stands after the # leaves the address bar at
 *  once and lives only in the memory of this page. */
export default function Password() {
  const { hash } = useLocation()
  const navigate = useNavigate()
  const [token, setToken] = useState(hash.slice(1))
  if (hash && hash.slice(1) !== token) setToken(hash.slice(1)) // another link was opened in the same tab
  useEffect(() => {
    if (hash) void navigate('/staff/password', { replace: true })
  }, [hash, navigate])
  return token ? <WithLink key={token} as={`Link ${token}`} /> : <Own />
}

function WithLink({ as }: { as: string }) {
  const id = useId() // not the link: secrets do not belong into the name of a question
  const link = useQuery({ queryKey: ['staff-link', id], queryFn: () => api<LinkInfo>('/api/staff/link', { as }), staleTime: Infinity, gcTime: 0 })
  const [answer, setAnswer] = useState<UseLinkAnswer>()
  if (answer && link.data) return <Done link={link.data} codes={answer.backup_codes} />
  if (link.data) return <Choose as={as} link={link.data} onSaved={setAnswer} />
  if (link.error?.status === 404) return <NoLink title="This link has ended">{link.error.message} After an invitation, the owner can send you a new one.</NoLink>
  return <Entrance title="Choose a password">{link.isPending ? <Loading on="cream" /> : <Problem query={link} />}</Entrance>
}

const RULES = 'At least 12 characters. A few words in a row are easy to keep in mind and hard to guess. Not a name, and not one that many people use.'
const CHOOSE = z.object({ password: fields.newPassword, code: fields.code.optional() })

function Choose({ as, link: { name, authenticator, needs_code }, onSaved }: { as: string; link: LinkInfo; onSaved: (answer: UseLinkAnswer) => void }) {
  const [shown, setShown] = useState(false)
  const { ref, errors, mark, read } = useForm(CHOOSE)
  const send = useSend<UseLinkAnswer>({ gcTime: 0, onSuccess: onSaved, onError: (error) => mark(error.fields) })
  return (
    <Entrance title="Choose a password">
      <p>Hello {name}. You sign in with your email and this password.</p>
      <form
        ref={ref}
        noValidate
        className="bz-card bz-cream"
        onSubmit={(event) => {
          event.preventDefault()
          const typed = read()
          if (typed) send.mutate({ path: '/api/staff/link', as, body: typed satisfies UseLinkRequest })
        }}
      >
        <Field label="New password" name="password" type={shown ? 'text' : 'password'} autoComplete="new-password" autoCapitalize="none" spellCheck={false} error={errors.password} hint={RULES} />
        <Check onChange={(event) => setShown(event.target.checked)}>Show the password</Check>
        {authenticator && (
          <>
            <hr className="bz-rule" />
            <h2 className="heading">Connect your phone</h2>
            <Authenticator as={as} app={authenticator} />
          </>
        )}
        {(authenticator || needs_code) && (
          <Field
            label={authenticator ? 'Code that the app shows now' : 'Code'}
            name="code"
            autoComplete="one-time-code"
            autoCapitalize="none"
            spellCheck={false}
            error={errors.code}
            hint={authenticator ? undefined : 'From your authenticator app, or one of your backup codes.'}
          />
        )}
        {send.error && Object.keys(send.error.fields).length === 0 && <Warning>{send.error.message}</Warning>}
        <Button type="submit" look="main-on-paper" wide busy={send.isPending && 'Saving'}>
          Save password
        </Button>
      </form>
    </Entrance>
  )
}

function Done({ link, codes }: { link: LinkInfo; codes: string[] }) {
  if (codes.length > 0) return <BackupCodes codes={codes} />
  return (
    <Entrance title="Your password is saved">
      <Card on="cream">
        {/* the server shows them once; when that answer got lost on the way, they are gone */}
        {link.authenticator && (
          <Warning>
            Your backup codes did not arrive, and they are shown only once. Sign in with your app, then send yourself a new link under Settings, Staff.
          </Warning>
        )}
        <p>Sign in with your email and the new password.</p>
        <Button look="main-on-paper" wide asChild>
          <Link to="/staff/sign-in">Go to sign in</Link>
        </Button>
      </Card>
    </Entrance>
  )
}

const NoLink = ({ title, children }: { title: string; children: ReactNode }) => (
  <Entrance title={title}>
    <Card on="cream">
      <p>{children}</p>
      <Button look="main-on-paper" wide asChild>
        <Link to="/staff/sign-in?forgot">Send me a new link</Link>
      </Button>
      <Button wide asChild>
        <Link to="/staff/sign-in">Go to sign in</Link>
      </Button>
    </Card>
  </Entrance>
)

const CHANGE = z.object({ old_password: fields.password, new_password: fields.newPassword })

/** Changes the password of the person who is signed in: because it is 30 days old, or because they want to. */
function Own() {
  const client = useQueryClient()
  const me = useQuery(meQuery)
  const [shown, setShown] = useState(false)
  const [saved, setSaved] = useState(false)
  if (saved) {
    return (
      <Entrance title="Your password is saved">
        <Card on="cream">
          <p>Use it from now on. In 30 days we ask for a new one.</p>
          <Button look="main-on-paper" wide asChild>
            <Link to="/staff">Go to the desk</Link>
          </Button>
        </Card>
      </Entrance>
    )
  }
  if (me.error?.status === 401) return <NoLink title="Open the email once more">You can set a new password with the link in our email, or after signing in.</NoLink>
  if (!me.data) return <Entrance title="Choose a new password">{me.isPending ? <Loading on="cream" /> : <Problem query={me} />}</Entrance>
  const { password_due: due, role } = me.data
  const back = !due && (
    <Link to={role === 'owner' ? '/staff/settings' : '/staff'} className="bz-link">
      Back
    </Link>
  )
  return (
    <Entrance title="Choose a new password" beside={back}>
      {due && <p>Your password is 30 days old. Choose a new one to go on.</p>}
      <ChangeForm
        className="bz-card bz-cream"
        schema={CHANGE}
        request={(body) => ({ path: '/api/staff/password', body: body satisfies ChangePasswordRequest })}
        onSaved={() => {
          client.setQueryData(meQuery.queryKey, { ...me.data, password_due: false })
          setSaved(true)
        }}
        save="Save password"
        wide
      >
        {(errors) => (
          <>
            <Field label="Password until now" name="old_password" type={shown ? 'text' : 'password'} autoComplete="current-password" autoCapitalize="none" spellCheck={false} error={errors.old_password} />
            <Field label="New password" name="new_password" type={shown ? 'text' : 'password'} autoComplete="new-password" autoCapitalize="none" spellCheck={false} error={errors.new_password} hint={RULES} />
            <Check onChange={(event) => setShown(event.target.checked)}>Show the passwords</Check>
          </>
        )}
      </ChangeForm>
    </Entrance>
  )
}
