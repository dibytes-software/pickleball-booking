---
name: pickleball-booking
kind: operational
workload:
  reads_per_s: 40
  writes_per_s: 2
  read_write_ratio: "20:1"
  concurrent_users: 200
  dataset_gb: 3
  growth: "+0.6 GB a year after the first six months; worst case 7 GB after year one, if every court hour is sold online one by one"
  hot_keys: "tonight's court hours and the list of payments to check, both around 5 PM"
slo:
  response_time_ms: { p50: 100, p95: 300, p99: 1000 }
  error_rate_max: 0.001
  availability: 0.995
  window: 30d
  load_model: open
  samples_min: 1000
  measured_at: "at the server's door, from a load generator in the same region, waiting time included; the limits per connection are raised on the test copy for this test"
model:
  primary: relational
  store: postgres@18
  normalization: normalized
  schema: migrations/
  indexes:
    court_hour_pk: { columns: [starts_at, court_id], query: "free hours of one day (FR-1) and who gets an hour (FR-6)" }
    booking_to_check: { columns: [proof_at], query: "payments to check, oldest first; only rows in that state (FR-15)" }
    booking_held: { columns: [hold_ends_at], query: "holds that ran out; only rows in that state (FR-7)" }
    booking_code: { columns: [code], query: "check-in and search by booking code (FR-25, FR-27)" }
    booking_email: { columns: [email_key], query: "limit on unpaid holds, search, deletion on request (FR-8, FR-27, FR-60)" }
    booking_mobile: { columns: [mobile_key], query: "limit on unpaid holds, search, deletion on request (FR-8, FR-27, FR-60)" }
    booking_name: { columns: [name], query: "search by part of a name, trigram index (FR-27)" }
    booking_play_day: { columns: [play_day, starts_at], query: "bookings of one day: desk, morning list, clean-up (FR-24, FR-58, FR-61)" }
    payment_reference: { columns: [reference_key], query: "reused number and search (FR-17, FR-27)" }
    payment_picture: { columns: [file_hash], query: "the very same picture (FR-17)" }
    payment_similar: { columns: [method, amount_due], query: "candidates for the picture comparison (FR-17)" }
    payment_day: { columns: [arrived_on, method], query: "closing totals (FR-48)" }
    document_number: { columns: [kind, number], query: "next number, search, no duplicates (FR-35)" }
    document_day: { columns: [issued_on, kind], query: "sales list and discount list for a period (FR-41)" }
    to_settle_open: { columns: [created_at], query: "open entries of the To settle list; only open rows (FR-22)" }
    email_due: { columns: [next_try_at], query: "emails that wait; only rows not yet accepted (FR-57)" }
    email_sent: { columns: [kind, sent_at], query: "emails of one kind that left within a day, before the next one leaves (NFR-32)" }
    log_booking: { columns: [booking_id, id], query: "history of one booking (FR-55)" }
    log_day: { columns: [at], query: "whole log by day (FR-55)" }
integrity:
  isolation: read-committed
  transactions:
    hold: { invariant: "one owner per court and hour; at most 2 unpaid holds, and 8 unpaid or unchecked hours, per email or mobile number; 6 and 24 per internet connection; three quarters of a day for everybody", technique: "one transaction; primary key (starts_at, court_id) picks the winner; hours inserted in order; lock per email, mobile number, connection and day; run-out holds freed in the same step" }
    proof: { invariant: "a hold becomes a payment to check once; hours stay with it, or are claimed again, or the money goes to To settle", technique: "SELECT FOR UPDATE on the booking, then the server clock, then the primary key" }
    decide: { invariant: "one decision per payment; one document per approval; no gap in the numbers; one email", technique: "SELECT FOR UPDATE on the payment, state compared before the change, number row updated in the same transaction" }
    walk_in: { invariant: "same key as online holds; confirmed and invoiced together or not at all", technique: "one transaction; primary key" }
    block: { invariant: "hours belong to the block; every booking it hits is settled or ended", technique: "bookings locked in order of id; hours handed over in one transaction" }
    move: { invariant: "old hours freed and new hours taken together, or nothing changes", technique: "SELECT FOR UPDATE on the booking; primary key" }
    reverse: { invariant: "approval undone, credit memo made and QR code off together; hours stay taken", technique: "SELECT FOR UPDATE on the payment; number row in the same transaction" }
    refund: { invariant: "refunds never add up to more than what arrived", technique: "atomic update of refunded_total with a CHECK constraint" }
    check_in: { invariant: "a code counts once", technique: "compare-and-set on checked_in_at" }
    paper_sale: { invariant: "a paper number is used once; the hour is free", technique: "unique index on the paper number; cancelled numbers in a table of their own; primary key" }
  idempotency: { key: "a random id the page makes for each form, sent as Idempotency-Key, unique in the database next to the first answer, kept 24 hours; each email uses its own id towards Resend" }
  trust_model: trusted-deployment
  weak_lies: [input-validation, restore-digests, multiple-time-sources]
  constraints: ["primary key court_hour (starts_at, court_id)", "check starts_at is on the hour", "unique booking code", "unique sales_document (kind, number)", "unique paper number", "check total = before_vat - discount + vat", "check refunded_total <= amount_arrived", "unique request id", "no update or delete on sales_document and activity_log"]
