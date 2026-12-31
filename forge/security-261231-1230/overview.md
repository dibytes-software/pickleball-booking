# Security audit of the court booking app

**Verdict: BLOCKED.** No critical or high finding is open, and no check failed. Four of the 34 checks have no result yet: three need the test copy at Railway, which does not exist, and one waits for the printed sales list. This is not a clearance for the live site.

| | |
|---|---|
| Audited commit | `607fc1058b3ac9397d7c89093066833b170cc780` on `main` |
| Proof | GitHub Actions run 52900701218, every job green, 1560 tests |
| The audit's own attacks | run 52901572283 on `part/security`, two tests red on purpose |
| Where it ran | GitHub's runners, with made-up people and a database that lives for one run |
| `Cargo.lock` | sha256 `c42ceccee9fc0405b7dd640be37fd8cbc0f4285cdb1b2eaf0d29643251f5334d` |
| `web/package-lock.json` | sha256 `3b3c7e5a78aed6a713673208c3f4a0208473308923b78d0d58d512715db87060` |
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
| Medium | 2 (M1, M3) | 2 (M2, M4) |
| Low | 4 (M2-rest, L6, L8, L9) | 6 (L1 to L5, L7) |
| Information | 4 (I1 to I4) | |

Details are in `findings.md`, what to do next in `recommendations.md`.

M1 needs a word here. The threat "someone holds every court" counts as proven, because the approved limits work exactly as written. The audit's attack still took 80 of the 85 court hours of a day from one connection, because those limits do not count bookings with an unchecked proof. The approved rule is the gap, and only the owner can change it.

## Checks without a result

| Check | What ran on GitHub's runner | What is missing |
|---|---|---|
| NFR-21 | All secrets replaced in the running program, the old ones refused | The same on the test copy, as the approved sentence asks |
| threat-database-attack | The app's own login cannot change the log or the invoices | A connection from the internet to the real database |
| NFR-23 | Every button that the step lists name exists in the app | The owner follows the lists on the test copy |
| printed-sales-list | Nothing | The page itself, see `evidence/printed-sales-list.txt` |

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

Three more changes reached `main` while this was written (up to `d669cf9`). They change pages, page tests and `ops/proof-rows.json`; the server, the migrations, the workflows and the image are the same. They are part of the next look, together with the printed sales list.
