import { Slot } from '@radix-ui/react-slot'
import { useEffect, useState, type ComponentProps, type MouseEvent } from 'react'
import { cn } from '@/lib/utils'

/** main: gold, on felt, green and navy. main-on-paper: green, on cream. One of the two, once in a view.
 *  second: navy, on green. up: face up, for what is chosen (Choice does this). quiet: only the edge. */
const LOOKS = { main: 'bz-gold', 'main-on-paper': 'bz-green', second: 'bz-navy', up: 'bz-cream', quiet: '' }

export type ButtonProps = ComponentProps<'button'> & {
  look?: keyof typeof LOOKS
  /** Full width of the card, for the main button of a player's page. */
  wide?: boolean
  /** What it says while the server works, such as "Holding your court". Presses do nothing meanwhile. */
  busy?: string | false
  /** Puts the look on the child instead, for a link to another page: <Button asChild><Link to="/">…</Link></Button> */
  asChild?: boolean
}

/** A button that is `disabled` says nearby why it is off. */
export function Button({ look = 'quiet', wide, busy, asChild, className, onClick, children, ...rest }: ButtonProps) {
  const main = look === 'main' || look === 'main-on-paper'
  const shared = { className: cn('bz-btn', LOOKS[look], wide && 'wide', className), 'data-primary': main || undefined }
  if (asChild) return <Slot {...shared} onClick={onClick} {...rest}>{children}</Slot>
  const press = (event: MouseEvent<HTMLButtonElement>) => (busy ? event.preventDefault() : onClick?.(event))
  return (
    <button type="button" {...shared} aria-disabled={busy ? true : undefined} onClick={press} {...rest}>
      {busy || children}
    </button>
  )
}

/** Copies `value` and says "Copied" for 2 seconds, also to a screen reader. `what` completes "Copy the …". */
export function CopyButton({ value, what }: { value: string; what: string }) {
  const [said, setSaid] = useState<'' | 'Copied' | 'Not copied'>('')
  useEffect(() => {
    if (!said) return
    const timer = setTimeout(() => setSaid(''), 2000)
    return () => clearTimeout(timer)
  }, [said])
  const copy = () => navigator.clipboard.writeText(value).then(() => setSaid('Copied'), () => setSaid('Not copied'))
  return (
    <>
      <Button look="second" onClick={copy} aria-label={said ? undefined : `Copy the ${what}`}>
        {said || 'Copy'}
      </Button>
      <span role="status" className="sr-only">
        {said && `${said}: ${what}`}
      </span>
    </>
  )
}