evolution:
  encoding: json
  compatibility: both
  migrations: expand-contract
  tool: sqlx migrate
durability:
  replication: none
  failover: manual
  fault_model: partial-failure
  backup: { frequency: "point in time, daily and weekly on Railway; hourly encrypted copy outside; nightly encrypted copy in the Philippines", rpo_s: 300, rto_s: 14400, drill: "before opening and every 6 months, into a separate database" }
derived:
  emails: { source: "booking, payment, sales_document", mechanism: outbox, rerun: idempotent, freshness_s: 60, reconcile: "pickleball-booking check emails" }
  document_files: { source: "sales_document", mechanism: outbox, rerun: idempotent, freshness_s: 60, reconcile: "pickleball-booking check document-files" }
  outside_copy_hourly: { source: "all tables except screenshot and document_file", mechanism: batch, rerun: idempotent, freshness_s: 3600, reconcile: "pickleball-booking check hourly-copy" }
  philippine_copy_nightly: { source: "all tables except screenshot; of document_file only months not yet archived", mechanism: batch, rerun: idempotent, freshness_s: 86460, reconcile: "pickleball-booking check nightly-copy" }
  tax_archive_monthly: { source: "sales_document, document_file, payments that belong to a sale, activity_log, all of one closed month", mechanism: batch, rerun: idempotent, freshness_s: 2678460, reconcile: "pickleball-booking check tax-archive" }
retention:
  personal_data:
    player_name: { purpose: "booking, door, invoice", retention: "10 years after the year of the sale; 6 months after a rejection; 30 days for an unpaid hold" }
    email: { purpose: "QR code, invoice, news about the booking", retention: "6 months after the day of play or a rejection; 30 days for an unpaid hold" }
    mobile_number: { purpose: "urgent calls, search at the counter", retention: "6 months after the day of play or a rejection; 30 days for an unpaid hold" }
    screenshot: { purpose: "proof of payment", retention: "6 months after the day of play or a rejection" }
    reference_number_and_picture_fingerprint: { purpose: "catch reused proof; books", retention: "10 years after the year of the sale; kept without the name after a rejection" }
    discount_id_number: { purpose: "the BIR asks for it with every 20% discount", retention: "10 years after the year of the sale" }
    sign_of_an_internet_connection: { purpose: "the limits for one connection", retention: "as long as the booking waits for money or for a clerk" }
    sign_of_an_unknown_email: { purpose: "wrong sign-ins lock the same for everybody", retention: "until the second night after the last try" }
    company_details: { purpose: "invoice in a company's name", retention: "10 years after the year of the sale" }
    staff_email_and_password_hash: { purpose: "sign-in", retention: "6 months after the account is switched off; the name stays in the log" }
  deletion: { sla_days: 30, covers_derived: true, path: "owner page Personal data: one transaction clears the rows at once; copies age out after 5 hours (a download of everything, if a bucket for it is set up), 2 days (hourly), 14 nights (Philippines), 27 days (Railway weekly backup) and 30 days (Resend)" }
  minimization: "no player accounts, no birth dates, no photos of ID cards, no wallet or card passwords; contact details are shortened in the log; internet addresses are never written down, only a sign made with SECRET_KEY, from which nobody without that key can work them out"
---
# Data record: court booking for one venue, and for each further one

This is the contract the build follows. The numbers come from the owner's answers in `client-review.md` (A-35, A-43, A-49, A-51, A-77, A-83, A-104, A-105, A-108, A-109, A-115).

## Systems of record and derived data

PostgreSQL holds the one true version of every fact. Nothing else is ever written first.

