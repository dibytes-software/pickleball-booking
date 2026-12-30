# Your court booking app: what you will get

**Revision 17.** You approved revision 16 on 30 December 2026. Since then only the look has changed, to your own design system "Baize". You saw the new drawings and started the build on 31 December 2026 without asking for a change.

What stands here is what gets built. Ana, Ben, Carla and all prices are invented examples.

## In short

- A player books court hours from a phone, without an account. The hours are held for 15 minutes while the player pays by GCash, Maya or bank and sends a screenshot.
- Ben, your clerk, sees waiting payments oldest first. A warning shows when a reference number or a picture was used before. He approves or rejects, and the log keeps his name and the time.
- After approval the player gets one email with the QR code for the door and the BIR invoice.
- The database itself refuses to give one court hour to two people, walk-ins included.
- You start with paper invoices. The app switches to emailed ones when your BIR permit arrives.
- It runs on Railway with PostgreSQL and sends email through Resend, for about ₱2,900 a month. You look after it yourself.

**It worked if, 90 days after opening:**

| Goal | Number |
|---|---|
| No court hour sold twice | 0 |
| Payments checked within 10 minutes, during opening hours | 9 of 10 or better |
| Paid bookings without an invoice number at month end | 0 |
| Bookings made online by players | more than half |

**What changed last**

- Rev 17 (2026-12-31): you replaced the look "Floodlights" by your own design system "Baize" and asked for new drawings (A-31). What you will notice: a chosen hour is cream instead of lime. Your photo is a smaller print, next to your name card. "Urgent", a warning and "reject" are words with a heavier border, because Baize has no red and no icons. While a payment is checked the player sees an envelope, and after approval a letter with the QR code. The drawings now also show the price of an hour before the player chooses, and no longer offer hours that have begun, both as agreed before. Steps, rules, prices and emails are unchanged. You saw the new drawings and started the build on 31 December 2026 without asking for a change.

## What you told me

**You said** (from the brief)
- A new booking holds the slot for about 15 minutes while the player pays by GCash, Maya or bank and uploads proof. Unpaid holds expire on their own.
- The player gets an acknowledgment email on submission, then a confirmation with a QR code once the clerk approves.
- The clerk sees pending payments oldest first, with warnings for reused reference numbers or screenshots, and a log of who approved what.
- The database itself blocks double bookings, including walk-ins the clerk enters.
- The emailed receipt must meet BIR invoicing rules.
- Built in Rust, with Vite, shadcn and Tailwind.

**You decided**
- It is for one venue that you run, with 5–8 courts. It is not open yet.
- You look after the app yourself. Running it may cost ₱1,500–5,000 a month.
- The emailed document is itself the BIR invoice, so the app must be registered with the BIR.
- You open in 1–2 months. You start with paper invoices and switch to emailed ones when the permit arrives.
- Bookings are whole hours, on the hour. Players can take several in a row.
- Prices depend on the time of day and the type of day. You set the amounts.
- No refund and no move when a player cannot come. If you close the court, the player picks a new time or their money back.
- Proof that arrives after 15 minutes still counts if the court is free.
- A legal discount (senior, PWD, national athlete) takes 20% off the whole court.
- VAT invoices only. The prices you type include VAT.
- Two roles, clerk and owner. The owner signs in with a second step. Nobody can edit the log.
- Tax records stay 10 years, screenshots 6 months, unpaid holds 30 days.
- If the server dies, you lose at most 5 minutes of work and are back within 4 hours.
- Release one is court bookings only. No rental, open play or memberships.
- Every paid booking gets an invoice, dated the day you approve the payment. An invoice is never edited.
- Email is the only message channel. Without internet, staff use paper.
- A proof is marked urgent after 10 minutes, or when play starts within the hour.
- The look: your own design system "Baize". Your venue's name card and photo lie on dark green felt, with large, simple hour pieces under them. The counter is one page with the queue, the open payment and tonight's courts.
- It runs on Railway with a PostgreSQL database, and sends email through Resend. You already have a web address and a Cloudflare account.
- You keep Railway, knowing its 2026 record, with three safeguards: an hourly copy of your data outside Railway, a morning list of bookings for staff, and few secrets kept there. A rare outage of all Railway can last longer than 4 hours.
- Your accountant answers the eight tax questions before the first emailed invoice. Building does not wait.
- Success after 90 days: no court sold twice, nine out of ten payments checked within 10 minutes in opening hours, every sale invoiced by month end, and more than half of bookings made online.
- Players book up to 30 days ahead, until the hour starts, at most 4 hours per booking.
- One live site and one test copy. Nothing goes live without your OK. Planned for 5 years.
- The player rules and counter rules in A-5, A-8, A-10 to A-12, A-14 to A-17 and A-22 to A-24 are right as written.
- The small rules in A-93 to A-119 and the 16 rules from the law are right as written.

**Follows from that**
- This is one pickleball venue in the Philippines that rents courts by the hour.
- Players book from a phone without making an account. Money goes straight into your own GCash, Maya or bank account; the app never holds money.
- Clerks and an owner sign in. The QR code is shown at the door.
- Also not in the first release: lessons, tournaments, a shop, and automatic payment checking.
- A paper invoice booklet is still needed as the backup: before the permit arrives, and whenever the system is down.

## A day with the app

**Who wants what**

- US-1: As a player, I want to book and pay for a court from my phone so it is mine when I arrive.
- US-2: As a player, I want to know where my payment stands so I do not have to message the venue.
- US-3: As a clerk, I want to check payments oldest first, with warnings, so nobody waits too long and nobody cheats.
- US-4: As a clerk, I want to enter a walk-in without clashing with an online booking.
- US-5: As a clerk, I want to scan a QR code at the door so I know the player has paid.
- US-6: As the owner, I want to see who approved what so mistakes can be traced and fixed.
- US-7: As the owner, I want to set courts, hours, prices, payment accounts and staff myself.
- US-8: As the owner, I want every paid booking to get a proper BIR invoice by email so I am safe in a tax check.
- US-9: As the owner, I want to hear when something breaks and get my records back.
- US-10: As a senior or PWD player, I want my legal discount applied when I book so I pay the right amount.

