import { useEffect, useRef, type ReactNode } from 'react'

/** The grain of the materials weighs 200 KB and is only beauty, so it waits until the page and its photo are there. */
async function layTextures() {
  await Promise.allSettled([...document.images].map((image) => image.decode()))
  // a decoded photo still needs a moment until it is on the screen
  setTimeout(() => document.documentElement.classList.add('textures'), 100)
}

let firstPage = true

/** The shell of every page. The page itself brings exactly one <h1>: class "title", or "heading" when its main piece
 *  carries it. After a change of page the focus goes there, so that a screen reader starts to read. */
export function Page({ title, ready = true, className = 'player', bar, foot, children }: {
  /** For the browser's tab. */
  title: string
  /** False while the main content is on its way. */
  ready?: boolean
  /** "player": one column of 480 pixels. "staff": the whole width. */
  className?: string
  bar?: ReactNode
  foot?: ReactNode
  children: ReactNode
}) {
  const main = useRef<HTMLElement>(null)
  useEffect(() => {
    if (!firstPage) {
      const start = main.current?.querySelector('h1') ?? main.current
      if (start) start.tabIndex = -1
      start?.focus({ preventScroll: true })
    }
    firstPage = false
  }, [])
  useEffect(() => {
    document.title = title
  }, [title])
  useEffect(() => {
    if (ready) void layTextures()
  }, [ready])
  return (
    <div className={className}>
      {bar}
      <main ref={main} className="grid gap-frame">
        {children}
      </main>
      {foot}
    </div>
  )
}

/** Shown on every page of the copy that is only for trying things out. */
export const TestCopy = () => (
  <aside className="test-copy" aria-label="Test copy">
    Test copy. Nothing you do here is real.
  </aside>
)
