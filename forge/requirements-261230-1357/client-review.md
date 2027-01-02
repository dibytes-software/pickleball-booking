# Client review — pickleball court booking

Revision: 23 · 2027-01-02 · Status: APPROVED by the owner up to revision 17; the six answers of revision 18 were decided for the owner, at their request; in revision 19 the owner asked for several venues, and how that works was decided for them; in revision 20 the owner wanted them to be set up on pages and not with commands; in revision 23 the owner asked for all open issues to be fixed, and what that changes was decided for them
Approval: 30 December 2026, by the owner, with the answer to A-120 given in the same dialog. Revision 17 changes only the look, which the owner chose. The owner saw the new drawings and started the build on 31 December 2026 without asking for a change. Revision 18 holds six answers to questions from the build. The owner left them to Forge on 31 December 2026 ("Decide it for me") and can change each one.

Names (Ana, Ben, Carla) and the ₱400 price are invented examples, not facts about your venue.

## 1. What I think you want to build

**You said** (from the brief)
- A new booking holds the slot for about 15 minutes while the player pays by GCash, Maya or bank and uploads proof. Unpaid holds expire on their own.
- The player gets an acknowledgment email on submission, then a confirmation with a QR code once the clerk approves.
- The clerk sees pending payments oldest first, with warnings for reused reference numbers or screenshots, and a log of who approved what.
- The database itself blocks double bookings, including walk-ins the clerk enters.
- The emailed receipt must meet BIR invoicing rules.
- Built in Rust, with Vite, shadcn and Tailwind.

**You decided** (rev 3 to 17)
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

### Whose goals

| What the owner wants | What the people using it all day want |
|---|---|
| No double bookings, no fake or reused payments | Ben (clerk): clear the queue fast, without re-typing anything |
| A record of who approved what | Ben: not be blamed for something he did not do |
| Receipts the BIR accepts | Ana (player): book and pay in a few minutes on a phone |
| Few running costs | Ana: know at once whether the court is hers |

Possible conflict: strict checks protect the owner but slow Ben down when many players pay at 5 PM. See A-15 and A-21.

## 2. What I am assuming, and what I do not know

States: open · confirmed · excluded · not-applicable · deferred

### Purpose, scope and feasibility
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-1 | This is for one venue that you run, with several courts. Replaced by A-127 in revision 19. | Several branches need separate calendars, staff and tax details. Selling it to other venues is a much bigger product with extra BIR duties. | Forge guess | confirmed (owner, rev 3) | US-1, SC-1 |
| A-2 | First release: online court booking, payment review, walk-ins, door check-in and invoices. No rental, open play, memberships, lessons or tournaments. | Extra features cost time before launch. | owner | confirmed (owner, rev 9) | all |
| A-3 | Ninety days after opening, success means: no court sold twice; nine out of ten payments checked within 10 minutes in opening hours; no paid booking without a valid invoice at month end; more than half of bookings made by players online. The app shows you these four numbers. | I could build the wrong thing well. | owner | confirmed (owner, rev 13) | SC-3, SC-8 |
| A-4 | You want to open in 1–2 months, so around February 2027. | Release one must stay small, and paper invoices must work on opening day. | owner | confirmed (owner, rev 4) | SC-7, SC-14 |
| A-127 | One installation serves many venues. Each has its own web address and its own database, with the same tables. What exists today stays as it is, as the first venue. | With all venues in one database, a single forgotten condition in one of 466 questions would show one venue the players of another. | owner ("make this multitenant"); the way: Forge | decided for the owner (rev 19) | SC-16 |
| A-128 | Each venue is its own seller towards the BIR: its own TIN, certificate, permit and invoice numbers, and its own owner. Nobody sees numbers over all venues together. | A venue of another company cannot use your permit. | Forge proposal, for the accountant to check | decided for the owner (rev 19) | SC-14, SC-16 |
| A-129 | You add a venue on a page of the app, never with a command. It opens without a restart. Venues do not sign up or pay you by themselves. Changed in revision 20; before, it was one command. | Setting up a venue for a client is daily work, not work for a programmer. | owner ("remove all commands to setup a venue, we need to do it in ui") | confirmed (owner, rev 20) | SC-16 |
| A-130 | All venues send emails from one address, each under its own name, and answers go to the venue. They share one hosting bill, one storage with a folder for each, and one key for the copies, which you keep. | A mail domain and a storage for each venue cost money and time each time. | Forge proposal | decided for the owner (rev 19) | SC-9, SC-16 |
| A-131 | One alarm stands for all venues. The log says which one it is. Running several venues may cost more than one; 10 fit into what is set up today. | Alarms for each venue would be set up by hand each time. | Forge proposal | decided for the owner (rev 19) | SC-9, SC-16 |
| A-132 | As long as your own courts are not open for booking, the start page of your address leads to setting up a venue. At the address of another venue it says that this venue is being set up, and its owner can go on from there. | "Booking is not open yet" helps nobody who wants to begin. | owner ("It should be used to setup venue for client") | confirmed (owner, rev 20) | SC-7, SC-16 |
| A-133 | The very first account is made on a page that asks for a setup code from the settings at Railway. The same page lets the only owner back in. Whoever looks after other venues needs the code from the authenticator app, also while their own venue is not open. | Without a code, the first stranger to find the page would own everything. | Forge proposal | decided for the owner (rev 20) | SC-16 |
| A-134 | There is room for 10 venues, yours included. Their databases are made in advance, so the running app never gets the right to make or delete one. More room needs a change of the database. | An app with that right could change the invoices of every venue if somebody broke in. | Forge proposal | replaced by A-137 (rev 23) | SC-16 |
| A-137 | There is room for as many venues as the database has connections for: 61 at Railway. It was tried out with 30. 9 databases wait in advance, and each deploy fills them up again. Before, there was room for 10. | The app now asks the database how many connections it takes, and shares them out so that they are always enough. | Forge, asked by the owner to fix all issues | decided for the owner (rev 23) | SC-16 |
| A-66 | Running the app may cost ₱1,500–5,000 a month. | Decides hosting and spare copies. | owner | confirmed (owner, rev 6) | SC-9 |

