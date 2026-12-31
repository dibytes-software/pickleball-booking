import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { z } from 'zod'
import type { ApproveRequest, PaymentRecord, RejectReason, RejectRequest } from '@/lib/api'
import * as fields from '@/lib/fields'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Field, useForm } from '@/ui/Field'
import { Off, Warning } from '@/ui/states'
import { useTyped } from '../LeaveGuard'
import { Reused } from '../Reused'
import { paymentQuery } from './queries'
import { REJECT } from './words'

/** What the desk says about the last decision. "late": somebody else was first, and the server's sentence says who. */
export type Said = { what: 'approved' | 'rejected'; extra?: boolean } | { what: 'late'; sentence: string }

type Props = { record: PaymentRecord; off: boolean; onDecided: (record: PaymentRecord, said: Said) => void }

/** The clerk says what arrived. Nothing is ever approved by itself. */
export function Decide(props: Props) {
  const [rejecting, setRejecting] = useState(false)
  // The next payment opens by itself, and its button stands where the last one was. A double press would approve that one
  // too, unseen, so in its first second nobody can.
  const [seen, setSeen] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setSeen(true), 1000)
    return () => clearTimeout(timer)
  }, [])
  return rejecting ? <Reject {...props} onBack={() => setRejecting(false)} /> : <Approve {...props} seen={seen} onReject={() => setRejecting(true)} />
}

function useDecision({ onDecided, record }: Props, mark: (wrong: Record<string, string>) => void, said: (body: unknown) => Said) {
  const client = useQueryClient()
  return useSend<PaymentRecord>({
    onSuccess: (decided, { body }) => onDecided(decided, said(body)),
    onError: (error) => {
      mark(error.fields)
      if (error.code !== 'decided') return
      const decided = error.data as PaymentRecord
      client.setQueryData(paymentQuery(record.id).queryKey, decided)
      onDecided(decided, { what: 'late', sentence: error.message })
    },
  })
}

const approval = (reused: boolean) =>
  z.object({
    amount_arrived: fields.amount,
    reuse_reason: reused ? fields.reason : fields.reason.optional(),
  })

const APPROVE = 'Money arrived, approve'

function Approve({ onReject, seen, ...props }: Props & { onReject: () => void; seen: boolean }) {
  const { record, off } = props
  const form = useForm(approval(record.used_before.length > 0))
  const typed = useTyped()
  const send = useDecision(props, form.mark, (body) => ({
    what: 'approved',
    extra: Number((body as ApproveRequest).amount_arrived) > Number(record.amount_due),
  }))
  return (
    <form
      {...typed}
      ref={form.ref}
      noValidate
      className="decide"
      onSubmit={(event) => {
        event.preventDefault()
        const body = form.read()
        if (body) send.mutate({ path: `/api/staff/payments/${record.id}/approve`, body: body satisfies ApproveRequest })
      }}
    >
      <Reused used={record.used_before} error={form.errors.reuse_reason} />
      {send.error && Object.keys(send.error.fields).length === 0 && <Warning>{send.error.message}</Warning>}
      {off && <Off />}
      <div className="approve">
        <Field label="What arrived" name="amount_arrived" inputMode="decimal" autoComplete="off" defaultValue={record.amount_due} error={form.errors.amount_arrived} />
        <Button type="submit" look="main" disabled={off} busy={send.isPending ? 'Approving' : !seen && APPROVE}>
          {APPROVE}
        </Button>
        <Button disabled={off || send.isPending} onClick={onReject}>
          Reject with a reason
        </Button>
      </div>
    </form>
  )
}

const rejection = z
  .object({
    reason: z.enum(['no_money', 'wrong_amount', 'number_not_found', 'used_before', 'other'], 'Choose the reason. The player reads it.'),
    note: fields.reason.optional(),
    amount_arrived: fields.amount.optional(),
  })
  .transform(({ amount_arrived = '0.00', ...rest }) => ({ ...rest, amount_arrived }))

function Reject({ onBack, ...props }: Props & { onBack: () => void }) {
  const { record, off } = props
  const [why, setWhy] = useState<RejectReason | ''>('')
  const form = useForm(rejection)
  const typed = useTyped()
  const send = useDecision(props, form.mark, () => ({ what: 'rejected' }))
  useEffect(() => form.ref.current?.querySelector('select')?.focus(), [form.ref])
  const { name } = record.booking
  return (
    <form
      {...typed}
      ref={form.ref}
      noValidate
      className="decide"
      onSubmit={(event) => {
        event.preventDefault()
        const body = form.read()
        if (body) send.mutate({ path: `/api/staff/payments/${record.id}/reject`, body: body satisfies RejectRequest })
      }}
    >
      <div className="typed">
        <Field as="select" label="Why it is rejected" name="reason" value={why} onChange={(event) => setWhy(event.target.value as RejectReason)} error={form.errors.reason}>
          <option value="">Choose a reason</option>
          {Object.entries(REJECT).map(([reason, { pick }]) => (
            <option key={reason} value={reason}>
              {pick}
            </option>
          ))}
        </Field>
        {why && why !== 'no_money' && (
          <Field
            key={why}
            label="Amount that arrived"
            name="amount_arrived"
            inputMode="decimal"
            autoComplete="off"
            defaultValue={why === 'wrong_amount' ? '' : '0.00'}
            error={form.errors.amount_arrived}
          />
        )}
      </div>
      {why === 'other' && <Field label={`What ${name} reads`} name="note" autoComplete="off" error={form.errors.note} />}
      {why && why !== 'other' && (
        <p>
          {name} reads: <b>{REJECT[why].reads}</b>.
        </p>
      )}
      <p className="small">The hours are free again at once. Money that arrived goes on To settle. A wrong rejection can be taken back.</p>
      {send.error && Object.keys(send.error.fields).length === 0 && <Warning>{send.error.message}</Warning>}
      {off && <Off />}
      <div className="act">
        <Button type="submit" look="main" disabled={off} busy={send.isPending && 'Rejecting'}>
          Reject and tell the player
        </Button>
        <Button onClick={onBack}>Back</Button>
      </div>
    </form>
  )
}
