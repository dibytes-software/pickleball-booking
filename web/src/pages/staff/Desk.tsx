import { useQuery, useQueryClient, type UseQueryResult } from '@tanstack/react-query'
import { useEffect, useRef, useState, type SubmitEvent } from 'react'
import { Link, useNavigate } from 'react-router'
import type { Desk as DeskAnswer, Id, PaymentRecord } from '@/lib/api'
import { useNow } from '@/lib/clock'
import { dayOf } from '@/lib/format'
import { useSend } from '@/lib/send'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/pieces'
import { Loading, Off, Problem, Stale } from '@/ui/states'
import { SHUT, useAddress } from './desk/address'
import { BlockPanel } from './desk/Block'
import { Courts } from './desk/Courts'
import type { Said } from './desk/Decide'
import { OpenPayment } from './desk/OpenPayment'
import { PaperNumber } from './desk/PaperNumber'
import { deskQuery, paymentQuery, without } from './desk/queries'
import { Queue } from './desk/Queue'
import { WalkIn } from './desk/WalkIn'
import { slotTime } from './desk/words'
import { StaffPage, useMe } from './Layout'
import { LeaveGuard, SURE } from './LeaveGuard'
import { keepLast } from './offline'

export default function Desk() {
  const desk = useQuery(deskQuery())
  return (
    <StaffPage title={desk.data ? `${desk.data.to_check_total} to check` : 'Desk'} beside={<Scan />}>
      {desk.data ? <Counter query={desk} answer={desk.data} /> : desk.isError ? <Problem query={desk} first /> : <Blank />}
    </StaffPage>
  )
}

/** A handheld scanner types the code and presses Enter; a person can do the same. The door page takes it from there. */
function Scan() {
  const navigate = useNavigate()
  const send = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault()
    const code = String(new FormData(event.currentTarget).get('code')).trim()
    if (code) void navigate('/staff/check-in', { state: { code } })
  }
  return (
    <form className="bz-field scan" onSubmit={send}>
      <input name="code" aria-label="Scan a QR code or type a booking code" placeholder="Scan a QR or type a code" autoComplete="off" />
    </form>
  )
}

const Blank = () => (
  <div className="desk">
    <Card on="navy" className="queue">
      <h1 className="heading">To check</h1>
    </Card>
    <Loading />
  </div>
)

type Last = { record: PaymentRecord; said: Said | { what: 'back' } }

