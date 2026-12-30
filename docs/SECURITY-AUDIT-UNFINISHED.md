# Security audit, part 1: UNFINISHED

State of 31 December 2026, stopped by the usage limit. Read against main at 234f2b9; of what came after, 9d1f9bb (partly) and 4e79a83 were only skimmed. This file and the tests named `audit_…` live on the branch `part/security` and must not be merged.

- **Proven by test:** M1, M2, M4, L1, L2, L3, L4. All eight `audit_…` tests on this branch failed on GitHub for the expected reason (run 52865021403, commit 6642d8a, all other Rust tests passed). They stay red until the repair is in.
- **Only read, without a test:** everything else. "Certain" below then means that the code path was read from end to end. "Not certain" says what is missing.
- No finding is critical or high so far.
- Not done: the forge steps `host.cjs detect`, `validate-handoff.sh` and `handoff.json`; the second reading of a few tests; everything of part 2.

## Findings

### Medium

**M1. One internet connection can take a whole day with invented proofs.** Certain.
`crates/server/src/public/hold.rs:189-203` counts only bookings in state `held`. After any picture was sent as proof, the state is `to_check`: the booking no longer counts, and its hours stay taken until a clerk rejects it.
Steps: hold 4 hours with an invented name, send any picture, repeat. The limits allow 10 holds and 10 proofs in 10 minutes for one connection. Result, as measured by the test with the real limits: 80 of the 85 court hours of tomorrow are gone in 20 minutes, and each proof also sends one email to an address the attacker chooses, which uses up the venue's emails.
GV-22 says that a proof makes room for the next hold, so the rule itself is the gap: **the owner has to decide**. Smallest repair: also count `to_check` bookings that nobody has decided yet, with a limit for each connection and each person.
Test: `audit_invented_proofs_do_not_take_a_whole_day`.

**M2. The download of everything needs no fresh code and holds more than its comment promises.** Certain.
`crates/server/src/copies/mod.rs:45` uses `Who::Owner`. `crates/server/src/copies/archive.rs:36` leaves out four tables, but `database.dump` still holds `booking.link_secret` (private links that work), `staff.password_hash`, the sealed `totp_secret`, `door_code.token`, links in emails that still wait, and all payment pictures.
Steps: use the owner's open session (unattended computer, stolen cookie) and fetch one address. Result: the data of all players in one file. Deleting one person does ask for a code.
Smallest repair: `Who::OwnerWithCode`, and leave these columns out or say so in `read-me.txt`.
Tests: `audit_everything_asks_for_a_fresh_code`, `audit_everything_holds_no_link_that_still_works`.

**M3. The way to the live site is not protected at GitHub.** Certain for the settings read with `gh api` on 31 December.
main has no protection, there are no rulesets and no environments, and every action is allowed. Railway will build from `test-copy` and `live`. Whoever may write to the repository can push these branches directly, or start `.github/workflows/live.yml` from another branch with that branch's own version of the file. "Only a version that passed every check" (`ops/put-live.sh`) can be walked around.
Smallest repair, by the owner: rulesets for main, `test-copy` and `live`, and an environment `live` that the owner has to approve, limited to main.

**M4. A reference number that was used before gives no warning at the counter.** Certain for the code. Not certain that FR-17 means the counter too; it does not limit itself to online proof.
`crates/server/src/desk/counter/walk_in.rs:167` and `:220` approve at once and never call `used_before`.
Steps: show the same transfer for two walk-ins. Result: a court sold without money, seen only when the day is closed. Related: a clerk can change a reused number (`desk/payments/decide.rs:109`) and is then not asked for a reason; the log does show it.
Test: `audit_a_used_number_is_noticed_at_the_counter`.

### Low

