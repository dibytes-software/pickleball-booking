---
name: Pickleball booking — Floodlights
description: The venue at dusk, one bright choice. Deep green, light lime, a real photo and very few words.
mode: operate
status-cue: icon
colors:
  background: '#e4e9df'
  surface: '#fdfefb'
  surface-container: '#f0f3ec'
  on-surface: '#13241f'
  on-surface-variant: '#4f5f57'
  primary: '#13241f'
  on-primary: '#fbfdf7'
  accent: '#d3e36a'
  on-accent: '#13241f'
  accent-container: '#f3f8d6'
  on-accent-container: '#13241f'
  paid: '#24523f'
  on-paid: '#f7fbf2'
  error: '#a3223f'
  on-error: '#fff9fa'
  error-container: '#fbe4e7'
  on-error-container: '#5e1024'
  success: '#1f6a49'
  success-container: '#dcefe2'
  on-success-container: '#0f3d29'
  warning: '#855200'
  warning-container: '#fbebc6'
  on-warning-container: '#4a2f00'
  selection: '#f3f8d6'
  outline: '#6f7f77'
typography:
  countdown: { fontFamily: "Familjen Grotesk", fontSize: 78px, fontWeight: 700, lineHeight: 1, letterSpacing: -0.03em }
  display: { fontFamily: "Familjen Grotesk", fontSize: 42px, fontWeight: 700, lineHeight: 1.05, letterSpacing: -0.02em }
  headline: { fontFamily: "Familjen Grotesk", fontSize: 28px, fontWeight: 700, lineHeight: 1.1, letterSpacing: -0.02em }
  title: { fontFamily: "Familjen Grotesk", fontSize: 20px, fontWeight: 700, lineHeight: 1.25 }
  body: { fontFamily: "Familjen Grotesk", fontSize: 17px, fontWeight: 400, lineHeight: 1.4 }
  label: { fontFamily: "Familjen Grotesk", fontSize: 14px, fontWeight: 600, lineHeight: 1.25 }
  data: { fontFamily: "Familjen Grotesk", fontSize: 17px, fontWeight: 600, lineHeight: 1.4, fontVariation: tabular-nums }
spacing: { base: 4px, xs: 4px, sm: 8px, md: 12px, lg: 20px, xl: 28px, gutter: 22px }
rounded: { sm: 12px, md: 16px, lg: 18px, sheet: 28px }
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
  button-primary: { backgroundColor: "{colors.primary}", textColor: "{colors.on-primary}", rounded: "{rounded.lg}", height: "56px" }
  button-quiet: { backgroundColor: "{colors.surface-container}", textColor: "{colors.on-surface}", rounded: "{rounded.md}", height: "46px" }
  hour: { backgroundColor: "{colors.surface-container}", textColor: "{colors.on-surface}", rounded: "{rounded.md}", height: "66px" }
  hour-chosen: { backgroundColor: "{colors.accent}", textColor: "{colors.on-accent}", rounded: "{rounded.md}", height: "66px" }
  field: { backgroundColor: "{colors.surface-container}", textColor: "{colors.on-surface}", rounded: "{rounded.sm}", height: "50px" }
---
# Design system: Floodlights

The owner chose this from five drawings and had nothing to change (A-31, revision 10). The first, plainer round was rejected with "revise UI and UX, make it modern". The chosen drawings are `wireframes/slot-picker-3-flood.png` and `wireframes/payment-queue-a-desk.png`. Take their structure and wording, never their code.

## Overview

**North star: the court is lit, everything else is quiet.** A player opens the page at dusk, sees the real venue, and one lime square says which hour is chosen. The counter uses the same colours without the photo, because Ben looks at it for hours.

- Player pages: one column, one decision a screen, one large button at the bottom.
- Desk: one page with the queue on the left, the open payment on the right, tonight's courts below.
- What it must not look like: a grey form, scheduling software, a calendar table.

| Pattern | Learned from | Seen in the choice of |
|---|---|---|
| Photo on top, times under it | Playtomic, court list | Floodlights |
| One item open next to its list | Expensify, inbox | One desk |
| One amount, a comment, then two buttons | BILL, approve request | One desk |

## Colors

- **The Lime Rule.** Lime marks the one thing that is chosen now: the hour, the court, the running clock. It is never a text colour on a light ground and never decoration.
- Buttons are deep green with light text. The desk drawing used teal; one set of colours for both pages was confirmed (A-31), so deep green (`paid`) replaces it.
- Status is always a word with an icon or a shape. Paid is a filled bar, To check is a lime bar, Held has a dashed edge, Closed is hatched.
- Light only. No dark theme in release one.

## Typography

One family, Familjen Grotesk, weights 400 to 700, served from our own address. It has the peso sign and figures of equal width. Amounts, times and codes use equal-width figures so columns line up. Lines of text stay under 75 characters.

## Layout

- Breakpoints 360, 768, 1024, 1440. Player pages stay one column and at most 480 pixels wide on large screens, with the photo beside them.
- Desk: at 1280 pixels everything is visible without scrolling. At 768 the open payment covers the list and has a way back.
- Rows on the desk are 48 pixels high or more. Touch targets are at least 44.

## Elevation & depth

