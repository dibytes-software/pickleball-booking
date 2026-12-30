import type { ComponentProps } from 'react'
import type { z } from 'zod'
import type { Settings } from '@/lib/api'
import { ChangeForm } from '../ChangeForm'
import { useSettingsSaved, type PartProps } from './settings'

type Form<Schema extends z.ZodType> = Omit<ComponentProps<typeof ChangeForm<Schema, Settings>>, 'unchanged'>

/** A ChangeForm whose answer is all settings. In the setup it goes on to the next step, also when the step is done and
 *  nothing was changed. */
export function PartForm<Schema extends z.ZodType>({ next, done, save, onSaved, ...form }: Form<Schema> & Pick<PartProps, 'next' | 'done'>) {
  const keep = useSettingsSaved()
  return (
    <ChangeForm<Schema, Settings>
      {...form}
      save={next ? 'Continue' : save}
      unchanged={done ? next : undefined}
      onSaved={(settings) => {
        keep(settings)
        onSaved?.(settings)
        next?.()
      }}
    />
  )
}
