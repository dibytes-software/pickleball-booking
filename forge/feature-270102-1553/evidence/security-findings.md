# Security check: many venues from one installation

First looked at: the change from `fa03770` to `180c6d0` on branch `part/many-venues`. Looked at again after the repairs: `f48ec11`, `5ab62fe`, `a607642` and `51452c9`. Only read, nothing was run here. Where only a run can prove something, the test is named.

The question was: can a player, a clerk, the owner of one venue, a stranger, or a slip of the operator read, change, block or forge something at another venue, or see that it exists?

**Short answer, as of `51452c9`.** No way was found for a player, a clerk, an owner or a stranger to read or change the data of another venue through the website. Of 22 findings, 21 are fixed, 1 is accepted (V16), and none is open. What is left of V4, V10 and V22 is accepted in the decision record. The largest part of that is that all venues send through one account at Resend, which Resend can pause.

| Id | Severity | In one line | State at `51452c9` |
|---|---|---|---|
| V1 | medium | The tax archives of every venue but the first have no lock at Cloudflare | fixed |
| V2 | medium | `migrate` makes an empty database when the one of a venue is missing, and says nothing | fixed |
| V3 | medium | A copy does not say whose it is, so one venue can be restored over another | fixed |
| V4 | medium | One venue can use up, or get blocked, the emails of all | fixed. The pause by Resend is accepted, but see V22 |
| V5 | low | An owner can send emails under the name of another venue | fixed |
| V6 | low | `after-restore` without `--venue` changes the first venue and does not say so | fixed |
| V7 | low | `add-venue` takes over a database that is there already | fixed |
| V8 | low | A venue whose secrets do not open is only a line in the log | fixed |
| V9 | low | A sealed authenticator secret does not name its venue | fixed |
| V10 | low | Limits count per venue, but protect what all share | fixed. The part about limits for sign-in and proofs is accepted |
| V11 | info | "Download everything" of the first venue shows how many others there are | fixed |
| V12 | low | Restoring one venue opens the database server of all to the internet | fixed |
| V13 | info | Nobody can look into the old database that is kept after a restore | fixed |
| V14 | info | `add-venue` accepts an address that can never work | fixed |
| V15 | info | One alarm for all hides the second trouble | fixed |
| V16 | info | One database login has the same rights at every venue | accepted |
| V17 | medium | A stranger can use up the daily share, and a venue sends no invoices | fixed |
| V18 | low | A restored venue sells with old invoice numbers before the numbers are set | fixed |
| V19 | low | A restore takes the list of venues back too, and the new monitor does not see it | fixed |
| V20 | info | A venue that moves out cannot start as the first one elsewhere | fixed |
| V21 | low | Whoever knows the emails of five staff can hold up all links to set a password | fixed |
| V22 | medium | A stranger can bring Resend to pause the emails of all venues | fixed. A small rest is accepted |

## Findings

Places in V1 to V16 are those of `180c6d0`, and those in V17 to V20 and in each "Outcome" those of `f48ec11`. "Outcome at `5ab62fe`", V21 and V22 have the places of `5ab62fe`, and "Outcome at `a607642`" and "Outcome at `51452c9`" those of these commits. Where an outcome has no later part, nothing about it has changed.

### V1. The tax archives of every venue but the first have no lock (medium)

**Place:** `docs/RUNBOOK.md:83-84`, `docs/RUNBOOK.md:419-432` (part 11 A), `docs/RUNBOOK.md:469`, `crates/server/src/copies/store.rs:97`

**Who can do what:**
1. The operator adds a venue with part 11 A, word by word. No step touches the rules of the bucket.
2. The monthly archive of that venue goes to `venue_north_example_ph/tax_archive/…`.
3. Somebody who has the storage key of the app, or the operator with one wrong click on the folder, deletes or overwrites it. Cloudflare lets them.

