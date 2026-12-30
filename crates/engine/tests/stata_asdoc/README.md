# stata_asdoc/

The files StatCraft's built-in `asdoc` writes, which RCraft must write byte for
byte (P2C.17, `plan/asdocx-parity.md`). They are our own program's output on
made-up data, so they are kept whole. `stata_asdoc.rs` checks them.

| Do-file | Expected files | What it covers |
|---|---|---|
| `text.do` | `text/` | text paragraphs in every format, asdoc's and asdocx's defaults, `fs()`, `font()`, `btp`, `save()`, `replace` and adding, the options that last under asdocx, a `text(` left open |
| `tables.do` | `tables/` (`a.*`, one per format) | the table writers: layouts, placement, rules, emphasis, notes, headings, a page break, landscape A3. The test builds this document in R cell by cell (its headings, superscript and rules are options of later phases, P2C.17f and g) |
| `reg.do` | `reg/` (seven files, every format) | P2C.17c, regression tables after `regress`, `logit`, `logistic`, `probit`, `poisson` and `nbreg`: detailed (`vce(robust)`, `noci`, `nostars`, `setstars()`, `dec()`, `tzok`, `label`, `title()`, `notes()`, `hide`, `cmd`), `nest` (`cnames()`, `add()`, `keep()`, `drop()`, `stat()`, `reset`, `rep(se|t|p|ci)` with `level()`, `notes()`, `title()`, a detailed table between two models of one nested table, the robust note, `bysort`), `wide` (`t()` and `se()` below and beside, `stars`, `bracket`, `notse`, `nor2`, `stat()`, `cnames()`, `add()`, `newtable`, `end`, `label`, `bysort`), and `asdocx` (Intercept, `dec()` lasting, `font()` given to the nested table, `fs()`) |
| `page.do` | `page/` (eleven files, every format) | P2C.17d, page setup: `landscape`/`portrait`, `paper()` (Letter, Legal, A3, A4, B4JIS, any case), `dfont()` against `font()` under asdoc and asdocx, `table_layout()` (fixed, auto, autofit), `table_align()` (left, center, right), `title_bold()`, `title_italic()` (bare and 0/1, over `\b`/`\i`), `fs_title()`, `\cr` in titles and text, a title holding `()`, `[]` and `{}`, `pagebreak` bare, `before` and `after` on tables, text and nothing at all, on a nested, wide, `rowappend` and `row()` table added to, under `bysort`, never two side by side; asdocx's page options lasting into later lines and files |
| `num.do` | `num/` (six files, every format) | P2C.17e, numbers: `c#_dec()`, `c#_tzok` and `c#_disfmt()` on a column (alone, together, and against `format()`), `format(%fmt)` in fixed, general and exponential formats with commas, zero padding, left alignment and the European comma, on `summarize`, `tabstat`, `tabulate`, `wmat`, `correlate` and `pwcorr`, `ttest`, `row()` and regression tables; `dect()` on detailed, nested and wide tables, `ttest` and `pwcorr`; rules joining a nested or wide table with later models; counts staying whole; under `asdocx` the rules lasting into later lines (a text line included); the test also checks two of the numbered tables asdocx shows, from StatCraft's log |
| `text2.do` | `text2/` (nine files, every format) | P2C.17f, text: the document's `title` and headings `h1`–`h9` (and `heading1`–`heading9`) with and without `fs()`, bold and italic inside a heading, escapes in a heading, `linebreak` after text, alone and on a table line, `\super`, `\sub`, `\super0`, `\sub0` and `\nosupersub` in text, in `title()` and in cells (`row()`, a variable label), a backslash left alone in a plain cell, a `text(` left open in a `local`, an open quote; under asdocx the heading sizes against a lasting `fs()` and `font()` |
| `keep.do` | `keep/` (nine files, every format) | P2C.17g, rules and what lasts: `hlines()` (by spaces and commas), `hlines_style()` (case ignored), `hrend_style()` and `hrend_width()` on `summarize`, `tabulate`, nested and wide regressions, `ttest` with `rowappend` and `row()`, in every format; under `asdocx` the rules lasting into later lines, `resetfmt`, `setdefaults` with page, text, number and rule options (typed and lasting options over saved ones, `asdoc` lines untouched, a later `setdefaults` replacing one value), bare `setdefaults`, `setdefaults, clear`, `collect on` and `off`. The test keeps the saved defaults in its own folder (`options(rcraft.asdocx_defaults)`), and also runs `tables.do` as a do-file in all six formats against `tables/` |
| `data.do` | `data/` (ten files, every format) | P2C.17b, tables of data: `summarize` (detail, `stat()`, `by()`, `if`, `label`, `tzok`, `dec()`, `title()`), `bysort g: asdoc sum`, `tabstat` (both layouts, `by()` with one and with two statistics), `correlate` and `pwcorr` (`star()`, `sig`, `nonum`, `label`), `tabulate` one- and two-way and `tab1` (`nocf`), `ttest` (one sample, `by()`, `rowappend`), `list` (`in`, `if`, value labels), `wmat` (`rnames()`, `cnames()`, `dec()`), asdoc's `table` (one- and two-way, `c()`, `row`, `col`), `row()`, `hide`, `cmd`, `fs()`, and `dec()` and `tzok` lasting under `asdocx` |

`data.do`'s, `reg.do`'s and `num.do`'s numbers were picked so that no number shown is near a
rounding tie: each is at least 0.003 of its last digit away from one, more than
a float's rounding can move it, so R and StatCraft write the same digits; no
p-value in `reg.do` is within 0.0001 of a star's level.

Made with StatCraft at `statcraft@17188c5` (2026-12-19; `data/` and `reg/` on
2026-12-21, `page/` on 2026-12-26, `num/`, `text2/` and `keep/` on 2026-12-29, StatCraft's asdoc unchanged since but for pictures, P5.6g). To make them again
after StatCraft changes its output, build `statcraft-cli` and, in an empty
folder holding a copy of the do-file, run it once per format:

```
statcraft run text.do
```

`data.do`, `reg.do`, `page.do`, `num.do`, `text2.do` and `keep.do` write all their files in one run. Run
`keep.do` with `HOME` and `USERPROFILE` set to an empty scratch folder, so its
`asdocx setdefaults` lines write StatCraft's settings file there. `tables.do` writes `a.html`; for
the other formats run copies of it with
`a.html` replaced by `a.docx`, `a.rtf`, `a.xlsx`, `a.tex` and `a.md`. Copy the
files it writes (not the `.do` or `.log`) here, and change RCraft until
`stata_asdoc.rs` passes again.

## In the browser (P2C.17w2)

The same files are checked in webR, the browser edition's R. Run the tests with
`RCRAFT_WEBR_ASDOC=<folder>` and each writes `<name>.R` there (`text`, `text2`, `data`,
`reg`, `page`, `num`, `keep`, `tables`): the R Stata mode sent for it (the helpers, every line and the
translator's questions, which the browser sends too), then a check that prints
`same <file>`, `differs <file>: ...` or `not written <file>` for each file here.
Copy this folder's eight subfolders to `/home/web_user/expected/` in webR, run
each script in a fresh webR with `source()`, and read the lines. `data`, `reg`,
`page`, `num`, `text2` and `keep` need `dplyr` and `haven`, `reg` also `MASS`, `sandwich` and `nnet`, from
webR's package site (the browser offers them on a yes). The same scripts run in
desktop R with `RCRAFT_ASDOC_ROOT=<folder holding expected/>`. It is a manual
check, as the data formats' one is: CI has no browser. Last run: see
`plan/status.d/P2C.17w2.md`.
