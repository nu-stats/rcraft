# The browser edition reads every data type, packed or not (P8.5, Phase 3 input)

**Status: research and a plan for the owner to approve, written 2026-12-11. Nothing is built.**
It feeds Phase 3 (files, data, storage) of `plan/web-edition.md`.

The owner's words (2026-12-11): "also like the other craft apps, i want the webrcraft to be able
to read any data type as well as compressed data... review other notes and repos as well as the
rcraft repo itself for how to do that".

## 1. In short

- **The browser opens no data file yet**: Browse… picks no file there, and the file reading code
  in the window uses the computer's disk, which a browser does not have. That is the first thing
  to build, and every format below waits on it.
- **After that, almost every format works through R itself**, the way it does on desktop. The
  dialogs write the same R (`readxl`, `haven`, `read.csv`, `readRDS`), and webR's repository has
  those packages. This keeps the rule that the R code shown is the product, and R is the oracle.
- **Packed files need no new code size.** RCraft's own pure Rust unpacker (`crates/rdata`: zip,
  gzip, bzip2, xz, zstd, tar) is already part of the program that is in the browser build, so the
  7.36 MB measured at Phase 2 already holds it. It needs only a small change: take bytes in
  memory instead of a path.
- **Two gaps**: **Parquet and Feather** (no `arrow` for webR) and **very large files** (32-bit
  R, at most 4 GB, usually less). Parquet has a likely answer in the `nanoparquet` package
  (section 5); Feather has none yet.
- **No Rust readers are recommended now.** StatCraft has pure Rust readers for Stata, SPSS,
  Excel and R files that could be reused, but they would duplicate packages R already has in the
  browser, and they would make the browser's results differ from the R code on screen. They stay
  in reserve (section 6).
- **Size**: the program has 0.64 MB of room (limit 8 MB, now 7.36 MB). Everything in the
  recommended order costs the program about **0 to 0.05 MB**. R packages come on demand from
  webR's repository, outside the 8 MB.

## 2. What desktop reads, and how

| Piece | What it does | Where |
|---|---|---|
| Kind from the ending | `FileKind::from_path`: delimited text (csv, tsv, txt, tab, dat, psv), Excel (xlsx, xlsm, xls), Stata (dta), SPSS (sav, zsav, por), SAS (sas7bdat, xpt), R (rds, rdata, rda), Parquet, Feather/Arrow | `crates/rcodegen/src/files.rs` |
| The R it writes | Text: `read.csv`/`read.delim` family (`CsvImport`). Excel: `readxl::read_excel`. Stata, SPSS, SAS: `haven::read_dta`, `read_sav`, `read_por`, `read_sas`, `read_xpt`. R files: `readRDS`, `load`. Parquet and Feather: `arrow::read_parquet`, `read_feather` | same file, `crates/rcodegen/src/import.rs` |
| Text guess | Encoding (UTF-8, BOM, UTF-16, Latin-1), delimiter, header, decimal mark, from the first 256 KB. Has `sniff_bytes` (memory) and `sniff_file` (path) | `crates/rdata/src/sniff.rs` |
| Unpacker | `.zip`, `.gz`, `.bz2`, `.xz`, `.zst`, `.tar` and combinations, nested three deep, kind told from the first bytes, every checksum checked, 4 GB cap, junk (`__MACOSX`, `.DS_Store`) skipped, Office files and R's own `.rds`/`.RData` kept packed, passwords, 7-Zip and RAR refused in plain words. Pure Rust: `flate2` (miniz), a bzip2 decoder ported from Husky Explorer, `lzma-rust2`, `ruzstd` | `crates/rdata/src/unpack/` |
| Use my file dialog | Picks a path, unpacks beside it (or to the scratch folder), sniffs, shows the choices and R's own preview of the first rows, shows the code, asks R to install a missing package (on a yes). Also takes a file dropped on the window, and a recent-files list | `crates/ui-egui/src/import_dialog.rs` |
| Other places that read a file | Stata mode's `use`/`import` lines (translated to the same R, paths relative to the do-file's folder), Open script, Open project, Packages (a package list or a source package), Help (PDF save) | `app.rs`, `dofile_window.rs`, `package_window.rs` |
| Practice data, Find data | Built-in and package datasets, found by R itself: no file | `app.rs` |

