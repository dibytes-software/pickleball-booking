# Running the booking app

For the owner. The owner does every step here and is the named person for all of it. You need a Windows computer and a browser. You never need Docker, and you never change code.

> **Not clicked through yet.** No account existed when this was written, on 31 December 2026. The parts about our own program, copies and scripts are tried on every change. The clicks at Railway, Cloudflare, Resend, GitHub and the watcher come from their documentation. Your first installation on the test copy is their first test. If a button has another name, write it down here.

| I want to | Go to |
|---|---|
| Know what an alarm means | [1. An alarm arrives](#1-an-alarm-arrives) |
| Set everything up | [2. First installation](#2-first-installation) |
| Put a new version live | [3. Update](#3-update) |
| Go back to the version before | [4. Undo](#4-undo) |
| Get the data back | [5. Restore](#5-restore) |
| Replace a password or key | [6. Replace a secret](#6-replace-a-secret) |
| Get back into my account | [7. The owner is locked out](#7-the-owner-is-locked-out) |
| Do the regular checks | [8. Monthly, every 6 months, yearly](#8-monthly-every-6-months-yearly) |
| Close down | [9. Closing down](#9-closing-down) |
| React to a leak | [PRIVACY-STEPS.md](PRIVACY-STEPS.md#a-leak) |
| File with the BIR | [BIR-FILING.md](BIR-FILING.md) |

## What runs where

| What | Where | What is there |
|---|---|---|
| Live site and test copy, each with its own database | Railway, Singapore | Everything |
| Hourly copy, nightly copy, monthly tax archive | Cloudflare R2 | The same, encrypted, without payment screenshots |
| Nightly copy and tax archives again | Your computer in the Philippines | The same encrypted files |
| Emails to players and staff | Resend | Emails of the last 30 days |
| Alarms | UptimeRobot and Healthchecks.io | Only "alive" and "done" signals |
| The code and its checks | GitHub | No data. One secret: the key that makes versions, see [part 12](#12-the-rules-at-github) |

All accounts are in the owner's name, with the owner's email and a second step. Nobody else owns one.

**Keep these in two safe places that are not this computer**, for example printed in a safe and in a password manager:

1. The file `copies-key.txt`. It opens every copy. Without it, no copy can ever be read, and nobody can make a new one.
2. The backup codes of your account in the app.
3. The backup codes of Railway, Cloudflare, Resend, GitHub and the two watchers.

## 1. An alarm arrives

| The watcher says | What it means | Do this first |
|---|---|---|
| `site` is down | The site or its database does not answer | Open the site. Then Railway, project, environment `live`, service `app`, tab Deployments. A new version from today: [undo](#4-undo). `postgres` is red: open its logs, choose Restart, and if that does not help, [restore](#5-restore). Everything at Railway is red: see [status.railway.com](https://status.railway.com). Staff work from the morning email and with paper invoices until it is back. |
| `hourly-copy` is late or failed | For more than 90 minutes no copy has left Railway, or none of one venue | Service `app`, tab Logs, search `copies`. Often the key for the storage has ended: [replace it](#6-replace-a-secret). |
| `nightly-copy` is late or failed | This night's copy is not on the computer in the Philippines | Is that computer on and online? Open `fetch-nightly.log` in the copies folder; the last line says why. Start `fetch-nightly.ps1` by hand. |
| `emails` failed | An email has waited more than 30 minutes | See [resend.com/emails](https://resend.com/emails) and Resend's status page. Bookings go on, and the emails go out by themselves within 3 days. Does the log say `this venue has sent its share of today`? A venue sends at most 300 emails of one kind within 24 hours, and the line names the kind. Does it say `email dropped, too many did not arrive today`? Somebody sends proofs with addresses that do not exist, and Resend would pause the account of all venues. So after 5 that did not arrive, "We are checking your payment" stops for a day, and a rejection leaves only if the first email for that booking arrived. Invoices go on. Look in **Log** of that venue who causes so many. The rest leaves by itself as soon as there is room, only "We are checking your payment" does not. |
| `emails` or `nightly-check` is late | The app is not working in the background | Service `app`, tab Logs. Then Deployments, three dots, Restart. |
| `nightly-check` failed | A log entry was changed, a copy differs, a paid booking has no email, or `SECRET_KEY` does not open the secrets of the authenticator apps | Service `app`, tab Logs, search `nightly`. The lines say which of the four. `secrets` is wrong: enter the key before as `SECRET_KEY_BEFORE`, as in [part 6](#6-replace-a-secret). After a restore, look at [After every restore](#after-every-restore), step 4, first. Otherwise a changed log entry means that somebody reached the database: treat it as [a leak](PRIVACY-STEPS.md#a-leak). |

**More than one venue?** `site` watches only the first one, so each of the others has a monitor of its own, see [part 11 A](#a-add-a-venue). Every other alarm stands for all of them, and the line in the log says which one it is: `"venue":"venue_…"`. A line without that belongs to the first venue. Look for lines of every venue, also when you have found one: trouble at a second venue gives no second alarm.

Write down every alarm in one list: when, what, what you did.

## 2. First installation

Allow one day for the test copy. Do everything for the test copy first, then parts C to H once more for the live site, with new values each time. Before you apply the plan of part F for the live site, do [Update](#3-update) once: that makes the version the live site is built from. No value is used twice.

### A. Accounts and programs

1. Make accounts at [GitHub](https://github.com), [Railway](https://railway.com) (plan Pro, which keeps the error logs for the 30 days we promise; Hobby keeps them for 7), [Cloudflare](https://dash.cloudflare.com), [Resend](https://resend.com), [Healthchecks.io](https://healthchecks.io) and [UptimeRobot](https://uptimerobot.com). Turn on the second step in each.
2. Open PowerShell and run:

   ```powershell
   winget install Git.Git OpenJS.NodeJS.LTS FiloSottile.age PostgreSQL.PostgreSQL.18 Rclone.Rclone
   npm install --global @railway/cli
   ```

   Close PowerShell and open it again. `age --version` must say 1.3 or higher.
3. Get the code: `git clone https://github.com/Jss-on/pickleball-booking C:\booking`

### B. The key for the copies

1. Run `age-keygen -pq -o copies-key.txt` once. It prints a long public key that begins with `age1pq1`.
2. Put `copies-key.txt` in your two safe places, then delete it from this computer.
3. Keep the public key for part E. It can only close copies, not open them, so it is not a secret.

The test copy and the live site may use the same public key.

### C. The storage outside Railway

1. Cloudflare, **R2 Object Storage**, **Create bucket**. Name: `pickleball-live` or `pickleball-test`. Location: Asia-Pacific.
2. In the bucket, **Settings**, **Bucket lock rules**, add one: prefix `tax_archive/`, keep for 3650 days. Now nobody can change or delete a tax archive, you included.
3. In the same place, **Object lifecycle rules**, add two: delete `hourly/` after 3 days, and `nightly/` after 16 days. The app deletes them earlier itself; this is for the case that it cannot.
4. **Manage API tokens**, make two, each for this one bucket only:
   - `app`: Object Read & Write. Note the access key, the secret and the S3 address.
   - `manila`: Object Read only. For the computer in the Philippines.
5. Only when **Download everything** breaks off, which happens when it takes longer than 15 minutes: a bucket for downloads. The file in it is not encrypted, so it gets a bucket and a key of its own.
   - **Create bucket**, named `pickleball-live-downloads` or `pickleball-test-downloads`. Location: Asia-Pacific. Leave public access off.
   - **Settings**, **Object lifecycle rules**, add one without a prefix: delete after 1 day. It counts for every venue. The app deletes each file itself after 4 to 5 hours; this is for the case that it cannot.
   - **Manage API tokens**, make one more for this bucket only: `downloads`, Object Read & Write. Never let `manila` or `app` open this bucket.
   - Enter all three values in part G. The app does not start if this is the bucket of the copies.

### D. The watcher

At Healthchecks.io, make one project for each environment and four checks in it. Copy the ping address of each.

| Check | Schedule | Grace time |
|---|---|---|
| `hourly-copy` | every 1 hour | 35 minutes |
| `emails` | every 5 minutes | 5 minutes |
| `nightly-check` | cron `0 4 * * *`, time zone Asia/Manila | 3 hours |
| `nightly-copy` | cron `0 6 * * *`, time zone Asia/Manila | 2 hours 30 minutes |

Under **Integrations**, let it write to your private email and to your phone. Use an address that does not belong to the site's own domain.

At UptimeRobot, add an HTTP(s) monitor named `site` for `https://<your address>/readyz`, every 5 minutes. It also counts how many percent of the time the site was up.

### E. Emails

1. Resend, **Domains**, **Add domain**. Enter the lines it shows at the company where you bought your address. Wait for "Verified".
2. **API keys**, **Create**: permission "Sending access", only this domain. One key for each environment. A key with "Full access" would let the app ask whether an email went out already, when a whole day of answers was lost. But whoever gets hold of it can read every email of the account, so it is not worth it.
3. **Webhooks**, **Add**: `https://<your address>/hooks/resend`, with the events sent, delivered, bounced, complained, failed, suppressed and delivery delayed. Without "sent", an email could go out twice. Copy the signing secret.

### F. Railway

1. In PowerShell:

   ```powershell
   cd C:\booking
   npm install --no-save railway@3.26.0
   railway login
   railway init --name pickleball-booking
   railway environment new test-copy
   ```

2. Railway names the first environment `production`. In the project at railway.com, under **Settings**, **Environments**, rename it to `live`. The two names must be exactly `test-copy` and `live`. Railway must also be allowed to read the code. Two things are needed: the GitHub account that your Railway account is linked to can read the repository `Jss-on/pickleball-booking`, and Railway's app (https://github.com/apps/railway-app) may read this repository. Then run:

   ```powershell
   railway config plan --environment test-copy
   ```

   The plan must name the right environment and show a service `app` and a database `postgres`, both new. Then run `railway config apply --environment test-copy`. If it says that changes failed, plan again: it shows what is still missing. If that is only the source of `app`, Railway may not read the code yet. Until it can, a version goes up by hand, from a fresh copy of the branch `test-copy`: `railway up --environment test-copy --service app`.
3. Workspace, **Usage**, **Usage limits**: set the email alert to 16 dollars. That is 80% of the 20 dollars included. Leave the hard limit empty, because it would switch the site off.
4. Service `postgres`, **Backups**: choose **Enable PITR**, which lets you go back to any minute of the last 4 weeks. After that, look at the schedule. Railway turns on daily, weekly and monthly backups by itself, and again when you enable PITR. Keep daily and weekly, and turn monthly off: those are kept for 89 days, and people must be forgotten within 30. In PowerShell: `railway postgres pitr schedule set --daily --weekly --service postgres`. PITR keeps its data in a bucket named `Postgres-PITR`. The name of the environment must be in the list `history` in `.railway/railway.ts`. Never apply a plan that says "Delete bucket Postgres-PITR".
5. Service `postgres`, **Settings**, **Networking**: there must be no public access. The database can then not be reached from the internet.

### G. The settings

Service `app`, tab **Variables**. `.env.example` in the code explains each one. For each value that you make up yourself, run this and use a new result every time:

```powershell
$b = New-Object byte[] 32; [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b)
[Convert]::ToBase64String($b)              # for SECRET_KEY
-join ($b | ForEach-Object { $_.ToString('x2') })   # for passwords and METRICS_TOKEN
```

| Name | Value |
|---|---|
| `DATABASE_URL` | `postgresql://booking_app:<a password you make up>@${{postgres.RAILWAY_PRIVATE_DOMAIN}}:5432/railway` |
| `PUBLIC_URL` | The address, such as `https://test.example.ph` |
| `SECRET_KEY`, `METRICS_TOKEN` | Made up, as above |
| `SETUP_CODE` | Made up like `METRICS_TOKEN`. You type it in part H, so do not seal it. Afterwards you take it out again |
| `RESEND_API_KEY`, `RESEND_WEBHOOK_SECRET`, `MAIL_FROM` | From part E |
| `COPY_ENDPOINT`, `COPY_BUCKET`, `COPY_KEY_ID`, `COPY_KEY_SECRET` | From part C, token `app` |
| `DOWNLOAD_BUCKET`, `DOWNLOAD_KEY_ID`, `DOWNLOAD_KEY_SECRET` | Only with a bucket for downloads: from part C, step 5, token `downloads`. All three or none |
| `COPY_PUBLIC_KEY` | From part B |
| `WATCH_HOURLY_COPY_URL`, `WATCH_NIGHTLY_CHECK_URL`, `WATCH_EMAILS_URL` | From part D |
| `TEST_COPY`, `MAIL_ONLY_TO` | Not set: every email goes to the address that was typed in, also from the test copy. With `true` and an address, all emails of that environment go there instead. |

For each secret, open the three dots beside it and choose **Seal**. A sealed value can be replaced but never read again.

Then **Deploy**. If a setting is missing, the app stops at once and the log names it.

**Settings**, **Networking**, **Custom domain**: enter your address, and the line it shows at the company where you bought it.

### H. The first owner

1. Open `https://<your address>/staff/first`. Type the `SETUP_CODE` of part G, your name and your email.
2. The page leads on by itself: choose a password, scan the picture with an authenticator app and save the backup codes. Was it cut off? Open `/staff/first` and begin again. That works until an owner has a password.
3. Take `SETUP_CODE` out again: service `app`, **Variables**, delete it, **Deploy**.
4. The page **Venues** opens. There you add venues for others, see [part 11](#11-more-than-one-venue). Do you have courts of your own? **Set up your own venue** leads you through venue, courts, hours, prices, accounts and staff. Give a second person you trust an owner account. It is the easy way back when you lose your phone.

### I. The computer in the Philippines

It must be on at 6 AM or start later the same day. It gets no key that opens the copies.

1. Make a folder, such as `C:\booking-copies`, and put `fetch-nightly.ps1` from `C:\booking\ops` into it.
2. Run `rclone config`, then `n` for a new one. Name `copies`, type `s3`, provider `Cloudflare`, then the access key and secret of the token `manila` and the S3 address. Leave the rest empty.
3. Beside the script, make a text file `fetch-nightly.json`:

   ```json
   { "storage": "copies:pickleball-live", "folder": "D:\\Pickleball copies", "watcher": "<ping address of nightly-copy>" }
   ```

4. Run it once: `powershell -ExecutionPolicy Bypass -File fetch-nightly.ps1`. It must say "is here and complete".
5. Then once with `-Install` at the end, in a PowerShell that you open with a right click and **Run as administrator**, signed in as the same person as in step 2. From now on it runs every day at 6 AM, also when nobody is signed in. The computer has to be on, or asleep and plugged in.

### J. Before you open

- [ ] Book on the test copy with your own address. Its emails arrive there.
- [ ] All checks at Healthchecks.io and UptimeRobot are green.
- [ ] You have done [undo](#4-undo) and [restore](#5-restore) once on the test copy.
- [ ] You have walked through [PRIVACY-STEPS.md](PRIVACY-STEPS.md) once with a made-up person.
- [ ] The list ["Waits for the owner"](#10-waits-for-the-owner) is ticked.

## 3. Update

Every saved change is checked by GitHub. Only when all checks are green does the test copy get it, by itself, within 15 minutes. The live site changes only when you start it.

1. Read `RELEASE_NOTES.md`. If it says "file with the BIR first", go to [BIR-FILING.md](BIR-FILING.md) and stop here.
2. Try the change on the test copy: book, pay, approve, check in.
3. Choose a quiet hour. GitHub, **Actions**, **Put live**, **Run workflow**. Leave the version empty for what is on the test copy now. Open the run that appears: it waits for you. **Review deployments**, tick `live`, **Approve and deploy**. Did you not start it yourself? Then **Reject**, and find out who did.
4. The workflow shows the version that is live now and the one before. Write down the one before.
5. Railway builds for some minutes. The old version answers until the new one is ready. Service `app`, tab Deployments, must then say "Active". If the tables of only one venue cannot be changed, no venue gets the new version. The log names that venue.
6. Open the live site and look at one booking.

## 4. Undo

A version made trouble. Bookings made in the meantime stay.

**The quick way**, about 2 minutes: Railway, environment `live`, service `app`, tab **Deployments**. At the last good one, three dots, **Rollback**, confirm. Wait for "Active", then open the site.

**Use the other way** when Rollback is not offered, or when you replaced a secret after that version. Rollback also brings back the settings of that day, so the old secret too. GitHub, **Actions**, **Put live**, **Run workflow**, type the version before, and approve the run as in [part 3](#3-update).

**More than one venue, and back to a version before 1.1.0?** That version knows only the first venue and would show it at every address. First take the addresses of the other venues away: service `app`, **Settings**, **Networking**. Their data stays as it is, and they are back with the next version.

**Back to 1.1.0 itself, with 8 venues or more?** That version uses more connections, and the database has too few for the old and the new one together. Stop the running version first: at the active deployment, three dots, **Remove**. The site is away until the other one is "Active".

Then write down what was wrong and tell the person who changes the code. The next "Put live" would bring the same trouble again.

## 5. Restore

| What happened | Which way | At most this much is missing |
|---|---|---|
| The database is broken, or something was deleted | [A. To a chosen minute](#a-to-a-chosen-minute) | 5 minutes |
| That does not work, or the database service is gone | [B. From a copy](#b-from-a-copy) | 1 hour |
| All of Railway is gone for longer than you can wait | [B. From a copy](#b-from-a-copy), at another company | 1 hour, or 1 day from the computer in the Philippines |

First: tell staff to use the paper booklet, and write down the time.

**More than one venue?** Way A brings all of them back to that minute, and way B only the first. The others are closed after way B, and each start writes `IS MISSING` with their names into the log. Nobody makes an empty one in their place. **The list of the venues goes back too, in both ways.** Before the app starts with it, run this in the first database, with `psql` as in part 11 C, step 2: `delete from venue_place returning database;` Is there no such table? Then there are none of them. These places were empty then, but one may have been given to a venue since, and new ones are made by themselves. **After way A each of them is still there as an empty database. Give it another name, on the new server:** `alter database venue_1a2b3c4d5e rename to empty_1a2b3c4d5e;`, once for every name that was shown. Otherwise a venue that was added since would open empty, and its empty copies would become the newest. Then compare `select * from other_venue` with the folders `venue_…` in the storage. In each copy `about.json` says the address. Is one missing that was added since? `insert into other_venue values ('venue_1a2b3c4d5e', 'https://north.example.ph');` Is one back that has left? `delete from other_venue where address = 'https://north.example.ph';` Bring each one back with [part 11 C](#c-restore-one-venue) on the new server, within 2 days, because Cloudflare deletes an hourly copy after 3. Do "After every restore" for each venue that went back. To bring back a single venue and leave the others alone, go to part 11 C at once.

### A. To a chosen minute

1. Railway, service `postgres`, **Backups**. Choose the last minute when all was well, then **Restore to this moment**. Railway makes a new service named `postgres-restored-…`. The old one stays as it is.
2. Wait until the new service is "Active". More than one venue? Then correct the lists now, as said above, and bring single venues back only after step 4. Until then the app still works with the old service.
3. Service `app`, **Variables**. `DATABASE_URL` is sealed and cannot be read, so type both values whole, with the name of the new service. Make up a new password as in [2 G](#g-the-settings), then seal it again and **Deploy**. The app gives its own login the new password when it starts.

   | Name | Value |
   |---|---|
   | `DATABASE_OWNER_URL` | `${{postgres-restored-….DATABASE_URL}}` |
   | `DATABASE_URL` | `postgresql://booking_app:<a new password>@${{postgres-restored-….RAILWAY_PRIVATE_DOMAIN}}:5432/railway` |

4. `https://<your address>/readyz` must say `ready`. Look at the last bookings.
5. Do [After every restore](#after-every-restore).
6. On the new service, **Backups**, **Enable PITR** again. Tell the person who changes the code the new name, so that `.railway/railway.ts` gets it too.
7. After a week without trouble, delete the old service.

### B. From a copy

You need `copies-key.txt` from the safe, and Git Bash, which came with Git.

1. Open Git Bash and run this. Keep the window open, because every command below goes into it.

   ```bash
   cd /c/booking && export PATH="/c/Program Files/PostgreSQL/18/bin:$PATH"
   ```
2. Let this computer read the storage. At Cloudflare, R2, **Manage API tokens**, make a token with "Object Read only" for this bucket. Then run `rclone config` as in [2 I](#i-the-computer-in-the-philippines), step 2, with the same name `copies`. Until you have done that, this computer does not know the name `copies`.
3. Get the copy into the folder `copy` in your own folder:

   ```bash
   rclone lsf copies:pickleball-live/hourly                              # the newest is the last line
   rclone copy copies:pickleball-live/hourly/2027-03-03T1905 ~/copy      # that one
   ```

   Or leave out steps 2 and 3 and take the newest folder in `nightly` from the computer in the Philippines. Nightly copies also hold the invoice files of this month.

   **If a stranger may have had the keys of the storage,** take the copy from the computer in the Philippines, from a night before that. Step 5 sees whether a copy is complete, not who made it.
4. Get an empty database. At Railway: **Create**, **Database**, **PostgreSQL**. Then **Settings**, **Networking**, **Public access**, for this hour only. Its address is in `DATABASE_PUBLIC_URL`. For practice, the PostgreSQL on your own computer is enough: `createdb -U postgres practice`.
5. Run:

   ```bash
   bash ops/restore.sh ~/copy /path/to/copies-key.txt "postgresql://…"
   ```

   It checks that each file is complete and undamaged, loads it, and compares every table with what was counted when the copy was made. It ends with `RESTORED` and the numbers of bookings, payments and invoices. If it says `STOPPED`, it also says why. It never writes over a database that has anything in it.
6. Take the public access away again. Delete `copies-key.txt` and the folder `copy` from this computer, run `rclone config delete copies`, and delete the token at Cloudflare.
7. More than one venue? Then correct the lists now, as said at the top of this part. Point the app to it, as in A, steps 3 and 4. The app makes missing invoice files again by itself.
8. Do [After every restore](#after-every-restore).

**At another company:** any host that can build a `Dockerfile` can run the app. It needs a PostgreSQL 18, the settings in `.env.example` with new values, `pickleball-booking migrate` before each start and `pickleball-booking serve` as the start. A move to another hosting company has to be filed with the BIR first, so until the answer is there no invoice may be emailed from the new place. Add `--back-to-paper` to the command below. From then on each sale gets a payment receipt, and staff write the invoice on paper, as before the first permit. Wait with refunds and corrections of older emailed invoices until the accountant agrees, because those still make a credit memo. When the new certificate and permit are there, type them under **BIR papers and numbers** and press **Start emailed invoices** again.

### After every restore

1. **Numbers that people already have.** Invoices and credit memos from after the restored moment are gone from the database, but people have them. The same number must not go out twice. Do this before staff approve or sell anything. Look in both places, because somebody who walked in without an email saw the number only at the counter:
   - Resend, **Emails**: those sent after that moment. Note the highest invoice number and the highest credit memo number.
   - Everybody who worked after that moment: pages that are still open on a screen, papers that were printed, files on the counter's computer. Note the highest numbers there too.

   Take the higher one of each. Then `railway link`, choose the environment and `app`, `railway ssh`, and with your numbers:

   ```bash
   pickleball-booking after-restore --last-invoice 1234 --last-credit-memo 12
   ```

   It answers up to which number everything counts as used, and writes that into the activity log. A number that is too low changes nothing. One that would skip more than 1000 is refused as a slip of the finger. Run it also when no number went out: it tells the nightly check about the restore, see step 4.

   **Nobody is sure?** Then take a number that is certainly too high: the highest one you found, and 100 more. Numbers that were skipped can be explained in a note. A number on two invoices cannot be put right.

   Keep what you found as PDF or photo. Give it to your accountant with a note: which numbers went out before the restore, which were skipped, and why.
2. **Lost bookings.** Enter each one that is still to come again: **Desk**, **Add a walk-in**, with the email. The player gets a new QR code and a new invoice. Write the old number beside the new one in that note, because the player now has both. Hours that are over can only be entered as a sale on paper: write a paper invoice, and tick **It was sold on paper while the app was down**.
3. **Payments.** Compare the wallets with the closing totals of the day. After way B the pictures of payments are missing, because no copy holds them. Find those payments in the wallet by their reference number.
4. **The nightly check.** Copies that were made between that moment and the restore know entries of the activity log that are gone now. The command of step 1 lists them and names the oldest, such as `hourly/2027-03-03T2010`. From then on the nightly check leaves them out.
   - **The oldest is from after the moment you went back to:** that is the restore, and all is well.
   - **It is from before that moment:** the restore does not explain it. Somebody changed the log. Treat it as [a leak](PRIVACY-STEPS.md#a-leak).

   If you forget the command, `nightly-check` turns red each night until those copies are deleted: for 2 days, or for up to 14 nights if a 4 AM lies in between. Run the command then, and look at the oldest copy in the same way. In the log of service `app`, the line "the nightly check found a difference" shows only `activity_log` as wrong. Anything else in it has nothing to do with the restore.
5. **Corrected email addresses.** When the moment you went back to is before a correction, the old address, link and QR code count again. If players had asked for a correction in that time, correct it once more.
6. Write down: when it broke, which moment you went back to, what was missing, how long it took.

## 6. Replace a secret

Do this when a secret may have been seen, when somebody who knew one leaves, and once a year. Try it on the test copy first. All of them together take less than one hour.

Always in this order: make the new one, enter it at Railway under **Variables**, **Deploy**, see that it works, delete the old one.

| Secret | New one from | How you see that it works | How the old one ends |
|---|---|---|---|
| `DATABASE_URL`, the app's password | Made up, as in 2 G | `/readyz` says `ready`. The new password is set on each start | At once |
| `DATABASE_OWNER_URL` | Service `postgres`, tab **Config**, regenerate the password. Railway enters it by itself | `/readyz` says `ready` | At once |
| `SECRET_KEY` | Made up. Enter the old one as `SECRET_KEY_BEFORE` for this one start | You can sign in with your authenticator app, and the log since this start does not say "SECRET_KEY does not fit this venue". Then remove `SECRET_KEY_BEFORE` and deploy again. Keep the old one in the safe for 16 days: a copy from before this day opens only with it | With the second deploy |
| `RESEND_API_KEY` | Resend, **API keys** | Send one booking's email again | Delete the old key at Resend |
| `RESEND_WEBHOOK_SECRET` | Resend, **Webhooks**, make a new one for the same address | That email turns to "delivered" in the booking | Delete the old webhook |
| `METRICS_TOKEN` | Made up | `/metrics` refuses the old one | At once |
| `COPY_KEY_ID` and `COPY_KEY_SECRET` | Cloudflare, R2, **Manage API tokens** | Within the next hour `hourly-copy` is green | Delete the old token |
| `DOWNLOAD_KEY_ID` and `DOWNLOAD_KEY_SECRET`, if they are set | Cloudflare, R2, **Manage API tokens** | After **Download everything** the log does not say "a download did not get there" | Delete the old token |
| Key of the computer in the Philippines | The same page, read only. Enter it with `rclone config` | Run `fetch-nightly.ps1` | Delete the old token |
| `RELEASE_KEY` at GitHub | `bash ops/repository-rules.sh new-key`, see [part 12](#12-the-rules-at-github) | The next change reaches the test copy | The script deletes the old one |
| `WATCH_…` addresses | Healthchecks.io, make the check again | The check turns green | Delete the old check |
| `COPY_PUBLIC_KEY` | `age-keygen -pq -o copies-key-2.txt` | Restore the next hourly copy with the new key | Never. **Keep the old key for 10 years**, because it opens the old tax archives |
| Your passwords and second steps at the companies | Each company's security page | Sign in again | At once |

If `copies-key.txt` itself may have been seen: replace the key, and also the R2 tokens, because the old key still opens the old copies.

## 7. The owner is locked out

| What is missing | What to do |
|---|---|
| The password | "Forgot your password?" on the sign-in page. You also need the code from the app or a backup code. |
| Five wrong tries | Wait 15 minutes. |
| The phone, but you have a backup code | Sign in with it. Then **Settings**, **Staff**, your own name, **Send a new link**. It sets up the new phone. |
| Phone and backup codes, and there is another owner | The other owner does the same for you. |
| Phone and backup codes, and you are the only owner | The steps below. They need your account at Railway. |
| Your account at Railway | Its backup codes, then Railway's support. This is why the backup codes are in two safe places. |

The only owner, without phone and codes:

1. Railway, service `postgres`, tab **Data**, **Query**, with your own address: `update staff set password_hash = null, totp_secret = null where role = 'owner' and email_key = 'you@example.com';` It must say that 1 row was changed.
2. Service `app`, **Variables**: a new `SETUP_CODE`, made up as in [2 G](#g-the-settings). **Deploy**.
3. Open `https://<your address>/staff/first`, type the code, your name and your email, and set up password, app and backup codes again. Then take `SETUP_CODE` out and **Deploy**.
4. Write down when and why you did this. The app's own log shows the new link, but not step 1.

**The only owner of another venue** writes to you. Make sure that it is really this person, by calling a number that you know. Do step 1 in the database of that venue, whose name the page **Venues** shows, with **Public access** and `psql` as in [part 11 C](#c-restore-one-venue), step 2. Take the access away again. Then press **New link** beside it, and send the link.

## 8. Monthly, every 6 months, yearly

**Monthly, 15 minutes**

- [ ] UptimeRobot: at least 99.5% in the last 30 days. Write the number down.
- [ ] Railway, **Usage**: 20 dollars a month or less. All services together stay under 5,000 pesos.
- [ ] GitHub, **Actions**: Monday's run is green. If a part has a known flaw, a critical one must be fixed within 7 days and a high one within 30.
- [ ] The computer in the Philippines: the new month is in `tax_archive`.

**Every 6 months, 1 hour**

- [ ] Restore the newest nightly copy into an empty database, [way B](#b-from-a-copy). Write down the date, the numbers it showed and the minutes it took.
- [ ] Restore the test copy to a chosen minute, [way A](#a-to-a-chosen-minute).

**Yearly, half a day**

- [ ] Replace all secrets.
- [ ] Sign in at each company. Is the email, the phone and the bank card still right? Does the web address renew by itself?
- [ ] Are both safe places still there, and does `copies-key.txt` from each open a copy?
- [ ] Run `fetch-nightly.ps1 -CheckAll` on the computer in the Philippines. It looks at every tax archive.
- [ ] Switch off staff accounts nobody uses.
- [ ] Ask the person who changes the code to bring all parts to their current versions.
- [ ] Ask your accountant whether tax or privacy rules have changed. Prices of Railway, Resend and the watchers too.

## 9. Closing down

1. Block all courts from the last day on, and settle every open booking under **To settle**.
2. **Settings**, **Personal data**, **Download everything**. It asks for the code from your authenticator app. It is one file with the whole database, spreadsheets and every invoice. The download begins after some minutes. Open it, and look at the last invoice. `READ-ME.txt` in it says how to load the database into an empty PostgreSQL 18. It holds the names and contacts of all players, so keep it like `copies-key.txt`. Links and passwords are not in it.
   - **The download breaks off.** Railway ends every download after 15 minutes. After five years the file has about 6.5 GB. Make [a bucket for downloads](#c-the-storage-outside-railway), step 5: then the file comes from Cloudflare, where it may take hours, through a link that works for one hour. Within that hour, press **Resume** in the list of downloads of your browser. Later, start again. If the log of service `app` says "a download did not get there", Cloudflare did not have the whole file 4 minutes after the start, and it came from Railway. For 6.5 GB that needs about 27 MB a second. How fast Railway really sends to Cloudflare has not been measured yet, because no storage is connected: look at it with the first large file. The newest nightly copy and the folder `tax_archive` on the computer in the Philippines hold the same, except the pictures of payments.
   - **The page says "PDFs still missing".** Wait a few minutes. If it goes on saying so, the program cannot draw an invoice. The log of service `app` names it in the line "this paper has no file", and that is for the person who changes the code.
3. Copy the folder `tax_archive` and `copies-key.txt` to two disks. Keep them **10 years after the year of the last sale**, in the Philippines.
4. Tell your accountant. The BIR certificate, permit and unused invoice numbers have to be cancelled.
5. Tell players on the start page and by the venue's own channels whom they can write to.
6. Six months after the last day of play, or at once if nobody has open questions: at Railway delete the project, at Resend the domain and keys, at both watchers the checks, at GitHub nothing.
7. Cloudflare: delete `hourly` and `nightly`. The bucket lock keeps `tax_archive` until its time is over, so leave the bucket and its bank card in place, or keep the account until then.
8. Do ["The service ends"](PRIVACY-STEPS.md#the-service-ends) in PRIVACY-STEPS.md.

## 10. Waits for the owner

These can only be shown on a real test copy. Everything for them is prepared. A row with a date is done, the others are not.

| Row | What to do on the test copy | What must happen | Date, name |
|---|---|---|---|
| NFR-28 | Save a harmless change, see it on the test copy, put it live, undo it | Test copy, live and back; undo within 15 minutes | |
| rollback-keeps-data | Book once between "put live" and undo | The booking is still there | |
| NFR-29 | Look at the times on GitHub and Railway for that change. GitHub's checks take about 8 minutes. The very first build at Railway does not count: it compiles everything and can take 20 minutes | On the test copy within 15 minutes. If a later build takes as long as the first, Railway keeps nothing between two builds: tell the developer | |
| NFR-31 | Follow [Undo](#4-undo) and [Restore](#5-restore) without help | Both work | |
| NFR-8, data-restore-drill, SC-9 | Before that restore book once, wait 5 minutes, book again, and start way A at once. Choose the minute before the second booking. Compare the other bookings and the invoice total before and after | Railway offers that minute, so at most 5 minutes can be missing. The first booking is there, the second is not. Same to the centavo, within 4 hours | |
| NFR-8 | Restore a copy once at a company whose database login is not named `postgres`. CI shows it with a stand-in | `RESTORED`, and `pickleball-booking migrate` works there | |
| NFR-31 | During the restore of way A: enter both lines of step 3 with the new service's name | `/readyz` says `ready`, and the password is sealed again | |
| data-copy-philippines | Restart the computer in the Philippines in the evening and let nobody sign in | After 6 AM the new night is in the folder, and `nightly-copy` is green | |
| NFR-21 | Replace every secret in the table of part 6 | Within 1 hour, the app works, the old ones are refused | |
| NFR-21, threat-database-attack | `psql` with the address of `postgres` from your own computer | No connection | 31 Dec 2026, Claude: `postgres` has no public address, its private name is unknown outside Railway, and port 5432 of the site gives no answer |
| NFR-19 | Run the command under this table from your own computer. It tries to sign in 30 times and each time claims to be somebody else | About 20 times `403`, then only `429`. If `429` never comes, Railway believes a made-up address and nobody is ever slowed down. Right after the `429`, open the sign-in page on a phone with mobile data and try a wrong password: it must say "The email or the password is not right." If it says "Too many tries, wait a minute", Railway gives everybody the same address, and one visitor slows down all. In both cases do not open, and have `CLIENT_ADDRESS_HEADER` repaired first | 31 Dec 2026, Claude: 21 times `403`, then 9 times `429`. A second connection (a GitHub runner instead of a phone) asked at the same time and was never slowed down |
| NFR-20 | Open the address with `http://` in front | The browser ends up at `https://` | 31 Dec 2026, Claude: `301` to `https://booking.hanai.dev/` |
| NFR-27 | After a month: service `app`, tab **Logs**, go back 29 days | Lines of that day are there | |
| NFR-30 | Let the test copy run for 7 days with some bookings each day, then open **Usage** | 20 dollars a month or less | |
| NFR-24, watch-1 | Service `app`, three dots, **Remove** the deployment | A message within 10 minutes | |
| watch-2 | Enter a wrong `COPY_KEY_SECRET` | A message within 100 minutes after the last copy | |
| watch-3 | Switch off the computer in the Philippines for one night | A message by 9 AM | |
| watch-4 | Enter a wrong `RESEND_API_KEY`, then ask for a new password | A message within 40 minutes, although no email leaves the app | |
| watch-5 | In the tab **Data**: `alter table activity_log disable trigger user; update activity_log set who = 'x' where id = 1;` | A message by 9 AM. Restore the test copy afterwards | |
| NFR-25 | Wait for the first month | UptimeRobot shows a percentage | |
| NFR-23 | Walk through [PRIVACY-STEPS.md](PRIVACY-STEPS.md) and [BIR-FILING.md](BIR-FILING.md) with a made-up person | Every step can be done | |

The command for NFR-19, in PowerShell, with the address of the test copy:

```powershell
1..30 | ForEach-Object { try { Invoke-WebRequest 'https://test.example.ph/api/staff/sign-in' -Method Post -Headers @{ 'X-Real-IP' = "198.51.100.$_" } -UseBasicParsing | Out-Null } catch { [int]$_.Exception.Response.StatusCode } }
```

## 11. More than one venue

One installation serves many venues. Each has its own address and its own database, and begins as empty as the first one did. What they share: the program, the bill at Railway, the address that emails come from, the storage, the key that opens the copies, and the alarms.

**Before a venue of somebody else begins:** ask your accountant questions 14 and 15 in [accountant-questions-2.md](accountant-questions-2.md), and sign an agreement with that venue. You keep the data of its players for it, and the Data Privacy Act wants that in writing. You hold the key to its copies too. The venue needs its own BIR certificate and permit before its first emailed invoice.

### A. Add a venue

**Once, before the first one:** Railway, service `app`, **Settings**, **Networking**, **Custom domain**: enter `*.` and your address, such as `*.example.ph`. Then enter the lines it shows at the company where the address was bought. Is that Cloudflare? Then set each of them to "DNS only". From then on every name in front of your address leads to the app, and a new venue needs nothing at Railway.

1. Sign in at your own address and open **Venues**. It is under **Settings** too. Type a name for the address, such as `north` for `https://north.example.ph`, and the name and email of its owner. The address cannot be changed later, so look at it twice. Do you set up the venue for them? Then type your own name and email.
2. Press **Add this venue**. It asks for the code from your authenticator app. Only for the very first one it does not, as long as your own venue is not open. The link for the owner is shown once. Copy it, or open it yourself. It is valid for 3 days. Is it lost? **New link** beside that venue makes another, as long as nobody has used it.
3. The venue opens within seconds, and nothing has to be restarted. Whoever opens the link chooses a password, and the page **Set up** leads through the rest. Until that is done, the address says that the venue is being set up.
4. Cloudflare, the bucket of this environment, **Settings**. The rules of [2 C](#c-the-storage-outside-railway) count only for the first venue, because they go by the beginning of a name. Add the same three for this one, with the name that **Venues** shows behind "In the copies", before the first day of the next month:

   | Rule | Prefix | Time |
   |---|---|---|
   | Bucket lock | `venue_1a2b3c4d5e/tax_archive/` | keep for 3650 days |
   | Object lifecycle | `venue_1a2b3c4d5e/hourly/` | delete after 3 days |
   | Object lifecycle | `venue_1a2b3c4d5e/nightly/` | delete after 16 days |
5. UptimeRobot: a monitor for `https://north.example.ph/readyz`, as in [2 D](#d-the-watcher).
6. The next morning: the folder `venue_…` is on the computer in the Philippines too. `fetch-nightly.ps1` finds it by itself. It has to be the one from version 1.1.0 or newer.

**A venue with an address of its own,** such as `courts.example.com`: enter that address at Railway first, as in "Once". Then type it whole on the page **Venues**. Railway's Hobby plan allows 2 addresses for a service, and yours and the one with `*.` are those two. The Pro plan allows 20.

**"Every place is taken."** The databases of venues are made in advance, because the app itself is not allowed to make or delete one. 9 wait at most. Press **Deploy** in Railway: that fills them up again. Does the page say it also after that? Then there are as many venues as the database has connections for. Each venue needs eight, and ten are kept free. PostgreSQL at Railway takes 500, which is enough for 61 venues. It was tried out with 30. `show max_connections` in the tab **Data** of `postgres` tells the number. Raising it is work for the person who changes the code.

### B. A command for one venue

`check` means the first venue. For another one, add its address: `pickleball-booking check --venue https://north.example.ph`. `after-restore` asks for the address as soon as there are several, also for the first one, because numbers that were skipped cannot be taken back. SQL for a venue goes into its own database `venue_…`, not into the first one. `migrate` always does all of them.

### C. Restore one venue

The others go on without a break, except for the restart in step 6. You need `copies-key.txt` from the safe, and Git Bash.

**First tell the staff of this venue:** approve and sell nothing in the app until step 7 is done, and use the paper booklet. From step 3 on the venue is open again, but it does not know yet which invoice numbers went out after the copy. A number on two invoices cannot be put right.

1. Do steps 1 and 2 of [5 B](#b-from-a-copy). Then get the copy. The folder has the name of the venue's database. Was something broken or deleted in this venue itself? Then take the newest copy from before that, and otherwise the newest:

   ```bash
   rclone lsf copies:pickleball-live/venue_1a2b3c4d5e/hourly                              # the newest is the last line
   rclone copy copies:pickleball-live/venue_1a2b3c4d5e/hourly/2027-03-03T1905 ~/copy      # that one
   ```
2. Give `postgres` **Public access** for this hour: **Settings**, **Networking**. Its address is in `DATABASE_PUBLIC_URL`. It ends with `/railway`, the database of the first venue. Write another name there, as shown. Make an empty database beside the others and load the copy:

   ```bash
   psql "postgresql://…/postgres" -c "create database restored"
   bash ops/restore.sh ~/copy /path/to/copies-key.txt "postgresql://…/restored"
   ```

   It must say `RESTORED`, and behind `venue:` the address of this venue. Another address? Then it is the wrong copy: `drop database restored` and start again.
3. Let it take the place of the old one, which stays under another name and is closed:

   ```bash
   psql "postgresql://…/postgres" -c "alter database venue_1a2b3c4d5e with allow_connections false"
   psql "postgresql://…/postgres" -c "select pg_terminate_backend(pid, 5000) from pg_stat_activity where datname = 'venue_1a2b3c4d5e'"
   psql "postgresql://…/postgres" -c "alter database venue_1a2b3c4d5e rename to before_1a2b3c4d5e"
   psql "postgresql://…/postgres" -c "alter database restored rename to venue_1a2b3c4d5e"
   ```

   **There is no old one?** The log of the last start said `venue_1a2b3c4d5e IS MISSING`. Then only the last line is needed.
4. The old one still knows which numbers went out. Open it, read them, and close it again:

   ```bash
   psql "postgresql://…/postgres" -c "alter database before_1a2b3c4d5e with allow_connections true"
   psql "postgresql://…/before_1a2b3c4d5e" -c "select kind, last_number from number_series"
   psql "postgresql://…/postgres" -c "alter database before_1a2b3c4d5e with allow_connections false"
   ```

   Is there none, or can it not be read? After way A of [part 5](#5-restore) the old service `postgres` still has the venue, so ask there. Otherwise look for the numbers as [After every restore](#after-every-restore) says.
5. Take the public access away again, now, at every service that you gave it to: the data of every venue is behind it. Then do step 6 of [5 B](#b-from-a-copy), and [replace](#6-replace-a-secret) the password in `DATABASE_OWNER_URL`, because you have typed it.
6. Service `app`: **Redeploy**. That brings the tables up to date.
7. Do [After every restore](#after-every-restore), with the numbers of step 4, and with the address in the command: `pickleball-booking after-restore --venue https://north.example.ph …`.
8. After a week without trouble: `drop database before_1a2b3c4d5e`.

**The first venue alone** comes back in the same way. Its copies are in `copies:pickleball-live/hourly`, and its database is called `railway`. The list of the other venues is in there too, and from step 3 on the running app goes by it. So put it right in `restored` between steps 2 and 3. Compare `select * from other_venue` there with the same in `railway`, or, if that cannot be read, with the folders in the storage:

- Was a venue added after that copy was made? `delete from venue_place where database = 'venue_1a2b3c4d5e'; insert into other_venue values ('venue_1a2b3c4d5e', 'https://north.example.ph');`
- Has one left since? `delete from other_venue where address = 'https://north.example.ph';`

Forgot one? Its address says that there is no venue, and the next start writes that its database `HOLDS A VENUE`. The same two lines bring it back, in the database that is called `railway` now.

### D. A venue leaves

1. Its owner does steps 1, 2, 4 and 5 of [Closing down](#9-closing-down). The file of "Download everything" is theirs, and so is the duty to keep the tax records for 10 years.
2. Has it an address of its own at Railway? Take that away: service `app`, **Settings**, **Networking**. An address in front of yours, such as `north.example.ph`, needs nothing.
3. In the first database, `postgres`, tab **Data**, **Query**: `delete from other_venue where address = 'https://north.example.ph';` It must say that 1 row was changed. Within seconds the venue is closed, and from now on nothing is written for it.
4. Delete its folders `hourly` and `nightly` at Cloudflare. Then, on the computer in the Philippines, move its folder `venue_…` out of the folder with the copies. In this order on the same day, or the alarm `nightly-copy` comes every morning. The tax archive at Cloudflare stays until its lock ends.
5. When its owner has written that the download is complete and can be opened: `drop database venue_1a2b3c4d5e`, and delete `nightly` in the folder that you moved.

**Does it go on with this program on a server of its own?** There it is the first venue, and its secrets for signing in were sealed under its name here. So before the first start there, choose one owner and run in its database, with the address of that one: `update staff set role = 'clerk', totp_secret = null where role = 'owner' and email_key is distinct from 'you@example.com';` Then steps 1 to 3 of [part 7](#7-the-owner-is-locked-out). That owner makes the others owners again on the page **Settings**.

## 12. The rules at GitHub

They make sure that nothing goes live which did not pass every check. They are switched on since January 2027.

| What | The rule |
|---|---|
| `main` | Changes only by pull request, and only when the check `green` is green. Nobody can push to it, delete it or rewrite it, you neither |
| `test-copy` and `live` | Only the workflows move them |
| Versions, the tags such as `v1.4.0` | Only the workflow "Release" makes them |
| Putting something live | Only from `main`, and only when you have approved that run |

One key may pass these rules, `RELEASE_KEY`. GitHub gives it only to jobs that run from `main`. Nobody can read it, you neither.

**Is a rule missing, or was the repository moved?** In the folder of the project, signed in to `gh` as the administrator: `bash ops/repository-rules.sh`. It puts everything back and ends with three lines that begin with `active`.

**Is a second person allowed to write here?** First write `1` in place of `0` behind `required_approving_review_count` in that script and run it. From then on, each change needs the yes of somebody who did not write it. Without that, this person could change the checks and the program in the same pull request.

**Does "Release" or `test-copy` stop with "Permission denied (publickey)"?** The key is gone. Make a new one: `bash ops/repository-rules.sh new-key`. Then start the red job again.

**In an emergency** you can switch a rule off: GitHub, **Settings**, **Rules**, **Rulesets**. Afterwards run the script.
