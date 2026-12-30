import { useState } from 'react'
import { z } from 'zod'
import type { Amounts, Company, DiscountKind, HoldRequest } from '@/lib/api'
import * as fields from '@/lib/fields'
import { DISCOUNTS, peso } from '@/lib/format'
import { Check, Field } from '@/ui/Field'
import { Ledger } from '@/ui/pieces'

// A legal discount, or a company's name on the invoice: the same two boxes for the player and for a walk-in at the desk.

export const COMPANY = {
  'company.name': fields.companyName.optional(),
  'company.address': fields.companyAddress.optional(),
  'company.tin': fields.tin.optional(),
}
/** Put these into the form's schema; they are only there while their box is ticked. */
export const EXTRAS = {
  'discount.kind': z.enum(['senior', 'pwd', 'athlete', 'valor']).optional(),
  'discount.id_number': fields.discountId.optional(),
  ...COMPANY,
}
type Typed = z.output<z.ZodObject<typeof EXTRAS>>

export const companyOf = (typed: Pick<Typed, keyof typeof COMPANY>): HoldRequest['company'] =>
  typed['company.tin'] === undefined
    ? null
    : { name: typed['company.name'] ?? '', address: typed['company.address'] ?? '', tin: typed['company.tin'] }
/** Both parts of the request. */
export const extrasOf = (typed: Typed): Pick<HoldRequest, 'discount' | 'company'> => ({
  discount: typed['discount.kind'] ? { kind: typed['discount.kind'], id_number: typed['discount.id_number'] ?? '' } : null,
  company: companyOf(typed),
})

type Errors = Record<string, string>
const NOT_BOTH = "A booking has a discount or a company's name, not both."

export function Extras({ discount, onDiscount, errors, amounts, hint, total = 'You pay' }: {
  /** The chosen card; null while the box is not ticked. */
  discount: DiscountKind | null
  onDiscount: (kind: DiscountKind | null) => void
  errors: Errors
  /** The server's price with this discount. */
  amounts?: Amounts
  /** What to know about the card. */
  hint: string
  total?: string
}) {
  const [company, setCompany] = useState(false)
  return (
    <>
      <Check off={company && NOT_BOTH} onChange={(event) => onDiscount(event.target.checked ? 'senior' : null)}>
        Senior, PWD or athlete ID, 20% off
      </Check>
      {discount && (
        <fieldset className="grid gap-frame">
          <legend className="sr-only">Discount</legend>
          <Field as="select" label="Card" name="discount.kind" value={discount} onChange={(event) => onDiscount(event.target.value as DiscountKind)}>
            {Object.entries(DISCOUNTS).map(([value, text]) => (
              <option key={value} value={value}>
                {text}
              </option>
            ))}
          </Field>
          <Field label="ID number" name="discount.id_number" autoComplete="off" autoCapitalize="characters" error={errors['discount.id_number']} hint={hint} />
          {amounts && (
            <Ledger
              lines={[
                ['Price before VAT', peso(amounts.before_vat)],
                ['20% off', peso(amounts.discount)],
                ['VAT', Number(amounts.vat) ? peso(amounts.vat) : 'none'],
                [total, peso(amounts.total)],
              ]}
            />
          )}
        </fieldset>
      )}
      <Check off={discount !== null && NOT_BOTH} onChange={(event) => setCompany(event.target.checked)}>
        Invoice in a company's name
      </Check>
      {company && <CompanyFields errors={errors} />}
    </>
  )
}

export const CompanyFields = ({ errors, company }: { errors: Errors; company?: Company | null }) => (
  <fieldset className="grid gap-frame">
    <legend className="sr-only">Company</legend>
    <Field label="Company name" name="company.name" autoComplete="organization" defaultValue={company?.name} error={errors['company.name']} />
    <Field label="Company address" name="company.address" autoComplete="street-address" defaultValue={company?.address} error={errors['company.address']} />
    <Field label="TIN" name="company.tin" inputMode="numeric" autoComplete="off" defaultValue={company?.tin} error={errors['company.tin']} />
  </fieldset>
)
