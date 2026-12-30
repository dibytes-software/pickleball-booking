import type { UseQueryResult } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import { toServerTime } from '@/lib/clock'
import { time } from '@/lib/format'
import { Button } from './Button'
import { Card } from './pieces'

/** Next to buttons that change something, while `query.isRefetchError`. */
export const Off = () => <p className="small">These buttons are off until the connection is back.</p>

/** The card lies there blank, in its colour, until its content is here. */
export const Loading = ({ on }: { on?: 'green' | 'navy' | 'cream' }) => (
  <Card on={on} className="blank" aria-busy="true">
    <p role="status" className="sr-only">
      Loading
    </p>
  </Card>
)

/** Nothing here, or something did not work: what happened, the next step, and one button for it. */
export const Message = ({ title, first, on = 'cream', children }: {
  title: string
  /** True when it is the only thing on the page: then its heading is the page's h1. */
  first?: boolean
  on?: 'green' | 'navy' | 'cream'
  children: ReactNode
}) => {
  const Heading = first ? 'h1' : 'h2'
  return (
    <Card on={on}>
      <Heading className="heading">{title}</Heading>
      {children}
    </Card>
  )
}

/** For a query that brought nothing: says why and tries again. `quiet` where the page has another main button. */
export const Problem = ({ query, first, quiet }: { query: UseQueryResult<unknown>; first?: boolean; quiet?: boolean }) => (
  <Message title="We could not load this" first={first}>
    <p role="alert">{query.error?.message}</p>
    <Button look={quiet ? 'quiet' : 'main-on-paper'} busy={query.isFetching && 'Trying again'} onClick={() => query.refetch()}>
      Try again
    </Button>
  </Message>
)

/** What went wrong with the last press, next to the button that was pressed. */
export const Warning = ({ children }: { children: ReactNode }) => (
  <p role="alert" className="warn">
    {children}
  </p>
)

/** For a list that is still shown but no longer fresh. Buttons that change something are off meanwhile. */
export function Stale({ query }: { query: UseQueryResult<unknown> }) {
  if (!query.isRefetchError || !query.error) return null
  return (
    <p role="status" className="warn">
      {query.error.status === 0 ? 'No connection.' : 'We could not refresh this.'} Last updated {time(toServerTime(query.dataUpdatedAt))}.
    </p>
  )
}
