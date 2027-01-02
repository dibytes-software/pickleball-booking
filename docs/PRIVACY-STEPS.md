# Privacy: what to do, step by step

For the owner, who is the named person for privacy at this venue and does every step here. The law is the Data Privacy Act of 2012 (RA 10173). This page is not legal advice.

| Someone or something | Go to |
|---|---|
| "What do you have about me?" | [Show](#someone-asks-what-we-keep) |
| "My number is wrong" | [Correct](#someone-asks-for-a-correction) |
| "Forget me" | [Delete](#someone-asks-to-be-forgotten) |
| Data was seen, lost or taken | [A leak](#a-leak) |
| The venue closes or leaves this app | [The service ends](#the-service-ends) |

**The app serves venues of other owners too?** Then each owner does these steps for their own venue, in their own **Settings**. The person who looks after the app handles the data of those venues for them, which the law wants in a written agreement. At a leak that person tells every owner whose venue may be touched, at once, because the 72 hours run for each of them.

## What we keep, and how long

| What | How long | Why |
|---|---|---|
| Name, court, hours, price | 10 years after the year of the sale | Tax records, see below |
| Company details on an invoice; ID number for a legal discount | The same | Tax records |
| Email, mobile number, payment screenshot, private link | 6 months after the day of play | Questions and complaints |
| Holds that were never paid | 30 days | Nothing was sold |
| Copies outside the app, without screenshots | 2 days for hourly ones, 14 nights for nightly ones | To get the data back |
| Tax archive, without contact details | 10 years | Tax records |

The tax rules ask for records to be kept. The 10 years are our own rule: the law says 5, an older form of the BIR says 10, and the accountant has the question (R-33). If the answer is 5, this page, the page "About" and the app change together.

Others that hold data for us: Railway (everything, in Singapore), Cloudflare (encrypted copies; if a bucket for downloads is set up, also the file of "Download everything", for at most 5 hours after an owner asked for it, and our key does not encrypt that one), Resend (emails, 30 days). None of them may use it for anything else.

ID numbers of seniors and persons with disability are sensitive. Below 1,000 people, the commission asks for a notarized exemption form; from 1,000 on, for registration. Count them once a year on the discount list.

## Someone asks what we keep

Answer within 15 working days, and sooner if you can.

1. **Is it really this person?** Ask them to write from the email address they booked with, or to come to the counter with an ID. Never send anything to a new address.
2. **Personal data**, type the email or the mobile number, **Find**.
3. Write back what you see: which bookings, how many emails and pictures, what stays because of the tax rules, and the table above.
4. Note it in [the list](#the-list-you-keep).

## Someone asks for a correction

1. Check that it is this person, as above.
2. Open the booking and change the name, email or mobile number there. The log keeps who changed it, when and why.
3. If the name or company on an invoice is wrong, use **Correct the invoice**. The app cancels the old one with a credit memo and makes a new one. An issued invoice is never changed.
4. Tell the person that it is done, and note it in the list.

## Someone asks to be forgotten

1. Check that it is this person, as above.
2. **Personal data**, type the email, **Find**. Then again with the mobile number, because a person can have booked with two addresses.
3. Bookings still to come: agree first what happens to them. Without an email address the person gets no message about them.
4. **Delete personal data**, and type your code. Email, mobile number and screenshots are gone at once.
5. Resend deletes its emails by itself after 30 days. The copies are gone after at most 14 nights, and Railway's own backups after about 4 weeks. Do **not** restore an older copy in that time without deleting this person again. The list tells you whom.
6. Write back: what was deleted, that invoice data stays for 10 years with our tax records, and that the last copy is gone within 30 days.
7. Note it in the list.

If the person is not satisfied, they can write to the National Privacy Commission: [privacy.gov.ph](https://privacy.gov.ph).

## A leak

A leak is any case in which personal data was seen, changed, lost or taken by somebody who should not have it. Examples: a clerk's password was stolen, a list was sent to the wrong person, a laptop with a download is gone, a log entry was changed behind the app's back, Railway reports a break-in.

**You have 72 hours from the moment you know of it, or have good reason to believe it.** Write down that moment now.

### In the first hour

1. Switch off the accounts involved: **Settings**, **Staff**, open the person, take away the tick at **This person can sign in**, save. The person is out at once, on every device.
2. **Replace the secrets** that may have been seen, starting with the database and the mail key: [RUNBOOK, part 6](RUNBOOK.md#6-replace-a-secret). If you do not know which, replace all.
   **More than one venue, and somebody may have had `DATABASE_URL` or the program itself?** Look at the list of venues too. Railway, service `postgres`, tab **Data**, **Query**: `select * from other_venue;` Every line has to be a venue that you added. Then `delete from venue_place returning database;`, and deploy service `app` again. Somebody could have left an account in one of the empty databases that wait for new venues. Now none of them is given to anybody, and new ones are made. Keep the old ones until all of this is over, then `drop database` for each name that was shown.
3. **Keep the traces.** Download the activity log. At Railway, service `app`, tab **Logs**, download the last days; they are only kept for 30. Take pictures of everything unusual. Do not delete or "clean up" anything.

### On the first day

4. **Find out whose data it was.** Which people, how many, which details, since when? The log shows what each account did. If somebody had the database, assume everybody in it.
5. **Decide if it is serious.** Tell the commission and the people if all three are true:
   - it concerns sensitive data, or data that could be used to pretend to be someone: ID numbers, payment screenshots, passwords;
   - somebody who should not have it may really have it;
   - it could do real harm to the people.

   If you are not sure, treat it as serious. Ask a lawyer if you can reach one, but do not wait for that.

### Within 72 hours, if it is serious

6. **Tell the commission** through its breach report page at [privacy.gov.ph](https://privacy.gov.ph). Say: what happened and when you knew, how many people and which details, what you did, what you will do, and how to reach you. You may add details later. Do not wait until you know everything.
7. **Tell the people**, each by email, or by phone if the address may be wrong. Use the text below. Do not put anyone's details into the message.

   > On [day] we learned that someone may have seen data of people who booked with us. It concerns your [name, email, mobile number, payment screenshot, ID number]. We have [switched off the account and replaced all keys]. Please be careful with messages that ask for money or codes in our name: we never do that. If you see something odd in your wallet or bank account, call them first. Questions: [phone, email]. [Owner's name]

### Afterwards

8. If data was changed or deleted: [restore](RUNBOOK.md#5-restore).
9. Write down what happened, what it did, and what you changed so that it does not happen again. Keep this also for leaks that were not serious. The commission may ask for the list of the year.

## The service ends

1. Do [RUNBOOK, part 9](RUNBOOK.md#9-closing-down) first. The tax records stay for 10 years, in the Philippines, with the key to open them.
2. Tell people on the site, at least 30 days before, that it closes, and until when they can ask.
3. Six months after the last day of play nothing but tax data is left in the app. Then delete the project at Railway and the account at Resend.
4. Note who has the two disks and the key, and the year when they can be destroyed.
5. In that year, destroy both disks and the key, and write down that you did.

## The list you keep

One table on paper or in a file that only you can open. The app does not keep it, because the point of deleting is that the app no longer knows the person.

| Day | What was asked, or what happened | First letters and the last 4 digits of the mobile number | What was done | Finished on |
|---|---|---|---|---|

## Try it once before opening

On the test copy, with a made-up person: book as "Mia Lopez", then go through show, correct and delete. Then read "A leak" once and check that you can do steps 1 to 3 from memory. Tick NFR-23 in [RUNBOOK, part 10](RUNBOOK.md#10-waits-for-the-owner).
