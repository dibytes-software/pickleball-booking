import { queryOptions, useQueryClient } from '@tanstack/react-query'
import type { Settings, SetupStep } from '@/lib/api'
import { api } from '@/lib/http'

export const settingsQuery = queryOptions({
  queryKey: ['settings'],
  queryFn: () => api<Settings>('/api/staff/settings'),
  staleTime: 60_000,
})

/** Every change answers with all settings. Whoever shows the venue or its missing steps asks again. */
export function useSettingsSaved() {
  const client = useQueryClient()
  return (settings: Settings) => {
    client.setQueryData(settingsQuery.queryKey, settings)
    void client.invalidateQueries({ predicate: ({ queryKey }) => queryKey[0] === 'venue' || queryKey[0] === 'me' })
  }
}

export type PartProps = {
  settings: Settings
  /** In the setup: leads to the next step. Then the main button says "Continue". */
  next?: () => void
  /** In the setup: the server has all it needs for this step. */
  done?: boolean
}

/** The steps of the first day, in their order. The settings show the same parts. */
export const STEPS: { step: SetupStep; name: string }[] = [
  { step: 'venue', name: 'Venue and tax' },
  { step: 'certificate', name: 'BIR certificate' },
  { step: 'courts', name: 'Courts' },
  { step: 'opening_hours', name: 'Opening hours' },
  { step: 'prices', name: 'Prices' },
  { step: 'accounts', name: 'Payment accounts' },
  { step: 'staff', name: 'Staff' },
]
export const stepName = (step: SetupStep) => STEPS.find((one) => one.step === step)?.name ?? step
