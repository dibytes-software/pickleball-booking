# Security check: venues are set up on a page

First looked at: the change from `a4af00c` to `441042f` on branch `part/venues-page`. Looked at again after the repairs: `fd26170`. Only read, nothing was run here. Where only a run can prove something, the test is named. The repairs of W7 to W10 in `6425099` were written after the second look. They follow its proposals, and no second person has read them; the tests named below ran on GitHub.

The question was: can a player, a clerk, a stranger, the owner of another venue, or somebody who has taken over the running app add a venue, become the owner of one, or reach the data of another? And what can a slip of the operator break?

**Short answer.** No way was found for a player, a clerk, a stranger or the owner of another venue to add a venue, to become owner of one, or to read or change another venue's data through the website. Of 10 findings, 9 are fixed, 1 is accepted (W6), and none is open. None was high or critical.

| Id | Severity | In one line | State at `6425099` |
|---|---|---|---|
| W1 | medium | After a restore, the name of a venue that was added since the copy is given to somebody else | fixed. After way A of the runbook, only its steps protect |
| W2 | medium | The page says that a venue is ready, but not that its tax archive has no lock yet | fixed |
| W3 | low | Somebody who has taken over the app can leave things behind that outlast new secrets | fixed |
| W4 | low | Typing an address that waits already takes the venue from its owner without saying so | fixed |
| W5 | info | The log of the first venue names the owners of other venues | fixed |
| W6 | info | Whoever makes the link for an owner can note the key for the authenticator app | accepted |
| W7 | low | The runbook deletes a database by a name that also exists on the old server | fixed |
| W8 | info | A clerk who was made an owner and never set up the app blocks the way back in | fixed |
| W9 | info | A place that is given away during an update can hide that its tables are old | fixed |
| W10 | info | "New link" for a venue that has just left adds it again, empty | fixed |

## Findings

### W1. A name is given away twice after a restore (medium)

An owner adds a venue, the database is lost, and the operator restores the first venue from a copy that is older. In that copy the database of the new venue is still an empty place. `migrate` made an empty database under that name and said nothing, and the next company could get it. Its copies would have gone into the folder of the first one.

**Outcome: fixed.** `migrate` drops a ready place whose database is gone, and names it (`venues/places.rs`, `plan`). Test: `nfr_32_a_name_whose_database_is_gone_is_not_used_again`. After way A (to a chosen minute) the database does exist, empty, and code cannot tell it from a place. There the runbook says to rename these databases before the app starts (part 5).

### W2. Ready, but the tax archive has no lock (medium)

The page works without the runbook, and only the runbook said that three rules at Cloudflare and a monitor are still missing. Without them, whoever has the storage key of the app can delete that venue's tax archive.

**Outcome: fixed.** The page says it beside the link, with the part of the runbook (`web/src/pages/staff/Venues.tsx`, `Ready`).

### W3. What a taken-over app can leave behind (low)

The app may hand out places and nothing else. But `http://north.example` beside `https://north.example` was a second line for one host, and could have answered in its place. And an account could be planted in an empty place, for the company that gets it next.

**Outcome: fixed.** Each host can be in the list only once (`migrations/0014`, index `other_venue_host`). Test: `nfr_32_the_running_app_cannot_change_the_list_of_venues`. The steps for a leak have the list checked and every place replaced (`docs/PRIVACY-STEPS.md`).

### W4. An address that waits already (low)

The form for a new venue also made a new link when the address was there. A slip ended the link of the real owner, and put another name on the account.

**Outcome: fixed.** Only the button "New link" does that. Test: `fr_64_the_owner_adds_a_venue_on_a_page`.

### W5. Names in the log of the first venue (info)

`venues.added` held the name of the new owner, and that log is in the download and in the tax archive for 10 years.

**Outcome: fixed.** The log holds the address and the database. The same test looks for the names.

### W6. The key for the authenticator app (info)

Whoever makes the link can open it first, note the key and pass the link on. That person then knows the second factor of the owner, but not the password.

**Outcome: accepted.** This person looks after the whole installation anyway. The page says to open the link only when setting up the venue for somebody (`docs/adr/0002-many-venues.md`).

### W7. Delete on the wrong server (low)

After way A the old and the new database service stand side by side. The first repair of W1 said `drop database`. On the old server that could have deleted the only complete data of a venue.

**Outcome: fixed.** The step renames, which can be undone.

### W8. An owner without the app (info)

A clerk who was made an owner keeps the old password until the link is used, and cannot sign in as owner. `has_owner` counted that account, so nobody could help the real owner when that one was locked out. It failed on the safe side.

**Outcome: fixed.** An owner counts with password and authenticator app, and not when switched off. Test: `fr_65_owners_who_cannot_sign_in_are_not_in_the_way`.

### W9. Trouble during an update (info)

Trouble with the tables of an empty place is only printed. If the version before gives that place away at the same moment, a venue starts with old tables.

**Outcome: fixed.** Then it counts as trouble at a venue, and the new version does not start (`venues/places.rs`). No test: it needs two programs at the same moment.

### W10. A new link for a venue that has left (info)

The list on the screen can be some seconds old.

**Outcome: fixed.** The answer is that the venue is not in the list any more. Test: `fr_64_the_owner_adds_a_venue_on_a_page`.

## Checked and found right

- **The page for the first account** works only at the first venue, only with `SETUP_CODE`, and only while nobody can sign in as owner. The code has at least 16 signs, is compared in constant time, and has the limit of 20 tries a minute for each connection.
- **The function `open_venue`** has a fixed search path, no SQL that is put together, and only the login of the app may call it.
- **Adding** is for owners of the first venue, and asks for a fresh code as soon as there is a second venue or the first one is open. They see a trade name and a state, and cannot get into a venue whose owner can sign in.
- **Links** are in no log, no email and no table of requests. A new one ends the one before.
- **The swap of the websites:** requests that run stay with the old set, and copies are locked for each database.
- **Two at the same moment:** the owners are locked, hosts are unique, and a place that is being given away is skipped.
- **The app itself cannot bring about a venue without an owner.** The last owner who can sign in cannot be switched off or made a clerk.

## Not settled

- How Railway treats an address with `*.`, and `preserve()` for a setting that does not exist, was not tried here. An empty `SETUP_CODE` counts as none.
- The rules of the real bucket and a real restore by way A were not looked at.
- No test covers the steps for way A.

## Commits

First look: `441042f`, compared with `a4af00c`. Second look: `fd26170`, compared with `441042f`.
