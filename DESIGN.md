---
name: Pickleball booking, in Baize
description: The owner's design system Baize. Green and navy card, gilt and writing paper lie on dark felt under one lamp.
mode: operate
status-cue: label
colors:
  background: '#1f2c2a'
  on-background: '#ecdcbb'
  surface: '#1f3633'
  on-surface: '#ecdcbb'
  on-surface-variant: '#dacdae'
  primary: '#c59940'
  on-primary: '#0d1313'
  secondary: '#1f3241'
  on-secondary: '#ecdcbb'
  paper: '#ecdec3'
  on-paper: '#1f3633'
  input: '#f9edd3'
  on-input: '#1f3633'
  outline: '#c59940'
  green: '#1f3633'
  green-deep: '#132926'
  green-lit: '#2d4441'
  navy: '#1f3241'
  navy-deep: '#132535'
  navy-lit: '#2c3f4e'
  gold: '#c59940'
  gold-deep: '#a47822'
  gold-lit: '#e5ba5f'
  cream: '#ecdec3'
  cream-deep: '#ddceb1'
  cream-lit: '#f9edd3'
  felt: '#1f2c2a'
  felt-deep: '#172221'
  felt-lit: '#2e413f'
  shade: '#0d1313'
  foil: '#ecdcbb'
  foil-dim: '#dacdae'
  foil-lit: '#fdf6d4'
  letter-frame: '#b68a33'
  envelope: '#182630'
typography:
  title: { fontFamily: "Newsreader", fontSize: 56px, fontWeight: 500, lineHeight: 1.05, letterSpacing: 0.02em }
  heading: { fontFamily: "Newsreader", fontSize: 30px, fontWeight: 500, lineHeight: 1.15 }
  wordmark: { fontFamily: "Newsreader", fontSize: 44px, fontWeight: 400, lineHeight: 1, letterSpacing: 0.04em }
  imprint: { fontFamily: "Newsreader", fontSize: 15px, fontWeight: 500, lineHeight: 1.2, letterSpacing: 0.3em }
  figure: { fontFamily: "Newsreader", fontSize: 24px, fontWeight: 500, lineHeight: 1 }
  label: { fontFamily: "Montserrat", fontSize: 14px, fontWeight: 550, lineHeight: 1.3, letterSpacing: 0.05em }
  body: { fontFamily: "Montserrat", fontSize: 16px, fontWeight: 400, lineHeight: 1.55 }
  action: { fontFamily: "Montserrat", fontSize: 16px, fontWeight: 600, lineHeight: 1 }
  small: { fontFamily: "Montserrat", fontSize: 14px, fontWeight: 500, lineHeight: 1.45 }
spacing: { space-1: 4px, space-2: 8px, space-frame: 14px, space-3: 22px, space-4: 40px, space-5: 64px }
rounded: { stock: 3px, inset: 10px }
terms:
  Hold: [reservation, lock]
  Proof: [slip]
  Payment to check: [ticket, request]
  Approve: [verify, validate]
  Reject: [decline]
  Booking: [appointment, reservation]
  Booking code: [token, booking ID]
  Walk-in: [manual booking]
  Block: [maintenance booking]
  Check-in: [validation]
  To settle: [suspense]
  Invoice: [official receipt]
  Credit memo: [void]
  Clerk: [admin, user]
components:
  button-main: { backgroundColor: "{colors.gold}", textColor: "{colors.shade}", rounded: "{rounded.stock}", height: "48px" }
  button-main-on-paper: { backgroundColor: "{colors.green}", textColor: "{colors.foil}", rounded: "{rounded.stock}", height: "48px" }
  button-second: { backgroundColor: "{colors.navy}", textColor: "{colors.foil}", rounded: "{rounded.stock}", height: "48px" }
  hour: { backgroundColor: "{colors.navy}", textColor: "{colors.foil}", rounded: "{rounded.stock}", height: "66px" }
  hour-chosen: { backgroundColor: "{colors.cream}", textColor: "{colors.green}", rounded: "{rounded.stock}", height: "66px" }
  field: { backgroundColor: "{colors.cream-lit}", textColor: "{colors.green}", rounded: "{rounded.stock}", height: "48px" }
---
# Design system: Baize

The look is the owner's own design system, Baize (31 December 2026). It replaces "Floodlights". What the owner chose earlier stays: the order of the steps, "One desk" for the counter, and the wording.

- **Rules and files:** `design-system/`, a word for word copy. Read `design-system/README.md` first, then the notes in `design-system/components/`. This file only says how the app uses Baize. Whatever it does not mention follows Baize.
- **Drawings:** `wireframes/slot-picker-a-felt.png` (player) and `wireframes/payment-queue-a-desk.png` (counter). Take their structure, pieces and wording, never their code.

## Overview

