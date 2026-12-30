import { useEffect, useRef, type ComponentType, type ReactNode } from 'react'
import type { SetupStep } from '@/lib/api'
import { Card } from '@/ui/pieces'
import { Accounts } from './Accounts'
import { Certificate } from './Certificate'
import { Courts } from './Courts'
import { OpeningHours } from './OpeningHours'
import { Prices } from './Prices'
import { Staff } from './Staff'
import { Venue } from './Venue'
import { stepName, type PartProps } from './settings'

const PARTS: Record<SetupStep, ComponentType<PartProps>> = {
  venue: Venue,
  certificate: Certificate,
  courts: Courts,
  opening_hours: OpeningHours,
  prices: Prices,
  accounts: Accounts,
  staff: Staff,
}

/** One part of the settings on its card. `above` stands over its heading. */
export function Part({ step, above, ...props }: PartProps & { step: SetupStep; above?: ReactNode }) {
  const Content = PARTS[step]
  return (
    <Card on="cream">
      {above}
      <h2 className="heading" tabIndex={-1}>
        {stepName(step)}
      </h2>
      <Content {...props} />
    </Card>
  )
}

/** After a change of the part, the focus goes to the heading of the one that is open now. */
export function useFocusOnPart<Box extends HTMLElement>(part: string | null) {
  const box = useRef<Box>(null)
  const before = useRef(part)
  useEffect(() => {
    if (before.current === part) return
    before.current = part
    const headings = [...(box.current?.querySelectorAll('h2') ?? [])]
    headings.find((heading) => heading.checkVisibility())?.focus()
  }, [part])
  return box
}
