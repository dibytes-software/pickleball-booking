# Surface

A class that turns any element into one of the five materials: `bz-felt`, `bz-green`, `bz-navy`, `bz-gold`, `bz-cream`.

Each has the grain of its own swatch on the board, its own cut edge, and its own way of taking words:

| Surface | Grain | Edge | Words |
| --- | --- | --- | --- |
| Green | Tight and level | Almost no light, dark foot | Foil, pressed in |
| Navy | The same, a little deeper | As green | Foil, pressed in |
| Gold | Short and round | Bright head, brown foot, shaded sides | `shade`, cut in |
| Cream | Long and soft, very faint | White head, warm foot | Green, printed |
| Felt | Wool with soft clouds | None: it is the table | Foil, flat |

Inside a surface use `--ink` for words, `--ink-soft` for quiet words and `--edge` for lines and borders. Never pick an ink by hand.

- Put `bz-felt` on `<body>`. The lamp hangs over the head of the page by itself.
- Green leads. Navy lies behind it or beside it. Gold is a trim or one small piece. Cream is where people read and write.
- Pieces side by side are cut from different places in the sheet, so no two show the same marks. This needs nothing from you.
- Never lay a grain over a photograph, a video or a picture of text.

You provide the element and its padding, or add `bz-card`.
