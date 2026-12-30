import { useEffect, useRef, type ReactNode } from 'react'
import type { z } from 'zod'
import type { BookingRecord } from '@/lib/api'
import type { ApiError } from '@/lib/http'
import { useSend, type Sending } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Panel } from '@/ui/Dialog'
import { useForm } from '@/ui/Field'
import { Warning } from '@/ui/states'
import { useChanged } from './queries'

/** What every panel about a booking gets. `onDone` takes one sentence that says what has happened. */
export type ActProps = { record: BookingRecord; off: boolean; onDone: (said: string) => void; onClose: () => void }

/** A panel that changes one thing about a booking: it reads the form, sends it, and marks what the server finds wrong. */
export function Act<Schema extends z.ZodType>({ title, schema, request, said, button, busy, ready = true, off, onDone, onRefused, onClose, children }: {
  title: string
  schema: Schema
  /** What to send for what was typed; null when something is still missing. */
  request: (typed: z.output<Schema>) => Sending | null
  /** The sentence for `onDone`. An action on To settle answers nothing. */
  said: (record?: BookingRecord) => string
  /** The button names the result. */
  button: string
  busy: string
  ready?: boolean
  off: boolean
  onDone: (said: string) => void
  onRefused?: (error: ApiError) => void
  onClose: () => void
  children: (errors: Record<string, string>) => ReactNode
}) {
  const form = useForm(schema)
  const changed = useChanged()
  const send = useSend<BookingRecord | undefined>({
    onSuccess: (record) => {
      changed(record)
      onDone(said(record))
    },
    onError: (error) => {
      if (error.code === 'settled') {
        // somebody else was faster: the entry leaves the list, so the sentence has to stand outside this panel
        changed()
        return onDone(error.message)
      }
      form.mark(error.fields)
      onRefused?.(error)
    },
  })
  const submit = () => {
    const typed = form.read()
    const sending = typed && request(typed)
    if (sending) send.mutate(sending)
  }
  return (
    <Panel title={title} form={form.ref} onClose={onClose} onSubmit={submit}>
      {children(form.errors)}
      {send.error && !['check_fields', 'settled'].includes(send.error.code) && <Warning>{send.error.message}</Warning>}
      {off && <p className="small">This is off until the connection is back.</p>}
      <Button type="submit" look="main-on-paper" wide disabled={off || !ready} busy={send.isPending && busy}>
        {button}
      </Button>
      <Button wide onClick={onClose}>
        Cancel
      </Button>
    </Panel>
  )
}

/** A button that changes something at once, because it can be taken back. Give it a new `key` after every change of the
 *  booking: a second press on purpose must count as a new one. */
export function Press({ path, said, busy, off, onDone, children }: {
  path: string
  said: string
  busy: string
  off: boolean
  onDone: (said: string) => void
  children: ReactNode
}) {
  const changed = useChanged()
  const send = useSend<BookingRecord>({
    onSuccess: (record) => {
      changed(record)
      onDone(said)
    },
  })
  return (
    <>
      <Button disabled={off} busy={send.isPending && busy} onClick={() => send.mutate({ path })}>
        {children}
      </Button>
      {send.error && <Warning>{send.error.message}</Warning>}
    </>
  )
}

/** A page whose work happens in a panel: beside it on the counter's screen, in its place on a phone. Afterwards the focus
 *  goes to the sentence about what was done, or back to the button with `data-opens` that opened the panel. `said` is a new
 *  object each time, so that the same sentence twice in a row takes the focus twice. */
export function Work({ open, panel, said, children }: { open?: string; panel: ReactNode; said?: { text: string }; children: ReactNode }) {
  const root = useRef<HTMLDivElement>(null)
  const before = useRef(open)
  useEffect(() => {
    const was = before.current
    before.current = open
    if (said) root.current?.querySelector<HTMLElement>('.done')?.focus()
    else if (was && !open) root.current?.querySelector<HTMLElement>(`[data-opens="${CSS.escape(was)}"]`)?.focus()
  }, [open, said])
  return (
    <div className="work" ref={root}>
      <div>
        {said && (
          <p className="warn done" tabIndex={-1}>
            {said.text}
          </p>
        )}
        {children}
      </div>
      {panel}
    </div>
  )
}