Flat. The white sheet overlaps the photo by 28 pixels; that is the only layer. Dialogs get one soft shadow in the green of the ink.

## Shapes

Large corners on the sheet (28), medium on buttons and hours (16 to 18), small on fields (12). Nothing is a full pill.

## Imagery

- One real photo of the venue at the top of the player pages, darkened toward the top so that light text stays readable. Until the owner sends one, a public-domain photo of courts stands in, with its credit.
- The photo is cropped for phones so that the courts stay visible, and loads as WebP or AVIF of at most 100 KB.
- No photo on the desk, in lists or on the sign-in page. No generated pictures of people or of courts that are not the venue.

## Components

- **Hour**: time in bold, "2 free" under it. Full hours have an outline and the word "Full" and cannot be pressed.
- **Copy button**: says "Copied" for 2 seconds, also to screen readers.
- **Primary button**: names the result, such as "Book Court 2", "Hold my court for 15 minutes", "Send proof", "Money arrived, approve".
- **Reject**: an outlined button in the error colour, never next to "Approve" without a gap of 10 pixels or more.
- **Warning in the queue**: sits above the buttons with the field "To approve anyway, write why".
- shadcn parts are used and styled with these tokens. States for each: normal, hover, focus, pressed, off, loading, error, done.

## Motion

- Feedback on press 120 ms, a chosen hour 160 ms, the sheet 220 ms, ease-out, no bounce.
- The countdown changes once a second without animation.
- With `prefers-reduced-motion` nothing moves; states change at once.

## States

- Loading: the shape of the page in the quiet ground, never a spinner alone.
- Empty: "All payments are checked. New ones show up here by themselves."
- Error: what happened and the next step, such as "Someone was faster. Court 2 at 7 PM is taken, Court 5 is still free." with the button "Take Court 5".
- Success: "Court 2 is yours", then the QR code, then the booking code.
- Offline: "No connection. Last updated 5:12 PM." and buttons that change something are off.

## Navigation

| Route | Archetype | Object | Roles | Placement | Primary action | SC | Cross-links |
|---|---|---|---|---|---|---|---|
| `/` | hero with slot picker | Court hours | everyone | global | Book Court 2 | SC-1, SC-2, SC-15 | /book, /booking, /about |
| `/book` | form | Booking | everyone | contextual | Hold my court for 15 minutes | SC-1, SC-13 | /, /about |
| `/booking` | record | Booking | player with the link | contextual | Send proof | SC-1, SC-2, SC-15 | /, /about |
| `/about` | detail | Venue, rules, privacy, complaints | everyone | footer | Call the venue | SC-7, SC-11 | / |
| `/staff/sign-in` | auth | Session | staff | none | Sign in | SC-10, SC-11 | /staff/password |
| `/staff/password` | auth | Password | staff | email link | Save password | SC-10 | /staff/sign-in |
| `/staff` | dashboard | Payment to check | clerk, owner | global | Money arrived, approve | SC-3, SC-4, SC-9, SC-15 | /staff/bookings/:code |
| `/staff/check-in` | scanner | Booking | clerk, owner | global | Check in | SC-5, SC-13 | /staff/bookings/:code |
| `/staff/bookings` | list | Booking | clerk, owner | global | Find a booking | SC-3, SC-5 | /staff/bookings/:code |
| `/staff/bookings/:code` | record | Booking | clerk, owner | contextual | Move this booking | SC-3, SC-6, SC-13, SC-15 | /staff/to-settle |
| `/staff/to-settle` | list | To settle | clerk, owner | global | Record a refund | SC-2, SC-6, SC-15 | /staff/bookings/:code |
| `/staff/money` | report | Totals and missing invoice numbers | clerk, owner | global | Type a paper number | SC-8, SC-9 | /staff/bookings/:code |
| `/staff/settings` | settings | Venue, courts, prices, accounts, staff | owner | global | Save changes | SC-7, SC-10 | /staff/bir, /staff/log |
| `/staff/setup` | wizard | First-day setup | owner | first sign-in | Continue | SC-7 | /staff/settings |
| `/staff/bir` | settings | BIR papers and numbers | owner | settings | Print a sample | SC-14 | /staff/settings |
| `/staff/log` | list | Activity log | owner | settings | Filter | SC-6, SC-11, SC-14 | /staff/bookings/:code |
| `/staff/privacy` | tool | One person's data, full download | owner | settings | Delete personal data | SC-12 | /staff/settings |

Walk-ins and blocks open as a panel on the desk, so the queue stays in view.

## Voice & terms

Short, calm, in the words of the glossary. Say what happened and what to do next. No exclamation marks, no blame, no jokes about money. Dates look like "Sat 6 Mar, 7 to 8 PM". Amounts always have the peso sign and two decimals where money is paid or recorded; hour buttons and totals of whole pesos may drop them.

## Do's and don'ts

- Do put the next free hour and a free court in place before the player does anything.
- Do show how old a list is.
- Do name the person and the time in the queue: "Already approved by Ben, 5:12 PM".
- Don't put a photo behind text without the dark layer.
- Don't use lime for text, lines of decoration or more than one chosen thing in a group.
- Don't open a dialog where a panel or an undo does the job.
