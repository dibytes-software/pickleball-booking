import { z } from 'zod'
import type { BookingRecord, PaperNumberRequest } from '@/lib/api'
import { serverNow } from '@/lib/clock'
import * as fields from '@/lib/fields'
import { dayOf } from '@/lib/format'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Field, useForm } from '@/ui/Field'
import { useChanged } from '../record/queries'

const NUMBER = z.object({ number: fields.paperNumber })

/** Before the BIR permit, right after an approval: that is when the paper invoice is written. It can wait: the list on
 *  Money has every booking without a number. */
export function PaperNumber({ code, off }: { code: string; off: boolean }) {
  const form = useForm(NUMBER)
  const send = useSend<BookingRecord>({
    onSuccess: useChanged(),
    onError: ({ fields: wrong, message }) => form.mark({ number: wrong.number ?? wrong.date ?? message }),
  })
  if (send.data) return <p>Paper invoice {send.data.paper_number} belongs to this booking now.</p>
  return (
    <form
      ref={form.ref}
      noValidate
      className="paper"
      onSubmit={(event) => {
        event.preventDefault()
        const typed = form.read()
        const body: PaperNumberRequest | null = typed && { ...typed, date: dayOf(serverNow()) }
        if (body) send.mutate({ path: `/api/staff/bookings/${code}/paper-number`, body })
      }}
    >
      <Field label="Number on the paper invoice, now or later" name="number" autoComplete="off" error={form.errors.number} />
      <Button type="submit" disabled={off} busy={send.isPending && 'Saving'}>
        Save number
      </Button>
    </form>
  )
}
