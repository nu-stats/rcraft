# asdoc and asdocx in RCraft (P2C.17)

Goal: RCraft's Stata mode runs `asdoc` and `asdocx` the way StatCraft does,
on the desktop and in the browser. A do-file line such as
`asdocx reg y x1 x2, nest save(results.docx)` gives the same table, in the
same file, in all three places (StatCraft, RCraft desktop, RCraft in the
browser). The owner asked for "the exact same feature in rcraft...on the
desktop and website" (2026-12-19).

Written 2026-12-19 from StatCraft's design, at statcraft@`origin/main`
after PR #147 (P5.6a–f merged): its `plan/asdocx-parity.md` (the feature
list, rows F1–F12, P1–P11, N1–N10, X1–X5, G1–G3, C1–C26, R1–R20, T1–T4,
FM1–FM5, S1–S3, E1–E3) and `plan/stata/asdoc.md` (the behavior notes).
This file does not repeat that list. It says how RCraft builds each part,
in which order, and what differs.

**The files must be indistinguishable** (owner, 2026-12-19: "they have to
be indistinguishable"). The same do-file on the same data writes the same
file, byte for byte, in StatCraft, RCraft desktop and RCraft in the
browser. That is possible because StatCraft's files carry nothing that
changes from run to run: its Word and Excel files are zip archives of
stored (uncompressed) parts, every part dated 1 January 2026, with no
author, program name or time inside. RCraft writes exactly those bytes.
The only differences allowed are listed by name in section 2.6.

## 1. Rules that apply

- **Clean room.** asdocx is commercial. Only its public web pages are
  used, as in StatCraft: never its `.ado`, `.mata`, `.sthlp` files or the
  `asdocx_addins` package's code. asdocx was never run, so `asdocx` stays
  `partial` in the coverage list.
- **From StatCraft.** StatCraft is our own project, so its code may be
  reused (AGENTS.md section 1). StatCraft's repository is private and this
  one is public, so its behavior notes come over in our own words, marked
  "ported from statcraft@<sha>", never as copied text, logs or Stata output.
- **Numbers come from R.** Each table is built from what the translated
  command leaves in R: `stata_r` and `stata_e` (with `b` and `V` as
  matrices, `data_r/returned.rs`) and the data. A command that Stata mode
  cannot translate makes the `asdoc` line refused with a reason, never
  guessed.
- **The file comes from R, too.** As with `putdocx`, `esttab` and
  `outreg2`, the R code that the translation shows writes the file. A user
  who copies the R code and runs it in plain R gets the same file.
- Never crash (AGENTS.md section 2): every option and every value from R is
  checked, and errors come back as Stata's return codes.

## 2. How it is built

### 2.1 The parts

| Part | Where | What it does |
|---|---|---|
| Reading the line | `crates/statatr/src/data_r/asdoc/` (new folder, Rust) | Splits `asdoc cmd ..., opts` into asdoc's options and the command's options (StatCraft's rule: any option asdoc does not know goes to the command); checks each option; translates the inner command as usual; then adds one call to the R helper. `bysort g:` before `asdoc` runs the pair per group |
| The document | R helper (`stata_ad`), shipped as text in the same folder, like `PUTDOC_HELPER` | One document per file name in the R session: blocks (paragraph, table, picture, page break) and the page setup. A table is a grid of cells; each cell holds pieces of text (bold, italic, superscript, subscript), alignment, spans and rules |
| The tables | R helper, one function per kind | `summarize`, `tabulate`, `correlate`, `ttest`, regressions, and so on. Each reads `stata_r`, `stata_e` or the data, and formats the numbers (`dec()`, `tzok`, `c#_dec()`, `format()`, stars) by StatCraft's rules |
| The writers | R helper | `.docx`, `.rtf`/`.doc`, `.xlsx`, `.html`, `.tex`, `.md`, each a line-by-line port of StatCraft's writer, so the bytes are the same (section 2.2). After each `asdoc` line the whole file is written again from the document |
| Screen | statatr | The command's own output (unless `hide`), then `Click to Open File:  name`. On the desktop the name is a link that opens the file; in the browser it downloads it |
| Help and Tab | `differences/asdoc.rs`, `complete/asdoc.rs` (+ `asdocx` aliases), `verified/asdoc.rs` | Each option is listed for Tab completion in Stata mode, as for every other command |

Layers stay as they are: all of this lives in `statatr` (L3) and its R
helper. Opening the file on the desktop and the browser download use the
paths the engine already has for `putdocx` and the Visualizations shelf.

### 2.2 Which code writes the files (owner's decision QR1)

Decided (owner, 2026-12-19: "Yes, own writers"): **RCraft's own writers
in the R helper**, the way `putdocx` already writes Word files. To make
the files indistinguishable, each writer is a port of StatCraft's
(`crates/report/src/write.rs` and `crates/dta/src/zip/`, our own code),
part by part and byte by byte:

- `.docx`: the same parts in the same order, the same XML text (styles,
  page setup, tables, runs), zipped as StatCraft does: stored entries, the
  fixed date, the same headers. The helper writes the zip itself, with its
  own CRC-32 in base R, so it needs no package (not `zip`, whose archives
  are compressed and dated).
- `.xlsx`: the same way, a port of StatCraft's own Excel writer. Not
  `openxlsx2`: its workbook parts differ from StatCraft's.
- `.rtf`/`.doc`, `.html`, `.tex`, `.md`: the same text, the same line
  endings and the same escapes as StatCraft's writers.
- Number formatting (`dec()`, `tzok`, `format(%fmt)`, `c#_disfmt()`) is a
  port of StatCraft's rules too, so a number's text is the same.

`putdocx` keeps its own Word parts for now (they follow Stata's file, not
asdoc's). `putdocx append` of an asdoc file (F10) is planned in P2C.17n.

Why not `officer` and `flextable` (which RCraft's Export table and Save
report use): their Word template has other style names and page sizes, so
the file would not match StatCraft's. `flextable` cannot be installed on
the macOS CI runner (its `gdtools` will not build there), so the tests
could not run on macOS. In the browser they mean about 35 packages fetched
on the first save. The chosen way needs no package at all.

### 2.3 In the browser

Stata mode, the translator and R (webR) already run in the browser, so
most of asdoc works there without new code. What the browser needs:

- The written file goes to the project's storage, and `Click to Open File`
  becomes a download of the latest version. Each `asdoc` line rewrites the
  stored file, so appends keep working through a do-file.
- No package to fetch: the writers are base R, so the browser writes the
  same bytes as the desktop.
- Pictures (asdoc with a graph command) use R's `png()` device, which the
  Visualizations shelf already uses in the browser.
- Saved defaults (S2) and the kept copy of each document (F4) live in the
  browser's storage, through the same R paths.

The browser plan (`plan/web-edition.md`, phase 5b) says asdoc is built
after the desktop version lands. This plan makes that concrete: P2C.17w
comes right after the first three phases, then each later phase is
checked in the browser before it is called done.

### 2.4 What StatCraft decided, kept here

StatCraft's owner decisions Q1–Q6 (2026-12-17) are the feature's design
and apply to RCraft unchanged:

- Q1: defaults by the name typed. `asdocx`: 12 pt, A4, bold titles,
  "Intercept". `asdoc`: 10 pt, Letter, plain titles, "Constant".
- Q2: formatting options last for the session under `asdocx` only.
- Q3: saved defaults with `asdocx setdefaults`, kept in RCraft's
  settings (not a do-file); `asdocx resetfmt` reloads them.
- Q4: `ttest1` built to StatCraft's tentative layout and documented as
  ours.
- Q5: the SSC-backed tables (tab3way, fre, mrtab, missings, tabcount)
  built as our own, needing no package.
- Q6: default file `myfile.docx`, all lowercase.

### 2.5 Tests

- Engine tests in `crates/engine/tests/asdoc.rs` run small do-files on
  data made in code, through the translator and the pinned R. They unzip
  the `.docx` and check its XML (page size, orientation, fonts, rules,
  superscripts, pictures) and the text of each cell (numbers to `dec()`,
  headings, stars, notes). The expected cell text is ported from
  StatCraft's asdoc tests, so both apps are held to the same tables.
- The numbers inside the tables come from commands Stata mode already
  matches to Stata (summarize, tabulate, correlate, ttest, regress ...), so
  they need no new corpus.
- **The same bytes, checked in CI.** For each test do-file, StatCraft
  writes the expected files (`.docx`, `.xlsx`, `.rtf`, `.html`, `.tex`,
  `.md`). They are our own program's output on made-up data, so they go
  into RCraft's tests (`crates/engine/tests/asdoc/`). RCraft's test runs
  the same do-file and compares the whole file, byte for byte; on a
  difference it names the part and the first differing line. The same
  files are checked in webR in P2C.17w and the browser checks after it.
- **When StatCraft changes its output**, the expected files are written
  again from StatCraft and RCraft follows in the same phase, so the two
  never drift. A local script does both runs and says which files changed.
- Test data are chosen so no number sits on a rounding tie at the
  decimals shown: R and StatCraft agree with Stata to far more digits than
  a table shows, but a value like 0.0005 at `dec(3)` could round either way.
- At the end of each phase a short local
  script also runs the phase's do-files in StatCraft and RCraft and compares the
  files they write. Its result goes in the phase's status
  note; the script and the files stay out of the repo.
- Word is checked by eye for what tests cannot see (StatCraft's list in its
  section 4).
- The free community `asdoc` (SSC) could be run in the licensed Stata 19
  to compare the features the two share. That needs the owner's yes to
  install it (QR3).

### 2.6 What may differ (the full list)

- **Pictures.** asdoc with a graph command (P2C.17i) puts the graph in
  the file. StatCraft draws its graphs itself; RCraft's are drawn by R. The
  picture's size and place in the file are the same, its pixels are not.
- **Numbers from a different program.** Where R's result and StatCraft's
  differ in a digit the table shows (a model that converges to a slightly
  different point), the cell shows R's number, as everywhere in Stata mode.
  The tests use data where this does not happen.
- **Commands RCraft cannot translate.** The `asdoc` line is refused with a
  reason, so no file is written for it.

Nothing else: not the parts, the order, the styles, the fonts, the page,
the dates in the zip or the line endings.

## 3. Phases

Same order as StatCraft. RCraft starts from nothing, so StatCraft's base
(what it had before P5.6) comes first, in three parts. One task id each.
StatCraft took about three days for P5.6a–f with its design in hand;
RCraft reuses that design, so the estimates below are shorter than
StatCraft's first pass.

| Task | What | StatCraft | Rows | Effort |
|---|---|---|---|---|
| P2C.17a | The document and its writers: `.docx`, `.rtf`/`.doc`, `.xlsx`, `.html`, `.tex`, `.md`; `save()` (with `.docx` when no extension), `replace`/append, `myfile.docx`, defaults by name, `title()`, `notes()`, `text()` with `\b` `\i` `\par`, `fs()`, `font()`, `Click to Open File`, `hide`, `cmd`. The stored-zip writer with its CRC-32 in base R; the first expected files from StatCraft and the byte-for-byte test | base + P5.6a | F1–F3, F11, F12, P1, P4, P8, X1, Q1, Q6 | M |
| P2C.17b | Tables of data: `sum` (detail, `stat()`, `by()`, `bys:`), `tabstat`, `cor`/`pwcorr` with stars, `tab` one- and two-way and `tab1`, `ttest` (with `rowappend`), `list`, `wmat`/`matrix()`, `table` one- and two-way, `row()`; `dec()`, `tzok`, `label`, `setstars()`, `nostars` | base | C1, C2, C3 (part), C4 (part), C10 (part), C12, C13, C26, N1, N2, N8, N9 | M |
| P2C.17c | Regressions: detailed, `nest` (with `cnames()`, `add()`, `keep()`, `drop()`, `stat()`, `reset`) and `wide`, for regress, logit, probit, poisson, nbreg and the others StatCraft's base had | base | R2, R7, R9–R11, R19, R20 | M |
| P2C.17w | **Browser:** the file to project storage and a download, `Click to Open File` as a download; the a–c byte-for-byte tests run in webR | web plan 5b | — | S |
| P2C.17d | Page setup: landscape/portrait, `paper()`, `table_layout()`, `table_align()`, `pagebreak()`, `dfont()` vs `font()`, `title_bold()`/`title_italic()`, `fs_title()`, `\cr` | P5.6b | P2–P10 | M |
| P2C.17e | Numbers: `c#_dec()`, `c#_tzok`, `c#_disfmt()`, `format(%fmt)`, `dect()`, numbered columns on screen | P5.6c | N3–N7, N10 | S |
| P2C.17f | Text: `\super`/`\sub` (in cells too), `h1`–`h9`, `title`, `linebreak`, the missing-bracket mend | P5.6d | X2–X5 | S |
| P2C.17g | Options that last under `asdocx`, `asdocx setdefaults` (RCraft settings; browser storage), `resetfmt`, `collect on`, borders (`hlines` ...) | P5.6e | S1–S3, F9, P11 | S |
| P2C.17h | Tables of any model from `e(b)`/`e(V)`: `rep(se\|t\|p\|ci)`, `eform`, `level()`, `notes()`, the robust note, factor labels and reference rows, "Intercept", `keeprow()`, `margins`, `mean`/`proportion`/`pwcompare` | P5.6f | R1, R3, R6, R8, R12, R16–R18, C17, C21 | M |
| P2C.17i | Graphs into the document (Word, RTF, HTML, LaTeX), `width()`/`height()`; then `putdocx image` | P5.6g | G1–G3 | M |
| P2C.17j | `flexmat`, `asdocx setfile`/`export`, editing the last table, cell directives, `transpose` | P5.6h | FM1–FM5 | M–L |
| P2C.17k | Templates: `reg1`, `reg2`, `ttest1`, then `table1` (with `svy:` and more than two groups), then user templates | P5.6i | T1–T4 | L |
| P2C.17l | More tables: tab percentages, `sort`, `by()`, `tab2`, `summarize()`/`nofreq`, `svy: tab`, `xtsum`, `xttab`, `codebook`, `spearman`, `oneway`/`anova`, `median`, `kwallis`, `tabdisp`, `ameans`, `estat teffects`, `var`/`vecm` | P5.6j | C3–C4b, C10–C24 | L (split as it goes) |
| P2C.17m | Our own tabulations: `tab3way`, `pctab`, `crosstab`, `tabmany`, `fre`, `tabcount`, `mrtab`, `missings` | P5.6k | C5–C9 | L |
| P2C.17n | Files: the kept copy so appends survive a restart (`_asdocx/<name>.rds`, written with `saveRDS`), `asdocx clear`, Excel `sheet()`, LaTeX `tableonly`, `importfile()`, `putdocx append` | P5.6l | F4–F8, F10 | M |
| P2C.17o | Nested extras: `sideways`, `alignstats` | P5.6m | R4, R5 | M |
| P2C.17p | Extras beyond asdocx, opt-in: numbers lined up on the decimal point, tables from stored models, plain template files | P5.6n–p | E1–E3 | M each |

Where StatCraft has not built a phase yet (P5.6g onward), RCraft builds it
after StatCraft does, from StatCraft's notes, so the two stay alike. If
RCraft reaches a phase first, its notes go back to StatCraft the same way.

Each phase: its own PR, its rows in `plan/status.d/P2C.17<x>.md`, the
coverage list updated, local `cargo xtask ci` before the push.

## 4. Owner's decisions

- **QR1. Who writes the files: decided** (owner, 2026-12-19, "Yes, own
  writers"). RCraft's own writers in the R helper (section 2.2), so the
  files match StatCraft's and the tests run on all three CI systems and in
  the browser. Not `officer` and `flextable`.
- **QR2. asdoc for R mode too?** This plan covers Stata mode, which is
  where `asdoc` lines are typed. R users could also get an R function
  (for example `asdoc(lm(y ~ x), save = "results.docx")`) that writes
  the same tables. That would be RCraft's own design, after P2C.17h. On
  hold unless the owner wants it.
- **QR3. Install the free `asdoc` (SSC) in Stata 19?** Only to compare the
  features asdoc and asdocx share (summary, tabulate, correlations,
  regressions). Not needed to build the plan. Observe only: its `.ado` is
  never read.
