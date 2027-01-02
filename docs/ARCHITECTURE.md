# How the app is built

The stack is decided in `adr/0001-tech-stack/stack-decision.md`. The data decisions are in `../DATA.md`, the look in `../DESIGN.md`, the rules and diagrams in `../forge/requirements-261230-1357/requirements.md`. This page says how the parts fit together.

```mermaid
flowchart LR
  phone[Player's phone] --> app
  desk[Desk, check-in, owner] --> app
  subgraph host [One program]
    app[Web: pages and /api] --> db[(PostgreSQL 18)]
    worker[Jobs, every few seconds to every night] --> db
  end
  worker -->|emails| resend[Resend]
  resend -->|signed reports| app
  worker -->|encrypted copies| outside[Storage outside Railway]
  outside -->|nightly| home[Computer in the Philippines]
  watch[Watching service] -->|healthz, metrics| app
```

## Parts

| Part | Job | May use |
|---|---|---|
| `crates/rules` | Prices, tax, time limits, decisions, checks of typed text, the words of answers. No database, no clock, no files | nothing of ours |
| `crates/papers` | Draws the invoice, credit memo and payment receipt as PDF, and QR codes | `rules`, for amounts in words |
| `crates/pictures` | Opens an uploaded picture, saves it anew, compares two pictures | nothing of ours |
| `crates/server` | Addresses, rights, transactions, jobs. Asks `rules` before it writes | all three |
| `web` | Pages in React. Shows what the server says and never works out a price or a right itself | the server's `/api` |
| `migrations` | Tables, keys and checks. The database refuses what must never happen | |

`web/src/lib/api.ts` is the written contract between pages and server.

## Many venues

Each venue has a PostgreSQL database of its own, with the same tables. The first one is the database in `DATABASE_URL`, at the address in `PUBLIC_URL`. Its table `other_venue` lists the others: the name of the database and the address. Why it is done like this is in [adr/0002-many-venues.md](adr/0002-many-venues.md).

- At start the program makes one `App` for each venue: its own connections, its own address, the same settings otherwise. Handlers, jobs, emails and copies get one `App` and cannot see another.
- Every 2 seconds it looks whether the list has changed. Then it makes all of them anew and shows the new websites. Requests and jobs of the old ones are finished first. So a venue that was added on the page "Venues" opens without a restart.
- That page hands out a database that `migrate` has made in advance (`venue_place`). The running app can neither make a database nor change a table.
- `venues.rs` looks at the host a browser asked for and hands the request to the website of that venue. Any other host gets "There is no venue at this address." Only `/healthz`, `/metrics` and `/hooks/resend` answer everywhere, because the host and Resend know one address. `/readyz` speaks for the venue at that address, because each has a monitor of its own.
- One signal to the watcher stands for all venues. "All is well" is told only when it is true for each of them.
- The copies of the other venues lie in a folder with the name of their database, those of the first one at the top. Each copy says in `about.json` whose it is.
- Emails leave from one mailbox. Those of the other venues carry their own name with their address behind it, and a tag that brings the delivery report back to the right database.

## What happens on a change

1. `routes.rs` checks who is asking. An address without a rule cannot be added.
2. The handler opens one transaction. `once.rs` looks whether this request was answered before; then it gives the same answer again.
3. It locks the booking and looks at the state again, so the first of two decisions counts.
4. `rules` says yes or no with the sentence for the person.
5. The rows are written: hours, payment, paper, email to send, log entry. All or none.
6. Jobs do the slow part afterwards: draw the PDF, send the email, make copies. They look in the database for what is due, so nothing is lost when the program stops.

Two people can never hold one court hour because `court_hour` has the key (court, hour). Holds, bookings, walk-ins and blocks all write there. Numbers of invoices come from one locked row in the same transaction, so there are no gaps. Papers and log entries cannot be changed, not even with the app's own login.

## Design of the rules

The calculation is a crate without side effects: values in, values out. Its tables, limits and states come from "Rules and exact numbers" and the diagrams in the requirements. Each of the 57 golden examples is a test there; those that touch the database or a page are tested again at that level.

## Packages for solved problems

| Need | Package | Why this one |
|---|---|---|
| Web server | axum, tower-http | in the decision |
| Database | sqlx | in the decision; the compiler checks every question against the tables |
| Money, time | rust_decimal, jiff | exact decimals; Manila time without surprises |
| Passwords, codes | argon2, totp-rs, subtle | the known ones for the job |
| Limits per connection | governor | tower_governor adds one layer we do not need |
| Email | reqwest to Resend's API | one address with one header; resend-rs would add a package for one call |
| PDF, QR | typst, qrcode | in the decision |
| Pictures | image | in the decision |
| Encrypted copies | age, object_store | in the decision |
| Pages | React, TanStack Query, React Router, Radix pieces from shadcn, zod | in the decision |

**Different from the list in the requirements:** staff sessions are a hashed token in our own table instead of tower-sessions and axum-login. The rules need one session for each person, an end after one hour without use that repeated background questions do not extend, and an end in the same transaction that switches a person off. With the packages this would have been their table plus ours.

garde, for checking input, is not used either, because the code did not need it. A request is read into a typed value, and every typed field goes through its own check in `crates/rules/src/input.rs`. That check cleans the text and answers with the sentence from the requirements; garde only says whether a value is allowed, so it would have come on top.

utoipa, which writes a description of the interface, was looked at for the decision and is not used. Only our own pages read the interface, and `web/src/lib/api.ts` is its description.

## Known limits

Every deliberate shortcut carries a `ponytail:` comment with its limit, and they are collected in `../DEBT.md`. The largest limit is the design itself: one program runs web and jobs together, on one machine. That is enough for 40 requests a second; a second machine needs the counters of requests per connection moved into the database.