### People and access
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-5 | Players book as guests with name, email and mobile number. No account, no password. | Accounts add a step before every first booking. | Forge proposal | confirmed (owner, rev 7) | US-1, SC-1 |
| A-6 | Two kinds of staff: clerk and owner. Only the owner changes prices, courts, staff and tax details, and reverses an approval. | Decides who can move money-related records. | Forge proposal | confirmed (owner, rev 8) | US-6, US-7 |
| A-7 | Every staff member has their own login. The owner adds people and switches them off. | A shared login makes "who approved what" worthless. | needed by the brief's approval log | confirmed (owner, rev 8) | US-6, SC-10 |
| A-74 | Every approval, rejection, refund, price change and staff change is logged with name and time. Nobody can change or delete a log entry, not even the owner. | "Who approved what" is worthless if it can be edited. | brief + owner | confirmed (owner, rev 8) | US-6, SC-3, SC-6 |
| A-91 | A new staff member gets an email link and sets their own password. A forgotten password is reset the same way; the owner also needs the second step or a saved backup code. Staff are signed out after 12 hours, or after 1 hour without use. | Someone will forget a password on a busy evening. | Forge proposal | confirmed (owner, rev 13) | SC-10 |
| A-8 | Players return to a booking through a private link, not a login. | Anyone holding the link can see that one booking. | Forge proposal | confirmed (owner, rev 7) | US-2, SC-11 |
| A-106 | Five wrong passwords lock an account for 15 minutes. Passwords have at least 12 characters. A reset link works for 1 hour, an invitation for 3 days. Changing payment accounts, staff or tax details asks you for the second step again. Clerks have no second step; the security standard I follow suggests one for everybody, you chose it for the owner only (A-47). | Guessing a password must not pay off. | rule R-18 + Forge proposal | confirmed (owner, rev 16) | SC-10, SC-11 |
| A-107 | Clerks see the history of one booking. Only the owner sees the whole log, downloads files and opens the discount list. | The discount list holds ID numbers, and a download can leave the building. | Forge proposal | confirmed (owner, rev 16) | SC-10, SC-11 |
| A-126 | The list of discount sales asks for a fresh code, like "Download everything". | It holds names with ID numbers. Somebody at your open computer could otherwise take it along. | Forge, asked by the owner to decide | decided for the owner (rev 18) | SC-8, SC-11 |

### Journeys and business rules
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-9 | A new booking holds the slot about 15 minutes; unpaid holds expire on their own. | — | brief | confirmed (brief) | SC-1, SC-2 |
| A-10 | The 15 minutes start when the player submits name and email, before paying. | A later start leaves the slot open to others while someone is paying. | Forge proposal | confirmed (owner, rev 7) | SC-1 |
| A-11 | Uploading proof stops the clock. The slot stays blocked until a clerk decides. | If the clock kept running, a paid player could lose the court while waiting for you. | Forge proposal | confirmed (owner, rev 7) | SC-1, SC-3 |
| A-12 | "Submission" means submitting the proof. That is when the acknowledgment email goes out. | It could also have meant submitting the booking. | brief + owner | confirmed (owner, rev 7) | SC-1 |
| A-13 | Paid too late: the player can still upload. If the slot is free it is theirs again; if not, the clerk sees "Paid, slot gone" and refunds or moves them. | Someone's money is with you and they have no court. | Forge proposal | confirmed (owner, rev 5) | SC-2 |
| A-14 | The player pays the full, exact amount. No deposits or part payments. | Deposits need balances and a second payment. | Forge proposal | confirmed (owner, rev 7) | SC-3 |
| A-15 | Reused reference numbers and screenshots are warnings. The clerk can still approve, but must write why. | Automatic refusal would block honest mistakes. | "flags" in the brief | confirmed (owner, rev 7) | SC-3 |
| A-16 | The clerk can reject with a reason. That frees the slot and emails the player. | Players need to know what to do next. | Forge proposal | confirmed (owner, rev 7) | SC-3 |
| A-17 | Walk-ins are confirmed on the spot, paid by cash or e-wallet, with no proof upload. | Otherwise walk-ins would sit in the queue. | Forge proposal | confirmed (owner, rev 7) | SC-4 |
| A-18 | Bookings are whole hours starting on the hour, one or more in a row. You fill in the courts and opening hours yourself. | Half-hour starts would change the calendar and prices. | owner | confirmed (owner, rev 4) | SC-1, SC-7 |
| A-19 | Prices depend on the time of day and on weekday or weekend. You set the amounts. A booking adds up hour by hour: 3–5 PM at ₱300 and ₱400 costs ₱700. | Sets every total. | owner; the hour-by-hour sum is my reading | confirmed (owner, rev 4) | SC-1, SC-7 |
| A-85 | Players can book up to 30 days ahead, and until the hour starts. One booking is at most 4 hours in a row. | Without limits, one person could take a whole month or a whole day. | Forge proposal | confirmed (owner, rev 13) | SC-1, SC-11 |
| A-86 | When you change a price, bookings already made keep the old one. | Otherwise a paid booking could suddenly be short. | Forge proposal | confirmed (owner, rev 13) | SC-7 |
| A-67 | On a public holiday the weekend price applies, but only if you mark that date. | Holidays move every year, so the app should not guess. | Forge proposal | confirmed (owner, rev 9) | SC-7 |
| A-20 | A paid booking is not refunded or moved when the player cannot come. If you close the court, the player picks a new time or their money back. The player sees this rule before paying. | Players will ask on day one. | owner | confirmed (owner, rev 5) | SC-1, SC-6, SC-15 |
| A-70 | Only staff move or refund a booking. A refund is sent by hand from your wallet, then recorded with its reference number. | A self-service button would move money without a person checking. | Forge proposal | confirmed (owner, rev 8) | SC-6, SC-15 |
| A-71 | A player who does not show up keeps the booking until it ends. Staff may mark "did not come". No other penalty. | The court is paid for. | Forge proposal | confirmed (owner, rev 13) | SC-5 |
| A-21 | A proof is marked urgent when it has waited more than 10 minutes, or when play starts within the hour. Nothing is approved automatically. | A paid player could arrive with an unapproved booking. | owner | confirmed (owner, rev 9) | SC-3 |
| A-88 | When a payment has waited 30 minutes, you get an email, in case nobody is at the counter. | A busy or absent clerk would leave paid players waiting. | Forge proposal | confirmed (owner, rev 13) | SC-3 |
| A-89 | Staff find a booking by name, mobile, booking code or reference number. | People forget their phone or their code. | Forge proposal | confirmed (owner, rev 13) | SC-5 |
| A-22 | One person can have at most 2 unpaid holds at a time. | One prankster could block the whole evening. | owner | confirmed (owner, rev 7) | SC-11 |
| A-23 | Staff can also block a court for repairs or a private event, using the same calendar. | Otherwise people book a closed court. | Forge proposal | confirmed (owner, rev 7) | SC-4 |
| A-24 | The QR code is for check-in at the door and counts once. | Decides whether staff need a scanner page. | "QR code" in the brief | confirmed (owner, rev 7) | SC-5 |
| A-93 | One booking is one court on one day. Two courts, or hours past midnight, are two bookings. | Keeps every QR code and every invoice simple. | Forge proposal | confirmed (owner, rev 16) | SC-1, SC-4 |
| A-94 | Every court costs the same. The weekend is Saturday and Sunday. | A price per court would need a second price list. | Forge proposal | confirmed (owner, rev 16) | SC-7 |
| A-95 | Online, an hour can be booked until it starts. At the counter, staff can still sell the hour that is already running, at the full price. | People walk in at ten past. | Forge proposal | confirmed (owner, rev 16) | SC-1, SC-4 |
| A-96 | "One person" in A-22 means the same email or the same mobile number. On top of that, one internet connection can have 6 unpaid holds, and make 10 new holds in 10 minutes. You can change these numbers. | Anyone can invent more email addresses. But phones on mobile data can share one connection, so a real player could be refused on a very busy evening. | Forge proposal | confirmed (owner, rev 16) | SC-11 |
| A-121 | At most 8 court hours of one person, and 24 of one internet connection, can wait for payment or for your clerk at a time. After that the app asks them to wait for the check or to ask at the desk. | A made-up proof ends the 15 minutes, so one prankster could have taken a whole day. A real group with more than 8 hours has to wait for your clerk in between. | Forge, asked by the owner to decide | decided for the owner (rev 18) | SC-11 |
| A-135 | Everybody together can have three quarters of the court hours of one day waiting for payment or for your clerk. With 5 courts for 17 hours that is 63 of 85. After that players read: choose another day, try again later, or ask at the desk. | One prankster with many phones could still have taken a whole day with made-up proofs. On a normal day nobody will notice, because each payment that your clerk checks makes room. It does not stop somebody who wants to annoy: whoever takes three quarters of a day sends the players to the desk for as long as they go on. | Forge, asked by the owner to fix all issues | decided for the owner (rev 23) | SC-11 |
| A-136 | A proof that comes after the 15 minutes counts like a new hold. If the person already has 8 hours waiting, or the day is full, the player does not get the court back. Her money goes on the "To settle" list as "Paid, slot gone". Only an internet connection with 24 hours waiting is asked to send it again later. | Somebody could use up your player's 8 hours with her email address. Then she must not be turned away with money that she has already paid. | Forge, asked by the owner to fix all issues | decided for the owner (rev 23) | SC-2, SC-11 |
| A-138 | While a booking waits for payment or for your clerk, the app keeps a mark of the internet connection it came from. Nobody can read the address from it without the secret key of the app. It is deleted when nothing waits any more. The same kind of mark is kept for a day for a wrong sign-in with an email that nobody has. | Before, this was only in the memory of the app, and each restart forgot it. Then the limits began at zero again. | Forge, asked by the owner to fix all issues | decided for the owner (rev 23) | SC-11 |
| A-139 | When the mail service did not answer for a whole day, the app asks it whether an email went out already before it sends the email again. If it may not ask, or gets no answer for 4 hours, it sends. | Two emails are better than no invoice. With the safer kind of key, which can only send, a second email stays possible in this rare case. | Forge, asked by the owner to fix all issues | decided for the owner (rev 23) | SC-3, SC-9 |
| A-140 | "Download everything" no longer holds private links or passwords. After loading it somewhere else, each member of staff sets a new password. Once you have made a storage only for downloads, large files come from there. They lie there unencrypted for 4 to 5 hours. | A lost download must not open bookings or accounts. | Forge, asked by the owner to fix all issues | decided for the owner (rev 23) | SC-12 |
| A-97 | If proof arrives after play has started, it counts as "Paid, slot gone", even when the court is empty. | Nobody can use an hour that is partly over. | Forge proposal | confirmed (owner, rev 16) | SC-2 |
| A-98 | The clerk confirms the amount that arrived. Too little: it cannot be approved, and the money goes on the "To settle" list. Too much: it is approved, and the extra goes on that list. The clerk may correct a mistyped reference number; the log keeps both. Reasons for a rejection: money did not arrive, wrong amount, number not found, used before, or other with a note. | Wrong amounts will happen, and nobody should have to guess where the money went. | Forge proposal | confirmed (owner, rev 16) | SC-3 |
| A-99 | If only part of a booking is lost, only the lost hours are refunded or moved. A moved booking keeps its price and its number of hours, even if the new hour costs more or less. | You closed the court, so the player should not pay more. | Forge proposal | confirmed (owner, rev 16) | SC-15 |
| A-100 | When you reverse an approval, the payment goes back to the queue, the court stays taken, the QR code stops working, a credit memo cancels the invoice, and the player is told. A walk-in entered by mistake is corrected the same way. Clerks can take back a wrong rejection themselves. | Every action needs a way back. | Forge proposal | confirmed (owner, rev 16) | SC-3, SC-6 |
| A-102 | A walk-in needs a name. Email is optional. Without it, the player scans a code on the counter screen to get the booking and the invoice, or staff print it. | Typing an email address takes time when people are queuing. | Forge proposal | confirmed (owner, rev 16) | SC-4 |
| A-116 | The 30-minute alert and the "checked within 10 minutes" number count opening hours only. | A payment at midnight should not wake you, or spoil the number. | Forge proposal | confirmed (owner, rev 16) | SC-3, SC-8 |
| A-118 | The QR code works on the day of play, until the booking ends. Staff can undo a mistaken check-in or "did not come", and can shorten or remove a block. | Mistakes at the door happen. | Forge proposal | confirmed (owner, rev 16) | SC-4, SC-5 |
| A-119 | A court with coming bookings cannot be switched off. Shorter opening hours do not touch bookings already made. | Otherwise a paid booking could vanish. | Forge proposal | confirmed (owner, rev 16) | SC-7 |

