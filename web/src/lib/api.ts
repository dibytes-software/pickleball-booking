// What server and pages say to each other. Both sides follow this file.
//
// - Money is a string with two decimals: "400.00". Moments are RFC 3339 in UTC: "2027-03-03T11:00:00Z".
//   Days are "2027-03-03" and mean a day in Manila.
// - An answer that is not 2xx has the shape of ApiProblem.
// - Every POST, PUT and DELETE that changes something carries an Idempotency-Key: a UUID made once per form and
//   kept when the same form is sent again. The same key gives the same answer. Exceptions: sign-in, sign-out, quote.
// - Players: "Authorization: Booking <what stands after the # of the link>". The link is /booking#<code>.<secret>.
// - Staff links from emails: "Authorization: Link <what stands after the #>", on /staff/password#<token>.
// - Staff: a cookie that scripts cannot read. Requests that a page repeats by itself carry "Background: 1",
//   because only what a person does counts as use.
// - "Second-Step: 123456" (or a backup code) goes with each change marked [code]. While the setup is not finished
//   the server does not ask for it.
// - Lists longer than 50 come in pages: ask again with ?after=<next>.

export type Money = string
export type Moment = string
export type Day = string
export type Id = string

export type ApiProblem = {
  /** For programs. See the codes next to each call; the general ones are:
   *  "check_fields" 400, "sign_in" 401, "password_due" 403, "not_allowed" 403, "code_needed" 403, "not_found" 404,
   *  "other_request" 409, "too_many" 429, "too_big" 413, "wrong" 500, "busy" 503: the same request may be sent again */
  code: string
  /** For people. Says what happened and what to do next. */
  message: string
  /** One sentence per wrong field, keyed by the field's name in the request. */
  fields?: Record<string, string>
  data?: unknown
}

export type Page<T> = { rows: T[]; next: string | null }

// ---------------------------------------------------------------- words shared by all pages

export type Method = 'cash' | 'gcash' | 'maya' | 'bank'
type OnlineMethod = Exclude<Method, 'cash'>
export type DiscountKind = 'senior' | 'pwd' | 'athlete' | 'valor'
export type Discount = { kind: DiscountKind; id_number: string }
export type Company = { name: string; address: string; tin: string }

export type BookingState = 'held' | 'ran_out' | 'to_check' | 'rejected' | 'confirmed' | 'no_court' | 'refunded'

/** Court and hours that belong together. `hours` are the starts, in order. */
export type Slot = { court_id: number; court: string; day: Day; hours: Moment[]; starts_at: Moment; ends_at: Moment }

export type Amounts = {
  listed: Money
  before_vat: Money
  discount: Money
  vat: Money
  total: Money
  vatable_sales: Money
  vat_exempt_sales: Money
}

export type PaymentAccount = {
  id: number
  method: OnlineMethod
  bank_name: string | null
  account_name: string
  account_number: string
  qr_picture_id: Id | null
}

export type DocumentKind = 'invoice' | 'credit_memo' | 'payment_receipt'
export type DocumentLine = {
  id: Id
  kind: DocumentKind
  number: number | null
  issued_at: Moment
  total: Money
  /** Number of the invoice that a credit memo corrects. */
  corrects: number | null
}

// ---------------------------------------------------------------- everyone

/** GET /api/venue */
export type Venue = {
  now: Moment
  /** False until the owner has finished the setup. Then only trade_name (perhaps empty), test_copy, home and no_owner
   *  are filled. */
  open: boolean
  test_copy: boolean
  /** The first venue, whose owners also add venues for others. */
  home: boolean
  /** Only while it is not open: nobody can sign in as owner yet. */
  no_owner: boolean
  trade_name: string
  registered_name: string
  public_address: string
  phone: string
  email: string
  how_to_complain: string
  photo: { id: Id; width: number; height: number } | null
  certificate: { picture_id: Id | null; number: string | null }
  opening_hours: OpeningDay[]
  prices: Prices
  marked_dates: Day[]
  last_day: Day
}

/** weekday: 1 is Monday, 7 is Sunday. A weekday that is missing is closed. closes: 24 is midnight. */
export type OpeningDay = { weekday: number; opens: number; closes: number }
/** Price for each hour of the day, 0 to 23; null where there is none. */
export type Prices = { weekday: (Money | null)[]; weekend: (Money | null)[] }

