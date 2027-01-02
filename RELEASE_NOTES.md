# What is new

For the owner, in plain words, the newest version on top. Read it before you press "Put live". A version that needs new papers first says **File with the BIR first**; then go to [docs/BIR-FILING.md](docs/BIR-FILING.md#before-a-major-change) and wait with it.

## v1.3.2, not live yet

**File with the BIR first:** nothing beyond the filings named below.

Everything that was left for later in the first versions is done now. Most of it you will never see. This you may notice:

- **Nobody can fill a whole day with invented proofs,** not even with many phones. At most three quarters of the court hours of a day can wait for payment or for your clerk. What your clerk has checked does not count. On a day when nobody checks payments, players are sent to the desk for the last quarter.
- **Late proof of somebody who has 8 hours waiting already, or for a day that is full,** is taken, but without the court. The money stands on "To settle" as "Paid, slot gone".
- **Screenshots no longer wait for each other.** Four are checked at once. Very large files have a line of their own.
- **The limits stay after a restart,** and so do locks after wrong sign-ins with an email that nobody has.
- **Payments open faster at the desk.** Each screenshot is compared with the earlier ones when it arrives, and not each time you open it.
- **There is room for 61 venues** instead of 10. It was tried out with 30. 9 can be added between two deploys.
- **Names in other alphabets stand on invoices:** Chinese, Japanese, Korean, Arabic, Thai and many more, and emoji. A few rare letters still have no shape. The app then writes a warning into its log.
- **The email with a new invoice says what was sent back,** so that the amounts add up.
- **The desk says everything about a reused proof in one sentence,** with all earlier bookings in it. Under "Paper numbers" you can show all missing numbers, not only the first 50.
- **"Download everything" holds no private links and no passwords any more.** If you ever load it somewhere else, each member of staff sets a new password there. With a storage of its own for downloads, large files no longer break off after 15 minutes: [RUNBOOK](docs/RUNBOOK.md), part 2, C.

## v1.3.0, not live yet

**File with the BIR first:** nothing beyond the filings named below.

The pages of the test copy no longer say "Test copy. Nothing you do here is real." They look the same as those of the live site now, so check the address before you type something real.

**Emails look like the rest of the app.** Each one is a letter: the venue's name on dark felt, cream paper in a gold frame, one green button. A confirmed booking brings a pass with the time, the court, the QR code and the booking code. The words are the same as before.

**Emails of the test copy go to the address that was typed in.** Before, they all went to one test mailbox.

## v1.2.0, not live yet

**File with the BIR first:** nothing beyond the filings named below.

Venues are now set up on pages. There is no command for it any more.

- **The start page** of your address leads to the setup for as long as your own courts are not open for booking. It no longer says "Booking is not open yet".
- **The new page Venues** adds a venue: a name for its address, and the name and email of its owner. It opens within seconds, without a restart. You get a link for the owner, or open it yourself and set up the venue for them: courts, hours, prices, payment accounts and staff.
- **The page shows how far each one is:** waits for its owner, being set up, open for booking. A lost link can be replaced there.
- **Your very first account** is made on a page too. It asks for a setup code that stands in the settings at Railway.
- **Your authenticator app** is asked for as soon as you look after another venue, also while your own is not open.
- **There is room for 10 venues,** yours included.

## v1.1.0, not live yet

**File with the BIR first:** nothing beyond the first filing below, as long as there is one venue. Before a second venue sends its first emailed invoice, that venue files its own papers, and questions 14 and 15 in [the list for the accountant](docs/accountant-questions-2.md) need an answer.

One installation can now serve many venues.

- **Your venue stays as it is:** same address, same bookings, same people, same numbers.
- **Each further venue has its own** web address, courts, hours, prices, staff, bookings, payment accounts, BIR details, invoice numbers, log, emails and copies. No venue can see or change anything of another. Each one's data lies in a database of its own.
- **You add a venue with one command** (since v1.2.0 on a page). The steps are in the [runbook, part 11](docs/RUNBOOK.md#11-more-than-one-venue), together with restoring one venue alone and saying goodbye to one.
- **From the second venue on,** only the addresses you have entered answer. Any other one says "There is no venue at this address."
- **Emails have a limit, also with one venue:** at most 300 of one kind within 24 hours. When 5 emails about invented payments did not arrive, "We are checking your payment" stops for a day, and a rejection goes only to an address that has worked. Invoices go on. This keeps one venue, or a stranger, from getting the emails of all venues stopped.
- **What it does not do:** venues do not sign up or pay you by themselves, and no page shows numbers over all venues.

## v1.0.6, not live yet

**File with the BIR first:** nothing beyond the first filing below. An email address that your staff only take away, without a new one, now stops its link and QR code too, and no email that still waits goes there.

## v1.0.5, not live yet

**File with the BIR first:** nothing beyond the first filing below.

You left six open questions to the builder ("Decide it for me"). These are the answers, together with v1.0.3 and v1.0.4. Each one can be changed: they are A-121 to A-126 in the [client review](forge/requirements-261230-1357/client-review.md).

- **A senior comes without the card after getting goodwill back:** the player pays the discount back and keeps the goodwill. On a ₱400 court with ₱50 goodwill that is ₱114.29 at the door, and the new invoice is over ₱350.
- **A limit for unchecked bookings:** at most 8 court hours of one person, and 24 of one internet connection, can wait for payment or for your clerk at a time. After that the page asks them to wait, or to ask at the desk.
- **A corrected email address** gives the booking a new private link and a new QR code at once. The old ones stop working.
- **The list "Discount sales"** asks for the code from your authenticator app, because it holds ID numbers.
- **A name that begins with =** keeps its apostrophe in the lists for the bookkeeper, so that the spreadsheet does not run it.
- **The nightly copy and the monthly tax archive** may be up to 60 seconds late, because the app looks once a minute.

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

- A name in Chinese, Japanese or Korean letters is missing on the PDF of an invoice or receipt. On the pages it is right ([#13](https://github.com/Jss-on/pickleball-booking/issues/13)).
- After a corrected email address the booking code (like KT7-42Q) stays the same, and whoever reads the mail at the wrong address knows it. When you see at the door that an address was corrected, ask for the name.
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
