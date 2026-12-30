# Filing with the BIR

For the owner, together with the accountant. The owner signs and files. This page has the steps, and the two papers that come with the app: the [process chart](#process-chart) and the [system description](#system-description).

The rules changed often in 2026, and some answers are still open. **Show this page to your accountant first.** The rule numbers (R-…) refer to `forge/requirements-261230-1357/domain-brief.md`, where each one has its source.

## Ask the accountant first

Send `accountant-questions.pdf`, from the same folder. Do not start emailed invoices before you have the answers in writing. The most important ones:

1. Is this app registered as part of an accounting system, or does it need accreditation as sales software?
2. Do you register for VAT from the first day? With 5 courts and more, the sales will probably pass ₱3 million a year.
3. May the live system run in Singapore if a full copy arrives in the Philippines every night, and who has to be told?
4. Do records stay for 5 or 10 years? The app keeps them for 10.

## The first filing

Until this is finished, the app sends payment receipts and staff write paper invoices from your BIR-approved booklet. Paper invoices are allowed until 30 April 2027. So file early: from papers to first emailed invoice it takes about 5 weeks.

| Step | Who | What | How long |
|---|---|---|---|
| 1 | Owner | Fill in the venue's tax details on the **test copy**: **Settings**, **Venue** and **Certificate** | 10 minutes |
| 2 | Owner | On the test copy open **Settings**, **BIR papers and numbers**. Print the three samples. Each says SAMPLE and uses no real number | 10 minutes |
| 3 | Owner | Make a few bookings, approve, refund and correct one. Then **Money**, **Lists for the bookkeeper**: download "Sales" and "Activity log" of that day and print both | 30 minutes |
| 4 | Owner | Print the [process chart](#process-chart) and fill in and print the [system description](#system-description). On GitHub this page shows the charts as pictures | 15 minutes |
| 5 | Accountant | Prepare the sworn statement. The owner signs it before a notary | 1 day |
| 6 | Owner | File everything for the **acknowledgement certificate** at your revenue district office, or as it says today | About 3 working days |
| 7 | Owner | File for the **permit to issue** with the same papers and a copy of the certificate | About 20 working days |
| 8 | Owner | On the **live site**: **Settings**, **BIR papers and numbers**. Type both numbers, their dates and the number range, and save | 5 minutes |
| 9 | Owner | Compare them with the papers once more, tick the box, **Start emailed invoices**. This cannot be taken back | 1 minute |
| 10 | Owner | Book, pay and approve one hour for yourself. Check every line of the invoice with the accountant | 15 minutes |
| 11 | Accountant | Certification for sending invoice data to the BIR (EIS) | Within 6 months after the permit |

**If the papers come back:** you have 30 days to correct them, and the 20 working days start again. Go on with paper invoices.

**If the BIR's permit site is not open yet** (RMC 123-2026 says that its opening will be announced): stay with step 5 and paper invoices, and ask the accountant every two weeks.

Keep one folder with everything you filed: the date, the version of the app (`RELEASE_NOTES.md`), and what the BIR answered.

## Before a major change

File again and wait for the answer **before** the change goes live (R-39, R-40). Until then the change stays on the test copy.

| Change | File again? |
|---|---|
| Another hosting company, or another country | Yes |
| Another database or programming platform, or a rebuilt app | Yes |
| Another owner of the business, or another provider of the app | Yes |
| What the invoice shows, how numbers are given, or how tax is calculated | Yes |
| A new major version, such as from v1 to v2 | Yes |
| A second computer for the same app, a new way to pay | Ask the accountant |
| Repairs, texts, colours, faster pages, prices, courts, opening hours, staff | No |

`RELEASE_NOTES.md` marks each version that needs it with **"File with the BIR first"**.

1. Do not press "Put live". Look at the change on the test copy.
2. Print new samples, and mark in the [process chart](#process-chart) and the [system description](#system-description) what is different.
3. Write one page: what changes, why, from which day. The accountant files it with those papers.
4. Wait for the answer. If the numbers change, type the new ones on the same page as before, on the day the version goes live.
5. **Put live**, as in [RUNBOOK.md, part 3](RUNBOOK.md#3-update). Put the answer into your folder.

In an emergency, such as a hosting company that is gone: go back to paper invoices first. Restore at another company, tell the accountant the same day, and start emailed invoices again only when they agree.

## Every year

- Look at the invoice range: **BIR papers and numbers** shows how many are used. Ask for a new range when 80% are gone. When the range is used up, approvals stop.
- Ask the accountant whether the permit or its form has changed.

---

# Process chart

Pickleball booking and invoicing system. Version: ____________ Date: ____________

## 1. From booking to invoice

```mermaid
flowchart TD
  A[Player chooses court and hour] --> B[System holds the hour for 15 minutes and shows the price]
  B --> C[Player pays by GCash, Maya or bank and sends the reference number and a screenshot]
  C --> D{Staff compares with the venue's own account}
  D -->|Money is there| E[Staff approves]
  D -->|Money is not there| F[Staff rejects with a reason]
  F --> G[Hour is free again, player gets an email, no invoice]
  W[Walk-in at the counter pays] --> E
  E --> H[In one step: payment is recorded, next invoice number is given, invoice is stored, log entry is written]
  H --> I[Invoice as PDF is made and emailed to the player]
  H --> J[Sales list, discount list, closing totals]
```

If any part of the step after "Staff approves" fails, none of it happens, and no number is used.

## 2. Invoice numbers

```mermaid
flowchart TD
  A[Approval or walk-in] --> B[System locks the number series]
  B --> C{Is a number left in the range the BIR approved?}
  C -->|No| D[Approval is refused, owner is told to enter the next range]
  C -->|Yes| E[Last number plus 1]
  E --> F[Invoice is stored with this number]
  F --> G[Series is unlocked for the next approval]
```

Invoices and credit memos each have their own series. Nobody can type, skip or repeat a number. The database refuses a second document with the same number.

## 3. Corrections and money back

```mermaid
flowchart TD
  A[Issued invoice] --> B{What is wrong?}
  B -->|Money goes back, all or a part| C[Credit memo that names the invoice]
  B -->|Name or company details| D[Credit memo for the whole invoice]
  D --> E[New invoice with its own number]
  B -->|Player pays more, longer or dearer hour| F[Payment is approved]
  F --> G[New invoice for the difference]
  B -->|Copy is needed| H[Same document, marked REPRINT]
```

An issued invoice or credit memo is never changed or deleted.

## 4. When the system is down

```mermaid
flowchart LR
  A[System is down] --> B[Staff writes a paper invoice from the approved booklet]
  B --> C[System is back: staff enters the sale with the number and date of the paper invoice]
  C --> D[System makes an invoice that names the paper invoice]
```

## 5. Who may do what

```mermaid
flowchart LR
  P[Player, without account] --> P1[Book, pay, see the own booking by a private link]
  C[Clerk: own email and password] --> C1[Approve and reject payments, walk-ins, check-in, move, block hours, refunds]
  O[Owner: password and a code from a phone] --> C1
  O --> O1[Prices, courts, staff, BIR numbers, lists, activity log]
```

One person has one active screen. A password is changed every 30 days, 5 wrong tries lock the account for 15 minutes, and staff are signed out after 12 hours or after 1 hour without use.

## 6. Activity log

```mermaid
flowchart LR
  A[Any approval, rejection, refund, move, block, check-in or change of settings] --> B[Entry: who, when, old value, new value, reason]
  B --> C[Entry holds a check number over itself and the entry before]
  C --> D[Every night the system calculates all check numbers again]
  D -->|One differs| E[Owner gets an alarm]
```

The database refuses to change or delete an entry.

## 7. Copies

```mermaid
flowchart LR
  A[Live database, Singapore] -->|every hour, encrypted| B[Storage at a second company, kept 2 days]
  A -->|every night, encrypted| C[Storage at a second company, kept 14 nights]
  A -->|every month: sales, payments, refunds, log and all invoices, encrypted| D[Tax archive, kept 10 years, cannot be overwritten]
  C -->|every morning| E[Computer in the Philippines]
  D -->|every morning| E
```

Every night the system compares the copies with the live database. Twice a year the owner restores one and writes down the result.

---

# System description

Fill in the lines and sign.

| | |
|---|---|
| Registered name of the business | |
| TIN and branch code | |
| Registered address | |
| Name of the system | Pickleball booking and invoicing system |
| Version, and date of this description | |
| Internet address | |
| Owner and user of the system | The business above. It is not sold or lent to others |
| Made by | |
| Named person for questions, phone, email | The owner: |

## What it does

It takes bookings of pickleball courts from players on the internet and at the counter, records payments that arrived in the venue's own GCash, Maya or bank account, and issues the invoice for each paid booking. It does not move money, and it does not keep the general ledger. The sales list goes to the bookkeeper as a file.

## Where it runs

| Part | Description |
|---|---|
| Program | One program, written in Rust, with web pages in React |
| Database | PostgreSQL 18 |
| Hosting | Railway Corp., data centre in Singapore |
| Email | Resend |
| Second storage | Cloudflare R2, encrypted copies |
| Records in the Philippines | Encrypted copy of every night, and a tax archive of every month, on a computer at: |
| Access | By web browser, over an encrypted connection. The database cannot be reached from the internet |

## Records

| Record | Content |
|---|---|
| Invoice | Registered name, "VAT Reg TIN" with branch code, address, the word "Invoice", number, date, buyer, description, quantity, price per hour, price before VAT, legal discount with ID number, sales with VAT, sales free of VAT, zero-rated sales, VAT as its own line, total, payment received, certificate number with its date and range, permit number |
| Credit memo | The same, and the number of the invoice that it corrects |
| Payment receipt | Before the permit only. Says "THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX" |
| Sales list | Date, document, number, customer, TIN, address, description, price before VAT, discount, net sales, VAT, total |
| Discount list | Date, name, kind of legal discount, ID number, price, discount, VAT, total, invoice number |
| Payment list | Date, method, reference number, amount due, amount, decision, by whom, when |
| Activity log | Number, moment, who, what with old and new value, reason |

All lists can be downloaded as .csv for any period. Invoices are stored as PDF. Amounts are exact decimal numbers. VAT is rounded once, on the total of an invoice.

## Controls

| The rule asks for | How the system does it |
|---|---|
| Numbers without gaps or repeats | Part 2 of the process chart |
| Posted entries never change | The database refuses changes to and deletion of invoices, credit memos and log entries, also with the system's own login |
| Every record names its user | Each person has an own account. Each payment, refund and log entry names it |
| Password change every 30 days, one active terminal for each user | Part 5 of the process chart |
| Protected activity log | Part 6 of the process chart |
| Export of sales data | .csv, see above |
| Backup that is never overwritten, labelled, logged and tested | Part 7 of the process chart. Each copy has its period in its name and a list of its contents with check numbers |
| Changes to the system are controlled | Each change passes automatic tests of these rules, runs on a test copy first, and goes live only by the owner's hand. Every version can be found again |

Name, signature and date: ______________________________