All of the reading is done by R, in the R process, from a path. Rust only guesses, unpacks and
writes the code. Tables come back from R to the data view as `RCB1` files in the session's
scratch folder (`plan/data-bridge.md`).

## 3. What the browser can do today, piece by piece

| Piece | In the browser today | Why |
|---|---|---|
| Browse… and Save… | picks nothing | `platform/files.rs` is a stand-in until this phase |
| Dropping a file on the window | nothing yet | the dialog opens a path; a browser gives bytes |
| `sniff_file`, `open_path`, `write_beside` | fail with an error, no crash | they use `std::fs`, which a browser build does not have; `sniff_bytes` and `unpack(bytes, ..)` are in memory and work |
| The unpacker itself | builds and runs (pure Rust, nothing OS-specific) | already inside the 7.36 MB program |
| R reading a file | works once a file is in webR's own file system | webR has R's file connections, `unzip()` and `gzfile()`, `bzfile()`, `xzfile()` |
| Packages | 25 of the 27 named in dialogs are in webR's repository, `arrow` and `rstanarm` are not (Gate 1, `plan/status.d/P8.5.1.md`). `haven`, `readxl`, `openxlsx2` and `writexl` are among the 25. They have not been run on a data file yet | repository index, not a test |
| `url()` | no connections: no "read from a web address" | webR |
| Tables back from R | "could not read the table file" | the `RCB1` file is in webR's file system, not on a disk Rust can open (Phase 3 as well) |

## 4. How the other Craft apps open data

Read-only look at `C:\pinokio\api` (the repos, their `AGENTS.md`, `plan/` and memory notes).

| App | Language, in a browser how | Formats | Compressed | What to learn |
|---|---|---|---|---|
| **StatCraft** (private) | Rust. A browser build (`apps/statcraft-web`, P4.5) with an in-memory file store (`engine::vfs`): File > Open uploads into it, Save downloads. Files do not outlast the page | `crates/dta`, pure Rust: Stata `.dta` (113 to 121, read and write), SPSS `.sav`/`.zsav`, SAS transport `.xpt` (reads, writes), R `.rds`/`.RData`, Excel `.xlsx` and `.xls`, delimited text. **No SAS7BDAT, no Parquet, no Feather** | `crates/dta/src/unpack`: the same six kinds, its own inflater; RCraft's unpacker is the same design | The one place that already reads these formats in Rust for a browser. StatCraft's own AGENTS rules allow reuse (AGENTS.md here, section 1). Same author, MIT OR Apache-2.0. Tied to StatCraft's `Dataset` type, so a port needs a small adapter |
| **DotCraft** (public) | Rust engine compiled to wasm (`crates/wasm`) inside Web Workers; the page never uploads. The worker reads slices of the picked `File` (`FileReaderSync`), so a file bigger than memory is still processed | CSV, shapefile layers | `crates/io/src/unpack`: gzip, bzip2, zstd, zip (Zip64), tar, streaming; "a tar read once" (2026-12-01) opens the first file without a second pass | Streaming from a `File` in pieces is the way past the memory limit, but RCraft needs the whole file in R's memory anyway, so this helps only the unpack step |
| **EgoCraft, QualCraft, MapCraft, Husky Explorer** | TypeScript web apps in Tauri; the browser reads the picked file's bytes | `statRead.js` (Stata, SPSS, R `.rds`/`.RData`, from Husky Eye View, MIT), own `.xlsx` and `.xls` readers, own `.dta` reader and writer in MapCraft, `sql.js`, GDAL as a 30 MB wasm in MapCraft | `src/unpack/*.js` shared from Husky Explorer: `fflate` (zip, gzip), `bunzip.js`, `unxz.js`, `unzstd.js`; asks which file when an archive holds several; leaves Office files (a zip) unopened | The same rules RCraft's unpacker already follows (kind from first bytes, checksums, junk skipped, ask which). Nothing there is Rust or usable here: RCraft has no handwritten JavaScript |
| **NIBRCraft** | Rust, a `wasm` crate planned (L2) | NIBRS flat files | `crates/io/src/unpack` | Same family unpacker |

