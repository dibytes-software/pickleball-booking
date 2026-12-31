import type { Block, BlockHits, BookingLine, BookingRecord, Decision, Desk, DeskDay, DeskHour, DoorAnswer, PaymentLine, PaymentRecord, QuoteRequest, WalkInAnswer } from '../src/lib/api'
import { momentOf } from '../src/lib/format'
import { amounts, held, me, NOW, problem, quote, SECRET, slot, TODAY, venue } from './fixtures'
import type { Api } from './harness'

// The evening of the drawing: 5:15 PM, four payments wait, five courts. All names and numbers are invented.

const ago = (minutes: number) => new Date(Date.parse(NOW) - minutes * 60_000).toISOString()

export const line = (id: string, name: string, changes: Partial<PaymentLine> = {}): PaymentLine => ({
  id, code: 'KT7-42Q', name, slot: slot(), amount_due: '400.00', method: 'gcash', sent_at: ago(6), urgent: false, ...changes,
})
export const LEO = line('p1', 'Leo Santos', { code: 'LE9-4QT', slot: slot(TODAY, 18, 1, 4), sent_at: ago(14), urgent: true })
export const MIA = line('p2', 'Mia Cruz', { code: 'MC3-7RA', slot: slot(TODAY, 20, 2, 3), amount_due: '800.00', sent_at: ago(11), urgent: true })
export const ANA = line('p3', 'Ana Reyes')
export const RAMON = line('p4', 'Ramon Lim', { code: 'RL6-2WX', slot: slot('2027-03-07', 13, 2, 3), amount_due: '900.00', sent_at: ago(2) })

export const booked = (court_id: number, from: number, count: number, name: string, code: string, changes: Partial<DeskHour> = {}): DeskHour[] =>
  Array.from({ length: count }, (_, more) => ({
    starts_at: momentOf(TODAY, from + more), court_id, what: 'confirmed', code, name, checked_in: false, missed: false, hold_ends_at: null, block_id: null, reason: null, ...changes,
  }))

const evening = (): DeskHour[] => [
  ...booked(1, 9, 2, 'Early Birds', 'EB2-9KM', { checked_in: true }),
  ...booked(1, 16, 2, 'Rico Tan', 'RT4-6HJ', { checked_in: true }),
  ...booked(1, 18, 3, 'Smash Club', 'SC8-3PV'),
  ...booked(2, 15, 1, 'Walk-in', 'WA2-5NC', { missed: true }),
  ...booked(2, 17, 2, 'Joy Lim', 'JL7-8DE'),
  ...booked(2, 19, 1, 'Ana Reyes', 'KT7-42Q', { what: 'to_check' }),
  ...booked(2, 21, 1, 'Karl Uy', 'KU5-3FG'),
  ...booked(3, 18, 2, 'Bea Ong', 'BA6-7TY'),
  ...booked(3, 20, 2, 'Mia Cruz', 'MC3-7RA', { what: 'to_check' }),
  ...booked(4, 17, 1, 'Nico Go', 'NG3-9QW'),
  ...booked(4, 18, 1, 'Leo Santos', 'LE9-4QT', { what: 'to_check' }),
  ...booked(4, 19, 2, 'Tina Yu', 'TY4-2CD'),
  ...booked(5, 20, 1, 'Paula Dy', 'PA3-6EF', { what: 'held', hold_ends_at: '2027-03-03T09:23:30Z' }),
  ...booked(5, 15, 4, '', '', { what: 'block', code: null, name: null, block_id: 'b1', reason: 'Net repair' }),
]

export const deskDay = (changes: Partial<DeskDay> = {}): DeskDay => ({
  day: TODAY,
  opens: 6,
  closes: 23,
  courts: [1, 2, 3, 4, 5].map((id) => ({ id, name: `Court ${id}` })),
  taken: evening(),
  prices: Array.from({ length: 17 }, (_, count) => ({ starts_at: momentOf(changes.day ?? TODAY, count + 6), price: count + 6 < 16 ? '300.00' : '400.00' })),
  ...changes,
})

export const desk = (lines: PaymentLine[] = [LEO, MIA, ANA, RAMON], changes: Partial<Desk> = {}): Desk => ({
  now: NOW, to_check: lines, to_check_total: lines.length, to_settle_total: 2, paper_missing_total: 0, day: deskDay(), ...changes,
})

