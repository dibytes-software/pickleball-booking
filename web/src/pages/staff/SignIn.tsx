import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router'
import { z } from 'zod'
import type { ForgotRequest, Me, SignInRequest } from '@/lib/api'
import * as fields from '@/lib/fields'
import { meQuery } from '@/lib/queries'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Check, Field, useForm } from '@/ui/Field'
import { Card } from '@/ui/pieces'
import { Warning } from '@/ui/states'
import { Entrance } from './access/Entrance'
import { nextPage } from './access/nextPage'

export default function SignIn() {
  const [params] = useSearchParams()
  return params.has('forgot') ? <Forgot /> : <Form />
}

const SIGN_IN = z.object({ email: fields.email, password: fields.password, code: fields.code.optional() })

function Form() {
  const here = useLocation()
  const navigate = useNavigate()
  const client = useQueryClient()
  const [shown, setShown] = useState(false)
  const [asksCode, setAsksCode] = useState(false)
  const { ref, errors, mark, read } = useForm(SIGN_IN)
  const send = useSend<Me>({
    gcTime: 0,
    onSuccess: (me) => {
      // nothing that the person before has seen stays
      client.removeQueries({ predicate: ({ queryKey }) => queryKey[0] !== 'venue' })
      client.setQueryData(meQuery.queryKey, me)
      void navigate(nextPage(me, (here.state as { from?: string } | null)?.from), { replace: true })
    },
    onError: (error) => {
      if (error.code === 'code_needed') setAsksCode(true)
      if (error.code === 'code_wrong') mark({ code: error.message })
      if (error.code === 'wrong') ref.current?.querySelector<HTMLInputElement>('[name=password]')?.focus()
    },
  })
  useEffect(() => {
    if (asksCode) ref.current?.querySelector<HTMLInputElement>('[name=code]')?.focus()
  }, [asksCode, ref])
  const submit = () => {
    const typed = read()
    if (typed) send.mutate({ path: '/api/staff/sign-in', body: typed satisfies SignInRequest })
  }
  const saidInPlace = send.error?.code === 'code_needed' || send.error?.code === 'code_wrong'
  return (
    <Entrance title="Sign in">
      <form
        ref={ref}
        noValidate
        className="bz-card bz-cream"
        onSubmit={(event) => {
          event.preventDefault()
          submit()
        }}
      >
        <Field label="Email" name="email" type="email" autoComplete="username" error={errors.email} />
        <Field label="Password" name="password" type={shown ? 'text' : 'password'} autoComplete="current-password" autoCapitalize="none" spellCheck={false} error={errors.password} />
        <Check onChange={(event) => setShown(event.target.checked)}>Show the password</Check>
        {asksCode && (
          <Field label="Code" name="code" autoComplete="one-time-code" autoCapitalize="none" spellCheck={false} error={errors.code} hint="From your authenticator app, or one of your backup codes." />
        )}
        {send.error && !saidInPlace && <Warning>{send.error.message}</Warning>}
        <Button type="submit" look="main-on-paper" wide busy={send.isPending && 'Signing in'}>
          Sign in
        </Button>
        <p className="small">Signing in here signs you out on every other device.</p>
        <p>
          <Link to="?forgot" state={here.state} className="bz-link">
            I forgot my password
          </Link>
        </p>
      </form>
    </Entrance>
  )
}

const FORGOT = z.object({ email: fields.email })

/** The same words whether or not anybody has this address. */
function Forgot() {
  const { ref, errors, mark, read } = useForm(FORGOT)
  const send = useSend<void>({ onError: (error) => mark(error.fields) })
  const back = (
    <Link to="/staff/sign-in" className="bz-link">
      Back
    </Link>
  )
  if (send.isSuccess) {
    const { email } = send.variables.body as ForgotRequest
    return (
      <Entrance title="Look in your mailbox" beside={back}>
        <Card on="cream">
          <p>
            If <b className="break-words">{email}</b> belongs to someone who works here, a link is on its way. It works once, for 1 hour.
          </p>
          <p className="small">Nothing there after 5 minutes? Look in the spam folder, or ask the owner.</p>
        </Card>
      </Entrance>
    )
  }
  return (
    <Entrance title="Get a new password" beside={back}>
      <form
        ref={ref}
        noValidate
        className="bz-card bz-cream"
        onSubmit={(event) => {
          event.preventDefault()
          const typed = read()
          if (typed) send.mutate({ path: '/api/staff/password/forgot', body: typed satisfies ForgotRequest })
        }}
      >
        <Field label="Email" name="email" type="email" autoComplete="username" error={errors.email} hint="We send you a link. With it you choose a new password." />
        {send.error && <Warning>{send.error.message}</Warning>}
        <Button type="submit" look="main-on-paper" wide busy={send.isPending && 'Sending'}>
          Send me a link
        </Button>
      </form>
    </Entrance>
  )
}