### SC-1: Ana books tonight's court
Start: Ana is on her phone. She has GCash and no account.
1. She opens the page → it shows tonight, with the next free hour and a free court already chosen. She can change the day, hour or court, or add the next hour.
2. She taps "Book Court 2" → she sees the total and the no-refund rule, and gives her name, email and mobile.
3. She submits → the slot is hers for 15 minutes. She sees a countdown, the exact amount, and your GCash, Maya and bank details with Copy buttons and a QR code to save.
4. She pays, types the reference number and uploads the screenshot → the clock stops. She sees "We're checking your payment" and gets the acknowledgment email.
5. Ben approves → she gets one email with her QR code and the BIR invoice. Until the BIR permit arrives, it carries a payment receipt and the paper invoice waits at the counter.

Saved: booking, payment, who approved it and when. Told: Ana, twice.
Goes wrong: someone takes the slot in the same second → nothing is booked, she sees other free times. She taps twice → still one booking. The upload fails → she tries again while the clock runs.

### SC-2: The hold runs out
1. Ana holds a slot and does nothing → after 15 minutes it is free for everyone and her page says so.
2. Or she paid at minute 14 but uploads at minute 17 → the app still takes her proof. If the slot is free, it is hers again and goes to Ben. If not, Ben sees "Paid, slot gone" and refunds or moves her.

### SC-3: Ben clears the queue
1. Ben signs in → waiting payments, oldest first, with how long each has waited and how soon play starts. Urgent ones are marked.
2. He opens the first → the screenshot sits beside the amount due and the reference number.
3. He sees the money in the venue's GCash and approves → the email goes out.
4. The next one warns "This reference number was used on 3 Dec" → he cannot approve it without writing why.
5. He rejects it and picks a reason → the slot is free and the player gets the reason by email.
6. A player calls: no email came → Ben finds the booking, corrects the address and sends it again.
7. Two clerks open the same payment → the first decision counts. The other sees "Already approved by Ben, 5:12 PM".

### SC-4: Walk-ins
1. Two people arrive at 3 PM. Ben picks Court 1, 3–4 PM, cash → confirmed at once, and no online player can take that hour.
2. Someone online took Court 1 a second earlier → the database refuses Ben's entry and he sees the free courts.

### SC-5: At the door
1. Ana shows her QR code, Ben scans it → "Court 2, 7–8 PM, Ana, paid".
2. Wrong day, already used, or not approved → a clear message says which.
3. The camera fails → Ben finds her by name or booking code.
4. The booking has a legal discount → the screen tells Ben to check the card first. No card → she pays the difference.

### SC-6: Fixing a mistake
1. Ben approved the wrong payment → Carla reverses it with a reason. The log keeps both actions.
2. The invoice is never deleted. A credit memo lowers or cancels it, and a new invoice gets its own number.
3. A refund is recorded with amount, date and reference number.
4. Ben entered a walk-in by mistake → Carla reverses it the same way. Once Ben rejects it, the hours are free again.

### SC-7: Carla's first day
1. She signs in to an empty system → a short setup asks for venue and tax details, a copy of the BIR certificate, courts, hours, prices, payment accounts and staff.
2. Until that is done, the public page says booking is not open yet.

### SC-8: Closing the day and the month
1. At closing, Ben sees totals for cash, GCash, Maya and bank, and compares them with the drawer and the wallets.
2. The app lists any sale that still needs a paper invoice number. Ben fills them in before he leaves.
3. At month end, Carla sees her four success numbers and downloads the invoice list for the bookkeeper.
4. She also downloads the separate list of discount sales, with names and ID numbers, as the tax rules ask.

### SC-9: Something breaks
1. Emails stop → bookings still work, emails wait and retry, and someone is told.
2. A bad update → we go back to the previous version.
3. The database is lost → it is restored from a spare copy within 4 hours, with at most the last 5 minutes missing.
4. Every night a copy of everything except the payment screenshots goes to a computer in the Philippines. If a night is missed, someone is told.
5. All of Railway is down → staff work from the list emailed that morning and the player's own confirmation email.
6. The counter loses internet → staff use the paper invoice booklet and enter the sale later. The app then issues an invoice that cites the paper number. Clashes are still refused.

### SC-10: A clerk joins, forgets a password, leaves
1. Carla types a name and email → the new clerk gets a link, sets a password and can use the desk the same day.
2. The clerk forgets the password → a new link by email. The old password stops working.
3. The clerk leaves. Carla switches off the account → it stops working at once on every device. The old approvals keep the name.

### SC-11: Someone pokes around
1. A stranger edits a link to see another booking or screenshot → "Not found".
2. Someone uploads a huge file or a program disguised as a photo → refused.
3. Someone tries to hold every court without paying → stopped after a few holds.

### SC-12: Closing the service
1. Carla downloads everything. Tax records are kept for the legal period. Other personal data is deleted.

### SC-13: A senior books
Start: Ramon, 67, books a ₱400 court for four players.
1. He ticks "Senior citizen" and types the name and ID number → the total drops before he pays.
2. At the door Ben checks the senior citizen card; no other ID counts. No card → Ramon pays the difference before playing.

| ₱400 court | Price before VAT | VAT | Player pays |
|---|---|---|---|
| No discount | ₱357.14 | ₱42.86 | **₱400.00** |
| Senior or PWD: 20% off, no VAT | ₱357.14 − ₱71.43 = ₱285.71 | none | **₱285.71** |
| National athlete or coach: 20% off, VAT stays | ₱357.14 − ₱71.43 = ₱285.71 | ₱34.29 | **₱320.00** |

