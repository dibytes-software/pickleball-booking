import type { Amounts, ApiProblem, Day, DayView, HoldAnswer, Me, Moment, PlayerBooking, Quote, QuoteRequest, Slot, Venue } from '../src/lib/api'
import { add, dayOf, endOf, momentOf } from '../src/lib/format.ts'

// The "test venue" of the requirements: 5 courts, 6 AM to 11 PM, 300 pesos on weekdays before 4 PM, 400 after,
// 450 on weekends. It is Wednesday 3 March 2027, 5:15 PM in Manila. All names and numbers are invented.
// Each function gives a complete answer of the contract; pass only what your case changes.

export const NOW: Moment = '2027-03-03T09:15:00Z'
export const TODAY: Day = '2027-03-03'
export const LAST_DAY: Day = '2027-04-02'
export const SECRET = 'KT742Q.made-up-link-of-ana'

const hoursOfDay = (price: (hour: number) => string) =>
  Array.from({ length: 24 }, (_, hour) => (hour >= 6 && hour < 23 ? price(hour) : null))

export const venue = (changes: Partial<Venue> = {}): Venue => ({
  now: NOW,
  open: true,
  test_copy: false,
  home: false,
  no_owner: false,
  trade_name: 'Sample Venue',
  registered_name: 'Sample Sports Ventures Inc.',
  public_address: '12 Sample Street, Quezon City',
  phone: '0917 000 0000',
  email: 'hello@venue.example',
  how_to_complain: 'Tell the counter, call us or write to us. We answer within 7 days.',
  photo: null,
  certificate: { picture_id: 'c1', number: null },
  opening_hours: [1, 2, 3, 4, 5, 6, 7].map((weekday) => ({ weekday, opens: 6, closes: 23 })),
  prices: { weekday: hoursOfDay((hour) => (hour < 16 ? '300.00' : '400.00')), weekend: hoursOfDay(() => '450.00') },
  marked_dates: [],
  last_day: LAST_DAY,
  ...changes,
})

/** `free` names the free courts of single hours; all other hours have all five courts. */
export const dayView = (day: Day = TODAY, free: Record<number, number[]> = {}, changes: Partial<DayView> = {}): DayView => {
  const weekend = [0, 6].includes(new Date(`${day}T00:00:00Z`).getUTCDay())
  const starts = Array.from({ length: 17 }, (_, count) => count + 6)
  return {
    now: NOW,
    day,
    closed: null,
    courts: [1, 2, 3, 4, 5].map((id) => ({ id, name: `Court ${id}` })),
    hours: starts.map((hour) => {
      const starts_at = momentOf(day, hour)
      const bookable = Date.parse(starts_at) > Date.parse(NOW)
      return {
        starts_at,
        price: weekend ? '450.00' : hour < 16 ? '300.00' : '400.00',
        bookable,
        free_courts: bookable ? (free[hour] ?? [1, 2, 3, 4, 5]) : [],
      }
    }),
    next_free_day: null,
    ...changes,
  }
}

/** The evening of the drawing: 5 and 6 PM full, two courts free at 7 PM. */
export const tonight = (changes: Partial<DayView> = {}) =>
  dayView(TODAY, { 17: [], 18: [], 19: [2, 5], 20: [2], 21: [1, 2, 4] }, changes)
export const fullDay = (changes: Partial<DayView> = {}) =>
  dayView(TODAY, Object.fromEntries(Array.from({ length: 24 }, (_, hour) => [hour, []])), { next_free_day: '2027-03-06', ...changes })

/** The same day after somebody else took this court. */
export const without = (view: DayView, court: number): DayView => ({
  ...view,
  hours: view.hours.map((hour) => ({ ...hour, free_courts: hour.free_courts.filter((free) => free !== court) })),
})

export const amounts = (listed: string, changes: Partial<Amounts> = {}): Amounts => ({
  listed, before_vat: '357.14', discount: '0.00', vat: '42.86', total: listed, vatable_sales: '357.14', vat_exempt_sales: '0.00', ...changes,
})
const DISCOUNTED: Record<string, Partial<Amounts>> = {
  senior: { discount: '71.43', vat: '0.00', total: '285.71', vatable_sales: '0.00', vat_exempt_sales: '285.71' },
  athlete: { discount: '71.43', vat: '34.29', total: '320.00', vatable_sales: '285.71' },
}
DISCOUNTED.pwd = DISCOUNTED.senior
DISCOUNTED.valor = DISCOUNTED.athlete

/** The discounts are right for one hour of 400 pesos, the case of SC-13. */
export const quote = ({ hours, discount }: QuoteRequest): Quote => {
  const lines = hours.map((starts_at) => ({
    starts_at,
    price: dayView(dayOf(starts_at)).hours.find((hour) => hour.starts_at === starts_at)?.price ?? '400.00',
  }))
  return { amounts: amounts(add(lines.map((line) => line.price)), discount ? DISCOUNTED[discount] : {}), lines }
}

export const slot = (day: Day = TODAY, hour = 19, count = 1, court = 2): Slot => {
  const hours = Array.from({ length: count }, (_, more) => momentOf(day, hour + more))
  return { court_id: court, court: `Court ${court}`, day, hours, starts_at: hours[0], ends_at: endOf(hours) }
}

const PROOF: PlayerBooking['proof'] = { method: 'gcash', reference_number: '5021334771209', sent_at: '2027-03-03T09:09:00Z' }

/** A hold with 14:32 left. */
export const held = (changes: Partial<PlayerBooking> = {}): PlayerBooking => ({
  now: NOW,
  code: 'KT7-42Q',
  state: 'held',
  slot: slot(),
  name: 'Ana Reyes',
  amounts: amounts('400.00'),
  discount_kind: null,
  hold_ends_at: '2027-03-03T09:29:32Z',
  takes_proof: true,
  closed_by_venue: false,
  accounts: [
    { id: 1, method: 'gcash', bank_name: null, account_name: 'Sample Venue', account_number: '0917 000 0000', qr_picture_id: 'q1' },
    { id: 2, method: 'maya', bank_name: null, account_name: 'Sample Venue', account_number: '0917 000 0001', qr_picture_id: null },
    { id: 3, method: 'bank', bank_name: 'Sample Bank', account_name: 'Sample Sports Ventures Inc.', account_number: '0012 3456 7890', qr_picture_id: null },
  ],
  proof: null,
  reject_reason: null,
  to_settle: null,
  documents: [],
  has_qr: false,
  ...changes,
})
export const ranOut = (changes: Partial<PlayerBooking> = {}) => held({ state: 'ran_out', hold_ends_at: null, ...changes })
export const toCheck = (changes: Partial<PlayerBooking> = {}) =>
  held({ state: 'to_check', hold_ends_at: null, takes_proof: false, proof: PROOF, ...changes })
export const confirmed = (changes: Partial<PlayerBooking> = {}) =>
  toCheck({
    state: 'confirmed',
    has_qr: true,
    documents: [{ id: 'd1', kind: 'invoice', number: 118, issued_at: NOW, total: '400.00', corrects: null }],
    ...changes,
  })
export const holdAnswer = (): HoldAnswer => ({ link: `/booking#${SECRET}`, booking: held() })

export const me = (changes: Partial<Me> = {}): Me => ({
  now: NOW,
  id: 2,
  name: 'Ben',
  role: 'clerk',
  password_due: false,
  signed_in_until: '2027-03-03T17:00:00Z',
  setup_missing: [],
  test_copy: false,
  home: false,
  ...changes,
})

export const problem = (code: string, message: string, more: Partial<ApiProblem> = {}): ApiProblem => ({ code, message, ...more })
