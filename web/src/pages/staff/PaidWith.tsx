import type { Method } from '@/lib/api'
import { METHODS } from '@/lib/format'
import { Choice } from '@/ui/Choice'
import { Field } from '@/ui/Field'

const OPTIONS = Object.entries(METHODS).map(([value, text]) => ({ value: value as Method, text }))

/** How money changed hands. Everything but cash has a reference number, `reference_number` in the form. */
export const PaidWith = ({ label = 'Paid with', method, onMethod, onNumber, error }: {
  label?: string
  method: Method
  onMethod: (method: Method) => void
  /** Somebody types another reference number. */
  onNumber?: () => void
  error?: string
}) => (
  <>
    <div className="grid gap-2">
      <span className="label" aria-hidden="true">
        {label}
      </span>
      <Choice name="method" label={label} value={method} onChange={onMethod} options={OPTIONS} />
    </div>
    {method !== 'cash' && <Field label="Reference number" name="reference_number" autoComplete="off" onChange={onNumber} error={error} />}
  </>
)