### Receipts and tax
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-25 | The emailed receipt must meet BIR invoicing rules. | — | brief | confirmed (brief) | US-8 |
| A-26 | The emailed document is the BIR invoice. The app is registered as your own invoicing system. | It needs two BIR approvals before the first emailed invoice (A-62), and a new one after a major change. | owner decision; domain brief §4 route B | confirmed (owner, rev 3) | US-8, SC-1, SC-3, SC-14 |
| A-27 | You register for VAT from the start, because 5–8 courts should earn about ₱5.8M to ₱9.3M a year (₱400 an hour, 8 paid hours a day). The app makes VAT invoices only, and the prices you type include VAT. | A business that expects more than ₱3M in its first 12 months must register for VAT. If your accountant says otherwise, the invoice and the math change. | owner (5–8 courts); RA 11976, Tax Code §236 | confirmed (owner, rev 7) | SC-7, SC-13 |
| A-28 | When a senior, PWD, national athlete or coach, or Medal of Valor awardee books, 20% comes off the whole court. The exact amounts are in SC-13. | More generous than the rule seems to ask. The tax deduction may cover only their own share, so the accountant must say how to record it. | owner; rules R-25 to R-29 | confirmed (owner, rev 5, again in rev 16) | US-10, SC-13 |
| A-55 | Your public page shows your business name, address, phone, email, prices and a copy of your BIR Certificate of Registration. | Required for anyone selling online. | rules R-31, R-32 | confirmed (owner, rev 9) | SC-7 |
| A-56 | An invoice is never edited or deleted. Less money means a credit memo; more money means a new invoice. If the app is down, staff use the paper booklet. | A changed invoice is a tax violation. | rules R-16, R-17 | confirmed (owner, rev 9) | SC-6, SC-9 |
| A-57 | The invoice date is the day you approve the payment, unless your accountant says otherwise before you go live. | Decides which email carries it and what a cancellation has to undo. Sources disagree (rule R-23). | owner; accountant to check | confirmed (owner, rev 9) | SC-1, SC-6 |
| A-58 | How the BIR will class this app is question 6 for your accountant: part of an accounting system (certificate in 3 working days) or sales software (a longer accreditation). The app is built the same way for both. | Changes the waiting time before the first emailed invoice, not the app. | rule R-10 | deferred to your accountant, before filing (rev 12) | SC-14 |
| A-59 | The card holder is the person who books. They type the ID number while booking, play, and show the card at the door. One discount per booking, even with two seniors. No card: they pay the difference before playing. | Otherwise anyone could take 20% off, and two cards could mean 40%. | rule R-30 + Forge proposal | confirmed (owner, rev 9, again in rev 16) | SC-5, SC-13 |
| A-120 | At the door staff accept only the senior citizen card from a senior, not another government ID. | Your choice. The government's text also allows any government ID with name, photo, birth date and nationality, so a senior who is refused could complain. | owner; rule R-30 | confirmed (owner, rev 16) | SC-13 |
| A-60 | Every paid booking gets an invoice, whatever the amount. | Online sellers must do this, and it avoids a special rule for small sales. | rule R-21 | confirmed (owner, rev 9) | SC-1, SC-4 |
| A-90 | A player can ask for the invoice in a company's name and types its name, address and TIN. Otherwise it carries the player's name. | A company cannot claim the VAT without these. | rule R-11 + Forge proposal | confirmed (owner, rev 13) | SC-1 |
| A-61 | Paddle and ball rental are not included. One Cebu venue charges ₱100 and ₱50 an hour. | An add-on changes the total and adds lines to the invoice. | seen at similar venues | confirmed (owner, rev 9) | SC-1, SC-4 |
| A-62 | Order of events: the app works on the test copy → certificate (3 working days) → permit (about 20 working days) → first emailed invoice. If the permit is late, staff write paper invoices and type the number into the app. | Your opening day should not depend on a government office. | RMO 9-2021, RMO 34-2026; the BIR has not said when its permit site opens | confirmed (owner, rev 4) | SC-14 |
| A-63 | The app prints what the BIR asks for: sample invoices and credit memos, the activity log, and the sales list as a data file. The process chart and system description come with it. | Without these you cannot file. | rules R-7, R-18 | confirmed (owner, rev 13) | SC-14 |
| A-64 | The BIR checklist also sets sign-in rules: a new password every 30 days, one active screen per person, and a lock after failed tries. | Your clerks will notice this every month. | rule R-18 | confirmed (owner, rev 8, again in rev 16) | SC-10, SC-14 |
| A-65 | The app makes invoices and sales lists only. Your bookkeeper keeps the accounting books elsewhere. | Full accounting is a different product. | Forge proposal | confirmed (owner, rev 9) | SC-8 |
| A-68 | Until the permit arrives, the email carries the QR code and a payment receipt that says it is not a tax invoice. Ben writes the paper invoice and types its number in, now or later. At closing the app lists the ones still missing. | Approving stays fast, and no sale is left without an invoice. | rules R-14, R-21 + Forge proposal | confirmed (owner, rev 9) | SC-3, SC-8, SC-14 |
| A-73 | At your size, emailed invoices become required on 1 May 2027. Paper alone is legal only until 30 April 2027, so the permit must arrive before then. | Missing the date means breaking the rule on every online sale. | rules R-3 to R-5 | confirmed (owner, rev 13) | SC-14 |
| A-101 | No card at the door: the discounted invoice is cancelled and a new one is made at the full price. On ₱400 a senior pays ₱114.29 more, a national athlete ₱80.00 more. A Medal of Valor awardee gets the same math as an athlete. A walk-in gets the discount once staff have seen the card. | The invoice must match what was really paid. | rules R-16, R-26 to R-28 + Forge proposal | confirmed (owner, rev 16) | SC-5, SC-13 |
| A-122 | No card at the door after goodwill was sent back: the player pays the discount back and keeps the goodwill. A senior paid ₱285.71 and got ₱50.00 back: pays ₱114.29 more, and the new invoice is over ₱350.00. When all the money went back already, staff ask you. | The emails and the check-in screen already say ₱114.29. | Forge, asked by the owner to decide | decided for the owner (rev 18) | SC-5, SC-13 |
| A-103 | A wrong name on an invoice: you cancel it with a credit memo and make a new one. A booking can have a company invoice or a legal discount, not both. | An issued invoice may not be edited, and the discount belongs to a person. | rule R-16 + Forge proposal | confirmed (owner, rev 16) | SC-6 |
| A-117 | VAT and discounts are worked out once on the whole booking and rounded to the centavo, half a centavo up. Never hour by hour. | Hour by hour, three hours at ₱400 would be one centavo off. | Forge proposal | confirmed (owner, rev 16) | SC-13 |