**North star: the counter of a good club.** Everything a person can use is a piece of card, gilt or paper lying on dark felt. Nobody has to learn the system: what can be pressed looks like a piece, what is chosen lies face up, what waits is in the envelope.

- Player pages: one column, one decision a screen, one main button.
- Desk: the queue on the left, the open payment on the right, tonight's courts below, laid out on the felt itself.
- What it must not look like: a grey form, scheduling software, a calendar table.

| Pattern | Learned from | Used for |
|---|---|---|
| Photo on top, times under it | Playtomic, court list | First page |
| Work waiting next to the open item | Mercury, needs approval; Expensify, inbox | Desk |
| One amount, a comment, then two buttons | BILL, approve request | Open payment |

## How the app uses the materials

| Material | Here it is |
|---|---|
| Felt | Every page. On the desk it is also the table where tonight's bookings lie |
| Green card | What matters most: choosing an hour, the open payment, the amount to send |
| Navy card | What goes with it: the queue, a closed court |
| Cream card | Where people write or read at length: details, proof, settings, lists, invoices, privacy text |
| Gold | The one main button of a view. Otherwise only an edge |
| Envelope | The payment is being checked. The letter stands in it, closed |
| Letter | The one message that counts: "Court 2 is yours" with the QR code, or a dialog such as "Someone was faster". One to a view |
| Visiting card | The venue's name on the first page, in foil, next to the photo |

**Face up.** The chosen piece, or the piece that waits for a person, is turned to cream with a gilt foot. All others keep their colour. This one rule covers days, hours, courts, ways to pay, the open line in the queue and "To check" on the courts.

## Colors

- About two thirds felt and green, a fifth navy, the rest cream. Gold is an edge or one small piece, never a panel.
- Words take the ink of their surface: `foil` on felt, green and navy, `shade` on gold, `green` on cream. In code that is `--ink`, `--ink-soft` and `--edge`, never a colour picked by hand.
- Never set words or lines in gold on cream: the contrast is 2 to 1.
- There is no red and no signal green, and there are no icons. **A state is said in words, with a heavier border:** 2 pixels for a mark in a list ("Urgent, 14 min"), 3 pixels for a warning or a field that needs mending.
- One theme. No light mode, no dark mode.
- Measured on the real textures, even the least favourable 2 percent of the surface gives words at least 4.8 to 1.

shadcn's variables, so that its parts need no colours of their own:

| shadcn | On felt, green, navy | Inside `bz-cream` |
|---|---|---|
| `--background`, `--foreground` | felt, foil | cream, green |
| `--card`, `--card-foreground` | green, foil | cream, green |
| `--popover`, `--popover-foreground` | cream, green | cream, green |
| `--primary`, `--primary-foreground` | gold, shade | green, foil |
| `--secondary`, `--secondary-foreground` | navy, foil | cream-deep, green |
| `--muted-foreground` | foil-dim | green-lit |
| `--accent`, `--accent-foreground` | cream, green | green, foil |
| `--destructive`, `--destructive-foreground` | green, foil: a quiet button that says what it does | cream, green |
| `--border`, `--ring` | gold, foil | green, green |
| `--input` | cream-lit | cream-lit |
| `--radius` | 3px | 3px |

## Typography

Two faces. **Newsreader** is engraved: titles, headings, times, amounts, codes. **Montserrat** is printed: labels, text, buttons.

- One `title` to a page, in capitals set by the style. Up to 600 pixels wide, `title` and `wordmark` are 36 pixels. The desk has no `title`; its headings are enough.
- `figure` (24 pixels) is the size Baize gives the figures of a ledger. Hours, amounts in lists and account numbers use it too. Figures always have equal width.
- Nothing is smaller than 14 pixels.
- Baize's two font files have no peso sign. `Newsreader-peso.woff2` and `Montserrat-peso.woff2` add that one character, cut from the same originals. Load all four, or every price falls back to another typeface.

## Layout

- Breakpoints 360, 768, 1024, 1440. Player pages stay one column of at most 480 pixels. From 1024 pixels the photo and the visiting card lie beside it.
- Desk: at 1280 by 800 pixels the queue, the open payment and tonight's courts are in view without scrolling, with up to six courts. What is said about the last decision, a warning, an open panel or the line about a lost connection can move the sixth court below the edge. The fifth follows only with a message and a warning together. A warning says once what was used before, and names up to three earlier bookings in that sentence. What is said about the last decision stands beside the next screenshot, never above it. At 768 and below the open payment covers the list and has a way back. On a phone everything stands in one column, and only the table of tonight's courts scrolls sideways, inside its own box, never the page.
- `space-4` inside a card (`space-3` on phones), `space-3` between things of a kind, `space-5` between groups. The desk is tighter: `space-3` around and `space-frame` inside, because everything must be in view.
- Buttons are 48 pixels high or more. Bookings on the courts are 44. Nothing to press is lower.
- No card inside a card. Inside a card, use space or a `bz-rule`.

