# Design review, second look

**Verdict: FIX** (31 December 2026). No real user has tested the app: not tested with users. Every score below is one
reviewer's judgment, made from pictures and a scripted walk.

20 of the 26 findings that were open are repaired and seen again, all three high ones among them. The look keeps to Baize on
every page. What holds the verdict back is one high finding, which the first look missed: **a double press on "Money
arrived, approve" approves two payments.**

| Criterion | First look | Now | |
|---|---|---|---|
| Open findings, critical or high | 3 high | 1 high | fails |
| Mechanical scan | SLOP 208, FAIL | SLOP 0, PASS | passes |
| DESIGN.md | valid | valid | passes |
| Expert score | 26 of 40, Acceptable | 29 of 40, Good | passes |
| Pictures and fonts of the app | valid | valid | passes |

The script's last line: `DESIGN_VERDICT: FIX`.

## Not judged yet

- **The printed sales list** (#126) and its new row under Money. It came to main while this look was going on. Its code was
  read, no picture of it was seen. On BIR papers only the new line in the first view was seen.
- The list of bookings when nothing is found: the walk asked with a wrong address and got the full list.
- Everything that came to main after f30d9a2.
- Real phones, a real screen reader, the counter's printer and scanner, sunlight, and any real person.

The printed list cannot turn this verdict: one open high finding is enough for FIX.

## What was looked at

- **Every page at four sizes**, 104 pictures of main at d669cf9 (CI run 52902500050). All 13 contact sheets were opened, no
  wrong or half-loaded page among them. The scan ran again at f30d9a2 (run 52905396953, clean); of those pictures only the
  owner's two sheets were opened, because only the owner's pages had changed.
- **A new walk** through every finding, at the page and not in the code: 129 files in the same first run. It covered phones
  from 320 up, a tablet, forced colours, 400% zoom, wider text, no connection, four payments and six courts.
- **A short walk for the double press**, run 52904469136.

The walks are on the branch `part/design-walk-2`, which is never merged. `pictures/` holds only new pictures, made smaller.

**A correction to the first report.** It said that every contact sheet had been opened. That was not so: player, clerk and
owner were opened for it, `first-day` and `invited` only in an earlier scan. This time it is true for the 13 sheets of
d669cf9.

## The open findings

All 34 rows with proof, picture and repair are in `design-defects.tsv`. 12 are open: 1 high, 5 medium, 6 low.

**High**

1. **D-29, desk: a double press approves two payments.** The next payment opens by itself, and its button stands where the
   last one was. Four tries, 150 to 1000 ms between the presses, two approvals each time. Nobody looked at the second
   payment, its email goes out, and only Carla can reverse it. Enter twice and a double tap on a phone are safe.
   `web/src/pages/staff/desk/Decide.tsx:60`: a payment that opened by itself takes no decision in its first second.

**Medium**

2. **D-30, walk-in: a name and Enter book at once**, in cash, while price, way to pay and button lie below the screen.
   `web/src/pages/staff/desk/WalkIn.tsx:93`.
3. **D-13, walk-in: the main button lies 200 pixels below the screen** at 1280 by 800. `WalkIn.tsx:126` to `131`. One repair
   for both: "To collect" and the button in a foot that stays at the lower edge of the panel.
4. **D-31, desk: after each decision the screenshot shrinks** from 295 to 223 pixels and is cut through the reference number.
   `web/src/pages/staff/Desk.tsx:117`, `web/src/styles/desk.css:102`. The repair of D-11 brought it.
5. **D-10, desk: the sixth court is not in view.** `web/src/styles/desk.css:92` and `:98`.
6. **D-32, Money: the bookkeeper's lists start 1390 pixels down** beside an empty half. `web/src/styles/owner.css:69`.

**Low:** D-08 main button on phones 640 high, D-17 the owner's third row, D-18 the queue's last line is still cut, D-21 the
account number breaks inside its digits at 320, D-33 short words that break badly on narrow phones, D-34 words left over.

## The five questions

**The main button of the walk-in at 1280 by 800.** It still matters, and more than before. Since the cursor starts in the
name, Enter is the natural next key, and it records a sale whose price and way to pay nobody has seen. It is medium and not
high because the panel says at once what it booked, and Ben can move it and correct the name. Repair it before the first
evening at the counter. A foot that stays in view is enough, the order of the fields can stay.

**The sixth court.** The promise in DESIGN.md is not kept: 816 of 800 pixels on a quiet desk, 849 with a warning, 839 after an
approval. Sixteen pixels alone would be a small thing. But the state after a decision is the usual one while Ben works
through the queue, and there even five courts end at 816 or, with a warning open, at 920. Repair D-31 first. If warning and
decision together still do not fit, DESIGN.md should name that exception, and that is the owner's to decide.

**The screenshot after a decision.** Not good enough. It is so for each payment but the first, and the cut goes through the
number that Ben compares. That is D-31.

**The owner's three rows on a phone.** Acceptable. They cost 46 pixels on pages that Carla reads in peace, and Settings is in
view instead of hidden at the side. It looks left over, because Settings stands alone, so D-17 stays open as low.

**"Press" and the empty motion list.** Right as it is. The press is real: one element, one pixel, 80 ms, and nothing with
reduced motion, measured again in this walk. The scanner knows no trigger that holds a button, so an entry would say
something it cannot check. The price is that scan and verdict say nothing about motion. For that part only the two tests
named in the first look stand as proof: `[design-motion]` in `web/tests/home.spec.ts` and `web/tests/keyboard.spec.ts`.

## Ten heuristics

The key issue of each is in `design-critique.tsv`.

| Nielsen's heuristic | First look | Now |
|---|---|---|
| 1 Visibility of status | 3 | 3 |
| 2 The words of the people | 2 | 3 |
| 3 Control and freedom | 2 | 3 |
| 4 Consistency | 3 | 3 |
| 5 Preventing errors | 3 | 2 |
| 6 Recognition, not recall | 3 | 3 |
| 7 Speed for the practised | 3 | 3 |
| 8 Only what is needed | 3 | 3 |
| 9 Help with errors | 2 | 3 |
| 10 Hints and help | 2 | 3 |
| **Together, of 40** | **26** | **29, Good** |

Preventing errors went down, not because the app got worse there, but because the first look did not try a double press.

Cognitive load: 2 of 8 checks fail. After a decision one card holds two payments, and the first view of the walk-in has no
main button.

## Five people

| Who | Red flags before | Now | Open |
|---|---|---|---|
| First-time player on a cheap phone | 6 | 2 | D-08 D-21 |
| Ben, clerk, people waiting at the counter | 6 | 6 | D-29 D-30 D-31 D-13 D-18 D-10 |
| Carla, owner, Sunday evening with the bookkeeper's lists | 3 | 2 | D-32 D-17 |
| Screen reader and keyboard only | 1 | 1 | D-30 |
| Low vision, 400% zoom, forced colours | 3 | 1 | D-21 |

The player's side is nearly done. What is left is almost all at the counter. The fourth person was walked with the
accessibility tree and the Tab key, not with a real screen reader.

## What works

- Whoever loses the tab after paying finds the way back to the pay page with its countdown.
- Errors go away when they are mended, and leaving with something typed asks first.
- With forced colours, at 400% zoom and with wider text nothing is lost but the one number of D-21.
- What is chosen looks the same on felt and on cream.

## The scan

Clean, and binding now: `web/live/design-scan.spec.ts` fails when it is not. It also runs once with motion allowed. Its 67
notes do not count and are explained in `scan.txt`. Two limits from the first look remain, each met with a small change that
repairs no defect: `nav-no-current` ignores what follows the "?" in an address, so the parts of Settings carry
`aria-current="false"`, and `clipped-text` takes words for screen readers for cut-off words, so `.sr-only` has an ellipsis.

## What comes next

The repair of D-29, best together with D-30, D-13 and D-31, which touch the same three files. Then a look at those places and
at the printed sales list, and a new verdict.
