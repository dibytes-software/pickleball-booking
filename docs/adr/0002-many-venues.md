# A database for each venue

Status: decided for the owner on 2 January 2027, after they asked for several venues (A-127 to A-131). Changed on the same day: venues are added on a page, without a restart, because the owner wanted no commands (A-129, A-132 to A-134)

**In short:** to let one installation serve many venues, we give each venue its own PostgreSQL database and its own web address, and neglect one shared set of tables with a venue number in each row, a schema for each venue, and an installation for each venue. That keeps venues apart by construction and leaves every existing query and row as it is. We accept that the number of venues is limited by database connections.

## What had to be true

1. Nobody at one venue can see or change anything of another, not even through a mistake in one query.
2. Each venue is its own seller for the BIR: numbers without gaps, a log that nobody can change, its own records for 10 years.
3. What the first venue has entered stays as it is.
4. A venue can leave with all its data, and can be restored alone.
5. One person can run it.

## What was compared

| Way | For | Against |
|---|---|---|
| **A database for each venue** (chosen) | A connection cannot read another database. 466 checked queries, number series, log chain, copies, restore and leaving work without a change. Nothing has to be moved | Connections for each venue; changes to tables run once for each |
| A venue number in each row, with row security | One set of connections, good for thousands of venues | Every table, key and query changes. One wrong setting opens all venues at once. Copies, restore, the log chain and "Download everything" have to be taken apart by venue |
| A schema for each venue | One database | Functions and triggers name the schema `public`. Which schema counts hangs on a setting of each connection, and a wrong one shows another venue |
| An installation for each venue | Nothing to build | A bill, settings, alarms and updates for each. It is not one app for many venues |

The address decides which venue answers, not a part of the path such as `/north/…`. So a browser itself keeps the sign-in of two venues apart, and links, QR codes and the check against forged requests stay as they were.

## Consequences

- Good: a mistake in one query can show a person too much of their own venue, never of another.
- Good: one venue can be restored, moved to another server or handed over by itself.
- Bad: each venue needs connections of its own, 1 when nothing happens and up to 20 when it is busy. During an update two copies of the app run side by side. So the app counts three for each venue and makes room for as many as `max_connections` allows: 30 venues with the 100 of a new PostgreSQL, 163 with the 500 of the one at Railway (seen on 2 January 2027). Three things keep a quiet venue at 1: its jobs wait for each other for a moment, its connections end after 20 seconds, because the jobs would otherwise use all that were ever opened in turn, and the copies are made for one venue after the other. The drill "thirty venues" in `ops/test/drills.sh` runs two copies with 30 venues each on a PostgreSQL that takes 100.
- Bad: questions over all venues, such as the total of a chain, have to be asked at each one.
- Risk: what is shared is shared by all: one program, one mail address, one key for the copies, one `SECRET_KEY`. Everything that is signed or sealed with that key has to name its venue.
- Risk, accepted: the app has one database login, `booking_app`, with the same rights at every venue. The program never mixes them, but whoever takes over the running program has them all. A login for each would not help, because the program would hold all of those too.
- Risk, accepted: limits for signing in and for payment proofs count at each venue, so somebody can use up the share of several. The slow parts, such as checking a password, share one queue. The work behind a download of everything is done once at a time for each venue.
- Risk, accepted: all venues send through one account at Resend. Each may send 300 emails of one kind within 24 hours, so one that abuses every kind needs two weeks to use up the 50,000 of a month, and the log names it from the first day. But Resend pauses an account when more than 4 % of its emails do not arrive, and then no venue sends until Resend has looked at it. Strangers can cause "We are checking your payment" with an invented proof, and its rejection by a clerk sends a second email to the same address. After 5 of these that did not arrive within 24 hours, both leave only if the first one for that booking arrived. Some more can leave before the reports of Resend are here. Staff who type many addresses that do not exist, or people who mark the emails of one venue as unwanted, can still bring it that far. If venues of other companies come, give each its own key of its own account.
- Who asks for an unknown address gets "There is no venue at this address" only from the second venue on. An only venue answers at every address, as before. `/readyz` is the exception: it answers only at the address of a venue, so that its monitor notices when the venue is gone.

## Adding a venue on a page

An owner of the first venue adds others on the page "Venues". A new venue needs a database, and only the login that owns the tables can make one. Three ways were compared:

| Way | For | Against |
|---|---|---|
| **Databases made in advance** (chosen) | `migrate`, which runs before each start with that login, keeps empty databases ready. The app gets one through the function `open_venue`, which can do nothing else | The number of places is fixed until the next deploy |
| The app keeps the login of the owner of the tables | Any number of venues at any time | Whoever takes over the app could change invoices and the log of every venue, which nobody can now |
| A second program that makes databases | The app stays weak | One more thing to run, to watch and to keep safe |

- The first account of an installation is made on a page too. Nobody can invite that person, so the page asks for `SETUP_CODE`, which only somebody who can see the settings at Railway knows. It works only while no owner can sign in.
- An owner of the first venue decides who gets a venue. So the code from the authenticator app is asked for as soon as one was added, even if the first venue itself never opens.
- Whoever makes the link for a new owner could open it first and note the key for the authenticator app. That is accepted, because this person looks after the whole installation anyway. The page says so, and the password stays unknown to them.
- The names of the databases are made up and never used twice. After a restore, a place without its database is dropped and gets a new name. The copies of a venue that has left can therefore never be mixed with those of a new one.

## When to look at it again

More than 100 venues, venues that sign up by themselves, or an owner who needs numbers over several venues. The first step is then a connection pooler in front of PostgreSQL, not a shared set of tables.

## How it is checked

FR-63, FR-64, FR-65 and NFR-32 in `evals/fullstack/pickleball-booking.spec.yaml`. The widest check calls every address of the app at one venue with the sign-in and the private link of the other.
