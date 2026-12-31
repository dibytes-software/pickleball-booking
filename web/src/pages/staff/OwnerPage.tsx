import type { ComponentProps } from 'react'
import { Link, useLocation } from 'react-router'
import '@/styles/owner.css'
import { Button } from '@/ui/Button'
import { Message } from '@/ui/states'
import { StaffPage, useMe } from './Layout'

/** A page that only the owner opens. The server decides that; this only spares a clerk a page full of refusals. */
export function OwnerPage({ children, ...page }: ComponentProps<typeof StaffPage>) {
  const me = useMe()
  const { pathname } = useLocation()
  return (
    <StaffPage {...page} inSettings>
      {me.role === 'owner' ? (
        <>
          {!/settings|setup/.test(pathname) && (
            <Link to="/staff/settings" className="bz-link no-print justify-self-start py-frame">
              All settings
            </Link>
          )}
          {children}
        </>
      ) : (
        <Message title="Only the owner can open this page" first>
          <p>Ask the owner if something here has to change.</p>
          <Button asChild look="main-on-paper" className="justify-self-start">
            <Link to="/staff">Go to the desk</Link>
          </Button>
        </Message>
      )}
    </StaffPage>
  )
}