export const bookingLine = (changes: Partial<BookingLine> = {}): BookingLine => ({
  code: 'KT7-42Q', state: 'confirmed', name: 'Ana Reyes', slot: slot(), total: '400.00', checked_in_at: null, missed_at: null, ...changes,
})

/** The payment behind a line of the queue. */
export const payment = (of: PaymentLine = LEO, changes: Partial<PaymentRecord> = {}): PaymentRecord => ({
  now: NOW,
  id: of.id,
  booking: bookingLine({ code: of.code, state: 'to_check', name: of.name, slot: of.slot, total: of.amount_due }),
  amounts: amounts(of.amount_due),
  discount: null,
  company: null,
  amount_due: of.amount_due,
  method: of.method,
  reference_number: '5021 334 771209',
  has_picture: true,
  sent_at: of.sent_at,
  urgent: of.urgent,
  used_before: [],
  decision: null,
  paper_invoice: false,
  account: held().accounts[0],
  ...changes,
})
export const USED: PaymentRecord['used_before'] = [{ what: 'number', code: 'M4P-9RD', day: '2026-12-03' }]
export const reused = () => payment(LEO, { used_before: USED })
/** What the server says at the counter about a number that was used before. */
export const REASON_NEEDED = problem('reason_needed', 'This proof was used before. Write why you approve it', { data: USED })

export const decided = (of: PaymentLine, what: Decision['what'], by = 'Ben', at = NOW): PaymentRecord => {
  const record = payment(of, { decision: { what, by, at, reject_reason: what === 'rejected' ? 'no_money' : null, note: null } })
  return { ...record, booking: { ...record.booking, state: what === 'approved' ? 'confirmed' : 'rejected' } }
}

/** A walk-in without an email, as the server saves it. */
export const record = (changes: Partial<BookingRecord> = {}): BookingRecord => ({
  now: NOW,
  booking: bookingLine(),
  channel: 'online',
  made_at: '2027-03-03T08:52:00Z',
  made_by: null,
  email: 'ana@example.com',
  mobile: '0917 000 0001',
  company: null,
  discount: null,
  amounts: amounts('400.00'),
  payments: [],
  documents: [],
  paper_needed: false,
  paper_number: null,
  paper_date: null,
  to_settle: [],
  emails: [],
  history: [],
  may: [],
  hours_to_move: null,
  ...changes,
})
export const walkedIn = (changes: Partial<BookingRecord> = {}): WalkInAnswer => ({
  link: `https://venue.example/booking#${SECRET}`,
  booking: record({ booking: bookingLine({ name: 'Ramon', slot: slot(TODAY, 19, 1, 1) }), channel: 'counter', made_by: 'Ben', email: null, mobile: null, ...changes }),
})

export const door = (answer: DoorAnswer['answer'], sentence: string, booking: BookingLine | null = bookingLine()): DoorAnswer => ({ answer, sentence, booking, card: null })
export const senior = (paper_number: string | null = null): DoorAnswer => ({
  ...door('card', 'Look at the card first: senior citizen', bookingLine({ total: '285.71' })),
  card: { kind: 'senior', id_number: 'QC-0012345', name: 'Ana Reyes', to_pay_without: '114.29', paper_number },
})

export const hits = (): BlockHits => ({
  hits: [
    { booking: bookingLine({ code: 'JL7-8DE', name: 'Joy Lim', slot: slot(TODAY, 17, 2) }), hours_lost: 1, to_settle: '400.00' },
    { booking: bookingLine({ state: 'to_check' }), hours_lost: 1, to_settle: '400.00' },
    { booking: bookingLine({ code: 'PA3-6EF', name: 'Paula Dy', state: 'held', slot: slot(TODAY, 20) }), hours_lost: 1, to_settle: '0.00' },
  ],
  total: '800.00',
  seen: 'seen-1',
})
export const block = (changes: Partial<Block> = {}): Block => ({
  id: 'b1', court_ids: [5], starts_at: momentOf(TODAY, 15), ends_at: momentOf(TODAY, 19), reason: 'Net repair', by: 'Carla', ...changes,
})

/** Ben is signed in and four payments wait. */
export const counter = (api: Api) =>
  [LEO, MIA, ANA, RAMON].reduce(
    (all, of) => all.on(`GET /api/staff/payments/${of.id}`, payment(of)),
    api.on('GET /api/venue', venue()).on('GET /api/staff/me', me()).on('GET /api/staff/desk', desk()).on('POST /api/staff/quote', (request) => quote(request.postDataJSON() as QuoteRequest)),
  )
