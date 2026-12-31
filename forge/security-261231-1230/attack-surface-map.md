# Attack surface

At commit `a0e1cf5`, v1.0.2. The full table of addresses and rights is `crates/server/src/people/access/rights.rs`. The test `nfr_16_every_address_has_the_right_that_the_table_gives_it` fails when an address is missing there or has another right.

## Addresses

| Who gets in | Addresses | Looked at |
|---|---|---|
| Everybody | Venue, free hours, pictures of the venue, price, hold, sign-in, sign-out, forgotten password, health | Limits, own price, floods, answers that tell who works here |
| Whoever has the private link | The booking, its QR code, its papers, sending proof | Other people's links, one changed character, uploads |
| Checked by the handler | Links from emails, delivery reports, `/metrics` | Used and old links, forged and repeated reports, empty key |
| Signed in, password due | Own name and right, new password | Nothing else opens before the change |
| Staff files | Screenshots and papers | "Not found" for a stranger |
| Staff | Desk, bookings, counter, check-in, money of the day | Owner's addresses with a clerk's session |
| Owner | Reversing, settings, lists, log, finding a person | L9 |
| Owner with a fresh code | Payment accounts, staff, tax details, deleting a person, everything in one file | The same without a code, with an old one, with a used one |
| Only in the program for tests | `POST /test/clock` | Not in the image that goes live (`evidence/image.txt`) |

## Other ways in

| Way | What guards it | Finding |
|---|---|---|
| Uploaded pictures | Size, real content, made anew, original thrown away | L6 |
| Text that people type | Parameters in every query, text as text, apostrophe before formulas | None open |
| Browser storage and history | Link in `localStorage` only while a hold runs; searches not in the address | I2 |
| App's database login | No update or delete on invoices, files and log | I1 |
| Second storage | Encrypted copies, key elsewhere | L8, I4 |
| Download of everything | Fresh code, pass for one minute | M2-rest |
| Branches and workflows at GitHub | Read-only token by default, parts and actions pinned. The job that makes a version may write; it runs only after a green push to `main` | M3 |
| Printed sales list | Only the owner; the same file as the download, names as text | None open |
| Packages | Lock files, scan on every change and every week | None open |

## Not reached

The network at Railway, the real mail service, the real storage and the watching service. See "Untested assumptions about the live site" in `overview.md`.