## Elevation & depth

One lamp above. `shadow-stock` under cards, letters and envelopes, `shadow-low` under buttons, `well` for what is pressed in. No other shadows and no other gradients.

## Shapes

Everything is cut with a blade: 3 pixels. Only the paper inside a gilt frame is round, 10 pixels.

## Imagery

- On the first page the venue's photo lies on the felt as a print with a cream edge, a few degrees askew, with the visiting card over its corner. No words and no texture lie on it. On a screen up to 700 pixels high both are lower, and the card with the hours is tighter, so that its main button is in the first view.
- WebP or AVIF of at most 100 KB, cropped so that the courts can be seen in a small print. Until the owner sends one, a public-domain photo stands in, with its credit.
- No photo on the other pages. No generated pictures of people or of courts that are not the venue.
- QR codes are `green` on plain `cream-lit` with their white space kept: no texture and never askew. Payment screenshots lie straight and without texture, as the player sent them.

## Components

Baize's own classes carry the look. shadcn gives the behaviour: focus, keyboard, dialogs.

- **Hour:** time engraved, "2 free" printed under it. Free is navy, chosen is face up, full is only marked for the knife (dashed) with the word "Full" and cannot be pressed. Hours of one price stand together under a label with that price, "₱400 an hour"; the next price starts a new group.
- **Day, way to pay:** a quiet button with only its edge; the chosen one is face up. **Court:** like an hour.
- **Main button:** gold on felt, green and navy; green on cream. It names the result, such as "Book Court 2", "Hold my court for 15 minutes", "Send proof", "Money arrived, approve". One to a view.
- **Copy button:** navy on green. It says "Copied" for 2 seconds, also to screen readers.
- **Reject:** the quiet button, 14 pixels away from "Approve" or more. The word carries it.
- **Warning in the open payment:** a 3 pixel border around the reason and the field "To approve anyway, write why", above the buttons.
- **Queue:** lines on navy, divided by hairlines. The open one is face up.
- **Tonight's courts:** one lane to a court, a hairline between lanes, bookings as pieces on the felt with the name and the state in words. Paid is green, To check is face up, Held is dashed with the minutes left, Closed is navy with the reason. The hour that is running shows the time instead of its own label, and a gold hairline runs behind the pieces.
- **Figures in a few lines:** a `bz-ledger` of 3 to 7 lines. **Lists and money pages:** a table on cream with hairlines between the rows.
- **Check-in answer:** for yes a letter, "Court 2, 7 to 8 PM, Ana, paid". For no a cream card with a 3 pixel border and the reason, such as "Already checked in at 6:52 PM by Ben".
- **Field:** a label that stays, never only a placeholder. A wrong entry gets the 3 pixel border and a sentence under it.
- States for each: normal, hover, focus, pressed, off, loading, error, done. An "off" button says nearby why it is off.
- **Email:** the letter, in plain colours without textures, because a mail program loads nothing from outside: the venue's name in foil on felt, cream paper in the gilt frame, the title centred, one green button as wide as the paper. A confirmed booking brings its pass: time and court over a dashed cut, then the QR code and the booking code, on `cream-lit`. It looks the same in light and dark. Palatino stands in for Newsreader, because its figures stand on the line too.
- Printed pages have no felt and no texture: dark green on white, with the same words.

## Motion

- A button goes down one pixel in 80 ms (`transform`). Nothing else moves: no sliding panels, no fades. Dialogs are simply there.
- The countdown changes once a second without animation.
- With `prefers-reduced-motion` the button does not move either.

## States

- Loading: the cards lie there blank, in their colour, never a spinner alone.
- Empty: "All payments are checked. New ones show up here by themselves."
- Error: what happened and the next step, such as "Someone was faster. Court 2 at 7 PM is taken, Court 5 is still free." with the button "Take Court 5".
- Waiting: the envelope with "We're checking your payment. The court stays yours, and your QR code comes by email."
- Success: the letter with "Court 2 is yours", then the QR code, then the booking code.
- Offline: "No connection. Last updated 5:12 PM." and buttons that change something are off.

## For the build

