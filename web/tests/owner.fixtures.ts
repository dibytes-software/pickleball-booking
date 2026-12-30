import type { BookingLine, Day, LinkInfo, Me, Settings, SetupStep } from '../src/lib/api'
import { me, NOW, slot, venue } from './fixtures'

// Answers for the pages of signing in, money and the owner. Passwords, codes and links are made up on purpose.

export const LINK = 'made-up-link-of-carla'
export const PASSWORD = 'made-up wet paddles'

export const carla = (changes: Partial<Me> = {}): Me => me({ id: 1, name: 'Carla', role: 'owner', ...changes })

export const linkInfo = (changes: Partial<LinkInfo> = {}): LinkInfo => ({
  purpose: 'invite', name: 'Ben', role: 'clerk', authenticator: null, needs_code: false, ...changes,
})
export const ownerInvited = () =>
  linkInfo({ name: 'Carla', role: 'owner', authenticator: { uri: 'otpauth://totp/Sample%20Venue:carla?issuer=made-up', key: 'MADEUPKEY2'.repeat(3) } })

export const BACKUP_CODES = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'J', 'K'].map((letter) => `MADE-UPUP-CODE-${letter.repeat(4)}`)

/** The venue as it is open: five courts (one switched off), two accounts, four people. */
export const settings = (changes: Partial<Settings> = {}): Settings => ({
  venue: {
    trade_name: 'Sample Venue',
    registered_name: 'Sample Sports Ventures Inc.',
    registered_address: '12 Sample Street, Quezon City',
    tin: '000000000',
    branch_code: '00000',
    public_address: '12 Sample Street, Quezon City',
    phone: '0917 000 0000',
    email: 'hello@venue.example',
    how_to_complain: 'Tell the counter, call us or write to us. We answer within 7 days.',
    photo_id: null,
    certificate_picture_id: 'c1',
  },
  courts: [1, 2, 3, 4, 5].map((id) => ({ id, name: `Court ${id}`, active: id !== 5 })),
  opening_hours: venue().opening_hours,
  prices: venue().prices,
  marked_dates: [
    { day: '2027-03-25', note: 'Maundy Thursday' },
    { day: '2027-03-26', note: 'Good Friday' },
    { day: '2028-01-01', note: '' },
  ],
  accounts: [
    { id: 1, method: 'gcash', bank_name: null, account_name: 'Sample Venue', account_number: '0917 000 0000', qr_picture_id: 'q1', active: true },
    { id: 2, method: 'bank', bank_name: 'Sample Bank', account_name: 'Sample Sports Ventures Inc.', account_number: '0012 3456 7890', qr_picture_id: null, active: false },
  ],
  staff: [
    { id: 1, name: 'Carla', email: 'carla@example.com', role: 'owner', active: true, invited: false, last_seen_at: NOW },
    { id: 2, name: 'Ben', email: 'ben@example.com', role: 'clerk', active: true, invited: false, last_seen_at: '2027-03-02T13:40:00Z' },
    { id: 3, name: 'Leo', email: 'leo@example.com', role: 'clerk', active: true, invited: true, last_seen_at: null },
    { id: 4, name: 'Ramon', email: 'ramon@example.com', role: 'clerk', active: false, invited: false, last_seen_at: '2027-01-14T06:00:00Z' },
  ],
  setup_missing: [],
  open: true,
  ...changes,
})

const ALL: SetupStep[] = ['venue', 'certificate', 'courts', 'opening_hours', 'prices', 'accounts', 'staff']

/** The first day: everything up to `done` is there, the rest is empty. */
export const firstDay = (done: SetupStep | 'nothing'): Settings => {
  const full = settings({ open: false })
  const missing = ALL.slice(done === 'nothing' ? 0 : ALL.indexOf(done) + 1)
  const has = (step: SetupStep) => !missing.includes(step)
  const noPrices = Array<null>(24).fill(null)
  return {
    ...full,
    venue: has('venue') ? { ...full.venue!, certificate_picture_id: has('certificate') ? 'c1' : null } : null,
    courts: has('courts') ? full.courts : [],
    opening_hours: has('opening_hours') ? full.opening_hours : [],
    prices: has('prices') ? full.prices : { weekday: noPrices, weekend: noPrices },
    marked_dates: [],
    accounts: has('accounts') ? full.accounts : [],
    staff: has('staff') ? full.staff : full.staff.slice(0, 1),
    setup_missing: missing,
  }
}

export const line = (name: string, day: Day, hour: number, changes: Partial<BookingLine> = {}): BookingLine => ({
  code: 'KT7-42Q', state: 'confirmed', name, slot: slot(day, hour), total: '400.00', checked_in_at: null, missed_at: null, ...changes,
})
