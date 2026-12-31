# Findings

At commit `607fc10`. Severity means the harm to this one venue. "Read" means that the code path was read from end to end, without a test. The attack tests are on `part/security` and never come to `main`; their results are in `evidence/attack-tests.txt`.

## Open

### M1. One connection can take a whole day with invented proofs (medium)

- **Class:** OWASP A06:2025 Insecure Design; ASVS 2.4.1; STRIDE denial of service
- **Where:** `crates/server/src/public/hold.rs:202`, in `refuse_too_many`. It counts bookings with `state = 'held'` only.
- **Attack:** hold four hours with an invented name, send any picture as proof, repeat. With the proof the booking becomes `to_check`. It no longer counts for the limit, and its hours stay taken until a clerk rejects it.
- **Result:** 80 of the 85 court hours of the next day were gone after 20 minutes, with the real limits and one connection. Each proof also sends an email to an address that the attacker chooses.
- **Proof:** `audit_invented_proofs_do_not_take_a_whole_day`, red
- **Why not high:** clerks see every such booking in their queue and free the hours by rejecting it. No money and no data is lost.
- **Smallest repair:** also count bookings in `to_check` that nobody has decided, with their own limit for each connection and person. GV-22 says that a proof makes room for the next hold, so **the owner has to decide**: issue 124. It recommends 24 hours for one connection and 8 for one person, unpaid and unchecked together.

### M3. main, test-copy and live are not protected at GitHub (medium)

- **Class:** OWASP A08:2025 Software or Data Integrity Failures; ASVS 15.2.1; STRIDE tampering
- **Where:** settings of the repository, `evidence/github-settings.txt`; the workflow `.github/workflows/live.yml`
- **Attack:** whoever can write to the repository pushes to `live` directly, or starts `live.yml` from another branch with that branch's version of the file. The release script, which refuses commits that are not green, is walked around.
- **Why not high:** one person can write today, and there is no live site yet.
- **Smallest repair, by the owner:** rules for `main`, `test-copy` and `live`, and an environment `live` that the owner approves. Known as issue 68. It has to be done before the live site opens or a second person can write.

### M5. A night that was changed in the storage replaces the good one in the Philippines (medium, new)

- **Class:** OWASP A08:2025 Software or Data Integrity Failures; ASVS 13.2.2; STRIDE tampering
- **Where:** `ops/fetch-nightly.ps1:45`. The tax archives are fetched with `--immutable`, the nights are not.
- **Attack:** whoever has the key for the second storage, for example after a break-in at the host, writes over the older nights there, with check sums that fit. At 6 AM the computer in the Philippines fetches them and writes over its own good ones, up to 14 nights. The script says "is here and complete" and the watcher stays green, because only the newest night is looked at, here and in the app's own nightly check.
- **Result:** the copies outside and in the Philippines are lost together, without an alarm. `DATA.md` counts on the copy in the Philippines when Railway and Cloudflare are lost. The tax archives stay as they are.
- **Proof:** `audit_a_changed_older_night_does_not_replace_the_one_here`, red
- **Why not high:** the attacker needs the storage key first, and harm comes only when the database is lost as well.
- **Repair, in work (pull request 146):** `--ignore-existing`, so a night that is here stays. `--immutable` would report "NOT DONE" for up to 14 mornings after a restore. A changed `about.json` and added files are kept out (run 52916243262).
- **A gap in the first form of that repair:** a night with a date to come could be planted in advance, and the real one no longer replaced it. Proof: `nfr_10_a_planted_night_of_tomorrow_makes_way_for_the_real_one`, red in the same run. Nights later than tonight have to go straight after the fetch.

### M2-rest. database.dump still holds private links that work (low)

- **Class:** OWASP A04:2025 Cryptographic Failures; ASVS 14.2.1; STRIDE information disclosure
- **Where:** `crates/server/src/copies/archive.rs:37`. The list of tables without rows leaves the columns `booking.link_secret`, `staff.password_hash` and `staff.totp_secret` in.
- **Attack:** find the downloaded file later, on a disk or in a mailbox. The links in it open the pages of the players. The password hashes can be tried out offline; the authenticator secrets are sealed.
- **Proof:** `audit_everything_holds_no_link_that_still_works`, red
- **Why low:** the file already holds the data behind those links, making it needs a fresh code, and its `read-me.txt` says what is in it.
- **Smallest repair:** empty the three columns in this download, or keep it as it is and accept it. Issue 122: repair when the file goes to anybody but the owner.

### L6. A few connections can keep the one place for pictures busy (low)

- **Class:** OWASP A06:2025; ASVS 15.3.4; STRIDE denial of service
- **Where:** `crates/server/src/public/proof.rs:35`
- **Attack:** the slowest file takes about 4 seconds, and one connection may send ten in ten minutes. About 15 connections could fill the whole time. Players then wait 45 seconds and are asked to try again. Read and calculated, not measured.
- **Also:** tests wait 5 seconds and the real program 45, so no test shows the real wait.
- **Smallest repair:** a place in the line for each connection. The comment in the code already names it. Issue 122: it waits until it happens.