1. Copy `design-system/` as it is. Load the tokens, then the rules of `components/bundle.css` inside Tailwind's `@layer components`, so that a Tailwind class can still place a piece.
2. `bundle.css` carries its five textures inside itself, 273 KB of text. Leave out that last block and serve the files in `assets/Textures/` instead, after the main content is on the screen. The flat colours are already right without them, so nothing jumps.
3. First visit: textures 200 KB, fonts 99 KB, photo up to 100 KB. That leaves about 200 KB for the app itself within the limit of 600 KB.
4. The design scan runs with one waiver, `design-scan.cjs --ignore gradient-text`: Baize stamps one name in foil. That is allowed only on the venue's name, once a page, 24 pixels or larger. Everything else must pass, and the drawings already do.
5. The paper inside a letter is a `<form>`, a `<main>` or a `<figure>`, a bordered group inside a card is a `<fieldset>`, and a screenshot is a `<figure>`. They are the content of the card, not a second card.
6. Each page has exactly one `h1`: its `title`, or without one the heading of its main piece, such as "We're checking your payment" or "4 to check".
7. No icon package. The arrow of a select and the tick of a box are part of `bundle.css`.

## Navigation

| Route | Archetype | Object | Roles | Placement | Primary action | SC | Cross-links |
|---|---|---|---|---|---|---|---|
| `/` | hero with slot picker | Court hours | everyone | global | Book Court 2 | SC-1, SC-2, SC-15 | /book, /booking, /about |
| `/book` | form | Booking | everyone | contextual | Hold my court for 15 minutes | SC-1, SC-13 | /, /about |
| `/booking` | record | Booking | player with the link | contextual | Send proof | SC-1, SC-2, SC-15 | /, /about |
| `/about` | detail | Venue, rules, privacy, complaints | everyone | footer | Call the venue | SC-7, SC-11 | / |
| `/staff/sign-in` | auth | Session | staff | none | Sign in | SC-10, SC-11 | /staff/password |
| `/staff/password` | auth | Password | staff | email link | Save password | SC-10 | /staff/sign-in |
| `/staff/first` | auth | First owner of the installation | whoever has the setup code | `/`, while nobody can sign in | Go on | SC-16 | /staff/password |
| `/staff` | dashboard | Payment to check | clerk, owner | global | Money arrived, approve | SC-3, SC-4, SC-9, SC-15 | /staff/bookings/:code |
| `/staff/check-in` | scanner | Booking | clerk, owner | global | Check in | SC-5, SC-13 | /staff/bookings/:code |
| `/staff/bookings` | list | Booking | clerk, owner | global | Find a booking | SC-3, SC-5 | /staff/bookings/:code |
| `/staff/bookings/:code` | record | Booking | clerk, owner | contextual | Move this booking | SC-3, SC-6, SC-13, SC-15 | /staff/to-settle |
| `/staff/to-settle` | list | To settle | clerk, owner | global | Record a refund | SC-2, SC-6, SC-15 | /staff/bookings/:code |
| `/staff/money` | report | Totals and missing invoice numbers | clerk, owner | global | Type a paper number | SC-8, SC-9 | /staff/bookings/:code |
| `/staff/settings` | settings | Venue, courts, prices, accounts, staff | owner | global | Save changes | SC-7, SC-10 | /staff/bir, /staff/log |
| `/staff/setup` | wizard | First-day setup | owner | first sign-in | Continue | SC-7 | /staff/settings |
| `/staff/venues` | list and form | Venues of others | owner of the first venue | first sign-in, settings | Add this venue | SC-16 | /staff/setup, /staff/settings |
| `/staff/bir` | settings | BIR papers and numbers | owner | settings | Print a sample | SC-14 | /staff/settings |
| `/staff/log` | list | Activity log | owner | settings | Filter | SC-6, SC-11, SC-14 | /staff/bookings/:code |
| `/staff/privacy` | tool | One person's data, full download | owner | settings | Delete personal data | SC-12 | /staff/settings |

While the first venue takes no bookings itself, `/` there leads its owner to `/staff/venues`, and the bar has Venues in place of the pages of the desk. At the address of a venue that is being set up, `/` leads its owner on with the setup.

Walk-ins and blocks open as a panel on the desk, so the queue stays in view. Its price, its way of paying and its main button stay at the lower edge of the screen, because Enter books them. A payment that has just opened cannot be approved for one second, so a double press never reaches the next one.

## Voice & terms

Short, calm, in the words of the glossary. Say what happened and what to do next. No exclamation marks, no emoji, no blame, no jokes about money. Dates look like "Sat 6 Mar, 7 to 8 PM". Amounts always have the peso sign and two decimals where money is paid or recorded; hour pieces and totals of whole pesos may drop them.

## Do's and don'ts

- Do put the next free hour and a free court in place before the player does anything.
- Do show how old a list is.
- Do name the person and the time in the queue: "Already approved by Ben, 5:12 PM".
- Do keep anything to press or to read straight. Only the photo and the visiting card may lie askew.
- Don't use gold for a second button, for words or for a panel.
- Don't lay texture over a photo, a screenshot, a QR code or the inside of a field.
- Don't scale, turn, tint or animate a texture.
- Don't open a dialog where a panel or an undo does the job.