### Experience and accessibility
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-29 | Players use phones. Clerks use a laptop or tablet at the counter. | Decides which screen gets designed first. | Forge guess | confirmed (owner, rev 9) | SC-1, SC-3 |
| A-30 | English, pesos, Manila time. | — | Forge guess | confirmed (owner, rev 9) | all |
| A-31 | The look is your own design system "Baize": green and navy card, gilt and writing paper on dark felt. The first page shows your venue's name card and photo, with large, simple hour pieces under them. The counter keeps "One desk": queue, open payment and tonight's courts on one page. "Urgent", warnings and "reject" are said in words with a heavier border; there is no red and there are no icons. This replaces "Floodlights". | Decides every screen. | owner, who gave the design system on 31 December 2026 | confirmed (owner, rev 17) | SC-1, SC-3, SC-4, SC-5 |
| A-32 | It needs internet. With no connection, staff write on paper and enter it later. | Offline use is a much bigger build. | Forge proposal | confirmed (owner, rev 9) | SC-9 |
| A-33 | It works with a keyboard and a screen reader. | Some players cannot book otherwise. | Forge proposal | confirmed (owner, rev 9) | all |
| A-75 | Players pay on the same phone. So the pay page leads with Copy buttons for the number and the amount, and a QR code to save, not one to scan. | Nobody can scan a code on their own screen. | part of the chosen drawing | confirmed (owner, rev 10) | SC-1 |
| A-76 | You give one or two good photos of your venue before opening. Until then a free photo of courts stands in. | The first page shows it. | follows from A-31 | confirmed (owner, rev 13) | SC-7 |
| A-110 | It works on iPhones with iOS 16.4 or later, on Chrome and Edge 111 or later, and on Firefox 128 or later. Pages follow WCAG 2.2 AA, the usual accessibility standard. | Tailwind, which you asked for, needs at least these browsers. Older phones may show the page badly. | Tailwind 4 documentation + Forge proposal | confirmed (owner, rev 16) | SC-1 |
| A-111 | The counter page refreshes itself at least every 5 seconds, and the player's page within 10. When the connection drops, the counter page keeps its last list and shows its time. | Staff must know how old the list is. | Forge proposal | confirmed (owner, rev 16) | SC-3, SC-9 |