/** GET /api/days/:day — free hours of one day. 400 "outside" before today or after last_day. */
export type DayView = {
  now: Moment
  day: Day
  /** Why nothing can be booked, if so: no opening hours that day, or every court blocked. */
  closed: 'no_hours' | 'blocked' | null
  courts: { id: number; name: string }[]
  /** Every opening hour of the day, also the past and full ones. */
  hours: { starts_at: Moment; price: Money; bookable: boolean; free_courts: number[] }[]
  /** The next day with a free hour, when this one has none. */
  next_free_day: Day | null
}

/** POST /api/quote — the price before anything is held. */
export type QuoteRequest = { hours: Moment[]; discount: DiscountKind | null }
export type Quote = { amounts: Amounts; lines: { starts_at: Moment; price: Money }[] }

/** POST /api/bookings — holds the hours for 15 minutes.
 *  409 "taken": someone was faster, data = DayView. 409 "two_holds". 400 "check_fields".
 *  400 "hours": not in a row, too many, too late, closed or too far ahead.
 *  "open_hours": too many hours wait for payment or for a clerk, 409 of this person, 429 of this internet connection. */
export type HoldRequest = {
  court_id: number | null
  hours: Moment[]
  name: string
  email: string
  mobile: string
  company: Company | null
  discount: Discount | null
}
export type HoldAnswer = { link: string; booking: PlayerBooking }

/** GET /api/booking — with the link. A wrong link is 404 "not_found", and one that a corrected address replaced is 410
 *  "link_replaced". */
export type PlayerBooking = {
  now: Moment
  code: string
  state: BookingState
  slot: Slot
  name: string
  amounts: Amounts
  discount_kind: DiscountKind | null
  hold_ends_at: Moment | null
  /** True while a proof is taken: held, or run out without proof. */
  takes_proof: boolean
  /** The venue closed the court. */
  closed_by_venue: boolean
  accounts: PaymentAccount[]
  proof: { method: Method; reference_number: string | null; sent_at: Moment } | null
  /** Sentence for the player, when state is "rejected". */
  reject_reason: string | null
  /** Money the venue still has for this booking, when state is "no_court". */
  to_settle: Money | null
  documents: DocumentLine[]
  /** Confirmed: GET /api/booking/qr.png gives the QR code for the door. */
  has_qr: boolean
}

/** POST /api/booking/proof — multipart: method, reference_number, picture (JPG, PNG or WebP up to 10 MB).
 *  Answers PlayerBooking. 409 "already_sent". After the hold also "open_hours", as for a new one. 400 "check_fields" with field "picture" for a file that is refused. */

/** GET /api/booking/documents/:id — the PDF. GET /api/booking/qr.png — picture. GET /api/pictures/:id — public picture. */

// ---------------------------------------------------------------- signing in

export type Role = 'clerk' | 'owner'

/** POST /api/staff/sign-in. 401 "wrong" (email or password), 401 "code_needed" (owner: ask for it, then send all three),
 *  401 "code_wrong", 423 "locked". Answers Me. */
export type SignInRequest = { email: string; password: string; code?: string }

/** GET /api/staff/me. POST /api/staff/sign-out answers 204. */
export type Me = {
  now: Moment
  id: number
  name: string
  role: Role
  /** The password is 30 days old: only /api/staff/password works until it is changed. */
  password_due: boolean
  signed_in_until: Moment
  /** Steps of the first-day setup that are missing. Empty when the venue is open. */
  setup_missing: SetupStep[]
  test_copy: boolean
  /** The first venue: its owners also have the page "Venues". */
  home: boolean
}

/** POST /api/staff/password — own password. 400 "check_fields". [code] for owners. The answer sets a new cookie, and the
 *  one of before ends. */
export type ChangePasswordRequest = { old_password: string; new_password: string }

/** POST /api/staff/password/forgot — always 204, whether or not the address exists. */
export type ForgotRequest = { email: string }

