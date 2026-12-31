# Is every requirement really met?

This is the last check before the handover: every goal, every functional requirement (FR) and every quality requirement (NFR) of [the approved requirements](../requirements-261230-1357/requirements.md), and the test that shows it. A requirement that a person can see counts only when a browser does it in the running app, with the real database behind it. A function that works alone, but that no page calls, does not count.

How this was made sure:

- `ops/proof.cjs` reads the results of the tests. For a functional row it takes nothing but the live tests in `web/live`. The table below was made from the names of those tests.
- Two readers, who had not written the app, compared every row of the specification with the tests that carry its name, and asked: could this test be green while the requirement is not met? Every row they found too kind got a stricter test or a named one (`claims` in `ops/proof-rows.json`).

## Goals

| Goal | Where it is shown |
|---|---|
| No court hour sold twice | The database refuses it (FR-6): 64 requests for one hour at the same moment, 100 rounds, one winner each. The owner's page counts it as well: `month-end`. |
| Payments checked within 10 minutes: 9 of 10 or better | `month-end`: the number, its goal and whether it is reached, for this month and for 90 days. |
| Paid bookings without an invoice number at month end: 0 | `month-end`: Ben types the missing numbers, and the count goes to 0. |
| Bookings made online by players: more than half | `month-end`. |

Whether the venue reaches these goals can only be seen 90 days after opening. What is shown here is that the app counts them right.

## Functional requirements

| Requirement | | Live tests in `web/live` |
|---|---|---|
| FR-1 | Free hours at a glance | `player-home` |
| FR-2 | Day, hours and court | `player-home` |
| FR-3 | Total and refund rule come first | `player-book` |
| FR-4 | Booking without an account | `player-book` |
| FR-5 | Hold for 15 minutes | `player-book` |
| FR-6 | The database refuses double bookings | `player-book` |
| FR-7 | A hold runs out by itself | `player-pay` |
| FR-8 | Limit on unpaid holds | `player-book` |
| FR-9 | Pay page | `player-pay` |
| FR-10 | Sending proof stops the clock | `player-pay` |
| FR-11 | Late proof still counts | `player-after` |
| FR-12 | Private booking page | `player-after` |
| FR-13 | Legal discount while booking | `player-book` |
| FR-14 | Invoice in a company's name | `player-book`, `privacy-emails` |
| FR-15 | Payments to check, oldest first | `queue-payments` |
| FR-16 | Everything side by side | `queue-payments` |
| FR-17 | Warnings for reused proof | `door-check-in`, `queue-payments` |
| FR-18 | Approve | `queue-payments` |
| FR-19 | Reject with a reason | `queue-payments` |
| FR-20 | The first decision counts | `papers-invoices` |
| FR-21 | Thirty-minute alert | `privacy-emails` |
| FR-22 | The "To settle" list | `clerk-counter` |
| FR-23 | Walk-ins | `clerk-counter` |
| FR-24 | Blocking courts | `clerk-counter` |
| FR-25 | Check-in by QR code | `door-check-in` |
| FR-26 | Card check for discounts | `door-check-in` |
| FR-27 | Finding a booking | `changes-booking` |
| FR-28 | Correcting contact details | `queue-payments` |
| FR-29 | "Did not come" | `door-check-in` |
| FR-30 | The counter page survives a lost connection | `clerk-counter` |
| FR-31 | Reversing an approval | `books-mistakes` |
| FR-32 | Moving a booking | `changes-booking` |
| FR-33 | Recording a refund | `changes-booking` |
| FR-34 | A BIR invoice for every paid booking | `papers-invoices` |
| FR-35 | Invoice numbers without gaps | `papers-invoices` |
| FR-36 | An issued invoice is never changed | `books-mistakes` |
| FR-37 | Before the permit: payment receipt and paper invoice | `papers-before-permit` |
| FR-38 | Switching to emailed invoices | `owner-invoices` |
| FR-39 | Sales written on paper during an outage | `papers-invoices` |
| FR-40 | List of missing invoice numbers | `papers-before-permit` |
| FR-41 | Sales list and discount list | `month-end` |
| FR-42 | Papers for the BIR filing | `month-permit` |
| FR-43 | First-day setup | `owner-first-day` |
| FR-44 | Courts and opening hours | `owner-settings` |
| FR-45 | Prices | `owner-settings` |
| FR-46 | Payment accounts | `owner-settings` |
| FR-47 | Public details of the business | `player-home` |
| FR-48 | Closing totals | `papers-before-permit` |
| FR-49 | Four success numbers | `month-end` |
| FR-50 | Downloads for the bookkeeper | **none** |
| FR-51 | Staff accounts | `access-sign-in` |
| FR-52 | Two roles | `access-sign-in` |
| FR-53 | Signing in | `access-sign-in` |
| FR-54 | Passwords | `access-sign-in` |
| FR-55 | Activity log | `books-log` |
| FR-56 | Emails to players | `scenarios-player` |
| FR-57 | Emails wait and try again | `player-after` |
| FR-58 | Morning list | `clerk-counter` |
| FR-59 | Everything is really saved | `owner-first-day`, `player-pay` |
| FR-60 | Correcting and deleting personal data on request | `privacy-forgotten` |
| FR-61 | Automatic clean-up | `privacy-forgotten` |
| FR-62 | Leaving with all data | `privacy-leaving` |