### Data and its lifetime
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-34 | We keep name, email, mobile, reference number and screenshot. For a legal discount we also keep the ID number, because the tax rules ask for it. No photos of IDs. | Less data means less harm if it leaks. | Forge proposal; rules R-29, R-34 | confirmed (owner, rev 8) | SC-11, SC-13 |
| A-35 | Invoices, payments and the log stay 10 years, as the BIR form says. Screenshots are deleted after 6 months, but a fingerprint of each one stays so reuse is still caught. Unpaid holds are deleted after 30 days. | Too short breaks the law, too long is a risk. | rule R-33 + owner | confirmed (owner, rev 8) | SC-12 |
| A-36 | Nothing to bring over from an older system, because you have not opened. | Launch day could start with clashes. | follows from "Not open yet" | confirmed (owner, rev 13) | SC-7 |
| A-37 | The owner can download bookings, payments and invoices as a spreadsheet file. | Your bookkeeper will ask. | Forge proposal | confirmed (owner, rev 9) | SC-8 |
| A-123 | In a spreadsheet file, a name that begins with a sign such as = gets an apostrophe in front, and the cell shows it. | A spreadsheet would otherwise run the name as a formula. Such a file has no other way to mark a text. | Forge, asked by the owner to decide | decided for the owner (rev 18) | SC-8 |
| A-104 | Email, mobile number, screenshot and private link are deleted 6 months after the day of play, or after a rejection. Tax data stays 10 years: name, discount ID number, amounts and reference number. In the log, emails and mobile numbers are shortened. | A log that nobody can change must not keep contact details forever. | rules R-33 to R-35 + Forge proposal | confirmed (owner, rev 16) | SC-12 |
| A-105 | When a player asks to be forgotten, their data leaves the app at once and every copy within 30 days. Only what the tax rules require stays. Nightly copies are kept for 14 nights, a monthly tax archive for 10 years. Payment screenshots are left out of every copy outside Railway. | Old copies would keep people who asked to be deleted. Screenshots are private and not tax records. If Railway were lost for good, they would be gone. | rules R-35, R-42 + Forge proposal | confirmed (owner, rev 16) | SC-12 |
| A-124 | The nightly copy and the monthly tax archive may be up to 60 seconds older than a day or a month. | The app looks once a minute whether one is due. | Forge, asked by the owner to decide | decided for the owner (rev 18) | SC-9 |

### Connections and technical limits
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-38 | Email is the only message channel. No SMS, Viber or Messenger. | Players who mistype an email hear nothing. | brief mentions only email | confirmed (owner, rev 9) | SC-1 |
| A-87 | Staff can correct a mistyped name, email or mobile and send the email again. The booking shows when an email did not arrive. | A typing mistake would hide the QR code and the invoice. | Forge proposal | confirmed (owner, rev 13) | SC-3 |
| A-125 | A corrected email address gives the booking a new private link and a new QR code at once. The old ones stop working, also when the address is only taken away. The page behind the old link says that it was replaced, and does not show the new address. | Whoever reads the mail at the wrong address could otherwise see the booking and stand at the door with a valid code. | Forge, asked by the owner to decide | decided for the owner (rev 18) | SC-3, SC-11 |
| A-39 | The clerk checks the wallet or bank by hand. The app does not talk to GCash, Maya or the bank. | An automatic payment service could remove the review queue, for a fee. | brief (upload proof, clerk approves) | confirmed (owner, rev 7) | SC-3 |
| A-40 | Built in Rust, with Vite, shadcn and Tailwind. | — | brief | confirmed (brief) | — |
| A-41 | The app runs on Railway, the database is PostgreSQL, and email goes out through Resend. | Decides the monthly cost, and what the BIR papers describe. | owner | confirmed (owner, rev 11) | SC-9 |
| A-81 | We use the Singapore location and the paid plan of both services: about ₱2,900 a month with VAT. The free Resend plan stops at 100 emails a day, which is about 50 bookings, and does not send the rest later. | Decides the real monthly cost. | prices read 30 Dec 2026, ₱64.33 to the dollar | confirmed (owner, rev 13) | SC-9 |
| A-112 | The morning list goes to all active staff one hour before opening: court, hours, name and booking code, no phone numbers. When players answer an email, it reaches your venue's own address. | It is the paper you work from when everything is down (A-83). | Forge proposal | confirmed (owner, rev 16) | SC-9 |

### Testing and acceptance
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-42 | You accept it by walking through the scenarios below on a test copy with fake payments. | Someone must say "yes, this works". | Forge proposal | confirmed (owner, rev 13) | all |
| A-43 | It must stay fast with 200 people looking at the calendar at once and 20 new holds in one minute. Eight courts open 17 hours a day is at most 136 court hours to sell. | "Fast" needs a number. | owner (5–8 courts) + Forge proposal | confirmed (owner, rev 13) | SC-1 |
| A-108 | "Fast" means: at the busiest moment 95 of 100 answers arrive within 0.3 seconds and 99 of 100 within 1 second. On slow mobile data the main part of the page shows within 2.5 seconds. | Without numbers nobody can test it. | Forge proposal | confirmed (owner, rev 16) | SC-1 |

### Where it runs and how it changes
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-44 | You already have a web address, a Cloudflare account and a Railway or Neon account. I do not have the address itself yet. | Decides setup and who pays. | owner | confirmed (owner, rev 11) | SC-9 |
| A-45 | One live site and one test copy. Nothing goes live without your OK, and a bad update can be undone. | A bad update on a Friday night costs bookings. | Forge proposal | confirmed (owner, rev 13) | SC-9 |
| A-77 | The live system may run outside the country, but a full copy of the tax records and backups stays in the Philippines. The app makes that copy every night, on a computer you choose. | The BIR does not count records on a foreign server as records kept here. | rule R-38 + Forge proposal | confirmed (owner, rev 13) | SC-9 |
| A-78 | Moving to another hosting company, or changing a core part of the app, means filing with the BIR again. So we choose once and change those parts rarely. | A new permit can take about 20 working days. | rules R-39, R-40 | confirmed (owner, rev 13) | SC-14 |
| A-79 | I plan for 5 years of use, with a yearly check that every part still gets security updates. | A part that stops getting updates means a rebuild, and a new BIR filing. | Forge proposal | confirmed (owner, rev 13) | SC-9 |
| A-80 | Only free parts that never force you to publish your own code. | A wrong licence can cost money or your code. | Forge proposal | confirmed (owner, rev 13) | SC-12 |
| A-84 | When I compare ways to build it, these count three times: records never lost or doubled, quick recovery, little upkeep. Twice: security record, opening on time, monthly cost. Once: speed, and how easy it is to leave. | Decides which option wins. | Forge proposal | confirmed (owner, rev 12) | — |
| A-92 | The app is built in Rust with axum and sqlx, with a React front end, and runs on Railway. You saw the comparison of four ways, where the same app on DigitalOcean scored higher (63 of 85 points against 55) and costs about ₱800 more a month, and chose to stay on Railway with the safeguards of A-83. | A host without an uptime promise can be down longer than your 4-hour limit. | owner, after the comparison in `stack/stack-decision.md` | confirmed (owner, rev 14) | SC-9 |
| A-114 | The code is kept in a private GitHub repository in your name and is tested there. You start every live release by hand, and the version before can be put back within 15 minutes. A critical security flaw is fixed within 7 days, a high one within 30. | You need to know what you promise as the person who looks after it. | Forge proposal | confirmed (owner, rev 16) | SC-9 |

