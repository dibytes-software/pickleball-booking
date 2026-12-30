# Field

A place to write, pressed into the stock it lies on: `bz-field` round a `label` and an `input`, `select` or `textarea`; `bz-check` on the `label` round a tick box.

- An `input` is a plain well of `cream-lit`. A `select` is a drawer: its arrow stands behind a gold line. A `textarea` is ruled paper, and its lines move with the text, so leave its line height alone. A tick is a chip of gilt laid in a square hole.
- The label is always there. A placeholder only shows an example.
- When something is wrong, set `aria-invalid="true"` and say what is wrong, and how to mend it, in a `small` note tied with `aria-describedby`. The border gets heavier. The palette has no red, so the words must carry it.

You provide the ids that tie the label and the note to the input.
