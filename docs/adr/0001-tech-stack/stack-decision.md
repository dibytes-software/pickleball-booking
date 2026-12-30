# Stack decision — pickleball court booking

Status: owner-mandated
Date: 2026-12-30
Decision-makers: owner (client) · consulted: 47 sources in `sources.tsv` · informed: build
Recommendation: O-2
Decision: O-1
Confidence: moderate — how each host behaved in 2026 is documented by the hosts and by news reports; nothing has been measured with our own app yet
Robustness: robust — O-2 stays ahead of O-1 in all 26 variations of the weights; O-4 (Django) would come level or ahead in 9 of them, but the brief rules it out
Approval: owner-mandated (A-92, 2026-12-30) — fitness validated, risks recorded, ledger:8c226c9b9b5d214a

**Y-statement:** In the context of one pickleball venue in the Philippines that sells court hours online and at the counter, facing double bookings, BIR record rules and one person who looks after the app, we decided for O-1 (Rust with axum and sqlx, PostgreSQL 18, React with shadcn, hosted on Railway) and neglected O-2 (the same app on DigitalOcean), O-3 (Fastify) and O-4 (Django), to achieve bookings that the database itself protects, in the language and on the host the owner asked for, at about ₱2,900 a month, accepting a host without an uptime promise that had an eight-hour outage and a break-in in 2026.

## Context and problem statement

One venue with 5 to 8 courts opens around February 2027 (A-1, A-4). Players book by the hour, pay by GCash, Maya or bank, and upload proof. A clerk approves (SC-1, SC-3). The database must refuse double bookings, walk-ins included (SC-4). Every paid booking gets a BIR invoice, and records stay for 10 years (A-35, A-60). The owner maintains the app alone (A-53). They have run a Linux server, PostgreSQL and a Rust program before, but not Docker (A-82).

What the owner has already fixed:

- The brief says it must be Rust, with Vite, shadcn and Tailwind (A-40).
- The owner chose Railway, PostgreSQL and Resend (A-41), and kept Railway after hearing about its two bad events of 2026, with safeguards (A-83, A-92).
- The budget is ₱1,500 to ₱5,000 a month (A-66). Plan for five years (A-79). Only free parts that do not force the owner to publish code (A-80).

How much is needed: 200 people looking at once, 20 new holds in one minute, at most 136 court hours a day (A-43). That is about 40 requests a second. It is a small system with strict rules, not a large one.

How hard each part is to change later:

| part | can we change it later? |
|---|---|
| Host (Railway or DigitalOcean) | Easy until the BIR papers are filed. After that a move means filing again, about 20 working days (A-78). |
| PostgreSQL | Hard. Avoid. |
| Rust, axum, sqlx | Hard. A change is a rewrite. |
| React, Vite, shadcn, Tailwind | Medium. A new front end, same server. |
| Resend | Easy. One small module. |

## Knock-out gates

| gate | O-1 | O-2 | O-3 | O-4 | evidence |
|---|---|---|---|---|---|
| Free licences that never force you to publish your code (A-80) | pass | pass | pass | pass | [S-43] psycopg in O-4 is LGPL, which is fine when used as a normal library |
| Every main part is maintained today | pass | pass | pass | pass | [S-33] [S-05] [S-06] |
| Supported today, and new versions keep coming (A-79) | pass | pass | pass | pass | [S-02] [S-05] [S-06] [S-08] [S-10] [S-13] No option has one version that lasts five years, so the yearly check decides |
| No published open flaw that this app can reach in the pinned versions | pass | pass | pass | pass | [S-34] O-4 has one in Pillow, in a function this app would not use |
| PostgreSQL 18 in Singapore, without Docker knowledge (A-81, A-82) | pass | pass | pass | pass | [S-38] [S-39] [S-40] [S-41] [S-45] |
| Built in Rust with Vite, shadcn and Tailwind (A-40, a "must" in the brief) | pass | pass | fail | fail | the brief |

O-3 and O-4 fail the owner's own rule. They are still scored, so the owner can see what the rule costs.

## Decision drivers

Weights agreed by the owner before scoring (A-84, review rev 12).