function Counter({ query, answer }: { query: UseQueryResult<DeskAnswer>; answer: DeskAnswer }) {
  const now = useNow(10_000)
  const client = useQueryClient()
  const me = useMe()
  const { asked, go } = useAddress()
  const heading = useRef<HTMLHeadingElement>(null)
  const [last, setLast] = useState<Last>()
  // what was decided here is off the list at once, also when an older answer still comes in
  const [gone, setGone] = useState<Id[]>([])
  const desk = without(answer, gone)
  // The payment that lies open stays open, whatever the next list says. So a clerk never loses what they read.
  const [kept, keep] = useState<Id | undefined>(desk.to_check[0]?.id)
  if (!kept && desk.to_check.length > 0) keep(desk.to_check[0].id)
  const open = asked.payment ?? kept
  const off = query.isRefetchError

  const day = asked.day ?? dayOf(now)
  const other = useQuery({ ...deskQuery(asked.day), enabled: asked.day !== undefined })

  useEffect(() => keepLast({ me, desk: answer, at: query.dataUpdatedAt }), [me, answer, query.dataUpdatedAt])

  const wasAsked = useRef(asked.payment)
  useEffect(() => {
    if (wasAsked.current && !asked.payment) heading.current?.focus()
    wasAsked.current = asked.payment
  }, [asked.payment])

  const shut = () => go(SHUT, SURE)
  const show = (id: Id | undefined) => {
    keep(id)
    if (asked.payment) go({ payment: id }, SURE)
    if (!id) heading.current?.focus()
  }
  const next = desk.to_check.find((line) => line.id !== open)?.id
  const decided = (record: PaymentRecord, said: Last['said']) => {
    const back = said.what === 'back'
    client.setQueryData(paymentQuery(record.id).queryKey, record)
    setGone(back ? gone.filter((id) => id !== record.id) : [...gone, record.id])
    setLast({ record, said })
    show(back && record.booking.state === 'to_check' ? record.id : next)
    void client.invalidateQueries({ queryKey: ['desk'] })
  }

  // another day of the courts changes no form, and under a panel the open payment keeps what was typed
  const keeps = (to: URLSearchParams) =>
    asked.panel ? to.get('panel') === asked.panel && to.get('block') === (asked.block ?? null) : (to.get('payment') ?? kept) === open

  return (
    <LeaveGuard keepsParts={keeps}>
      <div className="desk" data-open={asked.payment !== undefined || asked.panel !== undefined || (!open && last !== undefined) || undefined}>
        <Stale query={query} />
        <Queue desk={desk} open={open} now={now} heading={heading} />
        {asked.panel === 'walk-in' && <WalkIn day={day} off={off} onClose={shut} />}
        {asked.panel === 'block' && <BlockPanel key={asked.block} id={asked.block} day={day} off={off} onClose={shut} />}
        {(open || last) && (
          // under a panel it keeps what was typed
          <Card className="pay" hidden={asked.panel !== undefined}>
            <div role="status" className="said">
              {last && <LastDecision last={last} off={off} more={open !== undefined} onBack={(record) => decided(record, { what: 'back' })} />}
            </div>
            {open && (
              <OpenPayment
                key={open}
                id={open}
                line={desk.to_check.find((line) => line.id === open)}
                now={now}
                off={off}
                focus={asked.payment !== undefined || last !== undefined}
                onDecided={decided}
                onNext={() => {
                  setLast(undefined)
                  show(next)
                }}
              />
            )}
          </Card>
        )}
        <Courts query={asked.day ? other : query} day={day} now={now} lines={desk.to_check}>
          <div className="rest">
            <Rest desk={desk} />
            {!asked.panel && (
              <>
                {/* under an open payment the same sentence stands there */}
                {off && !open && <Off />}
                <Button disabled={off} onClick={() => go({ panel: 'block' })}>
                  Block courts
                </Button>
                <Button disabled={off} onClick={() => go({ panel: 'walk-in' })}>
                  Add a walk-in
                </Button>
              </>
            )}
          </div>
        </Courts>
      </div>
    </LeaveGuard>
  )
}

/** Work that waits on other pages. */
const Rest = ({ desk }: { desk: DeskAnswer }) => (
  <p>
    {desk.to_settle_total > 0 && (
      <Link to="/staff/to-settle" className="bz-link">
        {desk.to_settle_total} to settle
      </Link>
    )}
    {desk.paper_missing_total > 0 && (
      <Link to="/staff/money" className="bz-link">
        {desk.paper_missing_total} without an invoice number
      </Link>
    )}
  </p>
)

/** What just happened, above the next payment. A rejection can be taken back right here. */
function LastDecision({ last: { record, said }, off, more, onBack }: { last: Last; off: boolean; more: boolean; onBack: (record: PaymentRecord) => void }) {
  const now = useNow(60_000)
  const back = useSend<PaymentRecord>({ onSuccess: onBack })
  const { name, slot, state } = record.booking
  const place = `${slot.court}, ${slotTime(slot, now)}`
  if (said.what === 'late') {
    return (
      <p className="warn">
        <b>{said.sentence.replace(/\.?$/, '.')}</b> Nothing was changed.{more && ' Showing the next one.'}
      </p>
    )
  }
  if (said.what === 'approved') {
    return (
      <>
        <p>
          <b>Approved: {name}</b>, {place}. The email goes out now.{said.extra && ' The extra money stands on To settle.'}
        </p>
        {record.paper_invoice && <PaperNumber key={record.id} code={record.booking.code} off={off} />}
      </>
    )
  }
  if (said.what === 'back') {
    return (
      <p>
        <b>Taken back: {name}</b>.{' '}
        {state === 'to_check' ? `${place} is kept, and the payment is to check again.` : 'Somebody took the hours meanwhile, so the money stands on To settle.'}
      </p>
    )
  }
  return (
    <>
      <p>
        <b>Rejected: {name}</b>. {place} is free again, and the reason goes out by email.
      </p>
      <Button disabled={off} busy={back.isPending && 'Taking it back'} onClick={() => back.mutate({ path: `/api/staff/payments/${record.id}/take-back` })}>
        Take it back
      </Button>
      {back.error && <p className="warn">{back.error.message}</p>}
    </>
  )
}
