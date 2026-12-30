# Baize

Green and navy card, gilt, and writing paper, lying on dark felt under one lamp. The colours, the textures and the light were measured on the reference board.

## The idea

A screen is a table. The felt is the ground, and everything a person can use is a piece of stock lying on it. Depth comes from that alone: one lamp above, a cut edge, a shadow that falls down and to the right.

- Put `bz-felt` on `<body>`. Lay cards, letters and buttons on it.
- A material is a class. It lays the texture, and it sets the ink for whatever is inside: `--ink`, `--ink-soft`, `--edge`. Use those three and never pick an ink by hand.
- There is one theme. For something long to read, use a sheet of `cream`, not a light mode.

## Colour

| Role | Token | Where |
| --- | --- | --- |
| Primary | `green` `#1f3633` | Cards and panels; the ink on cream |
| Secondary | `navy` `#1f3241` | What lies behind or beside the green |
| Accent | `gold` `#c59940` | The one main button, a frame, a hairline |
| Accent | `cream` `#ecdec3` | Anything to read at length or to fill in |
| Ground | `felt` `#1f2c2a` | The table; `felt-lit` under the lamp, `felt-deep` in the corners |
| Lettering | `foil` `#ecdcbb` | Titles and text on felt, green and navy; `foil-dim` for labels |

Each stock has a `-deep` and a `-lit`: the hollows and the ridges of its own grain. Use them for a pressed and a hovered state, not as further colours.

- About two thirds felt and green, a fifth navy, the rest cream. Gold is an edge or one small piece, never a panel.
- Words on `gold` are `shade`. Words on `cream` are `green`, or `green-lit` when they are quiet.
- Never set words or lines in gold on cream: the contrast is 2:1.
- The palette has no red and no signal green. A state is said in words, with a heavier border.

## Texture

Every material has a grain of its own, baked from its own swatch on the board into a tile that repeats without a seam.

- **Green** and **navy**: tight, level ridges 3px apart, navy a little deeper.
- **Gold**: short and round, so it glitters rather than lies in lines.
- **Cream**: long and soft, and very faint. The paper in a letter is deeper.
- **Felt**: wool, with soft clouds.

A tile is laid over its own colour with `background-blend-mode: overlay`. The surface classes do this; for a surface of your own:

```css
.mine { background: var(--grain-navy) 0 0 / var(--grain-size), var(--navy); background-blend-mode: overlay }
```

- Keep the ridges level. Do not scale, turn, tint or animate a tile.
- Keep each grain on its own colour. Do not lay gold's on navy, or wool on stock.
- No texture over photographs, video or the inside of a field.

## Finish

A piece is finished as its material would be, and no two materials alike. Gilt has a line cut into it; green and navy cloth have the line stamped in gold; paper has a gilt foot; the envelope has a lit lip and two folds; a button that cannot be pressed is only marked for the knife. When you make a new piece, ask how a binder would finish that material, and do that once. Do not add a second decoration to a piece.

## Light

- `bevel`, `bevel-gilt` and `bevel-paper` are the cut edge of cloth, gold and paper. `shadow-stock` goes under what lies on the felt, `shadow-low` under a button.
- `well` presses something in: the inside of a field, a button held down.
- The only gradients are light: the lamp on the felt, its fall on gilt, letter and envelope, and foil. Do not add others.

## Lettering

Two faces, as on the board. **Newsreader** is engraved: `title` in capitals, `heading` in sentence case, `wordmark` in small capitals with an `imprint` under it. **Montserrat** is printed: `label`, `body`, `action`, `small`.

- One `title` to a page. Nothing is set smaller than `small`.
- `bz-foil` stamps one name in gilt, at 24px or more, on felt, green or navy.
- Write plainly and briefly: “Your game is ready”, “Save the film”. No exclamation marks, no emoji.

## Shape and space

- Stock is cut with a blade: `radius-stock` on everything. Only the paper inside a gilt frame is round, with `radius-inset`.
- `space-4` inside a card, `space-3` between things of a kind, `space-5` between groups.
- Pictures of things may lie a few degrees askew. Anything to press or to read stays straight.

## Focus and motion

- Keyboard focus is a solid 2px ring in the ink of the surface, 3px away from the piece.
- A button goes down one pixel when it is pressed. Nothing else moves.

## Logos and icons

The board shows the crest of a company. It belongs to that company and is not part of this system. Set a name in `wordmark` until there is a mark. There are no icons on the board, and none are supplied.

## Loading it

Load the tokens, then `components/bundle.css`. The textures are inside the stylesheet, and there is no script.

```html
<body class="bz-felt">
  <section class="bz-card bz-green">
    <h2 class="heading">Your game is ready</h2>
    <button class="bz-btn bz-gold">Watch it</button>
  </section>
</body>
```