| Fact | Table | Who writes it |
|---|---|---|
| Who has a court for an hour | `court_hour`, one row per court and hour that is taken. No row means free. | holds, proofs, walk-ins, blocks, moves, clean-up |
| A booking and where it stands | `booking`, `booking_line` (hours and their price at that moment) | the same |
| Money that arrived, and who decided | `payment` | proof, decision, walk-in, refund |
| Which payments have a picture that looks the same | `same_picture`, worked out once for each payment | proof, or the desk when it opens the payment |
| Where a waiting booking came from, and wrong sign-ins with unknown emails | `booking_connection`, `unknown_sign_in`. Not in "Download everything" | holds, proofs, sign-in, clean-up |
| Payment pictures | `screenshot`, made anew at about 200 KB | proof, clean-up |
| Money without a court | `to_settle` | late proof, block, wrong amount, refund, move |
| Invoices, credit memos, payment receipts | `sales_document`, `number_series` | approval, walk-in, reversal, refund |
| Who did what | `activity_log`, each entry carries a check value of the one before | every change by staff |
| Settings | `venue`, `court`, `opening_hours`, `price`, `marked_date`, `payment_account` | owner |
| Staff | `staff`, `session`, `staff_link`, `backup_code` | owner, the person |

Copies made from it: emails, invoice files, the hourly copy, the nightly copy, the monthly tax archive. Each one has a maximum age and a check that compares it with the source. Free hours, closing totals and the four success numbers are worked out when someone looks. They are not stored, so they cannot be wrong.

Pages are not copies either. The desk asks again every 5 seconds and shows the time of its list.

## More than one venue

Every venue has a database of its own on the same PostgreSQL, with these same tables, so all of this page holds for each one. Number series, the chain of the log, locks, clean-up, copies and "Download everything" never cross from one to another. The numbers of the load at the top are those of one venue.

| Fact | Table | Who writes it |
|---|---|---|
| Which other venues exist: database and address | `other_venue`, filled only in the database of the first venue | the function `open_venue`, when an owner adds one on the page "Venues". Otherwise the app may only read it |
| Which empty databases wait for a venue | `venue_place`, as above | `migrate`, with the login that owns the tables. `open_venue` takes one out |

Both lists are in the copies of the first venue, because a restore needs them. They are not in "Download everything", because they are not about that venue. Only its log says which venues its owners have added. A staff member who works at two venues, or a player who books at two, is two people here: nothing connects them, and each venue answers for its own.

## Dataflow

1. A change and the emails it causes are saved in one transaction. There is no moment where a booking is approved and the email is forgotten.
2. A worker inside the app takes waiting emails, makes the PDF if there is one, and hands both to Resend. It tries again after 1, 5, 15 and 60 minutes, then every hour for 3 days. Resend recognises a repeated email for 24 hours. If the words changed since a try whose answer was lost, Resend refuses the repetition without saying whether that try went out. Then the email waits at least 5 minutes for Resend's delivery report. Before a try that Resend would not recognise, so after a day or with changed words, the app asks Resend whether it has this email already, and sends it only if not. That needs a key with "Full access". With "Sending access", as the runbook sets it up, Resend does not answer the question, and the email goes out anew: an invoice that never leaves is worse than a second email. If Resend does not answer at all, the app asks again every hour, or when a busy Resend says, and after 4 hours it sends without an answer. So two emails can arrive only after a try that went out unnoticed, and only when the delivery report got lost too and the question had no answer. The booking and the invoice number in them would still be the same.
3. Every 55 minutes, so that the newest is never older than an hour, the app writes a copy without pictures and files, encrypts it with a public key, and puts it at Cloudflare R2. The key that opens it is with the owner, never on Railway.
4. Every night the same happens with everything except payment pictures; invoice files of months that are already in the archive are left out. The computer in the Philippines fetches the copy and reports to the watcher.
5. After the end of a month the app writes the tax archive of that month once. It is never written again.
6. When an owner presses "Download everything", the app sends that one file itself. Only if a bucket for downloads is set up does the file go there, and the browser fetches it with a link that works for an hour. It is not encrypted with the owner's key, because a browser has to open it. So that bucket is never the one of the copies, and has a key of its own. The app deletes the file after 4 to 5 hours, also when no copy can be made, and a rule at Cloudflare after 1 day. Private links, password hashes and sign-ins are not in it.

## Consistency and transactions

