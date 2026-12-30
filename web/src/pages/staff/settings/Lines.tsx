import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Button } from '@/ui/Button'
import type { PartProps } from './settings'

/** A list that is changed one line at a time: the open line shows its form in its place. Courts, accounts and staff. */
export function Lines<Item extends { id: number }>({ items, nameOf, renderLine, add, renderForm, next }: {
  items: Item[]
  nameOf: (item: Item) => string
  renderLine: (item: Item) => ReactNode
  /** The quiet button for one more, such as "Add a court". */
  add: string
  /** Without an item: for a new one. `close` ends it and says what happened. */
  renderForm: (item: Item | undefined, close: (said?: string) => void) => ReactNode
  next: PartProps['next']
}) {
  const [open, setOpen] = useState<number | 'new' | null>(items.length === 0 ? 'new' : null)
  const [said, setSaid] = useState('')
  const box = useRef<HTMLDivElement>(null)
  const before = useRef(open)
  useEffect(() => {
    if (before.current === open) return
    // into the form that has just opened, or back to the button that had opened it
    const target = open === null ? `[data-line="${before.current}"]` : '[data-open] :is(input, select, textarea)'
    box.current?.querySelector<HTMLElement>(target)?.focus()
    before.current = open
  }, [open])
  const show = (what: number | 'new') => {
    setSaid('')
    setOpen(what)
  }
  const close = (words = '') => {
    setSaid(words)
    setOpen(null)
  }
  return (
    <div ref={box} className="grid gap-frame">
      <ul className="lines">
        {items.map((item) => (
          <li key={item.id} data-open={open === item.id || undefined}>
            {open === item.id ? (
              renderForm(item, close)
            ) : (
              <div className="line-up">
                <div className="min-w-0">{renderLine(item)}</div>
                {/* one form at a time, so that nothing typed is lost */}
                {open === null && (
                  <Button data-line={item.id} aria-label={`Change ${nameOf(item)}`} onClick={() => show(item.id)}>
                    Change
                  </Button>
                )}
              </div>
            )}
          </li>
        ))}
      </ul>
      {open === 'new' && <div data-open>{renderForm(undefined, close)}</div>}
      <p role="status" className="empty:hidden">
        {said}
      </p>
      {open === null && (
        <div className="flex flex-wrap gap-frame">
          <Button data-line="new" onClick={() => show('new')}>
            {add}
          </Button>
          {next && (
            <Button look="main-on-paper" onClick={next}>
              Continue
            </Button>
          )}
        </div>
      )}
    </div>
  )
}

/** Ends a form of a line without saving. For the first line of an empty list there is nothing to go back to. */
export const CancelButton = ({ close }: { close: () => void }) => <Button onClick={close}>Cancel</Button>
