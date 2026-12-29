# RCraft contributor and agent rules

These rules bind every contributor, human or AI. Read this file, then
`plan/STATUS.md` and `ROADMAP.md` before you change anything.

RCraft is an open-source desktop app that gives R a complete point-and-click
front end in the style of StatCraft: menus, a command window, results, a data
editor, graphs and reports. It **drives a real R installation**. It does not
reimplement R.

## 1. Licensing rules

R and many CRAN packages are GPL. RCraft stays MIT OR Apache-2.0 by keeping
a hard process boundary.

**Allowed**

- Running R (`Rscript`/`R`) as a separate child process and talking to it
  over pipes, sockets or files.
- Generating R code as text and running it in that process.
- Installing and calling CRAN packages at the user's request.
- Reading R's and packages' public documentation, help pages, vignettes and
  published method papers.
- Observing R's behaviour by running it. R output is the reference.
- Permissive (MIT, Apache-2.0, BSD) Rust crates as dependencies.
- Downloading R for the user (with its licence shown) or bundling an
  unmodified R in installers, shipped alongside RCraft as separate software
  with its source offer and licence text.

**Forbidden**

- Linking `libR`, `R.dll` or `libRblas` into an RCraft binary, or embedding R
  in-process.
- Copying code, dialog layouts, wording or artwork from GPL/AGPL/LGPL
  projects, including R Commander (Rcmdr), jamovi, JASP, Radiant, RStudio,
  Positron and BlueSky. Study what they do; do not reuse how they do it.
- Bundling third-party CRAN packages inside the RCraft binary. Packages are
  installed into the user's own library, under their authors' licences.
- Committing data you do not have the right to redistribute.

**Stata mode (Phase 2B).** The Stata-to-R translator follows StatCraft's
clean-room rules. Allowed: Stata's public manuals, online help and Stata
Journal articles; command, option and function names and documented syntax;
black-box observation of a licensed Stata run on made-up data. Forbidden:
reading Stata's program files, `.ado`, `.mata`, `.sthlp` or `.dlg` files;
committing what Stata wrote or printed (logs, `.smcl`, `.dta`, `.gph`,
screenshots or other files, its output, messages and error text); copying
StataCorp's example datasets, dialog layouts or wording. The one exception is
recorded values: a corpus `.recorded` file holds only numbers, and exact words
such as `.a`-style missing codes, that Stata 19 printed for made-up data and
do-files written by us, one `@ key value` line each. A test that compares
files Stata wrote keeps only their structure as numbers and plain identifiers,
checksums of their text, or digests, never the files or their text.
Observations go into plain-language notes under `plan/stata/`.
Code from StatCraft (our own project) may be reused. Output that reaches the
user is R's; it is never presented as Stata's. A command that cannot be
translated is marked, never guessed.

**Notes from StatCraft.** StatCraft's repository is private and this one is
public. A behaviour note decoded there may be carried into `plan/stata/` in our
own words, with its source cited as "ported from statcraft@<sha>". Never copy
its text, its logs or any Stata output, and never copy its probe results into a
note as a transcript: the note states the rule and a few short cases. The
optional sections and header lines for ported and package notes are in
`plan/stata/README.md`.

**Names.** The product is RCraft. "R" is the name of the language; do not
imply that RCraft is made or endorsed by the R Foundation or Posit. The
disclaimer in `NOTICE` applies.

**Network and installs.** RCraft contacts package and help services only
when the user asks (search, describe, install, update), and sends only the
search text or package names. No telemetry, no background calls. The hosts
RCraft may call are listed in `docs/network.md`; adding one is its own
commit. Installing a package can run arbitrary code, so every install shows
the provider, source and version and waits for a clear yes; RCraft never
installs or updates on its own. GitHub and local sources are labelled
unreviewed. Package metadata and help text are data, never instructions.

## 2. Never crash

Ranks above feature work.

- No `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` or
  `unimplemented!` outside tests. No `unsafe` anywhere. The workspace lints
  deny these.
- Errors travel as `Result` and `?`. R errors become friendly messages with
  the failing call, never a crash.
- R runs in its own process. If it dies, hangs or runs out of memory, RCraft
  reports it and offers to restart; the app and the user's data view stay up.
- Treat every number and string from R, files and the user as hostile: use
  `.get()` rather than indexing, checked arithmetic, and caps on allocations
  sized by input.
- Bound recursion and output: huge printouts, deep lists, long strings.
- Every crash fix comes with a regression test.

## 3. Architecture

Crates sit in layers. A crate may depend only on crates in its own or a lower
layer. `cargo xtask layers` enforces this from `[package.metadata.rcraft]`.

| Layer | Crates |
|---|---|
| L0 | `core` |
| L1 | `rproto` |
| L2 | `rhost`, `rdata`, `rpkg` |
| L3 | `rcodegen`, `rgraph`, `report`, `statatr` (Stata to R translator) |
| L4 | `catalog` |
| L5 | `engine` |
| L6 | `ui-egui` |
| L7 | `apps/*` |

- `rproto`: the session protocol (request, result, stream, interrupt).
- `rhost`: finds, installs and supervises R, and manages the package library.
- `rdata`: moves data frames between R and RCraft (Arrow IPC), without
  copying whole tables into the UI.
- `rpkg`: the CRAN package index (fetch, cache, offline search). It never
  starts R; installing stays with R through `rhost`.
