import { useEffect, useState, type ReactNode } from 'react'
import type { z } from 'zod'
import type { ApiError } from '@/lib/http'
import { useSend, type Sending } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Field, useForm } from '@/ui/Field'
import { Warning } from '@/ui/states'
import { useUnsaved } from './LeaveGuard'

/** A form that changes one thing: it checks the fields, sends them, asks for the second step in place when the server
 *  wants it, keeps what was typed when something was wrong, and says that it is saved. */
export function ChangeForm<Schema extends z.ZodType, Answer>({ schema, request, onSaved, save = 'Save changes', busy = 'Saving', saved = 'Saved.', beside, className = 'grid gap-frame', wide, quiet, unchanged, renderMore, children }: {
  schema: Schema
  /** What to send for what was typed; null when nothing has to be sent. */
  request: (typed: z.output<Schema>) => Sending | null
  onSaved?: (answer: Answer) => void
  /** The button names the result. */
  save?: string
  busy?: string
  /** What stands beside the button afterwards. */
  saved?: string
  /** Quiet buttons next to it. */
  beside?: ReactNode
  className?: string
  /** The button fills the width, as on the pages with one small card. */
  wide?: boolean
  /** The button is not the main one of its card. */
  quiet?: boolean
  /** Instead of sending, when nothing was typed. */
  unchanged?: () => void
  /** More about what the server refused, under its sentence. */
  renderMore?: (error: ApiError) => ReactNode
  /** `touch` reports a change that no field makes, such as a row that was taken away. */
  children: (errors: Record<string, string>, touch: () => void) => ReactNode
}) {
  const { ref, errors, mark, read } = useForm(schema)
  const [dirty, setDirty] = useState(false)
  const [asksCode, setAsksCode] = useState(false)
  useUnsaved(dirty)
  const send = useSend<Answer>({
    gcTime: 0,
    onSuccess: (answer) => {
      setDirty(false)
      setAsksCode(false)
      onSaved?.(answer)
    },
    onError: (error, { secondStep }) => {
      if (error.code !== 'code_needed') return mark(error.fields)
      setAsksCode(true)
      mark(secondStep ? { code: error.message } : {})
    },
  })
  useEffect(() => {
    if (asksCode) ref.current?.querySelector<HTMLInputElement>('[name=code]')?.focus()
  }, [asksCode, ref])

  const submit = () => {
    if (unchanged && !dirty) return unchanged()
    const typed = read()
    if (!typed) return
    const code = String(new FormData(ref.current!).get('code') ?? '').replace(/[^a-z0-9]/gi, '')
    if (asksCode && code.length < 6) return mark({ code: 'Type the 6 digits from your authenticator app, or a backup code.' })
    const sending = request(typed)
    if (sending) send.mutate({ ...sending, secondStep: code || undefined })
  }
  const wrong = send.error && send.error.code !== 'code_needed' ? send.error : null
  return (
    <form
      ref={ref}
      noValidate
      className={className}
      onChange={() => setDirty(true)}
      onSubmit={(event) => {
        event.preventDefault()
        submit()
      }}
    >
      {children(errors, () => setDirty(true))}
      {asksCode && (
        <Field
          label="Code"
          name="code"
          autoComplete="one-time-code"
          autoCapitalize="none"
          spellCheck={false}
          error={errors.code}
          hint="This change needs your second step: the code from your authenticator app, or a backup code."
        />
      )}
      {wrong && <Warning>{wrong.message}</Warning>}
      {wrong && renderMore?.(wrong)}
      <div className="flex flex-wrap items-center gap-frame">
        <Button type="submit" look={quiet ? 'quiet' : 'main-on-paper'} wide={wide} busy={send.isPending && busy}>
          {save}
        </Button>
        {beside}
        <span role="status">{send.isSuccess && !dirty && saved}</span>
      </div>
    </form>
  )
}
