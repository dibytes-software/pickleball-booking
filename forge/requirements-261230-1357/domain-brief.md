# Domain brief — pickleball court booking, Philippines

Checked: 2026-12-30 · Jurisdiction: Philippines · Status: research, not legal or tax advice.
Nothing here is a requirement until the owner accepts it in `client-review.md`. Tax items also need the owner's accountant.

"Official text" = I read the issuance itself (scans were read with OCR). "Secondary" = a law firm, audit firm or vendor page only.

## 1. Questions that carry the most risk

1. **Which BIR route?** A PDF the app designs is not an invoice because it looks like one (§3.1). This changes the build size and the launch date.
2. **How big are yearly sales, and is the business VAT-registered?** Under ₱3M a year and non-VAT is exempt from mandatory e-invoicing. At ₱400 an hour, ₱3M is 7,500 court hours a year, about 20 a day across all courts.
3. **When is the sale invoiced: when payment is approved, or when they play?** Sources disagree (§3.3). It decides which email carries the invoice and what a cancellation has to undo.
4. **How is a senior or PWD discount split on a shared court?** The discount applies (§3.4). The split is not written in the texts I read.
5. **One venue, or software for many venues?** Supplying invoicing software to other businesses brings a joint sworn statement and other BIR duties.

## 2. What similar venues offer