### Security, privacy and compliance
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-46 | Payment screenshots are private. Only signed-in staff can open them. | They show names, numbers and balances. | Forge proposal | confirmed (owner, rev 8) | SC-11 |
| A-47 | Staff sign in with a password; the owner also uses a second step. | A stolen owner password could change your payment details. | Forge proposal | confirmed (owner, rev 8) | SC-10, SC-11 |
| A-48 | The app can spot a reused screenshot, not a well-edited fake. The clerk must check that the money arrived. | False confidence would cost you money. | fact about the approach | confirmed (owner, rev 7) | SC-3 |
| A-49 | The Data Privacy Act applies: a notice, only needed data, correction and deletion on request, and reporting a serious leak within 72 hours. | Legal duty. | rules R-34 to R-37 | confirmed (owner, rev 8) | SC-11, SC-12 |
| A-50 | Your accountant or bookkeeper answers the eight tax questions before the first emailed invoice. Building does not wait. They are on one page: `accountant-questions.pdf`. | Someone qualified must confirm the invoice route before launch. | owner | confirmed (owner, rev 12) | SC-8, SC-14 |

### Reliability, support and exit
| ID | What I heard, assume, or need to know | Why it matters if wrong | Basis | State / owner response | Linked |
|---|---|---|---|---|---|
| A-51 | If the server dies, at most the last 5 minutes of work are lost, and the app is back within 4 hours. | Invoices cannot be rebuilt from memory. | owner | confirmed (owner, rev 8) | SC-9 |
| A-83 | You keep Railway, knowing two bad events in 2026: a platform-wide outage of about 8 hours in May, and an attack in October that could read the secret settings of up to 100,000 workspaces (1.85%). Safeguards: a copy of your data outside Railway every hour, a list of today's bookings emailed to staff each morning, and very few secrets kept there. A rare outage of all of Railway can last longer than 4 hours. | Your 4-hour limit (A-51) depends on the host. | owner; Railway's own reports of 20 May and 10 Nov 2026 | confirmed (owner, rev 12) | SC-9, SC-11 |
| A-52 | A separate service watches the site, the emails and the spare copies, and alerts you when one fails. | A silent failure loses bookings. | owner | confirmed (owner, rev 9) | SC-9 |
| A-109 | The aim is 99.5% of every 30 days, which allows about 3½ hours of trouble. We measure it; Railway promises nothing. If all of Railway is down, up to 1 hour of work can be missing. | The 5 minutes of A-51 only hold while Railway itself works. | Forge proposal | confirmed (owner, rev 16) | SC-9 |
| A-113 | Error logs are kept for 30 days and hold no names, emails or reference numbers. | Logs are read by more eyes than the database. | Forge proposal | confirmed (owner, rev 16) | SC-9 |
| A-115 | You practise getting the data back once before opening, and then every 6 months. | A copy that was never tried may not work. | Forge proposal | confirmed (owner, rev 16) | SC-9 |
| A-53 | You look after the app after launch: updates, spare copies and repairs. | Unpatched software becomes unsafe. | owner | confirmed (owner, rev 6) | SC-9 |
| A-82 | You have already run a Linux server, PostgreSQL and a Rust program for a real project, but not Docker. | Instructions can build on the first three and must not need Docker. | owner | confirmed (owner, rev 11) | SC-9 |
| A-72 | The code, the web address and every account are in your name. | You can change developers or hosting without asking anyone. | Forge proposal | confirmed (owner, rev 13) | SC-9, SC-12 |
| A-54 | You can leave at any time with all your data. Tax records are kept for the legal period, other personal data is deleted. | — | Forge proposal | confirmed (owner, rev 13) | SC-12 |

## 3. Stories

- US-1 — As a player, I want to book and pay for a court from my phone so it is mine when I arrive.
- US-2 — As a player, I want to know where my payment stands so I do not have to message the venue.
- US-3 — As a clerk, I want to check payments oldest first, with warnings, so nobody waits too long and nobody cheats.
- US-4 — As a clerk, I want to enter a walk-in without clashing with an online booking.
- US-5 — As a clerk, I want to scan a QR code at the door so I know the player has paid.
- US-6 — As the owner, I want to see who approved what so mistakes can be traced and fixed.
- US-7 — As the owner, I want to set courts, hours, prices, payment accounts and staff myself.
- US-8 — As the owner, I want every paid booking to get a proper BIR invoice by email so I am safe in a tax check.
- US-9 — As the owner, I want to hear when something breaks and get my records back.
- US-10 — As a senior or PWD player, I want my legal discount applied when I book so I pay the right amount.
- US-11 — As the person who looks after the app, I want to add a venue on a page, and be sure that no venue sees another one.

## 4. Scenarios

### SC-1 — Ana books tonight's court · US-1, US-2 · A-5, A-10, A-11, A-12
Start: Ana is on her phone. She has GCash and no account.
1. She opens the page → it shows tonight, with the next free hour and a free court already chosen. She can change the day, hour or court, or add the next hour.
2. She taps "Book Court 2" → she sees the total and the no-refund rule, and gives her name, email and mobile.
3. She submits → the slot is hers for 15 minutes. She sees a countdown, the exact amount, and your GCash, Maya and bank details with Copy buttons and a QR code to save.
4. She pays, types the reference number and uploads the screenshot → the clock stops. She sees "We're checking your payment" and gets the acknowledgment email.
5. Ben approves → she gets one email with her QR code and the BIR invoice. Until the BIR permit arrives, it carries a payment receipt and the paper invoice waits at the counter.

Saved: booking, payment, who approved it and when. Told: Ana, twice.
Goes wrong: someone takes the slot in the same second → nothing is booked, she sees other free times. She taps twice → still one booking. The upload fails → she tries again while the clock runs.

### SC-2 — The hold runs out · US-1 · A-9, A-13
1. Ana holds a slot and does nothing → after 15 minutes it is free for everyone and her page says so.
2. Or she paid at minute 14 but uploads at minute 17 → the app still takes her proof. If the slot is free, it is hers again and goes to Ben. If not, Ben sees "Paid, slot gone" and refunds or moves her.

