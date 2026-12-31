# What is new

For the owner, in plain words, the newest version on top. Read it before you press "Put live". A version that needs new papers first says **File with the BIR first**; then go to [docs/BIR-FILING.md](docs/BIR-FILING.md#before-a-major-change) and wait with it.

## v1.0.2, not live yet

**File with the BIR first:** nothing beyond the first filing below. Nothing that you, your staff or the players see has changed. A new version is now built in about 5 minutes instead of 22, so a repair reaches the test copy sooner. There is no v1.0.1 on the test copy: one of its checks was red.

## v1.0.0, the first version, not live yet

**File with the BIR first:** yes, this is the first filing.

**What it can do**

- Players book on their phone without an account, see the price and the "no refund, no move" rule first, and have 15 minutes to pay by GCash, Maya or bank and to send a screenshot.
- Staff check each payment against the venue's own account, approve or reject, enter walk-ins, scan QR codes at the door, close courts, move bookings and record refunds.
- After approval the player gets one email with the QR code and the invoice. Until the BIR permit is there it carries a payment receipt, and staff type in the number of the paper invoice.
- Discounts for seniors, persons with disability, national athletes and coaches, and Medal of Valor awardees.
- The owner sets courts, hours, prices, accounts and staff, sees the totals of each day and four success numbers, and downloads lists for the bookkeeper, or everything as one file.
- Encrypted copies leave the host every hour and every night, and a tax archive every month. One copy of each night goes to a computer in the Philippines.

**What it does not do**

- It does not move money. Refunds are sent by hand and then written down.
- It does not take cards, and it does not see by itself whether a payment arrived.

**Known limits**

- Somebody with invented names and pictures can take most of a day's hours from one internet connection, until a clerk rejects them. Decide on a limit before you open ([#124](https://github.com/dibytes-software/pickleball-booking/issues/124)).
- When a wrong email address is corrected, the private link that went to the wrong address still opens the booking ([#37](https://github.com/dibytes-software/pickleball-booking/issues/37)).
- A senior who got a goodwill refund and then comes without the card: the app refuses to work out the difference until you decide how much that is ([#38](https://github.com/dibytes-software/pickleball-booking/issues/38)).
- A name in Chinese, Japanese or Korean letters is missing on the PDF of an invoice or receipt. On the pages it is right ([#13](https://github.com/dibytes-software/pickleball-booking/issues/13)).
- In the lists for the bookkeeper, a name that begins with = has an apostrophe in front, so that the spreadsheet does not run it ([#152](https://github.com/dibytes-software/pickleball-booking/issues/152)).
- "Looks like a screenshot sent before" is a hint. Now and then it points at two pictures that only look alike. A reference number that was used before is always exact.
- Staff who have not accepted their invitation yet get no alerts.
- The sales list prints one month at a time, and the log prints only the 50 entries on the screen. Page numbers on paper need Chrome or Edge 131 or newer. On an iPhone with a system older than iOS 18.2, choose "Landscape" by hand.
- "Download everything" gets larger every year. After five years it is about 6.5 GB and needs a line of 70 Mbit/s.
- It was tried in a browser in the sizes of a phone, a tablet and a counter screen. Not yet tried: real phones, a real screen reader and the printer at your counter.

The deliberate shortcuts in the program, and when each one starts to matter, are in [DEBT.md](DEBT.md).

**What the owner still has to do before opening**

- Everything in [docs/RUNBOOK.md, "First installation"](docs/RUNBOOK.md#2-first-installation), first on the test copy.
- The list ["Waits for the owner"](docs/RUNBOOK.md#10-waits-for-the-owner): restore, undo, replacing secrets and the alarms have been tried with stand-ins only, not yet on the real test copy.
- The accountant's answers and the BIR papers.