| driver | scenario and threshold | weight | traces |
|---|---|---|---|
| RQ-1 Records never lost or doubled | 64 people press "book" for the same court hour at the same moment, 100 times. Exactly one booking each time. A wrong database command is found before release, not by a player. | 3 (H) | A-3, A-10, A-17, SC-1, SC-4 |
| RQ-2 Quick recovery | The database or the whole host fails. At most 5 minutes of work are lost and the app is back within 4 hours. | 3 (H) | A-51, A-83, SC-9 |
| RQ-3 Little upkeep | One person keeps every part on a supported version for five years, without a rebuild. | 3 (H) | A-53, A-79, SC-9 |
| RQ-4 Security record | No outsider gets names, screenshots or invoices, through the app or through the host. | 2 (M) | A-46, A-47, SC-11 |
| RQ-5 Opening on time | Bookings open around February 2027, with the approved screens and staff accounts. | 2 (M) | A-4, A-7, A-31, SC-7 |
| RQ-6 Monthly cost | Everything together stays within ₱1,500 to ₱5,000 a month with VAT. | 2 (M) | A-66, A-81 |
| RQ-7 Speed | 200 people look at free courts and 20 holds arrive in one minute. Pages stay fast. | 1 (L) | A-43, SC-1 |
| RQ-8 Ease of leaving | The owner moves to another host with all data and without rewriting the app. | 1 (L) | A-54, A-72, SC-12 |

ISO 25010 check: functional fit is RQ-1 and the gates; reliability RQ-1 and RQ-2; maintainability RQ-3; security RQ-4; speed RQ-7; portability RQ-8. Working with other systems does not apply, because email is the only outside connection. Usability does not differ, except that O-4 would have to rebuild the approved screens (RQ-5).

## Considered options

### O-1 Rust with axum 0.8 and sqlx 0.9 on Railway

PostgreSQL 18, Vite 8, React 19, shadcn and Tailwind 4. Resend for email. Railway Pro in Singapore, with the safeguards of A-83. The owner's choice (A-41, A-83, A-92).

### O-2 Rust with axum 0.8 and sqlx 0.9 on DigitalOcean

The same app, line for line. DigitalOcean App Platform and one managed PostgreSQL 18 server in Singapore. Shows what the host alone changes.

### O-3 TypeScript with Fastify 5 and pg 8 on Railway

PostgreSQL 18 and the same front end. The common choice for this kind of app, used as the yardstick.

### O-4 Python with Django 5.2 LTS and htmx 2 on Railway

PostgreSQL 18. The server builds the pages and there is no separate front end. A different way of building the same thing.

## Comparison matrix

What each score means was fixed for every driver before scoring:

- **RQ-1:** 5 the toolkit knows the no-overlap rule and tests for it. 4 the rule is plain SQL and every query is checked before release. 3 the rule is plain SQL and a wrong query shows up only when it runs. 1 the database cannot hold the rule.
- **RQ-2:** 5 a spare takes over by itself. 4 restore to the last minutes, a broken server is replaced for you, uptime is promised in writing, and no event in the last 12 months kept running apps down for more than 4 hours. 3 restore to the last minutes, but no written promise or such an event. 2 daily copies only.
- **RQ-3:** 5, minus 1 for each: the main framework has no version with two years of promised fixes; the server parts needed security updates on more than 6 days in the last 12 months; the owner must run an extra hourly copy and alarm because the host promises nothing; a separate JavaScript front end.
- **RQ-4:** 5, minus 2 if attackers took customers' secrets from the host in the last 12 months, minus 1 for each: a main part under 6 of 10 on the OpenSSF Scorecard; npm packages on the live server; a published open flaw in a pinned part.
- **RQ-5:** 5, minus 1 for each: staff accounts built from separate packages; the approved screens rebuilt without shadcn; slow builds.
- **RQ-6:** 5 up to ₱2,000. 4 up to ₱3,000. 3 up to ₱4,000. 2 up to ₱5,000. 1 above.
- **RQ-7:** 5 the need fits in a quarter of one processor core by published results. 3 in one core. 1 needs more.
- **RQ-8:** 5 data leaves as a standard copy and the app is one program file. 4 the app also needs its language and packages at the new place. 2 the data must be converted.