Saved: name, ID number, full price, discount and invoice number, in a separate list.

### SC-14: Getting the BIR approvals
Start: your business is registered. The app works on the test copy.
1. Carla prints the samples and the activity log, and files them → she gets a certificate number and types it into the app.
2. She applies for the permit on the BIR site → about 20 working days later she types in the permit number.
3. The app starts emailing invoices. Each one shows both numbers.

Goes wrong: the BIR returns the papers → she has 30 days to fix them, and the 20 days start again. Opening day comes first → Ben writes paper invoices and types their numbers in; those stay valid.
Later: a major change to the app → file again before using it.

### SC-15: Rain closes the courts
1. Ben blocks Courts 1 to 4 from 6 PM, reason "rain" → the app lists every booking it hits and warns him before saving.
2. He confirms → each player gets an email: pick a new time or get your money back.
3. Ana answers that she wants Saturday → Ben moves her booking. She gets a new QR code; the old one stops working.
4. Leo wants his money → Ben sends it by GCash and types the reference number. The invoice is cancelled with a credit memo.

Goes wrong: a player never answers → the booking stays on a "to settle" list until someone closes it.

### Who does what, from hold to door

```mermaid
flowchart TB
  subgraph Player
    P1[Pick a slot]
    P2[Pay in GCash, Maya or bank] --> P3[Upload proof]
    P4[Show QR at the door]
  end
  subgraph System
    S1[Hold for 15 minutes]
    S2[Free the slot]
    S3[Stop the clock, send email 1]
    S4[Send email 2 with QR and BIR invoice]
  end
  subgraph Clerk
    C1[WAIT: check the money arrived]
    C2[Scan QR]
  end
  P1 --> S1 --> P2
  S1 -- "FAILS: 15 minutes pass" --> S2
  P3 --> S3 --> C1
  C1 -- approve --> S4 --> P4 --> C2
  C1 -- "FAILS: reject with a reason" --> S2
```

## The pictures

![The pages players see, step by step](wireframes/slot-picker-a-felt.png)

![The counter page: "One desk"](wireframes/payment-queue-a-desk.png)

Both use your design system "Baize" (A-31). These are sketches: the app is built new and looks like them.

| In the picture | Idea learned from |
|---|---|
| Photo on top, times under it | Playtomic, list of courts |
| Waiting items next to the open one | Mercury, approvals; Expensify, inbox |
| One amount, a comment, two buttons | BILL, approve a request |

All eight examples I looked at are in `wireframes/refs`.

## Money, worked out

The examples use a made-up venue: ₱300 an hour on weekdays before 4 PM, ₱400 from 4 PM, ₱450 on weekends. Your own prices go in on the first day.

| Case | What happens |
|---|---|
| Two prices in one booking | Wed 3 Mar, 3 to 5 PM: ₱300.00 + ₱400.00 → total **₱700.00**, of which ₱625.00 before VAT and ₱75.00 VAT. |
| No discount | Wed 3 Mar, 7 to 8 PM → ₱357.14 before VAT, ₱42.86 VAT, pays **₱400.00**. |
| Senior citizen or PWD | Same hour → ₱357.14 minus ₱71.43, no VAT, pays **₱285.71**. |
| National athlete, coach or Medal of Valor | Same hour → ₱357.14 minus ₱71.43 = ₱285.71, plus ₱34.29 VAT, pays **₱320.00**. |
| Round once, on the total | Wed 7 to 10 PM, three hours of ₱400.00 → ₱1,071.43 before VAT and ₱128.57 VAT, pays **₱1,200.00**. Rounding hour by hour would give ₱1,071.42 and ₱128.58, which is wrong. |
| Three hours for a senior | Same three hours → ₱1,071.43 minus ₱214.29, no VAT, pays **₱857.14**. |
| Two prices for an athlete | Wed 3 to 5 PM → ₱625.00 minus ₱125.00 = ₱500.00, plus ₱60.00 VAT, pays **₱560.00**. |
| Weekend | Sat 6 Mar, 7 to 8 PM → **₱450.00** (₱401.79 + ₱48.21). Fri 5 Mar, 7 to 8 PM → **₱400.00**. |
| Marked holiday | Thu 25 Mar 2027, 7 to 8 PM. Marked by the owner → **₱450.00**. Not marked → **₱400.00**. |
| Price change | Ana holds an hour at ₱400.00, then the owner sets ₱500.00 → Ana still pays **₱400.00**; the next hold costs **₱500.00**. |
| No card at the door | A senior paid ₱285.71 → pays **₱114.29** more; credit memo ₱285.71; new invoice ₱400.00 (₱357.14 + ₱42.86). An athlete paid ₱320.00 → pays **₱80.00** more; credit memo ₱320.00; new invoice ₱400.00. |
| Part of a booking is lost | Wed 7 to 9 PM, paid ₱800.00, the second hour is lost → refund **₱400.00**, credit memo ₱357.15 + ₱42.85 VAT. The same for a senior who paid ₱571.43: the kept hour costs ₱285.71 → refund **₱285.72**, no VAT. |
| Closing totals | 3 March: cash ₱400.00, ₱400.00, ₱700.00; GCash ₱400.00, ₱285.71; Maya ₱320.00; one GCash refund of ₱400.00 → cash **₱1,500.00**; GCash **₱685.71** in and **₱400.00** out; Maya **₱320.00**; bank **₱0.00**; in all **₱2,505.71** in, **₱400.00** out, **₱2,105.71** net. |

**What every invoice shows**

