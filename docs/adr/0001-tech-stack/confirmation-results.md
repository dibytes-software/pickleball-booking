# Results of the confirmation test

The test and its six limits were fixed in [stack-decision.md](stack-decision.md), under "Confirmation", before anything was built. No limit was changed.

**So far:** the two limits that a computer of GitHub can show are met there, in all five runs. No limit is missed. On the plan we will pay for at Railway, nothing is measured yet: that waits for the test copy, which needs the owner's Railway account.

| what must be true | limit | on a runner of GitHub | on the plan we will pay for |
|---|---|---|---|
| No double booking | 64 requests for the same court hour at the same moment, 100 rounds: exactly one booking per round, no exception | **met**, 500 of 500 rounds | not measured, waits for the test copy |
| Fast enough | 40 requests a second for free courts plus 20 holds a minute, for 10 minutes, at a steady rate: 95 of 100 answers within 300 ms, 99 of 100 within 1 second, errors under 0.1% | **met**: 95 of 100 within 5.9 ms, 99 of 100 within 9.4 ms in the slowest run, no errors | not measured, waits for the test copy |
| Restore works | restore to a chosen minute: at most 5 minutes lost, back within 4 hours | cannot be shown there | not measured, waits for the test copy |
| The outside copy works | start the app from the hourly copy on a computer outside Railway: all bookings and invoices present, invoice totals equal to the centavo | rehearsed 5 times with a stand-in for the storage, 5 times right | not measured, waits for the test copy |
| Builds are quick enough | a small change from upload to the test copy: 15 minutes at most | cannot be shown there | not measured, waits for the test copy |
| The cost holds | Railway's own usage page after 7 days with test traffic: $20 a month or less | cannot be shown there | not measured, waits for the test copy |

## No double booking, and fast enough

Five runs side by side on 31 December 2026, each on a machine of its own with a database of its own: [Load, run 52871592002](https://github.com/dibytes-software/pickleball-booking/actions/runs/52871592002), commit `4e79a83`, whose [CI run 52865067531](https://github.com/dibytes-software/pickleball-booking/actions/runs/52865067531) is green.

| | run 1 | run 2 | run 3 | run 4 | run 5 |
|---|---|---|---|---|---|
| Rounds with exactly one owner, of 100 | 100 | 100 | 100 | 100 | 100 |
| All 64 answers there, middle round | 255 ms | 231 ms | 146 ms | 133 ms | 223 ms |
| All 64 answers there, slowest round | 608 ms | 715 ms | 367 ms | 373 ms | 668 ms |
| Hours with two bookings, holds lost | 0 | 0 | 0 | 0 | 0 |
| Half of the answers within | 2.4 ms | 2.5 ms | 2.1 ms | 1.8 ms | 2.7 ms |
| **95 of 100 within** (limit 300 ms) | **5.4 ms** | **5.5 ms** | **4.1 ms** | **3.3 ms** | **5.9 ms** |
| **99 of 100 within** (limit 1000 ms) | **9.0 ms** | **8.9 ms** | **6.7 ms** | **5.8 ms** | **9.4 ms** |
| Slowest answer | 31 ms | 63 ms | 43 ms | 61 ms | 33 ms |
| Answers in 10 minutes | 27,023 | 27,021 | 27,028 | 27,026 | 27,027 |
| Failed (limit 0.1%) | 0 | 0 | 0 | 0 | 0 |
| Requests not sent in time | 0 | 0 | 0 | 0 | 0 |
| Holds made | 201 | 201 | 201 | 201 | 201 |
| Processor (AMD EPYC) | 7763 | 7763 | 9V45 | 9V45 | 7763 |

**The machine:** GitHub's `ubuntu-latest`, 2 processor cores and 7.7 GB of memory. The app, PostgreSQL 18 and the program that sends the requests (k6) share it, so there is no network between them. At Railway there will be one.

**The data:** five years of a full venue, all made up: 113,900 bookings, 114,500 invoices and credit memos, 374,000 log entries, 239,000 emails. In the middle of the load the app also made the hourly copy, as it can on a busy evening.

**What differs from the real thing:**

- Pictures and PDFs have a few bytes, so the database has 0.6 GB instead of about 3 GB. None of these requests reads them.
- The program has the same build settings as the one Railway builds, plus the clock that only tests can set.
- The limits per internet connection were raised, because all requests come from one computer.

## The outside copy, as a rehearsal

In every CI run the app makes its encrypted hourly copy into a stand-in for the storage. The copy is fetched, opened with the owner's key and restored into an empty database, and a second app starts from it. All 200 bookings, 200 payments and 200 invoices were there with the same amounts in each of these five runs of `main`: 52859899812, 52861116510, 52861530864, 52864077654 and 52865067531. The real test needs a copy that was made at Railway and lies in the real storage.

## Once the test copy is there

- The first two limits, five times: `ROUNDS=100 MINUTES=10 bash ops/load/run.sh https://<the test copy> <its host again>`. It refuses any address that is not typed twice. The test copy needs `LIMIT_FACTOR=1000` for this time.
- The other four as the table says. If a limit is missed, the decision is opened again.