### SC-3 — Ben clears the queue · US-3, US-6 · A-14, A-15, A-16, A-21, A-48
1. Ben signs in → waiting payments, oldest first, with how long each has waited and how soon play starts. Urgent ones are marked.
2. He opens the first → the screenshot sits beside the amount due and the reference number.
3. He sees the money in the venue's GCash and approves → the email goes out.
4. The next one warns "This reference number was used on 3 Dec" → he cannot approve it without writing why.
5. He rejects it and picks a reason → the slot is free and the player gets the reason by email.
6. A player calls: no email came → Ben finds the booking, corrects the address and sends it again.
7. Two clerks open the same payment → the first decision counts. The other sees "Already approved by Ben, 5:12 PM".

### SC-4 — Walk-ins · US-4 · A-17, A-23
1. Two people arrive at 3 PM. Ben picks Court 1, 3–4 PM, cash → confirmed at once, and no online player can take that hour.
2. Someone online took Court 1 a second earlier → the database refuses Ben's entry and he sees the free courts.

### SC-5 — At the door · US-5 · A-24
1. Ana shows her QR code, Ben scans it → "Court 2, 7–8 PM, Ana, paid".
2. Wrong day, already used, or not approved → a clear message says which.
3. The camera fails → Ben finds her by name or booking code.
4. The booking has a legal discount → the screen tells Ben to check the card first. No card → she pays the difference.

### SC-6 — Fixing a mistake · US-6 · A-6, A-20
1. Ben approved the wrong payment → Carla reverses it with a reason. The log keeps both actions.
2. The invoice is never deleted. A credit memo lowers or cancels it, and a new invoice gets its own number.
3. A refund is recorded with amount, date and reference number.
4. Ben entered a walk-in by mistake → Carla reverses it the same way. Once Ben rejects it, the hours are free again.

### SC-7 — Carla's first day · US-7 · A-18, A-19, A-27, A-36
1. She signs in to an empty system → a short setup asks for venue and tax details, a copy of the BIR certificate, courts, hours, prices, payment accounts and staff.
2. Until that is done nobody can book, and the public page leads to the setup.

### SC-8 — Closing the day and the month · US-8 · A-37, A-50
1. At closing, Ben sees totals for cash, GCash, Maya and bank, and compares them with the drawer and the wallets.
2. The app lists any sale that still needs a paper invoice number. Ben fills them in before he leaves.
3. At month end, Carla sees her four success numbers and downloads the invoice list for the bookkeeper.
4. She also downloads the separate list of discount sales, with names and ID numbers, as the tax rules ask.

### SC-9 — Something breaks · US-9 · A-32, A-45, A-51, A-52, A-77, A-83
1. Emails stop → bookings still work, emails wait and retry, and someone is told.
2. A bad update → we go back to the previous version.
3. The database is lost → it is restored from a spare copy within 4 hours, with at most the last 5 minutes missing.
4. Every night a copy of everything except the payment screenshots goes to a computer in the Philippines. If a night is missed, someone is told.
5. All of Railway is down → staff work from the list emailed that morning and the player's own confirmation email.
6. The counter loses internet → staff use the paper invoice booklet and enter the sale later. The app then issues an invoice that cites the paper number. Clashes are still refused.

### SC-10 — A clerk joins, forgets a password, leaves · US-6 · A-7, A-91
1. Carla types a name and email → the new clerk gets a link, sets a password and can use the desk the same day.
2. The clerk forgets the password → a new link by email. The old password stops working.
3. The clerk leaves. Carla switches off the account → it stops working at once on every device. The old approvals keep the name.

### SC-11 — Someone pokes around · US-9 · A-8, A-22, A-46
1. A stranger edits a link to see another booking or screenshot → "Not found".
2. Someone uploads a huge file or a program disguised as a photo → refused.
3. Someone tries to hold every court without paying → stopped after a few holds.

### SC-12 — Closing the service · US-9 · A-54
1. Carla downloads everything. Tax records are kept for the legal period. Other personal data is deleted.

### SC-13 — A senior books · US-10 · A-28, A-59, A-120
Start: Ramon, 67, books a ₱400 court for four players.
1. He ticks "Senior citizen" and types the name and ID number → the total drops before he pays.
2. At the door Ben checks the senior citizen card; no other ID counts. No card → Ramon pays the difference before playing.

| ₱400 court | Price before VAT | VAT | Player pays |
|---|---|---|---|
| No discount | ₱357.14 | ₱42.86 | **₱400.00** |
| Senior or PWD: 20% off, no VAT | ₱357.14 − ₱71.43 = ₱285.71 | none | **₱285.71** |
| National athlete or coach: 20% off, VAT stays | ₱357.14 − ₱71.43 = ₱285.71 | ₱34.29 | **₱320.00** |

Saved: name, ID number, full price, discount and invoice number, in a separate list.

### SC-14 — Getting the BIR approvals · US-8 · A-26, A-58, A-62, A-63
Start: your business is registered. The app works on the test copy.
1. Carla prints the samples and the activity log, and files them → she gets a certificate number and types it into the app.
2. She applies for the permit on the BIR site → about 20 working days later she types in the permit number.
3. The app starts emailing invoices. Each one shows both numbers.

Goes wrong: the BIR returns the papers → she has 30 days to fix them, and the 20 days start again. Opening day comes first → Ben writes paper invoices and types their numbers in; those stay valid.
Later: a major change to the app → file again before using it.

### SC-15 — Rain closes the courts · US-6 · A-20, A-23, A-70
1. Ben blocks Courts 1 to 4 from 6 PM, reason "rain" → the app lists every booking it hits and warns him before saving.
2. He confirms → each player gets an email: pick a new time or get your money back.
3. Ana answers that she wants Saturday → Ben moves her booking. She gets a new QR code; the old one stops working.
4. Leo wants his money → Ben sends it by GCash and types the reference number. The invoice is cancelled with a credit memo.

Goes wrong: a player never answers → the booking stays on a "to settle" list until someone closes it.

### SC-16 — A second venue joins · US-11 · A-127 to A-134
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

## 5. Security concerns, in your words

| Concern | Proposed protection | How we check it |
|---|---|---|
| Can a stranger see another player's booking or screenshot? | Every request is checked on the server; links cannot be guessed. | Try to open, change and download another booking without the right link; nothing comes back. |
| What if someone steals the owner's password? | A second sign-in step for the owner. | Try to change payment details without it; refused. |
| What if a clerk leaves? | Switching off the account ends every open session. | The old session no longer works. |
| What if someone uploads something harmful? | Only photos, with a size limit, never run or shown to the public. | Upload a disguised program and a huge file; both refused. |
| What if the hosting company itself is broken into? | Few secrets are kept there and each can be replaced within the hour. The database cannot be reached from the internet. | Replace every secret on the test copy; it keeps working and the old ones are refused. |
| What if records are lost? | Spare copies, tested by restoring them. | Restore into a test copy and compare. |

