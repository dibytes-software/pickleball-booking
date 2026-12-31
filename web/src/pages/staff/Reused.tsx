import { useEffect, useId, useRef } from 'react'
import { Link } from 'react-router'
import type { PaymentRecord } from '@/lib/api'
import { serverNow } from '@/lib/clock'
import { Field } from '@/ui/Field'
import { reuse } from './desk/words'

export type Used = PaymentRecord['used_before']

/** The proof of this payment was used before: where, and the field `reuse_reason` for whoever takes it anyway. `asked`:
 *  the server has just refused without a reason, so the cursor goes to the field, and a screen reader hears why. */
export function Reused({ used, error, asked }: { used: Used; error?: string; asked?: boolean }) {
  const id = useId()
  const box = useRef<HTMLFieldSetElement>(null)
  const shown = used.length > 0
  useEffect(() => {
    if (asked && shown) box.current?.querySelector('input')?.focus()
  }, [asked, shown])
  if (!shown) return null
  const before = reuse(used, serverNow())
  return (
    <fieldset ref={box} className="warn reused" aria-labelledby={id}>
      <div id={id}>
        {before.slice(0, 3).map(({ code, sentence }) => (
          <p key={code}>
            <b>{sentence}</b>{' '}
            <span className="small">
              Booking{' '}
              <Link to={`/staff/bookings/${code}`} className="bz-link">
                {code}
              </Link>
              .
            </span>
          </p>
        ))}
        {before.length > 3 && <p className="small">And {before.length - 3} more.</p>}
      </div>
      <Field label="To approve anyway, write why" name="reuse_reason" autoComplete="off" error={error} />
    </fieldset>
  )
}
