import { useEffect, useId, useRef, useState, type ComponentProps, type ReactNode } from 'react'
import type { z } from 'zod'

type Control = Omit<ComponentProps<'input'>, 'ref'> & Pick<ComponentProps<'textarea'>, 'rows'>
type FieldProps = Control & {
  /** Stays above the field. A placeholder only ever shows an example. */
  label: string
  /** The field's name in the request; `company.tin` for one inside an object. */
  name: string
  /** What is wrong and how to mend it. Comes from useForm, by name. */
  error?: string
  hint?: ReactNode
  as?: 'input' | 'select' | 'textarea'
}

export function Field({ label, name, error, hint, as = 'input', children, ...control }: FieldProps) {
  const id = useId()
  const notes = [error && `${id}-error`, hint && `${id}-hint`].filter(Boolean).join(' ')
  // one set of props for three controls; each ignores what it does not know
  const Input = as as 'input'
  return (
    <div className="bz-field">
      <label className="label" htmlFor={id}>
        {label}
      </label>
      <Input id={id} name={name} aria-invalid={error ? true : undefined} aria-describedby={notes || undefined} {...control}>
        {children}
      </Input>
      {error && (
        <p className="small wrong" id={`${id}-error`}>
          {error}
        </p>
      )}
      {hint && (
        <p className="small" id={`${id}-hint`}>
          {hint}
        </p>
      )}
    </div>
  )
}

/** A tick box with its text beside it. */
export const Check = ({ children, ...input }: ComponentProps<'input'>) => (
  <label className="bz-check">
    <input type="checkbox" {...input} />
    <span>{children}</span>
  </label>
)

/** Reads a form through a zod schema whose keys are the names of the fields.
 *  `read()` gives the clean values, or marks what is wrong and gives null. `mark(error.fields)` does the same with the
 *  server's answer. The cursor goes to the first wrong field; what was typed stays, because the fields keep it. */
export function useForm<Schema extends z.ZodType>(schema: Schema) {
  const ref = useRef<HTMLFormElement>(null)
  const [errors, mark] = useState<Record<string, string>>({})
  useEffect(() => {
    ref.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
  }, [errors])
  const read = (): z.output<Schema> | null => {
    const typed = schema.safeParse(Object.fromEntries(new FormData(ref.current!)))
    const wrong: Record<string, string> = {}
    for (const issue of typed.error?.issues ?? []) wrong[issue.path.join('.')] ??= issue.message
    mark(wrong)
    return typed.data ?? null
  }
  return { ref, errors, mark, read }
}