**What the family agrees on**, and RCraft already does: tell the kind from the first bytes; check
every checksum; refuse passwords, 7-Zip and RAR in plain words; skip `__MACOSX` junk; ask which
file when an archive holds several; do not open an Office file as if it were an archive.

**What is new for RCraft**: the others read the file themselves, so a browser pick gives them
bytes directly. RCraft hands the file to R, so the bytes must be put where webR's R can open them.

## 5. Format by format

"Adds" is the extra download for RCraft's program (limit 8 MB with brotli, 7.36 MB now) unless it
says R package, which webR fetches on first use from `repo.r-wasm.org` and which does not count
toward the 8 MB. Sizes marked *estimate* were not measured; measure them in the first build step.

| Format | Desktop | Browser route | Gap | Adds | Download or install |
|---|---|---|---|---|---|
| Text: csv, tsv, txt, tab, dat, psv | `read.csv`-family from a path; Rust sniffs | Same R. Rust sniffs the picked bytes in memory (`sniff_bytes`), then the bytes go to webR's file system | none after the file route (section 7, step 1) | 0 | none |
| Text in gzip, bzip2, xz | Rust unpacks beside the file, R reads the copy | Same: Rust unpacks in memory, writes the inner file into webR's file system | none | 0 (already in the program) | none |
| zip, zstd, tar and combinations, nested | same | same | none | 0 | none |
| 7-Zip, RAR | plain refusal | same refusal | none, as on desktop | 0 | none |
| Excel xlsx, xlsm, xls | `readxl` | `readxl` in webR (has its own xls reader); sheet names by the same R code | confirm it loads and reads | R package | on first use, with the existing "install on a yes" card |
| Stata dta, SPSS sav/zsav/por, SAS xpt | `haven` | `haven` in webR | confirm it loads and reads every kind and keeps labels | R package | same |
| SAS sas7bdat (+ `.sas7bcat` catalogue) | `haven`, catalogue found next to the file | `haven`. The catalogue next to the file is a second pick, so the dialog asks for it (two files at once, or the `.zip` that holds both) | confirm; the "next to it" lookup needs the folder, which a browser does not give | R package | same |
| R rds, RData, rda | `readRDS`, `load` | base R, no package | none | 0 | none |
| Parquet | `arrow::read_parquet` | **`nanoparquet::read_parquet`** if webR's repository has it (CRAN's nanoparquet is MIT, has no package or system dependencies, and reads flat tables; it does not read nested types). **Not checked in webR's repository yet** | `arrow` is not in webR. Needs either nanoparquet, or a Rust reader | R package, or the Rust option below | if nanoparquet is in the repository: same card |
| Feather, Arrow IPC | `arrow::read_feather` | none yet | **open**: no R package for webR. Rust `arrow-ipc` (Apache-2.0) could convert to a table R reads, or the dialog says "desktop only" | Rust reader: *estimate* 0.2 to 0.4 MB | none |
| Parquet and Feather written back | `arrow::write_*` | none | follows the two rows above | | |
| Data bigger than memory | R reads it, limited by the computer | R in webR is 32-bit: at most 4 GB, often less | warn before reading; point to the desktop app | 0 | none |
| Reading from a web address | R's `url()` | no connections in webR | upload the file instead; the message says so | 0 | none |