| driver (weight) | O-1 | O-2 | O-3 | O-4 |
|---|---|---|---|---|
| RQ-1 (3) | 4 plain SQL rule, every query checked before release [S-01] [S-04] | 4 the same app [S-01] [S-04] | 3 plain SQL rule, queries checked when they run [S-01] [S-42] | 5 the rule is part of the data model [S-12] |
| RQ-2 (3) | 3 restore to a chosen moment, no promise, eight hours down in May [S-16] [S-17] [S-19] | 4 restore to the last minutes, server replaced for you, written promise [S-22] [S-23] [S-24] [S-25] | 3 as O-1 [S-16] [S-17] [S-19] | 3 as O-1 [S-16] [S-17] [S-19] |
| RQ-3 (3) | 2 no long support for axum, own hourly copy, separate front end [S-07] [S-17] [S-34] | 3 no long support for axum, separate front end [S-07] [S-24] [S-34] | 1 short support for Fastify, 12 update days, own hourly copy, separate front end [S-09] [S-17] [S-34] | 3 supported to 2028, 12 update days, own hourly copy [S-13] [S-17] [S-34] |
| RQ-4 (2) | 2 break-in at the host, axum 5.5 and sqlx 4.6 [S-21] [S-33] [S-34] | 4 no break-in found, same axum and sqlx marks [S-25] [S-33] [S-34] | 2 break-in at the host, npm packages on the live server [S-11] [S-21] [S-33] | 2 break-in at the host, one open flaw in Pillow [S-21] [S-33] [S-34] |
| RQ-5 (2) | 3 staff accounts from separate packages, slower builds [S-04] [S-07] [S-36] | 3 the same app [S-04] [S-07] [S-36] | 4 staff accounts from separate packages [S-36] [S-43] | 4 accounts included, approved screens rebuilt [S-15] [S-36] |
| RQ-6 (2) | 4 about ₱2,900 [S-18] [S-30] [S-32] | 3 about ₱3,600 to ₱3,800 [S-28] [S-29] [S-30] [S-32] | 4 about ₱2,900 [S-18] [S-30] [S-32] | 4 about ₱2,900 [S-18] [S-30] [S-32] |
| RQ-7 (1) | 5 far above the need [S-35] | 5 far above the need [S-35] | 5 far above the need [S-35] | 5 far above the need [S-35] |
| RQ-8 (1) | 5 standard copy and one program file [S-02] [S-38] | 5 standard copy and one program file [S-02] [S-39] [S-46] | 4 also needs Node.js and packages [S-02] [S-10] | 4 also needs Python and packages [S-02] [S-13] |
| weighted total (secondary view, of 85) | 55 | 63 | 50 | 62 |

Compared with the yardstick O-3: O-1 is better on 3 drivers and worse on 1. O-2 is better on 5 and worse on 2. O-4 is better on 2 and worse on none.
Compared with the strongest one, O-2: O-1 is better on 1 and worse on 3. O-3 is better on 2 and worse on 5. O-4 is better on 3 and worse on 3.

## Sensitivity sweep

26 runs: the agreed weights, each weight one higher and one lower, each driver left out, and all drivers equal.

| question | result |
|---|---|
| Does O-1 ever reach O-2? | No. The smallest lead of O-2 is 3 points (all drivers equal), the usual lead is 8. |
| What would it take? | O-2 leads on the host only: recovery, upkeep and security record. If those three did not matter, O-1 would win on cost. |
| Does O-4 ever pass O-2? | Yes, in 3 runs (security record one lower or left out, recovery left out). It is level in 6 more. |
| What does the Rust rule cost? | Django on DigitalOcean was not a listed option. By the same scales it would reach 70. |

## Decision outcome

**The research recommends O-2.** It is the same app as O-1, so Rust and the design stay. The difference is the host. DigitalOcean promises uptime in writing, replaces a broken database server by itself, and has no entry in 2026 about running apps going down everywhere or a break-in [S-22] [S-23] [S-24] [S-25]. Railway has no such promise and had both [S-17] [S-19] [S-21]. The price is about ₱800 more a month.

**The owner chose O-1.** On 2026-12-30 the owner saw this comparison, with O-2 ahead by 63 points to 55, and answered "Stay on Railway" (A-92). It passes every gate and meets the recovery limits in a normal failure. In an outage of all of Railway it can miss them. The owner accepted that, with safeguards (A-83).

Questions the owner-mandated path must answer:

- **Why this stack?** The brief asks for Rust, Vite, shadcn and Tailwind. The owner then named Railway, PostgreSQL and Resend. The owner has already run a Rust program and PostgreSQL for real use (A-82).
- **Which stacks do the people know?** The owner: a Linux server, PostgreSQL and Rust, not Docker (A-82). They were not asked about Python or Node.js. The builder is this tool. It ships no record of finished builds for any of the four, so that counts for none of them.
- **Which alternatives were considered?** O-2, O-3 and O-4 here. Neon, Render, Fly.io, Alibaba Cloud and SQLite with Litestream were looked at earlier and dropped: no better fit within the budget, or not PostgreSQL.