/** GET /api/staff/link — what an email link is for. 404 when it was used, is too old or is unknown. */
export type LinkInfo = {
  purpose: 'invite' | 'reset'
  name: string
  role: Role
  /** Owner's invitation: the authenticator key to scan or type. */
  authenticator: { uri: string; key: string } | null
  /** Owner's reset: a code or a backup code has to go with the new password. */
  needs_code: boolean
}
/** GET /api/staff/link/qr.png, with the same link: `authenticator.uri` as a QR code. 404 without an authenticator. */
/** POST /api/staff/link. The answer holds the owner's backup codes, shown once. */
export type UseLinkRequest = { password: string; code?: string }
export type UseLinkAnswer = { backup_codes: string[] }

/** POST /api/staff/first — the first owner of the installation, with the setup code from its settings. 400 "check_fields"
 *  for a wrong one. 409 "owner_exists". The link is the one of an invitation. */
export type FirstRequest = { code: string; name: string; email: string }
export type FirstAnswer = { link: string }

// ---------------------------------------------------------------- venues for others, only at the first venue

/** GET /api/staff/venues */
export type Venues = {
  /** New names stand in front of this: "booking.example". */
  home: string
  /** So many more fit in. */
  places: number
  venues: VenueLine[]
}
export type VenueLine = {
  address: string
  /** Its name in the copies. */
  database: string
  trade_name: string | null
  state: 'opening' | 'away' | 'waits_for_owner' | 'setup' | 'open'
}
/** POST /api/staff/venues [code] — adds a venue, or with `again` makes a new link while its owner has not come.
 *  `address` is a name such as "north", or a whole address. 409 "no_place", "owner_exists". */
export type VenueRequest = { address: string; name: string; email: string; again?: true }
/** The link is shown once. */
export type VenueAdded = { address: string; link: string }

// ---------------------------------------------------------------- the desk

/** GET /api/staff/desk?day= — asked every 5 seconds with Background: 1. Without day: today. */
export type Desk = {
  now: Moment
  /** Oldest first, at most 50. */
  to_check: PaymentLine[]
  to_check_total: number
  to_settle_total: number
  paper_missing_total: number
  day: DeskDay
}
export type PaymentLine = {
  id: Id
  code: string
  name: string
  slot: Slot
  amount_due: Money
  method: Method
  sent_at: Moment
  urgent: boolean
  /** The hours were gone or play had started when it came back; see To settle. */
}

export type DeskDay = {
  day: Day
  opens: number | null
  closes: number | null
  courts: { id: number; name: string }[]
  /** Only hours that are taken. */
  taken: DeskHour[]
  /** Prices of the opening hours of that day. */
  prices: { starts_at: Moment; price: Money }[]
}
export type DeskHour = {
  starts_at: Moment
  court_id: number
  what: 'held' | 'to_check' | 'confirmed' | 'block'
  /** Booking: code and name. */
  code: string | null
  name: string | null
  checked_in: boolean
  missed: boolean
  /** While it is held. */
  hold_ends_at: Moment | null
  block_id: Id | null
  reason: string | null
}

/** GET /api/staff/payments/:id. The picture: GET /api/staff/payments/:id/picture, 404 also for whoever is not signed in. */
export type PaymentRecord = {
  now: Moment
  id: Id
  booking: BookingLine
  amounts: Amounts
  discount: Discount | null
  company: Company | null
  amount_due: Money
  method: Method
  reference_number: string | null
  has_picture: boolean
  sent_at: Moment
  urgent: boolean
  /** Not empty: approving needs a written reason. */
  used_before: { what: 'number' | 'picture'; code: string; day: Day }[]
  decision: Decision | null
  /** Before the BIR permit: approving may carry the number of the paper invoice. */
  paper_invoice: boolean
  /** The accounts that players see, to look the money up in the right one. */
  account: PaymentAccount | null
}
export type RejectReason = 'no_money' | 'wrong_amount' | 'number_not_found' | 'used_before' | 'other'
export type Decision = {
  what: 'approved' | 'rejected'
  by: string
  at: Moment
  reject_reason: RejectReason | null
  note: string | null
}

/** POST /api/staff/payments/:id/reference */
export type CorrectReferenceRequest = { reference_number: string }

/** POST /api/staff/payments/:id/approve. All decisions answer PaymentRecord.
 *  409 "decided": "Already approved by Ben, 5:12 PM", data = PaymentRecord. 400 "too_little". 400 "reason_needed" (used before). */
