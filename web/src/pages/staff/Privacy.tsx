import { useEffect, useRef, useState } from 'react'
import { Link } from 'react-router'
import { z } from 'zod'
import type { PersonDeleted, PersonFound, PersonRequest } from '@/lib/api'
import { serverNow } from '@/lib/clock'
import { email, mobile } from '@/lib/fields'
import { when } from '@/lib/format'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Check, Field, useForm } from '@/ui/Field'
import { Card, Mark } from '@/ui/pieces'
import { Warning } from '@/ui/states'
import { ChangeForm } from './ChangeForm'
import { OwnerPage } from './OwnerPage'

/** What the app knows about one person, forgetting them on request, and everything the app holds as one file. */
export default function Privacy() {
  return (
    <OwnerPage title="Personal data">
      <h1 className="heading">Personal data</h1>
      <div className="money">
        <Person />
        <Everything />
      </div>
    </OwnerPage>
  )
}

const orNothing = (schema: typeof email | typeof mobile) => z.string().transform((typed) => typed.trim() || undefined).pipe(schema.optional())
const PERSON = z
  .object({ email: orNothing(email), mobile: orNothing(mobile) })
  .refine((typed) => typed.email || typed.mobile, { path: ['email'], message: 'Type an email address or a mobile number.' })

// The address and the number live in this page's memory only: never in the page's address or in the name of a question.
function Person() {
  const { ref, errors, mark, read } = useForm(PERSON)
  const [person, setPerson] = useState<PersonRequest>()
  const [deleted, setDeleted] = useState<PersonDeleted>()
  const find = useSend<PersonFound>({ gcTime: 0, onError: (error) => mark(error.fields) })
  const search = () => {
    const typed = read()
    if (!typed) return
    setPerson(typed)
    setDeleted(undefined)
    find.mutate({ path: '/api/staff/privacy/find', body: typed satisfies PersonRequest })
  }
  return (
    <div className="grid content-start gap-frame">
      <Card on="cream">
        <h2 className="heading">Find one person</h2>
        <p>When someone asks what you keep about them, or asks to be forgotten.</p>
        <form
          ref={ref}
          noValidate
          className="grid gap-frame"
          onSubmit={(event) => {
            event.preventDefault()
            search()
          }}
        >
          <div className="two">
            <Field label="Email" name="email" type="email" autoComplete="off" error={errors.email} />
            <Field label="Or mobile number" name="mobile" type="tel" autoComplete="off" error={errors.mobile} />
          </div>
          {find.error && Object.keys(find.error.fields).length === 0 && <Warning>{find.error.message}</Warning>}
          <Button type="submit" look={find.data && !deleted ? 'quiet' : 'main-on-paper'} busy={find.isPending && 'Looking'} className="justify-self-start">
            Find
          </Button>
        </form>
      </Card>
      {deleted ? <Result deleted={deleted} /> : person && find.data && <Found key={find.submittedAt} person={person} found={find.data} onDeleted={setDeleted} />}
    </div>
  )
}

const counted = (number: number, what: string) => `${number} ${what}${number === 1 ? '' : 's'}`

/** The focus goes to what the last press has brought. */
function useArrival() {
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => heading.current?.focus(), [])
  return heading
}

const YES = z.object({ yes: z.literal('on', 'Tick the box when this is the right person.') })

function Found({ person, found: { bookings, pictures, emails, stays }, onDeleted }: { person: PersonRequest; found: PersonFound; onDeleted: (answer: PersonDeleted) => void }) {
  const heading = useArrival()
  if (bookings.length === 0 && emails === 0) {
    return (
      <Card on="cream">
        <h2 className="heading" ref={heading} tabIndex={-1}>
          Nothing found
        </h2>
        <p>The app keeps nothing under this address or number. Ask the person which one they used to book.</p>
      </Card>
    )
  }
  const coming = bookings.filter(({ state, slot }) => state === 'confirmed' && Date.parse(slot.ends_at) > serverNow())
  return (
    <Card on="cream">
      <h2 className="heading" ref={heading} tabIndex={-1}>
        What the app keeps
      </h2>
      <p>To correct a detail, open the booking.</p>
      <ul className="lines">
        {bookings.map((booking) => (
          <li key={booking.code} className="line-up">
            <span className="min-w-0">
              {booking.name}, {when(booking.slot.starts_at, booking.slot.ends_at)} {coming.includes(booking) && <Mark>Still to come</Mark>}
            </span>
            <Link className="bz-link tap" to={`/staff/bookings/${booking.code}`}>
              {booking.code}
            </Link>
          </li>
        ))}
      </ul>
      <h3 className="sub">Will be deleted</h3>
      <ul className="list">
        <li>The email address and mobile number on {counted(bookings.length, 'booking')}, and the private links</li>
        <li>{counted(pictures, 'payment screenshot')}</li>
        <li>The address and text of {counted(emails, 'email')}</li>
      </ul>
      <Stays sentences={stays} />
      <p className="warn">{coming.length > 0 && 'A booking is still to come. After this, no email about it can reach the person. '}This cannot be taken back.</p>
      <ChangeForm<typeof YES, PersonDeleted>
        schema={YES}
        request={() => ({ path: '/api/staff/privacy/delete', body: person })}
        onSaved={onDeleted}
        save="Delete personal data"
        busy="Deleting"
      >
        {(errors) => (
          <div className="grid gap-2">
            <Check name="yes" aria-invalid={errors.yes ? true : undefined} aria-describedby={errors.yes && 'yes-error'}>
              Yes, this is the person who asked
            </Check>
            {errors.yes && (
              <p className="small wrong" id="yes-error">
                {errors.yes}
              </p>
            )}
          </div>
        )}
      </ChangeForm>
    </Card>
  )
}

const Stays = ({ sentences }: { sentences: string[] }) =>
  sentences.length > 0 && (
    <>
      <h3 className="sub">Stays, and why</h3>
      <ul className="list">
        {sentences.map((sentence) => (
          <li key={sentence}>{sentence}</li>
        ))}
      </ul>
    </>
  )

function Result({ deleted: { cleared, stays } }: { deleted: PersonDeleted }) {
  const heading = useArrival()
  return (
    <Card on="cream">
      <h2 className="heading" ref={heading} tabIndex={-1}>
        The data is deleted
      </h2>
      <p>
        Cleared: the contact on {counted(cleared.bookings, 'booking')}, {counted(cleared.pictures, 'payment screenshot')} and {counted(cleared.emails, 'email')}. The backups forget it within 30 days.
      </p>
      <Stays sentences={stays} />
    </Card>
  )
}

/** The browser fetches this file by itself, because it is too large for the page. The code before it gives a minute for that. */
function fetchEverything() {
  const link = document.createElement('a')
  link.href = '/api/staff/downloads/everything.zip'
  link.download = ''
  link.click()
}

const Everything = () => (
  <Card on="cream">
    <h2 className="heading">Everything as one file</h2>
    <p>For your own safe, or to leave this service: a copy of the database, spreadsheets of every list, and each invoice as a PDF.</p>
    <p className="small">It takes a few minutes and holds the names and contacts of all players. Keep it where only you can open it.</p>
    <ChangeForm
      schema={z.object({})}
      request={() => ({ path: '/api/staff/downloads/everything' })}
      onSaved={fetchEverything}
      save="Download everything"
      busy="Checking"
      saved="The file is being put together. The download begins in a few minutes."
      quiet
    >
      {() => null}
    </ChangeForm>
  </Card>
)
