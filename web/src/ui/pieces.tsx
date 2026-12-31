import type { ComponentProps, ReactNode } from 'react'
import { grouped } from '@/lib/format'
import { cn } from '@/lib/utils'

/** A piece of stock on the felt. green: what matters most. navy: what goes with it. cream: to read or write at length.
 *  Never a card inside a card: use space, a <hr className="bz-rule"/> or a <fieldset>. */
export function Card({ on = 'green', as: Tag = 'section', className, ...rest }: ComponentProps<'section'> & {
  on?: 'green' | 'navy' | 'cream'
  as?: 'section' | 'article' | 'aside'
}) {
  return <Tag className={cn('bz-card', `bz-${on}`, className)} {...rest} />
}

/** A phone number, to press. */
export const Call = ({ number }: { number: string }) => (
  <a className="bz-link whitespace-nowrap" href={`tel:${number.replace(/\s/g, '')}`}>
    {grouped(number)}
  </a>
)

/** Three to seven figures, each led to by a line of dots. */
export const Ledger = ({ lines }: { lines: [name: string, figure: ReactNode][] }) => (
  <dl className="bz-ledger">
    {lines.map(([name, figure]) => (
      <div key={name}>
        <dt>{name}</dt>
        <dd>{figure}</dd>
      </div>
    ))}
  </dl>
)

/** The one message that counts. One to a view. */
export const Letter = ({ children, className }: { children: ReactNode; className?: string }) => (
  <article className="bz-letter bz-gold">
    <figure className={cn('bz-cream letter-paper middle', className)}>{children}</figure>
  </article>
)

/** Something is on its way. With `letter`, a closed letter stands in it. */
export function Envelope({ letter, children }: { letter?: ReactNode; children: ReactNode }) {
  if (!letter) return <div className="bz-envelope bz-navy under-letter middle">{children}</div>
  return (
    <div className="in-envelope">
      <Letter>
        <span className="wordmark">{letter}</span>
      </Letter>
      <div className="bz-envelope bz-navy middle">{children}</div>
    </div>
  )
}

/** A state in a list, in words: "Urgent, 14 min". */
export const Mark = ({ children }: { children: ReactNode }) => <span className="mark">{children}</span>

/** A list on cream. `children` are <thead> and <tbody>; give cells with figures className="num". */
export const Table = ({ caption, children }: { caption: string; children: ReactNode }) => (
  // the box scrolls sideways, never the page, so the keyboard has to reach it
  // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
  <section className="bz-card bz-cream sheet" aria-label={caption} tabIndex={0}>
    <table>
      <caption className="sr-only">{caption}</caption>
      {children}
    </table>
  </section>
)
