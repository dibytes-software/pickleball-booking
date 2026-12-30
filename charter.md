# Charter: court booking for one pickleball venue

31 December 2026. Source: `evals/fullstack/pickleball-booking.spec.yaml` and the approved requirements, revision 17, in `forge/requirements-261230-1357/`. Where this page and the requirements differ, the requirements count.

## What we build and why

Players book a court hour on their phone without an account, pay the venue directly by GCash, Maya or bank, and send a screenshot. A clerk checks that the money arrived and approves. The player gets one email with a QR code and the BIR invoice. The venue opens around February 2027.

It worked if, 90 days after opening: no court hour was sold twice, 9 of 10 payments were checked within 10 minutes, no paid booking lacks an invoice number at month end, and more than half of the bookings were made online.

## In scope

Everything in "Functional requirements" (FR-1 to FR-62) and "Non-functional requirements" (NFR-1 to NFR-31): booking online, checking payments, the counter, corrections and refunds, invoices and tax, settings and first day, staff and log, emails, records, copies and restore, watching.

## Out of scope for this release

The list "Out of scope for release one" in the requirements. The app never holds money. This build deploys nothing, creates no paid resource, publishes nothing and keeps the repository private.

## People

| Who | Part |
|---|---|
| Owner (Carla in the examples) | decides scope and rules, starts every deploy, owns all accounts |
| Clerk (Ben, Mia) | uses the desk every day |
| Player (Ana, Leo, Ramon) | books on a phone |
| Accountant | answers `accountant-questions.pdf` before the first emailed invoice |

## Budget and limits

- 40 iterations. Several agents merge at the same time, so one iteration is one measured step of `main`: the pull requests merged since the last measurement, then the score, then keep or take back.
- Heavy work (compiling, database tests, browsers, containers, load tests) runs on GitHub's runners. Several agents work in parallel, each on its own branch. Both by the owner's wish of 31 December 2026.
- Railway Pro $20 and Resend Pro $20 a month are the ceiling for running it.
- BIR rules, the Data Privacy Act and ASVS 5.0.0 level 2, as selected in the requirements.

## Risks

| Risk | What we do about it |
|---|---|
| A court hour is sold twice | The database holds one row for each court and hour. 64 requests at once, 100 rounds, on every change |
| Wrong tax or price | All rules in one crate without a database, pinned to 57 worked examples, then checked again through the running app |
| An invoice that BIR refuses | Before the permit the app sends a payment receipt and cites the paper invoice. The accountant answers the open questions first |
| Parallel work does not fit together | One written contract between server and pages, one handbook, small merges, `main` always green |
| Data is lost | Point-in-time recovery, an hourly copy outside Railway, a nightly copy in the Philippines, restore tried in a test |
| Things we cannot prove without the owner's accounts | They are listed as waiting, never as passed. See the verdict below |

## Feasibility verdict: GO for building, not yet for opening

| Question | Finding, 31 December 2026 |
|---|---|
| Does it compile and run here? | Yes. Rust 1.99.0, PostgreSQL 18 and the pages build on GitHub's runners. A full run takes under 2 minutes with a warm cache |
| Are the licences allowed? | `cargo deny` and `ops/test/parts.sh` check both lock files on every change |
| Is the stack still the approved one? | Yes. `docs/adr/0001-tech-stack/stack-decision.md`, gate `READY` |
| Do its six fixed limits hold? | Results in `docs/adr/0001-tech-stack/confirmation-results.md`. What can run on GitHub's runners is measured there. The limits that name "the plan we will pay for" wait for the owner's Railway account |
| Does it fit the budget? | 211 checks in 40 measured steps with several slices each. Fits |

If a fixed limit is missed, building stops and the owner decides.
