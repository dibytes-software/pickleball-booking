import { z } from 'zod'
import type { VenueDetails } from '@/lib/api'
import { between, email, plain } from '@/lib/fields'
import { Field } from '@/ui/Field'
import { PartForm } from './PartForm'
import { pictureId, PictureField } from './PictureField'
import type { PartProps } from './settings'

const address = between(5, 200, 'Type the address, 5 to 200 characters.')
const VENUE = z.object({
  trade_name: between(2, 80, 'Type the name, 2 to 80 characters.'),
  public_address: address,
  phone: z
    .string()
    .trim()
    .regex(/^[\d +()-]{7,30}$/, 'Type a phone number with 7 to 15 digits, such as 0917 123 4567.'),
  email,
  how_to_complain: between(5, 300, 'Say how to complain, in 5 to 300 characters.'),
  photo_id: pictureId,
  registered_name: between(2, 120, 'Type the registered name, 2 to 120 characters.'),
  registered_address: address,
  tin: z
    .string()
    .transform(plain)
    .pipe(z.string().regex(/^\d{9}$/, 'Type the first 9 digits of the TIN.')),
  branch_code: z
    .string()
    .trim()
    .regex(/^\d{3,5}$/, 'Type the branch code, 3 to 5 digits, such as 00000.'),
})

/** What players read about the venue, and what stands on its invoices. */
export function Venue({ settings, next, done }: PartProps) {
  const now: Partial<VenueDetails> = settings.venue ?? {}
  return (
    <PartForm
      schema={VENUE}
      next={next}
      done={done}
      request={(typed) => ({
        path: '/api/staff/settings/venue',
        method: 'PUT',
        body: { ...typed, certificate_picture_id: now.certificate_picture_id ?? null } satisfies VenueDetails,
      })}
    >
      {(errors, touch) => (
        <div className="halves">
          <div className="grid content-start gap-frame">
            <h3 className="sub">What players see</h3>
            <Field label="Name of the venue" name="trade_name" defaultValue={now.trade_name} error={errors.trade_name} />
            <Field label="Address" name="public_address" defaultValue={now.public_address} error={errors.public_address} />
            <Field label="Phone" name="phone" type="tel" defaultValue={now.phone} error={errors.phone} />
            <Field label="Email" name="email" type="email" defaultValue={now.email} error={errors.email} hint="Players answer our emails to this address." />
            <Field as="textarea" label="How to complain" name="how_to_complain" defaultValue={now.how_to_complain} error={errors.how_to_complain} />
            <PictureField label={now.photo_id ? 'Choose another photo of the courts' : 'Add a photo of the courts'} name="photo_id" use="photo" saved={now.photo_id ?? null} alt="Photo of the courts" error={errors.photo_id} touch={touch} />
          </div>
          <div className="grid content-start gap-frame">
            <h3 className="sub">What stands on invoices</h3>
            <Field label="Registered name" name="registered_name" defaultValue={now.registered_name} error={errors.registered_name} hint="As on your BIR certificate of registration." />
            <Field label="Registered address" name="registered_address" defaultValue={now.registered_address} error={errors.registered_address} />
            <Field label="TIN, first 9 digits" name="tin" inputMode="numeric" defaultValue={now.tin} error={errors.tin} />
            <Field label="Branch code" name="branch_code" inputMode="numeric" defaultValue={now.branch_code} error={errors.branch_code} hint="The last digits of the TIN. 00000 is the head office." />
            <p className="small">Invoices that exist keep the details they were made with.</p>
          </div>
        </div>
      )}
    </PartForm>
  )
}
