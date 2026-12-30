import type { ReactNode } from 'react'
import { clockHour, hourOf } from '@/lib/format'
import { isFree, type Hour } from '@/lib/slots'
import { cn } from '@/lib/utils'
import { Button, type ButtonProps } from './Button'

/** One piece to choose from. The chosen one lies face up; all others keep their colour. */
export const Piece = ({ chosen, look, ...rest }: ButtonProps & { chosen: boolean }) => (
  <Button look={chosen ? 'up' : look} aria-pressed={chosen} {...rest} />
)

/** One hour of a day, with the number of free courts. While the answer is on its way it lies there blank. `started`: too
 *  late to book it here, whether or not anybody plays. */
export function HourPiece({ hour, waiting, chosen, started, onClick }: { hour: Hour; waiting: boolean; chosen: boolean; started?: boolean; onClick: () => void }) {
  const [figure, half] = clockHour(hourOf(hour.starts_at)).split(' ')
  const state = isFree(hour) ? `${hour.free_courts.length} free` : started ? 'Started' : 'Full'
  return (
    <Piece className="hour" look="second" chosen={chosen} disabled={!waiting && !isFree(hour)} aria-disabled={waiting} onClick={waiting ? undefined : onClick}>
      <b>
        {figure}
        <small>{half}</small>
      </b>
      <span>{waiting ? '\u00a0' : state}</span>
    </Piece>
  )
}

type Option<T> = { value: T; text: ReactNode; /** Full name, when the text is shorter: "Court 2" for "2". */ name?: string }

/** One of a few: days, courts, ways to pay. */
export function Choice<T extends string | number>(props: {
  /** Names the group for a screen reader, and each piece in tests: data-court="2". */
  name: string
  label: string
  options: Option<T>[]
  value: T | undefined
  onChange: (value: T) => void
  look?: ButtonProps['look']
  /** All pieces equally wide, in rows. */
  even?: boolean
}) {
  return (
    <div role="group" aria-label={props.label} className={cn('choice', props.even && 'even')}>
      {props.options.map(({ value, text, name }) => (
        <Piece
          key={value}
          chosen={value === props.value}
          look={props.look}
          aria-label={name}
          onClick={() => props.onChange(value)}
          {...{ [`data-${props.name}`]: value }}
        >
          {text}
        </Piece>
      ))}
    </div>
  )
}