## 6. Change log

- Rev 1 (2026-12-30): first draft from the brief.
- Rev 2 (2026-12-30): tax, discount and privacy rules checked, see `domain-brief.md`. Changed A-1, A-26, A-27, A-28, A-34, A-35, A-49, A-50. Added A-55 to A-61, US-10 and SC-13. Updated SC-1, SC-5, SC-6, SC-7, SC-8, SC-9.
- Rev 3 (2026-12-30): owner answered round 1. Confirmed A-1 and A-26 (emailed invoice from day one). Changed A-3, A-27, A-35, A-36, A-58. Added A-62 to A-65 and SC-14. Updated US-8, SC-1, SC-9 and the flow chart.
- Rev 4 (2026-12-30): owner answered round 2. Confirmed A-4 (opening), A-18 (whole hours), A-19 (price rule) and A-62 (paper first, then emailed invoices). Added A-66 to A-68. Updated SC-1 and SC-8.
- Rev 5 (2026-12-30): owner answered round 3. Confirmed A-13 (late proof), A-20 (no refund, no move) and A-28 (discount on the whole court). Changed A-59. Added A-70, A-71 and SC-15. Rewrote SC-13 with the new amounts.
- Rev 6 (2026-12-30): owner answered round 4. Confirmed A-53 (upkeep) and A-66 (budget). 5–8 courts means VAT from the start, so A-27 now proposes VAT only. Changed A-43. Added A-72 and A-73.
- Rev 7 (2026-12-30): owner answered round 5. Confirmed the player rules, the counter rules and VAT-only invoices (A-5, A-8, A-10 to A-12, A-14 to A-17, A-22 to A-24, A-27, A-39, A-48). SC-13 now shows VAT amounts only.
- Rev 8 (2026-12-30): owner answered round 6. Confirmed the staff rules, the records rules and the recovery target (A-6, A-7, A-34, A-35, A-46, A-47, A-49, A-51, A-64, A-70). Added A-74 from the brief and the answer.
- Rev 9 (2026-12-30): owner answered round 7. Confirmed the invoice rules, the everyday rules and "court bookings only" (A-2, A-21, A-29, A-30, A-32, A-33, A-37, A-38, A-52, A-55 to A-57, A-59 to A-61, A-65, A-67, A-68).
- Rev 10 (2026-12-30): owner rejected the first drawings ("revise UI and UX, make it modern"), then chose "Floodlights" and "One desk" from five new ones and had nothing to change. Confirmed A-31 and A-75. Added A-76. New BIR rules on where records are kept and on changing the system (domain brief §3.7) added A-77 and A-78. Added A-79 and A-80 for the stack choice. Updated A-50, SC-1 and SC-9.
- Rev 11 (2026-12-30): owner answered round 9: Railway, PostgreSQL and Resend (A-41), what already exists (A-44), and skills (A-82). Added A-81 (plans and cost) and A-83 (Railway's 2026 record). Updated SC-9 and the security table.
- Rev 12 (2026-12-30): owner answered round 10: Railway with safeguards (A-83), the scoring weights (A-84), and the accountant (A-50). A-58 is now a question for the accountant. A check of the must-have list found gaps, so I added A-85 to A-91 and updated SC-3 and SC-10.
- Rev 13 (2026-12-30): owner answered round 11. All proposals accepted as written: success measures (A-3), small rules (A-85 to A-91), opening (A-36, A-42, A-43, A-63, A-71, A-73, A-76), running and leaving (A-45, A-54, A-72, A-77 to A-81). Nothing is open; A-58 waits for the accountant.
- Rev 14 (2026-12-30): owner saw the comparison of four ways to build the app and chose to stay on Railway (A-92). The research had recommended the same app on DigitalOcean.
- Rev 15 (2026-12-30): writing down the exact rules showed 27 small gaps, so I added A-93 to A-119 as proposals. Added step 4 of SC-6 (a walk-in entered by mistake) and changed step 4 of SC-9 (the nightly copy leaves out payment screenshots). They wait for your answer.
- Rev 16 (2026-12-30): you said yes to all 27 small rules (A-93 to A-119) and to each of the 16 rules from the law. The legal discount, the card check and the passwords needed a second question (A-28, A-59, A-64). For the discount you first chose "only at the counter"; after I read the government's circular for online orders, you chose online with the card checked at the counter. The same circular added A-120, where you decided that only the senior citizen card counts, and one line to question 4 for your accountant. You approved this revision as final.
- Rev 17 (2026-12-31): you replaced the look "Floodlights" by your own design system "Baize" and asked for new drawings (A-31). What you will notice: a chosen hour is cream instead of lime. Your photo is a smaller print, next to your name card. "Urgent", a warning and "reject" are words with a heavier border, because Baize has no red and no icons. While a payment is checked the player sees an envelope, and after approval a letter with the QR code. The drawings now also show the price of an hour before the player chooses, and no longer offer hours that have begun, both as agreed before. Steps, rules, prices and emails are unchanged. You saw the new drawings and started the build on 31 December 2026 without asking for a change.
- Rev 18 (2026-12-31): the build ended with six questions, and you wrote "Decide it for me". Added A-121 to A-126: a limit for hours that wait for your clerk, a missing card after goodwill, the apostrophe in spreadsheet files, 60 seconds for two copies, a new private link after a corrected address, and a code for the list of discount sales. Nothing else changed.
- Rev 19 (2027-01-02): you asked for several venues ("make this multitenant"). A-1 is replaced by A-127. Added A-127 to A-131: a database and an address for each venue, each one its own seller towards the BIR, one command to add one, shared mail address, storage and alarms. If a venue belongs to somebody else, you supply invoicing software to another business and handle the data of its players for it. Both need papers: questions 14 and 15 for your accountant, and an agreement with that venue. New scenario SC-16: a second venue joins. Nothing changes for the first one.
- Rev 20 (2027-01-02): you saw "Booking is not open yet" on the test copy and wrote: "i dont like it. It should be used to setup venue for client", and: "remove all commands to setup a venue, we need to do it in ui via booking.hanai.dev". A-129 is changed: a page instead of a command. Added A-132 to A-134: what the start page shows, how the first account is made, and how many venues fit. SC-7 and SC-16 tell it that way now.
- Rev 21 (2027-01-02): you wrote: "remove the text "Test copy. Nothing you do here is real."" The line is gone from every page, and NFR-28 no longer asks for it. Emails of the test copy still go to nobody else.
- Rev 22 (2027-01-02): you wrote: "it looks like the email is not working and we need to add design for the email". Until then every email of the test copy went to a test mailbox. Now each goes to the address that was typed in, and NFR-28 says so. The emails look like the letter of your design system.
- Rev 23 (2027-01-02): you wrote: "fix all issues". These were the deliberate shortcuts of the first versions, each written down with the moment when it would begin to matter. Most of the repairs change nothing that you see. Six do, and I decided them for you: A-135 to A-140. You can change each one.