**If this fails, how? (premortem)** It is January 2028 and this choice has failed us. Railway went down on a Saturday evening for longer than four hours. The outside copy was there, but nobody had practised starting the app somewhere else, so the desk worked from the morning email and paper. In the same year axum and sqlx both had breaking releases, the updates were put off, and a security fix no longer fitted the old version. Both causes were known at the start. The safeguards below exist for them, and they only work if the restore is practised and the yearly check really happens.

## Pros and cons of the options

### O-1, chosen by the owner

- Good: the database refuses a double booking [S-01], and each query is checked against a real database before release [S-04].
- Good: the lowest cost of the Rust options [S-18].
- Bad: no uptime promise [S-17], eight hours down in May [S-19], secrets stolen from some customers in October [S-21].

### O-2, recommended: why not?

- Good: a written promise with credit [S-22] [S-23], and a broken server is replaced for you [S-24].
- Bad: about ₱700 to ₱900 more a month [S-28] [S-29].
- Bad: the $15 database plan is one server. DigitalOcean itself recommends that plan for development and testing [S-29]. A pair costs $60, which brings the total to about ₱7,000 a month, above the budget.
- Bad: on 2 and 3 July 2026 restoring a database was slow for about ten hours [S-26]. On 6 March some apps answered with an error; the status page does not say for how long [S-25].
- Bad: deleting the database deletes its copies too [S-24], so the nightly copy in the Philippines (A-77) is still needed.
- Bad: one more account to open. The owner has not said they have one.

### O-3, why not?

- Good: the most ready-made parts, and the approved screens work as they are [S-36].
- Bad: not Rust, which the brief requires.
- Bad: the most upkeep of the four [S-09] [S-34], and npm packages run on the live server. A worm hit over 500 npm packages in 2025 [S-11].

### O-4, why not?

- Good: the no-overlap rule and staff accounts are part of the toolkit [S-12] [S-15], with promised support to April 2028 [S-13].
- Bad: not Rust, and it cannot use shadcn, which the brief requires [S-36].
- Bad: the approved screens would have to be built again in another way.

## Consequences

- Good: two people can never hold the same court hour, not even through a fault in the app, because the database refuses the second one.
- Good: one program file and one database to run. No Docker knowledge needed.
- Bad: Railway promises no uptime. Mitigation: an outside service watches the site (A-52), staff get the day's bookings by email each morning (A-83), and the counter page keeps its last list with its time. Look again when: Railway is down for more than 4 hours in total within 3 months.
- Bad: an outage of all of Railway can also hide its own backups [S-19]. Mitigation: an encrypted copy outside Railway every hour and a nightly copy in the Philippines (A-77, A-83). In that rare case up to one hour of work can be lost, not 5 minutes. Look again when: a copy is older than 2 hours twice in a month.
- Bad: axum and sqlx bring breaking releases, five between them since 2023 [S-05] [S-06]. Mitigation: exact versions are fixed, updates run through the tests, and the yearly check (A-79) includes them. Look again when: an update needs more than two working days, or one of them has had no release of any kind for 12 months.
- Bad: builds are slower because each query is checked [S-04]. Mitigation: the build keeps its cache. Look again when: a small change takes more than 15 minutes to reach the test copy.
- Risk: someone breaks into Railway again and reads stored settings. Mitigation: very few secrets are kept there. The Resend key can only send from one address, the database is not on the public internet, and the key that opens the outside copies is never stored on Railway. Look again when: Railway reports another break-in that reached customer data.
- Risk: Resend refuses emails above its limit and does not send them later [S-31]. Mitigation: the paid plan has no daily limit [S-30], and the app keeps each email until Resend accepts it. Look again when: an email waits longer than 30 minutes.
- Risk: PostgreSQL 18 before version 18.7 had faults that can damage indexes [S-44]. Mitigation: start on 18.7 or newer and stay on the newest small release.
- Risk: the BIR papers name the host. Mitigation: decide the host before filing. Look again when: a move is wanted later. It means filing again (A-78).

How to leave: the data leaves as a standard PostgreSQL copy, and the app is one program file that also runs on a plain Linux server, which the owner knows (A-82). Email moves by changing one module.

## Failure-mode checks

