# Coverage

## OWASP Top 10:2025

| Category | Looked at | Result |
|---|---|---|
| A01 Broken Access Control | Every address with every right; other people's links, papers and pictures; requests from other websites; fresh code | L9-rest, L11, I2, I7 open. M2, L5, L9 repaired |
| A02 Security Misconfiguration | Headers, content policy, image, settings without defaults, rights of the database login | I1 open. L7 repaired. Settings at Railway not tested |
| A03 Software Supply Chain Failures | Lock files, scans, licences; the program that makes the versions; actions in every workflow and the images of the program fixed by their hash, the test database `postgres:18` only by its version | None open |
| A04 Cryptographic Failures | Argon2id, sealed secrets, encrypted copies, random links, HTTPS redirect | M2-rest open. Real certificate not tested |
| A05 Injection | Queries, pages, emails, PDFs, spreadsheets, commands | None open. L4 repaired |
| A06 Insecure Design | Limits, races, prices, the way of a payment | M1-rest, L6, L12, L13, I6 open. M1, M4 repaired |
| A07 Authentication Failures | Sign-in, second step, lock, reset links, sessions | L14, L15 open. L1, L2, L3 repaired |
| A08 Software or Data Integrity Failures | Release path, restore, delivery reports | M3, L8 open. M5, L10 repaired |
| A09 Security Logging and Alerting Failures | Chained log, personal data in logs, failed jobs | I3, I4, I5 open. Alerts to the owner not tested |
| A10 Mishandling of Exceptional Conditions | Outages of database, mail and storage; jobs that panic or hang; error pages | None open |

The app has no AI features. It makes no request to an address that a visitor chooses.

## The 27 hardening rows

"Strength" says how much the tests behind a row really show.

| Row | Result | Strength |
|---|---|---|
| SC-11, NFR-16 | pass | Strong: every address against every right |
| threat-guess-password, NFR-17, NFR-19 | pass | Strong: one test for each limit. The header with the connection's address is only trusted, not shown. M1 was outside the approved limits; revision 18 closed it |
| threat-text-as-code | pass | Strong: page, record, log, email, PDF, spreadsheet, tax archive |
| threat-other-website | pass | Strong: a real waiting payment stays undecided, the same request from our page works |
| threat-own-price, threat-race-for-court | pass | Strong |
| threat-leak-in-logs, logs-without-personal-data | pass | Strong for the app's own logs. Railway's log not tested |
| threat-listen-or-frame, NFR-20 | pass | Strong for headers and framing, in a real browser. Real HTTPS not tested |
| NFR-18 | pass | Strong, except that the tests wait 5 seconds and the program 45 (L6) |
| threat-other-booking, threat-payment-account, threat-approve-without-money, threat-former-clerk, threat-stolen-session, threat-reset-link, threat-false-delivery-report, NFR-22 | pass | Strong. Since the first round `ops/proof-rows.json` names the tests they need, so a lost test turns the row red |
| licences-and-credits, main-content-speed | pass | Good. The second is about speed, not security |
| NFR-21, NFR-23, threat-database-attack | **blocked** | Part shown on the runner, the rest needs the test copy |

The weak rows of part 1 are closed, except the three that need the owner's accounts.
