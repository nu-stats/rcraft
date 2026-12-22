# stata_asdoc/

The files StatCraft's built-in `asdoc` writes, which RCraft must write byte for
byte (P2C.17, `plan/asdocx-parity.md`). They are our own program's output on
made-up data, so they are kept whole. `stata_asdoc.rs` checks them.

| Do-file | Expected files | What it covers |
|---|---|---|
| `text.do` | `text/` | text paragraphs in every format, asdoc's and asdocx's defaults, `fs()`, `font()`, `btp`, `save()`, `replace` and adding, the options that last under asdocx, a `text(` left open |
| `tables.do` | `tables/` (`a.*`, one per format) | the table writers: layouts, placement, rules, emphasis, notes, headings, a page break, landscape A3. The test builds this document in R cell by cell (its page setup and rules are options of later phases) |
| `data.do` | `data/` (ten files, every format) | P2C.17b, tables of data: `summarize` (detail, `stat()`, `by()`, `if`, `label`, `tzok`, `dec()`, `title()`), `bysort g: asdoc sum`, `tabstat` (both layouts, `by()` with one and with two statistics), `correlate` and `pwcorr` (`star()`, `sig`, `nonum`, `label`), `tabulate` one- and two-way and `tab1` (`nocf`), `ttest` (one sample, `by()`, `rowappend`), `list` (`in`, `if`, value labels), `wmat` (`rnames()`, `cnames()`, `dec()`), asdoc's `table` (one- and two-way, `c()`, `row`, `col`), `row()`, `hide`, `cmd`, `fs()`, and `dec()` and `tzok` lasting under `asdocx` |

`data.do`'s numbers were picked so that no number shown is near a rounding tie:
each is at least 0.003 of its last digit away from one, more than a float's
rounding can move it, so R and StatCraft write the same digits.

Made with StatCraft at `statcraft@17188c5` (2026-12-19; `data/` on
2026-12-21, StatCraft's asdoc unchanged since). To make them again
after StatCraft changes its output, build `statcraft-cli` and, in an empty
folder holding a copy of the do-file, run it once per format:

```
statcraft run text.do
```

`data.do` writes all its files in one run. `tables.do` writes `a.html`; for
the other formats run copies of it with
`a.html` replaced by `a.docx`, `a.rtf`, `a.xlsx`, `a.tex` and `a.md`. Copy the
files it writes (not the `.do` or `.log`) here, and change RCraft until
`stata_asdoc.rs` passes again.
