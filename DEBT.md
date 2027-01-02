# Deliberate shortcuts

Each of these is simpler than it could be, on purpose. The place in the code says so with a comment that begins with `ponytail:`. None of them breaks a rule of the approved requirements today. The third column says when one of them starts to matter, and the last one what to do then.

Each row has an issue on GitHub with the label `ponytail-debt`. To see whether this list is still complete: `git grep -n "ponytail:" -- crates web ops`.

| Issue | Place | What it cannot do | It matters when | Then |
|---|---|---|---|---|
| [137](https://github.com/Jss-on/pickleball-booking/issues/137) | `crates/server/src/people/settings/cleanup.rs` | Clearing a year of old invoices is one statement. | From 2038 on, if it takes longer than the worker gives it (see issue #115 too). | Clear one month at a time. |
| [139](https://github.com/Jss-on/pickleball-booking/issues/139) | `crates/server/src/copies/archive.rs`, `everything` | "Download everything" is one file in one request. After five years it has 6.5 GB. Railway ends a request after 15 minutes, so the line needs 70 Mbit/s by then. | The download breaks off. | Put the file into the storage of the copies, and answer with a link that works for an hour. |
| [140](https://github.com/Jss-on/pickleball-booking/issues/140) | `crates/server/src/copies/mod.rs` | A copy is written to the disk on a thread that also answers requests. | Copies are larger than 1 GB. | A thread of its own for writing. |
| [141](https://github.com/Jss-on/pickleball-booking/issues/141) | `crates/server/src/mail/send.rs` | An email that Resend took, while every answer to us was lost for a day, goes out twice. | A player reports the same email twice. | Ask Resend for the email before sending it again. |
| [142](https://github.com/Jss-on/pickleball-booking/issues/142) | `crates/rules/src/day.rs`, `MANILA` | Manila is a fixed eight hours ahead of UTC, as it has been since 1990. | A law brings back summer time. | Look the zone up by its name. |
| [143](https://github.com/Jss-on/pickleball-booking/issues/143) | `web/src/pages/staff/desk/Block.tsx` | A block is looked for among the first 50 that run or are coming. | A venue has more than 50 blocks ahead. | Ask the server for one block by its id. |
| [144](https://github.com/Jss-on/pickleball-booking/issues/144) | `web/src/pages/staff/money/PaperNumbers.tsx` | The page shows the first 50 bookings without an invoice number. The next ones come when these are done. | Staff want to begin with a later one. | Pages, as in the list of bookings. |
| [145](https://github.com/Jss-on/pickleball-booking/issues/145) | `ops/load/five-years.sql` | The five years of made-up data have tiny files instead of real ones, so they take 0.6 GB and not 3 GB. | The time that a backup takes matters. | Measure on a real copy. |
