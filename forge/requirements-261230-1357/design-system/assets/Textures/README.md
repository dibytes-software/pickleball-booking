# Textures

One tile for each material, baked from its own swatch on the board. Each repeats without a seam, and is the grey that gives the photo back when it is laid over its own colour with `background-blend-mode: overlay`. On another colour it is too strong or too faint.

`components/bundle.css` already holds all five, as `--grain-green` and so on. Use these files where there is no stylesheet, such as in a design tool or in print.

- `green.webp`, on `green`: tight, level ridges.
- `navy.webp`, on `navy`: the same, a little deeper.
- `gold.webp`, on `gold`: short and round.
- `cream.webp`, on `cream`: long and soft.
- `felt.webp`, on `felt`: wool with soft clouds, 768px; the others are 288px.