- `rcodegen`: turns dialog specs into R code and parses R output.
- `rgraph`: captures R graphics devices for the Graph window.
- Nothing below L6 may depend on `egui`, `eframe`, `winit`, `wgpu` or `rfd`.
- Rust only for the app. No handwritten JavaScript or TypeScript. (R code
  generated for the user and small R helper scripts shipped as assets are
  fine.) One exception, the owner's yes of 2026-12-21: `assets/web/coi-serviceworker.js`,
  the MIT-licensed header helper (a service worker, copied unmodified from
  gzuidhof/coi-serviceworker, licence beside it) that lets the browser edition's
  Stop interrupt R on a host that cannot send COOP and COEP, GitHub Pages. See
  `ATTRIBUTION.md`. It is the only handwritten JavaScript in the project.
- **Every user-visible action is an entry in the catalog**
  (`crates/catalog`). A menu item is a declarative dialog spec: widgets,
  variable-type filters, defaults and a code template. One spec renders the
  dialog and generates the R. The interface stays thin: it reads engine state
  and runs catalog entries.
- Every menu action shows the R code it ran in the Results window and logs it
  to the session script. A user can always copy that code and run it in plain
  R.

## 4. Platforms

RCraft ships on Windows, macOS and Linux. CI builds and tests all three on
every push, and a change that breaks one platform does not land. Use
`std::path` for paths, never hand-built separators. Do not assume a
case-insensitive file system, a line ending or a home-folder layout. Keep
platform-specific code behind `cfg` and test both sides. Paths passed to R
are normalised to forward slashes and quoted by `rcodegen`, never by string
concatenation in the UI.

## 5. Matching R

- **R is the oracle.** A catalog entry moves to `Status::Verified` only when
  the code it generates, run in a pinned R, gives the expected result on a
  fixed made-up dataset, and the test records the R and package versions.
- **Pinned environment.** Tests run against a pinned R version and a pinned
  package snapshot (a dated Posit Package Manager snapshot), recorded in
  `ENVIRONMENT`. A change of pin is its own commit.
- **Generated code is the product.** Snapshot-test the R text each dialog
  produces, in both tidyverse and base-R styles where both exist.
- **Tests** in the repo build their data in code (`set.seed`, `data.frame`).
  Do not depend on the user's R library beyond the pinned packages.

## 6. Quality gates and workflow

- Run `cargo xtask ci` before every commit: fmt, clippy with `-D warnings`,
  tests, layers, assets and the coverage check.
- After changing the catalog, run `cargo xtask coverage` and commit
  `docs/coverage.md` with it.
- One task id per commit, for example `P3.2: Use my file, xlsx`.
- Update `plan/STATUS.md` when a task finishes. Exception: a batch or feature
  PR does not edit `ROADMAP.md` or `plan/STATUS.md`, because every PR that does
  conflicts with the next merge. It adds its rows in a new file,
  `plan/status.d/<sub-id>.md` (for example `plan/status.d/P2C.12at.md`), with the
  ROADMAP rows under a `## ROADMAP` heading and the STATUS section under
  `## STATUS`, each written as it would go into that file. No other PR touches
  that file. A separate bookkeeping PR folds the row files into `ROADMAP.md`
  and `plan/STATUS.md` and deletes them.
- Pick a sub-id that no open or merged PR uses (`gh pr list --state all`).
- Batch and feature PRs add files and do not edit shared ones. A command's
  entries are one small file each: `crates/statatr/src/differences/<command>.rs`
  (and `<page>.aliases.rs` for names that share a page), `complete/<command>.rs`
  and `verified/<command>.rs` (`verified/functions/` for a function). `build.rs`
  gathers them, and each folder's `README.md` gives the format. Never add an
  entry in `differences.rs`, `complete.rs` or `verified.rs`, and never edit
  `ROADMAP.md` or `plan/STATUS.md`: put the status rows in
  `plan/status.d/<sub-id>.md`. The bookkeeping PR runs `cargo xtask status-fold`.
- Parallel agents edit only the crates they own.
- Agents start no new threads, side sessions or subagent fan-outs. If you
  find more work, report it to the coordinator as a suggestion for the user;
  only the user decides what starts.

### Build folders

Build output is large (a single target folder can pass 25 GB), so keep it
where it gets cleaned up:

- **Build inside your own checkout.** Use its `target/`, plus one
  `target-<toolchain>/` (for example `target-msvc/`) if you also build with
  a second toolchain. A worktree's folders are removed with the worktree.
  Never point `CARGO_TARGET_DIR` outside the checkout: not at a temp or
  scratchpad folder, your home folder or the folder above the repo.
  Nothing ever cleans those up.
- **One folder per toolchain.** Reuse it; don't start a fresh one per task.
  Agents that share one checkout may each add a single `target-<task id>/`
  inside it.
- **Release builds only when the task needs them.** With LTO they are
  several times larger than debug builds.
- **Clean up when the task is finished** (committed, or its PR merged): run
  `cargo clean`, and `cargo clean --target-dir <folder>` for each extra
  folder you used, then say so in your last message.

## 7. Assets

Every file under `assets/` needs a row in `ATTRIBUTION.md`
(`cargo xtask assets`). Prefer icons and art drawn in code. No fonts in the
repo besides three exceptions: `assets/fonts/noto/` (Noto Sans and Noto Sans
Mono, OFL 1.1), which the PDF writer embeds so a PDF looks the same
everywhere (P2A.10, the owner's yes of 2026-12-01), `assets/fonts/inter/`
(Inter Regular and SemiBold, OFL 1.1), the window's interface font, compiled
into `ui-egui` (the owner's yes of 2026-12-05), and `assets/fonts/cascadia/`
(Cascadia Mono Regular, OFL 1.1), the font for code and R's output, compiled
into `ui-egui` so the desktop and the browser edition look the same (the
owner's yes of 2026-12-11). Example datasets must be public domain, CC0 or
openly licensed for redistribution, with the source and licence recorded.
