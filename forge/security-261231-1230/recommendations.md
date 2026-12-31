# What to do next

## Before the live site opens

| | What | Who |
|---|---|---|
| 1 | M1: decide whether bookings with an unchecked proof count for the limits. Recommended in issue 124: yes, 24 hours for one connection and 8 for one person | Owner decides, then a small change in `hold.rs` |
| 2 | M3: protect `main`, `test-copy` and `live`, and add an environment `live` that the owner approves (issue 68, with the two warnings under M3 in `findings.md`) | Owner |
| 3 | Start the test copy. Then run the three blocked rows and the list "Untested assumptions" in `overview.md` | Owner, with the step lists |
| 4 | Check on the test copy that a visitor cannot set the header with the connection's address. If it can be set, all limits per connection are worth nothing | Whoever sets up the test copy |

## Soon

| | What | Who |
|---|---|---|
| 5 | L9: ask for a fresh code before `discounts.csv`, or accept it | Owner decides |
| 6 | M2-rest: empty the three columns in "Download everything", or accept it | Owner decides |

## Can wait

L6 until somebody really blocks the queue. L8: the runbook now says to restore a night from the Philippines after a theft, and that is enough. I1 until a migration adds a table. I2, I3 and I4 can stay as they are.

## Later

Repeat the audit after changes to sign-in, payments, rights, copies or the way to the live site. Packages are scanned on every change and every Monday.