### L8. A copy does not prove who made it (low)

- **Class:** OWASP A08:2025; ASVS 13.2.2; STRIDE tampering
- **Where:** `ops/restore.sh:33`. The check sums come from `about.json`, which lies in the same folder as the files.
- **Attack:** whoever has the key for the second storage makes a false copy, encrypts it with the public key and writes fitting check sums. `restore.sh` loads it without a word. Read, not tried.
- **Since then:** the runbook (part 5, B, step 3) says to take a night from the Philippines from before the theft. That is the right step, but it holds only when M5 is repaired. After that, L8 needs nothing more than this step.
- **Two rests that stay with L8:** nobody hears that an older night in the storage was changed, because only the newest is compared. And a run between midnight and 4 AM takes a planted folder of that day for the real night. Both need the storage key first.

### L9. The list of discounts with ID numbers needs no fresh code (low)

- **Class:** OWASP A01:2025 Broken Access Control; ASVS 7.5.3; STRIDE information disclosure
- **Where:** `crates/server/src/sales/mod.rs:86`, columns in `crates/server/src/sales/lists.rs:86`
- **Attack:** with the owner's open session, for example on an unattended computer, load `discounts.csv` for up to 11 years. It holds the names and government ID numbers of seniors and persons with disability. Read, not tried.
- **Why low:** it needs the owner's session. The other lists leave emails and mobile numbers out on purpose.
- **Smallest repair:** the same fresh code as "Download everything". The approved rules do not ask for one here, so the owner may also accept it. Issue 122 waits for that decision.

### L10. The sales list shows a sale twice when it is printed again (low, new)

- **Class:** OWASP A08:2025; STRIDE tampering. A mistake in the program; no attacker is needed.
- **Where:** `web/src/pages/staff/money/SalesOnPaper.tsx:68`. The key of a row is the kind and the numbers of the document, and all paper invoices without a typed number share one key.
- **Steps:** print the list while two or more paper numbers are missing, type one that does not stand in the first row, print again without changing the days.
- **Result:** the paper shows that sale twice, with and without its number. The total counts it once. This list goes to the tax office. The downloaded file is right.
- **Proof:** `audit: a sales list that is printed again has only the rows of the new file`, red in run 52916243262
- **Smallest repair:** the place of the row as its key, in both loops: `key={at}`. The list never changes its order while it is shown.

### For information

- **I1.** `migrations/0005_rights.sql:58` gives the app update and delete on every table that is added later. No table was added since. A new table with records for the tax office has to take these rights away itself. `docs/HANDBOOK.md` says so now, in the part about the server.
- **I2.** `web/src/lib/link.ts:24` keeps the private link of a running hold in the browser. After the hold ends it goes at the next visit, not before. A search on the page Bookings stays in the history of its tab until the tab is closed.
- **I3.** `crates/server/src/desk/payments/decide.rs:85`: a clerk can change a used reference number to an unused one and is then not asked for a reason. The rules allow the correction, and the log keeps both numbers.
- **I4.** The check of the log compares it with the newest copies, which are made every 55 minutes. Entries that are written and removed between two copies are not noticed. The app's login cannot remove any; this needs the owner of the database.

## Repaired and checked again

| Finding | Repair | Test on `main` |
|---|---|---|
| M2. "Download everything" needed no fresh code (medium) | `crates/server/src/copies/mod.rs:52`, `pass.rs` | `threat_stolen_session_does_not_open_the_data_of_everybody` |
| M4. A used reference number gave no warning at the counter (medium) | `crates/server/src/desk/counter/walk_in.rs:220` | `fr_17_a_used_number_at_the_counter_needs_a_reason`, `fr_17_one_number_at_two_counters_at_once` |
| L1. A new password left the old cookie alive (low) | `crates/server/src/people/access/sign_in.rs:271` | `threat_stolen_session_ends_with_a_new_password` |
| L2. The reset link took the password that was due (low) | `crates/server/src/people/access/links.rs:250` | `fr_54_a_reset_link_refuses_the_password_that_is_due` |
| L3. The lock told who works here (low) | `crates/server/src/people/access/limits.rs:98` | `threat_guess_password_the_lock_does_not_tell_who_works_here` |
| L4. The tax archive could hold formulas (low) | `crates/server/src/copies/archive.rs:138` | `threat_text_as_code_in_the_tax_archive` |
| L5. Names and mobile numbers stood in web addresses (low) | `web/src/pages/staff/record/queries.ts:15` sends them in the body | Read |
| L7. Nothing proved that the image has no clock for tests (low) | `ops/test/image.sh:104` | `image_has_no_clock_for_tests` |

Five repairs that others had under way during part 1 were read again and hold: jobs that die silently, saved invoice files, deleted entries at the end of the log, the hourly copy, and "Download everything".

## Known and decided, so not findings

- An old private link still opens the booking after a mistyped email address is corrected (issue 37, waits for the owner).
- Wrong sign-in tries do not age out by themselves before a right one or the lock.