export type ApproveRequest = { amount_arrived: Money; reuse_reason?: string }
/** POST /api/staff/payments/:id/reject */
export type RejectRequest = { reason: RejectReason; note?: string; amount_arrived: Money }
/** POST /api/staff/payments/:id/take-back — a wrong rejection. The payment is to check again, or stands on To settle. */

/** POST /api/staff/quote — the price of a walk-in before it is entered. As /api/quote, but also for the hour that is
 *  running and, with `paper`, for hours in the past. Answers Quote. */
export type StaffQuoteRequest = QuoteRequest & { paper: boolean }

/** POST /api/staff/walk-ins. 409 "taken", data = DeskDay. 400 "reason_needed", data = PaymentRecord['used_before']: the
 *  number was used before, nothing is saved, and it goes through with a reuse_reason. Answers WalkInAnswer. */
export type WalkInRequest = {
  court_id: number
  hours: Moment[]
  name: string
  email: string | null
  mobile: string | null
  method: Method
  reference_number: string | null
  /** With a legal discount: staff has seen the card. */
  discount: Discount | null
  company: Company | null
  /** Sold on paper during an outage. The hours may lie in the past. */
  paper: { number: string; date: Day } | null
  reuse_reason?: string
}
/** The counter screen shows `link` as a QR code when there is no email. */
export type WalkInAnswer = { link: string; booking: BookingRecord }

/** POST /api/staff/blocks/look — what a block would hit. Changes nothing. */
export type BlockLookRequest = { court_ids: number[]; starts_at: Moment; ends_at: Moment }
export type BlockHits = {
  hits: { booking: BookingLine; hours_lost: number; to_settle: Money }[]
  total: Money
  /** Sent back with the block, so that nothing is hit that nobody saw. */
  seen: string
}
/** POST /api/staff/blocks. 409 "hits_changed", data = BlockHits. Answers Block. */
export type BlockRequest = BlockLookRequest & { reason: string; seen: string }
/** PUT /api/staff/blocks/:id — shorter or fewer courts, never more. DELETE /api/staff/blocks/:id removes it. */
/** GET /api/staff/blocks — running and coming ones: Page<Block>. GET /api/staff/blocks/:id is one of them, or 404. */
export type Block = {
  id: Id
  court_ids: number[]
  starts_at: Moment
  ends_at: Moment
  reason: string
  by: string
}

// ---------------------------------------------------------------- at the door

/** POST /api/staff/check-in. `code` is what the camera read, or a booking code that was typed. */
export type CheckInRequest = { code: string; card_seen?: boolean }
export type DoorAnswer = {
  /** in: counted now. card: look at the card first, then send again with card_seen, or use no-card. */
  answer: 'in' | 'card' | 'already_in' | 'wrong_day' | 'not_approved' | 'replaced' | 'ended' | 'not_found'
  /** "Court 2, 7 to 8 PM, Ana, paid" and so on. */
  sentence: string
  booking: BookingLine | null
  /** paper_number: the paper invoice noted on the booking, which no-card cancels. */
  card: { kind: DiscountKind; id_number: string; name: string; to_pay_without: Money; paper_number: string | null } | null
}
/** POST /api/staff/bookings/:code/no-card — the player pays the difference. Answers BookingRecord. With a paper_number
 *  noted, the number read on the paper has to come along: 400 with fields.paper_number without it. 400 "reason_needed" as for
 *  a walk-in. */
export type NoCardRequest = { method: Method; reference_number: string | null; paper_number?: string; reuse_reason?: string }
/** POST /api/staff/bookings/:code/undo-check-in, /missed, /undo-missed answer BookingRecord. */

// ---------------------------------------------------------------- bookings

export type BookingLine = {
  code: string
  state: BookingState
  name: string
  slot: Slot
  total: Money
  checked_in_at: Moment | null
  missed_at: Moment | null
}

/** POST /api/staff/bookings/find { q, day, after }, each only if asked for — changes nothing. q: part of a name, mobile number,
 *  booking code or reference number. Page<BookingLine> */