| Item | Detail |
|---|---|
| Seller | Registered name, trade name, "VAT Reg TIN" with branch code, registered address |
| Document | The word "Invoice", number, date |
| Buyer | Player's name; for a company also address and TIN |
| Lines | Court, date and hours; quantity, price per hour, amount |
| Amounts | Sales with VAT, sales free of VAT, zero-rated sales, VAT, discount, total |
| Discount | Kind of card, ID number, the 20%, and the VAT exemption where it applies |
| Payment | Method, date and reference number of the payment received |
| Approvals | Certificate number with its date and number range; permit number |
| Copies | "REPRINT" on any copy that staff print or send again |
| Credit memo | Number and date of the invoice it corrects, and the reason |
| Payment receipt | "THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX", and no invoice number |

## Rules from the law or from similar venues

You did not ask for these sixteen. I added them because a rule or common practice asks for them. You said yes to each one on 30 December 2026.

| No. | Rule | Why |
|---|---|---|
| 1 | **Legal discount.** A senior citizen, PWD, national athlete or coach, or Medal of Valor awardee ticks the discount and types the ID number. 20% comes off the whole court before paying. One discount per booking. (FR-13) | Discount laws for sports facilities (R-25 to R-30) |
| 2 | **Company invoice.** A player can type a company name, address and TIN. A booking has a company name or a legal discount, not both. (FR-14) | A company needs these to claim the VAT (R-11) |
| 3 | **Card check at the door.** Staff look at the card. No card: the player pays the difference, the first invoice is cancelled and a full-price one is made. (FR-26) | The invoice must match what was paid (R-16, R-29, R-30) |
| 4 | **Invoice numbers without gaps.** No number is skipped or used twice. (FR-35) | BIR form for registered systems (R-18) |
| 5 | **An issued invoice is never changed.** A mistake means a credit memo and, if needed, a new invoice. A second copy says REPRINT. (FR-36) | BIR (R-12, R-16) |
| 6 | **Before the permit.** The email carries a payment receipt that says it is not valid for claiming input tax. Staff write the paper invoice and type its number, now or later. (FR-37) | BIR (R-14, R-21) |
| 7 | **The switch.** You type the certificate and permit numbers. From then on every approval makes an emailed invoice. Older sales keep their paper one. (FR-38) | BIR (R-7, R-12) |
| 8 | **Sales on paper during an outage.** Staff enter them later. The app makes an invoice that names the paper number. (FR-39) | BIR (R-17) |
| 9 | **Two lists to download.** All sales, and separately the discount sales with names and ID numbers. (FR-41) | BIR (R-29, R-43) |
| 10 | **Papers for the BIR.** The app prints samples, the log and the sales list. A process chart and a system description come with it. (FR-42) | BIR (R-7, R-18) |
| 11 | **Details on your public page.** Business name, address, phone, email, prices, BIR certificate, how to complain, privacy notice. (FR-47) | Internet sales law and BIR (R-31, R-32) |
| 12 | **Passwords.** At least 12 characters, a new one every 30 days, locked for 15 minutes after 5 wrong tries. (FR-54) | BIR form (R-18) |
| 13 | **A player's data on request.** You can show, correct and delete it on one page. What the tax rules need stays. (FR-60) | Data Privacy Act (R-34) |
| 14 | **Copy in the Philippines.** Every night on a computer you choose. The monthly tax archive stays 10 years. (NFR-10) | BIR (R-38, R-42) |
| 15 | **Forgotten everywhere.** A deleted person is gone from every copy within 30 days. (NFR-11) | Data Privacy Act (R-34, R-35) |
| 16 | **Your written duties.** Privacy notice, reporting a serious leak within 72 hours, a new BIR filing before a major change. They carry your name. (NFR-23) | R-36, R-39, R-40 |

The R numbers point to the sources in `domain-brief.md`. This is not legal or tax advice. Your accountant answers eight questions before the first emailed invoice.

## What you will not get

This is left out of release one on purpose. The right column is what people do instead.

| Not included | What people do instead |
|---|---|
| Paddle and ball rental | Sold at the counter outside the app |
| Open play, lessons, tournaments, memberships, a shop | Staff block the courts for an event |
| Player accounts | Private link, or staff look the booking up |
| Deposits and part payments | Full amount only |
| Half-hour starts | Whole hours |
| Players moving or cancelling by themselves | Staff do it when the venue closed the court |
| Automatic payment checking with GCash, Maya or a bank | A clerk checks the wallet |
| SMS, Viber, Messenger | Email, and the phone for urgent cases |
| Working without internet | Paper, entered later |
| Accounting books | The bookkeeper uses the sales list |
| Several venues, or selling the app to others | One installation for one venue |
| Import from an older system | There is none |
| Prices per court | One price list for all courts |

## Going live, running it, leaving

**Before it opens**

- You walk through the days above on a test copy with fake payments and say yes or no.
- The code is in a private GitHub repository in your name. Each change is tested there. You start every live release by hand, and the version before can be put back within 15 minutes.
- You practise getting the data back once before opening, then every 6 months.

| When | What only you can give |
|---|---|
| Before the test copy goes online | The web address, accounts at Railway, Resend, Cloudflare and GitHub in the owner's name |
| Before opening | Courts, opening hours, prices, payment accounts with their QR pictures, venue photos, names and emails of staff |
| Before opening | BIR registration details, a copy of the certificate of registration, paper invoice booklets with authority to print |
| Before the first emailed invoice | The accountant's answers, certificate number, permit number, number range |
| Before opening | A computer in the Philippines that is on at night, and two safe places for the key that opens the copies |

**While it runs, a separate service tells you when something is wrong**

| What happened | You hear it |
|---|---|
| The live site does not answer | within 10 minutes |
| The hourly copy outside Railway is older than 90 minutes | within 10 minutes after that |
| The nightly copy has not reached the computer in the Philippines | by 9 AM |
| An email has waited more than 30 minutes | within 10 minutes after that |
| The nightly check finds a changed log entry, a copy that differs, or a paid booking without its email | by 9 AM |

**If something breaks**

