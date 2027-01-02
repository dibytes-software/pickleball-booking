# Court booking for pickleball venues

**Status:** approved by the owner in review revision 16, on 30 December 2026. Revision 17 of 31 December 2026 changes only the look (NFR-14). The owner chose it. The owner saw the new drawings and started the build on 31 December 2026 without asking for a change. Revision 18 holds six answers to questions from the build. The owner left them to Forge on 31 December 2026 ("Decide it for me") and can change each one. Revision 19 of 2 January 2027 makes room for several venues, because the owner asked for it ("make this multitenant"). How that works was decided for the owner (A-127 to A-131), who can change each point. In revision 20 of the same day the owner asked for pages instead of commands (A-129, A-132), and two details of that were decided for them (A-133, A-134). Revision 23 of the same day repairs the shortcuts of the first versions, because the owner asked for it ("fix all issues"). What that changes for players and venues was decided for the owner (A-135 to A-140).

This document says what the app does, how well it does it and how each point is checked. The plain-language version, with every decision and who made it, is `client-review.md`. Names (Ana, Ben, Carla) and all prices are invented examples.

## Overview and goals

One venue in the Philippines with 5 to 8 pickleball courts opens around February 2027. Players book court hours from their phone without an account, pay straight to the venue's GCash, Maya or bank account, and send a screenshot as proof. A clerk checks that the money arrived and approves. The player then gets one email with a QR code and the BIR invoice. The app never holds money.

Since revision 19 one installation can serve more venues. Each has its own web address and its own database, so everything below is said of one venue and holds for each.

**Problems it solves**

- Two people must never get the same court hour, not even when a walk-in and an online player ask in the same second.
- Fake or reused payment screenshots must be caught before the player is let in.
- Every sale needs a correct BIR invoice, and the records must last 10 years.

**How we know it worked**, 90 days after opening. The app shows these four numbers itself.

| Goal | Number |
|---|---|
| No court hour sold twice | 0 |
| Payments checked within 10 minutes, during opening hours | 9 of 10 or better |
| Paid bookings without an invoice number at month end | 0 |
| Bookings made online by players | more than half |

**What it runs on:** Rust (axum, sqlx), PostgreSQL 18, React with Vite, shadcn and Tailwind, on Railway in Singapore, email through Resend. About ₱2,900 a month.

