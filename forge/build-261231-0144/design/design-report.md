# Design review, last look

**Verdict: SHIP** (31 December 2026, main at 446c950). No real user has tested the app: not tested with users. Every score
below is one reviewer's judgment, made from pictures and a scripted walk.

The third look said FIX, because four findings of medium weight were open. All seven findings that it left open are repaired,
each with a picture or a measurement of this look. One new finding of low weight is open. This was a short look at the seven
repairs, the printed list, and whether anything beside them moved. It was no fourth full round.

| Criterion | First look | Second | Third | Now | |
|---|---|---|---|---|---|
| Open findings, critical or high | 3 high | 1 high | none | none | passes |
| Open findings, medium | 12 | 5 | 4 | none | passes |
| Open findings, low | 11 | 6 | 3 | 1 | may stay |
| Mechanical scan | SLOP 208, FAIL | SLOP 0, PASS | SLOP 0, PASS | SLOP 0, PASS | passes |
| DESIGN.md | valid | valid | valid | valid | passes |
| Expert score, of 40 | 26, Acceptable | 29, Good | 30, Good | 30, Good | passes |
| Pictures and fonts of the app | valid | valid | valid | valid | passes |

The script and the stricter rule of these looks, by which an open medium finding means FIX, now say the same.

## The seven repairs

All 41 rows with proof, picture and repair are in `design-defects.tsv`.

| Finding | What was measured now |
|---|---|
| D-10, the sixth court (medium) | `DESIGN.md:150` says what holds. See the next section |
| D-35, the foot over the field in use (medium) | Tab and Shift+Tab through the whole walk-in at 11 window sizes, after "This time is taken" at 4, without a connection (Tab only) at 2: no field in use lies under the foot |
| D-36, the first page after the setup (medium) | The link stands at the end of the page at four sizes, the same as after loading the page again |
| D-37, no foot in low windows (medium) | In view at 1280 by 600, 1366 by 625 and 1280 by 480, with name, price and button together |
| D-38, "Court" torn from its number (low) | On one line in the main button at 360 and 320, and in "plays on Court 1". The message from the server can still break there |
| D-39, the paper number above the next name (low) | A line parts them, on the desk and on a phone |
| D-40, total and code on paper (low) | 3.8 mm apart, and every code of the walk on one line. A very wide code, about one in 100 by the arithmetic, breaks after its hyphen, and none is cut |

**A correction to the third look.** D-36 said that the first page breaks after Sign out too. That was read from the code and
is wrong: the sign-in page has no link to the first page.

## What is open

**D-41, low: the same sentence twice.** When two earlier bookings used the same reference number, the warning says "This
reference number was used on ..." once for each. That takes six lines and moves the fifth court out of view. It is rare, and
the warning itself is right. Smallest repair: one sentence with both booking codes.

## The courts at 1280 by 800

The specification asks for 5 courts without scrolling. The design promises up to six, and `DESIGN.md:150` now names the
exceptions that were measured:

| State of the desk | Lower edge of the sixth court, screen 800 | Of the fifth |
|---|---|---|
| Quiet | 797 | 751 |
| After a decision, short names | 797 | 751 |
| After a decision, the next name is long | 832 | 786 |
| With a warning | 837 | 791 |
| With a warning, the number was used twice before | 911 (third look) | **865** |
| With a warning after a decision, used twice before | 1011 | **965** |
| Beside the walk-in or the block | 830 (third look) | 784 |
| No connection | 850 (third look) | 799 to 804 |

## The printed list after #148

Carla printed the list, Ben typed a missing paper number, Carla printed the same days again: the same sales, none twice, the
same total, and the number in its row. A list of 60 made-up rows with long names, an address and a tax number takes 4 pages, with
column names and page number on each and the total at the end. Judged from the browser's PDF, not from a printer.

## Nothing beside them moved

121 pictures of the player's and the staff pages were compared with the third look by a program, and every measured number
with them. Three things differ: codes and numbers that are made anew in each run, a screenshot that had not loaded yet in one
picture of the third look, and 5 pixels that the line of D-39 takes after a decision.

## Not judged

- Real phones, a real screen reader, a real printer, the counter's scanner, sunlight, and any real person.
- The laptop at the counter, and how high its window really is.
- With six courts: a decision that somebody else made first, and the desk when everything is checked. The walk of the third
  look failed there through its own mistakes.

## What was looked at

- CI run 52923753043: the scan of every page (104 pictures), the walk of player and staff, the first day, and the walk
  through the repairs, on the repair branch at 84726f0. What came after it touches one sentence in `DESIGN.md` and
  the widths of two columns on paper.
- CI run 52925339757: the printed list and a decision on a phone, one change before the end. That change lets a very wide
  code break instead of being cut. It was not printed again, the test in `web/tests/owner.money.spec.ts` proves it.
- The first of these runs is red: in the walk of the first day the script looked for the link on the sign-in page that does
  not exist. Its pictures from before that step are the proof for D-36.
- The walks are on the branch `part/design-walk-2`, which is never merged. `pictures/` holds the proof of each row. Rows
  closed earlier keep their picture from then.

## Ten heuristics

The key issue of each is in `design-critique.tsv`. The short look gives no new points: the repairs remove faults, they add
nothing that earns a 4.

| Nielsen's heuristic | First look | Second | Third and now |
|---|---|---|---|
| 1 Visibility of status | 3 | 3 | 3 |
| 2 The words of the people | 2 | 3 | 3 |
| 3 Control and freedom | 2 | 3 | 3 |
| 4 Consistency | 3 | 3 | 3 |
| 5 Preventing errors | 3 | 2 | 3 |
| 6 Recognition, not recall | 3 | 3 | 3 |
| 7 Speed for the practised | 3 | 3 | 3 |
| 8 Only what is needed | 3 | 3 | 3 |
| 9 Help with errors | 2 | 3 | 3 |
| 10 Hints and help | 2 | 3 | 3 |
| **Together, of 40** | **26** | **29** | **30, Good** |

Cognitive load: none of the 8 checks fails.

## Five people

| Who | Red flags, first look | Second | Third | Now | Open |
|---|---|---|---|---|---|
| First-time player on a cheap phone | 6 | 2 | 0 | 0 | |
| Ben, clerk, people waiting at the counter | 6 | 6 | 5 | 1 | D-41 |
| Carla, owner, Sunday evening with the bookkeeper's lists | 3 | 2 | 2 | 0 | |
| Screen reader and keyboard only | 1 | 1 | 1 | 0 | |
| Low vision, 400% zoom, forced colours | 3 | 1 | 0 | 0 | |

No flag does not mean no trouble. It means that this reviewer found none. The fourth person was walked with the accessibility
tree and the Tab key, not with a real screen reader.

## The scan

Clean and binding: `web/live/design-scan.spec.ts` fails when it is not. Its limits remain. It opens each address afresh and
types nothing, so it met neither D-35 nor D-36. It ignores what follows the "?" in an address, it takes words for screen
readers for cut-off words, and it knows no trigger that holds a button, so scan and verdict say nothing about motion. For the
press of a button only two tests stand as proof: `[design-motion]` in `web/tests/home.spec.ts` and `web/tests/keyboard.spec.ts`.

## What comes next

Real people. One evening with Ben's and Carla's counterparts at the counter, on the counter's own laptop and with the printer
that is there, would find more than a fifth look of this kind.
