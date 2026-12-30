import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import { venueQuery } from '@/lib/queries'
import { Page, TestCopy } from '@/ui/Page'

/** A page that stands before the sign-in. A new title is a new page: the focus goes to it. */
export function Entrance({ title, beside, children }: { title: string; beside?: ReactNode; children: ReactNode }) {
  const venue = useQuery(venueQuery)
  const bar = (
    <header className="bar">
      <span className="wordmark bz-foil">{venue.data?.trade_name}</span>
      {beside}
    </header>
  )
  return (
    <>
      {venue.data?.test_copy && <TestCopy />}
      <Page key={title} title={title} bar={bar}>
        <h1 className="title">{title}</h1>
        {children}
      </Page>
    </>
  )
}