**Rust options for the gaps, with licences** (AGENTS.md section 1: permissive only, no GPL, no linking R):

| Candidate | Licence | Reads | In the browser | Size |
|---|---|---|---|---|
| `parquet` (Apache Arrow's Rust crate) | Apache-2.0 | Parquet | builds for wasm32 with `--no-default-features` and `snap`, `flate2`, `brotli`; `zstd` and `lz4` do not build there | the `parquet-wasm` project reports **1.2 MB brotli** for read and write with every codec. A read-only build with three codecs would still likely be 0.5 to 1 MB: *estimate*, and it would not fit in the 0.64 MB left |
| `arrow-ipc` | Apache-2.0 | Feather v2, Arrow IPC | wasm-capable (no OS calls) | *estimate* 0.2 to 0.4 MB |
| `sas7bdat` crate | MIT (per its docs page) | `.sas7bdat` | not checked | not checked; not needed while `haven` runs |
| StatCraft `crates/dta` | MIT OR Apache-2.0, our own | dta, sav/zsav, xpt, rds/RData, xlsx, xls, csv | built for wasm already in StatCraft | 6,800 lines: *estimate* 0.1 to 0.3 MB brotli |

All of these are Rust crates inside the program, which is allowed (permissive Rust crates). None
copies GPL code. Nothing here links R.

## 6. Why R first, and Rust only in reserve

1. **The code on screen must be the code that ran.** The dialog shows `haven::read_dta(...)` and
   the user can copy it into plain R. A Rust reader would give the same table by a different road,
   and the code on screen would be a lie or a second code path.
2. **R is the oracle.** `haven` and `readxl` are the references for labels, user-missing values,
   dates and column types. A Rust reader has to be checked against them for every kind of file.
3. **The program has 0.64 MB of room.** R packages arrive on demand and do not count.
4. **Reserve use for Rust**: a fast preview before R is ready (R is ready in 1.5 to 4.7 s), or a
   reader if a webR package turns out not to load. StatCraft's `crates/dta` is the place to start.

Choose again if a webR package fails the tests in step 2 of the order below.

## 7. Recommended order

Steps are small. Each one is one working session unless said. Nothing runs until the owner says
go. The sessions come out of Phase 3's 4 to 6 in `plan/web-edition.md` (step 1 is shared with the
rest of Phase 3) and add about **3 to 4 sessions** for formats.

1. **Bytes in and bytes out** (shared with Phase 3). A two-step file pick: Browse… asks the
   browser for a file and the dialog finishes on a later frame, when the bytes arrive. Two
   routes, both Rust: `rfd`'s asynchronous dialog (its browser side opens the system's own file
   chooser and saves by download; the library is MIT and is already used on
   desktop; to confirm at build) and the window's own dropped-file bytes from egui. The bytes
   are written into webR's file system and read back for `RCB1` tables.
   **Decision needed**: how Rust writes into webR's file system. webR has `FS.writeFile`,
   `FS.readFile` and `FS.mount` (a picked `File` mounted without a second copy, useful for big
   files). These are not R objects, but Gate 1's stop rule names "webR's in-page objects"; the
   owner should say whether the file system calls are inside it. Fallback if not: send the bytes
   over R's console as text (slow, +33%, fine up to a few MB).