**FR-50** works: every list can be downloaded, and no formula runs when a spreadsheet opens it. But for a player named `=1+1` the cell shows `'=1+1`, with the apostrophe that stops the formula, and the specification says "shows that text". A `.csv` file cannot do both. So the owner has to say ([#152](https://github.com/dibytes-software/pickleball-booking/issues/152)) whether the apostrophe may stay or the lists become Excel files. The live test for it is written and waits on the branch `part/live-owner-4`.

## Quality requirements

The numbers count the rows of the specification that carry the name of the requirement, and how many of them the last count proved. `SC-9` is the scenario of a bad day: a restore to a chosen minute at Railway, and the messages of the watching service. It touches many requirements, and it needs the test copy.

| Requirement | | Rows proven | Still open |
|---|---|---|---|
| NFR-1 | Peak load | 2 of 2 | all proven |
| NFR-2 | Answer time at peak | 2 of 2 | all proven |
| NFR-3 | Lists stay quick as data grows | 4 of 4 | all proven |
| NFR-4 | Fast on a phone | 4 of 4 | all proven |
| NFR-5 | Records are never lost or doubled | 6 of 6 | all proven |
| NFR-6 | Saved means saved | 1 of 2 | waits for the owner: SC-9 |
| NFR-7 | Changes do not break running things | 1 of 3 | waits for the owner: SC-9, rollback-keeps-data |
| NFR-8 | Recovery | 0 of 2 | waits for the owner: SC-9, data-restore-drill |
| NFR-9 | Copies agree with the original | 2 of 3 | waits for the owner: SC-9 |
| NFR-10 | A copy in the Philippines | 0 of 2 | waits for the owner: SC-9, data-copy-philippines |
| NFR-11 | Forgetting reaches every copy | 3 of 3 | all proven |
| NFR-12 | Phones first, tablet and laptop at the counter | 4 of 4 | all proven |
| NFR-13 | Usable by everyone | 7 of 7 | all proven |
| NFR-14 | The chosen look | 8 of 8 | all proven |
| NFR-15 | Clear words, clear states | 4 of 4 | all proven |
| NFR-16 | Private data stays private | 5 of 5 | all proven |
| NFR-17 | Strong sign-in | 7 of 7 | all proven |
| NFR-18 | Safe uploads | 2 of 2 | all proven |
| NFR-19 | Protection against abuse | 2 of 2 | all proven |
| NFR-20 | Safe connections and pages | 5 of 5 | all proven |
| NFR-21 | Few secrets, all replaceable | 2 of 5 | waits for the owner: SC-9, NFR-21, threat-database-attack |
| NFR-22 | Clean and current parts | 4 of 5 | waits for the owner: SC-9 |
| NFR-23 | Privacy and tax duties are met | 3 of 4 | waits for the owner: NFR-23 |
| NFR-24 | Trouble is reported | 0 of 7 | waits for the owner: SC-9, NFR-24, watch-1, watch-2, watch-3, watch-4, watch-5 |
| NFR-25 | Reachable | 0 of 2 | waits for the owner: SC-9, NFR-25 |
| NFR-26 | Health pages and counters | 1 of 2 | waits for the owner: SC-9 |
| NFR-27 | Error logs without personal data | 3 of 4 | waits for the owner: SC-9 |
| NFR-28 | Live site and test copy | 1 of 4 | waits for the owner: SC-9, NFR-28, rollback-keeps-data |
| NFR-29 | Every change is tested first | 3 of 4 | waits for the owner: SC-9 |
| NFR-30 | Cost | 0 of 2 | waits for the owner: SC-9, NFR-30 |
| NFR-31 | One person can run it | 1 of 3 | waits for the owner: SC-9, NFR-31 |

"Waits for the owner" means that it needs the owner's account at Railway, the watching service, the computer in the Philippines, or the accountant. The steps, and what must happen, stand in part 10 of [the runbook](../../docs/RUNBOOK.md#10-waits-for-the-owner). None of these rows counts as passed.

## Verdict

- Every goal is counted by the app, and a browser test looks at the numbers.
- No requirement that a person can see rests on an isolated function: 61 of 62 have a test in the running app, and FR-50 waits for an answer.
- Every quality requirement is proven, or its open rows wait for the owner.
- **So the audit is not finished.** It can pass when part 10 of the runbook is done and FR-50 is answered.
