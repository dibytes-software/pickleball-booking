# Security audit of the court booking app

**Verdict: BLOCKED.** No critical or high finding is open, and no check failed. Three of the 34 checks have no full result yet, because they need the test copy at Railway, which does not exist. This is not a clearance for the live site.

| | |
|---|---|
| Audited commit | `a0e1cf528ff4b8fb847aa76658cb717f3a5cc242`, v1.0.2 |
| Proof | GitHub Actions run 52948598459, every job green, 1587 tests; load run 52951681868, green |
| The audit's own attacks | run 52936204046 on `part/security`, made on v1.0.0, whose program and pages are the same: two attacks red on purpose. One check of the load test was red by its own fault, see `evidence/attack-tests.txt` |
| Checked again | M1, L9 and the new private link at `c5571cb`, v1.0.5: `recheck.md` |
| Where it ran | GitHub's runners, with made-up people and a database that lives for one run |
| `Cargo.lock` | sha256 `d6a3419dd1e5bd5ae0bf04161fafd160bc7bbeb56140611349385f6be3ee14b6` |
| `web/package-lock.json` | sha256 `b2a0b7483bd100abd72822ee334fe4a507c011bdf4ee87fbc378dfeab4a9bf5c` |
| Method | STRIDE, OWASP Top 10:2025, a selection of ASVS 5.0.0 at level 2; limit: high |
| Not used | the scanner Strix, because the task leaves it out |

## What is protected, and how that was shown

24 of the 27 approved hardening rows are proven by tests that go through the real server and get real refusals. In plain words:

- A stranger cannot open somebody else's booking, screenshot or invoice.
- The browser cannot set its own price or state, and two people cannot get the same court hour.
- Guessing a password ends in a lock. A former clerk, a stolen cookie after sign-out or a new password, and a used reset link are refused.
- Only the owner with a fresh code changes where players pay, or downloads the data of everybody.
- Text in a name never runs as code: not on a page, in an email, in a PDF or in a spreadsheet.
- A part with a known flaw, a secret in the code, or a wrong licence stops the change.

Which test proves which row stands in `evidence/rows/`.

## Findings

| | Open | Repaired and checked again |
|---|---|---|
| Critical, high | 0 | 0 |
| Medium | 1 (M3) | 4 (M1, M2, M4, M5) |
| Low | 10 (M1-rest, M2-rest, L6, L8, L9-rest, L11 to L15) | 8 (L1 to L5, L7, L9, L10) |
| Information | 7 (I1 to I7) | |

Details are in `findings.md`, those of M1-rest, L9-rest, L11 to L15 and I5 to I7 in `recheck.md`, what to do next in `recommendations.md`.

M1 needs a word here. At v1.0.2 the audit's attack took 80 of the 85 court hours of a day from one connection, because the approved limits did not count bookings with an unchecked proof. Since v1.0.4 they do, and the same attack ends at 24 hours. Four connections together still take the day (M1-rest).

## Checks without a result

| Check | What ran on GitHub's runner | What is missing |
|---|---|---|
| NFR-21 | All secrets replaced in the running program, the old ones refused | The same on the test copy, as the approved sentence asks |
| threat-database-attack | The app's own login cannot change the log or the invoices | A connection from the internet to the real database |
| NFR-23 | Every button that the step lists name exists in the app | The owner follows the lists on the test copy |

These rows stay in the list as blocked. What ran on the runner is named as that and as nothing more.

## Untested assumptions about the live site

Nothing here was checked, and none of it counts as passed. All of it needs accounts that only the owner can open.

| Assumption | Needs |
|---|---|
| The database cannot be reached from the internet | Railway |
| The certificate and the way from HTTP to HTTPS work at the real address | Railway |
| A visitor cannot set the header with the connection's address. All limits per connection rest on it. | Railway |
| Railway's own request log holds no personal data | Railway |
| The secrets of all services can be replaced within the planned time | Railway, Resend, second storage |
| Real delivery reports carry the signature the app expects | Resend |
| The key for the second storage can do only what it must | second storage |
| Alerts reach the owner | watching service |
| The copy arrives on the computer in the Philippines | that computer |

## Limits of this audit

It read the code and attacked the test program. It did not touch any outside service. ASVS numbers are a selection, not a claim that the whole standard is met. No audit proves that an app cannot be attacked.

The second round read every change on `main` since the first one (`607fc10`), among them the program that makes the versions. Its packages have exact versions and a cut-off date, but no lock file of their own; their inner packages were not read.

Between v1.0.0 and v1.0.2 only the way of building changed. The Dockerfile compiles the packages of others from a copy of `Cargo.lock` in which our own four numbers are 0.0.0. The program itself is built from the real file, with `--locked`, and every outside package in it is the same as before. The new step in the job `image` runs a line from `.releaserc.json` in a shell. Whoever can change that line can change the workflow too, and the job has only the right to read and no secrets.