- **Chosen because it is fashionable?** No. The brief asks for Rust. The published speed tests show that speed is not a reason: every option is far above the need [S-35].
- **Too many moving parts?** No. One program and one database. No queue, no separate cache, no second language on the server.
- **How many novel parts?** One: Rust for a small business app. PostgreSQL, React and email are ordinary.
- **Will it need a rewrite?** Not planned. No option has one version supported for five years, so each needs updates on the way (RQ-3).
- **Is the tool scoring its own favourite?** I am an AI model and may favour what I have seen most often: TypeScript, Python and React. React is here because the brief asks for shadcn. A preprint found that AI-written code differs by up to 84% in quality between similar libraries, but it does not rank these [S-37]. So nobody knows which of these four I would build best.

## Disconfirmation log

What I searched for against each option, on 2026-12-30. The full list is in `queries.tsv`.

- **O-1:** complaints about axum and sqlx (slow builds, breaking releases, no team that reported leaving Rust); Railway's outages and the October break-in (both real, both used here).
- **O-2:** outages, break-ins and complaints about DigitalOcean. Found repeated deployment delays, slow restores in July and a control panel fault of 3.5 hours in August [S-26] [S-27]. Found no break-in in 2026.
- **O-3:** npm attacks. Found look-alike packages and attacks on package authors, and no break-in at Fastify itself.
- **O-4:** trouble with Django and htmx for booking screens. Found a round trip for each action and a plainer look, and nothing about booking apps.

## Confirmation

The build runs this test before writing features. The limits are fixed now. The two speed limits are my proposal and come back in the final review. Results go in `confirmation-results.md`.

| what must be true | how it is tested | limit |
|---|---|---|
| No double booking | 64 requests for the same court hour at the same moment, 100 rounds, on the plan we will pay for | exactly one booking per round, no exception |
| Fast enough | 40 requests a second for free courts plus 20 holds a minute, for 10 minutes, arriving at a steady rate whether or not earlier ones are answered | 95 of 100 answers within 300 ms, 99 of 100 within 1 second, measured at the server's door; errors under 0.1% |
| Restore works | restore to a chosen minute into a new database and point a copy of the app at it | at most 5 minutes lost, back within 4 hours |
| The outside copy works | start the app from the hourly copy on a computer outside Railway | all bookings and invoices present, invoice totals equal to the centavo |
| Builds are quick enough | a small change from upload to the test copy | 15 minutes at most |
| The cost holds | Railway's own usage page after 7 days with test traffic | $20 a month or less |

Each test runs at least 5 times on the same plan and in the same location. The versions tested are the ones in the lock files. If a limit is missed, this decision is opened again.

## More information

**How it runs**

- Live site and test copy are two separate environments in one Railway project, Singapore (`asia-southeast1-eqsg3a`) [S-40]. The project is in the owner's name (A-72).
- Railway builds each environment from the same saved version of the code with fixed package versions. A deploy to the live site needs the owner's OK (A-45). On the Pro plan the earlier build can be put back within 120 hours; after that it is built again from the code [S-18].
- The database is reachable only inside the project. The deploy key works for one environment only, and secrets are sealed [S-47].
- Database files survive a new deploy. Point-in-time recovery is switched on from the first day [S-16]. The restore test above uses a separate database, never the live one.
- My proposal: error logs are kept for 30 days and hold no names, emails or screenshots. The approval log and invoices follow A-35.
- Closing down: export everything, check the copy in the Philippines, then delete the project (SC-12).
- Money: Railway Pro $20 and Resend Pro $20, together about ₱2,900 a month with VAT at ₱64.33 to the dollar [S-18] [S-30] [S-32]. My estimate of our use is $10 to $17, inside the $20 that Railway includes.

**No good evidence exists for these. They are judgment calls:**

- How long a restore really takes on either host. Neither says. The test above measures it.
- How reliable Railway or DigitalOcean will be in the next five years. One bad year does not prove the next.
- Which of these stacks this tool builds faster or with fewer mistakes.
- How quickly another developer in the Philippines could take over a Rust app.
- Whether the owner would find Django or Node.js easier. They were not asked.

**Small choices that are easy to change later:** React Router or no router, form checks with zod, tests with Vitest and Playwright, invoice PDF with typst, image checks with the `image` crates. In each case: use the common free package, because it can be replaced in a day or two.

Ledgers: `sources.tsv`, `claims.tsv`, `queries.tsv`, `evidence/`.