**Why:** the lock rule has the prefix `tax_archive/`. Cloudflare applies a rule only to objects that *start with* the prefix ([API page](https://developers.cloudflare.com/api/resources/r2/subresources/buckets/subresources/locks/methods/update/)). `Store::open` puts the name of the venue in front. The two lifecycle rules for `hourly/` and `nightly/` miss these venues for the same reason, so old copies with personal data stay if the app itself cannot delete them. Part 11 D, step 5, says "The tax archive at Cloudflare stays until its lock ends". There is no lock. The same step sends the operator into exactly that folder to delete things.

`PutMode::Create` (`store.rs:150`) protects only against the app itself. The computer in the Philippines still has a second copy of the archives.

**Smallest repair:** a step in part 11 A, before the first archive: add one lock rule `venue_…/tax_archive/` for 3650 days, and lifecycle rules for `venue_…/hourly/` and `venue_…/nightly/`. Do not turn the names round to `tax_archive/venue_…/` without more changes: `forget` and `log_ends` list by kind (`store.rs:193`, `store.rs:243`), so the first venue would then see and delete the copies of the others.

**Test:** make a tax archive for a second venue in the test storage. Every object under a `tax_archive` folder must start with a prefix that the runbook names for a lock, with `venue_…` filled in. Fails now. At the real bucket: after part 11 A, deleting an object under `venue_…/tax_archive/` must be refused.

**Outcome: fixed.** Part 11 A, step 6, lists the three rules with their prefixes (`docs/RUNBOOK.md:432-438`). Part 11 D is true now, and deletes `hourly` and `nightly` by name (`RUNBOOK.md:497`). Test: `nfr_32_the_rules_of_the_storage_reach_the_copies_of_every_venue` (`copies/tests.rs:1045`) makes all three kinds of copies for two venues and looks for each prefix in the runbook. It fails when the folders or the text change. That the operator has really typed the rules is seen by no alarm.

### V2. `migrate` makes an empty database when the one of a venue is missing (medium)

**Place:** `crates/server/src/venues.rs:192-202`, called from `venues.rs:178`. Runs before each start: `.railway/railway.ts:23`

**Who can do what (a slip of the operator):**
1. The database service is lost. The operator follows part 5 B and restores the newest copy, which is that of the first venue.
2. That copy holds the list `other_venue`, but not the databases in it.
3. The app is deployed. `migrate` finds the databases missing, makes them new and empty, and ends well.
4. `/readyz` says `ready`. The other venues are open and say "Booking is not open yet". Their private links and QR codes answer "not found".
5. The worker makes copies of the empty databases at once. The description of this night's copy is overwritten if it was made already (`store.rs:151`). The good hourly copies are deleted as they pass 48 hours (`copies/mod.rs:87-90`).

The same happens when a start falls between the two `rename` commands of part 11 C, step 3. Then the last `rename` also fails, because the name is taken again.

**Why:** a database that was never made and one that was lost look the same to `up_to_date`. Part 5 says only "way B only one" (`RUNBOOK.md:223`), not what happens to the others.

**What softens it:** older nightly copies stay for 14 nights. `nightly-check` fails within minutes after 4 AM, because the ends of the log in the old copies are not in the empty database. But the runbook tells the operator to run `after-restore` for each venue, and that marks those copies as explained (`copies/restored.rs:80`), which ends the alarm.

**Smallest repair:** only `add` may make a database. `migrate` names a missing one, brings the others up to date, and ends with an error. A cut-off `add` is finished by running it again, as part 11 A says already. The existing test `fr_64_a_venue_is_added_once_and_gets_every_later_table` (`venues/tests.rs:239-247`) expects the opposite and has to change. Part 5 B needs a line: "Each other venue needs part 11 C **before** the app starts".

**Test:** add a venue, drop its database, run `migrate`. It must end with an error that names the database, and the database must still not exist.

**Outcome: fixed.** `migrate` names a missing database and makes none (`venues.rs:205-208`). Only `add` makes one (`venues.rs:183-189`). The venue stays closed, its own `/readyz` does not say `ready`, and `hourly-copy` and `emails` go late. Part 5 tells of it (`RUNBOOK.md:223`). Test: `fr_64_a_venue_is_added_once_and_gets_every_later_table` (`venues/tests.rs:249-264`).

What stays: if the operator runs `add-venue` for an address whose database is lost, it makes an empty one, because a lost one and a cut-off `add` look the same. That takes a command typed on purpose, and the message of `migrate` names another way.

### V3. A copy does not say whose it is (medium)

**Place:** `crates/server/src/copies/store.rs:50-61`, `ops/restore.sh:26-27` and `:63-70`, `docs/RUNBOOK.md:444-458`

**Who can do what (a slip of the operator):**
1. Part 11 C, step 1, says "Get the copy as in 5 B, steps 1 to 3". The commands there name `copies:pickleball-live/hourly`, the folder of the first venue. Only the next sentence says that the folder is another one. The way without Cloudflare, "take the newest folder in `nightly`", also leads to the first venue.
2. The operator copies the command as it stands. `restore.sh` loads the copy and says `RESTORED`, with numbers of bookings that look right.
3. Step 3 gives this database the name of the other venue.
4. The address of venue B now serves the data of venue A. Staff of A can sign in there, private links of A open there, and players of B see the payment accounts of A. The owner of B cannot get in.

**Why:** `about.json` has format, kind, period, time, version, tables, log and files. It has no venue. So neither the script nor a person can see the mistake. The secrets open too, because all venues share `SECRET_KEY`.

The next nightly check would see it. But step 5 tells the operator to run `after-restore`, which marks all the differing logs as explained. The only hint left is that the oldest copy it names is older than expected.

**Smallest repair:** write the address of the venue into `about.json`, as a field that may be missing. `restore.sh` prints it next to `RESTORED`. Write the two `rclone` commands in full in part 11 C, with the folder of the venue.

**Test:** make a copy of the second venue. `about.json` must hold its address, and the output of `restore.sh` must show it. In `ops/test/drills.sh`, run step 1 of part 11 C from the runbook too. Today the drill has its own command for that step (`drills.sh:174-175`), so it cannot see this.

**Outcome: fixed.** `about.json` holds the address (`copies/store.rs:54-56`, `:145`), `restore.sh` prints it (`ops/restore.sh:64`), and part 11 C has the commands with the folder of the venue and says what to do when the address is another one (`RUNBOOK.md:452-465`). Tests: `fr_63_copies_lie_apart_and_one_signal_waits_for_every_venue` (`copies/tests.rs:991`), and the drill `one_venue_comes_back_alone`, which now runs every command of part 11 C and looks for the address (`ops/test/drills.sh:177-182`).

### V4. One venue can use up, or get blocked, the emails of all (medium)

**Place:** `crates/server/src/mail/send.rs:28-39`, `send.rs:293`, `crates/server/src/desk/counter/contact.rs:141`

**Who can do what:** a clerk or the owner of venue A, in one of two ways.
- **Use it up.** "Send again" and new walk-ins with an email have no limit but 600 requests a minute for a connection (`people/access/limits.rs:126`). A few minutes are enough for a monthly allowance of some thousand emails.
- **Get it blocked.** Enter many bookings with addresses that do not exist. Resend asks each account to stay under 4 % of emails that bounce, and may pause it. A pause ends only after a review ([limits](https://resend.com/docs/knowledge-base/account-quotas-and-limits)).

Then no venue can send. Invoices, QR codes and links to set a password wait. After 3 days they are given up as `not_sent` (`send.rs:147-149`).

**Why:** all venues share one account at Resend, and nothing counts emails for each venue. Before this change a venue could only harm itself. `PER_RUN = 8` was made for "10 requests a second from one team", but now each venue has its own 8. Two busy venues pass the limit, and each refusal stops the round of the venue that got it.

**Smallest repair:** a cap of emails per venue per day in `claim`, far above a busy day, with a line in the log when it is reached. Mails to staff and links to set a password should not count. Divide `PER_RUN` by the number of venues, but use at least 1.

**Test:** queue one more than the cap at the second venue and one at the first. Run `send_due` for both. The one of the first must go out, and the last one of the second must still wait.

**Outcome: open in part.** Emails to players have a share of 1000 a day for each venue (`limits.rs:62`, `send.rs:48`), and `PER_RUN` is divided by the number of venues (`send.rs:34`). Test: `nfr_32_one_venue_cannot_use_up_the_emails_of_the_others` (`mail/tests.rs:447`). A clerk can no longer use up the account.

**The owner of a venue still can.** Only emails about a booking that are not for staff count (`send.rs:112`). Emails to staff have no limit, and an owner chooses who is staff:
1. They add 20 people as owners, with any addresses. Each one need not accept: `tell_owners` writes to every owner who is switched on (`people/access/mod.rs:104-122`).
2. They press "Send a new link" again and again. Each time, 21 letters "An account was changed" are queued (`people/access/staff.rs:229-260`). Of several links that wait, only the newest leaves, but these letters always do (`mail/letters.rs:14`). Nothing but the 600 requests a minute holds them up.
3. With two venues, up to 4 emails leave each second. The 50,000 emails of a month, as the requirements count them, can be gone in about 4 hours. Then no venue sends.

My first repair said that emails to staff should not count. That was wrong: they need a share of their own.

**The pause by Resend is not repaired.** 1000 emails a day to addresses that do not exist are still far above 4 % for the whole account. The decision record accepts that "those of the others may suffer" (`docs/adr/0002-many-venues.md:34`). I do not agree with these words. By Resend's own page the account can be paused until a review, so all venues would stop. The sentence "so one cannot use up the account at Resend" is not true either, see above.

**Smallest repair:** a second share for emails to staff, such as 200 a day, in which a link for a forgotten password does not count (that has its own limit, `links.rs:137-148`). For the pause: stop emails to players of a venue when 20 of its emails in one day have ended as `did_not_arrive`, and say so in the log.

**Test:** queue 300 letters "An account was changed" at the second venue. Not all of them may leave on that day, and one of the first venue must.

**Outcome at `5ab62fe`: fixed.** Each venue may send 300 emails of each kind in 24 hours, those to staff too, counted in the database (`mail/send.rs:31-35`, `:53-64`, `:140-153`). An owner who abuses every kind needs about two weeks for 50,000, and the log and the alarm `emails` tell of it on the first day. Test: `nfr_32_one_venue_cannot_use_up_the_emails_of_the_others` (`mail/tests.rs:445`).

**The pause by Resend: accepted** (`docs/adr/0002-many-venues.md:35`). It was right not to build my stop after 20 bounces. It would have stopped invoices, and a stranger could have caused it. I agree with accepting the risk for what staff do. But the decision record leaves strangers out: see V22.

### V5. An owner can send emails under the name of another venue (low)

**Place:** `crates/server/src/mail/send.rs:239-249`, `crates/server/src/people/settings/venue.rs:100`

**Who can do what:** the owner of venue A sets the trade name to that of venue B, or of a bank. They then enter a booking with the address of a victim. The email comes from the same mailbox as all real emails of B, with the same name and a valid signature.

**Why:** the mailbox is the same for all, and the name in front is free text of 2 to 80 characters. So the From line of A can be equal to that of B, sign by sign. Only the address for replies and the links in the text show the difference. Nobody can break out of the name: see the table below.

**Smallest repair:** let the host stand in the name, such as `"North Courts, north.example.ph" <…>`. It comes from `public_url`, which an owner cannot change.

**Test:** two venues with the same trade name must send with two different From lines.

**Outcome: fixed.** The address of the venue stands behind the name, and its owner cannot change it (`send.rs:251-261`). Test: `mail/reports.rs:215-218`, and `web/live/venues-two.spec.ts`.

What stays: the address is the last part. A name of 80 signs that begins with the name and address of another venue pushes it out of sight on a phone. Putting the address first would close that too.

### V6. `after-restore` without `--venue` changes the first venue and does not say so (low)

**Place:** `crates/server/src/main.rs:148`, `main.rs:109-113`, `crates/server/src/copies/restored.rs:66-71`, `docs/RUNBOOK.md:284`

**Who can do what (a slip of the operator):** after restoring the second venue, they copy the command from "After every restore", where `--venue` is not in it. Then at the first venue:
- up to 1000 invoice numbers are skipped, which cannot be undone (`restored.rs:15`, `:103`);
- with `--back-to-paper`, emailed invoices stop (`restored.rs:44-48`);
- logs that differ count as explained, so a real change of the log would no longer raise the alarm (`restored.rs:80`).

The second venue still gives out numbers that people already have. The answer "Used up to: invoice …" names no venue.

**Why:** a missing `--venue` means the first venue. `serve`, `migrate` and `add-venue` accept the option and ignore it, because it is global (`main.rs:20`).

**Smallest repair:** when other venues exist, `after-restore` refuses to work without `--venue` and lists the addresses. The answer names the address.

**Test:** with two venues, the command without `--venue` must end with an error and leave `number_series` of both as it was.

**Outcome: fixed.** With several venues the command refuses to guess and lists the addresses (`main.rs:113-119`). The answer begins with the address (`main.rs:121`). Part 11 B and C say so (`RUNBOOK.md:446`, `:487`). Test: the drill `one_venue_comes_back_alone` (`drills.sh:188-189`).

### V7. `add-venue` takes over a database that is there already (low)

**Place:** `crates/server/src/venues.rs:151-167`, `docs/RUNBOOK.md:467-469`

**Who can do what (a slip of the operator):**
1. The venue at `north.example.ph` leaves. Part 11 D deletes its line, but the database stays until the owner has confirmed the download.
2. A new venue comes at `north-example.ph`. Both addresses give the name `venue_north_example_ph`.
3. `add` writes the line, finds the database, and brings it up to date. Then the command ends with "There is an owner already". The line stays.
4. At the next restart the new address opens with the bookings, staff and links of the venue that left.

**Why:** the primary key stops two look-alike addresses only while both are in the list. `add` does not tell a database it has just made from one that was there.

**Smallest repair:** if the line is new and the database exists already, refuse, and take the line back.

**Test:** add a venue, delete its line, add the look-alike address. It must be refused, and `other_venue` must be empty.

**Outcome: fixed.** The line and the look at the database are one transaction. A new line for a database that is there is refused and leaves nothing behind (`venues.rs:162-182`). This also covers a first database named `venue_…`. Test: `fr_64_…` (`venues/tests.rs:297-306`).

### V8. A venue whose secrets do not open is only a line in the log (low)

**Place:** `crates/server/src/venues.rs:64-72`, `crates/server/src/people/access/codes.rs:143-144`, `codes.rs:86-92`, `docs/RUNBOOK.md:312`

**Who can do what (a slip of the operator):** they replace `SECRET_KEY`. At that one start the database of venue B does not answer, or B is later restored from a copy from before the change. The operator signs in at the first venue, sees that it works, and removes `SECRET_KEY_BEFORE` as the runbook says. From then on no owner of B can sign in. Backup codes do not help, because `use_code` tries to open the secret first and ends with an error.

**Why:** for the first venue this stops the start. For the others it is one line in the log. Not stopping is right, but no alarm follows: the nightly check does not look at it (`copies/check.rs:28-34`).

**Smallest repair:** the nightly check also asks whether each sealed secret opens. The runbook says: sign in at **every** venue before you remove `SECRET_KEY_BEFORE`.

**Test:** seal a secret at the second venue with another key and run the nightly check. `right` must be false.

**Outcome: fixed.** The nightly check looks at the secrets of each venue (`copies/check.rs:254-256`). Parts 1 and 6 of the runbook say what to do (`RUNBOOK.md:49`, `:312`). Test: `watch_5_the_nightly_check_reports_secrets_that_do_not_open` (`copies/tests.rs:407`).

One sentence is missing: part 6 ends the old `SECRET_KEY` "with the second deploy", but part 1 asks for it when a copy from before the change is restored. Keep it for 16 days, as long as the oldest nightly copy.

**Outcome at `5ab62fe`:** the sentence is there now (`RUNBOOK.md:312`).

### V9. A sealed authenticator secret does not name its venue (low)

**Place:** `crates/server/src/people/access/codes.rs:203-220`, `docs/adr/0002-many-venues.md:32`

**Who can do what:** somebody who can already write to the databases copies the sealed secret of person 1 at venue A to person 1 at venue B. It opens there, so their own authenticator app gives valid codes for B.

**Why:** only the number of the person is sealed in, and each venue counts its people from 1. The decision record says "Everything that is signed with that key has to name its venue". The pass for the download does that (`copies/pass.rs:83-84`). This one was left out. It needs write access to the database first, and such a person can do worse, so it is low.

**Smallest repair:** seal in the number and then `app.name`. The name of the first venue is empty, so its secrets stay valid. Do it before the second venue starts, then nothing has to be sealed anew. `check_key` needs the name too.

**Test:** seal for person 1 at the first venue, open for person 1 at the second. It must fail.

**Outcome: fixed.** The number and the name of the venue are sealed in (`codes.rs:203-205`). The number always has 4 bytes, so number and name cannot be mixed up. Secrets of the first venue stay valid. Test: `nfr_32_a_sealed_secret_opens_only_at_its_venue` (`people/access/tests.rs:53`). One effect on a move: V20.

### V10. Limits count per venue, but protect what all share (low)

**Place:** `crates/server/src/lib.rs:62`, `crates/server/src/people/access/passwords.rs:21`, `crates/pictures/src/lib.rs:28`, `crates/server/src/copies/archive.rs:196-238`, `crates/server/src/copies/pass.rs:62-77`

**Who can do what:**
- **The owner of venue A** gets one pass for "Download everything". It is valid for 60 seconds and can be used any number of times. They start many downloads and read them slowly. Only the connections of the venue to its database, 8 to 20, limit how many are made at the same moment, and a finished file no longer holds one. Each one is a whole export in a temporary file, which stays until the last byte is sent. The comment in the code expects 6.5 GB for one after five years. When the disk is full, the copies of **all** venues fail, because they need temporary files too (`copies/seal.rs:64`).
- **A stranger** has 20 sign-ins a minute and 10 proofs in 10 minutes at *each* venue. All of them wait for the same 4 places for passwords and the same one for pictures. This makes the earlier finding L6 larger by the number of venues.

**Why:** each venue has its own limits, which is right for tries at a person, but the computer behind them is one. The time limit of 300 seconds ends when the answer begins, not when the file has been sent (`people/access/outside.rs:65`).

**Smallest repair:** one export at a time for each venue. The permit goes into the stream, so that it ends with the last byte. Share the limiters for sign-in and proofs between the venues. Do not share `inside`: its key is the number of a person, which repeats at each venue.

**Test:** start two exports with one pass and leave the first unread. The second must be refused. And: 20 sign-ins at the first venue, then the 21st at the second from the same connection must be 429.

**Outcome: open in part.** One download at a time for each venue (`copies/pass.rs:43`, `archive.rs:205`), let go with the last byte (`archive.rs:274-287`). Test: `nfr_32_one_download_of_everything_at_a_time` (`copies/tests.rs:1065`). Nobody but an owner with a fresh code can hold it, and only at their own venue.

**Breaking off goes around it.** The lock belongs to the request, but the work does not:
1. The owner starts the download and breaks off after a second, as soon as `pg_dump` runs.
2. hyper drops the request (hyper 1.13.1, `src/proto/h1/conn.rs:496-509`), and with it the lock.
3. `pg_dump` runs in `spawn_blocking` (`copies/seal.rs:121`). That cannot be stopped. It goes on to its end and fills its temporary file.
4. The pass is valid for 60 seconds, so they start the next one at once, many times.

Each one needs the size of the database on the disk and one connection to PostgreSQL that is not in the pool. PostgreSQL takes 100 for all venues together. With a small database each ends quickly, so this is low.

**Smallest repair:** make the file in a task of its own that owns the lock, and let the request only wait for it: `tokio::spawn(made(app, me, one)).await`. A dropped request then leaves the task and its lock alone.

**Test:** in another transaction, lock a table with `access exclusive`, so that `pg_dump` has to wait. Start the download, drop the request, start it again. The second must be 409 until the first `pg_dump` has ended.

**Limits for sign-in and proofs: accepted,** with a reason (`docs/adr/0002-many-venues.md:34`). I agree: with about 5 venues it is at most five times a small number, and tries at one person are counted in the database of that venue.

**Outcome at `5ab62fe`: fixed.** The work is a task of its own that owns the lock (`copies/archive.rs:207-213`). It goes on when the request is dropped. Each early end of it comes after `pg_dump` has ended, so the lock is never let go too soon. When nobody takes the answer, the file and the lock go away with it. Test: the new part of `nfr_32_one_download_of_everything_at_a_time` (`copies/tests.rs:1086-1106`), which is the one proposed here. If `pg_dump` hangs, only the download of this one venue is blocked.

### V11. "Download everything" of the first venue shows how many others there are (info)

**Place:** `crates/server/src/copies/archive.rs:37-44`, `crates/server/src/copies/mod.rs:147-148`, `crates/server/src/copies/store.rs:165-172`

**Who can do what:** the owner of the first venue opens `database.dump`. The rows of `other_venue` are not in it. But the table `copy_made` is, and its column `row_counts` holds `other_venue` with the number of its rows, for each copy. No name and no address. Owners of the other venues see 0.

**Why:** the count next to each copy goes over all tables. Often the owner of the first venue is the operator, who knows it anyway.

**Smallest repair:** put `copy_made` into `NOT_IN_DOWNLOADS`. It describes copies that the owner cannot reach with this file. Do not take `other_venue` out of the counts themselves, because `restore.sh` compares them.

**Test:** in `fr_62_the_owner_downloads_everything` (`copies/tests.rs:806`), make an hourly copy after the line for the neighbour. The dump must not contain a count for `other_venue`.

**Outcome: fixed.** `copy_made` is left empty in the download (`archive.rs:39-47`). Test: `fr_62_the_owner_downloads_everything` (`copies/tests.rs:822-857`) puts a count for a neighbour there and looks for it.

### V12. Restoring one venue opens the database server of all to the internet (low)

**Place:** `docs/RUNBOOK.md:445`, compare `docs/RUNBOOK.md:261`

**Who can do what:** for about an hour anybody on the internet can reach the sign-in of the live PostgreSQL with the data of all venues. Only its password is in the way. Part 5 B opens only a new, empty server.

**Why:** the copy has to be loaded into the same server, and the step uses the public address for that. Closing it is step 5, "Do 5 B, step 6", which is easy to miss, because that step also speaks of other things.

**Smallest repair:** make "Take the public access away" its own step right after step 3, and replace the password of `DATABASE_OWNER_URL` after it, as in part 6.

**Test:** none in code. After the drill at the test copy, a connection to the public address must be refused.

**Outcome: fixed.** Taking the public access away is a step of its own, as soon as the last command has run, and the password is replaced after it (`RUNBOOK.md:485`). The server is still open during steps 2 to 4. That is the price of this way.

### V13. Nobody can look into the old database that is kept after a restore (info)

**Place:** `docs/RUNBOOK.md:451-456`, `ops/test/drills.sh:185`

After step 3 the old database is closed for everybody, also for the owner of the server. The drill expects that. But "After every restore" asks for lost bookings and the highest invoice number, and the old database is the best source for both. The runbook does not say how to open it.

**Smallest repair:** one line: `alter database before_north_example_ph with allow_connections true`, look, then close it again. The app cannot reach it by mistake, because its name is not in the list.

**Test:** the drill runs that line and reads one row.

**Outcome: fixed.** Part 11 C, step 4, opens the old database, reads the numbers and closes it (`RUNBOOK.md:476-484`). The drill runs these commands and then checks that it is closed (`drills.sh:180`, `:186`).

### V14. `add-venue` accepts an address that can never work (info)

**Place:** `crates/server/src/venues.rs:148`, `venues.rs:122-124`, `migrations/0012_other_venues.sql:6`

- `http://` with the host of the first venue is accepted, because whole addresses are compared and not hosts. The first match wins, so the new venue is never shown.
- `http://` with a new host is accepted too. At Railway a page that is asked for over `http://` then leads to itself again (`people/access/outside.rs:101-104`), and over `https://` every change is refused, because the Origin differs (`outside.rs:115`). The address "cannot be changed later".

No venue gets the data of another. It only costs the operator time.

**Smallest repair:** compare hosts, and refuse `http://` when the first venue has `https://`.

**Test:** both addresses must be refused, and `other_venue` must stay empty.

**Outcome: fixed.** Hosts are compared, and `http://` is refused when the first venue has `https://` (`venues.rs:154-159`). Test: `fr_64_…` (`venues/tests.rs:232-247`).

### V15. One alarm for all hides the second trouble (info)

**Place:** `crates/server/src/copies/mod.rs:91-98`, `crates/server/src/copies/check.rs:275-282`, `crates/server/src/observe/watcher.rs:28-36`, `crates/server/src/venues.rs:178-182`

- While an alarm is red because of venue A, new trouble at B changes nothing. The log has it, but the log is read only when an alarm comes.
- If the tables of one venue cannot be changed, no venue gets the new version. That is the safe side, but the runbook does not mention it.

**Smallest repair:** a line in part 1 of the runbook: "Look for lines of every venue, also when you already know of one".

**Test:** none.

**Outcome: fixed.** The runbook says to look for lines of every venue, and that one venue can stop an update (`RUNBOOK.md:51`, `:198`). Each venue gets its own monitor (`RUNBOOK.md:439`), but see V19. A venue without a copy for 90 minutes is now told at once (`copies/mod.rs:122-138`, test in `copies/tests.rs:1004-1010`). With several venues, each break of more than 90 minutes will raise this alarm once at the start, before the first copy is made. That is noise, not a hole.

### V16. One database login has the same rights at every venue (info)

**Place:** `migrations/0005_rights.sql:53-59`, `crates/server/src/venues.rs:56`

`booking_app` can sign in to each database with one password. No path in the code lets a request choose the database: it comes from the list, which the app cannot change. So this matters only when the password is stolen or foreign code runs in the app. Then all venues are open, and not one. It follows from the decision to run one program. It should stand as an accepted risk in the decision record, in these words.

**Outcome: accepted,** in `docs/adr/0002-many-venues.md:33`. I agree with the decision and with its reason: one program would hold every login, so separate logins would protect nothing.

### V17. A stranger can use up the daily share, and a venue sends no invoices (medium)

**Place:** `crates/server/src/mail/send.rs:48-55`, `crates/server/src/people/access/limits.rs:62`, `crates/server/src/public/proof.rs:156-174`

**Who can do what:** a stranger without any account, with about 10 internet connections.
1. They hold hours, let the 15 minutes run out, take the hours again under another name, and send the late proofs of the first. This is the known finding L13. It was shown with 35 emails in 2 hours from one connection.
2. Ten connections, as long as enough hours are free, cause about 175 emails "We are checking your payment" an hour. The share gives back about 42 an hour. The 1000 are gone after about 8 hours.
3. From then on most emails of this venue wait, also invoices and QR codes of real players. After the first three tries, each tries again only once an hour (`send.rs:100-101`) and then needs luck to find a free place. After 3 days it is given up as `not_sent` (`send.rs:158-160`).
4. An invoice also waits for the "checking" email of the same booking (`send.rs:96-97`). So it may not even get its first try.

**Why:** emails that anybody can cause and emails that a clerk has caused take from the same share. Before the repair, the same 175 an hour needed about 12 days to use up the month. The share also counts for an installation with one venue, so it reaches the venue that is live now as well.

**Two smaller faults in the same place:**
- The share counts tries, not emails. A try that Resend does not take, and an email that is dropped because it is no longer true, cost a place too. After two busy days without Resend the share can be empty just when the emails could leave.
- Nobody tells the operator. `emails` turns red, and the runbook sends them to Resend's status page (`RUNBOOK.md:47`). The log has the right line, "this venue has sent its share of today", but the runbook does not know it.

**Smallest repair:** count in the database instead of in memory, as the comment at `limits.rs:61` already thinks of: in `claim`, count the emails to players with `sent_at` in the last 24 hours. Give "checking" a share of its own, such as 300, and all others 1000. Then only emails that left count, a restart changes nothing, and strangers can stop only the emails that strangers cause. An invoice must then not wait for a "checking" email that is held back by its share. Repairing L13 itself (count bookings in `no_court`) makes the attack slower too. Add the line of the log to part 1 of the runbook.

**Test:** send 1000 "checking" emails at one venue, then approve a booking. Its invoice must leave on the same day. And: let Resend refuse 1000 tries, then take them again. The next email must leave at once.

**Outcome at `5ab62fe`: fixed.** Each kind has its own share, so "checking" cannot take the place of an invoice. Only clerks cause invoices: everything that calls `mail_paper` is in `desk/` or `sales/`. Only emails that left count, and a restart changes nothing (`mail/send.rs:140-153`). A "checking" over the share is dropped, so the invoice behind it is free (`send.rs:55-60`). The runbook knows the line of the log (`RUNBOOK.md:47`). Test: `mail/tests.rs:445-484`.

What stays, and is no finding of its own:
- With L13, one connection reaches the 300 "checking" in about 18 hours. After that, players of this venue get no such email. That also hits "we could not keep the court for you". The page tells them the same when they send the proof, and staff can send the private link again. Repairing L13 ends this.
- After a decision that was taken back, "checking" waits for a place, up to a day, and the invoice of that booking waits behind it. That is rare and is meant so. No test covers this exception.

### V18. A restored venue sells with old invoice numbers before the numbers are set (low)

**Place:** `docs/RUNBOOK.md:466-487`

**Who can do what (a slip of the operator):** they follow part 11 C word by word. Step 6 says that the restart "opens the venue". In truth it is open after step 3: the running app connects to the database by its name, and the last command gives this name to the restored copy. Its tables are those of the running version, so everything works at once. It knows only the numbers up to the copy. If a clerk approves a payment before step 7, a number goes out that another player has already. The runbook itself says: "A number on two invoices cannot be put right."

**Why:** the warning "Do this before staff approve or sell anything" comes only with step 7. The repairs put reading the numbers, closing the access, a new password and the clean-up of step 6 of 5 B in between, so the gap is longer now. It was there before, and the first round of this check missed it.

**Smallest repair:** one sentence before step 1 of part 11 C: "Tell the staff of this venue: from now until step 7 is done, approve and sell nothing in the app. Use the paper booklet." And correct step 6.

**Test:** in the drill, ask `/api/venue` of the restored venue after step 3 and before the restart. It answers, which shows the gap. After the repair, the drill checks that the sentence stands in the runbook.

**Outcome at `5ab62fe`: fixed in the runbook.** The warning stands before step 1 and gives the reason (`RUNBOOK.md:452`), and step 6 no longer says that it opens the venue (`:488`). No test can see whether the operator tells the staff.

### V19. A restore takes the list of venues back too, and the new monitor does not see it (low)

**Place:** `docs/RUNBOOK.md:223`, `:439`, `:490`, `crates/server/src/venues.rs:27`, `:128-135`

**Who can do what (a slip of the operator):** they restore the first venue from a copy, by part 5 B or by the end of part 11 C.
- **A venue was added after that copy.** It is not on the list any more. `migrate` does not name it, although part 5 says that each start writes the missing names. Only the last paragraph of part 11 C speaks of it. If it was the only other venue, the first one now counts as an only venue and answers at every address. So players of the lost venue see the pages of the first one there. They cannot book there, because each change needs the right Origin.
- **A venue has left since that copy.** Its line is back. If its database still exists, the app opens it again, sends emails that still wait there, and makes copies of its players' data.

**Why the monitor is silent:** part 11 A, step 7, watches `https://north.example.ph/readyz`. But `/readyz` answers for any host, in the name of the first venue. So it says `ready` for a venue that is not on the list. It works only for one that is on the list and whose database is away. The next alarm is `nightly-copy`, in the morning.

**Smallest repair:** take `/readyz` out of `FOR_ALL`, and out of what an only venue answers for other hosts. Railway asks `/healthz`, and every monitor asks with its own address. In part 5 add: "The list of venues goes back too. Compare `select * from other_venue` with the addresses at Railway, and add or delete lines before the app starts."

**Test:** `/readyz` with an unknown host must be 404, with one venue and with two. Today `venues/tests.rs` expects 200 for a request without a host.

**Outcome at `5ab62fe`: fixed.** `/readyz` answers only at the address of a venue, also when there is only one (`venues.rs:26-30`, `:131-136`). Part 5 says for both ways that the list goes back, and gives the commands for a venue that is missing and for one that is back (`RUNBOOK.md:223`). Test: `nfr_32_the_address_decides_which_venue_answers` (`venues/tests.rs:194-195`, `:212-220`). Railway asks `/healthz`, and all drills ask with the right address.

### V20. A venue that moves out cannot start as the first one elsewhere (info)

**Place:** `crates/server/src/people/access/codes.rs:203-205`, `docs/adr/0002-many-venues.md:29`

The decision record says that a venue can be "moved to another server or handed over by itself". There it becomes the first venue, whose name is empty. Its authenticator secrets were sealed with the old name, so the program does not start. It says "Put the right key back", which does not help, because the key is right. Nothing is lost or open. Before the repair this happened only with a new `SECRET_KEY`, which a venue that is handed over needs anyway.

**Smallest repair:** a sentence in part 11 D: before the first start elsewhere, run the SQL of part 7 for each owner, then `pickleball-booking owner`.

**Test:** none needed.

**Outcome at `5ab62fe`: open in part.** Part 11 D has the sentence (`RUNBOOK.md:502`), and it works for a venue with one owner. With two or more it does not: `pickleball-booking owner` refuses as soon as the table has a second row with the role `owner` (`people/access/staff.rs:295-324`). It says "There is an owner already". Part 7, step 3, has a way out only for owners who are switched off. By then the SQL has taken the passwords of all owners, so no owner can get in.

**Smallest repair:** in part 11 D, before the SQL of part 7: "More than one owner? Keep one: `update staff set role = 'clerk', totp_secret = null where role = 'owner' and email_key is distinct from 'you@example.com';` That one makes the others owners again on the page Settings." This also covers owners who were switched off.

**Outcome at `a607642`: fixed in the runbook.** Part 11 D keeps one owner first, with the SQL from here, and then goes on with steps 1 to 3 of part 7 (`RUNBOOK.md:502`). After that the table has one owner, and `pickleball-booking owner` accepts that one (`people/access/staff.rs:314-319`). This owner can make the others owners again, and each gets a new link (`staff.rs:181-185`).

### V21. Whoever knows the emails of five staff can hold up all links to set a password (low)

**Place:** `crates/server/src/mail/send.rs:53`, `:141-153`, `crates/server/src/people/access/links.rs:135-148`, `crates/rules/src/staff.rs:16`

**Who can do what:** somebody without an account who knows the emails of at least five staff of a venue, such as a former clerk.
1. They ask for "Forgot your password?" for each of them, again and again. Three links may be open for one person, and each lasts an hour. That is up to 72 emails a day for each person, so 360 for five.
2. After about 20 hours the 300 places for `set_password` are used up. Then about 12 become free each hour, and the oldest email goes first.
3. Reset links now wait in a line. They last one hour, so the more people are in it, the more links are over before their turn.
4. Invitations stand in the same line, also the new link from another owner, which is the way back for somebody who is locked out (part 7 of the runbook).
5. An email waits for more than 30 minutes, so `emails` is red for all venues, as long as this goes on.

**Why:** reset links had a limit of their own, but now they share their places with invitations. Strangers can cause the first and not the second. Before `5ab62fe` neither had a share. It is low because nobody gets in, and invitations last 3 days and still arrive, only later.

**Smallest repair:** count the two apart. In `next_place`, for `set_password`, also compare `data->>'purpose'`, which stays in the row after sending. Do not take reset links out of the share: an owner can add any number of staff and ask for links for all of them.

**Test:** 300 reset links have left today at one venue. An owner sends an invitation. It must leave at once.

**Outcome at `a607642`: fixed.** The purpose of a link counts too, so reset links and invitations have 300 places each (`mail/send.rs:148-171`). For every other kind both sides are empty, so nothing changes there. Test: `nfr_32_one_venue_cannot_use_up_the_emails_of_the_others` (`mail/tests.rs:445`), with 300 reset links of today and an invitation that leaves. Reset links can still be held up in this way. The way back is then the new link from another owner.

### V22. A stranger can bring Resend to pause the emails of all venues (medium)

**Place:** `crates/server/src/public/proof.rs:155-174`, `crates/server/src/mail/send.rs:53-64`, `docs/adr/0002-many-venues.md:35`

**Who can do what:** a stranger without an account, from one connection.
1. They hold hours with invented email addresses and send an invented proof for each. Six unpaid holds are allowed at a time, and 24 hours that wait for a clerk (`crates/rules/src/booking.rs:14`, `:19`).
2. Each proof sends "We are checking your payment" at once, before any clerk has looked. The address does not exist, so the email bounces.
3. A busy day has 130 emails for one venue. Resend wants less than 4 % to bounce, which is 5 of them. L13 was shown with 35 emails in 2 hours, and the share allows 300 a day at each venue.
4. Resend may then pause the account: "Emails you send from the account are rejected. The pause doesn't lift on its own." ([limits](https://resend.com/docs/knowledge-base/account-quotas-and-limits)). No venue sends until Resend has looked at it.

**Why:** the address is checked only for its form, and this is the one email to any address that needs no clerk. It was possible with one venue too. Now it stops all of them. V4 named only clerks and owners, so the first two rounds missed it. The decision record accepts the pause, but names only "staff who type many addresses" and people who mark emails as unwanted. So the risk that was accepted is smaller than the real one.

**Smallest repair:** a stop for "checking" alone. When 5 emails of this kind from the last 24 hours are `did_not_arrive`, drop the next ones, as is done already when the share is used up, and write a line into the log. The index `email_sent` serves this question too. This cannot be turned against invoices. Its price: a stranger can switch off "checking" for a day with 5 emails and not with 300. If the owner does not want that, the decision record has to say that a stranger with one connection can cause the pause.

**Test:** 5 "checking" of today are `did_not_arrive`. The next "checking" must end as `not_sent`, and an invoice must leave.

**Outcome at `a607642`: open in part.** After 5 "checking" of the last 24 hours that did not arrive, no more of them leaves, and invoices go on (`mail/send.rs:35-37`, `:56-72`). Test: `nfr_32_made_up_addresses_end_the_emails_that_strangers_cause_and_no_others` (`mail/tests.rs:492`). The runbook and the decision record say so (`RUNBOOK.md:47`, `docs/adr/0002-many-venues.md:35`).

**The next email to the same address is not stopped.** My proposal missed this:
1. A clerk finds no money for an invented proof and rejects it. That is their daily work, and until then the court stays taken.
2. Each rejection sends "We could not accept your payment" to the address of the booking (`desk/payments/decide.rs:278`, `settle.rs:355`). Nothing asks whether that address has ever worked.
3. One connection can have 24 such proofs open. 5 or a few more bounce as "checking", and the others bounce as rejections. Then the hours are free again, and it starts anew. The share for `not_accepted` allows 300 a day.

So the sentence in the decision record that strangers can cause only "We are checking your payment" by themselves is true, but it does not hold what it promises.

**Smallest repair:** let the 5 count over `checking` and `not_accepted` together. While the stop is on, send a `not_accepted` only when the "checking" of the same booking is `delivered`, because that address works. Otherwise drop it. The page of the booking shows the rejection anyway. Invoices stay as they are.

**Test:** 5 emails of today are `did_not_arrive`. Two bookings are rejected: for one the "checking" was `delivered`, for the other it was dropped. Only the first rejection may leave.

What stays after that: the stop begins when the reports of Resend have come, so a few more can leave before. And it stands only in the log, because a dropped email raises no alarm.

**Outcome at `51452c9`: fixed.** The 5 count over `checking` and `not_accepted` together. After that, both leave only if the "checking" of the same booking is `delivered` (`mail/send.rs:55-64`, `:150-168`). Only a signed report of Resend writes `delivered`, and only staff can change the address of a booking. So an invented address cannot get around the stop. Invoices and all other kinds are not asked. The one exception, "checking again", needs a clerk who takes a decision back. Test: `nfr_32_made_up_addresses_end_the_emails_that_strangers_cause_and_no_others` (`mail/tests.rs:492`). It fails if one of the two kinds no longer counts, if the rejection leaves without a first email that arrived, or if the invoice stays. The runbook names the line of the log (`RUNBOOK.md:47`).

**What stays is accepted** (`docs/adr/0002-many-venues.md:35`), and I agree:
- Some more can leave before the reports of Resend are here. How many depends on how fast an address bounces. One connection can send 10 proofs in 10 minutes and have 24 open.
- 5 lost of 130 emails are 3.8 %, just below the 4 % of Resend. A stranger who comes back every day can keep a venue near that line. Resend's page names a warning, "Your sending needs attention", besides the pause, and our log shows each dropped email. If it ever happens, a smaller `LOST` is the first thing to change.
- While the stop is on, a player whose first email has not arrived gets no email about a rejection. The page of the booking shows it.

## Checked and found sound

Places in this table are those of `180c6d0`.

| What | Evidence |
|---|---|
| Unknown, missing and look-alike hosts get 404. Capitals do not matter. A port or a dot at the end does not match | `venues.rs:116-131`, `venues/tests.rs:170-196` |
| `X-Forwarded-Host` is read nowhere. Only `x-forwarded-proto` is, and it leads to the venue's own address | search over `crates/server/src`, `outside.rs:101-104` |
| A forged Host only chooses a venue. Each then asks its own database who somebody is | `auth.rs:103`, `auth.rs:144`, `rights.rs:381-417` goes through every address |
| Four paths answer for any host, and none gives data of a venue | `venues.rs:27`. `/readyz` says one of three sentences: `observe/mod.rs:33-48` |
| `/metrics` needs the token, compared in constant time. Its sums name no venue | `observe/mod.rs:51-62`, `:72-99` |
| A page of one venue cannot act at the other | `outside.rs:114-121`, `venues/tests.rs:198-209` |
| Links for staff, private links and QR codes at the door are random and looked up in the own database | `links.rs:182`, `auth.rs:103`, `desk/counter/door.rs:67` |
| The pass for "Download everything" names the address of the venue | `copies/pass.rs:82-85` |
| Keys against sending twice count in the own database | `once.rs:69` |
| A delivery report is checked for its signature before it is read. An unknown or missing tag falls to the venue that was asked, where no email has that id | `mail/reports.rs:31-34`, `:44-45`, `:63-67` |
| The trade name cannot break out of the From line: no quotes, no `<`, `>`, `@`, no line breaks | `send.rs:246-248`, `crates/rules/src/input.rs:35-42` |
| Tries, holds and the queue for pictures are kept for each venue, so person 1 at A cannot lock out person 1 at B | `lib.rs:62`, `limits.rs:54`, `public/mod.rs:38` |
| What is static in the process holds no data of a venue: fonts and engine for PDFs, places for passwords and pictures | `papers/src/pdf.rs:13`, `:19`, `passwords.rs:21`, `pictures/src/lib.rs:28` |
| Listing and deleting copies stay inside the folder of the venue. `venue_a` does not match `venue_ab`, and `hourly` of the first does not match `venue_x/hourly` | `store.rs:97`, `:243`; object_store 0.14.3 `src/prefix.rs`, `src/client/list.rs:70-72` |
| The dump is taken from the database of the venue | `copies/seal.rs:140`; sqlx-postgres 0.9.1 `src/options/parse.rs` |
| The good signal for copies and for the nightly check comes only when all venues are well. A database that is away counts as not well | `copies/mod.rs:91-98`, `check.rs:275-282` |
| The lock for copies counts for each database, so one venue does not hold up another | `copies/mod.rs:72-76` |
| Each venue has its own jobs, and one that hangs does not stop the others | `worker.rs:58-74` |
| The name in `create database` comes from the list, and the list takes only `venue_` with small letters, digits and `_`, at most 63 signs | `venues.rs:197-199`, `migrations/0012_other_venues.sql:5` |
| The running app cannot change the list of venues | `migrations/0012_other_venues.sql:9`, `venues/tests.rs:274-285` |
| Two look-alike addresses cannot share a database while both are in the list. A cut-off `add` can be finished | `venues.rs:153-160`, `venues/tests.rs:220-237` |
| `add-venue` for a venue that has an owner does not make a second one | `people/access/staff.rs:300-325` |
| `--venue` with an unknown address ends with an error and never falls to the first venue | `main.rs:146-152` |
| Names of folders from the storage cannot lead out of the folder for copies. A venue that is gone from the storage is reported | `ops/fetch-nightly.ps1:81-92` |
| `restore.sh` never writes into a database that has something in it | `ops/restore.sh:23-24` |
| Lines in the log name a venue only by its database, and only the operator reads them | `observe/logs.rs:43`, `worker.rs:70` |

## The repairs, checked for new holes and found sound

Places are those of `f48ec11`.

| What | Evidence |
|---|---|
| An only venue answers at every address, as the program did before this branch. Each change is still refused when the Origin is another one, and links in emails come from the settings, never from the Host | `venues.rs:128-135`, `outside.rs:115`, `links.rs:69-72`, `venues/tests.rs:211-216` |
| `add` leaves no line when it refuses. Two at the same moment wait for each other at the primary key. Cut off between the line and the database, a second run finishes it | `venues.rs:162-189`, `venues/tests.rs:273-306` |
| `migrate` ends with an error when the tables of a venue cannot be changed, so the new version does not start. It still sets the password of the app first | `venues.rs:209-210`, `main.rs:209-222` |
| The start waits at most 10 seconds for each other venue, and the first one may be up to 30 seconds late | `venues.rs:30`, `:71-77` |
| The lock of the download ends with the last byte: hyper drops a body whose announced length is reached, without asking it again | hyper 1.13.1 `src/proto/h1/dispatch.rs:411-417` |
| Somebody who reads slowly holds the lock only for the owners of their own venue, and Railway ends each request after 15 minutes | `lib.rs:57`, `:75`, `archive.rs:196-198` |
| The nightly look at the secrets writes only what each start writes: it seals anew with the new key, and deletes invitations that no longer open | `codes.rs:226-279` |
| The number of emails for each run is never divided by 0 and never 0 | `lib.rs:81-87`, `send.rs:34` |
| The counters go on with the other venues when one database is away, and say that one is | `observe/mod.rs:77-101`, `observe/tests.rs:202-206` |
| A venue is skipped on the computer in the Philippines only if it has no folder there and no nightly copies in the storage. One that was there once is still reported | `ops/fetch-nightly.ps1:93-97`, `ops/test/manila.ps1` |
| The address that `restore.sh` prints goes to psql as a value, so nothing in it is run | `ops/restore.sh:63-64` |

## The second repairs, checked for new holes and found sound

Places are those of `5ab62fe`.

| What | Evidence |
|---|---|
| The count is exact at its edge: the next try is at the moment when the oldest of the last 300 is 24 hours old, and then one place is free | `mail/send.rs:141-153` |
| An email that leaves while its delivery report is faster still counts, because the report writes `sent_at` too | `mail/reports.rs:64` |
| An email that waits for a place does not stop the others: the job goes on with the next one | `mail/send.rs:53-64` |
| The share is higher only on the test copy and in the program for browser tests | `config.rs:73-87` |
| Each question about the share uses the new index | the plans that the job `load` stored: "Index Only Scan", `email_sent` |
| The index is made without holding up the live site, in the same way as two earlier ones | `migrations/0006`, `0010`, `0013` |
| The lines for `other_venue` in the runbook fit the table: first the database, then the address | `migrations/0012_other_venues.sql:4-7`, `RUNBOOK.md:223` |

## Not settled

- Nothing was built or run here. GitHub's checks for `a607642` are green in every job that ran. Those for `51452c9` were still running at the end of this check, so its new test is judged by reading only.
- The job `load` was red for `5ab62fe`, and the program was not the reason: the check left out the question about the share, although the stored plans show that it used the index `email_sent`. Since `a607642` the check looks at it (`ops/load/plans.mjs:179`), and there the job is green.
- The red browser test of `f48ec11`, `live/queue-payments.spec.ts:34`, is explained. By the recording, as the author of the repair has read it, the proof came at 06:48:14.721 and the rejection at 06:48:15.437. Emails leave once a second. So "We are checking your payment" was no longer true at its turn, and dropping it was right. The daily share had no part in it. The test now waits for that email first.
- How Railway's entrance treats two Host headers, or a whole address in the request line. The code is safe with both, because Host only chooses a venue.
- Which plan the account at Resend has, over how many days Resend counts the 4 %, and how soon it pauses an account. Its page does not say the last two. They decide how much the accepted rest of V22 matters.
- The rules of the real bucket were not looked at. V1 is read from the runbook, the code and Cloudflare's pages.

## Commit

First round: `180c6d0d232cd32d25ab8a026874fcf1f08ddd34`, compared with `fa03770`. It began at `fb34d02`. The commit after that was read too: it changes two tests, one drill and three papers, and no code of the app.

Second round: `f48ec116db7e4cdf74ea3fbad6868376d32ec60f`, compared with `180c6d0`, both on `part/many-venues`.

Third round: `5ab62fef4385cf688307cee0c291c8570a04b566`, compared with `f48ec11`, on the same branch.

Fourth round: `a607642f6a9a746d70793f75fae49d588e6db009`, compared with `5ab62fe`, on the same branch. Only this difference was read, and what it touches.

Fifth round: `51452c90185c9d846d6d4314766b9f6b7606b749`, compared with `a607642`, on the same branch. Only this difference was read, and what it touches.
