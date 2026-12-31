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

/** For a form: <form {...useTyped()}>. From the first change on, leaving it would lose something. */
export function useTyped() {
  const [typed, setTyped] = useState(false)
  useUnsaved(typed)
  return { onChange: () => setTyped(true) }
}

/** The `state` of a way on that needs no question: it was saved, or somebody pressed "Cancel". */
export const SURE = { sure: true }

/** Asks before unsaved entries are left behind, once for the whole page: the router knows only one such question. */
export function LeaveGuard({ keepsParts, children }: {
  /** True when another ?part of the same page loses nothing, because all of them stay as they are. A function says it for
   *  one address. */
  keepsParts?: boolean | ((next: URLSearchParams) => boolean)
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
  const keeps = (search: string) => (typeof keepsParts === 'function' ? keepsParts(new URLSearchParams(search)) : keepsParts)
  const blocker = useBlocker(({ currentLocation: here, nextLocation: next, historyAction }) => {
    const sure = historyAction !== 'POP' && (next.state as Partial<typeof SURE> | null)?.sure // the way back keeps old states
    return unsaved && !sure && (here.pathname !== next.pathname || (here.search !== next.search && !keeps(next.search)))
  })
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
        <Dialog title="Leave without saving?" onClose={() => blocker.reset()}>
          <p>What you typed here is not saved yet.</p>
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
