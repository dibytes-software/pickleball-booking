// The page of every paper. All words of a booking arrive as values in one JSON text and are only ever
// printed, never read as markup.
#let p = json(bytes(sys.inputs.paper))

#let ink = rgb("#1f3633")
#let hair = 0.5pt + ink.lighten(60%)
#let engraved = text.with(font: ("Newsreader", "Montserrat"), weight: 500, number-width: "tabular")
#let small = text.with(size: 8pt)
#let caption = text.with(size: 8pt, weight: 600, tracking: 0.04em)
// Tables end flush with the text around them.
#let flush(last, y) = (x, _) => (
  left: if x == 0 { 0pt } else { 8pt },
  right: if x == last { 0pt } else { 8pt },
  y: y,
)

#set document(title: p.title, author: p.seller.registered_name)
#set text(font: ("Montserrat", "Newsreader"), size: 9.5pt, fill: ink, lang: "en", hyphenate: false)
#set page(
  paper: "a4",
  margin: (x: 20mm, top: 20mm, bottom: 30mm),
  foreground: if p.sample {
    rotate(-40deg, engraved(size: 130pt, fill: ink.transparentize(86%))[SAMPLE])
  },
  footer: if p.approvals != none {
    line(length: 100%, stroke: hair)
    for row in p.approvals { par(small(row)) }
  },
)
#set par(leading: 0.6em, spacing: 0.75em)
#show heading: it => engraved(size: 26pt, it.body)
// A word that is longer than a line may break, so that it never leaves the page.
#show regex("\S{32}"): it => it + sym.zws

#grid(
  columns: (1fr, auto),
  column-gutter: 12mm,
  {
    par(engraved(size: 19pt, p.seller.trade_name))
    v(1mm)
    par(p.seller.registered_name)
    par[VAT Reg TIN #p.seller.tin]
    par(p.seller.address)
  },
  align(right, {
    heading(outlined: false, p.kind)
    if p.number != none { par(engraved(size: 14pt)[No. #p.number]) }
    par(p.date)
    if p.reprint { box(stroke: 1.5pt + ink, inset: (x: 8pt, y: 5pt), caption[REPRINT]) }
  }),
)
#v(3mm)
#line(length: 100%, stroke: 1pt + ink)

#if p.warning != none {
  v(1mm)
  block(width: 100%, stroke: 1.5pt + ink, inset: 9pt, align(center, text(weight: 600, p.warning)))
}

#let part(title, ..rows) = block(above: 7mm, {
  par(caption(title))
  for row in rows.pos() { par(row) }
})

#for note in p.notes { part(note.title, ..note.rows) }

#v(5mm)
#table(
  columns: (1fr, auto, auto, auto),
  align: (left, right, right, right),
  stroke: none,
  inset: flush(3, 7pt),
  table.header(..("Court, date and hours", "Hours", "Price per hour", "Amount").map(caption)),
  table.hline(stroke: 1pt + ink),
  ..for line in p.lines {
    (
      line.text,
      engraved(size: 11pt, line.hours),
      engraved(size: 11pt, line.price),
      engraved(size: 11pt, line.amount),
      table.hline(stroke: hair),
    )
  },
)
#small[Prices per hour include VAT.]

#v(2mm)
#align(right, block(width: 88mm, breakable: false, table(
  columns: (1fr, auto),
  align: (left, right),
  stroke: none,
  inset: flush(1, 5pt),
  ..p.amounts.map(((name, amount)) => (name, engraved(size: 11pt, amount))).flatten(),
  table.hline(stroke: 1pt + ink),
  engraved(size: 15pt)[Total],
  engraved(size: 17pt, p.total),
)))

#for note in p.details { part(note.title, ..note.rows) }
