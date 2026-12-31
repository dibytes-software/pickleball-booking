import type { ReactNode } from 'react'
import type { BookingRecord, DocumentLine } from '@/lib/api'
import { DISCOUNTS, METHODS, peso } from '@/lib/format'
import { Call, Card, Ledger } from '@/ui/pieces'
import { EMAILS, momentIn, PAPERS, REJECT, SENT } from '../desk/words'

type Props = { record: BookingRecord; now: number }

export function Money({ record: { amounts, discount, payments }, now }: Props) {
  return (
    <Card on="navy">
      <h2 className="heading">Money</h2>
      {discount && (
        <Ledger
          lines={[
            ['Price before VAT', peso(amounts.before_vat)],
            [`${DISCOUNTS[discount.kind]}, ID ${discount.id_number}`, `less ${peso(amounts.discount)}`],
            ['VAT', Number(amounts.vat) ? peso(amounts.vat) : 'none'],
            ['Price', peso(amounts.total)],
          ]}
        />
      )}
      {payments.length === 0 && <p>Nothing is paid yet.</p>}
      {payments.map(({ id, purpose, method, reference_number, amount_due, amount_arrived, refunded_total, sent_at, decision }) => (
        <div key={id} className="grid gap-2">
          <h3 className="font-semibold">
            {METHODS[method]}, {momentIn(sent_at, now)}
            {purpose === 'difference' && ', the difference paid at the door'}
          </h3>
          <Ledger
            lines={[
              ['Amount due', peso(amount_due)],
              ['Arrived', amount_arrived ? peso(amount_arrived) : 'not checked yet'],
              ...(Number(refunded_total) > 0 ? [['Sent back', peso(refunded_total)] as [string, string]] : []),
              ...(reference_number ? [['Reference number', reference_number] as [string, string]] : []),
            ]}
          />
          {decision && (
            <p className="small">
              {decision.what === 'approved' ? 'Approved' : 'Rejected'} by {decision.by}, {momentIn(decision.at, now)}
              {decision.reject_reason && `: ${(decision.note ?? REJECT[decision.reject_reason].reads).replace(/[.]$/, '')}`}.
            </p>
          )}
        </div>
      ))}
    </Card>
  )
}

/** Who plays, how to reach them, and which emails went out. */
export function Player({ record: { booking, email, mobile, company, emails }, now, children }: Props & { children: ReactNode }) {
  return (
    <Card on="navy">
      <h2 className="heading">Player</h2>
      <p className="grid gap-1 [overflow-wrap:anywhere]">
        <span>{booking.name}</span>
        <span>{email ?? 'No email address'}</span>
        <span>{mobile ? <Call number={mobile} /> : 'No mobile number'}</span>
        {company && (
          <span>
            Invoice for {company.name}, {company.address}, TIN {company.tin}
          </span>
        )}
      </p>
      {emails.length > 0 && (
        <ul className="grid gap-1" aria-label="Emails">
          {emails.map(({ id, kind, state, sent_at, created_at }) => (
            <li key={id} className="small">
              {EMAILS[kind]}: {SENT[state]}, {momentIn(sent_at ?? created_at, now)}
            </li>
          ))}
        </ul>
      )}
      {children}
    </Card>
  )
}

const nameOf = ({ kind, number }: DocumentLine) => `${PAPERS[kind]}${number === null ? '' : ` ${number}`}`

export function Papers({ record: { documents, paper_number, paper_date, paper_needed }, now, children }: Props & { children: ReactNode }) {
  return (
    <Card on="cream">
      <h2 className="heading">Papers</h2>
      {documents.length > 0 && (
        <ul className="grid gap-2">
          {documents.map((paper) => (
            <li key={paper.id} className="line-up flex-wrap">
              <a href={`/api/staff/documents/${paper.id}`} target="_blank" rel="noreferrer" className="bz-link">
                {nameOf(paper)}, PDF<span className="sr-only">, opens in a new tab</span>
              </a>
              <span className="small">
                {paper.corrects !== null && `corrects invoice ${paper.corrects}, `}
                {momentIn(paper.issued_at, now)}, {peso(paper.total)}
              </span>
            </li>
          ))}
        </ul>
      )}
      {paper_number && (
        <p>
          Paper invoice {paper_number}
          {paper_date && ` of ${momentIn(paper_date, now)}`}
        </p>
      )}
      {paper_needed && !paper_number && <p>The number of the paper invoice is missing.</p>}
      {documents.length === 0 && !paper_number && !paper_needed && <p>There is no paper yet. An approval makes the first one.</p>}
      {documents.length > 0 && <p className="small">A copy that you print says REPRINT.</p>}
      {children}
    </Card>
  )
}

export const History = ({ record: { history }, now }: Props) => (
  <Card on="cream">
    <h2 className="heading">History</h2>
    <ol className="grid gap-frame">
      {history.map(({ id, at, who, sentence, reason }) => (
        <li key={id} className="[overflow-wrap:anywhere]">
          {sentence}
          <span className="small block">
            {momentIn(at, now)}, {who}
            {reason && `. Reason: ${reason}`}
          </span>
        </li>
      ))}
    </ol>
  </Card>
)
