# What to do next

## Before the live site opens

| | What | Who |
|---|---|---|
| 1 | M1: decide whether bookings with an unchecked proof count for the limits. Recommended: yes, with a limit of their own | Owner decides, then a small change in `hold.rs` |
| 2 | M3: protect `main`, `test-copy` and `live`, and add an environment `live` that the owner approves (issue 68) | Owner |
| 3 | Start the test copy. Then run the three blocked rows and the list "Untested assumptions" in `overview.md` | Owner, with the step lists |
| 4 | Check on the test copy that a visitor cannot set the header with the connection's address. If it can be set, all limits per connection are worth nothing | Whoever sets up the test copy |
| 5 | Check the printed sales list and pin this audit to that commit | Audit |

## Soon

| | What | Who |
|---|---|---|
| 6 | L9: ask for a fresh code before `discounts.csv`, or accept it | Owner decides |
| 7 | L8: compare a copy with the one in the Philippines before a restore, as a step in the runbook | Whoever owns `docs/RUNBOOK.md` |
| 8 | M2-rest: empty the three columns in "Download everything", or accept it | Owner decides |
| 9 | Add claims in `ops/proof-rows.json` for the rows without them, so that a lost test turns the row red | Whoever owns the proof list |

## Can wait

L6 until somebody really blocks the queue. I1 until a migration adds a table. I2, I3 and I4 can stay as they are.

## Later

Repeat the audit after changes to sign-in, payments, rights, copies or the way to the live site. Packages are scanned on every change and every Monday.