- The server dies: at most 5 minutes of work are lost, and the app is back within 4 hours.
- All of Railway is down: up to 1 hour of work can be missing, and it can take longer than 4 hours. Staff work from the list emailed that morning.
- No internet at the counter: paper, entered later.

**If you want to stop or move**

- You download everything. The code, the web address and every account are already in your name.
- Tax records stay for the legal time, other personal data is deleted.
- A new host means filing with the BIR again, about 20 working days.

## Safety and privacy

| Concern | Proposed protection | How we check it |
|---|---|---|
| Can a stranger see another player's booking or screenshot? | Every request is checked on the server; links cannot be guessed. | Try to open, change and download another booking without the right link; nothing comes back. |
| What if someone steals the owner's password? | A second sign-in step for the owner. | Try to change payment details without it; refused. |
| What if a clerk leaves? | Switching off the account ends every open session. | The old session no longer works. |
| What if someone uploads something harmful? | Only photos, with a size limit, never run or shown to the public. | Upload a disguised program and a huge file; both refused. |
| What if the hosting company itself is broken into? | Few secrets are kept there and each can be replaced within the hour. The database cannot be reached from the internet. | Replace every secret on the test copy; it keeps working and the old ones are refused. |
| What if records are lost? | Spare copies, tested by restoring them. | Restore into a test copy and compare. |

These are plans. They count as real only when the build has run each check. One known gap is your choice: clerks sign in without a second step.

## The technology

Rust with axum and sqlx, PostgreSQL 18, and React with Vite, shadcn and Tailwind, on Railway in Singapore. You chose Railway after a comparison of four ways. The research recommended the same app on DigitalOcean: 63 of 85 points against 55, for about ₱800 more a month.

**What you accept with it, and when to think again**

| Downside | What protects you | Think again when |
|---|---|---|
| Railway promises no uptime. In 2026 it had an 8-hour outage. | An outside service watches it, staff have the morning list | it is down more than 4 hours in total within 3 months |
| An outage can hide Railway's own backups. | A copy outside Railway every hour, one in the Philippines every night | a copy is older than 2 hours twice in a month |
| Someone broke into Railway in 2026. | Few secrets are kept there, each can be replaced within the hour | another break-in reaches customer data |
| axum and sqlx change in ways that need work. | Fixed versions, tests, a yearly check | an update takes more than 2 working days, or there is no release for 12 months |
| Building is slow. | The build keeps its earlier results | a small change takes more than 15 minutes to reach the test copy |
| Resend refuses emails above its limit. | A paid plan without a daily limit; the app keeps trying for 3 days | an email waits longer than 30 minutes |

## Your data in plain words

| Question | Answer |
|---|---|
| How much use? | 200 people at once, 20 new holds a minute, at most 136 court hours a day |
| How much data? | About 2.5 GB after the first year at 50 online bookings a day, most of it screenshots. It then grows about 0.6 GB a year, because screenshots are deleted. |
| How fast? | 95 of 100 answers within 300 ms, 99 of 100 within 1 second |
| Which rules can never break? | One owner per court hour. One decision per payment. One invoice per sale, numbers without gaps. The log only grows. |
| What can be apologized for? | An email that arrives a minute late. A list on the desk that is 5 seconds old. |
| What if the database is lost? | At most 5 minutes of work missing, back within 4 hours. If all of Railway is down: up to 1 hour missing, and it can take longer. |
| Where else is the data? | Hourly copy at Cloudflare R2, nightly copy on a computer in the Philippines, monthly tax archive in both. All encrypted, none with payment screenshots. |
| When is a person forgotten? | Contact details and screenshots 6 months after play. On request within 30 days from every copy. Invoice data stays 10 years. |

## Words the app uses

The same word is used on every page and in every email.

| Say | Meaning | Avoid |
|---|---|---|
| Hold | Hours kept for a player for 15 minutes while they pay | reservation, lock |
| Proof | The payment screenshot plus the reference number | receipt, slip |
| Payment to check | A proof that waits for a clerk | ticket, request |
| Approve, Reject | The clerk's decision on a proof | verify, decline |
| Booking | One court, one day and one or more hours that belong to someone | appointment |
| Booking code | Six letters and digits that name a booking, such as KT7-42Q | ID, token |
| Walk-in | A booking that staff enter at the counter | manual booking |
| Block | Hours nobody can book, such as repairs or rain | maintenance booking |
| Check-in | Scanning the QR code at the door | validation |
| To settle | Money the venue has while the player has no court for it | pending, suspense |
| Invoice | The BIR document that proves the sale | official receipt, OR |
| Payment receipt | Says the money arrived; it is not a tax invoice | invoice |
| Credit memo | The document that lowers or cancels an invoice | void, delete |
| Certificate, Permit | The two BIR approvals needed before emailed invoices | license |
| Clerk, Owner | The two kinds of staff | admin, user |

## Every decision

