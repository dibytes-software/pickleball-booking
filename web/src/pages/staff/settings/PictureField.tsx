import { useEffect, useState } from 'react'
import { z } from 'zod'
import type { Id } from '@/lib/api'
import { useSend } from '@/lib/send'
import { FileField } from '@/ui/Field'

const ON_ITS_WAY = 'on its way'

/** For the schema of a form with a PictureField: the picture's id, or null while there is none. */
export const pictureId = z
  .string()
  .refine((id) => id !== ON_ITS_WAY, 'The picture is still on its way. Wait a moment, then save again.')
  .transform((id): Id | null => id || null)

/** Sends a picture as soon as it is chosen. The form then carries only its id, and nothing changes before it is saved. */
export function PictureField({ label, name, use, saved, alt, error, touch }: {
  label: string
  name: string
  use: 'photo' | 'certificate' | 'account'
  /** The picture that is in use now. */
  saved: Id | null
  alt: string
  error?: string
  /** Tells the form that it has changed. */
  touch: () => void
}) {
  const [chosen, setChosen] = useState<string>()
  useEffect(() => () => void (chosen && URL.revokeObjectURL(chosen)), [chosen])
  const send = useSend<{ id: Id }>({ onSuccess: touch })
  const add = (picture: File | undefined) => {
    if (!picture) return
    const body = new FormData()
    body.set('use', use)
    body.set('picture', picture)
    setChosen(URL.createObjectURL(picture))
    send.mutate({ path: '/api/staff/settings/pictures', body })
  }
  const shown = send.isError ? undefined : chosen
  const picture = shown ?? (saved && `/api/pictures/${saved}`)
  return (
    <div className="grid gap-2">
      {picture && <img src={picture} alt={alt} className="added" />}
      <input type="hidden" name={name} value={send.isPending ? ON_ITS_WAY : (send.data?.id ?? saved ?? '')} readOnly />
      <FileField
        label={label}
        name={`${name}.file`}
        error={send.error ? (send.error.fields.picture ?? send.error.message) : error}
        onChange={(event) => add(event.target.files?.[0])}
      />
      <p role="status" className="small empty:hidden">
        {send.isPending && 'Sending the picture'}
        {send.isSuccess && 'The picture is here. It counts as soon as you save.'}
      </p>
    </div>
  )
}
