## ROADMAP

- P2C.17a asdoc and asdocx: the document and its writers (done 2026-12-19): Word, Rich Text, Excel, HTML, LaTeX and Markdown files byte for byte as StatCraft's built-in asdoc writes them (stored zips dated 1 January 2026); text paragraphs with asdoc's control words, `fs()`, `font()`, `btp`, `save()`, `replace` and adding to a file, `myfile.docx`, asdoc's and asdocx's defaults, `fs()` and `font()` lasting under asdocx, `Click to Open File`. The table writers are done and checked; the tables themselves come in P2C.17b and c.

## STATUS

## P2C.17a: asdoc's document and writers, 2026-12-19

- **Done** (`crates/statatr/src/data_r/asdoc.rs`, `crates/statatr/src/data_r/asdoc/asdoc.R`; `complete/asdoc.rs`, `complete/asdocx.rs`, `differences/asdoc.rs` with `asdoc.aliases.rs`):
  - The line is read by StatCraft's rules (its option parser is the same code in both programs): a `text(` left open is closed, `save()` without an extension writes `.docx`, without `save()` the last file written, else `myfile.docx`; `replace` starts the file again, otherwise the line adds to it.
  - The R helper `stata_ad_*` keeps each document in the R session and writes the whole file after every line. Each writer is a port of StatCraft's (statcraft@17188c5: `report/src/write.rs`, `rich.rs`, `dta/src/zip/mod.rs`): the same parts in the same order, the same XML and text, the zip of stored parts with its CRC-32 in base R and the fixed date. No package is needed, so the browser writes the same bytes.
  - `asdocx` starts a document at 12 points on A4, `asdoc` at 10 on Letter, both in Garamond. `font()` is the document's font under asdoc and the paragraph's under asdocx. Under asdocx, `fs()` and `font()` last for the session (StatCraft's P5.6e rule), kept in R.
  - A file asdoc cannot write is Stata's r(198) with StatCraft's message.
- **Tests**: `crates/engine/tests/stata_asdoc.rs` runs `stata_asdoc/text.do` (18 lines: every format, both defaults, sizes, fonts, `btp`, adding, the lasting options, Unicode, every escape) through the translator and R 4.4.3, and every file equals the one StatCraft wrote for it, byte for byte; a second test builds `tables.do`'s document (four `summarize` tables with fixed, auto and autofit layouts, left and right placement, `hlines()` rules, bold headings, italic row names, a note, a superscript title, a heading, the document's title, a page break, landscape A3 in Calibri) in R and writes it in all six formats, each equal to StatCraft's. `stata_asdoc/README.md` says how the expected files were made. Unit test `reads_the_line_as_statcraft_does` (`asdoc.rs`).
- **Not translated yet** (the line is refused, so nothing differs from StatCraft): `asdoc` in front of a command (P2C.17b, c), `row()` (17b), page setup (`landscape`, `portrait`, `paper()`, `dfont()`, `pagebreak`, 17d), `title`, `h1`–`h9`, `linebreak` (17f), `asdocx setdefaults`, `resetfmt`, `collect` (17g), `by`.
- **On hold, to be built**: the `Click to Open File` name as a link that opens the file on the desktop or downloads it in the browser (with P2C.17w); `asdoc` in coverage's tier 5 list (with P2C.17b, when its lines run commands).
