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
| The code and its checks | GitHub | No data and no secrets |

All accounts are in the owner's name, with the owner's email and a second step. Nobody else owns one.

**Keep these in two safe places that are not this computer**, for example printed in a safe and in a password manager:

1. The file `copies-key.txt`. It opens every copy. Without it, no copy can ever be read, and nobody can make a new one.
2. The backup codes of your account in the app.
3. The backup codes of Railway, Cloudflare, Resend, GitHub and the two watchers.

## 1. An alarm arrives

| The watcher says | What it means | Do this first |
|---|---|---|
| `site` is down | The site or its database does not answer | Open the site. Then Railway, project, environment `live`, service `app`, tab Deployments. A new version from today: [undo](#4-undo). `postgres` is red: open its logs, choose Restart, and if that does not help, [restore](#5-restore). Everything at Railway is red: see [status.railway.com](https://status.railway.com). Staff work from the morning email and with paper invoices until it is back. |
| `hourly-copy` is late | For more than 90 minutes no copy has left Railway | Service `app`, tab Logs, search `copies`. Often the key for the storage has ended: [replace it](#6-replace-a-secret). |
| `nightly-copy` is late or failed | This night's copy is not on the computer in the Philippines | Is that computer on and online? Open `fetch-nightly.log` in the copies folder; the last line says why. Start `fetch-nightly.ps1` by hand. |
| `emails` failed | An email has waited more than 30 minutes | See [resend.com/emails](https://resend.com/emails) and Resend's status page. Bookings go on, and the emails go out by themselves within 3 days. |
| `emails` or `nightly-check` is late | The app is not working in the background | Service `app`, tab Logs. Then Deployments, three dots, Restart. |
| `nightly-check` failed | A log entry was changed, a copy differs, or a paid booking has no email | Service `app`, tab Logs, search `nightly`. The lines say which of the three. A changed log entry means that somebody reached the database: treat it as [a leak](PRIVACY-STEPS.md#a-leak). |

Write down every alarm in one list: when, what, what you did.

## 2. First installation

Allow one day for the test copy. Do everything for the test copy first, then parts C to H once more for the live site, with new values each time. Before you apply the plan of part F for the live site, do [Update](#3-update) once: that makes the version the live site is built from. No value is used twice.

### A. Accounts and programs

1. Make accounts at [GitHub](https://github.com), [Railway](https://railway.com) (plan Pro), [Cloudflare](https://dash.cloudflare.com), [Resend](https://resend.com), [Healthchecks.io](https://healthchecks.io) and [UptimeRobot](https://uptimerobot.com). Turn on the second step in each.
2. Open PowerShell and run:

   ```powershell
   winget install Git.Git OpenJS.NodeJS.LTS FiloSottile.age PostgreSQL.PostgreSQL.18 Rclone.Rclone
   npm install --global @railway/cli
   ```

   Close PowerShell and open it again. `age --version` must say 1.3 or higher.
3. Get the code: `git clone https://github.com/dibytes-software/pickleball-booking C:\booking`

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
2. **API keys**, **Create**: permission "Sending access", only this domain. One key for each environment.
3. **Webhooks**, **Add**: `https://<your address>/hooks/resend`, with the events sent, delivered, bounced, complained, failed, suppressed and delivery delayed. Without "sent", an email could go out twice. Copy the signing secret.

### F. Railway

1. In PowerShell:

   ```powershell
   cd C:\booking
   npm install --no-save railway@3.26.0
   railway login
   railway init --name pickleball-booking
   railway config plan
   ```

   The plan must show a service `app` and a database `postgres`, both in Singapore. Then run `railway config apply`.
2. In the project at railway.com, under **Settings**, **Environments**, the two environments must be named exactly `test-copy` and `live`. If one is missing, add it. Choose it with `railway environment test-copy`, then plan and apply. The plan must say which environment it is for.
3. Workspace, **Usage**, **Usage limits**: set the email alert to 16 dollars. That is 80% of the 20 dollars included. Leave the hard limit empty, because it would switch the site off.
4. Service `postgres`, **Backups**: choose **Enable PITR**, which lets you go back to any minute of the last 4 weeks. Keep daily and weekly backups on. Do not turn on monthly ones: they are kept for 89 days, and people must be forgotten within 30.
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
| `RESEND_API_KEY`, `RESEND_WEBHOOK_SECRET`, `MAIL_FROM` | From part E |
| `COPY_ENDPOINT`, `COPY_BUCKET`, `COPY_KEY_ID`, `COPY_KEY_SECRET` | From part C, token `app` |
| `COPY_PUBLIC_KEY` | From part B |
| `WATCH_HOURLY_COPY_URL`, `WATCH_NIGHTLY_CHECK_URL`, `WATCH_EMAILS_URL` | From part D |
| `MAIL_ONLY_TO` | Test copy only: your own address. Every email goes there. |

For each secret, open the three dots beside it and choose **Seal**. A sealed value can be replaced but never read again.

Then **Deploy**. If a setting is missing, the app stops at once and the log names it.

**Settings**, **Networking**, **Custom domain**: enter your address, and the line it shows at the company where you bought it.

### H. The first owner

1. `railway link`, choose the project, the environment and `app`.
2. `railway ssh`, then: `pickleball-booking owner --name "Your name" --email you@example.com`
3. It prints a link once. Open it, set a password, scan the picture with an authenticator app and save the backup codes.
4. The page **Set up** leads you through venue, courts, hours, prices, accounts and staff. Give a second person you trust an owner account. It is the easy way back when you lose your phone.

### I. The computer in the Philippines

It must be on at 6 AM or start later the same day. It gets no key that opens the copies.

1. Make a folder, such as `C:\booking-copies`, and put `fetch-nightly.ps1` from `C:\booking\ops` into it.
2. Run `rclone config`, then `n` for a new one. Name `copies`, type `s3`, provider `Cloudflare`, then the access key and secret of the token `manila` and the S3 address. Leave the rest empty.
3. Beside the script, make a text file `fetch-nightly.json`:

   ```json
   { "storage": "copies:pickleball-live", "folder": "D:\\Pickleball copies", "watcher": "<ping address of nightly-copy>" }
   ```

4. Run it once: `powershell -ExecutionPolicy Bypass -File fetch-nightly.ps1`. It must say "is here and complete".
5. Then once with `-Install` at the end. From now on it runs every day at 6 AM.

### J. Before you open

- [ ] Every page of the test copy says "Test copy", and an email to a made-up player arrives at your own address.
- [ ] All checks at Healthchecks.io and UptimeRobot are green.
- [ ] You have done [undo](#4-undo) and [restore](#5-restore) once on the test copy.
- [ ] You have walked through [PRIVACY-STEPS.md](PRIVACY-STEPS.md) once with a made-up person.
- [ ] The list ["Waits for the owner"](#10-waits-for-the-owner) is ticked.

## 3. Update

Every saved change is checked by GitHub. Only when all checks are green does the test copy get it, by itself, within 15 minutes. The live site changes only when you start it.

1. Read `RELEASE_NOTES.md`. If it says "file with the BIR first", go to [BIR-FILING.md](BIR-FILING.md) and stop here.
2. Try the change on the test copy: book, pay, approve, check in.
3. Choose a quiet hour. GitHub, **Actions**, **Put live**, **Run workflow**. Leave the version empty for what is on the test copy now.
4. The workflow shows the version that is live now and the one before. Write down the one before.
5. Railway builds for some minutes. The old version answers until the new one is ready. Service `app`, tab Deployments, must then say "Active".
6. Open the live site and look at one booking.

## 4. Undo

A version made trouble. Bookings made in the meantime stay.

**The quick way**, about 2 minutes: Railway, environment `live`, service `app`, tab **Deployments**. At the last good one, three dots, **Rollback**, confirm. Wait for "Active", then open the site.

**Use the other way** when Rollback is not offered, or when you replaced a secret after that version. Rollback also brings back the settings of that day, so the old secret too. GitHub, **Actions**, **Put live**, **Run workflow**, and type the version before.

Then write down what was wrong and tell the person who changes the code. The next "Put live" would bring the same trouble again.

## 5. Restore

| What happened | Which way | At most this much is missing |
|---|---|---|
| The database is broken, or something was deleted | [A. To a chosen minute](#a-to-a-chosen-minute) | 5 minutes |
| That does not work, or the database service is gone | [B. From a copy](#b-from-a-copy) | 1 hour |
| All of Railway is gone for longer than you can wait | [B. From a copy](#b-from-a-copy), at another company | 1 hour, or 1 day from the computer in the Philippines |

First: tell staff to use the paper booklet, and write down the time.

### A. To a chosen minute

1. Railway, service `postgres`, **Backups**. Choose the last minute when all was well, then **Restore to this moment**. Railway makes a new service named `postgres-restored-…`. The old one stays as it is.
2. Wait until the new service is "Active".
3. Service `app`, **Variables**. In `DATABASE_OWNER_URL` and `DATABASE_URL`, put the new service's name in place of `postgres`. **Deploy**.
4. `https://<your address>/readyz` must say `ready`. Look at the last bookings.
5. Do [After every restore](#after-every-restore).
6. On the new service, **Backups**, **Enable PITR** again. Tell the person who changes the code the new name, so that `.railway/railway.ts` gets it too.
7. After a week without trouble, delete the old service.

### B. From a copy

You need `copies-key.txt` from the safe, and Git Bash, which came with Git.

1. Get the copy. From the storage, with a key that can read:

   ```bash
   rclone lsf copies:pickleball-live/hourly                                  # the newest is the last line
   rclone copy copies:pickleball-live/hourly/2027-03-03T19 copy              # that one, into the folder "copy"
   ```

   Or take the newest folder in `nightly` on the computer in the Philippines. Nightly copies also hold the invoice files of this month.
2. Get an empty database. At Railway: **Create**, **Database**, **PostgreSQL**. Then **Settings**, **Networking**, **Public access**, for this hour only. Its address is in `DATABASE_PUBLIC_URL`. For practice, the PostgreSQL on your own computer is enough: `createdb -U postgres practice`.
3. Run:

   ```bash
   cd /c/booking && export PATH="/c/Program Files/PostgreSQL/18/bin:$PATH"
   bash ops/restore.sh ~/copy /path/to/copies-key.txt "postgresql://…"
   ```

   It checks that each file is complete and undamaged, loads it, and compares every table with what was counted when the copy was made. It ends with `RESTORED` and the numbers of bookings, payments and invoices. If it says `STOPPED`, it also says why. It never writes over a database that has anything in it.
4. Take the public access away again. Delete `copies-key.txt` from this computer.
5. Point the app to it, as in A, steps 3 and 4. The app makes missing invoice files again by itself.
6. **At another company:** any host that can build a `Dockerfile` can run the app. It needs a PostgreSQL 18, the settings in `.env.example` with new values, `pickleball-booking migrate` before each start and `pickleball-booking serve` as the start. Moving to another hosting company has to be filed with the BIR: call your accountant before the first emailed invoice from there.

### After every restore

1. **Invoice numbers.** Invoices emailed after the restored moment are gone from the database, but the players have them. Their numbers must not be used again. In Resend, **Emails**, look at those sent after that moment and note the highest invoice number and the highest credit memo number. Do this before staff approve anything. Then, at Railway, in the new database, tab **Data**, **Query**, with your numbers:

   ```sql
   update number_series set last_number = greatest(last_number, 1234) where kind = 'invoice';
   update number_series set last_number = greatest(last_number, 12) where kind = 'credit_memo';
   ```

   Keep those emails as PDF and give them to your accountant together with a note about the gap.
2. **Lost bookings.** Enter each booking from those emails again as a walk-in.
3. **Payments.** Compare the wallets with the closing totals of the day.
4. Write down: when it broke, which moment you went back to, what was missing, how long it took.

## 6. Replace a secret

Do this when a secret may have been seen, when somebody who knew one leaves, and once a year. Try it on the test copy first. All of them together take less than one hour.

Always in this order: make the new one, enter it at Railway under **Variables**, **Deploy**, see that it works, delete the old one.

| Secret | New one from | How you see that it works | How the old one ends |
|---|---|---|---|
| `DATABASE_URL`, the app's password | Made up, as in 2 G | `/readyz` says `ready`. The new password is set on each start | At once |
| `DATABASE_OWNER_URL` | Service `postgres`, tab **Config**, regenerate the password. Railway enters it by itself | `/readyz` says `ready` | At once |
| `SECRET_KEY` | Made up. Enter the old one as `SECRET_KEY_BEFORE` for this one start | You can sign in with your authenticator app. Then remove `SECRET_KEY_BEFORE` and deploy again | With the second deploy |
| `RESEND_API_KEY` | Resend, **API keys** | Send one booking's email again | Delete the old key at Resend |
| `RESEND_WEBHOOK_SECRET` | Resend, **Webhooks**, make a new one for the same address | That email turns to "delivered" in the booking | Delete the old webhook |
| `METRICS_TOKEN` | Made up | `/metrics` refuses the old one | At once |
| `COPY_KEY_ID` and `COPY_KEY_SECRET` | Cloudflare, R2, **Manage API tokens** | After the next full hour `hourly-copy` is green | Delete the old token |
| Key of the computer in the Philippines | The same page, read only. Enter it with `rclone config` | Run `fetch-nightly.ps1` | Delete the old token |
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
2. `railway link`, then `railway ssh`, then `pickleball-booking owner --name "Your name" --email you@example.com`.
3. Open the link that it prints, and set up password, app and backup codes again. If it says instead that there is an owner already, an older owner account is still in the list, also when it is switched off. Run this first: `update staff set role = 'clerk' where role = 'owner' and switched_off_at is not null;`
4. Write down when and why you did this. The app's own log shows the new link, but not step 1.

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
2. **Settings**, **Personal data**, **Download everything**. It is one file with the whole database, spreadsheets and every invoice. Open it, and look at the last invoice. `READ-ME.txt` in it says how to load the database into an empty PostgreSQL 18.
3. Copy the folder `tax_archive` and `copies-key.txt` to two disks. Keep them **10 years after the year of the last sale**, in the Philippines.
4. Tell your accountant. The BIR certificate, permit and unused invoice numbers have to be cancelled.
5. Tell players on the start page and by the venue's own channels whom they can write to.
6. Six months after the last day of play, or at once if nobody has open questions: at Railway delete the project, at Resend the domain and keys, at both watchers the checks, at GitHub nothing.
7. Cloudflare: delete `hourly` and `nightly`. The bucket lock keeps `tax_archive` until its time is over, so leave the bucket and its bank card in place, or keep the account until then.
8. Do ["The service ends"](PRIVACY-STEPS.md#the-service-ends) in PRIVACY-STEPS.md.

## 10. Waits for the owner

These can only be shown on a real test copy. Everything for them is prepared; none of them is done.

| Row | What to do on the test copy | What must happen | Date, name |
|---|---|---|---|
| NFR-28 | Save a harmless change, see it on the test copy, put it live, undo it | Test copy, live and back; undo within 15 minutes | |
| rollback-keeps-data | Book once between "put live" and undo | The booking is still there | |
| NFR-29 | Look at the times on GitHub and Railway for that change | On the test copy within 15 minutes | |
| NFR-31 | Follow [Undo](#4-undo) and [Restore](#5-restore) without help | Both work | |
| NFR-8 | During that restore, compare the bookings and the invoice total before and after | Same to the centavo, within 4 hours | |
| NFR-21 | Replace every secret in the table of part 6 | Within 1 hour, the app works, the old ones are refused | |
| NFR-21 | `psql` with the address of `postgres` from your own computer | No connection | |
| NFR-30 | Let the test copy run for 7 days with some bookings each day, then open **Usage** | 20 dollars a month or less | |
| NFR-24, watch-1 | Service `app`, three dots, **Remove** the deployment | A message within 10 minutes | |
| watch-2 | Enter a wrong `COPY_KEY_SECRET` | A message within 100 minutes after the last copy | |
| watch-3 | Switch off the computer in the Philippines for one night | A message by 9 AM | |
| watch-4 | Enter a wrong `RESEND_API_KEY`, then ask for a new password | A message within 40 minutes, although no email leaves the app | |
| watch-5 | In the tab **Data**: `alter table activity_log disable trigger user; update activity_log set who = 'x' where id = 1;` | A message by 9 AM. Restore the test copy afterwards | |
| NFR-25 | Wait for the first month | UptimeRobot shows a percentage | |
| NFR-23 | Walk through [PRIVACY-STEPS.md](PRIVACY-STEPS.md) and [BIR-FILING.md](BIR-FILING.md) with a made-up person | Every step can be done | |
