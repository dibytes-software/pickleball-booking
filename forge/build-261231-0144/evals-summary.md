# Test summary

193 of 211 checks of the approved specification are proven, on commit a0e1cf5. 18 are open, and none of those counts as passed. Because rows about data are among the open ones, forge caps its score at 0.50.

| Part | Proven | What it is about |
|---|---|---|
| logic | 57 of 57 | Prices, discounts, VAT, refunds and invoice numbers, against worked examples |
| functional | 77 of 78 | What people do, clicked through in the running app |
| devops | 4 of 9 | Building, putting live, undoing, cost |
| hardening | 24 of 27 | Protection against attacks, speed of the pages |
| ux | 18 of 18 | Every page in every state, on phone, tablet and counter screen |
| monitoring | 2 of 9 | Health pages, alarms |
| data | 11 of 13 | Nothing lost, nothing double, copies and restore |

## How it was tested

- **1634 tests**, all green, on fresh machines of GitHub with an empty database: CI run [52948598459](https://github.com/dibytes-software/pickleball-booking/actions/runs/52948598459) and load run [52951681868](https://github.com/dibytes-software/pickleball-booking/actions/runs/52951681868).
- **Lines of our code that tests reach:** server 95.9 of 100, pages 89.3 of 100, at least 80 asked. Not counted: the tests in the running app, the drills and the pictures. Run [52926457592](https://github.com/dibytes-software/pickleball-booking/actions/runs/52926457592).
- **Load:** 40 looks a second and 20 holds a minute for 10 minutes, 5 times. Half of the answers came within 1.6 to 2.5 ms, 95 of 100 within 3.1 to 5.0 ms, 99 of 100 within 4.8 to 8.3 ms. Allowed are 300 ms for 95 and 1 second for 99. No error. Run [52951681868](https://github.com/dibytes-software/pickleball-booking/actions/runs/52951681868). The numbers come from machines of GitHub, not from Railway.
- **One hour, 64 people at once:** 100 rounds in each of the 5 runs, always exactly one booking.
- **Database:** DATA_INDEXES: PASS plans=227 seq_scans=0 max_seq_rows=1000; MIGRATION_SAFETY: PASS files=10 statements=100 unsafe=0 annotated=35 dialect=postgres; every list and copy compared with its source, no difference.
- **Look:** verdict SHIP, see [the design review](design/design-report.md).
- **Security:** see [the security record](../security-261231-1230/overview.md). Its verdict stays BLOCKED until the checks on the test copy are done.
- **Every requirement one by one:** [requirement-audit.md](requirement-audit.md).

## The measured steps

| Step | Commit | Score | Lines changed |
|---|---|---|---|
| 1 | e4bc753 | 0.10 | 6110 |
| 2 | b3d6f94 | 0.09 | 5345 |
| 3 | 717eccf | 0.30 | 16995 |
| 4 | af59d69 | 0.44 | 17642 |
| 5 | 2345ca1 | 0.50 | 12259 |
| 6 | 3681cf2 | 0.50 | 8837 |
| 7 | d7cb0d3 | 0.50 | 4224 |
| 8 | 705974c | 0.50 | 407 |
| 9 | a0e1cf5 | 0.50 | 54 |

What changed in each step stands in [iterations.tsv](iterations.tsv).

## What is still open

- FR-50 (functional): waits for the answer of the owner about names that begin with =
- SC-9 (devops): waits: the drill on the test copy: the restore to a chosen minute, and the messages of the watching service
- NFR-28 (devops): waits: the test copy at Railway, which only the owner can start
- rollback-keeps-data (devops): waits: undo at Railway itself within 15 minutes, on the test copy
- NFR-30 (devops): waits: seven days of test traffic at Railway
- NFR-31 (devops): waits: the owner follows both step lists on the test copy
- NFR-24 (monitoring): waits: the watching service outside Railway, on the test copy
- watch-1 (monitoring): waits: the test copy at Railway, which only the owner can start
- watch-2 (monitoring): waits: the test copy at Railway, which only the owner can start
- watch-3 (monitoring): waits: the computer in the Philippines and the test copy
- watch-4 (monitoring): waits: the test copy at Railway, which only the owner can start
- watch-5 (monitoring): waits: the message of the watching service, on the test copy at Railway
- NFR-25 (monitoring): waits: the watching service outside Railway, on the live site
- NFR-21 (hardening): waits: secrets replaced on the test copy
- threat-database-attack (hardening): waits: a connection from the internet can only be tried on the test copy at Railway
- NFR-23 (hardening): waits: the step lists walked through on the test copy
- data-restore-drill (data): waits: Railway's own restore to a chosen minute, with at most 300 seconds missing
- data-copy-philippines (data): waits: the message by 9 AM, and the real computer in the Philippines

How to close them: [part 10 of the runbook](../../docs/RUNBOOK.md#10-waits-for-the-owner).