| ID | Decision | Your answer |
|---|---|---|
| A-1 | This is for one venue that you run, with several courts. | yes, rev 3 |
| A-2 | First release: online court booking, payment review, walk-ins, door check-in and invoices. No rental, open play, memberships, lessons or tournaments. | yes, rev 9 |
| A-3 | Ninety days after opening, success means: no court sold twice; nine out of ten payments checked within 10 minutes in opening hours; no paid booking without a valid invoice at month end; more than half of bookings made by players online. The app shows you these four numbers. | yes, rev 13 |
| A-4 | You want to open in 1–2 months, so around February 2027. | yes, rev 4 |
| A-66 | Running the app may cost ₱1,500–5,000 a month. | yes, rev 6 |
| A-5 | Players book as guests with name, email and mobile number. No account, no password. | yes, rev 7 |
| A-6 | Two kinds of staff: clerk and owner. Only the owner changes prices, courts, staff and tax details, and reverses an approval. | yes, rev 8 |
| A-7 | Every staff member has their own login. The owner adds people and switches them off. | yes, rev 8 |
| A-74 | Every approval, rejection, refund, price change and staff change is logged with name and time. Nobody can change or delete a log entry, not even the owner. | yes, rev 8 |
| A-91 | A new staff member gets an email link and sets their own password. A forgotten password is reset the same way; the owner also needs the second step or a saved backup code. Staff are signed out after 12 hours, or after 1 hour without use. | yes, rev 13 |
| A-8 | Players return to a booking through a private link, not a login. | yes, rev 7 |
| A-106 | Five wrong passwords lock an account for 15 minutes. Passwords have at least 12 characters. A reset link works for 1 hour, an invitation for 3 days. Changing payment accounts, staff or tax details asks you for the second step again. Clerks have no second step; the security standard I follow suggests one for everybody, you chose it for the owner only (A-47). | yes, rev 16 |
| A-107 | Clerks see the history of one booking. Only the owner sees the whole log, downloads files and opens the discount list. | yes, rev 16 |
| A-9 | A new booking holds the slot about 15 minutes; unpaid holds expire on their own. | your brief |
| A-10 | The 15 minutes start when the player submits name and email, before paying. | yes, rev 7 |
| A-11 | Uploading proof stops the clock. The slot stays blocked until a clerk decides. | yes, rev 7 |
| A-12 | "Submission" means submitting the proof. That is when the acknowledgment email goes out. | yes, rev 7 |
| A-13 | Paid too late: the player can still upload. If the slot is free it is theirs again; if not, the clerk sees "Paid, slot gone" and refunds or moves them. | yes, rev 5 |
| A-14 | The player pays the full, exact amount. No deposits or part payments. | yes, rev 7 |
| A-15 | Reused reference numbers and screenshots are warnings. The clerk can still approve, but must write why. | yes, rev 7 |
| A-16 | The clerk can reject with a reason. That frees the slot and emails the player. | yes, rev 7 |
| A-17 | Walk-ins are confirmed on the spot, paid by cash or e-wallet, with no proof upload. | yes, rev 7 |
| A-18 | Bookings are whole hours starting on the hour, one or more in a row. You fill in the courts and opening hours yourself. | yes, rev 4 |
| A-19 | Prices depend on the time of day and on weekday or weekend. You set the amounts. A booking adds up hour by hour: 3–5 PM at ₱300 and ₱400 costs ₱700. | yes, rev 4 |
| A-85 | Players can book up to 30 days ahead, and until the hour starts. One booking is at most 4 hours in a row. | yes, rev 13 |
| A-86 | When you change a price, bookings already made keep the old one. | yes, rev 13 |
| A-67 | On a public holiday the weekend price applies, but only if you mark that date. | yes, rev 9 |
| A-20 | A paid booking is not refunded or moved when the player cannot come. If you close the court, the player picks a new time or their money back. The player sees this rule before paying. | yes, rev 5 |
| A-70 | Only staff move or refund a booking. A refund is sent by hand from your wallet, then recorded with its reference number. | yes, rev 8 |
| A-71 | A player who does not show up keeps the booking until it ends. Staff may mark "did not come". No other penalty. | yes, rev 13 |
| A-21 | A proof is marked urgent when it has waited more than 10 minutes, or when play starts within the hour. Nothing is approved automatically. | yes, rev 9 |
| A-88 | When a payment has waited 30 minutes, you get an email, in case nobody is at the counter. | yes, rev 13 |
| A-89 | Staff find a booking by name, mobile, booking code or reference number. | yes, rev 13 |
| A-22 | One person can have at most 2 unpaid holds at a time. | yes, rev 7 |
| A-23 | Staff can also block a court for repairs or a private event, using the same calendar. | yes, rev 7 |
| A-24 | The QR code is for check-in at the door and counts once. | yes, rev 7 |
| A-93 | One booking is one court on one day. Two courts, or hours past midnight, are two bookings. | yes, rev 16 |
| A-94 | Every court costs the same. The weekend is Saturday and Sunday. | yes, rev 16 |
| A-95 | Online, an hour can be booked until it starts. At the counter, staff can still sell the hour that is already running, at the full price. | yes, rev 16 |
| A-96 | "One person" in A-22 means the same email or the same mobile number. On top of that, one internet connection can have 6 unpaid holds, and make 10 new holds in 10 minutes. You can change these numbers. | yes, rev 16 |
| A-97 | If proof arrives after play has started, it counts as "Paid, slot gone", even when the court is empty. | yes, rev 16 |
| A-98 | The clerk confirms the amount that arrived. Too little: it cannot be approved, and the money goes on the "To settle" list. Too much: it is approved, and the extra goes on that list. The clerk may correct a mistyped reference number; the log keeps both. Reasons for a rejection: money did not arrive, wrong amount, number not found, used before, or other with a note. | yes, rev 16 |
| A-99 | If only part of a booking is lost, only the lost hours are refunded or moved. A moved booking keeps its price and its number of hours, even if the new hour costs more or less. | yes, rev 16 |
| A-100 | When you reverse an approval, the payment goes back to the queue, the court stays taken, the QR code stops working, a credit memo cancels the invoice, and the player is told. A walk-in entered by mistake is corrected the same way. Clerks can take back a wrong rejection themselves. | yes, rev 16 |
| A-102 | A walk-in needs a name. Email is optional. Without it, the player scans a code on the counter screen to get the booking and the invoice, or staff print it. | yes, rev 16 |
| A-116 | The 30-minute alert and the "checked within 10 minutes" number count opening hours only. | yes, rev 16 |
| A-118 | The QR code works on the day of play, until the booking ends. Staff can undo a mistaken check-in or "did not come", and can shorten or remove a block. | yes, rev 16 |
| A-119 | A court with coming bookings cannot be switched off. Shorter opening hours do not touch bookings already made. | yes, rev 16 |
| A-25 | The emailed receipt must meet BIR invoicing rules. | your brief |
| A-26 | The emailed document is the BIR invoice. The app is registered as your own invoicing system. | yes, rev 3 |
| A-27 | You register for VAT from the start, because 5–8 courts should earn about ₱5.8M to ₱9.3M a year (₱400 an hour, 8 paid hours a day). The app makes VAT invoices only, and the prices you type include VAT. | yes, rev 7 |
| A-28 | When a senior, PWD, national athlete or coach, or Medal of Valor awardee books, 20% comes off the whole court. The exact amounts are in SC-13. | yes, rev 5, again in rev 16 |
| A-55 | Your public page shows your business name, address, phone, email, prices and a copy of your BIR Certificate of Registration. | yes, rev 9 |
| A-56 | An invoice is never edited or deleted. Less money means a credit memo; more money means a new invoice. If the app is down, staff use the paper booklet. | yes, rev 9 |
| A-57 | The invoice date is the day you approve the payment, unless your accountant says otherwise before you go live. | yes, rev 9 |
| A-58 | How the BIR will class this app is question 6 for your accountant: part of an accounting system (certificate in 3 working days) or sales software (a longer accreditation). The app is built the same way for both. | your accountant decides |
| A-59 | The card holder is the person who books. They type the ID number while booking, play, and show the card at the door. One discount per booking, even with two seniors. No card: they pay the difference before playing. | yes, rev 9, again in rev 16 |
| A-120 | At the door staff accept only the senior citizen card from a senior, not another government ID. | yes, rev 16 |
| A-60 | Every paid booking gets an invoice, whatever the amount. | yes, rev 9 |
| A-90 | A player can ask for the invoice in a company's name and types its name, address and TIN. Otherwise it carries the player's name. | yes, rev 13 |
| A-61 | Paddle and ball rental are not included. One Cebu venue charges ₱100 and ₱50 an hour. | yes, rev 9 |
| A-62 | Order of events: the app works on the test copy → certificate (3 working days) → permit (about 20 working days) → first emailed invoice. If the permit is late, staff write paper invoices and type the number into the app. | yes, rev 4 |
| A-63 | The app prints what the BIR asks for: sample invoices and credit memos, the activity log, and the sales list as a data file. The process chart and system description come with it. | yes, rev 13 |
| A-64 | The BIR checklist also sets sign-in rules: a new password every 30 days, one active screen per person, and a lock after failed tries. | yes, rev 8, again in rev 16 |
| A-65 | The app makes invoices and sales lists only. Your bookkeeper keeps the accounting books elsewhere. | yes, rev 9 |
| A-68 | Until the permit arrives, the email carries the QR code and a payment receipt that says it is not a tax invoice. Ben writes the paper invoice and types its number in, now or later. At closing the app lists the ones still missing. | yes, rev 9 |
| A-73 | At your size, emailed invoices become required on 1 May 2027. Paper alone is legal only until 30 April 2027, so the permit must arrive before then. | yes, rev 13 |
| A-101 | No card at the door: the discounted invoice is cancelled and a new one is made at the full price. On ₱400 a senior pays ₱114.29 more, a national athlete ₱80.00 more. A Medal of Valor awardee gets the same math as an athlete. A walk-in gets the discount once staff have seen the card. | yes, rev 16 |
| A-103 | A wrong name on an invoice: you cancel it with a credit memo and make a new one. A booking can have a company invoice or a legal discount, not both. | yes, rev 16 |
| A-117 | VAT and discounts are worked out once on the whole booking and rounded to the centavo, half a centavo up. Never hour by hour. | yes, rev 16 |
| A-29 | Players use phones. Clerks use a laptop or tablet at the counter. | yes, rev 9 |
| A-30 | English, pesos, Manila time. | yes, rev 9 |
| A-31 | The look is your own design system "Baize": green and navy card, gilt and writing paper on dark felt. The first page shows your venue's name card and photo, with large, simple hour pieces under them. The counter keeps "One desk": queue, open payment and tonight's courts on one page. "Urgent", warnings and "reject" are said in words with a heavier border; there is no red and there are no icons. This replaces "Floodlights". | yes, rev 17 |
| A-32 | It needs internet. With no connection, staff write on paper and enter it later. | yes, rev 9 |
| A-33 | It works with a keyboard and a screen reader. | yes, rev 9 |
| A-75 | Players pay on the same phone. So the pay page leads with Copy buttons for the number and the amount, and a QR code to save, not one to scan. | yes, rev 10 |
| A-76 | You give one or two good photos of your venue before opening. Until then a free photo of courts stands in. | yes, rev 13 |
| A-110 | It works on iPhones with iOS 16.4 or later, on Chrome and Edge 111 or later, and on Firefox 128 or later. Pages follow WCAG 2.2 AA, the usual accessibility standard. | yes, rev 16 |
| A-111 | The counter page refreshes itself at least every 5 seconds, and the player's page within 10. When the connection drops, the counter page keeps its last list and shows its time. | yes, rev 16 |
| A-34 | We keep name, email, mobile, reference number and screenshot. For a legal discount we also keep the ID number, because the tax rules ask for it. No photos of IDs. | yes, rev 8 |
| A-35 | Invoices, payments and the log stay 10 years, as the BIR form says. Screenshots are deleted after 6 months, but a fingerprint of each one stays so reuse is still caught. Unpaid holds are deleted after 30 days. | yes, rev 8 |
| A-36 | Nothing to bring over from an older system, because you have not opened. | yes, rev 13 |
| A-37 | The owner can download bookings, payments and invoices as a spreadsheet file. | yes, rev 9 |
| A-104 | Email, mobile number, screenshot and private link are deleted 6 months after the day of play, or after a rejection. Tax data stays 10 years: name, discount ID number, amounts and reference number. In the log, emails and mobile numbers are shortened. | yes, rev 16 |
| A-105 | When a player asks to be forgotten, their data leaves the app at once and every copy within 30 days. Only what the tax rules require stays. Nightly copies are kept for 14 nights, a monthly tax archive for 10 years. Payment screenshots are left out of every copy outside Railway. | yes, rev 16 |
| A-38 | Email is the only message channel. No SMS, Viber or Messenger. | yes, rev 9 |
| A-87 | Staff can correct a mistyped name, email or mobile and send the email again. The booking shows when an email did not arrive. | yes, rev 13 |
| A-39 | The clerk checks the wallet or bank by hand. The app does not talk to GCash, Maya or the bank. | yes, rev 7 |
| A-40 | Built in Rust, with Vite, shadcn and Tailwind. | your brief |
| A-41 | The app runs on Railway, the database is PostgreSQL, and email goes out through Resend. | yes, rev 11 |
| A-81 | We use the Singapore location and the paid plan of both services: about ₱2,900 a month with VAT. The free Resend plan stops at 100 emails a day, which is about 50 bookings, and does not send the rest later. | yes, rev 13 |
| A-112 | The morning list goes to all active staff one hour before opening: court, hours, name and booking code, no phone numbers. When players answer an email, it reaches your venue's own address. | yes, rev 16 |
| A-42 | You accept it by walking through the scenarios below on a test copy with fake payments. | yes, rev 13 |
| A-43 | It must stay fast with 200 people looking at the calendar at once and 20 new holds in one minute. Eight courts open 17 hours a day is at most 136 court hours to sell. | yes, rev 13 |
| A-108 | "Fast" means: at the busiest moment 95 of 100 answers arrive within 0.3 seconds and 99 of 100 within 1 second. On slow mobile data the main part of the page shows within 2.5 seconds. | yes, rev 16 |
| A-44 | You already have a web address, a Cloudflare account and a Railway or Neon account. I do not have the address itself yet. | yes, rev 11 |
| A-45 | One live site and one test copy. Nothing goes live without your OK, and a bad update can be undone. | yes, rev 13 |
| A-77 | The live system may run outside the country, but a full copy of the tax records and backups stays in the Philippines. The app makes that copy every night, on a computer you choose. | yes, rev 13 |
| A-78 | Moving to another hosting company, or changing a core part of the app, means filing with the BIR again. So we choose once and change those parts rarely. | yes, rev 13 |
| A-79 | I plan for 5 years of use, with a yearly check that every part still gets security updates. | yes, rev 13 |
| A-80 | Only free parts that never force you to publish your own code. | yes, rev 13 |
| A-84 | When I compare ways to build it, these count three times: records never lost or doubled, quick recovery, little upkeep. Twice: security record, opening on time, monthly cost. Once: speed, and how easy it is to leave. | yes, rev 12 |
| A-92 | The app is built in Rust with axum and sqlx, with a React front end, and runs on Railway. You saw the comparison of four ways, where the same app on DigitalOcean scored higher (63 of 85 points against 55) and costs about ₱800 more a month, and chose to stay on Railway with the safeguards of A-83. | yes, rev 14 |
| A-114 | The code is kept in a private GitHub repository in your name and is tested there. You start every live release by hand, and the version before can be put back within 15 minutes. A critical security flaw is fixed within 7 days, a high one within 30. | yes, rev 16 |
| A-46 | Payment screenshots are private. Only signed-in staff can open them. | yes, rev 8 |
| A-47 | Staff sign in with a password; the owner also uses a second step. | yes, rev 8 |
| A-48 | The app can spot a reused screenshot, not a well-edited fake. The clerk must check that the money arrived. | yes, rev 7 |
| A-49 | The Data Privacy Act applies: a notice, only needed data, correction and deletion on request, and reporting a serious leak within 72 hours. | yes, rev 8 |
| A-50 | Your accountant or bookkeeper answers the eight tax questions before the first emailed invoice. Building does not wait. They are on one page: `accountant-questions.pdf`. | yes, rev 12 |
| A-51 | If the server dies, at most the last 5 minutes of work are lost, and the app is back within 4 hours. | yes, rev 8 |
| A-83 | You keep Railway, knowing two bad events in 2026: a platform-wide outage of about 8 hours in May, and an attack in October that could read the secret settings of up to 100,000 workspaces (1.85%). Safeguards: a copy of your data outside Railway every hour, a list of today's bookings emailed to staff each morning, and very few secrets kept there. A rare outage of all of Railway can last longer than 4 hours. | yes, rev 12 |
| A-52 | A separate service watches the site, the emails and the spare copies, and alerts you when one fails. | yes, rev 9 |
| A-109 | The aim is 99.5% of every 30 days, which allows about 3½ hours of trouble. We measure it; Railway promises nothing. If all of Railway is down, up to 1 hour of work can be missing. | yes, rev 16 |
| A-113 | Error logs are kept for 30 days and hold no names, emails or reference numbers. | yes, rev 16 |
| A-115 | You practise getting the data back once before opening, and then every 6 months. | yes, rev 16 |
| A-53 | You look after the app after launch: updates, spare copies and repairs. | yes, rev 6 |
| A-82 | You have already run a Linux server, PostgreSQL and a Rust program for a real project, but not Docker. | yes, rev 11 |
| A-72 | The code, the web address and every account are in your name. | yes, rev 13 |
| A-54 | You can leave at any time with all your data. Tax records are kept for the legal period, other personal data is deleted. | yes, rev 13 |

## What your yes means

- You approve this revision exactly as it is written here. If something changes later, I show you that part again.
- `requirements.pdf` says the same in technical detail. The build is tested against it.
- You see a running app sooner than you find every gap on paper. What you notice then comes in as a new feature or a repair. The goal today is that nothing we can already know is missing.