| Feature | Seen at | Proposal for release one |
|---|---|---|
| Free and taken hours per court | all | in |
| Hold with a time limit | [Big Dinks](https://big-dinks-mnl.easyweek.io/) 30 min, [Paddle & Play](https://paddle-and-play.netlify.app/) 30 min | in, 15 min (brief) |
| Pay in full, send proof, staff verify, then a confirmation email | [Picklers Camp Cebu](https://sites.google.com/view/the-picklers-camp-cebu) | in (brief) |
| Prices by time of day and day type | Picklers Camp, ₱300–₱400 after 4 PM | ask |
| Paddle and ball rental | Picklers Camp ₱100 and ₱50 an hour; Big Dinks first come, first served | ask |
| Policy: no refunds; reschedule for heavy rain and similar events | Picklers Camp; Big Dinks is non-refundable | ask |
| Open play, coaching, tournaments, memberships | Paddle & Play | out, ask to confirm |
| Payment service that confirms by itself (PayMongo) | Paddle & Play | out; it would remove the clerk's queue, for a fee per payment |

## 3. Rules that apply

### 3.1 What counts as a valid invoice

| # | Rule | Source |
|---|---|---|
| R-1 | An e-invoice must come from accounting or invoicing software **registered or accredited with the BIR**, as structured data, sent electronically. A PDF by email is fine. "A photo or scanned copy … of a paper invoice … is not an electronic invoice." | RR 11-2025 §2(1), [official text](https://bir-cdn.bir.gov.ph/BIR/pdf/RR%20No.%2011-2025.pdf) |
| R-2 | Invoices typed in Word, Excel, Google Docs or similar are not valid e-invoices. | [RMC 98-2026](https://bir-cdn.bir.gov.ph/BIR/pdf/RMC%20No.%2098-2026%20redacted.pdf) IV.4, official text |
| R-3 | Businesses selling online must issue e-invoices. "Property and space rentals" are named. **Micro taxpayers are exempt** and issue a registered manual invoice instead; they may still opt in. | RR 11-2025 §3(C)(1), §4, official text |
| R-4 | Micro = yearly gross sales under ₱3M, net of VAT. Small = ₱3M to under ₱20M. VAT-registered businesses without a sales history were first classed as small. | [RR 8-2024 summary](https://bir-cdn.bir.gov.ph/BIR/pdf/RR%208-2024.pdf), official |
| R-5 | The start date moved from 31 Dec 2026 to **1 May 2027**. Until then, keep issuing registered or BIR-authorized invoices. | [RMC 123-2026](https://bir-cdn.bir.gov.ph/BIR/pdf/RMC%20No.%20123-2026-redacted.pdf), official text |
| R-6 | No e-invoice without a **Permit to Issue (PTI)**. Own system: Acknowledgement Certificate plus PTI, about 20 working days after complete papers, then EIS certification within 6 months. A major version or a new platform needs a new PTI. | [RMO 34-2026](https://bir-cdn.bir.gov.ph/BIR/pdf/RMO%20No.%2034-2026_redacted%20(1).pdf) VII, IX, XII, official text |
| R-7 | Papers for your own system: notarized sworn statement, process flowchart (numbering, credit memos, user access, backup, audit trail), sample invoice and credit memo, copy of the certificate. | RMO 34-2026 IX.1, official text |
| R-8 | If an online seller also has a counter, e-invoicing covers **both**, so walk-ins too. | RMO 34-2026, official text |
| R-9 | An accredited provider can file the permit for you. As of 19 Nov 2026 the BIR had **not published any accredited provider**; I found no price. | [HashMicro](https://www.hashmicro.com/ph/blog/bir-esp-accreditation/), secondary, vendor |
| R-10 | Software for "ordering, **booking, collection**, receipting/invoicing" is named as a *component* of an accounting system that must be registered (certificate in 3 working days). So this app may need registering **even if invoices stay on paper**. | [RMO 9-2021](https://bir-cdn.bir.gov.ph/local/pdf/RMO%20No.%209-2021.pdf) III.3, IV.2, official text; how it applies here: accountant |

### 3.2 What the invoice must say and how it behaves

| # | Rule | Source |
|---|---|---|
| R-11 | Registered name; "VAT Reg TIN" or "Non-VAT Reg TIN" with branch code; registered address; the word **Invoice**; date; serial number; quantity, unit cost, description; total; VAT as its own line; space for the buyer's name. For consumers, the buyer's address and TIN are not required. | RR 7-2024 §6(B), [scan of the signed text](https://ph.one-line.com/sites/philippines/files/2024-05/ONE%20TAX%20ADVISORY%20RR%207-2024_merged.pdf) |
| R-12 | System-made invoices also show the certificate number, series range and date issued. A second copy says **REPRINT**. The PTI number goes on within 30 days of the permit. | RR 7-2024 §6(B)(21); RMO 34-2026 VII.3(f) |
| R-13 | Discount sales also show the ID number and the breakdown of the 20% and the VAT exemption. No signature is needed for online purchases by seniors and PWDs. | RR 7-2024 §6(B)(18), official text |
| R-14 | Payment receipts and similar papers must say **"THIS DOCUMENT IS NOT VALID FOR CLAIM OF INPUT TAX."** | RR 7-2024 §6(B)(15), official text |
| R-15 | An e-ticket can be both invoice and proof of payment if it has the word "Invoice" and every item in R-11. So one email can carry the QR code and the invoice. | RR 7-2024 §6(C), official text |
| R-16 | An issued invoice is never deleted or edited. Less money = credit memo. More money = a new invoice. | RMC 98-2026 IV.8, official text |
| R-17 | System down: issue a manual invoice, then replace it with an e-invoice that cites its number. | RMC 98-2026 IV.11, official text |
| R-18 | A registered system must control numbering, never change posted entries, stamp every record with the user, keep a protected log, and export sales as .csv or .dat. The form also lists 30-day password changes and one active terminal per user. | RMC 5-2021 Annex B, [copy of the official text](https://machicagroup.com/wp-content/uploads/2021/08/RMC-No.-5-2021_w_attachments.pdf) |
| R-19 | Penalty for not issuing a proper invoice: ₱1,000–₱50,000 and 2–4 years in prison. | RR 7-2024 §8(3), Tax Code §264(a) |

### 3.3 When an invoice is due

| # | Rule | Source |
|---|---|---|
| R-20 | VAT sellers: every sale. Non-VAT sellers: every sale of ₱500 or more, any sale if the buyer asks, and one invoice for the day's smaller sales if they add up to ₱500. | RR 7-2024 §6(A), [RMC 77-2024](https://bir-cdn.bir.gov.ph/BIR/pdf/RMC%20No.%2077-2024.pdf) Q1–Q3, official text |
| R-21 | **Online sellers issue an invoice or receipt for all sales**, with no minimum. | RA 11967 §23(h), [text](https://www.alleba.com/laws/ra-11967) |
| R-22 | One invoice per sale. It may also state that payment was received. | RMC 77-2024 Q15–Q16, official text |
| R-23 | Paid now, played later: **unsettled.** KPMG says no invoice is due on advance payments before the service; a Respicio commentary says one is. I did not find the answer in the official texts I read. | [KPMG](https://kpmg.com/ph/en/home/insights/2024/05/ease-of-paying-value-added-tax.html) and [Respicio](https://www.respicio.ph/commentaries/bir-invoicing-rules-issuing-sales-invoices-for-partial-payments-and-compliance-requirements), both secondary, seen as search summaries |
| R-44 | **VAT from the first day.** A business that has "reasonable grounds to believe" its next 12 months of sales will pass ₱3M must register for VAT. With 5–8 courts at ₱400 and 8 paid hours a day, that is about ₱5.8M–₱9.3M a year. | RA 11976 (Tax Code §236(F)(1)), [text](https://lawphil.net/statutes/repacts/ra2024/ra_11976_2024.html); also [Grant Thornton](https://www.grantthornton.com.ph/alerts-and-publications/technical-alerts/tax-alert/2024/implementation-of-the-amendments-introduced-by-eopt-act-on-vat-and-percentage-tax/), [SunStar](https://www.sunstar.com.ph/cebu/tax-notes-ease-of-paying-taxes-act-is-here-salient-changes-to-vat-and-percentage-tax-rules) |
| R-24 | The ₱500 and ₱3M amounts are adjusted for inflation every three years, first due January 2027. I found no new figures. | RA 11976 §§109(CC), 237 |

### 3.4 Discounts required by law

| # | Rule | Source |
|---|---|---|
| R-25 | **Senior citizens:** 20% and VAT-exempt on "fees, charges and rental for sports facilities or equipment", with badminton courts and table or lawn tennis as examples. | [RR 7-2010](https://dev.lawyerly.ph/laws/55830); RA 9994 rules, Art. on recreation centers, [text](https://lawphil.net/statutes/repacts/ra2010/ra_9994_2010.html) |
| R-26 | Only for the senior's own use: "Only that portion of the gross sales exclusively used, consumed or enjoyed by the Senior Citizen". A promo and the 20% do not add up; the better one applies. | RR 7-2010 §7 |
| R-27 | **PWD:** the same at recreation centers. ₱1,120 with VAT → ₱1,000 → less 20% → ₱800. Non-VAT seller: ₱1,120 less 20% = ₱896. | [RR 5-2017](https://ncda.gov.ph/?p=7758) §§3–4 |
| R-28 | **National athletes and coaches:** 20% at recreation centers. **Medal of Valor awardees:** 20% at recreation and sport centers. Athletes and coaches still pay VAT: the 20% comes off the price before VAT, then VAT is added ([PwC](https://www.pwc.com/ph/en/tax/tax-publications/taxwise-or-otherwise/2021/a-much-deserved-privilege.html) on RR 13-2020, secondary). For Medal of Valor the text names no VAT exemption. | [RA 10699](https://lawphil.net/statutes/repacts/ra2015/ra_10699_2015.html), [RA 9049](https://lawphil.net/statutes/repacts/ra2001/ra_9049_2001.html) §2(5) |
| R-29 | Keep a separate record of discount sales: name, ID number, gross, discount, date, invoice number. Without the name and ID number the deduction is refused. | RR 7-2010 §7(6); RR 5-2017 §5.1 |
| R-30 | **Online orders count too**, and recreation centers are named. A senior or PWD says so before ordering and sends a copy of the ID, shows the original when the service starts, and may be charged the full price without it. A senior may show any government ID with name, picture, birth date and nationality; the owner decided to accept only the senior citizen card (A-120), which is stricter. Refusing the discount online falls under RA 9994: the first time ₱50,000 to ₱100,000 and 2 to 6 years in prison. We take the ID number instead of a copy (A-34) and check the original; question 4 asks the accountant about that. | [JMC 01-2022](https://aseanconsumer.org/read-legislation-joint-memorandum-jmc-no-01-s-2022-or-the-guidelines-on-the-provision-of-the-mandatory-statutory-benefits-and-privileges-of-the-senior-citizens-and-persons-with-disabilities-on-their-purchases-through-online-e-commerce-and-phone-callsms) §§4, 6.1, 6.5–6.7, 9, official text; [RA 9994](https://lawphil.net/statutes/repacts/ra2010/ra_9994_2010.html) §7; the ID number for the BIR: RR 8-2023 via [Grant Thornton](https://www.grantthornton.com.ph/insights/articles-and-updates1/tax-notes/signature-of-scs-and-pwds-on-qualified-transactions-on-online-purchases-no-longer-required/), secondary |

### 3.5 What the public page must show

| # | Rule | Source |
|---|---|---|
| R-31 | An electronic copy of the BIR Certificate of Registration, easy to find. | RR 7-2024 §5(H), official text |
| R-32 | Business name, address, a phone number, a valid email, and prices. Also a way to complain. | RA 11967 §23(a), (f), (i) |

### 3.6 Records and personal data

| # | Rule | Source |
|---|---|---|
| R-33 | Keep accounting records **5 years** from the tax return deadline. The older registration form for accounting systems still says 10 years for system backups; which one wins is a question for the accountant. | RA 11976 §33 (Tax Code §235), [text](https://lawphil.net/statutes/repacts/ra2024/ra_11976_2024.html); RMC 5-2021 Annex B(7) |
| R-34 | Collect only what is needed, say why, keep it only as long as needed, protect it, let people see, correct and delete it. Companies that process it for you (hosting, email) are your responsibility. | RA 10173 §§11, 14, 16, 20, [text](https://lawphil.net/statutes/repacts/ra2012/ra_10173_2012.html) |
| R-35 | Senior and PWD ID numbers are *sensitive* personal information: issued by the government to one person. | RA 10173 §3(l) |
| R-36 | A serious leak must be reported to the privacy commission and the people affected. The 72-hour limit comes from the rules and Circular 16-03. | RA 10173 §20(f); 72 hours: secondary |
| R-37 | Registering with the commission is needed at 250 employees or 1,000 people's sensitive data. Below that, a notarized exemption form. | NPC Circular 2022-04, secondary; the site refused my download |

### 3.7 Where the system runs, and changing it

| # | Rule | Source |
|---|---|---|
| R-38 | A site hosted on a foreign server is expected, but the business must "maintain their records within the Philippines". Records on a foreign server alone "are not considered to be records in the Philippines"; a readable copy kept here may be accepted. Backup copies must be in the Philippines. Keeping them elsewhere needs written permission, and using another company to keep records means telling the BIR first. | RR 9-2009 §6.2.1–6.2.5, §6.3.1, [text](https://dev.lawyerly.ph/laws/48854), [BIR digest](https://bir-cdn.bir.gov.ph/BIR/pdf/48343rr%209-2009.pdf) |
| R-39 | A new permit is needed after a "material change": platform, architecture, owner or provider, major version, the part that makes invoices, or the hosting or cloud environment. | RMO 34-2026 II.11, IV.3, official text |
| R-40 | Changes to the system are reported to the BIR **before** they go live. | RR 9-2009, BIR digest |
| R-41 | A changed record shows who changed it, when, the old details, the new details and the reason. | RR 9-2009 §5.5.1(e) |
| R-42 | Backups never overwrite an earlier period. They are labelled, logged and test-restored from time to time. | RR 9-2009 §6.1.4 |
| R-43 | The sales journal needs: date, customer TIN, customer name, address, description, invoice number, amount, discount, VAT, net sales. | RR 9-2009 §5.4(C) |

## 4. Three ways to meet the invoice rule

| | A. Paper invoice, the app records it | B. The app is your invoicing system | C. An accredited provider issues it |
|---|---|---|---|
| Who issues the invoice | The clerk, from a BIR-approved booklet | The app | The provider, from the app's data |
| What the email carries | Confirmation, QR code, payment receipt marked as in R-14, and the invoice number | Confirmation, QR code **and the invoice** | Confirmation, QR code, and the provider's invoice |
| Legal until | 30 Apr 2027 for everyone; no end date for micro | No end date | No end date |
| Before launch | Accountant confirms R-10 | Certificate, permit, about 20 working days; EIS certification within 6 months | A provider must exist first (R-9) |
| Everyday cost | Writing each invoice by hand | Papers again for every major change to the app | A fee, unknown |

**Suggestion was:** launch with A, and store every sale from day one in the shape B and C need.
**Owner decision (rev 3): B, the emailed invoice from day one.** Paper stays as the backup before the permit arrives and during downtime. RMC 123-2026 allows early e-invoicing, but says the opening of the BIR permit site will be announced separately, and RMO 34-2026 takes effect 15 days after it is published (stamped 21 Dec 2026).

## 5. For the accountant

The owner's accountant or bookkeeper answers these before the first emailed invoice (client review A-50). A one-page version to send: `accountant-questions.pdf`.

1. We expect about ₱5.8M–₱9.3M in the first year. Do we register for VAT from the first day (R-44)?
2. Does this app need registering under RMO 9-2021 even if invoices stay on paper?
3. Is the invoice dated when payment is approved or on the day of play?
4. We take 20% off the **whole** court when a senior or PWD books. The rule speaks of their own use only. Is all of it a senior discount, or only their share? If we become VAT-registered, how much of the fee is VAT-exempt? Online we take the ID number and check the card before play. Is that enough, or do we need a copy of the card (R-30)?
5. How do we document a cancellation or a move to another day?
6. Will the BIR class this app as part of an accounting system (certificate) or as sales software (accreditation)?
7. Do records and backups stay 5 or 10 years?
8. The live system would run in Singapore, with a full copy here every night. Do we need written permission, or only to notify the BIR (R-38)?

## 6. Words we will use

| Say | Meaning | Avoid |
|---|---|---|
| Hold | A slot kept for a player for 15 minutes while they pay | reservation, lock |
| Proof | The payment screenshot plus the reference number | receipt, slip |
| Payment to check | A proof waiting for a clerk | ticket, request |
| Approve / Reject | The clerk's decision on a proof | verify, decline |
| Booking | A court, a date and hours that belong to someone | appointment |
| Walk-in | A booking the clerk enters at the counter | manual booking |
| Block | Hours nobody can book, such as repairs | maintenance booking |
| Check-in | Scanning the QR code at the door | validation |
| Invoice | The BIR document that proves the sale | official receipt, OR |
| Payment receipt | Says we received the money; not a tax invoice | invoice |
| Credit memo | The document that lowers or cancels an invoice | void, delete |
| Clerk / Owner | The two kinds of staff | admin, user |