2. **Prove the R side with one fixture per format** (half a session). A made-up table built in
   R, written once per format on desktop R 4.4.3, committed as a small fixture (`crates/rdata/
   fixtures/` already has packed ones), and the same reading code run in webR in a headless
   browser: delimited text, xlsx, xls, dta, sav, por, sas7bdat with catalogue, xpt, rds, RData. The
   check is the same numbers and labels as desktop. Also in this step, read webR's repository
   index for `nanoparquet` and `arrow` (a read of a public page, the same kind of request as
   Gate 1's package list; ask first) and run `nanoparquet` on a made-up file if it is there.
   If a package fails, section 6 point 4 decides.
3. **Delimited text and packed files** (1 session). `open_path` and `write_beside` get twins that
   take bytes and a destination in webR's file system; the dialog's sniffing and "which file in
   the archive?" step run on the bytes. Packed files then open exactly as on desktop, with the same
   `# unpacked by RCraft` line. Lower the unpack cap for the browser (4 GB is more than the
   browser has; a first proposal is 1 GB, to be measured with the memory check below).
   **Built 2026-12-12** (`plan/status.d/P8.5.3d.md`): step 1 already gave the bytes twins and the
   archive step; step 3 adds the browser's cap, **1,000 MB unpacked** (a packed file past it gets
   a plain message pointing to the desktop edition), and hands an unpacked file over 64 MB to R
   as a mounted browser `Blob`, the way big picked files go. Measured in webR 0.6.1: packed csv
   files that unpack to 300 MB and 900 MB opened, with R's preview and the same
   `# unpacked by RCraft` line; a full import of the 300 MB one took about 70 seconds.
4. **Excel, Stata, SPSS, SAS, R files** (1 to 2 sessions). The same `rcodegen` code, a file
   already in webR's file system. The "package missing, install on a yes" card must reach webR's
   installer (shared with Phase 5, Packages and Help); Phase 3 needs only the one-package install.
   The SAS catalogue becomes a second pick.
   **Built 2026-12-13** (`plan/status.d/P8.5.3g.md`): the card offers `install.packages("…")`,
   which `bootstrap.R` hands to webR's installer in the browser; the browser link drops the
   terminal codes `cli` prints in webR, which had hidden R's answers; a `.sas7bcat` picked or
   dropped while a SAS file is open goes into its catalogue box. Checked with Stata, Excel and
   SAS files in a fresh page.