/** GET /api/staff/bookings/:code */
export type BookingRecord = {
  now: Moment
  booking: BookingLine
  channel: 'online' | 'counter' | 'paper'
  made_at: Moment
  made_by: string | null
  email: string | null
  mobile: string | null
  company: Company | null
  discount: Discount | null
  amounts: Amounts
  payments: {
    id: Id
    purpose: 'booking' | 'difference'
    method: Method
    reference_number: string | null
    amount_due: Money
    amount_arrived: Money | null
    refunded_total: Money
    sent_at: Moment
    decision: Decision | null
  }[]
  documents: DocumentLine[]
  paper_needed: boolean
  paper_number: string | null
  paper_date: Day | null
  to_settle: SettleLine[]
  emails: {
    id: Id
    kind: EmailKind
    to: string | null
    state: 'waiting' | 'sent' | 'delivered' | 'not_sent' | 'did_not_arrive'
    created_at: Moment
    sent_at: Moment | null
  }[]
  history: LogLine[]
  /** What this person may do with this booking right now, so that pages show no dead buttons. */
  may: ('move' | 'refund' | 'reverse' | 'missed' | 'undo_missed' | 'undo_check_in' | 'send_again' | 'paper_number' | 'correct_invoice')[]
  /** How many hours a new time has to have. null when it cannot be moved. */
  hours_to_move: number | null
}
export type EmailKind =
  | 'checking' | 'yours' | 'not_accepted' | 'closed_court' | 'new_time' | 'new_link' | 'money_back'
  | 'set_password' | 'todays_bookings' | 'waited_long' | 'account_changed' | 'trouble'

/** All of these answer BookingRecord.
 *  POST /api/staff/bookings/:code/contact — another email address gets a new private link, and the old one stops working,
 *  also when the address is only taken away. */
export type ContactRequest = { name: string; email: string | null; mobile: string | null }
/** POST /api/staff/bookings/:code/send-again — the last email once more; a paper in it says REPRINT.
 *  Without any email so far, the invoice goes out.
 *  POST /api/staff/bookings/:code/move — also gives a booking on To settle its new time. 409 "taken", data = DeskDay. */
export type MoveRequest = { court_id: number; hours: Moment[] }
/** POST /api/staff/bookings/:code/refund. 400 "too_much". */
export type RefundRequest = {
  to_settle_id: Id | null
  amount: Money
  method: Method
  reference_number: string | null
  refunded_on: Day
  reason: string
}
/** POST /api/staff/bookings/:code/reverse — owner. */
export type ReverseRequest = { reason: string }
/** POST /api/staff/bookings/:code/paper-number. 409 "number_used". */
export type PaperNumberRequest = { number: string; date: Day }
/** POST /api/staff/bookings/:code/correct-invoice — owner: credit memo and a new invoice with these details. */
export type CorrectInvoiceRequest = { name: string; company: Company | null; reason: string }

/** GET /api/staff/documents/:id — the PDF, marked REPRINT. 404 also for whoever is not signed in. */

// ---------------------------------------------------------------- to settle

/** GET /api/staff/to-settle — open entries, oldest first. Page<SettleLine> */
export type SettleLine = {
  id: Id
  booking: BookingLine
  why: 'slot_gone' | 'closed_court' | 'wrong_amount' | 'extra_amount'
  amount: Money
  /** The payment it is about. A booking that lost its court has one entry for each payment. */
  method: Method
  purpose: 'booking' | 'difference'
  created_at: Moment
  mobile: string | null
  email: string | null
  closed: { how: 'new_time' | 'refund' | 'no_money' | 'other'; by: string; at: Moment; note: string | null } | null
}
/** POST /api/staff/to-settle/:id/close — without a refund. Answers 204. 409 "not_possible": "other" is no way out for
 *  a booking that lost its court ("slot_gone", "closed_court"). */
export type CloseSettleRequest = { how: 'no_money' | 'other'; note: string }

// ---------------------------------------------------------------- money

/** GET /api/staff/money/:day */
export type MoneyDay = {
  day: Day
  methods: { method: Method; came_in: Money; went_out: Money }[]
  came_in: Money
  went_out: Money
  net: Money
}
/** GET /api/staff/paper-missing — paid bookings without an invoice or a paper number. Page<BookingLine> */

/** GET /api/staff/success?period=month|90d — owner. */
export type Success = {
  from: Day
  to: Day
  numbers: { name: 'decided_in_time' | 'no_double_booking' | 'booked_online' | 'without_number'; value: string; goal: string; reached: boolean | null }[]
}

