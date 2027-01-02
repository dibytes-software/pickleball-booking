# Pickleball booking

Court booking for pickleball venues in the Philippines. One installation serves many venues, each with its own address, database, staff, prices and invoice numbers. Players book an hour on their phone without an account and pay the venue directly by GCash, Maya or bank. A clerk of the venue checks that the money arrived and approves. The player gets one email with a QR code and the BIR invoice.

**State:** being built. Nothing is deployed yet, and no account at an outside service exists.

## Where to read

| You are | Read |
|---|---|
| At the counter, or the owner | [docs/USER-GUIDE.md](docs/USER-GUIDE.md) |
| The owner: install, update, undo, restore, alarms | [docs/RUNBOOK.md](docs/RUNBOOK.md) |
| Asked about personal data, or there was a leak | [docs/PRIVACY-STEPS.md](docs/PRIVACY-STEPS.md) |
| Filing with the BIR | [docs/BIR-FILING.md](docs/BIR-FILING.md) |
| Curious what is new | [RELEASE_NOTES.md](RELEASE_NOTES.md) |
| Changing the code | [docs/HANDBOOK.md](docs/HANDBOOK.md), then [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [DATA.md](DATA.md) and [DESIGN.md](DESIGN.md) |
| Asking what it must do, and why | [requirements](forge/requirements-261230-1357/requirements.md) and the [decision about the stack](docs/adr/0001-tech-stack/stack-decision.md) |

## What is where

| Folder | What |
|---|---|
| `crates/rules` | Prices, tax, time limits, decisions. No database, no clock |
| `crates/papers`, `crates/pictures` | Invoices as PDF and QR codes; uploaded pictures |
| `crates/server` | The program: addresses, rights, jobs, emails, copies, signals |
| `web` | The pages, and the browser tests |
| `migrations` | Tables, keys and checks |
| `ops` | Restore, nightly fetch, and what the checks on GitHub run |
| `.railway/railway.ts`, `Dockerfile`, `.env.example` | What runs at Railway, how it is built, every setting |

## Check a change

Push a branch. GitHub compiles it, runs all tests against a real PostgreSQL 18, starts the finished program with stand-ins for Resend, the storage and the watcher, and walks through it with a browser. `bash ops/ci-wait.sh` waits for the result and prints only what failed.

A change that is merged into `main` with all checks green reaches the test copy by itself. The live site changes only when the owner starts "Put live".

## The program

```text
pickleball-booking migrate    brings the tables up to date; before each start of a new version
pickleball-booking serve      the website and all jobs
pickleball-booking owner      makes the first owner of an empty system and prints the invitation link
pickleball-booking add-venue  adds a venue at an address of its own, with its first owner
```

Each setting is explained in [.env.example](.env.example). `serve` names every missing one and stops.

## Rights

The code belongs to the owner of the venue's business and is not published. Parts by others keep their own licences; every picture and font is listed with its licence, and the checks refuse one without.
