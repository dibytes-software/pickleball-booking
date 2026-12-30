import type { BookingLine, BookingRecord, DocumentLine, LogLine, Page, SettleLine } from '../src/lib/api'
import { bookingLine, record } from './desk.fixtures'
import { amounts, me, NOW, slot, venue } from './fixtures'
import type { Api } from './harness'

// One paid booking of Ana's with its whole story, and the entries on To settle. All names and numbers are invented.

const entry = (id: number, at: string, who: string, sentence: string, reason: string | null = null): LogLine => ({
  id, at, who, action: 'booking', sentence, code: 'KT7-42Q', old_value: null, new_value: null, reason,
})
export const INVOICE: DocumentLine = { id: 'd1', kind: 'invoice', number: 118, issued_at: '2027-03-03T09:12:00Z', total: '400.00', corrects: null }

type Payment = BookingRecord['payments'][number]
export const paid = (changes: Partial<Payment> = {}): Payment => ({
  id: 'p3',
  purpose: 'booking',
  method: 'gcash',
  reference_number: '5021 334 771209',
  amount_due: '400.00',
  amount_arrived: '400.00',
  refunded_total: '0.00',
  sent_at: '2027-03-03T09:09:00Z',
  decision: { what: 'approved', by: 'Ben', at: '2027-03-03T09:12:00Z', reject_reason: null, note: null },
  ...changes,
})

/** Paid, approved and invoiced; the player has not come yet. */
export const anas = (changes: Partial<BookingRecord> = {}): BookingRecord =>
  record({
    payments: [paid()],
    documents: [INVOICE],
    emails: [
      { id: 'm2', kind: 'yours', to: 'ana@example.com', state: 'delivered', created_at: '2027-03-03T09:12:00Z', sent_at: '2027-03-03T09:12:05Z' },
      { id: 'm1', kind: 'checking', to: 'ana@example.com', state: 'sent', created_at: '2027-03-03T09:09:00Z', sent_at: '2027-03-03T09:09:04Z' },
    ],
    history: [
      entry(3, '2027-03-03T09:12:00Z', 'Ben', 'Payment approved: amount ₱400.00, method gcash, reference number 5021334771209'),
      entry(2, '2027-03-03T09:09:00Z', 'Player', 'Proof sent: method gcash, reference number 5021334771209'),
      entry(1, '2027-03-03T08:52:00Z', 'Player', 'Hold made: court Court 2, hours Wed 3 Mar, 7 to 8 PM'),
    ],
    may: ['move', 'refund', 'send_again'],
    hours_to_move: 1,
    ...changes,
  })
/** The same booking after a change: the history has one more line, as the server writes it. */
export const after = (sentence: string, changes: Partial<BookingRecord> = {}): BookingRecord => {
  const before = anas()
  return anas({ history: [entry(4, NOW, 'Ben', sentence), ...before.history], ...changes })
}

export const settle = (id: string, booking: Partial<BookingLine>, changes: Partial<SettleLine> = {}): SettleLine => ({
  id,
  booking: bookingLine({ state: 'no_court', ...booking }),
  why: 'closed_court',
  amount: '400.00',
  method: 'gcash',
  purpose: 'booking',
  created_at: '2027-02-28T04:00:00Z',
  mobile: '0917 000 0004',
  email: 'leo@example.com',
  closed: null,
  ...changes,
})
export const LEOS = settle('s1', { code: 'LE9-4QT', name: 'Leo Santos', slot: slot('2027-03-02', 18, 2, 4), total: '800.00' }, { amount: '800.00', method: 'maya' })
/** Rain took a whole booking whose player had paid the difference at the door: one booking, two entries. */
export const ANAS = [
  settle('s4', { code: 'KT7-42Q' }, { amount: '285.71' }),
  settle('s5', { code: 'KT7-42Q' }, { amount: '114.29', method: 'cash', purpose: 'difference' }),
]
export const RAMONS = settle('s2', { code: 'RL6-2WX', name: 'Ramon Lim', state: 'rejected' }, { why: 'wrong_amount', amount: '350.00', created_at: '2027-03-03T06:30:00Z', mobile: null, email: 'ramon@example.com' })
export const MIAS = settle('s3', { code: 'MC3-7RA', name: 'Mia Cruz', state: 'confirmed' }, { why: 'extra_amount', amount: '100.00', created_at: '2027-03-03T09:14:30Z', mobile: null, email: null })

/** Leo's two hours, which a block took. */
export const leos = (changes: Partial<BookingRecord> = {}): BookingRecord =>
  record({
    booking: LEOS.booking,
    email: LEOS.email,
    mobile: LEOS.mobile,
    amounts: amounts('800.00'),
    made_at: '2027-02-26T03:20:00Z',
    payments: [
      paid({
        id: 'p1',
        method: 'maya',
        amount_due: '800.00',
        amount_arrived: '800.00',
        sent_at: '2027-02-26T03:30:00Z',
        decision: { what: 'approved', by: 'Mia', at: '2027-02-26T03:41:00Z', reject_reason: null, note: null },
      }),
    ],
    documents: [{ ...INVOICE, id: 'd4', number: 97, issued_at: '2027-02-26T03:41:00Z', total: '800.00' }],
    history: [
      entry(14, '2027-02-28T04:00:00Z', 'Ben', 'Court closed', 'Net repair'),
      entry(13, '2027-02-26T03:41:00Z', 'Mia', 'Payment approved: amount ₱800.00, method maya, reference number 5021334771209'),
      entry(12, '2027-02-26T03:30:00Z', 'Player', 'Proof sent: method maya, reference number 5021334771209'),
    ],
    to_settle: [LEOS],
    may: ['move', 'refund'],
    hours_to_move: 2,
    ...changes,
  })

export const page = <Row>(rows: Row[], next: string | null = null): Page<Row> => ({ rows, next })
export const signedIn = (api: Api, role: 'clerk' | 'owner' = 'clerk') =>
  api.on('GET /api/venue', venue()).on('GET /api/staff/me', me(role === 'owner' ? { name: 'Carla', role } : {}))