/** Owner: GET /api/staff/downloads/<file>?from=&to= with <file> = sales.csv, discounts.csv, bookings.csv, payments.csv, log.csv
 *  (discounts.csv holds ID numbers and needs a fresh code), and GET /api/staff/downloads/everything.zip, for one minute
 *  after POST /api/staff/downloads/everything with a fresh code. */

// ---------------------------------------------------------------- settings (owner)

export type SetupStep = 'venue' | 'certificate' | 'courts' | 'opening_hours' | 'prices' | 'accounts' | 'staff'

/** GET /api/staff/settings */
export type Settings = {
  venue: VenueDetails | null
  courts: Court[]
  opening_hours: OpeningDay[]
  prices: Prices
  marked_dates: { day: Day; note: string }[]
  accounts: (PaymentAccount & { active: boolean })[]
  staff: StaffLine[]
  setup_missing: SetupStep[]
  open: boolean
}
/** Each of these answers Settings.
 *  PUT /api/staff/settings/venue [code] */
export type VenueDetails = {
  trade_name: string
  registered_name: string
  registered_address: string
  /** 9 digits, and 3 to 5 for the branch. */
  tin: string
  branch_code: string
  public_address: string
  phone: string
  email: string
  how_to_complain: string
  photo_id: Id | null
  certificate_picture_id: Id | null
}
/** POST /api/staff/settings/pictures — multipart: use (photo, certificate, account), picture. Answers { id, width, height }. */

/** POST /api/staff/settings/courts, PUT /api/staff/settings/courts/:id.
 *  409 "has_bookings", data = BookingLine[]: switching off is refused. */
export type Court = { id: number; name: string; active: boolean }
export type CourtRequest = { name: string; active: boolean }
/** PUT /api/staff/settings/opening-hours */
export type OpeningHoursRequest = { days: OpeningDay[] }
/** PUT /api/staff/settings/prices */
export type PricesRequest = Prices
/** PUT /api/staff/settings/marked-dates */
export type MarkedDatesRequest = { dates: { day: Day; note: string }[] }
/** POST /api/staff/settings/accounts [code], PUT /api/staff/settings/accounts/:id [code] */
export type AccountRequest = Omit<PaymentAccount, 'id'> & { active: boolean }

/** POST /api/staff/settings/staff [code] sends the invitation. PUT /api/staff/settings/staff/:id [code].
 *  POST /api/staff/settings/staff/:id/invite sends a new link. */
export type StaffLine = { id: number; name: string; email: string | null; role: Role; active: boolean; invited: boolean; last_seen_at: Moment | null }
export type StaffRequest = { name: string; email: string; role: Role; active: boolean }

/** POST /api/staff/setup/finish — opens booking. 409 "setup_missing", data = SetupStep[]. Answers Settings. */

/** GET /api/staff/bir */
export type Bir = {
  certificate_number: string | null
  certificate_date: Day | null
  permit_number: string | null
  permit_date: Day | null
  range_from: number
  range_to: number
  last_invoice: number
  last_credit_memo: number
  /** Set: approvals make emailed invoices since then. */
  invoices_since: Moment | null
}
/** PUT /api/staff/bir [code]. With `confirm` and all numbers in, invoices start now. Answers Bir. */
export type BirRequest = {
  certificate_number: string | null
  certificate_date: Day | null
  permit_number: string | null
  permit_date: Day | null
  range_from: number
  range_to: number
  confirm: boolean
}
/** GET /api/staff/bir/samples/invoice.pdf, /credit-memo.pdf, /payment-receipt.pdf */

/** GET /api/staff/log?from=&to=&who=&action=&after= — newest first. Page<LogLine> */
export type LogLine = {
  id: number
  at: Moment
  who: string
  action: string
  /** What happened, in words. */
  sentence: string
  code: string | null
  old_value: Record<string, unknown> | null
  new_value: Record<string, unknown> | null
  reason: string | null
}

/** POST /api/staff/privacy/find — changes nothing. */
export type PersonRequest = { email?: string; mobile?: string }
export type PersonFound = {
  bookings: BookingLine[]
  pictures: number
  emails: number
  /** What the tax rules keep, in sentences. */
  stays: string[]
}
/** POST /api/staff/privacy/delete [code]. Answers what was cleared and what stays. */
export type PersonDeleted = { cleared: { bookings: number; pictures: number; emails: number }; stays: string[] }
