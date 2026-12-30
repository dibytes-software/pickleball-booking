# Can the app spot a reused payment screenshot?

Test of 30 December 2026. It asks whether a program can tell "the same receipt, saved again" from "another receipt of the same wallet". All receipts were invented; no real screenshot was used.

## What was tried

- Receipts drawn in a browser at phone size (1170 by 2532 pixels), in two layouts: blue with a white card, and plain white. Most show the same amount and the same payee. Only the reference number, the time and the name differ. That is the hardest case: two ₱400 payments on the same evening.
- Each receipt was saved again in four ways: full size as JPEG, at 63% of the size as a chat app might, at half size, and at a third of the size with strong compression.
- For each method: the largest difference between a receipt and its own copies, against the smallest difference between two different receipts.

## Results

**The usual fingerprint of 64 points does not work.** 60 receipts, 1,770 pairs. For half of all pairs it saw no difference at all. It would raise a false warning on nearly every payment. Finer versions with 256 and 1,024 points failed too.

**A grid of 128 by 277 cells works.** Two cells count as different when their brightness differs by more than 40 of 255 steps.

| Receipts | Same picture, saved again: at most | Different receipts: at least | Pairs |
|---|---|---|---|
| Blue, set 1 | 2 | 39 | 780 |
| White, set 1 | 10 | 59 | 780 |
| Blue, set 2 | 2 | 46 | 780 |
| Blue, set 3 | 2 | 41 | 780 |
| White, set 2 | 10 | 64 | 780 |
| White, set 3 | 9 | 66 | 780 |

The grid was picked with the first two sets. The other four were new receipts made after that, and the result held.

**It is small enough to keep for 10 years.** Stored with 16 brightness steps instead of 256, two more sets still separated: at most 10 cells for the same picture, at least 38 for different receipts, counting cells that are 3 or more steps apart. One receipt then needs about 1 KB, so 22,000 receipts a year need about 24 MB. Comparing one receipt with 1,000 others took under 0.1 seconds in a slow test program.

## What this does not show

- Real GCash, Maya and bank receipts were not tried. The build must repeat this with a few real ones that the owner blanks out, before the limit is fixed.
- A copy at a third of the size was not recognised (188 to 234 cells). A cropped copy was not tried.
- An edited fake is not caught by any of this. The reference number check and the clerk's look into the wallet stay the main protection (A-48).

## What the build should do

Compare the exact file first, then the grid. Start with a warning below 25 different cells, and adjust with real receipts. A warning never blocks; it asks the clerk for a reason (A-15).
