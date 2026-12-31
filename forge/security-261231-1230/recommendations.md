# What to do next

## Before the live site opens

| | What | Who |
|---|---|---|
| 1 | M1: done in v1.0.4 and checked, see `recheck.md` | Nobody |
| 2 | M3: protect `main`, `test-copy` and `live`, and add an environment `live` that the owner approves (issue 68, with the two warnings under M3 in `findings.md`) | Owner |
| 3 | Start the test copy. Then run the three blocked rows and the list "Untested assumptions" in `overview.md` | Owner, with the step lists |
| 4 | Check on the test copy that a visitor cannot set the header with the connection's address. If it can be set, all limits per connection are worth nothing | Whoever sets up the test copy |

## Soon

| | What | Who |
|---|---|---|
| 5 | L9: done in v1.0.5 and checked. New is L11: when staff remove an email address, end its link and QR code too, and stop the emails that still wait | A small change in `contact.rs` and `send.rs` |
| 6 | M2-rest: empty the three columns in "Download everything", or accept it | Owner decides |

## Can wait

L6 until somebody really blocks the queue. M1-rest, L9-rest and L12 to L14 until they happen. For L15 one sentence in the user guide is enough. L8: the runbook now says to restore a night from the Philippines after a theft, and that is enough. I1 until a migration adds a table. I2 to I7 can stay as they are.

## Later

Repeat the audit after changes to sign-in, payments, rights, copies or the way to the live site. Packages are scanned on every change and every Monday.
