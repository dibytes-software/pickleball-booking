# Design review, unfinished

Stopped on 2026-12-31 at the usage limit. There is no verdict. No picture has been judged yet, no heuristic scored and
no persona walked. No real user has tested the app.

## What was done

The first complete scan: CI run 52863245927 of `part/design-audit`, 21 addresses on all 17 routes, at 1280x800, 390x844
and 320x640, 63 pictures. It ran before the branch took in the newest main. It has findings, so the test
`design_scan` is skipped and proves no row. Every finding with its pages is in `scan-1.txt`. The pictures are in the
artifact `design-scan` of that run, which GitHub deletes after 3 days.

`ops/proof-rows` and the evals row `design-floor` name 360 pixels; the scan uses 390 and 320, as ordered.

## Findings of the scan that look real

| Page | Rule | What the scanner saw | Smallest repair | How sure |
|---|---|---|---|---|
| First page | console-error, motion-console-error | `/api/days/{day}` answers 400 when the page loads. | Ask for the day only once the server's time is known. | The 400 is in the program's log. The cause is read from `Home.tsx` and `clock.ts`: the first question uses the device's own date, and the test clock is two months ahead. A player would meet it only with a wrong clock or around midnight. Not tried. |
| Desk, 1280 | text-spacing-loss | "Held" and "15 min left" in the courts are cut off when a reader widens the text spacing. | Let the piece in the lane grow, or give its two lines room. | Seen by the scanner, picture not checked. |
| Desk | nested-cards | The frame of the screenshot has a shadow inside the card of the open payment. | Drop the shadow of `.shot > .frame`. | Judge with the picture. |
| Desk | nav-no-current | The venue's name links to `/staff` without `aria-current`. | Add it, as "Desk" has it. | Small. |
| Staff pages, phone | tap-target-44 (advisory) | The link "Desk" is smaller than 44 x 44. | Give the links of `.top` a minimum width of 44. | Not counted by the gate. |
| First page | motion-missing | The press of a court was not observed. | None yet. | Open. The press lasts 80 ms and may be over before the scanner looks. |

## Findings that look like misreadings of the scanner

They still count, so the gate stays FAIL until main decides on them: a harmless line of CSS, a named waiver with
`--ignore`, or a repair of the scanner. The row `design-floor` allows only `--ignore gradient-text`.

- `no-focus-style`, all 63 pictures: the scanner reads only top-level rules. The rule `:focus-visible` is in `bundle.css`,
  which `index.css` imports into a cascade layer. That the ring shows on every page still has to be seen.
- `clipped-text`: every one is on an `sr-only` text, which is meant to be invisible. This check does not leave those out.
- `nested-cards` on Bookings, Money, BIR and the log: rows of a list with a hairline, no card.
- `nav-no-current` on Settings and Setup: the links differ only in `?part=`, which the scanner does not compare.

## Next steps

1. Wait for CI on `part/design-audit`, then open its pull request and merge it. Until the scan is clean it reports without
   failing. The pull request has to say so, and that the page's CSP is off in the scanner's browser only.
2. Run the persona walk: `web/live/design-walk.spec.ts` on the branch `part/design-walk`. It has never run. That branch
   turns most CI jobs off and must not be merged. Its last commit says `[skip ci]`, so it needs another push to start.
3. Look at the contact sheets and every picture, then steps 3 to 7 of the protocol: heuristics, cognitive load, personas,
   `design-defects.tsv`, `design-critique.tsv`, verdict. Bookings, the record, To settle and the first page come last.
