# Re-check after three changes

The audit ended at v1.0.2. Pull requests 164, 165 and 166 changed three places that it touches. This page checks them. Other people wrote these changes; the auditor wrote none of them.

**Result: M1 and L9 are closed as they were found. No critical, high or medium finding is new. Seven low ones are, and L11 is worth a repair.** The verdict BLOCKED in `overview.md` stays, for the same three checks that need the test copy.

| | |
|---|---|
| Checked commit | `c5571cb`, v1.0.5 |
| Attacks | GitHub Actions run 52977317025 at `e27dbe8`, on the branch `part/security-recheck-tests`, which never comes to `main`: 21 attacks, 11 green and 10 red on purpose. In the two runs before it, two attacks failed by their own fault (a session that had run out, a wrongly typed number) and were repaired |
| Where | GitHub's runners, made-up people, a database that lives for one run. Nothing was sent to the test copy at Railway |

A test with `rest` in its name is red on purpose: it shows what stays open. All others are green.

## 1. M1, invented proofs: closed for one connection and one person

| Attack | Result | Test |
|---|---|---|
| The attack of the audit for 100 minutes with the real limits, half of the proofs in time and half late | At most 24 hours open, 6 proofs taken. Before: 80 hours after 20 minutes | `recheck_m1_one_connection_for_100_minutes` |
| 12 late proofs and 6 new holds of one connection at the same moment, three times | 24 hours each time | `recheck_m1_one_connection_many_at_the_same_moment` |
| One person in three spellings through eight connections at the same moment, three times | Never more than 8 hours | `recheck_m1_one_person_many_connections_at_the_same_moment` |
| A clerk rejects a payment, the connection fills the gap, the clerk takes the rejection back | 28 hours open, and then nothing more. Only a clerk can do this | `recheck_m1_rejected_and_taken_back` |
| Moving an unchecked booking | Refused: a clerk has to decide first | same test |

What stays open is M1-rest, L12 and L13 below.

## 2. L9, the list of discounts: closed

`recheck_l9_the_list_of_discounts_needs_a_fresh_code` tries it with a copied session of the owner:

| Attack | Answer |
|---|---|
| No code; the code that was used to sign in; the code and a backup code of another owner; the code in the address | 403 |
| Only the head of the answer | 403 |
| Slash at the end, two slashes, a hidden letter, capital letters, a way around with `..` | 404 |
| Sent as a form | 405 |
| Wrong codes, again and again | Locked at the fifth |
| One fresh code eight times at the same moment | Opens the list once |
| A clerk with a fresh code of the owner | 403 |

The files for sales, bookings, payments and the log hold no ID number. The same numbers can still be read one by one: L9-rest below.

## 3. The new private link: nothing leaks

| Question | Result | Test |
|---|---|---|
| The page behind the old link | All 4 addresses that take a link answer 410 with a code and one sentence. No name, address, court or booking code | `recheck_link_every_address_refuses_the_old_one_in_the_same_words` |
| Where the links stand | The new one only in the booking. The old one in the booking, and for up to 24 hours in the saved answer to the player's own request. Neither is in the log or in what staff see | `recheck_link_the_secrets_stand_nowhere_else` |
| Deleting a person | Old and new links are gone from every table | same test |
| Clean-up after 6 months | The same, also when the address was removed before | `recheck_link_the_clean_up_takes_the_old_ones` |
| Emails that still wait | Corrected 20 times while an email was leaving: no email to the old address held the new link | `recheck_link_corrected_while_the_email_leaves` |
| "Send the last email again" | Goes to the new address with the new link | Read, and the tests on `main` |
| Approval reversed, address corrected, approved again | The first QR code stays dead | `recheck_link_the_old_qr_code_after_a_reversal` |
| Copies | They hold the old links, which open nothing. This belongs to M2-rest | Read |

The gap is an address that is removed and not replaced: L11.

## 4. Pull request 164, money after goodwill: holds

`recheck_164_the_papers_and_the_money_agree` tries 28 cases, senior and athlete, with 14 amounts from ₱0.01 to ₱214.27 sent back before the missing card. In each one the invoices minus the credit memos are exactly the money that is there, no part is below zero, and not one centavo more can be sent back. Four clicks at the same moment take the difference once.

## New findings

All are low. No money and no court is lost for good in any of them.

### L11. An address that is removed keeps its link, and gets the emails that still wait

- **Class:** OWASP A01:2025; STRIDE information disclosure
- **Where:** `crates/server/src/desk/counter/contact.rs:69`, only an address that is replaced gets a new link; `crates/server/src/mail/send.rs:93`, a booking without an address falls back to the old one
- **Attack:** the email goes to a stranger by a typing mistake. Staff remove the address, because the player has none.
- **Result:** the stranger still opens the page, the invoice and the QR code, and the door still accepts that QR code. On an invoice stand the name, and the ID number or the company's address and TIN if there are any. An email that was waiting because Resend was down still goes to the removed address, with the working link and two files.
- **Proof:** `recheck_link_rest_an_address_taken_away_keeps_its_link` and `recheck_link_rest_a_waiting_email_goes_to_an_address_that_was_taken_away`, both red
- **Why low:** one booking of one person, and it needs a typing mistake first.
- **Smallest repair:** treat a removed address like a replaced one: new secret, new door code, no email. And let waiting emails of this booking stop instead of falling back. This is the one to repair, because staff who remove an address believe that they have cut it off.

### L12. A stranger can use up the 8 hours of a person, or the 24 of a shared connection

