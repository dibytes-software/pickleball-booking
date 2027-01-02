# Repaired after the audit and its re-check

`findings.md` and `recheck.md` stay as they were written, because they say what was true at their commits. This page says what became of the findings that were open there. The tests named here run on `main` with every change. The attack tests of the audit, on their own branch, were not run again.

| Finding | What was done | Shown by |
|---|---|---|
| M1-rest. Several connections still take a whole day | Everybody together can have three quarters of a day's court hours waiting. So a whole day cannot be taken any more, but the online booking of one day can still be stopped from three connections. The last quarter is then for the desk | `nfr_19_many_connections_do_not_take_a_whole_day`, `gv_22_a_quarter_of_the_day_stays_free` |
| M2-rest. "Download everything" holds private links that work | Issue 122. Links and password hashes are left out of that file. The secrets of the authenticator apps stay in it, encrypted with SECRET_KEY. The encrypted copies for a restore keep everything | See `crates/server/src/copies/tests/download.rs` |
| M3. main, test-copy and live are not protected at GitHub | Issue 68. `ops/repository-rules.sh` sets the rules, and the release has a key of its own | Tried with the administrator's account: a push to `main`, a new branch `live` and new tags are refused |
| L6. A few connections keep the one place for pictures busy | Four ordinary pictures and one large one are opened at a time, and each connection waits in a line of its own | `nfr_19_a_screenshot_does_not_wait_for_large_files_or_for_those_of_one_connection` |
| L11. An address that is removed keeps its link | Pull request 173 | `fr_28_a_removed_address_gets_no_email_that_waited` |
| L12. A stranger uses up the 8 hours of a person | A proof of somebody who has paid is taken also then. The money stands on "To settle". A connection that is full is still asked to wait, because that is the limit itself | `crates/server/src/public/tests/holds.rs`, the tests about late proofs |
| L13. Late proofs without a court are counted by no limit | They count for their connection until they are settled | `nfr_19_a_connection_is_known_only_while_something_waits` |
| I6. A restart forgets which connection made which booking | It is in the database now, as a sign that cannot be read without SECRET_KEY | The same test |

Accepted as they are, for the reasons given there: L8, L9-rest, L14, L15 and the other notes for information.
