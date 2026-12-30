import { z } from 'zod'
import type { Id, VenueDetails } from '@/lib/api'
import { PartForm } from './PartForm'
import { pictureId, PictureField } from './PictureField'
import type { PartProps } from './settings'

const CERTIFICATE = z.object({
  certificate_picture_id: pictureId.refine((id): id is Id => id !== null, 'Add the picture of your certificate.'),
})

/** The BIR certificate of registration, which players can open on the page about the venue. */
export function Certificate({ settings, next, done }: PartProps) {
  const { venue } = settings
  if (!venue) return <p>Save the venue and its tax details first. The certificate belongs to them.</p>
  return (
    <PartForm
      schema={CERTIFICATE}
      next={next}
      done={done}
      request={(typed) => ({ path: '/api/staff/settings/venue', method: 'PUT', body: { ...venue, ...typed } satisfies VenueDetails })}
    >
      {(errors, touch) => (
        <>
          <p>A photo or a scan of your BIR certificate of registration. Players can open it on the page about the venue, so its small print has to be readable.</p>
          <PictureField
            label={venue.certificate_picture_id ? 'Choose another picture' : 'Add the picture'}
            name="certificate_picture_id"
            use="certificate"
            saved={venue.certificate_picture_id}
            alt="BIR certificate of registration"
            error={errors.certificate_picture_id}
            touch={touch}
          />
        </>
      )}
    </PartForm>
  )
}