- **L1. A new password leaves the old cookie alive.** Certain. `people/access/sign_in.rs:258-260`. A stolen session goes on for up to 12 hours after the change (ASVS 7.4.3). Signing out does end it. Repair: a new token at each change. Test: `audit_a_new_password_ends_the_cookie_of_before`.
- **L2. The reset link takes the same password again.** Certain. `people/access/links.rs:266` never compares with the old one, so the 30-day change can be avoided. Test: `audit_a_reset_link_refuses_the_password_that_is_due`.
- **L3. The lock tells who works here.** Certain. Tries for unknown emails (`people/access/limits.rs:51`, `sign_in.rs:114`) are never reset, those of staff are at each sign-in. Four wrong tries one day and one the next: "locked" means nobody has this email. Test: `audit_the_lock_does_not_tell_who_works_here`.
- **L4. The lists of the tax archive can hold formulas.** Certain. `copies/archive.rs:110` writes the rows raw; a player named `=1+1` stays a formula. Test: `audit_the_tax_archive_holds_no_formula`.
- **L5. Names and mobile numbers stand in web addresses.** Certain for the browser: the search on the page Bookings puts `?q=` into the address (`web/src/pages/staff/desk/address.ts:20`), so it stays in the history of a shared computer after signing out. Not certain: whether Railway's own request log keeps that part of the address too (ASVS 14.2.1).
- **L6. A few connections can block proof for everybody.** Read, not measured. One picture is opened at a time with 5 seconds of waiting, and `public/proof.rs:179` opens it even when the other fields are wrong already.
- **L7. Nothing proves that the finished image has no `/test/clock`.** Certain that the check is missing. The Dockerfile is right today. Repair: one request in `ops/test/image.sh`.
- **L8. A copy does not prove who made it.** Read only. The check sums lie beside the files, so whoever may write to the storage can put a forged copy there, and `ops/restore.sh` loads it.

### For information, not certain

- After a 401 the staff pages empty the stored list but not the memory (`web/src/pages/staff/Layout.tsx:22`). Seeing it needs a cut connection, going back twice, within minutes.
- `alter role … password` (`crates/server/src/main.rs:172`) may land in the log of the database server.
- `migrations/0005_rights.sql` gives the app update and delete on every future table by default.

## Rows whose tests are too weak

| Row | What is missing |
|---|---|
| SC-11 | no test of that name on the main that was read |
| NFR-21, NFR-23 | blocked, wait for the test copy. `nfr_21_…` in `ops/test/outages.sh` proves the change of secrets only on GitHub |
| logs-without-personal-data | no test carries this name, though the `nfr_27_…` checks in `ops/test/logs.sh` do the work |
| threat-database-attack | only the weak login is shown. "Connect from the internet" needs Railway, and the row is not in `waiting`, so it goes green without it |
| threat-text-as-code | only emails count for it. PDF and spreadsheet tests exist under other names; pages and tax archive have none; no `claims` |
| threat-other-website | sends to a payment that does not exist, so it does not show that a real waiting payment stays unchanged |
| threat-stolen-session | does not cover the change of a password (L1) |
| NFR-19 | invented proofs are not covered (M1). That the host's address header cannot be set by a visitor can only be shown at Railway |
| NFR-20 | asks the program inside the test, not the running site, and looks at no cookie there |

`claims` in `ops/proof-rows.json` has no entry for hardening rows that speak of several things, so one passing test makes them green.

Read and found strong: NFR-16, NFR-17, NFR-18, NFR-22, threat-other-booking, threat-payment-account, threat-approve-without-money, threat-guess-password, threat-former-clerk, threat-reset-link, threat-own-price, threat-race-for-court, threat-false-delivery-report, threat-listen-or-frame, threat-leak-in-logs.

## Addresses

Every address stands in one table with one guard (`crates/server/src/routes.rs`), and `people/access/rights.rs` walks through all of them. None is without a check, and no clerk can do an owner's thing. Only `GET /api/staff/downloads/everything.zip` needs attention (M2).

## What was read

1. Signing in, sessions, links, recovery: read.
2. Rights of every address: read.
3. Private link, prices, requests sent twice or at once: read.
4. What a stranger can send: read. L6 was not measured.
5. Cookies, other websites, storage in the browser: read. No page test of our own.
6. Database rights, secrets, copies, logs, release path, dependencies: read, except the newest repairs on main (worker, saved invoice files, end of the log), which still have to be checked.

## Next step

The owner decides M1 and M3, and the other repairs go to the parts. Then part 2 on the newest main, beginning with the newest repairs that were only skimmed.
