# Threat model

The approved threats stand in `forge/requirements-261230-1357/requirements.md`, "Threats, protections and checks". This file adds what the audit used to look for gaps.

## What is worth attacking

| Asset | Harm to the venue |
|---|---|
| Payment accounts shown to players | Money goes to a thief |
| Decisions about payments | Courts given away without money |
| Invoices, credit memos, activity log | Trouble with the tax office; nobody can show who did what |
| Names, emails, mobile numbers, payment screenshots, ID numbers of seniors and PWD | Harm to players, duty to report |
| Court hours | An empty venue that looks full |
| Copies and the key that opens them | Everything above at once |
| The way from the code to the live site | Everything above at once |

## Who attacks

| Attacker | Starts with | Tried |
|---|---|---|
| Stranger on the internet | Nothing | Other people's links, own prices, floods, harmful files, false delivery reports |
| Player who does not want to pay | An own booking | Used reference numbers, a race for one hour, invented proofs |
| Somebody at the counter's computer | An open session | Downloads, changes without a fresh code, browser history |
| Clerk, or former clerk | An own account | Owner's addresses, approving without money, old sessions and links |
| Whoever has a stolen part | A copy, a storage key, a cookie, the app's database login | Opening copies, forging copies, changing older nights, cutting the log |
| Supplier of a part or workflow | A place in the build | Known flaws, loose versions, rights of the workflows, text of a commit or a title on its way to the release |

## Where trust changes

1. Internet to server: one table of routes and one guard. Limits per connection rest on the address header that Railway sets.
2. Booking link to booking: a random secret after the `#`, compared on every request.
3. Session to owner's change: a fresh code from the authenticator app.
4. Server to database: the login `booking_app` cannot update or delete invoices, their files or the log.
5. Mail service to server: signature and time of each report.
6. Server to second storage: encrypted before it leaves, with a key that is not on the server.
7. GitHub to live site: a script that moves a branch only when every check is green.

## STRIDE

| | Main danger | Protection | Rest |
|---|---|---|---|
| Spoofing | Guessed or stolen sign-in | Lock, limits, second step for the owner, one session per person | L14, L15 (L1, L2 repaired) |
| Tampering | Changed invoices, log or release | Rights of the login, chained log, release script | M3, L8, I1 |
| Repudiation | "I did not approve that" | Every decision in the log, reasons for reused numbers | I3, I4, I5 |
| Information disclosure | Links, contact details, ID numbers | Guard, links after `#`, fresh code, no personal data in logs | M2-rest, L9-rest, L11, I2, I7 |
| Denial of service | All courts taken, picture queue full | Limits per person and connection | M1-rest, L6, L12, L13, I6 |
| Elevation of privilege | A clerk acts as the owner | One right for each address, tested one by one | None found |
