// A list on A4, lying on its side. All words arrive as values in one JSON text and are only ever printed, never read
// as markup.
#let p = json(bytes(sys.inputs.paper))

#let ink = rgb("#1f3633")
#let caption = text.with(font: ("Montserrat", "Newsreader"), weight: 600)
// A long word may go on in the next line, after a dash if it has one, so that it never runs into the next column.
// A number or a code stands alone in its cell, and some of those cells are narrow.
#let loose(cell) = {
  let part = if cell.contains(" ") { regex("[^-\u{200b}]{10}") } else { regex("[^-\u{200b}]{5}") }
  let split(word) = word.text.replace("-", "-\u{200b}").replace(part, some => some.text + "\u{200b}")
  cell.replace(regex("\S{11,}"), split)
}
// Amounts stand on the right and stay whole.
#let is-amount(x) = p.totals.at(x) != ""

#set document(title: p.title, author: p.seller.registered_name)
#set text(font: ("Newsreader", "Montserrat"), weight: 500, size: 7.5pt, fill: ink, lang: "en", hyphenate: false)
#set par(leading: 0.4em, spacing: 0.5em)
#set page(
  paper: "a4",
  flipped: true,
  margin: (x: 8mm, top: 25mm, bottom: 8mm),
  header-ascent: 3mm,
  header: {
    set text(size: 9.5pt)
    grid(
      columns: (1fr, auto),
      {
        par[#caption(p.seller.trade_name), #p.seller.registered_name]
        par[VAT Reg TIN #p.seller.tin]
        par(caption(p.title))
      },
      context [Page #counter(page).get().first() of #counter(page).final().first()],
    )
  },
)

#table(
  columns: p.columns.map(((_, width)) => width * 1fr),
  align: (x, _) => if is-amount(x) { right } else { left },
  inset: (x: 0.8mm, y: 1mm),
  stroke: (_, y) => (bottom: if y == 0 { 1pt + ink } else { 0.5pt + ink.lighten(60%) }),
  table.header(..p.columns.map(((name, _)) => [#name])),
  ..p.rows.map(row => row.enumerate().map(((x, cell)) => if is-amount(x) { cell } else { loose(cell) })).flatten(),
  table.hline(stroke: 1pt + ink),
  [Total], ..p.totals.slice(1),
)
