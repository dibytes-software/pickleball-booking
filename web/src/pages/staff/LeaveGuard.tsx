import { createContext, use, useCallback, useEffect, useId, useState, type ReactNode } from 'react'
import { useBlocker } from 'react-router'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'

const Report = createContext<(id: string, unsaved: boolean) => void>(() => {})

/** Tells the LeaveGuard around it that leaving now would lose something. */
export function useUnsaved(unsaved: boolean) {
  const id = useId()
  const report = use(Report)
  useEffect(() => {
    report(id, unsaved)
    return () => report(id, false)
  }, [report, id, unsaved])
}

/** Asks before unsaved entries are left behind, once for the whole page: the router knows only one such question. */
export function LeaveGuard({ title = 'Leave without saving?', why = 'What you typed here is not saved yet.', keepsParts, children }: {
  title?: string
  why?: string
  /** True when another ?part of the same page loses nothing, because all of them stay as they are. */
  keepsParts?: boolean
  children: ReactNode
}) {
  const [open, setOpen] = useState<readonly string[]>([])
  const report = useCallback(
    (id: string, unsaved: boolean) =>
      setOpen((before) => {
        if (before.includes(id) === unsaved) return before
        return unsaved ? [...before, id] : before.filter((other) => other !== id)
      }),
    [],
  )
  const unsaved = open.length > 0
  const blocker = useBlocker(
    ({ currentLocation: here, nextLocation: next }) =>
      unsaved && (here.pathname !== next.pathname || (!keepsParts && here.search !== next.search)),
  )
  useEffect(() => {
    if (!unsaved) return
    const ask = (event: BeforeUnloadEvent) => event.preventDefault()
    addEventListener('beforeunload', ask)
    return () => removeEventListener('beforeunload', ask)
  }, [unsaved])
  return (
    <Report value={report}>
      {children}
      {blocker.state === 'blocked' && (
        <Dialog title={title} onClose={() => blocker.reset()}>
          <p>{why}</p>
          <div className="flex flex-wrap gap-frame">
            <Button look="main-on-paper" onClick={() => blocker.reset()}>
              Stay here
            </Button>
            <Button onClick={() => blocker.proceed()}>Leave</Button>
          </div>
        </Dialog>
      )}
    </Report>
  )
}