![The pages players see, in the owner's design system Baize](wireframes/slot-picker-a-felt.png)

![The counter page, in the owner's design system Baize](wireframes/payment-queue-a-desk.png)

## People and what each may do

| Who | What they want | How they use it |
|---|---|---|
| Player (Ana) | Know at once whether the court is hers, pay in a few minutes | Phone, no account, private link |
| Player with a legal discount (Ramon) | Pay the right amount | Same, plus an ID number and the card at the door |
| Clerk (Ben) | Clear the queue fast, not be blamed for someone else's click | Laptop or tablet at the counter, own login |
| Owner (Carla) | No double bookings, no fake payments, correct invoices, low cost | Any device, own login with a second step |
| Person who looks after the app | Hear about trouble early, get records back | The owner does this too |
| Accountant or bookkeeper | A complete sales list | Reads downloaded files, no login |
| BIR | Valid invoices, unchanged records | Reads printed papers and files, no login |

The server checks these rights on every request. Hiding a button is not a protection.

| Action | Player with the link | Clerk | Owner |
|---|---|---|---|
| See free hours and prices | yes | yes | yes |
| Hold hours, send proof | yes | uses walk-in instead | uses walk-in instead |
| See one booking | own booking only | every booking | every booking |
| Open a payment screenshot | no | yes | yes |
| Approve, reject, take back a rejection | no | yes | yes |
| Walk-ins, blocks, check-in, "did not come" | no | yes | yes |
| Move a booking, record a refund | no | yes | yes |
| Correct contact details, send an email again | no | yes | yes |
| Closing totals, list of missing invoice numbers | no | yes | yes |
| History of one booking | no | yes | yes |
| Reverse an approval, cancel or replace an invoice | no | no | yes |
| Courts, opening hours, prices, payment accounts, venue and tax details | no | no | yes |
| Staff accounts | no | no | yes |
| Whole activity log, downloads, discount list | no | no | yes |
| Delete a person's data on request | no | no | yes |

## Glossary

The same word is used on every screen, in every email and in this document.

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

## User stories

| ID | Story | Scenarios |
|---|---|---|
| US-1 | **Book and pay from the phone** As a player, I want to book and pay for a court from my phone so it is mine when I arrive. | SC-1, SC-2 |
| US-2 | **Know where the payment stands** As a player, I want to know where my payment stands so I do not have to message the venue. | SC-1 |
| US-3 | **Check payments in order** As a clerk, I want to check payments oldest first, with warnings, so nobody waits too long and nobody cheats. | SC-3 |
| US-4 | **Walk-ins without a clash** As a clerk, I want to enter a walk-in without clashing with an online booking. | SC-4 |
| US-5 | **Scan at the door** As a clerk, I want to scan a QR code at the door so I know the player has paid. | SC-5 |
| US-6 | **See who did what, and fix it** As the owner, I want to see who approved what so mistakes can be traced and fixed. | SC-3, SC-6, SC-10, SC-15 |
| US-7 | **Set up the venue** As the owner, I want to set courts, hours, prices, payment accounts and staff myself. | SC-7 |
| US-8 | **A proper invoice every time** As the owner, I want every paid booking to get a proper BIR invoice by email so I am safe in a tax check. | SC-8, SC-14 |
| US-9 | **Hear about trouble, get records back** As the owner, I want to hear when something breaks and get my records back. | SC-9, SC-11, SC-12 |
| US-10 | **The right price with a legal discount** As a senior or PWD player, I want my legal discount applied when I book so I pay the right amount. | SC-13 |
| US-11 | **Look after several venues at once** As the person who looks after the app, I want to add a venue on a page, and be sure that no venue sees another one. | SC-16 |

## Day-in-the-life scenarios

These are the agreed scenarios, word for word from the client review. Each one becomes a test that walks through the real screens.

### SC-1: Ana books tonight's court

*Stories US-1, US-2. Decisions A-5, A-10, A-11, A-12.*

Start: Ana is on her phone. She has GCash and no account.
1. She opens the page → it shows tonight, with the next free hour and a free court already chosen. She can change the day, hour or court, or add the next hour.
2. She taps "Book Court 2" → she sees the total and the no-refund rule, and gives her name, email and mobile.
3. She submits → the slot is hers for 15 minutes. She sees a countdown, the exact amount, and your GCash, Maya and bank details with Copy buttons and a QR code to save.
4. She pays, types the reference number and uploads the screenshot → the clock stops. She sees "We're checking your payment" and gets the acknowledgment email.
5. Ben approves → she gets one email with her QR code and the BIR invoice. Until the BIR permit arrives, it carries a payment receipt and the paper invoice waits at the counter.

Saved: booking, payment, who approved it and when. Told: Ana, twice.
Goes wrong: someone takes the slot in the same second → nothing is booked, she sees other free times. She taps twice → still one booking. The upload fails → she tries again while the clock runs.

### SC-2: The hold runs out

*Stories US-1. Decisions A-9, A-13.*

1. Ana holds a slot and does nothing → after 15 minutes it is free for everyone and her page says so.
2. Or she paid at minute 14 but uploads at minute 17 → the app still takes her proof. If the slot is free, it is hers again and goes to Ben. If not, Ben sees "Paid, slot gone" and refunds or moves her.

### SC-3: Ben clears the queue

*Stories US-3, US-6. Decisions A-14, A-15, A-16, A-21, A-48.*

1. Ben signs in → waiting payments, oldest first, with how long each has waited and how soon play starts. Urgent ones are marked.
2. He opens the first → the screenshot sits beside the amount due and the reference number.
3. He sees the money in the venue's GCash and approves → the email goes out.
4. The next one warns "This reference number was used on 3 Dec" → he cannot approve it without writing why.
5. He rejects it and picks a reason → the slot is free and the player gets the reason by email.
6. A player calls: no email came → Ben finds the booking, corrects the address and sends it again.
7. Two clerks open the same payment → the first decision counts. The other sees "Already approved by Ben, 5:12 PM".

### SC-4: Walk-ins

*Stories US-4. Decisions A-17, A-23.*

1. Two people arrive at 3 PM. Ben picks Court 1, 3–4 PM, cash → confirmed at once, and no online player can take that hour.
2. Someone online took Court 1 a second earlier → the database refuses Ben's entry and he sees the free courts.

### SC-5: At the door

*Stories US-5. Decisions A-24.*

1. Ana shows her QR code, Ben scans it → "Court 2, 7–8 PM, Ana, paid".
2. Wrong day, already used, or not approved → a clear message says which.
3. The camera fails → Ben finds her by name or booking code.
4. The booking has a legal discount → the screen tells Ben to check the card first. No card → she pays the difference.

### SC-6: Fixing a mistake

*Stories US-6. Decisions A-6, A-20.*

1. Ben approved the wrong payment → Carla reverses it with a reason. The log keeps both actions.
2. The invoice is never deleted. A credit memo lowers or cancels it, and a new invoice gets its own number.
3. A refund is recorded with amount, date and reference number.
4. Ben entered a walk-in by mistake → Carla reverses it the same way. Once Ben rejects it, the hours are free again.

### SC-7: Carla's first day

*Stories US-7. Decisions A-18, A-19, A-27, A-36.*

1. She signs in to an empty system → a short setup asks for venue and tax details, a copy of the BIR certificate, courts, hours, prices, payment accounts and staff.
2. Until that is done nobody can book, and the public page leads to the setup.

### SC-8: Closing the day and the month

*Stories US-8. Decisions A-37, A-50.*

1. At closing, Ben sees totals for cash, GCash, Maya and bank, and compares them with the drawer and the wallets.
2. The app lists any sale that still needs a paper invoice number. Ben fills them in before he leaves.
3. At month end, Carla sees her four success numbers and downloads the invoice list for the bookkeeper.
4. She also downloads the separate list of discount sales, with names and ID numbers, as the tax rules ask.

### SC-9: Something breaks

*Stories US-9. Decisions A-32, A-45, A-51, A-52, A-77, A-83.*

1. Emails stop → bookings still work, emails wait and retry, and someone is told.
2. A bad update → we go back to the previous version.
3. The database is lost → it is restored from a spare copy within 4 hours, with at most the last 5 minutes missing.
4. Every night a copy of everything except the payment screenshots goes to a computer in the Philippines. If a night is missed, someone is told.
5. All of Railway is down → staff work from the list emailed that morning and the player's own confirmation email.
6. The counter loses internet → staff use the paper invoice booklet and enter the sale later. The app then issues an invoice that cites the paper number. Clashes are still refused.

### SC-10: A clerk joins, forgets a password, leaves

*Stories US-6. Decisions A-7, A-91.*

1. Carla types a name and email → the new clerk gets a link, sets a password and can use the desk the same day.
2. The clerk forgets the password → a new link by email. The old password stops working.
3. The clerk leaves. Carla switches off the account → it stops working at once on every device. The old approvals keep the name.

### SC-11: Someone pokes around

*Stories US-9. Decisions A-8, A-22, A-46.*

1. A stranger edits a link to see another booking or screenshot → "Not found".
2. Someone uploads a huge file or a program disguised as a photo → refused.
3. Someone tries to hold every court without paying → stopped after a few holds.

### SC-12: Closing the service

*Stories US-9. Decisions A-54.*

1. Carla downloads everything. Tax records are kept for the legal period. Other personal data is deleted.

### SC-13: A senior books

*Stories US-10. Decisions A-28, A-59, A-120.*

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

*Stories US-8. Decisions A-26, A-58, A-62, A-63.*

Start: your business is registered. The app works on the test copy.
1. Carla prints the samples and the activity log, and files them → she gets a certificate number and types it into the app.
2. She applies for the permit on the BIR site → about 20 working days later she types in the permit number.
3. The app starts emailing invoices. Each one shows both numbers.

Goes wrong: the BIR returns the papers → she has 30 days to fix them, and the 20 days start again. Opening day comes first → Ben writes paper invoices and types their numbers in; those stay valid.
Later: a major change to the app → file again before using it.

### SC-15: Rain closes the courts

*Stories US-6. Decisions A-20, A-23, A-70.*

1. Ben blocks Courts 1 to 4 from 6 PM, reason "rain" → the app lists every booking it hits and warns him before saving.
2. He confirms → each player gets an email: pick a new time or get your money back.
3. Ana answers that she wants Saturday → Ben moves her booking. She gets a new QR code; the old one stops working.
4. Leo wants his money → Ben sends it by GCash and types the reference number. The invoice is cancelled with a credit memo.

Goes wrong: a player never answers → the booking stays on a "to settle" list until someone closes it.

### SC-16: A second venue joins

*Stories US-11. Decisions A-127, A-128, A-129, A-130, A-131, A-132, A-133, A-134.*

1. Dana opens a venue in another town and wants the same app. Carla's nephew Jun, who looks after the app, opens its own address. His courts are not open for booking there, so the page says "Set up a venue". He signs in, types a name for the new address and Dana's name and email → the page shows a link for Dana, once.
2. Within seconds the new address says that this venue is being set up. Carla's venue goes on as before, and nothing was restarted.
3. Dana opens the link, sets a password, connects an authenticator app and sets up courts, hours, prices, accounts and staff → players book at Dana's address.
4. Ana books Court 2 at 7 PM at Dana's venue while Leo has Court 2 at 7 PM at Carla's → both are right. Each gets an email in the name of the venue. Each venue's first invoice has its own number 1, from its own BIR certificate.
5. Ben works for Carla and opens Dana's address → he is a stranger there and sees only what every player sees.

Goes wrong: the copies of one venue fail → the alarm for the copies comes, and the log names the venue.
Later: Dana leaves → Dana downloads everything, and Jun takes the address and the database away. Nobody else notices.
The first day: nobody can invite Jun. He opens the page for the first account and types the setup code from the settings at Railway. A stranger without it gets nowhere.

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

## Functional requirements

Each card says what the app does, how it is checked, how important it is, where the need came from and which decisions and scenarios it answers. Must means the app cannot open without it. Should means it is planned for release one, but opening day does not depend on it. All times are Manila time from the server's clock, never the phone's.

### Booking online

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-1 | **Free hours at a glance** The public page shows each opening hour of one day with its price and the number of free courts. It opens on today with the next free hour and a free court already chosen. If today is full, it says so and offers the next day with a free hour. *Check:* given 5 courts with 3 taken at 7 PM, when Ana opens the page, then 7 PM shows "2 free"; with all 5 taken it shows "Full" and cannot be chosen. | Must | default-confirmed | functional, ux | A-18, A-31, A-75, SC-1, US-1 |
| FR-2 | **Day, hours and court** A player picks a day from today up to 30 days ahead, then 1 to 4 whole hours in a row on one court. "Any" picks a free court. An hour can be booked online until it starts. *Check:* GV-18, GV-19, GV-20, GV-21. | Must | default-confirmed | functional, logic | A-18, A-85, A-93, SC-1, US-1 |
| FR-3 | **Total and refund rule come first** The total adds up the price of each hour. The total and the "no refund, no move" rule stand on the page where the player types the details, the rule right above the button that holds the hours. *Check:* given hours of ₱300 and ₱400, when Ana picks 3 to 5 PM, then she sees ₱700.00 at the top and the rule right above the button (GV-1). | Must | stated | functional, logic | A-19, A-20, A-117, SC-1, US-1 |
| FR-4 | **Booking without an account** The player gives a name, an email and a mobile number, and no password. A wrong format is pointed out next to the field. A short notice says why the details are needed and how long they are kept. *Check:* given "ana@" as the email, when she submits, then nothing is held and the email field says what to fix. | Must | default-confirmed | functional, ux | A-5, A-49, SC-1, US-1 |
| FR-5 | **Hold for 15 minutes** Submitting the details holds the hours for 15 minutes, and the page shows the time left. Pressing the button twice makes one hold. *Check:* given a double tap, when both requests arrive, then there is one hold and one countdown (GV-13). | Must | stated | functional, logic | A-9, A-10, SC-1, US-1 |
| FR-6 | **The database refuses double bookings** A court hour can belong to one hold, payment to check, booking, walk-in or block at a time. The database itself refuses a second claim, whichever screen or program it comes from. The slower person sees other free times. *Check:* 64 requests for the same court hour at the same moment, 100 rounds, exactly one success each time (GV-26 to GV-30). | Must | stated | functional, logic, hardening | A-17, A-23, SC-1, SC-4, US-1, US-4 |
| FR-7 | **A hold runs out by itself** After 15 minutes without proof the hours are free for everyone at once, and the player's page says so. *Check:* GV-13. | Must | stated | functional, logic | A-9, SC-2, US-1 |
| FR-8 | **Limit on unpaid holds** The same email or the same mobile number can have 2 unpaid holds at a time. One internet connection can have 6. Unpaid and unchecked together, one person can have 8 court hours, one internet connection 24, and everybody together three quarters of the court hours of a day. A late proof counts like a new hold: with a connection that is full it is refused, and with a person or a day that is full the money goes on the "To settle" list. *Check:* GV-22; given 8 hours of Ana wait for a clerk, then one more hour is refused, and the page says to wait or to ask at the desk. | Must | stated | functional, logic, hardening | A-22, A-96, A-121, A-135, A-136, SC-11, US-9 |
| FR-9 | **Pay page** The page shows the exact amount and, for GCash, Maya or bank, the account name and number. Amount and number each have a Copy button. A payment QR code can be saved as a picture, because nobody can scan a code on their own screen. *Check:* given Ana picks GCash, when she presses Copy next to the amount, then `400.00` is on her clipboard. | Must | stated | functional, ux | A-14, A-39, A-75, SC-1, US-1 |
| FR-10 | **Sending proof stops the clock** The player sends the payment method, the reference number and a screenshot. When it has arrived, the countdown ends and the hours stay taken until a clerk decides. If sending fails, she can try again while the clock runs. *Check:* given the connection drops during the upload, when she presses "Send proof" again, then exactly one proof is stored (GV-14). | Must | stated | functional, logic | A-11, SC-1, US-1 |
| FR-11 | **Late proof still counts** After the 15 minutes the page still takes proof. If the hours are free and play has not started, they are hers again. If not, she is told so and the payment goes on the "To settle" list. *Check:* GV-15, GV-16, GV-17. | Must | default-confirmed | functional, logic | A-13, A-97, SC-2, US-2 |
| FR-12 | **Private booking page** A link that cannot be guessed opens one booking and shows where it stands. After approval it shows the court, the QR code, the booking code and the invoice or payment receipt. *Check:* given Ana's page is open, when Ben approves, then within 10 seconds it says "Court 2 is yours" without a reload. | Must | default-confirmed | functional, ux | A-8, A-24, A-111, SC-1, SC-2, US-2 |
| FR-13 | **Legal discount while booking** A senior citizen, PWD, national athlete or coach, or Medal of Valor awardee chooses the discount and types the ID number. The whole court gets 20% off and the total drops before paying. One discount per booking. *Check:* GV-3, GV-4, GV-6, GV-7. | Must | derived-domain | functional, logic | A-28, A-34, A-59, SC-13, US-10 |
| FR-14 | **Invoice in a company's name** A player can type a company name, address and TIN. Otherwise the invoice carries the player's name. A booking has a company name or a legal discount, not both. *Check:* given a company name without a TIN, when Ana submits, then the TIN field says it is needed; with all three, the invoice shows them. | Must | derived-domain | functional | A-90, A-103, SC-1, US-8 |

### Checking payments

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-15 | **Payments to check, oldest first** Each line shows the player, court, start, amount and how long it has waited. A payment is marked urgent when it has waited more than 10 minutes or play starts within 60 minutes. The mark never changes the order. The list refreshes itself at least every 5 seconds. *Check:* GV-23, GV-25. | Must | stated | functional, logic, ux | A-21, A-111, SC-3, US-3 |
| FR-16 | **Everything side by side** An open payment shows the screenshot next to the amount due, the method and the reference number with a Copy button. The clerk can correct a mistyped reference number; the log keeps both. *Check:* given a wrong digit, when Ben corrects it and approves, then the payment holds the right number and the history shows the old one. | Must | default-confirmed | functional, ux | A-31, A-48, A-98, SC-3, US-3 |
| FR-17 | **Warnings for reused proof** The app warns when the reference number or the picture was used for an earlier payment, and names that booking and date. To approve anyway, the clerk writes why. *Check:* GV-34, GV-35. | Must | stated | functional, logic | A-15, SC-3, US-3 |
| FR-18 | **Approve** The clerk confirms the amount that arrived. With the full amount, the booking is confirmed, the player gets the second email, and the log notes who approved and when. Nothing is ever approved automatically. *Check:* GV-31, GV-32, GV-33. | Must | stated | functional, logic | A-12, A-14, A-48, A-98, SC-1, SC-3, US-3 |
| FR-19 | **Reject with a reason** The clerk picks a reason: money did not arrive, wrong amount, reference number not found, used before, or other with a note. The hours are free again and the player gets the reason by email. Money that did arrive goes on the "To settle" list. A wrong rejection can be taken back. *Check:* GV-32, GV-37. | Must | default-confirmed | functional, logic | A-16, A-98, A-100, SC-3, US-3 |
| FR-20 | **The first decision counts** When two clerks decide on the same payment, the first decision stands. The other sees who decided and when. *Check:* GV-36. | Must | default-confirmed | functional, logic | A-15, SC-3, US-3 |
| FR-21 | **Thirty-minute alert** The owner gets one email when a payment has waited 30 minutes while the venue is open. *Check:* GV-24. | Should | default-confirmed | functional, logic | A-88, A-116, SC-3, US-3 |
| FR-22 | **The "To settle" list** Money the venue has without a court for it stands on one list: a late proof with the slot gone, a closed court, a wrong amount, an extra amount. An entry leaves the list only by a new time, a recorded refund, or a written reason. *Check:* given Leo's court was closed and he never answers, when a week passes, then his entry is still on the list (GV-50). | Must | default-confirmed | functional, logic | A-13, A-20, A-98, SC-2, SC-15, US-6 |

### At the counter

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-23 | **Walk-ins** Staff pick a free court and hours, type a name, and choose cash, GCash, Maya or bank. The booking is confirmed at once. The hour that is already running can still be sold. A legal discount is given after staff saw the card. Email is optional: without it the player scans a code on the counter screen to get the booking and the invoice. *Check:* GV-18, GV-27. | Must | stated | functional, logic | A-17, A-95, A-101, A-102, SC-4, US-4 |
| FR-24 | **Blocking courts** Staff block one or more courts for a time with a reason. The app first lists every booking the block hits. After "confirm", those hours go to the block, the players are emailed and the money goes on the "To settle" list. A block can be shortened or removed. When every court is blocked, the public page says "Closed". *Check:* GV-28, GV-30. | Must | stated | functional, logic | A-20, A-23, A-118, SC-4, SC-15, US-4 |
| FR-25 | **Check-in by QR code** Staff scan the code with a camera or type the booking code. It counts once, on the day of play, until the booking ends. A clear message says when it is the wrong day, already used, or not approved. A mistaken check-in can be undone. *Check:* GV-46, GV-47. | Must | stated | functional, logic | A-24, A-118, SC-5, US-5 |
| FR-26 | **Card check for discounts** For a booking with a legal discount, the check-in screen asks staff to look at the card first. For a senior only the senior citizen card counts. Without a card the player pays the difference, the discounted invoice is cancelled by a credit memo, and a full-price invoice is issued. Goodwill that was sent back stays with the player, and the new invoice is that much lower. *Check:* GV-11. | Must | derived-domain | functional, logic | A-59, A-101, A-120, A-122, SC-5, SC-13, US-10 |
| FR-27 | **Finding a booking** Staff find a booking by name, mobile number, booking code or reference number. *Check:* given 5,000 bookings, when Ben types part of "Ana Cruz", her mobile number, her code or her reference number, then her booking is listed within 1 second. | Must | default-confirmed | functional, ux | A-89, SC-5, US-5 |
| FR-28 | **Correcting contact details** Staff correct a mistyped name, email or mobile number and send the last email again. A corrected email address gets a new private link and a new QR code at once, and the old ones stop working, also when the address is only taken away. *Check:* given Ana's email had a typing mistake, when Ben corrects it and presses "Send again", then the email goes to the new address, the history shows the change, and the old link says that it was replaced. | Must | default-confirmed | functional | A-87, A-125, SC-3, US-2 |
| FR-29 | **"Did not come"** After the start, staff can mark that the player did not come, and undo it. The booking and the money stay as they are. *Check:* GV-48. | Should | default-confirmed | functional, logic | A-71, A-118, SC-5, US-5 |
| FR-30 | **The counter page survives a lost connection** The page keeps its last list and shows the time of that list. Buttons that change something are off until the connection is back. *Check:* given the network is cut at 5:12 PM, then the page says "Last updated 5:12 PM" and still shows tonight's courts. | Should | default-confirmed | functional, ux | A-32, A-83, A-111, SC-9, US-9 |

### Fixing mistakes

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-31 | **Reversing an approval** Only the owner can reverse an approval, with a reason. The payment goes back to the queue, the court stays taken, the QR code stops working, a credit memo cancels the invoice, and the player is told. A walk-in entered by mistake is corrected the same way. *Check:* GV-38. | Must | default-confirmed | functional, logic | A-6, A-56, A-100, SC-6, US-6 |
| FR-32 | **Moving a booking** Staff give a booking a new court or time with the same number of hours. The price stays. The player gets a new QR code and the old one stops working. *Check:* GV-49. | Must | default-confirmed | functional, logic | A-20, A-70, A-99, SC-15, US-6 |
| FR-33 | **Recording a refund** Staff send the money by hand from the wallet, then record the amount, date, method and reference number. A refund can never be more than what was paid. If an invoice exists, a credit memo goes with it. *Check:* GV-12, GV-44, GV-50. | Must | default-confirmed | functional, logic | A-20, A-70, A-99, SC-6, SC-15, US-6 |

### Invoices and tax

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-34 | **A BIR invoice for every paid booking** Once the certificate and permit numbers are in, every approval and every walk-in creates a VAT invoice, whatever the amount. It shows every item listed under "What the invoice shows" and goes out by email as a PDF. *Check:* given a ₱400.00 booking, when Ben approves, then the PDF shows each listed item and the amounts of GV-2 (GV-1, GV-5, GV-40). | Must | stated | functional, logic | A-25, A-26, A-27, A-57, A-60, A-117, SC-1, SC-14, US-8 |
| FR-35 | **Invoice numbers without gaps** Invoices and credit memos each have their own number series. No number is skipped or used twice, also when two clerks approve at the same moment. *Check:* GV-39. | Must | derived-domain | functional, logic | A-26, A-63, SC-14, US-8 |
| FR-36 | **An issued invoice is never changed** Less money means a credit memo. More money or a wrong name means a credit memo and a new invoice with its own number. A copy that staff print or send again says REPRINT. *Check:* given an issued invoice, when anyone tries to change or delete it, through the app or with the app's own database login, then the database refuses (GV-45). | Must | derived-domain | functional, logic, hardening | A-56, A-103, SC-6, US-8 |
| FR-37 | **Before the permit: payment receipt and paper invoice** Until both numbers are in, the email carries a payment receipt with the words "THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX". Staff write a paper invoice and type its number, now or later. *Check:* GV-41. | Must | derived-domain | functional, logic | A-4, A-62, A-68, SC-1, SC-14, US-8 |
| FR-38 | **Switching to emailed invoices** The owner types the certificate number, the permit number, their dates and the number range, and confirms. From that moment on, approvals make emailed invoices. Older sales keep their paper invoice. *Check:* GV-42. | Must | derived-domain | functional, logic | A-26, A-62, A-73, SC-14, US-8 |
| FR-39 | **Sales written on paper during an outage** Staff enter the sale later with its paper invoice number. The app makes an invoice that cites the paper number. A clash with another booking is still refused. *Check:* GV-43. | Must | derived-domain | functional, logic | A-32, A-56, SC-9, US-8 |
| FR-40 | **List of missing invoice numbers** The app lists every paid booking that has neither an emailed invoice nor a paper number. *Check:* given 3 approvals before the permit and 2 paper numbers typed, when Ben closes the day, then the list shows exactly 1 booking (GV-41). | Must | default-confirmed | functional, logic | A-3, A-68, SC-8, US-8 |
| FR-41 | **Sales list and discount list** The owner downloads, for any period, the sales list and a separate list of discount sales as spreadsheet files, with the columns the tax rules ask for. The list of discount sales asks for the second step again. *Check:* given one month of sales, when the file is added up, then its total equals all invoices minus all credit memos to the centavo; without a fresh code the list of discount sales is refused. | Must | derived-domain | functional, logic | A-37, A-50, A-63, A-65, A-126, SC-8, US-8 |
| FR-42 | **Papers for the BIR filing** The app prints sample invoices and credit memos marked SAMPLE, the activity log and the sales list. The process chart and the system description are delivered with it. *Check:* given the test copy, when Carla opens "BIR papers", then she can print each item and no sample uses a real number. | Must | derived-domain | functional | A-58, A-62, A-63, SC-14, US-8 |

### Running the venue

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-43 | **First-day setup** A new system is empty. A short setup asks for venue and tax details, a copy of the BIR certificate, courts, opening hours, prices, payment accounts and staff. Until it is complete nobody can book, and the public page leads to the setup. *Check:* given an empty system, when Carla finishes all steps, then booking opens; with one step missing it stays closed and names that step. | Must | default-confirmed | functional, ux | A-18, A-36, A-55, A-132, SC-7, US-7 |
| FR-44 | **Courts and opening hours** The owner adds, renames and switches off courts and sets the opening hours for each day of the week. A court with coming bookings cannot be switched off. Shorter hours do not touch bookings already made. *Check:* given Court 3 has a booking tomorrow, when Carla switches it off, then the app refuses and shows that booking. | Must | default-confirmed | functional | A-1, A-6, A-18, A-119, SC-7, US-7 |
| FR-45 | **Prices** The owner sets a price for each hour of a weekday and of a weekend day, and marks dates that use the weekend price. Every court costs the same. A new price does not touch bookings already made. *Check:* GV-8, GV-9, GV-10. | Must | stated | functional, logic | A-19, A-67, A-86, A-94, SC-7, US-7 |
| FR-46 | **Payment accounts** The owner adds, changes and switches off the GCash, Maya and bank accounts that players see. Each change asks for the second step again. *Check:* given a signed-in owner session without a fresh code, when the GCash number is changed, then the app refuses. | Must | default-confirmed | functional, hardening | A-6, A-39, A-47, A-106, SC-7, SC-11, US-7 |
| FR-47 | **Public details of the business** The public page shows the business name, address, phone, email, prices, the BIR certificate, how to complain, the privacy notice and the venue photo. *Check:* given setup is complete, when a visitor opens the page, then each of these can be reached in at most 2 taps. | Must | derived-domain | functional, ux | A-31, A-55, A-76, SC-7, US-7 |
| FR-48 | **Closing totals** For any day the app shows the money received and refunded for cash, GCash, Maya and bank. *Check:* GV-54. | Must | default-confirmed | functional, logic | A-37, SC-8, US-8 |
| FR-49 | **Four success numbers** The owner sees the four numbers of the goals table for this month and for the last 90 days. *Check:* GV-53. | Should | stated | functional, logic | A-3, A-116, SC-8, US-6 |
| FR-50 | **Downloads for the bookkeeper** The owner downloads bookings, payments and invoices for any period as spreadsheet files. *Check:* given a player named `=1+1`, when the file is opened in a spreadsheet, then the cell shows that text with an apostrophe in front, and no formula runs. | Should | default-confirmed | functional, hardening | A-37, A-123, SC-8, US-8 |

### Staff, access and the log

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-51 | **Staff accounts** The owner adds a person by name and email, chooses clerk or owner, and can switch the account off. A new person sets their own password through an email link. A switched-off account stops at once on every device, and its name stays in the log. *Check:* given Ben is signed in, when Carla switches him off, then his next click is refused. | Must | default-confirmed | functional, hardening | A-7, A-91, SC-10, US-6 |
| FR-52 | **Two roles** Clerk and owner have the rights in the table "People and what each may do". *Check:* given a clerk's session, when each owner-only action is called directly, then every one is refused and nothing changes. | Must | default-confirmed | functional, hardening | A-6, A-107, SC-10, SC-11, US-6 |
| FR-53 | **Signing in** Staff sign in with email and password. The owner also gives a code from an authenticator app, or a saved backup code. One person has one active screen. Staff are signed out after 12 hours, or after 1 hour without use. *Check:* GV-52; given Ben signs in on a second device, then the first one is signed out. | Must | default-confirmed | functional, logic, hardening | A-47, A-64, A-91, SC-10, US-6 |
| FR-54 | **Passwords** Five wrong tries lock the account for 15 minutes. A password has at least 12 characters and is changed every 30 days, as the BIR form asks. A forgotten one is reset by an email link; the owner also needs the second step or a backup code. *Check:* GV-51, GV-52. | Must | derived-domain | functional, logic, hardening | A-64, A-91, A-106, SC-10, US-6 |
| FR-55 | **Activity log** Every approval, rejection, reversal, refund, move, block, check-in, and every change to prices, courts, staff, payment accounts and tax details is logged with who, when, the old value, the new value and the reason. Nobody can change or delete an entry. Email addresses and mobile numbers are shortened in it, so a person can still be forgotten. *Check:* given the owner's session or the app's own database login, when an entry is changed or deleted, then the database refuses; a nightly check reports an entry that was changed behind the app's back. | Must | stated | functional, hardening | A-74, SC-3, SC-6, SC-14, US-6 |

### Messages

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-56 | **Emails to players** The app sends the emails listed under "Emails the app sends". Replies go to the venue's own address. *Check:* given SC-1, when Ana sends proof and Ben approves, then she gets exactly two emails: "We are checking your payment" and "Court 2 is yours". | Must | stated | functional | A-12, A-30, A-38, A-112, SC-1, SC-15, US-2 |
| FR-57 | **Emails wait and try again** An email stays in the app until the mail service has accepted it. The app tries for 3 days, then marks it as "not sent". The booking shows whether it is waiting, sent, delivered, not sent, or did not arrive. Before a try that the mail service would not recognise as a second one, the app asks whether the email went out already. If its key may not read that, it sends. If there is no answer, the email waits at most 4 hours and is then sent. *Check:* given the mail service is down for 20 minutes, when it is back, then every waiting email goes out once and bookings kept working meanwhile. | Must | default-confirmed | functional | A-87, SC-3, SC-9, US-2 |
| FR-58 | **Morning list** One hour before opening, all active staff get an email with that day's bookings: court, hours, name and booking code. *Check:* given opening at 6 AM, when it is 5 AM, then the email leaves with every booking of that day in order of time. | Must | default-confirmed | functional | A-83, A-112, SC-9, US-9 |

### Records

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-59 | **Everything is really saved** Bookings, payments, invoices, settings and the log are stored in the database and survive a restart and a new version. A new system contains no sample data. *Check:* given a booking made on screen, when the app restarts, then it is still there; given a new system, then every list is empty. | Must | stated | functional | A-9, A-36, SC-7, SC-9, US-9 |
| FR-60 | **Correcting and deleting personal data on request** The owner finds a person by email or mobile number, sees what is stored, can correct it, and can delete everything that the tax rules do not require. *Check:* given Ana asks to be forgotten, when Carla confirms, then her email, mobile number and screenshots are gone at once and only the invoice data stays. | Must | derived-domain | functional | A-34, A-49, A-105, SC-11, SC-12, US-9 |
| FR-61 | **Automatic clean-up** Every night the app deletes what has passed its time in the table "How long things are kept". *Check:* given an unpaid hold that ran out 31 days ago and a screenshot from 6 months and 1 day ago, when the clean-up runs, then both are gone and the picture's fingerprint stays (GV-57). | Must | stated | functional, logic | A-35, A-104, SC-12, US-9 |
| FR-62 | **Leaving with all data** The owner can download everything: a standard PostgreSQL copy, spreadsheet files and every invoice as PDF. It holds no private link and no password. It is not encrypted, so it goes through the storage only if there is a bucket and a key for it alone. Then the link works for one hour, and the file is deleted after 4 to 5 hours. *Check:* given the full download, when it is loaded into an empty PostgreSQL 18, then bookings, payments and invoices have the same counts and totals. | Should | default-confirmed | functional | A-54, A-72, SC-12, US-9 |

### More than one venue

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| FR-63 | **Many venues, each for itself** One installation serves many venues. Each has its own address, courts, hours, prices, staff, bookings, payment accounts, BIR details, invoice numbers, log, emails and copies. Somebody who works at two venues has an account at each. *Check:* given two venues in one installation, when the same court hour is sold at both, then both sales stand, each with its own invoice number, queue, emails in the name of its venue and its own copies, and a session or a private link of one opens nothing at the other. | Must | stated | functional | A-127, A-128, A-130, SC-16, US-11 |
| FR-64 | **Adding a venue** An owner of the first venue adds others on the page "Venues": a name for the address, and the name and email of the first owner. It asks for the code from the authenticator app, except for the very first one. The venue opens within a minute, without a restart, and as empty as the first one began. The page shows how far each venue is and makes a new link while its owner has not come. While the first venue itself is not open, its start page leads there. Nothing at the other venues changes, and their owners do not see this page. There is no command for it. *Check:* given a running system with one venue, when its owner adds another on the page, then the new venue answers at its address without a restart, empty, its owner gets in with the link that was shown, and the first venue keeps all its bookings. | Must | stated | functional | A-129, A-132, A-134, A-137, SC-16, US-11 |
| FR-65 | **The first account** The first owner of an installation makes their account on a page, with a setup code that only the settings of the program hold. The same page lets the only owner back in after the steps of the runbook. *Check:* given an empty system, when somebody types a wrong code or none was set, then no account is made; with the right code the page leads on to the password; and once an owner has a password, the same code is refused. | Must | stated | functional, hardening | A-129, A-133, SC-16, US-11 |

## Non-functional requirements

How well the app has to work, in numbers. "Area" names the group of build tests that proves it.

### Speed and size

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| NFR-1 | **Peak load** The app works normally while 200 people look at free courts and 20 new holds arrive in one minute. That is about 40 requests a second. *Check:* a load test sends 40 requests a second plus 20 holds a minute for 10 minutes, at a steady rate whether or not earlier ones were answered, and none is dropped. The limits per connection are raised on the test copy for this test. | Must | default-confirmed | data | A-43, SC-1 |
| NFR-2 | **Answer time at peak** At that load, half of the answers arrive within 100 ms, 95 of 100 within 300 ms and 99 of 100 within 1 second, measured at the server's door with waiting time included. Fewer than 1 in 1,000 fail. *Check:* the same load test, at least 5 runs on the plan we pay for. | Must | default-confirmed | data | A-43, A-108, SC-1 |
| NFR-3 | **Lists stay quick as data grows** The day view, the queue, search and the sales list use an index and the same number of database questions for 1 row or 100. Lists longer than 50 rows come in pages. *Check:* the database's own plan shows an index for each of these questions with 5 years of made-up data loaded. | Must | default-confirmed | data | A-43, A-89, SC-3, SC-8 |
| NFR-4 | **Fast on a phone** On slow mobile data (1.6 Mbit a second, 150 ms delay) the main content of the player page is visible within 2.5 seconds, a tap gets a reaction within 200 ms, and nothing jumps while loading (layout shift 0.1 or less). The first visit loads at most 600 KB. *Check:* a scripted phone browser with that connection, 5 runs, middle value. | Must | default-confirmed | hardening, ux | A-29, A-43, A-108, SC-1 |

### Correct and safe records

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| NFR-5 | **Records are never lost or doubled** A step that changes several records happens completely or not at all. The same request sent twice has one effect. *Check:* 64 requests at once for one court hour, 100 rounds; two approvals at once; every "send" pressed twice; the app stopped halfway through an approval. Counts, numbers and totals are exactly right each time. | Must | stated | data | A-3, A-10, A-17, SC-1, SC-3, SC-4 |
| NFR-6 | **Saved means saved** When a screen says something is done, it is still there after the server is cut off a moment later. *Check:* stop the app and the database hard right after 100 answers; all 100 are there after the restart. | Must | stated | data | A-51, SC-9 |
| NFR-7 | **Changes do not break running things** Every database change works with the version before it and the version after it, so an update can be undone without losing data. *Check:* the change checker finds nothing unsafe; the old version runs against the new database and the new version reads old data. | Must | default-confirmed | data, devops | A-45, A-53, SC-9 |
| NFR-8 | **Recovery** If the database is lost, at most the last 5 minutes of work are missing and the app is back within 4 hours. The restore is practised before opening and every 6 months. If all of Railway is down, up to 1 hour of work can be missing and it can take longer than 4 hours. *Check:* restore to a chosen minute into a new database; start the app from the hourly copy outside Railway; bookings and invoice totals match to the centavo. | Must | stated | data | A-51, A-83, A-109, A-115, SC-9 |
| NFR-9 | **Copies agree with the original** Every copy the app makes has a maximum age and a check that compares it with the database: emails, invoice PDFs, the hourly copy, the nightly copy, the monthly tax archive. *Check:* the checks report no missing, extra or different record; a record damaged on purpose is found. | Must | default-confirmed | data | A-77, A-83, A-124, SC-9 |
| NFR-10 | **A copy in the Philippines** Every night an encrypted copy of everything except the payment screenshots reaches a computer in the Philippines that the owner chooses. The last 14 nights are kept. The monthly tax archive is kept for 10 years and never overwritten. *Check:* given a night without a copy, then the owner is told by 9 AM; given a nightly copy, then an empty database can be rebuilt from it. | Must | derived-domain | data | A-35, A-77, A-105, SC-9 |
| NFR-11 | **Forgetting reaches every copy** Personal data is gone from every copy within 30 days after a request or after its planned end. *Check:* a made-up person is deleted; 30 days of simulated time later, no copy contains the email, mobile number or screenshot. | Must | derived-domain | data | A-49, A-104, A-105, SC-12 |

### For the people using it

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| NFR-12 | **Phones first, tablet and laptop at the counter** Player pages work from 360 pixels wide. The desk works from 768 pixels wide and is at its best on a laptop. It runs on iPhones with iOS 16.4 or later, on Chrome and Edge 111 or later and on Firefox 128 or later. Buttons are at least 44 pixels high on touch screens. *Check:* every page at 360, 768 and 1280 pixels has no sideways scrolling and no covered text. | Must | default-confirmed | ux | A-29, A-110, SC-1, SC-3 |
| NFR-13 | **Usable by everyone** All pages meet WCAG 2.2 level AA. Booking, paying and clearing the queue can be done with the keyboard alone and with a screen reader. Colour is never the only sign. *Check:* the automatic scan finds no serious problem on any page or state; SC-1 and SC-3 are completed with the keyboard only. | Must | default-confirmed | ux | A-33, A-110, SC-1, SC-3 |
| NFR-14 | **The chosen look** Every page follows the owner's design system "Baize": green and navy card, gilt and writing paper on dark felt. The first page shows the venue's name card and photo with large, simple hour pieces under them. The counter keeps "One desk". A state is said in words with a heavier border, without red and without icons. No grey form pages and no calendar tables. *Check:* the running pages use the colours, type, corners and spacing written down in `DESIGN.md`, and the design scan finds nothing beyond the one exception named there. | Must | stated | ux | A-31, A-76, SC-1, SC-3, SC-5 |
| NFR-15 | **Clear words, clear states** English, pesos with two decimals, dates like "Sat 6 Mar, 7 to 8 PM", and only the words of the glossary. Every page has a state for loading, empty, wrong and done. A message says what happened and what to do next. *Check:* each state is opened on purpose and compared with the glossary. | Must | default-confirmed | ux | A-30, SC-1, SC-2, SC-5 |

### Security and privacy

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| NFR-16 | **Private data stays private** The server checks every request against the table of rights. A wrong or guessed link gives "Not found". Private pages are never stored by browsers or in between, and no visitor tracker is used. *Check:* with no login, a wrong link, a clerk and an owner, call every address directly to read, list, change and download; only the allowed ones answer and nothing else changes. | Must | default-confirmed | hardening | A-8, A-46, SC-11, US-9 |
| NFR-17 | **Strong sign-in** Passwords are stored only as Argon2id hashes. The sign-in cookie cannot be read by scripts. A password reset never skips the owner's second step. Changing payment accounts, staff or tax details, and downloading everything or the list of discount sales, asks for the second step again. *Check:* forged, old, reused and expired cookies, codes and links are all refused. | Must | default-confirmed | hardening | A-47, A-64, A-91, A-106, A-126, SC-10, SC-11 |
| NFR-18 | **Safe uploads** Only pictures up to 10 MB and 40 million pixels are taken. Each one is opened and saved again as a new picture, and the original file is thrown away. Only signed-in staff can open it. *Check:* a program renamed to .jpg, a 50 MB file, a tiny file that unpacks to a huge picture, and a picture with hidden location data; the first three are refused and the fourth is stored without the location. | Must | default-confirmed | hardening | A-46, SC-11 |
| NFR-19 | **Protection against abuse** The limits in "Limits and what happens at the edge" are enforced on the server, using the address reported by the host and not one the visitor can set. *Check:* each limit is passed by one; the extra request is refused, normal visitors are not affected. | Must | default-confirmed | hardening | A-22, A-96, SC-11 |
| NFR-20 | **Safe connections and pages** HTTPS only, with security headers on every page and no scripts from other companies. A page of another website cannot act in the name of a signed-in clerk. *Check:* headers and cookies are read from the running site; a forged request from another site changes nothing. | Must | default-confirmed | hardening | A-46, A-47, SC-11 |
| NFR-21 | **Few secrets, all replaceable** Secrets are kept only in the host's sealed settings, never in the code. The key that opens the outside copies is never on Railway. The database cannot be reached from the internet. The mail key can only send from one address. *Check:* on the test copy every secret is replaced within 1 hour, the app keeps working, and the old ones are refused. | Must | stated | hardening | A-83, SC-9, SC-11 |
| NFR-22 | **Clean and current parts** Exact versions are fixed. No known critical or high flaw at release. A new critical flaw is fixed within 7 days, a high one within 30. Only free licences that never force the owner to publish code. *Check:* the scan of all parts runs on every change and every week. | Must | default-confirmed | hardening, devops | A-79, A-80, A-114, SC-9, SC-12 |
| NFR-23 | **Privacy and tax duties are met** The privacy notice, the correction and deletion steps, the 72-hour leak report and the BIR filing before a major change are written down with a named person: the owner. *Check:* each step list is walked through once on the test copy with made-up data. | Must | derived-domain | hardening | A-49, A-73, A-78, SC-11, SC-12, SC-14 |
| NFR-32 | **Venues are kept apart** Each venue has a database of its own, and the address that was asked for decides which one is used. So no question to a database can reach another venue. Cookies, private links, door codes, download passes and delivery reports count at their own venue only. *Check:* every address of the app is called at one venue with an owner session and a private link of the other: none gets past the guard and nothing changes. An address that belongs to no venue gives "Not found". | Must | stated | hardening | A-127, SC-11, SC-16, US-11 |

### Running it

| ID | Requirement | Priority | Basis | Area | From |
|---|---|---|---|---|---|
| NFR-24 | **Trouble is reported** A service outside Railway tells the owner about each event in "What is watched". Its messages do not depend on our own mail service. *Check:* each event is caused on the test copy and the message arrives in time. | Must | stated | monitoring | A-52, A-83, SC-9 |
| NFR-25 | **Reachable** The aim is 99.5% of every 30 days, which allows about 3½ hours of trouble. It is measured from outside. Railway itself promises nothing. *Check:* the outside service reports the percentage each month. | Should | default-confirmed | monitoring | A-52, A-109, SC-9 |
| NFR-26 | **Health pages and counters** One address says the app is alive, one says the database answers, and one gives counters: requests, errors, answer times, waiting payments, waiting emails, age of each copy. The counters are not public. *Check:* with the database stopped, "alive" still answers and "ready" says no. | Must | default-confirmed | monitoring | A-52, SC-9 |
| NFR-27 | **Error logs without personal data** Each log line has a time, a level and a request number that follows the request through the app. Lines never hold names, emails, reference numbers, screenshots or keys. They are kept 30 days. *Check:* SC-1 to SC-6 are run with marked test data; none of the marks appears in the logs. | Must | default-confirmed | monitoring, hardening | A-34, A-113, SC-9 |
| NFR-28 | **Live site and test copy** Two separate environments with their own database and secrets, built from the same saved version. Emails go to the address that was typed in, also from the test copy. One setting sends them all to one address instead. Nothing goes live until the owner starts it, and the version before can be put back within 15 minutes. *Check:* a harmless change goes to the test copy, then live, then back. | Must | stated | devops | A-42, A-45, A-114, SC-9 |
| NFR-29 | **Every change is tested first** Saving a change runs all checks: format, build, tests, database questions, known flaws. A small change reaches the test copy within 15 minutes. A failed check stops it. *Check:* a change with a failing test never reaches the test copy. | Must | default-confirmed | devops | A-45, A-53, A-114, SC-9 |
| NFR-30 | **Cost** All services together cost at most ₱5,000 a month with VAT; the plan is about ₱2,900. Railway's own email alert warns the owner at 80% of the included usage. Railway's hard limit stays off, because it switches the whole app off when it is reached. *Check:* the usage page after 7 days of test traffic shows $20 a month or less. | Must | stated | devops | A-66, A-81, SC-9 |
| NFR-31 | **One person can run it** Written steps cover first installation, update, undo, restore, replacing a secret, the owner locked out, the yearly check, and closing down. No step needs Docker. Every account is in the owner's name. *Check:* the owner follows "restore" and "undo" on the test copy without help. | Must | stated | devops | A-53, A-72, A-79, A-82, SC-9, SC-12 |

## Rules and exact numbers

The money and time rules, as data. The tests use the "test venue": 5 courts, open 6 AM to 11 PM every day, ₱300 an hour on weekdays before 4 PM, ₱400 from 4 PM, ₱450 on weekends. These are invented prices.

### Price and tax

| Step | Rule | Source |
|---|---|---|
| Day type | Monday to Friday is a weekday, Saturday and Sunday a weekend. A date the owner marked uses the weekend price. | A-19, A-67, A-94 |
| Listed total | Add the price of each hour. Every court costs the same. The price at the moment of the hold stays. | A-19, A-86, A-94 |
| Without discount | Price before VAT = total ÷ 1.12. VAT = total minus that. The player pays the total. | A-27, RR 7-2024 |
| Senior citizen or PWD | Discount = 20% of the price before VAT. No VAT. The player pays the price before VAT minus the discount. | A-28, RR 7-2010, RR 5-2017 |
| National athlete, coach, Medal of Valor | Discount = 20% of the price before VAT. VAT = 12% of what is left. The player pays both together. | A-28, A-101, RA 10699, RA 9049 |
| Rounding | Each amount is rounded once, on the whole booking, half a centavo up. Never hour by hour. | A-117, GV-5 |
| Part of a booking is lost | Refund = what was paid minus what the kept hours would have cost under the same rule. | A-99 |

### Which paper goes out

| Situation | The player gets | Number |
|---|---|---|
| Certificate and permit numbers are in | Invoice in the confirmation email | next in the invoice series |
| Not yet | Payment receipt in the email, paper invoice at the counter | paper number typed by staff |
| Sale written on paper during an outage | Invoice that cites the paper number and its date | next in the invoice series |
| Money back, all or part | Credit memo that cites the invoice | next in the credit memo series |
| Discount withdrawn, wrong name | Credit memo for the first invoice, then a new invoice | next in each series |

### What the invoice shows

| Item | Detail | Rule |
|---|---|---|
| Seller | Registered name, trade name, "VAT Reg TIN" with branch code, registered address | R-11 |
| Document | The word "Invoice", number, date | R-11 |
| Buyer | Player's name; for a company also address and TIN | R-11, A-90 |
| Lines | Court, date and hours; quantity, price per hour, amount | R-11 |
| Amounts | Sales with VAT, sales free of VAT, zero-rated sales, VAT, discount, total | R-11, R-13 |
| Discount | Kind of card, ID number, the 20%, and the VAT exemption where it applies | R-13 |
| Payment | Method, date and reference number of the payment received | R-22 |
| Approvals | Certificate number with its date and number range; permit number | R-12 |
| Copies | "REPRINT" on any copy that staff print or send again | R-12 |
| Credit memo | Number and date of the invoice it corrects, and the reason | R-16 |
| Payment receipt | "THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX", and no invoice number | R-14 |

The R numbers point to the official texts listed in `domain-brief.md`.

### Limits and what happens at the edge

| Limit | Value | Exactly at the edge |
|---|---|---|
| Hold | 15 minutes from the moment the details are saved | at 15:00 the hours are free |
| Last moment to book online | until the hour starts | 6:59:59 PM is in time for 7 PM, 7:00:00 PM is not |
| Last moment at the counter | until the running hour ends | 7:59:59 PM is in time for 7 to 8 PM |
| How far ahead | today plus 30 days | day 30 can be booked, day 31 cannot |
| Length | 1 to 4 hours in a row, one court, one day, inside opening hours | 4 is accepted, 5 is refused |
| Unpaid holds | 2 for the same email or mobile number, 6 for one internet connection | the third and the seventh are refused |
| Unpaid and unchecked court hours together | 8 for the same email or mobile number, 24 for one internet connection, three quarters of a day for everybody together (at least 8) | the ninth and the twenty-fifth are refused; with 5 courts for 17 hours, 63 wait and the sixty-fourth is refused |
| Urgent | waited more than 10 minutes, or 60 minutes or less until play | 10:00 waited is not urgent, 60 minutes to go is |
| Owner alert | 30 minutes of waiting, opening hours only | sent at 30:00, once |
| Check-in | on the day of play until the booking ends | at the end time it is refused |
| Screenshot | JPG, PNG or WebP, 10 MB, 40 million pixels | one byte or one pixel more is refused |
| Wrong passwords | 5, then locked for 15 minutes | the fifth locks, a correct one before that resets the count |
| Password age | 30 days | on day 30 a new one is asked for |
| Signed in | 12 hours, or 1 hour without use | at 12:00:00 or 1:00:00 the session ends |
| Email links for staff | password reset 1 hour, invitation 3 days, each works once | a second use is refused |
| Too many tries | 20 sign-ins a minute, 10 holds and 10 proofs in 10 minutes, 600 page requests a minute, each for one internet connection | the next one gets "Too many tries, wait a minute" |

### What each field accepts

| Field | Accepted |
|---|---|
| Name | 2 to 80 characters |
| Email | one address, up to 254 characters; capital letters do not matter |
| Mobile number | 09 and 9 more digits, or + and 8 to 15 digits; spaces and dashes are ignored |
| Reference number | 4 to 40 letters and digits; spaces, dashes and capital letters do not matter when comparing |
| Discount ID number | 3 to 40 letters, digits and dashes |
| Company name, address, TIN | 2 to 120 characters, 5 to 200 characters, 9 to 14 digits |
| Price | ₱1.00 to ₱100,000.00 an hour |
| Amount that arrived | ₱0.00 to ₱1,000,000.00 |
| Reason or note | 5 to 300 characters |

### Emails the app sends

| Email | When | To |
|---|---|---|
| We are checking your payment | proof has arrived; also after a reversed approval, a rejection taken back, or a late proof whose slot is gone, with matching words | player |
| Court 2 is yours | payment approved, or walk-in with an email; holds the QR code and the invoice or payment receipt | player |
| We could not accept your payment | rejected, with the reason | player |
| We closed your court | a block took the hours; asks for a new time or money back, by phone or by reply | player |
| Your new time | the booking was moved; holds the new QR code | player |
| Your booking has a new link | staff corrected the email address of the booking; holds the new private link and, once the booking is confirmed, the new QR code | player, at the new address |
| We sent your money back | refund recorded; amount, reference number, credit memo | player |
| Set your password | new staff member, or forgotten password | staff |
| Today's bookings | one hour before opening | all active staff |
| A payment has waited 30 minutes | see "Limits and what happens at the edge" | owner |

### How long things are kept

| What | How long | Why |
|---|---|---|
| Invoices, credit memos, payments, discount list with names and ID numbers | 10 years after the year of the sale | tax rules; question 7 for the accountant may make it 5 |
| Activity log, with email addresses and mobile numbers shortened | 10 years | tax rules |
| Name on a rejected payment | 6 months after the rejection | nothing was sold |
| Reference numbers and fingerprints of screenshots, also of rejected payments | 10 years | to catch reuse |
| Screenshot, email, mobile number, private link | 6 months after the day of play, or after a rejection | for questions and complaints |
| Unpaid holds | 30 days after they ran out | nothing was sold |
| Staff email and password | 6 months after the account is switched off; the name stays in the log | who approved what |
| Error logs | 30 days | repairs |
| Hourly copies outside Railway, nightly copies, both without payment screenshots | 2 days, 14 nights | recovery |
| Monthly tax archive: invoices, payments, log, no contact details | 10 years, never overwritten | BIR rule R-42 |

### What is watched

| Event | The owner is told |
|---|---|
| The live site does not answer | within 10 minutes |
| The hourly copy outside Railway is older than 90 minutes | within 10 minutes after that |
| The nightly copy has not reached the computer in the Philippines | by 9 AM |
| An email has waited more than 30 minutes | within 10 minutes after that |
| The nightly check finds a changed log entry, a copy that differs, or a paid booking without its email | by 9 AM |

## Golden examples for the rules

Each card is one exact input with one exact result. The build has to reproduce all of them before anything counts as done. They use the invented "test venue": 5 courts, open 6 AM to 11 PM, ₱300 an hour on weekdays before 4 PM, ₱400 from 4 PM, ₱450 on weekends. 3 March 2027 is a Wednesday.

### Prices and discounts

| ID | Example | Proves |
|---|---|---|
| GV-1 | **Two prices in one booking** Wed 3 Mar, 3 to 5 PM: ₱300.00 + ₱400.00 → total **₱700.00**, of which ₱625.00 before VAT and ₱75.00 VAT. | FR-3, FR-34 |
| GV-2 | **No discount** Wed 3 Mar, 7 to 8 PM → ₱357.14 before VAT, ₱42.86 VAT, pays **₱400.00**. | FR-34 |
| GV-3 | **Senior citizen or PWD** Same hour → ₱357.14 minus ₱71.43, no VAT, pays **₱285.71**. | FR-13 |
| GV-4 | **National athlete, coach or Medal of Valor** Same hour → ₱357.14 minus ₱71.43 = ₱285.71, plus ₱34.29 VAT, pays **₱320.00**. | FR-13 |
| GV-5 | **Round once, on the total** Wed 7 to 10 PM, three hours of ₱400.00 → ₱1,071.43 before VAT and ₱128.57 VAT, pays **₱1,200.00**. Rounding hour by hour would give ₱1,071.42 and ₱128.58, which is wrong. | FR-34 |
| GV-6 | **Three hours for a senior** Same three hours → ₱1,071.43 minus ₱214.29, no VAT, pays **₱857.14**. | FR-13 |
| GV-7 | **Two prices for an athlete** Wed 3 to 5 PM → ₱625.00 minus ₱125.00 = ₱500.00, plus ₱60.00 VAT, pays **₱560.00**. | FR-13 |
| GV-8 | **Weekend** Sat 6 Mar, 7 to 8 PM → **₱450.00** (₱401.79 + ₱48.21). Fri 5 Mar, 7 to 8 PM → **₱400.00**. | FR-45 |
| GV-9 | **Marked holiday** Thu 25 Mar 2027, 7 to 8 PM. Marked by the owner → **₱450.00**. Not marked → **₱400.00**. | FR-45 |
| GV-10 | **Price change** Ana holds an hour at ₱400.00, then the owner sets ₱500.00 → Ana still pays **₱400.00**; the next hold costs **₱500.00**. | FR-45 |
| GV-11 | **No card at the door** A senior paid ₱285.71 → pays **₱114.29** more; credit memo ₱285.71; new invoice ₱400.00 (₱357.14 + ₱42.86). An athlete paid ₱320.00 → pays **₱80.00** more; credit memo ₱320.00; new invoice ₱400.00. A senior who got ₱50.00 of goodwill back pays **₱114.29** more and keeps the ₱50.00; credit memo ₱235.71; new invoice ₱350.00 (₱312.50 + ₱37.50). | FR-26 |
| GV-12 | **Part of a booking is lost** Wed 7 to 9 PM, paid ₱800.00, the second hour is lost → refund **₱400.00**, credit memo ₱357.15 + ₱42.85 VAT. The same for a senior who paid ₱571.43: the kept hour costs ₱285.71 → refund **₱285.72**, no VAT. | FR-33 |

### Time

| ID | Example | Proves |
|---|---|---|
| GV-13 | **The hold ends at exactly 15 minutes** Held at 7:00:00 PM for 9 PM. At 7:14:59 the hours are taken. At **7:15:00** they are free, someone else can hold them, and Ana's page says her hold ran out. | FR-5, FR-7 |
| GV-14 | **Proof in time** Same hold, proof arrives at 7:14:59 PM → payment to check; at 7:20 PM the hours are still taken. | FR-10 |
| GV-15 | **Late proof, hours free** Same hold, proof arrives at 7:17 PM and nobody took the hours → they are hers again, payment to check, waiting time counts from 7:17 PM. | FR-11 |
| GV-16 | **Late proof, hours gone** Same, but Leo holds them since 7:16 PM → Leo keeps them; Ana's ₱400.00 goes on the "To settle" list as "Paid, slot gone". | FR-11 |
| GV-17 | **Late proof, play has started** Held at 6:50 PM for 7 PM, proof arrives at 7:06 PM, the court is empty → "Paid, slot gone", because play has started. | FR-11 |
| GV-18 | **Last moment** Court 1, 7 to 8 PM tonight. Online at 6:59:59 PM → accepted; at 7:00:00 PM → refused. At the counter at 7:59:59 PM → accepted at the full ₱400.00; at 8:00:00 PM → refused. | FR-2, FR-23 |
| GV-19 | **How far ahead** On Mon 1 Mar 2027: Wed 31 Mar → accepted. Thu 1 Apr → refused. | FR-2 |
| GV-20 | **Length** 1 hour and 4 hours in a row → accepted. 5 hours → refused. 7 to 8 PM together with 9 to 10 PM → refused, not in a row. | FR-2 |
| GV-21 | **Closing time** Open until 11 PM: 10 to 11 PM → accepted. 10 PM to midnight → refused. | FR-2 |
| GV-22 | **Unpaid holds** Ana has 2 unpaid holds → a third with the same email, typed as "ANA@example.com", is refused, and so is one with the same mobile number typed with spaces. After one runs out or gets proof → accepted. A seventh unpaid hold from one internet connection → refused. 63 of the 85 court hours of a day wait for money or for a clerk → one more is refused, whoever asks. | FR-8 |
| GV-23 | **Urgent mark** Waited 10:00 → no. Waited 10:01 → yes. 61 minutes until play → no. 60 minutes → yes. Play has started → yes. | FR-15 |
| GV-24 | **Thirty-minute alert** Closed from 11 PM to 6 AM. Proof at 5:00 PM → one email at 5:30 PM, none after that. Proof at 11:30 PM → one email at 6:30 AM. Proof at 10:50 PM → one email at 6:20 AM, after 10 minutes at night and 20 in the morning. Decided at 29:59 → no email. | FR-21 |
| GV-25 | **Order of the queue** Proofs at 5:01, 5:03 and 5:02 PM, the 5:03 one is urgent → shown as 5:01, 5:02, 5:03. | FR-15 |

### One court hour, one owner

| ID | Example | Proves |
|---|---|---|
| GV-26 | **Same moment** Ana and Leo press "Hold" for Court 2, 7 to 8 PM in the same moment → exactly one hold; the other sees "Someone was faster" and free times. | FR-6 |
| GV-27 | **Walk-in against online** Ana holds Court 1, 3 to 4 PM, then Ben enters a walk-in for it → refused with a list of free courts. Ben first, then Ana → Ana is refused. | FR-6, FR-23 |
| GV-28 | **Blocked court** Courts 1 to 4 are blocked from 6 PM → a hold on Court 1 at 7 PM is refused, on Court 5 at 7 PM accepted. | FR-6, FR-24 |
| GV-29 | **Neighbours and overlaps** Court 2 is booked 7 to 9 PM → 8 to 10 PM on Court 2 is refused; 9 to 10 PM on Court 2 and 8 to 9 PM on Court 3 are accepted. | FR-6 |
| GV-30 | **A block over existing bookings** Court 2 is blocked from 8 PM. A paid booking 7 to 9 PM keeps 7 to 8 PM and ₱400.00 goes on the "To settle" list. A paid booking or payment to check that lies fully inside loses its court and goes on the list with its full amount. An unpaid hold inside ends, and its page says the venue closed the court. | FR-6, FR-24 |

### Decisions about a payment

| ID | Example | Proves |
|---|---|---|
| GV-31 | **Exact amount** Due ₱400.00, arrived ₱400.00, approve → booking confirmed, next invoice number, second email. | FR-18 |
| GV-32 | **Too little** Due ₱400.00, arrived ₱300.00 → "Approve" is refused. Reject → hours free, ₱300.00 on the "To settle" list. | FR-18, FR-19 |
| GV-33 | **Too much** Due ₱400.00, arrived ₱500.00, approve → confirmed, invoice over ₱400.00, ₱100.00 on the "To settle" list. | FR-18 |
| GV-34 | **Reused reference number** "1234 567 890123" was used on 3 Dec. A new proof says "1234567890123" → warning that names 3 Dec. Approve without a reason → refused. With a reason → approved, and the reason is in the log. A number never seen before → no warning. | FR-17 |
| GV-35 | **Reused picture** The same screenshot, also when saved again at half the size → warning. A different receipt from the same wallet with the same layout → no warning. | FR-17 |
| GV-36 | **Two clerks** Ben approves at 5:12:00 PM, Mia rejects the same payment at 5:12:01 → it stays approved, Mia sees "Already approved by Ben, 5:12 PM", there is one invoice and one email. | FR-20 |
| GV-37 | **Reject, and take it back** Money did not arrive → hours free, email with the reason, nothing to settle. Taken back while the hours are free → payment to check with the same hours. Taken back after someone took them → "Paid, slot gone". | FR-19 |
| GV-38 | **Reverse an approval** The owner reverses with "wrong payment" → payment to check, court still taken, QR code refused at the door, credit memo ₱400.00, player told. A clerk tries the same → refused, nothing changes. A walk-in entered by mistake goes the same way, and a rejection then frees its hours. | FR-31 |

### Invoices

| ID | Example | Proves |
|---|---|---|
| GV-39 | **Numbers without gaps** The last invoice is 41. Two approvals in the same moment → 42 and 43. An approval that fails halfway uses no number → the next one is 44. | FR-35 |
| GV-40 | **Date at midnight** Approved Sun 31 Jan 2027 at 11:59:59 PM → dated 31 January. One second later → dated 1 February. | FR-34 |
| GV-41 | **Before the permit** Approve → payment receipt with the required sentence, no invoice number used, booking on the missing list. Type paper number 000123 → off the list. Type 000123 for another booking → refused. | FR-37, FR-40 |
| GV-42 | **The switch** Only the certificate number is in → still payment receipts. Both numbers confirmed at 2:00:00 PM → an approval at 1:59:59 PM makes a payment receipt, one at 2:00:00 PM makes an invoice. | FR-38 |
| GV-43 | **Paper sale during an outage** Paper invoice 000124 of 3 March, typed in on 4 March → an invoice with the next number, issued on 4 March, that cites "000124 of 3 March 2027". If the hour belongs to someone else → refused. | FR-39 |
| GV-44 | **Full refund** Leo paid ₱400.00 and wants it back → refund ₱400.00 with its reference number, credit memo ₱357.14 + ₱42.86 that cites the invoice. A further refund of ₱0.01 → refused. | FR-33 |
| GV-45 | **Wrong name** Invoice 42 has a wrong company name → a credit memo cancels it, invoice 43 carries the right name, and invoice 42 itself is unchanged. | FR-36 |

### At the door, moves and settling

| ID | Example | Proves |
|---|---|---|
| GV-46 | **Counts once** Booking Wed 3 Mar, 7 to 8 PM. Scan at 6:52 PM → "Court 2, 7 to 8 PM, Ana, paid". Again at 6:55 → "Already checked in at 6:52 PM by Ben". Undone → can be scanned again. First scan at 7:59:59 PM → accepted; at 8:00:00 PM → "This booking ended at 8 PM". | FR-25 |
| GV-47 | **Not valid** Scan on Tue 2 Mar → "This is for Wed 3 Mar, 7 PM". Payment to check, or approval reversed → "Not approved". Code from before a move → "This code was replaced". Unknown code → "Not found". | FR-25 |
| GV-48 | **Did not come** Marked at 7:20 PM → noted with name and time; money and invoice unchanged. Undone → confirmed again. Marked at 6:59 PM → refused, play has not started. | FR-29 |
| GV-49 | **Move** Paid ₱300.00 for Wed 3 to 4 PM, moved to Sat 7 to 8 PM (list price ₱450.00) → nothing more to pay, new QR code, the old one refused. If the new hour is taken → refused, the old place stays. | FR-32 |
| GV-50 | **Settling** ₱400.00 on the list after a closed court. New time → booking confirmed there. Refund with reference number → closed. "No money had arrived", with a note → closed without refund. No answer → it stays on the list. | FR-22, FR-33 |

### Signing in and counting

| ID | Example | Proves |
|---|---|---|
| GV-51 | **Lock** 4 wrong passwords, then the right one → signed in. 5 wrong → locked; the right one after 14:59 → refused; after 15:00 → signed in. | FR-54 |
| GV-52 | **Age and time limits** Password set on 1 March → on 30 March it still works, on 31 March a new one is asked for. Last click at 2:00:00 PM → signed in at 2:59:59, signed out at 3:00:00. Signed in at 8:00 AM → signed out at 8:00 PM even while working. | FR-53, FR-54 |
| GV-53 | **Success numbers** 9 of 10 payments decided within 10:00 and one after 10:01 → 90%, reached. 8 of 10 → 80%, not reached. 5 of 10 bookings online → 50%, not reached; 6 of 10 → 60%, reached. One paid booking without a number → 1, not reached. | FR-49 |
| GV-54 | **Closing totals** 3 March: cash ₱400.00, ₱400.00, ₱700.00; GCash ₱400.00, ₱285.71; Maya ₱320.00; one GCash refund of ₱400.00 → cash **₱1,500.00**; GCash **₱685.71** in and **₱400.00** out; Maya **₱320.00**; bank **₱0.00**; in all **₱2,505.71** in, **₱400.00** out, **₱2,105.71** net. | FR-48 |

### From start to finish

| ID | Example | Proves |
|---|---|---|
| GV-55 | **Ana, from phone to court** Tue 2 Mar, permit in, last invoice 41. Holds Court 2 for Wed 7 to 8 PM at 5:00 PM, sends GCash proof at 5:06, Ben approves at 5:12, checked in Wed at 6:52 PM → two emails; invoice 42 of 2 March over ₱357.14 + ₱42.86 = **₱400.00**; waited 6 minutes; GCash total of 2 March up by ₱400.00; the log names Ben, 5:12 PM; the sales list shows the same amounts. | FR-5, FR-10, FR-18, FR-25, FR-34, FR-41, FR-48, FR-55, FR-56 |
| GV-56 | **Ramon without his card** Same evening, senior, Court 3, 7 to 8 PM, paid ₱285.71 → invoice 43 with ID number, ₱71.43 discount, sale free of VAT. At the door no card → pays ₱114.29 in cash; credit memo 1 over ₱285.71; invoice 44 over ₱400.00 → the sales list of the two days adds up to **₱400.00** for this booking, and the discount list to **₱0.00**. | FR-13, FR-26, FR-34, FR-36, FR-41 |

### Clean-up

| ID | Example | Proves |
|---|---|---|
| GV-57 | **Last day of keeping** The clean-up runs at 3 AM. A hold ran out on Mon 1 Mar 2027 at 7:15 PM → still there after the clean-up of 31 March, gone after that of **1 April**. A screenshot for play on 31 August 2027 → kept through 29 February 2028, gone on **1 March 2028**. An invoice of 2 March 2027 → kept through **31 December 2037**. | FR-61 |

## Diagrams

### What happens to a booking

```mermaid
stateDiagram-v2
  direction TB
  state "Held for 15 minutes" as Held
  state "Hold ran out" as RanOut
  state "Payment to check" as ToCheck
  state "Rejected" as Rejected
  state "Paid, no court (to settle)" as NoCourt
  state "Money sent back" as Refunded
  state Booked {
    state "Confirmed" as Confirmed
    state "Checked in" as CheckedIn
    state "Did not come" as Missed
    [*] --> Confirmed
    Confirmed --> CheckedIn : scan
    CheckedIn --> Confirmed : undo
    Confirmed --> Missed : staff mark it
    Missed --> Confirmed : undo
  }
  [*] --> Held : player holds
  [*] --> Booked : walk-in
  Held --> ToCheck : proof in time
  Held --> RanOut : 15 minutes or a block
  RanOut --> ToCheck : late proof, hours free
  RanOut --> NoCourt : late proof, hours gone
  RanOut --> [*] : deleted after 30 days
  ToCheck --> Booked : approved
  ToCheck --> Rejected : rejected
  ToCheck --> NoCourt : block took the hours
  Rejected --> ToCheck : taken back, hours free
  Rejected --> NoCourt : taken back, hours gone
  Booked --> ToCheck : owner reverses
  Booked --> NoCourt : block took all hours
  NoCourt --> Booked : new time
  NoCourt --> Refunded : refund recorded
  NoCourt --> Rejected : no money had arrived
```

Every arrow has its example:

| Arrow | Example |
|---|---|
| Player holds; 15 minutes pass | GV-13 |
| Walk-in | GV-27 |
| Proof in time | GV-14 |
| Late proof, hours free | GV-15 |
| Late proof, hours gone or play has started | GV-16, GV-17 |
| A block ends a hold, takes a payment to check, takes a booking | GV-30 |
| Deleted after 30 days | GV-57 |
| Approved | GV-31, GV-33 |
| Rejected; taken back with hours free; taken back with hours gone | GV-32, GV-37 |
| Owner reverses | GV-38 |
| New time, refund, no money had arrived | GV-50 |
| Scan, undo | GV-46 |
| Did not come, undo | GV-48 |
| Move inside "Booked" | GV-49 |

### When proof arrives

```mermaid
flowchart TD
  A[Proof arrives] --> B{Less than 15 minutes since the hold?}
  B -- "yes, GV-14" --> C[Payment to check, clock stops]
  B -- no --> D{Has play started?}
  D -- "yes, GV-17" --> E[To settle: Paid, slot gone]
  D -- no --> F{Are all hours still free?}
  F -- "yes, GV-15" --> C
  F -- "no, GV-16" --> E
```

### When a clerk decides

```mermaid
flowchart TD
  A[Open payment] --> B{Already decided by someone?}
  B -- "yes, GV-36" --> C[Show who and when]
  B -- no --> D{Did money arrive?}
  D -- "no, GV-37" --> E[Reject with a reason, hours free]
  D -- yes --> F{How much?}
  F -- "less than due, GV-32" --> G[Reject, amount goes to To settle]
  F -- "exact, GV-31" --> H{Number or picture used before?}
  F -- "more than due, GV-33" --> I[Extra goes to To settle] --> H
  H -- "no, GV-31" --> J[Approve]
  H -- "yes, GV-34 and GV-35" --> K[Approve only with a written reason]
```

### Which paper goes out after an approval

```mermaid
flowchart TD
  A[Approved, or walk-in entered] --> B{Certificate and permit numbers in?}
  B -- "no, GV-41 and GV-42" --> C[Payment receipt by email] --> D[Paper invoice, number typed by staff]
  B -- "yes, GV-42" --> E{Was it sold on paper during an outage?}
  E -- "yes, GV-43" --> F[Invoice that cites the paper number]
  E -- "no, GV-31" --> G{Legal discount?}
  G -- "none, GV-2" --> H[Invoice with VAT]
  G -- "senior or PWD, GV-3" --> I[Invoice, 20% off, no VAT]
  G -- "athlete, coach, Medal of Valor, GV-4" --> J[Invoice, 20% off, with VAT]
```

### How the price is worked out

```mermaid
flowchart TD
  A[Hours chosen] --> B{Weekend, or date marked by the owner?}
  B -- "yes, GV-8 and GV-9" --> C[Weekend prices]
  B -- "no, GV-1" --> D[Weekday prices]
  C --> E[Add the hours, keep this price]
  D --> E
  E --> F{Legal discount?}
  F -- "none, GV-2 and GV-5" --> G[Pays the total]
  F -- "senior or PWD, GV-3 and GV-6" --> H[Before VAT minus 20%]
  F -- "athlete, coach, Medal of Valor, GV-4 and GV-7" --> I[Before VAT minus 20%, plus 12% VAT]
```

### From hold to confirmation

```mermaid
sequenceDiagram
  actor Ana
  participant App
  participant DB as PostgreSQL
  participant Mail as Resend
  actor Ben
  Ana->>App: Hold Court 2, 7 PM
  App->>DB: claim the court hour
  alt someone was faster
    DB-->>App: refused
    App-->>Ana: other free times
  else free
    DB-->>App: held until 7:15 PM
    App-->>Ana: countdown and pay page
  end
  Ana->>App: reference number and screenshot
  App->>DB: save proof, stop the clock, note email 1
  App-->>Ana: We are checking your payment
  App->>Mail: email 1 (tries again until accepted)
  Ben->>App: Money arrived, approve
  App->>DB: in one step: decision, invoice number, log, email 2
  DB-->>App: saved
  App-->>Ben: next payment
  App->>Mail: email 2 with QR code and invoice
  Mail-->>App: delivered, or did not arrive
```

### Rain closes the courts

```mermaid
sequenceDiagram
  actor Ben
  participant App
  participant DB as PostgreSQL
  actor Ana
  Ben->>App: Block Courts 1 to 4 from 6 PM, rain
  App->>DB: which bookings does this hit?
  App-->>Ben: 6 bookings, ₱2,400.00. Save?
  Ben->>App: Yes
  App->>DB: in one step: hours go to the block, bookings to To settle, emails noted
  App-->>Ana: email: new time or money back?
  Ana->>Ben: Saturday, please (by phone or reply)
  Ben->>App: Move to Saturday, 7 PM
  App->>DB: claim the new hour
  App-->>Ana: email with a new QR code
```

### What is stored

```mermaid
erDiagram
  COURT ||--o{ COURT_HOUR : has
  BOOKING ||--o{ COURT_HOUR : "holds, until freed"
  BLOCK ||--o{ COURT_HOUR : holds
  BOOKING ||--|{ BOOKING_LINE : "hours and price"
  BOOKING ||--o{ TO_SETTLE : "money without a court"
  BOOKING ||--o{ EMAIL : "sent about"
  COURT_HOUR {
    timestamptz starts_at PK
    int court_id PK
    uuid booking_id "or block_id"
  }
  BOOKING {
    uuid id PK
    text code UK
    text state
    text name
    text email "6 months"
    text mobile "6 months"
    timestamptz hold_ends_at
    numeric amount_due
    text discount_kind
    text discount_id_number
  }
```

The key of `COURT_HOUR` is the court and the hour together. That is the rule that makes a double booking impossible: the database cannot store the same pair twice.

```mermaid
erDiagram
  BOOKING ||--o| PAYMENT : "is paid by"
  BOOKING ||--o{ SALES_DOCUMENT : "invoice, credit memo, receipt"
  NUMBER_SERIES ||--o{ SALES_DOCUMENT : numbers
  PAYMENT ||--o| SCREENSHOT : "deleted after 6 months"
  SALES_DOCUMENT ||--o| DOCUMENT_FILE : "PDF"
  SALES_DOCUMENT }o--o| SALES_DOCUMENT : corrects
  PAYMENT {
    uuid id PK
    text method
    text reference_number
    bytea picture_fingerprint
    numeric amount_arrived
    text decision
    int decided_by FK
    timestamptz decided_at
    text reason
  }
  SALES_DOCUMENT {
    text kind "invoice, credit memo, receipt"
    text number UK
    date issued_on
    text paper_number
    numeric before_vat
    numeric discount
    numeric vat
    numeric total
  }
```

```mermaid
erDiagram
  STAFF ||--o{ SESSION : "one at a time"
  STAFF ||--o{ ACTIVITY_LOG : did
  VENUE ||--o{ OPENING_HOURS : "per weekday"
  VENUE ||--o{ PRICE : "per hour and day type"
  VENUE ||--o{ MARKED_DATE : "uses weekend price"
  VENUE ||--o{ PAYMENT_ACCOUNT : "GCash, Maya, bank"
  ACTIVITY_LOG {
    bigint id PK
    timestamptz at
    text action
    jsonb old_value
    jsonb new_value
    text reason
    bytea chain "shows tampering"
  }
```

## Security and privacy

### What needs protection

| What | Why someone would want it | Worst result |
|---|---|---|
| The payment account numbers on the pay page | Players send money to whatever is shown there | Every payment goes to a thief until someone notices |
| Approvals, refunds, prices | Free court hours or cash | Money lost, and the wrong person blamed |
| Names, emails, mobile numbers, screenshots, senior and PWD ID numbers | Fraud, embarrassment | A privacy case, reported within 72 hours |
| Invoices and the activity log | Hiding a sale or a mistake | A tax violation |
| Free court hours | Blocking the evening as a prank | An empty venue |

### Who might misuse it, and where trust changes

```mermaid
flowchart TB
  subgraph Outside
    X[Former clerk]
    S[Stranger]
    P[Player with a private link]
  end
  subgraph Venue
    C[Clerk]
    O[Owner, second step]
  end
  subgraph Railway
    A[App]
    D[(PostgreSQL, private network)]
  end
  subgraph Services
    R[Resend]
    K[Cloudflare R2, encrypted copies]
    W[Outside watcher]
  end
  H[Computer in the Philippines]
  X -- refused --> A
  S -- "public pages only" --> A
  P -- "one booking" --> A
  C -- "clerk rights" --> A
  O -- "owner rights" --> A
  A -- "own limited login" --> D
  A -- "emails out, signed reports back" --> R
  A -- "copies it cannot open again" --> K
  A -- "alive and copy-done signals" --> W
  K -- "every night" --> H
```

### Threats, protections and checks

These are planned protections. They count as real only after the build has run each check. The numbers name requirements of the OWASP Application Security Verification Standard, version 5.0.0 ([source](https://github.com/OWASP/ASVS/tree/v5.0.0)). The level chosen is 2, because the app keeps government ID numbers and lets staff decide about money. The numbers are a selection, not a claim that the whole standard is met.

| What could happen | Protection | Check, and the safe result | Standard v5.0.0 | Requirement |
|---|---|---|---|---|
| A stranger opens someone else's booking, screenshot or invoice | Links hold a random secret of at least 128 bits. It stands after the # in the address, so it never reaches the server's logs. The server compares it on every request. | Change one character; use the link of another booking; call the download directly → "Not found", no data | 8.2.2, 8.3.1, 11.5.1, 14.2.1 | NFR-16 |
| Someone changes where players pay | Owner only, second step asked again, an email to the owner, old and new value in the log | Try it as a clerk, and as an owner without a fresh code → refused | 7.5.3, 8.2.1, 16.3.3 | FR-46, NFR-17 |
| A clerk approves a payment that never arrived | The clerk confirms the amount, reuse warnings need a written reason, closing totals are compared with the wallet, the log names the clerk | Approve a reused number without a reason → refused; the log shows who approved | 2.3.2, 16.2.1 | FR-17, FR-18, FR-55 |
| Someone guesses a password | Lock after 5 tries, limit per connection, common passwords refused, second step for the owner | 6 tries in a row; the 3,000 most common passwords that are long enough → refused | 6.1.1, 6.2.1, 6.2.4, 6.3.1 | FR-54, NFR-17 |
| A stranger makes the first account | A setup code of at least 16 signs that only the settings hold, a limit per connection, and it works only while no owner can sign in | No code set, a wrong code, and the right code once an owner exists → refused, and no account is made | 6.3.1 | FR-65, NFR-19 |
| A former clerk still gets in | Switching the account off ends every session at once | Use the old session and an old email link → refused | 7.4.2, 6.4.1 | FR-51 |
| Someone steals or forges a session | New session at each sign-in, cookie that scripts cannot read, ends on the server | Old cookie after sign-out, changed cookie, cookie without the second step → refused | 3.3.1, 3.3.3, 3.3.4, 7.2.3, 7.2.4, 7.4.1 | FR-53, NFR-17 |
| Another website acts in a clerk's name | Same-site cookie and a check of where the request comes from | Send an approval from another address → refused, nothing changes | 3.3.2, 3.5.1, 3.5.3 | NFR-20 |
| A reset link is misused | One use, 1 hour, never skips the second step, same answer whether or not the address exists | Use it twice; use it after 1 hour; reset the owner without the second step → refused | 6.4.1, 6.4.3, 6.5.1 | FR-54, NFR-17 |
| A harmful or huge file is uploaded | Size limits, content check, saved again as a new picture, original thrown away, never shown to the public | The four files of NFR-18 → refused or cleaned | 3.2.1, 3.4.4, 5.2.1, 5.2.2, 5.3.1, 5.3.2 | NFR-18 |
| Text in a name or note runs as code | Database questions with parameters, text shown as text, a strict content policy, safe spreadsheet files | Names like `<script>`, `'; drop table`, `=1+1` → shown as plain text everywhere, in spreadsheet files with an apostrophe in front | 1.2.1, 1.2.4, 1.2.10, 3.2.2, 3.4.3 | FR-50, NFR-20 |
| The browser sends its own price or state | The server works out price and state itself and ignores fields it did not ask for | Send amount 1.00, "approved", or a role → ignored or refused | 2.2.2, 2.3.1, 15.3.3 | FR-3, NFR-16 |
| Two requests race for one court hour | The database key on court and hour | GV-26 to GV-30 | 2.3.3, 2.3.4 | FR-6, NFR-5 |
| Someone holds every court, or floods the queue | Limits per person, per connection and per day of play; they last over a restart. Each connection waits in its own place for the work on its pictures | GV-22 and the limits table → the extra request is refused | 2.3.2, 2.4.1, 4.1.3, 15.3.4 | FR-8, NFR-19 |
| A false "email delivered" report | The signature and the time of each report are checked; the same report twice has one effect | Unsigned, changed and old reports → refused | 13.2.1 | FR-57 |
| The hosting company is broken into | Few secrets, sealed; the copy key is elsewhere; every secret can be replaced | Replace each secret on the test copy → old ones refused | 11.1.1, 13.3.1, 13.3.2 | NFR-21 |
| The database is attacked directly | Private network only, no default passwords; the app's own login cannot drop tables or change the log or invoices | Connect from the internet; change a log entry with the app's login → refused | 12.3.1, 13.2.2, 13.2.3, 16.4.2 | FR-36, FR-55, NFR-21 |
| Private data leaks through logs or error pages | Plain messages for people, no personal data in logs, no storing by browsers | Cause errors on purpose and search logs and pages for marked test data → nothing found | 13.4.2, 14.3.2, 16.2.5, 16.5.1 | NFR-16, NFR-27 |
| Someone listens in, or puts our page inside theirs | HTTPS only, strict transport header, no framing | Plain HTTP → sent to HTTPS; framing → blocked | 3.4.1, 3.4.5, 3.4.6, 12.1.1, 12.2.1 | NFR-20 |
| Somebody from one venue looks for data of another | A database for each venue; the address decides which one; passes are signed for one venue | An owner session, a private link and a download pass of one venue at the address of the other → refused, for every address of the app | 8.2.1, 8.2.2, 8.4.1 | NFR-32 |
| A part we use has a known flaw | Fixed versions, scan on every change and weekly, time limits for fixing | Add a part with a known flaw → the check stops it | 15.1.1, 15.1.2, 15.2.1 | NFR-22 |

### Where we differ from the standard on purpose

| Requirement v5.0.0 | What we do instead | Why |
|---|---|---|
| 6.2.10 No forced password changes | A new password every 30 days | The BIR form for registered systems asks for it (R-18). To balance it, passwords have at least 12 characters and common ones are refused. |
| 6.3.3 A second step for everyone | Only the owner has one | The owner's decision (A-47). Clerks cannot change accounts, prices, staff or tax details. |
| 5.4.3 A virus scanner for uploads | Every picture is opened and saved again, the original is thrown away | No uploaded file is ever kept or passed on. |

### Areas that were checked

| Area | Applies | Note |
|---|---|---|
| Owners, data and duties | yes | The owner is responsible for security and for incidents. Data and time limits are in "How long things are kept". |
| Sign-in, sessions, recovery | yes | FR-51 to FR-54, NFR-17 |
| Rights on every request | yes | FR-52, NFR-16. Several businesses are kept apart by a database for each: NFR-32. |
| Harmful input | yes | NFR-16, NFR-20 |
| AI features | no | The app has none. |
| Browser and connection | yes | NFR-20 |
| Uploads and downloads | yes | NFR-18, FR-50 |
| Messages from other services | yes | only delivery reports from Resend, FR-57 |
| Addresses typed by visitors that the server would open | no | The server only calls three fixed services: Resend, Cloudflare R2 and the watcher. |
| Abuse and safe failure | yes | FR-8, NFR-19 |
| Database, copies, hosting | yes | NFR-8 to NFR-10, NFR-21 |
| Secrets and parts from others | yes | NFR-21, NFR-22 |
| Noticing and reacting | yes | NFR-23, NFR-24, FR-55 |

### If something goes wrong

The owner leads. The written steps (NFR-31) are: switch off the accounts involved, replace the secrets, keep a copy of the log, find out whose data was touched, tell the National Privacy Commission and those people within 72 hours if it is serious, restore if needed, and write down what happened.

## Data in plain words

The full record, which the build follows, is `DATA.md`. In short:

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

### Expected volume in the first year

| List | How many | What that means |
|---|---|---|
| Bookings | about 60 a day, 22,000 a year | pages of 50, search opens on recent and coming days |
| Payments to check | up to 20 or so at 5 PM | one list, no pages needed |
| To settle | fewer than 50 open | one list |
| Activity log | about 200 entries a day | pages, filter by person, kind and day |
| Emails | about 130 a day, 4,000 a month | far below Resend's 50,000 a month |

### Connections to other services

| Service | What it gets | Who tries again if it fails |
|---|---|---|
| Resend | Address, name, booking details, invoice PDF. It keeps them for 30 days. | The app, for 3 days. Resend recognises a repeat for 24 hours. |
| Cloudflare R2 | Encrypted copies only. The key to open them is not there. | The app at the next hour; the watcher reports a missing copy |
| Computer in the Philippines | Encrypted copies, fetched from R2 | The computer the next night; the watcher reports a missing night |
| Outside watcher | "Alive" and "copy done" signals, no data | not needed |
| GitHub | The code, no data and no secrets | not needed |

## Technology and reuse

**In one sentence:** Rust with axum and sqlx, PostgreSQL 18, and React with shadcn on Railway, chosen by the owner so that the database itself protects the bookings, at about ₱2,900 a month, accepting a host without an uptime promise that had an eight-hour outage and a break-in in 2026.

The record with four options, eight weighted questions and 47 sources is `stack/stack-decision.md`. The research recommended the same app on DigitalOcean; the owner chose Railway with safeguards (A-83, A-92).

**Accepted downsides:** no uptime promise; an outage of all of Railway can last longer than 4 hours; axum and sqlx bring breaking releases; builds are slower because every database question is checked. Each one has a safeguard and a "look again when" line in the record.

Solved problems use existing free packages. Own code is only for the rules of this venue. The first three rows are fixed by the record. The others are the expected choice; the build may swap one for another common free package.

| Need | Package | Version line |
|---|---|---|
| Web server | axum, tokio, tower-http | 0.8, 1, 0.7 |
| Database questions checked before release, database changes | sqlx | 0.9 |
| Database | PostgreSQL, 18.7 or newer | 18 |
| Staff sessions and sign-in | tower-sessions with the sqlx store, axum-login, argon2, totp-rs | 0.15, 0.16, 0.19, 0.6, 6 |
| Checking input | garde on the server, zod in the browser | 0.23, 4 |
| Limits per connection | tower_governor | 0.8 |
| Money and time | rust_decimal, jiff with jiff-sqlx | 1.43, 1.1, 1.0 |
| Invoice as PDF, QR codes | typst with typst-pdf, qrcode | 0.15, 0.15 |
| Pictures | image | 0.25 |
| Email | resend-rs | 0.43 |
| Encrypted copies outside | age, object_store | 0.13, 0.14 |
| Screens | React, Vite, Tailwind, shadcn, TanStack Query, React Router | 19, 8, 4, 4, 5, 8 |
| Tests | Vitest, Playwright | 5, 1.66 |

One warning from a test on 30 December 2026 with invented receipts: the usual picture fingerprint of 64 points cannot tell two receipts of the same wallet apart. For half of all pairs it saw no difference. A finer comparison on a grid of 128 by 277 cells could: the same picture saved again differed in at most 10 cells, two different receipts in at least 39. A copy made very small was not recognised. Real receipts still have to be tried. Details are in `evidence/picture-fingerprint.md`.

## Constraints

**Law and tax**

- Paper invoices alone are legal until 30 April 2027 for a business of this size. From 1 May 2027 online sales need emailed invoices (A-73).
- The order is: working app on the test copy, certificate (about 3 working days), permit (about 20 working days), first emailed invoice (A-62). The BIR has not said when its permit site opens.
- The papers name the hosting company. Moving it, or changing the invoice part in a major way, means filing again (A-78).
- Tax records need a copy in the Philippines (A-77).
- The privacy commission asks for a notarized exemption form while fewer than 1,000 people's ID numbers are stored, and for registration from then on (rule R-37, from a secondary source).
- This document is not legal or tax advice. The accountant answers eight questions before the first emailed invoice (A-50); they are in `accountant-questions.pdf`.

**Fixed by the owner**

- Rust, Vite, shadcn and Tailwind; Railway, PostgreSQL and Resend (A-40, A-41, A-92).
- ₱1,500 to ₱5,000 a month (A-66), opening around February 2027 (A-4), one person maintains it (A-53), five years of use (A-79).
- Free licences that never force the owner to publish code (A-80).

**What only the owner can provide**

| When | What |
|---|---|
| Before the test copy goes online | The web address, accounts at Railway, Resend, Cloudflare and GitHub in the owner's name |
| Before opening | Courts, opening hours, prices, payment accounts with their QR pictures, venue photos, names and emails of staff |
| Before opening | BIR registration details, a copy of the certificate of registration, paper invoice booklets with authority to print |
| Before the first emailed invoice | The accountant's answers, certificate number, permit number, number range |
| Before opening | A computer in the Philippines that is on at night, and two safe places for the key that opens the copies |

## Assumptions

Every assumption in `client-review.md` was put in front of the owner. One waits on purpose: how the BIR will class the app (A-58). The accountant answers it before filing, and the app is built the same way for both answers.

Two answers from the accountant would change numbers, not the design: whether records stay 5 or 10 years (question 7), and which date an invoice carries (question 3). Both are settings in one place.

One accepted risk: from a senior, staff take only the senior citizen card (A-120). The government's text also allows another government ID with name, photo, birth date and nationality. A senior who is refused could complain, and refusing the discount is punishable (rule R-30).

## Out of scope for release one

| Not included | Priority | What people do instead |
|---|---|---|
| Paddle and ball rental | Won't | Sold at the counter outside the app |
| Open play, lessons, tournaments, memberships, a shop | Won't | Staff block the courts for an event |
| Player accounts | Won't | Private link, or staff look the booking up |
| Deposits and part payments | Won't | Full amount only |
| Half-hour starts | Won't | Whole hours |
| Players moving or cancelling by themselves | Won't | Staff do it when the venue closed the court |
| Automatic payment checking with GCash, Maya or a bank | Won't | A clerk checks the wallet |
| SMS, Viber, Messenger | Won't | Email, and the phone for urgent cases |
| Working without internet | Won't | Paper, entered later |
| Accounting books | Won't | The bookkeeper uses the sales list |
| A page where venues sign up and pay by themselves, and numbers over all venues together | Won't | The person who looks after the app adds each venue on a page (FR-64) |
| Import from an older system | Won't | There is none |
| Prices per court | Won't | One price list for all courts |

## Traceability

64 functional and 32 non-functional requirements, 57 exact examples, 11 stories, 16 scenarios, 130 decisions.

| Kind | Must | Should | Said by the owner | From rules and similar venues | Proposed and accepted |
|---|---|---|---|---|---|
| Functional | 58 | 6 | 21 | 13 | 30 |
| Non-functional | 31 | 1 | 10 | 3 | 19 |
| Together | 89 | 7 | 31 | 16 | 49 |

A requirement can belong to more than one group of build tests:

| Group of build tests | Functional | Non-functional | Examples |
|---|---|---|---|
| logic | 38 | 0 | 57 |
| functional | 64 | 0 |  |
| ux | 10 | 5 |  |
| devops | 0 | 6 |  |
| monitoring | 0 | 4 |  |
| hardening | 10 | 11 |  |
| data | 0 | 10 |  |

### From scenario to requirement

| Scenario | Functional | Non-functional |
|---|---|---|
| SC-1 Ana books tonight's court | FR-1, FR-2, FR-3, FR-4, FR-5, FR-6, FR-9, FR-10, FR-12, FR-14, FR-18, FR-34, FR-37, FR-56 | NFR-1, NFR-2, NFR-4, NFR-5, NFR-12, NFR-13, NFR-14, NFR-15 |
| SC-2 The hold runs out | FR-7, FR-11, FR-12, FR-22 | NFR-15 |
| SC-3 Ben clears the queue | FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-21, FR-28, FR-55, FR-57 | NFR-3, NFR-5, NFR-12, NFR-13, NFR-14 |
| SC-4 Walk-ins | FR-6, FR-23, FR-24 | NFR-5 |
| SC-5 At the door | FR-25, FR-26, FR-27, FR-29 | NFR-14, NFR-15 |
| SC-6 Fixing a mistake | FR-31, FR-33, FR-36, FR-55 | none |
| SC-7 Carla's first day | FR-43, FR-44, FR-45, FR-46, FR-47, FR-59 | none |
| SC-8 Closing the day and the month | FR-40, FR-41, FR-48, FR-49, FR-50 | NFR-3 |
| SC-9 Something breaks | FR-30, FR-39, FR-57, FR-58, FR-59 | NFR-6, NFR-7, NFR-8, NFR-9, NFR-10, NFR-21, NFR-22, NFR-24, NFR-25, NFR-26, NFR-27, NFR-28, NFR-29, NFR-30, NFR-31 |
| SC-10 A clerk joins, forgets a password, leaves | FR-51, FR-52, FR-53, FR-54 | NFR-17 |
| SC-11 Someone pokes around | FR-8, FR-46, FR-52, FR-60 | NFR-16, NFR-17, NFR-18, NFR-19, NFR-20, NFR-21, NFR-23 |
| SC-12 Closing the service | FR-60, FR-61, FR-62 | NFR-11, NFR-22, NFR-23, NFR-31 |
| SC-13 A senior books | FR-13, FR-26 | none |
| SC-14 Getting the BIR approvals | FR-34, FR-35, FR-37, FR-38, FR-42, FR-55 | NFR-23 |
| SC-15 Rain closes the courts | FR-22, FR-24, FR-32, FR-33, FR-56 | none |
| SC-16 A second venue joins | FR-63, FR-64, FR-65 | NFR-32 |

### From story to requirement

| Story | Requirements |
|---|---|
| US-1 Book and pay from the phone | FR-1, FR-2, FR-3, FR-4, FR-5, FR-6, FR-7, FR-9, FR-10 |
| US-2 Know where the payment stands | FR-11, FR-12, FR-28, FR-56, FR-57 |
| US-3 Check payments in order | FR-15, FR-16, FR-17, FR-18, FR-19, FR-20, FR-21 |
| US-4 Walk-ins without a clash | FR-6, FR-23, FR-24 |
| US-5 Scan at the door | FR-25, FR-27, FR-29 |
| US-6 See who did what, and fix it | FR-22, FR-31, FR-32, FR-33, FR-49, FR-51, FR-52, FR-53, FR-54, FR-55 |
| US-7 Set up the venue | FR-43, FR-44, FR-45, FR-46, FR-47 |
| US-8 A proper invoice every time | FR-14, FR-34, FR-35, FR-36, FR-37, FR-38, FR-39, FR-40, FR-41, FR-42, FR-48, FR-50 |
| US-9 Hear about trouble, get records back | FR-8, NFR-16, FR-30, FR-58, FR-59, FR-60, FR-61, FR-62 |
| US-10 The right price with a legal discount | FR-13, FR-26 |
| US-11 Look after several venues at once | FR-63, FR-64, FR-65, NFR-32 |

### From decision to requirement

| Decision | Answered in |
|---|---|
| A-1 | FR-44 |
| A-2 | Overview, Out of scope |
| A-3 | FR-40, FR-49, NFR-5 |
| A-4 | FR-37 |
| A-5 | FR-4 |
| A-6 | FR-31, FR-44, FR-46, FR-52 |
| A-7 | FR-51 |
| A-8 | FR-12, NFR-16 |
| A-9 | FR-5, FR-7, FR-59 |
| A-10 | FR-5, NFR-5 |
| A-11 | FR-10 |
| A-12 | FR-18, FR-56 |
| A-13 | FR-11, FR-22 |
| A-14 | FR-9, FR-18 |
| A-15 | FR-17, FR-20 |
| A-16 | FR-19 |
| A-17 | FR-6, FR-23, NFR-5 |
| A-18 | FR-1, FR-2, FR-43, FR-44 |
| A-19 | FR-3, FR-45 |
| A-20 | FR-3, FR-22, FR-24, FR-32, FR-33 |
| A-21 | FR-15 |
| A-22 | FR-8, NFR-19 |
| A-23 | FR-6, FR-24 |
| A-24 | FR-12, FR-25 |
| A-25 | FR-34 |
| A-26 | FR-34, FR-35, FR-38 |
| A-27 | FR-34 |
| A-28 | FR-13 |
| A-29 | NFR-4, NFR-12 |
| A-30 | FR-56, NFR-15 |
| A-31 | FR-1, FR-16, FR-47, NFR-14 |
| A-32 | FR-30, FR-39 |
| A-33 | NFR-13 |
| A-34 | FR-13, FR-60, NFR-27 |
| A-35 | FR-61, NFR-10 |
| A-36 | FR-43, FR-59 |
| A-37 | FR-41, FR-48, FR-50 |
| A-38 | FR-56 |
| A-39 | FR-9, FR-46 |
| A-40 | Constraints, Technology and reuse |
| A-41 | Constraints, Technology and reuse |
| A-42 | NFR-28 |
| A-43 | NFR-1, NFR-2, NFR-3, NFR-4 |
| A-44 | Constraints, what the owner provides |
| A-45 | NFR-7, NFR-28, NFR-29 |
| A-46 | NFR-16, NFR-18, NFR-20 |
| A-47 | FR-46, FR-53, NFR-17, NFR-20 |
| A-48 | FR-16, FR-18 |
| A-49 | FR-4, FR-60, NFR-11, NFR-23 |
| A-50 | FR-41 |
| A-51 | NFR-6, NFR-8 |
| A-52 | NFR-24, NFR-25, NFR-26 |
| A-53 | NFR-7, NFR-29, NFR-31 |
| A-54 | FR-62 |
| A-55 | FR-43, FR-47 |
| A-56 | FR-31, FR-36, FR-39 |
| A-57 | FR-34 |
| A-58 | FR-42, Assumptions (waits for the accountant) |
| A-59 | FR-13, FR-26 |
| A-60 | FR-34 |
| A-61 | Out of scope |
| A-62 | FR-37, FR-38, FR-42 |
| A-63 | FR-35, FR-41, FR-42 |
| A-64 | FR-53, FR-54, NFR-17 |
| A-65 | FR-41 |
| A-66 | NFR-30 |
| A-67 | FR-45 |
| A-68 | FR-37, FR-40 |
| A-70 | FR-32, FR-33 |
| A-71 | FR-29 |
| A-72 | FR-62, NFR-31 |
| A-73 | FR-38, NFR-23 |
| A-74 | FR-55 |
| A-75 | FR-1, FR-9 |
| A-76 | FR-47, NFR-14 |
| A-77 | NFR-9, NFR-10 |
| A-78 | NFR-23 |
| A-79 | NFR-22, NFR-31 |
| A-80 | NFR-22 |
| A-81 | NFR-30 |
| A-82 | NFR-31 |
| A-83 | FR-30, FR-58, NFR-8, NFR-9, NFR-21, NFR-24 |
| A-84 | `stack/stack-decision.md` |
| A-85 | FR-2 |
| A-86 | FR-45 |
| A-87 | FR-28, FR-57 |
| A-88 | FR-21 |
| A-89 | FR-27, NFR-3 |
| A-90 | FR-14 |
| A-91 | FR-51, FR-53, FR-54, NFR-17 |
| A-92 | Technology and reuse |
| A-93 | FR-2 |
| A-94 | FR-45 |
| A-95 | FR-23 |
| A-96 | FR-8, NFR-19 |
| A-97 | FR-11 |
| A-98 | FR-16, FR-18, FR-19, FR-22 |
| A-99 | FR-32, FR-33 |
| A-100 | FR-19, FR-31 |
| A-101 | FR-23, FR-26 |
| A-102 | FR-23 |
| A-103 | FR-14, FR-36 |
| A-104 | FR-61, NFR-11 |
| A-105 | FR-60, NFR-10, NFR-11 |
| A-106 | FR-46, FR-54, NFR-17 |
| A-107 | FR-52 |
| A-108 | NFR-2, NFR-4 |
| A-109 | NFR-8, NFR-25 |
| A-110 | NFR-12, NFR-13 |
| A-111 | FR-12, FR-15, FR-30 |
| A-112 | FR-56, FR-58 |
| A-113 | NFR-27 |
| A-114 | NFR-22, NFR-28, NFR-29 |
| A-115 | NFR-8 |
| A-116 | FR-21, FR-49 |
| A-117 | FR-3, FR-34 |
| A-118 | FR-24, FR-25, FR-29 |
| A-119 | FR-44 |
| A-120 | FR-26 |
| A-121 | FR-8 |
| A-122 | FR-26 |
| A-123 | FR-50 |
| A-124 | NFR-9 |
| A-125 | FR-28 |
| A-126 | FR-41, NFR-17 |
| A-127 | FR-63, NFR-32 |
| A-128 | FR-63 |
| A-129 | FR-64 |
| A-130 | FR-63 |
| A-131 | FR-63 |
| A-132 | FR-43, FR-64 |
| A-133 | FR-65, NFR-17 |
| A-134 | FR-64 |
| A-135 | FR-8 |
| A-136 | FR-8, FR-11 |
| A-137 | FR-64 |
| A-138 | FR-8, NFR-19 |
| A-139 | FR-57 |
| A-140 | FR-62 |

## Provenance and checklist

Source: `client-review.md`, revision 22, with 133 decisions: 120 confirmed by the owner, 6 left to Forge by the owner, 6 decided for the owner after they asked for several venues, 1 waiting for the accountant on purpose, 0 open.

Final approval: 30 December 2026, by the owner, with the answer to A-120 given in the same dialog. Revision 17 changes only the look, which the owner chose. The owner saw the new drawings and started the build on 31 December 2026 without asking for a change. Revision 18 holds six answers to questions from the build. The owner left them to Forge on 31 December 2026 ("Decide it for me") and can change each one.

| Basis | Meaning | Requirements |
|---|---|---|
| stated | The owner said it | FR-3, FR-5, NFR-5, FR-6, NFR-6, FR-7, FR-8, NFR-8, FR-9, FR-10, NFR-14, FR-15, FR-17, FR-18, NFR-21, FR-23, FR-24, NFR-24, FR-25, NFR-28, NFR-30, NFR-31, FR-34, FR-45, FR-49, FR-55, FR-56, FR-59, FR-61, FR-63, FR-64, FR-65, NFR-32 |
| derived-domain | Came from tax, privacy or consumer rules, or from similar venues, and was confirmed | NFR-10, NFR-11, FR-13, FR-14, NFR-23, FR-26, FR-35, FR-36, FR-37, FR-38, FR-39, FR-41, FR-42, FR-47, FR-54, FR-60 |
| default-confirmed | Was proposed and accepted | FR-1, NFR-1, FR-2, NFR-2, NFR-3, FR-4, NFR-4, NFR-7, NFR-9, FR-11, FR-12, NFR-12, NFR-13, NFR-15, FR-16, NFR-16, NFR-17, NFR-18, FR-19, NFR-19, FR-20, NFR-20, FR-21, FR-22, NFR-22, NFR-25, NFR-26, FR-27, NFR-27, FR-28, FR-29, NFR-29, FR-30, FR-31, FR-32, FR-33, FR-40, FR-43, FR-44, FR-46, FR-48, FR-50, FR-51, FR-52, FR-53, FR-57, FR-58, FR-62 |

### The things clients assume

Each item was decided in the client review.

| Item | Decision | Where |
|---|---|---|
| Sign-in, password reset, automatic sign-out | in | FR-53, FR-54 |
| Roles and rights | in | FR-52 |
| A way to correct every action | in | FR-16, FR-19, FR-24, FR-25, FR-28, FR-29, FR-31, FR-32, FR-33, FR-36 |
| Search and filter on lists | in | FR-27, FR-55 |
| Downloads and prints | in | FR-41, FR-42, FR-50, FR-62 |
| Receipts and messages when money moves | in | FR-34, FR-37, FR-56 |
| Record of who did what | in | FR-55 |
| Backup and restore | in | NFR-8, NFR-9, NFR-10 |
| Import from an old system | not needed: the venue has not opened yet | A-36 |
| First use and empty pages | in | FR-43, NFR-15 |
| Working without internet | out: paper, entered later | A-32, FR-39 |
| Poor connection | in | FR-10, FR-30 |
| Time zone, money format, language | in | A-30, NFR-15 |
| Page and file size limits | in | NFR-3, NFR-18 |
| Someone new starts | in | FR-51 |
| Someone leaves | in | FR-51 |
| Player accounts | out: guests with a private link | A-5, A-8 |
| Sample data | out: a new system is empty | FR-59 |

### Life cycle

| Area | Decided in |
|---|---|
| Purpose, scope, budget | A-1 to A-4, A-66 |
| People and access | A-5 to A-8, A-74, A-91, A-107 |
| Journeys and rules | A-9 to A-24, A-67, A-70, A-71, A-85, A-86, A-88, A-89, A-93 to A-103, A-116, A-118, A-119 |
| Tax and invoices | A-25 to A-28, A-55 to A-65, A-68, A-73, A-90, A-117 |
| Experience and accessibility | A-29 to A-33, A-75, A-76, A-110, A-111 |
| Data and its lifetime | A-34 to A-37, A-104, A-105 |
| Connections and limits | A-38 to A-41, A-81, A-87, A-112 |
| Testing and acceptance | A-42, A-43, A-108 |
| Where it runs, updates, undo | A-44, A-45, A-77 to A-80, A-84, A-92, A-114 |
| Security and misuse | A-46 to A-48, A-106, A-107, section "Security and privacy" |
| Privacy and compliance | A-49, A-50, A-62, A-73, A-78, NFR-23 |
| Reliability and recovery | A-51, A-83, A-109, A-115 |
| Monitoring and support | A-52, A-113, NFR-24 to NFR-27 |
| Maintenance and handover | A-53, A-72, A-79, A-82, NFR-31 |
| Leaving | A-54, FR-62 |
