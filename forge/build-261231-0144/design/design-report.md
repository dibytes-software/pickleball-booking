# Design review, third look

**Verdict: FIX** (31 December 2026, main at 6119d36). No real user has tested the app: not tested with users. Every score
below is one reviewer's judgment, made from pictures and a scripted walk.

The high finding is repaired: a double press approves one payment. 11 of the 12 open findings are closed, each with a
picture or a measurement of this look. What holds the verdict back are four findings of medium weight: one is left over, two
came with the new foot of the walk-in, and one is a gap in that same repair.

| Criterion | First look | Second | Now | |
|---|---|---|---|---|
| Open findings, critical or high | 3 high | 1 high | none | passes |
| Open findings, medium | 12 | 5 | 4 | **fails** |
| Mechanical scan | SLOP 208, FAIL | SLOP 0, PASS | SLOP 0, PASS | passes |
| DESIGN.md | valid | valid | valid | passes |
| Expert score, of 40 | 26, Acceptable | 29, Good | 30, Good | passes |
| Pictures and fonts of the app | valid | valid | valid | passes |

**Two verdicts, and why this one counts.** The script's last line is `DESIGN_VERDICT: SHIP`, because it stops only for
critical and high findings. The rule for this look is stricter: a medium finding that is still wrong means FIX.

## The open findings

All 40 rows with proof, picture and repair are in `design-defects.tsv`. 7 are open: 4 medium, 3 low.

**Medium, with the smallest repair**

1. **D-36, the first page is broken when it is opened from the staff pages.** The link "Prices, rules and privacy" sticks
   see-through over the hours and courts. Carla sees that on her phone at the end of the setup, when she presses "See what
   players see". Players who come from outside never do. Two footers share one name.
   `web/src/styles/desk.css:78` to `81`: `.panel .foot` instead of `.foot`, in the `:has()` too.
2. **D-35, the foot covers the field in use** once it carries a message. After "This time is taken" Email and Mobile lie
   wholly under it at 1280 by 800, and the courts on a phone. `desk.css:81`: 290 pixels of free space instead of 150.
3. **D-37, no foot in low windows.** Below 640 pixels of height a name and Enter book a price nobody sees, as before.
   `desk.css:79`: `@media (min-height: 640px), (min-width: 768px) and (min-height: 480px)`.
4. **D-10, the sixth court.** See the next section. One sentence in `DESIGN.md:150`, with the owner's yes.

The first three are four lines in one file. The repairs were worked out from the code and the numbers, not tried.

**Low, they may stay open:** D-38 "Court" and its number on two lines at 360, D-39 the field for the last payment's paper
number right above the next name, D-40 total and booking code too close on the printed list.

## Six courts at 1280 by 800

`DESIGN.md:150` says that six courts stay in view also after a decision and with a warning open. **That is not true.**

| State of the desk | Lower edge of the sixth court, screen 800 | Five courts |
|---|---|---|
| Quiet | 797 | in view |
| After a decision, short names | 790 to 797 | in view |
| After a decision, message or next booking on two lines | 813 to 852 | in view, about 806 at most |
| With a warning | 837, and 911 when the number was used twice before | in view, 791 |
| With a warning after a decision | 876 to 932 | not in view, 854 and more |
| Beside the walk-in or the block | 830 | in view |
| No connection, the exception the sentence names | 850 | about 804 |

The test in `web/tests/desk.spec.ts` is green because it knows only short names and no warning. For Ben alone this would be
a low finding now: a short scroll in rarer moments. It stays medium because the approved design promises it.

## What was new

- **The foot of the walk-in.** Right in its normal state: price, way to pay and button stay in view, and with Tab and
  Shift+Tab at 9 sizes it covers no field. With forced colours and wider text it holds. Not right with a message (D-35).
- **The message beside the screenshot.** Good. The screenshot is never smaller than before a decision.
- **The printed sales list.** Good: A4 across, column names and page number on each page, the total at the end, no row cut
  in two, long names and addresses whole. A list with nothing sold prints a clean zero. The letters are 7 points, small but
  clear in the file. Judged from the browser's PDF. #148 came later and changes only which rows a second print holds. That
  was not looked at again.
- **Its row on Money.** Clear. For more than 31 days the button is off, and "One month at a time" says why.
- **The empty bookings list.** Good: it says what was looked for and offers the way on, "Look on every day" or "Show the
  days around today". At 1280 that button is as wide as the page. No finding.
- **Two columns on Money.** Good. The Tab key goes from the day to the missing numbers and then back left to the lists, a
  small detour. On phones the lists still come after the missing numbers.
- **Settings beside Sign out.** Good from 360 up. At 320 the bar has three rows.
- **67 packages less (#130).** Nothing looks different: the pages that no other change touched are the same, compared
  picture by picture with the second look by a program.

## Not judged yet

- Real phones, a real screen reader, a real printer, the counter's scanner, sunlight, and any real person.
- With six courts: a decision that somebody else made first, and the desk when everything is checked. The walk failed there
  through its own mistakes, twice.
- The laptop at the counter. How high its window really is decides how much D-37 and D-10 weigh.

## What was looked at

- **Every page at four sizes**, 104 pictures (CI run 52916239483). All 13 contact sheets were opened, no wrong or half-loaded
  page among them.
- **The walk** through every open finding, in the running pages: same run, and runs 52917637940 (the setup up to the first
  page) and 52918445223 (six courts, a taken time, no connection). The walks are on the branch `part/design-walk-2`, which
  is never merged.
- `pictures/` holds the proof of each row. Rows closed in the second look keep their picture from then.

## Ten heuristics

The key issue of each is in `design-critique.tsv`.

| Nielsen's heuristic | First look | Second | Now |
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

Cognitive load: 1 of 8 checks fails, the grouping after a decision (D-39).

## Five people

| Who | Red flags, first look | Second | Now | Open |
|---|---|---|---|---|
| First-time player on a cheap phone | 6 | 2 | 0 | |
| Ben, clerk, people waiting at the counter | 6 | 6 | 5 | D-10 D-35 D-37 D-38 D-39 |
| Carla, owner, Sunday evening with the bookkeeper's lists | 3 | 2 | 2 | D-36 D-40 |
| Screen reader and keyboard only | 1 | 1 | 1 | D-35 |
| Low vision, 400% zoom, forced colours | 3 | 1 | 0 | |

Ben still has five, but lighter ones: at 1280 by 800 none of them approves or books something nobody looked at. The fourth
person was walked with the accessibility tree and the Tab key, not with a real screen reader.

## The scan

Clean and binding: `web/live/design-scan.spec.ts` fails when it is not. Its limits from the earlier looks remain. It ignores
what follows the "?" in an address, it takes words for screen readers for cut-off words, and it knows no trigger that holds a
button, so scan and verdict say nothing about motion. For the press of a button only two tests stand as proof:
`[design-motion]` in `web/tests/home.spec.ts` and `web/tests/keyboard.spec.ts`.

## What comes next

The four lines in `desk.css`, and the owner's word on the sixth court. After that a short look at three places is enough: the
first page after the setup, the walk-in after "This time is taken", and the walk-in at 1280 by 600.