5. **Parquet** (1 session, only if step 2 found `nanoparquet` in webR's repository). **Decision
   needed**: use `nanoparquet` in the browser only (the shown code then differs from desktop's
   `arrow::read_parquet`, so the dialog marks it), or on both builds (desktop then needs no
   `arrow`, which is a large compiled package that some locked-down machines refuse to load,
   per `plan/data-bridge.md`). If nanoparquet is not in the repository, Parquet is marked
   "desktop only", with the reason, as the web plan already says.
   **Built 2026-12-13** (`plan/status.d/P8.5.3h.md`): nanoparquet in both editions; Feather and
   saving as Parquet keep `arrow`.
6. **Feather** (optional, later): desktop only for now. If wanted, a small Rust conversion with
   `arrow-ipc` to a Parquet or CSV that step 5 or text reading can open, with the cost in section 5.
7. **Folders and several files at once** (1 session). A do-file's sibling data files, and a SAS
   catalogue, need more than one file in one folder: a multi-file pick, a `.zip` of the folder
   (unpacked into webR's file system), or on Chrome and Edge the folder picker. Stata mode's
   `use` and `import` read relative to the do-file's folder, so this is what makes them work.
   **Built 2026-12-13 (`plan/status.d/P8.5.3i.md`):** several files picked or dropped, File > Open a
   folder…, and a packed folder with a do-file in it; the do-file opens and runs where its data is.
8. **Size and memory checks, and the parity rows**. Measure the program after each step against
   the 8 MB limit (the `web` CI job does). Measure memory with a few large files: a browser
   holds the bytes in the page, in webR's file system and in R's own copy, so up to three
   copies; a warning above a measured size points to the desktop app. Add one row per format to
   `docs/web-parity.md` (same, limited with its equivalent, or desktop only with why).
   **Built 2026-12-12 (`plan/status.d/P8.5.3f.md`):** a very big table is decoded in pieces
   across frames, with a progress note, so the page keeps moving (it froze for 7 to 12 seconds
   at 8.3 million rows before, `plan/status.d/P8.5.3e.md`).
   **Built 2026-12-13 (`plan/status.d/P8.5.3j.md`):** memory measured with 100, 300 and 500 MB files
   (section 12), and one row per format in `docs/web-parity.md`.

## 8. Decisions for the owner

**The owner's answer (2026-12-12): "yes to all four recommendations, build step 1".** So
decision 1 is yes (webR's file system calls are allowed), 4 stays as recommended (no Rust
readers now), and 5 is "warn". The owner also said "ok" to the other two: **Parquet** through
`nanoparquet` in both editions (installing it into desktop R still needs the owner's OK at that
step), and **Feather** desktop only for now, with a message in the browser; the Rust
converter is on hold. Step 1 is built (`plan/status.d/P8.5.3a.md`), and so is step 2
(`plan/status.d/P8.5.3c.md`, section 11).

1. **File system access** (step 1): are webR's `FS.writeFile`, `FS.readFile` and `FS.mount`
   allowed under Gate 1's stop rule? Recommended yes.
2. **Parquet** (step 5): `nanoparquet` for the browser only, for both builds, or desktop only.
3. **Feather**: "desktop only" for now, or a Rust conversion later.
4. **Rust readers from StatCraft**: not now (recommended), kept as the reserve if a package fails.
5. **Large files**: warn above a size to be measured, or refuse. Recommended: warn.

## 9. Not verified here

- That `openxlsx2` loads in webR 0.6.1 (only `haven`, `readxl` and `nanoparquet` were run, in
  step 2), and that SPSS portable (`.por`) files and SAS format catalogues read there: no tool on
  this machine writes them, so step 2 has no fixture for them.
- Sizes marked *estimate*, and the `sas7bdat` crate's build and licence beyond its docs page.
- That `rfd` 0.15's browser backend works inside egui's web runner. Step 1 tests it.
- No file was downloaded or installed, and no other repo was changed. The searches that checked
  `nanoparquet` (a CRAN package with no hard dependencies), the `parquet` crate's browser
  features and the `sas7bdat` crate were read-only web searches.

Sources: [nanoparquet on CRAN](https://cloud.r-project.org/web/packages/nanoparquet/index.html),
[nanoparquet 0.3.0 notes](https://tidyverse.org/blog/2024/06/nanoparquet-0-3-0/),
[arrow-rs parquet README](https://github.com/asayers/arrow-rs/blob/master/parquet/README.md),
[parquet-wasm](https://www.github.com/kylebarron/parquet-wasm),
[sas7bdat crate](https://docs.rs/crate/sas7bdat/0.2.0).

## 10. Big files, measured (2026-12-12)

Measured in headless Chrome with webR 0.6.1, for step 1 and the large-file warning (decision 5):

- **`FS.writeFile` fails for big files.** The worker copies the bytes through
  `Uint8Array.from(Object.values(data))`: 100 MB worked, 250 MB and 500 MB failed with "Invalid
  array length".
- **`FS.mount("WORKERFS", …)` works.** webR accepts only the `packages` form
  (`{packages: [{blob, metadata: {files: [{filename, start, end}], remote_package_size}}]}`) and
  mounts each package at a folder, so every big file has a folder of its own
  (`/home/web_user/uploads/big<k>/<name>`). A 500 MB file mounted in seconds, R's preview and the
  text guess read it, and `read.table` of that file (about 23 million rows) took about two
  minutes. RCraft keeps only the file's first 64 KB. A restarted R gets the mount again.
- **Rule in the code:** a file over 64 MB is mounted; smaller files are written (so they can be
  unpacked from their bytes). A big packed file is not unpacked in the browser: the dialog says to
  unpack it on the computer first, or use the desktop edition.
- **The warning (decision 5):** above 200 MB the dialog adds a dim note about the browser
  edition's limited memory. It is never a refusal. A 1 GB file was not tried.
- **Feather (decision 3):** the dialog says in plain words that Feather files open in the desktop
  edition; the Rust converter stays on hold, to be built later.

## 11. One file per format, desktop R and webR compared (2026-12-12)

Step 2. A made-up table of six rows (whole numbers, decimals, a missing value, text with `é` and
`ë`, an empty text and a comma, a group with value labels, a date, a variable label) is saved
once per format in `crates/rdata/fixtures/formats/`: csv, tsv, xlsx, xls, dta, sav, zsav, xpt,
sas7bdat, rds, RData, parquet and feather, 13 files, 41 KB in all. `make.R` writes them with
desktop R 4.4.3 (`haven`, `writexl`, `arrow`); `make_stata.do` writes the `.xls` and the `.dta`
with Stata 19, because no R package here writes the old Excel format and a `.dta` that Stata
wrote is the truer test.

- **The check:** `crates/engine/tests/format_fixtures.rs` reads each file with the code "Use my
  file" writes (`rcodegen`) and prints a fingerprint (`fingerprint.R`: size, names, each
  column's class and every value, the variable and value labels). Desktop R's text is kept in
  `expected.txt` and checked in CI.
- **In webR 0.6.1 (R 4.6.0):** the same code, for the files written into webR's file system,
  gave **the same text for all 12 formats it reads**, labels included. Parquet was read with
  `nanoparquet` 0.5.2 there and `arrow` on desktop, with the same result. The packages
  installed from webR's repository in under 3 seconds: `haven` 2.5.5, `readxl` 1.5.0.1,
  `nanoparquet` 0.5.2 (desktop has `haven` 2.5.4 and `readxl` 1.4.5).
- **webR's repository:** has `haven`, `readxl` and `nanoparquet`; has no `arrow`. So step 5
  (Parquet) can use `nanoparquet`, as decided; Feather stays desktop only.
- **Not covered:** SPSS portable (`.por`) files and SAS format catalogues (`.sas7bcat`). No tool
  on this machine writes them; they stay on hold until a file is at hand.
- **How to run the browser half again:** run the test with `RCRAFT_WEBR_SCRIPT=<file>` to write
  the webR script, copy the fixtures and the script into the built site, and run it in webR
  with `haven`, `readxl` and `nanoparquet` installed. It is a manual check: CI has no browser.

## 12. Memory with big files, measured (2026-12-13)

Step 8. In Chrome with webR 0.6.1, a four-column csv (3.8, 11.2 and 18.3 million rows) was
imported through File > Use my file in a fresh page each time, and memory was read from R's own
`gc()` (peak and after) and from RCraft's program memory in the page. The page-wide measure
(`performance.measureUserAgentSpecificMemory`) is not available in the app's browser pane.

| File | Import with the Data view | R peak | R after | RCraft in the page |
|---|---|---|---|---|
| 100 MB | under 30 s | 455 MB | 115 MB | 419 MB |
| 300 MB | about 2 min | 1,262 MB | 332 MB | 1,021 MB |
| 500 MB | R read it in about 3 min, then ran out of memory sending it to the Data view | 1,858 MB | 497 MB | not reached |

- **R in webR runs out near 2 GB**, not 4 GB. R kept working after it ran out; the table stayed
  in R. The Data view now says so in plain words (`engine::fetch_failed`) instead of R's
  "'R_Calloc' could not allocate memory".
- **Copies:** a mounted file is read in place, so R's copy is the big one: R's peak is about four
  times the file. RCraft's own copy for the Data view is about four times the table's size in R:
  a later improvement, on hold.
- **The note stays at 200 MB:** below 300 MB everything worked.
- **Found and fixed:** a file over 64 MB dropped on the window (rather than picked) was copied
  into R's file system, which fails past about 100 MB. It is now mounted like a picked one.
  Handing dropped files on while egui's input was held panicked in the browser once a drop woke
  the window; they are now taken out of the input first.