- The key `(starts_at, court_id)` makes a double booking impossible, for every screen, script and person with database access. Database rule and app rule are the same thing here.
- Hours are always inserted in order of time. Two people who want overlapping hours wait for each other instead of blocking each other for good.
- A hold that ran out is freed by the next person who wants the hour. A new hold and a walk-in do that in their own transaction, because nobody knows their booking yet. A proof, a move, a block and a rejection that is taken back do it just before, in a short transaction of its own: whoever has locked a booking never waits for somebody else's hold, so nobody waits in a circle. A sweep every minute cleans up the rest. Whether a hold is over is decided by the server's clock at the time of the request, never by whether the sweep has run.
- Late proof locks the booking first, then claims the hours again. The key decides, as for everybody else.
- A number on paper is used once. The unique key on the booking refuses it while a booking has it, and `cancelled_paper_number` after its invoice was cancelled. A number that was only mistyped is free again, and so is the number of a rejected booking, which only stays noted there. Zeros in front and letter case do not count: `paper_key` makes "000123" and "123" one number.
- The number series is one row per document kind. It is updated in the same transaction as the document, so a failed approval gives its number back. Two approvals wait for each other for a few milliseconds.
- The limits of 2 unpaid holds and of 8 open court hours take a lock per email and mobile number, because two tabs could otherwise both see "one so far". So do those for one internet connection (`booking_connection`) and for one day of play. Everybody who wants an hour of the same day therefore waits a few milliseconds for the one before.
- Two payments with the same picture may arrive at the same moment. Each one is compared with all others after it was saved, so the later one always sees the earlier one. The result stands in `same_picture`. If the comparison fails, the desk makes up for it when it opens the payment.
- A court that is closed for good and an hour that is booked on it at the same moment: both lock the court. Whoever books reads once more, after the hour is taken, whether the court is still open.

## Evolution

- Every change to the database comes in small steps: add, fill, switch, and only a release later remove. The version before keeps working, so an update can be undone.
- Data that leaves the app (emails to Resend, archive files, downloads) carries a version number of its format.
- Changes to the invoice part are rare. They need a new BIR filing first (A-78).

## Durability and recovery

| What fails | What is lost | Back within | How |
|---|---|---|---|
| The app crashes | nothing that a screen confirmed | minutes, by itself | Railway starts it again |
| The database is damaged or someone deletes data | at most 5 minutes | 4 hours | restore to a chosen minute into a new database |
| All of Railway is down for hours | nothing, unless we move | when Railway is back | staff work from the morning list |
| Railway is lost for good | up to 1 hour, and the payment pictures | a day, not promised | hourly copy, on another host |
| Railway and Cloudflare are lost | up to 1 day, and the payment pictures | days, not promised | nightly copy in the Philippines |

- PostgreSQL confirms a write only after it is on disk (`synchronous_commit` stays on).
- Railway's monthly backup is switched off, because it is kept for 89 days and would break the 30-day limit for forgetting.
- Copies carry a check sum and row counts. A restore is only good when both match.
- The database server's clock and the app's clock are compared every minute. More than 2 seconds apart is reported.

## Retention and privacy

The clean-up runs every night at 3 AM and writes what it deleted, as counts, to the log. The exact dates are in GV-57.

Deleting a person on request clears email, mobile number, private link, replaced links (`booking.old_links`) and picture at once. A name, an ID number and a reference number that belong to an invoice stay, because the tax rules ask for them, and the page says so.

## Trade-offs

| Chosen | Not chosen | Why |
|---|---|---|
| One row per court and hour with a plain key | A range with an exclusion constraint | Bookings are whole hours. A plain key is easier to read, needs no extension and gives a clear message. Look again if half hours come. |
| Pictures and files inside PostgreSQL | A separate file store | One thing to restore, one place to forget. 3 GB is small. Look again above 20 GB. |
| Pages that ask again every 5 seconds | A live connection | A handful of desk screens. Nothing to reconnect after a network break. |
| No cache | A cache for free hours | One indexed question a day view. Look again if the load test misses its limit. |
| No second database server | A standby | It would take the cost over the budget. The owner accepted 4 hours (A-51). |
| Payment pictures stay on Railway only | Pictures in every copy | They are private and not tax records. If Railway is lost for good, a clerk checks open payments by number in the wallet. |
| Read committed with keys and row locks | Serializable everywhere | The rules sit on single rows and keys. Fewer retries to handle. |
