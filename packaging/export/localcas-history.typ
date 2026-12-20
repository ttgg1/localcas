// localcas calculation history — bundled Typst template.
//
// Inspired by grape-suite (https://github.com/piepert/grape-suite, MIT License).
// This template is self-contained and works offline with a stock Typst
// installation: it imports no external packages and downloads nothing.
//
// Custom templates replace this file and MUST include the marker line
// `LOCALCAS_HISTORY_BODY` (with a leading `//`); localcas inserts the generated
// calculations there.

#let localcas-primary = rgb("#5B3A8E")
#let localcas-accent = rgb("#9B72CF")
#let localcas-tint = rgb("#F4EEFA")

#set page(
  paper: "a4",
  margin: (x: 22mm, top: 25mm, bottom: 23mm),
  header: context {
    set text(size: 9pt, fill: localcas-primary)
    grid(
      columns: (1fr, auto),
      [localcas],
      [Calculation history],
    )
    v(3pt)
    line(length: 100%, stroke: (paint: localcas-accent, thickness: 0.7pt))
  },
  footer: context {
    line(length: 100%, stroke: (paint: localcas-accent, thickness: 0.7pt))
    v(3pt)
    set text(size: 8pt, fill: localcas-primary)
    grid(
      columns: (1fr, auto),
      [localcas — Calculation history],
      counter(page).display(),
    )
  },
)

#set text(
  font: ("Atkinson Hyperlegible", "Libertinus Serif", "DejaVu Serif"),
  size: 11pt,
  lang: "en",
)
#show math.equation: set text(
  font: ("STIX Two Math", "New Computer Modern Math", "Libertinus Math"),
)
#set par(leading: 0.7em)
#set math.equation(numbering: none)

#align(center)[
  #text(size: 20pt, weight: "bold", fill: localcas-primary)[localcas — Calculation history]
]
#v(4pt)
#line(length: 100%, stroke: (paint: localcas-primary, thickness: 1.1pt))
#v(10pt)

// LOCALCAS_HISTORY_BODY
