import { useEffectEvent, useId, useLayoutEffect, useRef, type ReactNode, type Ref, type SubmitEvent } from 'react'

type DialogProps = {
  title: string
  children: ReactNode
  /** Escape, or a button of yours. Then stop rendering the dialog; the focus goes back by itself. */
  onClose: () => void
  /** The paper is a form: a submit button inside it ends here. */
  onSubmit?: (event: SubmitEvent<HTMLFormElement>) => void
  /** `ref` of useForm. */
  form?: Ref<HTMLFormElement>
  /** Something in the form of a Panel was changed. */
  onChange?: () => void
}

// The browser's own <dialog> keeps the focus inside and gives it back. Radix's dialog, select and menu add a <style>
// to the page while they are open, and our content policy refuses that.
function useDialog(modal: boolean) {
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => {
    const dialog = ref.current
    if (modal) dialog?.showModal()
    else dialog?.show()
    return () => dialog?.close()
  }, [modal])
  return ref
}

/** A letter over the page, for one question that cannot wait. Prefer a Panel or an undo. */
export function Dialog({ title, children, onClose, onSubmit, form }: DialogProps) {
  const ref = useDialog(true)
  const id = useId()
  return (
    <dialog
      ref={ref}
      className="bz-letter bz-gold"
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault()
        onClose()
      }}
    >
      <Paper className="bz-cream letter-paper" onSubmit={onSubmit} form={form}>
        <h2 className="heading" id={id}>
          {title}
        </h2>
        {children}
      </Paper>
    </dialog>
  )
}

/** Cream at the right edge, for a longer form while the page stays in view and in use. */
export function Panel({ title, children, onClose, onSubmit, form, onChange }: DialogProps) {
  const ref = useDialog(false)
  const id = useId()
  const close = useEffectEvent(onClose)
  // an open dialog that is not modal does not know Escape by itself
  useLayoutEffect(() => {
    const dialog = ref.current
    const press = (event: KeyboardEvent) => event.key === 'Escape' && close()
    dialog?.addEventListener('keydown', press)
    return () => dialog?.removeEventListener('keydown', press)
  }, [ref])
  return (
    <dialog ref={ref} className="panel bz-card bz-cream" aria-labelledby={id}>
      <Paper className="letter-paper" onSubmit={onSubmit} form={form} onChange={onChange}>
        <h2 className="heading" id={id}>
          {title}
        </h2>
        {children}
      </Paper>
    </dialog>
  )
}

const Paper = ({ onSubmit, onChange, form, className, children }: Pick<DialogProps, 'onSubmit' | 'onChange' | 'form' | 'children'> & { className: string }) => (
  <form
    ref={form}
    noValidate
    className={className}
    onChange={onChange}
    onSubmit={(event) => {
      event.preventDefault()
      onSubmit?.(event)
    }}
  >
    {children}
  </form>
)
