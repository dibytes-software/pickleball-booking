# How we build this

Everyone who works on this repository, person or agent, follows this page.

## What we build

Court booking for one pickleball venue in the Philippines. The owner approved every rule, so nothing is invented here.

| Question | Where |
|---|---|
| What must it do, with exact numbers and exact words? | `forge/requirements-261230-1357/requirements.md` |
| How is it checked? 211 rows | `evals/fullstack/pickleball-booking.spec.yaml` |
| How does it look? | `DESIGN.md`, then `forge/requirements-261230-1357/design-system/README.md`, drawings in `forge/requirements-261230-1357/wireframes/` |
| How is data kept? | `DATA.md`, `migrations/` |
| What do server and pages say to each other? | `web/src/lib/api.ts`. This file is the contract for both sides |
| Why these parts? | `docs/adr/0001-tech-stack/stack-decision.md` |

If a rule seems wrong or missing, do not change it. Take the smallest reading that fits the documents and name it in your report.

`forge/`, `evals/` and `docs/adr/` are pinned byte for byte. Never edit them.

## Where work runs

**Heavy work runs on GitHub's runners, never on this computer.** It has little free memory and disk, and the owner asked for it.

| Here | On the runner |
|---|---|
| Editing, `git`, `gh`, `cargo fmt`, `cargo generate-lockfile`, `npm install`, `npx tsc --noEmit` | `cargo check`, `clippy`, `build`, `test`, Docker, a database, browsers, `vite build`, load tests |

Reading a package's source is free: `~/.cargo/registry/src/*/<name>-<version>/`. Look there before guessing an interface; a wrong guess costs a run of several minutes. Check a whole file for compile errors by eye before you push, and send several finished pieces in one push.

`bash ops/ci-wait.sh` waits for the run of your last push and prints only what failed. Run it in the background and go on with something else.

## Branches

- You have your own folder (a git worktree) and branch. Work only there. Never touch `C:\dev\pickleball-booking` itself or another agent's folder.
- You own the files named in your task. Need a change elsewhere? Make it if it is a few obvious lines, otherwise ask in your report.
- Commit small and often: `feat: …`, `fix: …`, `test: …`, `docs: …`, `ci: …`. No signature lines from tools.
- When a piece works: `git fetch && git merge origin/main`, push, wait for green, then `gh pr create` with a title such as `feat: holds and proof` and `gh pr merge --squash`. Then go on from the new `origin/main`. Merge early, at the latest after each finished group of features, because others build on it.
- Is `main` red after your merge? Repair it before anything else.
- Never force-push, never rewrite `main`, never skip a check, never weaken a test to get it green.

## Code

- The least code that does the job. Use the standard library, then the platform, then a package we already have. No layer with one user, no setting nobody asked for, no "for later".
- Validation at the edge, error handling, security, accessibility and everything the requirements ask for are never left out.
- A deliberate shortcut carries `ponytail: <its limit>, <what to do when it is reached>`.
- Rust: no `unwrap` outside tests, functions under about 50 lines, files under 800. Comments say why, not what.
- Money is `Decimal` with two places, `numeric` in the database and a string such as `"400.00"` in JSON. Never a float.
- Moments are `jiff::Timestamp`, `timestamptz`, RFC 3339 in JSON. The venue runs on `Asia/Manila`.
- **Never** ask the database or the computer for the time. Use `app.clock.now()` and pass it on. SQL never says `now()`. Tests set the clock.
- Queries use `query!`, `query_as!` or `query_scalar!`, so that the compiler checks them against `migrations/`. Text from outside only ever goes in as a parameter.
- Text for people uses the glossary in `requirements.md`: Hold, Proof, Payment to check, Approve, Reject, Booking, Walk-in, Block, Check-in, To settle, Invoice, Credit memo. No emoji, no exclamation marks.
- Logs never hold names, emails, mobile numbers, reference numbers, links, codes or keys.

## Tests

- Each row of the spec needs a test that carries its name: `gv_13_hold_ends_at_15_minutes` in Rust, `[FR-9] copies the amount` in a browser. A script builds the proof list from these names, so a row without a named test counts as not done.
- Rust tests with a database use `#[sqlx::test(migrations = "../../migrations")]`: each gets a new empty database on the runner.
- Test the behaviour the row describes, with its exact numbers and words. Not the private parts of a function.
- All people and amounts are invented. The names are Ana, Ben, Mia, Carla, Leo, Ramon.

## Never

Deploy anything, create a paid or outside resource, send a real email, put a secret or a real person's data in the repository, or change who can see it. Secrets for tests are made up on the spot.

## A note on tools here

A command screener refuses long inline shell commands and anything that looks like bypassing a check. Put the steps in a script file outside the repository and run that. Shell state does not last between commands, so start each one with `cd` into your folder.

## Your report

At the end, in this order and in under 40 lines: what works now (with the CI run that shows it), rows of the spec that are covered, what is missing or doubtful, and anything another part has to know.
