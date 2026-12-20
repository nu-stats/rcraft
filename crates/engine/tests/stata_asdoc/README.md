# stata_asdoc/

The files StatCraft's built-in `asdoc` writes, which RCraft must write byte for
byte (P2C.17, `plan/asdocx-parity.md`). They are our own program's output on
made-up data, so they are kept whole. `stata_asdoc.rs` checks them.

| Do-file | Expected files | What it covers |
|---|---|---|
| `text.do` | `text/` | text paragraphs in every format, asdoc's and asdocx's defaults, `fs()`, `font()`, `btp`, `save()`, `replace` and adding, the options that last under asdocx, a `text(` left open |
| `tables.do` | `tables/` (`a.*`, one per format) | the table writers: layouts, placement, rules, emphasis, notes, headings, a page break, landscape A3. Until P2C.17b the test builds this document in R cell by cell |

Made with StatCraft at `statcraft@17188c5` (2026-12-19). To make them again
after StatCraft changes its output, build `statcraft-cli` and, in an empty
folder holding a copy of the do-file, run it once per format:

```
statcraft run text.do
```

`tables.do` writes `a.html`; for the other formats run copies of it with
`a.html` replaced by `a.docx`, `a.rtf`, `a.xlsx`, `a.tex` and `a.md`. Copy the
files it writes (not the `.do` or `.log`) here, and change RCraft until
`stata_asdoc.rs` passes again.