- **Class:** OWASP A06:2025; STRIDE denial of service
- **Where:** `crates/server/src/public/hold.rs:263`. New with pull request 165
- **Attack:** know Ana's email or mobile number, and make two bookings of four hours with it and an invented proof.
- **Result:** Ana cannot book online until a clerk has rejected them, which at night means until the morning. If she has paid for a hold and her proof comes after its 15 minutes, that proof is refused too. The same happens to everybody behind one shared address, such as the Wi-Fi of the venue or a mobile network.
- **Proof:** `recheck_m1_rest_a_stranger_uses_up_the_hours_of_ana` and `recheck_m1_rest_ana_has_paid_and_cannot_send_her_proof`, both red. The shared connection was read.
- **Why low:** the message tells her to ask at the desk, and the desk has no such limit. The clerk's click frees her.
- **Smallest repair:** none needed now. If it happens, take a late proof as "no court" instead of refusing it, so that the money is at least on the list.

### L13. Late proofs without a court are counted by no limit

- **Class:** OWASP A06:2025; STRIDE denial of service
- **Where:** `crates/server/src/public/proof.rs:301`
- **Attack:** hold an hour, let it run out, take it again with another invented name, and then send the late proof of the first. It takes no court, so nothing counts it.
- **Result:** 35 entries on "To settle" and emails to 35 addresses of the attacker's choice, from one connection in 2 hours
- **Proof:** `recheck_m1_rest_late_proofs_fill_the_list_to_settle`, red
- **Why low:** no court is taken. It costs a clerk time and Resend's allowance of emails. The limit of 10 proofs in 10 minutes holds it at that speed.
- **Smallest repair:** count bookings in `no_court` with an open entry as well.

### L14. The typed booking code still opens the door after a correction

- **Class:** OWASP A07:2025; STRIDE spoofing
- **Where:** `crates/server/src/desk/counter/door.rs:67`
- **Attack:** the stranger knows the booking code from the first email, comes at the right hour and says it.
- **Result:** the door says "Court 2, 7 to 8 PM, Ana, paid". Ana's new QR code then gives "Already checked in".
- **Proof:** `recheck_link_rest_the_typed_code_after_a_correction`, red
- **Why low:** somebody has to come in person, at that hour, and to say a name that staff see on the screen. Ana can show the email with the new QR code, and staff can undo the check-in. A code that is said aloud was never a secret.
- **Smallest repair:** accept it. Cheap help: after a correction the door shows "The email address was corrected. Ask for the QR code."

### M1-rest. Several connections still take a whole day

- **Class:** OWASP A06:2025; STRIDE denial of service
- **Where:** `crates/server/src/public/hold.rs:263`; `crates/server/src/people/access/limits.rs:170`, where an IPv6 network of the size /64 counts as one connection
- **Result:** four connections took 80 of the 85 hours of a day in 6 minutes. One line with IPv6 can be enough, because many providers give a customer 256 or more such networks.
- **Proof:** `recheck_m1_rest_four_connections` and `recheck_m1_rest_one_ipv6_line`, both red. Whether the real site is reached over IPv6 was not looked at.
- **Why low now:** the approved limit is for one connection, and it works. Before, one phone was enough. Clerks see each booking and free the hours.
- **Smallest repair:** none now. If it happens, count an IPv6 network of the size /56 as one connection, and add a limit for all unchecked hours of a day.

### L9-rest. The same ID numbers can be read one by one

- **Class:** OWASP A01:2025; STRIDE information disclosure
- **Where:** `crates/server/src/desk/counter/record.rs:122`, `crates/server/src/desk/payments/record.rs:110`
- **Attack:** with the owner's session and no code, load `bookings.csv`, which names the bookings with a discount, and open each of them.
- **Result:** every ID number, with one request for each booking and up to 600 requests a minute
- **Proof:** `recheck_l9_rest_the_same_id_numbers_one_by_one`, red
- **Why low:** staff have to compare the number with the card at the door, so they must see it. The code now stops the quick way, one click at an unattended computer.
- **Smallest repair:** accept it.

### L15. Whoever talks a clerk into a new address gets the booking

- **Class:** OWASP A07:2025; STRIDE spoofing
- **Where:** `crates/server/src/desk/counter/contact.rs:99`; `docs/USER-GUIDE.md:74`
- **Attack:** call the desk, say Ana's name and hour, and ask for another email address.
- **Result:** the new link and QR code go to the caller at once, and Ana's stop working. Before pull request 165 hers went on working. She learns it only from the page behind her old link. Read, not tried.
- **Why low:** it is one booking, and the log names who changed the address.
- **Smallest repair:** one sentence in the guide: ask for the booking code, or the reference number of the payment, before you change an address.

### For information

- **I5.** Downloading the list of discounts leaves no entry in the activity log. "Download everything" does.
- **I6.** A restart of the app forgets which connection made which booking: 48 hours were open after one (`recheck_m1_rest_a_restart_forgets_the_connection`, red). The limit for one person comes from the database and stays. Known as issue 133.
- **I7.** After a restore to a moment before a correction, the old link works again and the new one does not. "After every restore" in `docs/RUNBOOK.md` does not say so.

## Not tested

- Anything at the test copy or at any outside service: the header with the visitor's address, whether the site is reached over IPv6, real delivery by Resend.
- The pages in a browser. The changed ones (`Booking.tsx`, `Downloads.tsx`) were read; the browser tests of the project were green in run 52974679321, on the same program.
- The behaviour of the limits with several copies of the program at once. The app runs as one.
- The spreadsheet change of pull request 167 and everything after v1.0.5.
