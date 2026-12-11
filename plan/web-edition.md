# RCraft in a browser: the plan (P8.5, 2026-12-10)

**Status: a plan for the owner to approve. Nothing is built.** P8.5 stays on hold in
`plan/progress.txt` until the owner says go.

The owner's words: "start an overall plan and time estimates for the web-version of rcraft... I
want it to look the same and have the same functionalities and it will be updated as the app
is... so they stay in step".

**In short:** one codebase, two builds. The same window code (`crates/ui-egui`) draws the same
window in a browser tab. R runs in the browser through webR (R compiled to WebAssembly) in its
own Web Worker, which is the browser's version of a separate process. Everything the app does
in R works the same; a short list of things that need a computer (big data, folders on disk,
Quarto, a few packages) gets the closest equivalent, named in the window. CI builds and tests
the browser edition on every PR, so a desktop change that breaks it cannot land. **About 30 to
47 working sessions, 4 to 6 weeks on one thread**, with a first proof (the window in a browser,
running `summary(lm(mpg ~ wt, mtcars))`) in the first 3 to 5 working days.

This builds on the feasibility study, `plan/P8.5-browser-feasibility.md` (2026-11-17), which
checked webR, its numbers, its packages and which crates already build for the browser.

## 1. The same look

| Part | Desktop today | Browser edition |
|---|---|---|
| Window | eframe (egui) in an OS window, one viewport; menus, panes and dialogs are all drawn by egui | eframe's web runner draws the same egui window into a full-page canvas (WebGL2 through glow). Same code, same layout, same linen look and accents |
| Interface font | Inter, compiled into `ui-egui` | the same Inter files, compiled in the same way |
| Code font | the system's monospace font, read from the disk (`look.rs`: Cascadia Mono, Menlo, DejaVu Sans Mono...) | a browser cannot read system fonts, so the web build compiles in **Noto Sans Mono**, already in `assets/fonts/noto/` (OFL 1.1) for the PDF writer. Owner's choice: also use it on the desktop, so code looks identical everywhere |
| Software-drawn window (`--software`) and headless pictures (`--picture`) | desktop only | not needed: the browser draws with WebGL2 |
| Shell (`apps/`) | `apps/rcraft-desktop/src/main.rs` (156 lines) parses options and calls `rcraft_ui_egui::run()` | a new `apps/web` (package `rcraft-web`, about 100 lines): starts eframe's `WebRunner` on the page's canvas and hands `ui-egui` the browser platform (below). Plus `index.html`, a few lines of HTML with no script logic of our own |
| Keyboard | Ctrl+O, Ctrl+S, Ctrl+F, Ctrl+H and the editors' keys | the same (the page stops the browser from taking Ctrl+O and Ctrl+S). A browser keeps a few keys for itself (Ctrl+W, Ctrl+T, Ctrl+N); RCraft uses none of them today, and `xtask parity` flags a new shortcut that would clash |

## 2. The same features

### How R runs

| Question | Answer |
|---|---|
| What runs R? | webR: R 4.6 compiled to WebAssembly, run in a **Web Worker**, a separate thread with its own memory that talks only by messages. The study (2026-11-17) found webR 0.6.1 with R 4.6.0; Phase 0 pins the version current then |
| License | webR's own scripts and loader are **MIT**. Its R binaries contain R and are **GPL-3** |
| How RCraft stays clean (AGENTS.md §1) | RCraft's program is never linked with R's: two separate WebAssembly modules, one in the page and one in the worker, joined only by messages and webR's file system, as pipes and temporary files join them on the desktop. RCraft uses webR's **console channel only** (write a line to R, read its output), never its in-page R objects |
| Loading webR without handwritten JavaScript | Rust imports webR's published module through `wasm-bindgen` (`raw_module`, a fixed versioned URL). The only JavaScript in the build is what `wasm-bindgen` generates and webR's own files, unchanged |
| Where webR is served from | **Recommended: from RCraft's own site**, the pinned release, unmodified, with webR's license, R's license and a link to their sources, the same way AGENTS.md already allows an unmodified R beside an installer. Never committed to the repo; the build fetches the pinned release and checks its SHA-256 (pinned in `ENVIRONMENT`). The other choice, loading it from webR's own servers, ships no GPL file but adds a third-party host and can break under the page headers that interrupting needs |
| The `rproto` protocol | Unchanged frames. Today `bootstrap.R` loops reading requests from standard input. It is split once into a handler (`.rcraft_run(id, code)`) used by both builds: the desktop loop calls it after reading stdin; the browser writes one console line per request that calls it. Frames come back on R's output as now, read by the same `rproto` parser |
| Interrupting R | Works when the site sends two headers (`Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`). The host must allow them (section 4) |
| Restart, limits, R died | Same messages as desktop: restart means starting a fresh worker |
| Speed and memory | webR is 32-bit: R gets at most 4 GB, often less; phones far less. Slower than desktop R on heavy fits. First visit downloads about 20 to 40 MB (cached afterwards) |

### Each feature

| Feature | Browser edition | Limits, and the closest equivalent |
|---|---|---|
| Dialogs, menus, catalog, code shown and logged | same: the catalog is plain Rust and already builds for the browser | none |
| Command window, scripts, History, Results with linked output and explanation cards | same | none |
| Data editor and data view | same: R writes the table in RCraft's own columnar format (`rcb.R`, base R only) into webR's file system; Rust reads it as today | very large tables: a warning before import that they belong in the desktop app |
| Use my file (CSV, Excel, Stata, SPSS, SAS) | upload, then the same R readers (readr, readxl, haven) | **Parquet and Feather**: the arrow package is not built for webR. Offer CSV or the Stata/Excel route; the dialog says why |
| Saving data, scripts, results | a download (Save) or a file kept in the browser's own storage (below) | no folder on disk. On Chrome and Edge, "Open folder" can use the browser's folder access to work in a real folder; other browsers use uploads and downloads |
| Projects, recent files, preferences | kept in the browser's storage (eframe's own store for settings; the browser's private file storage for the project folder); a project can be downloaded as one .zip and opened again | clearing the browser's data clears them; the window says so and offers the .zip |
| Stata mode, do-file window, Tab completion | same: the translator is pure Rust | none (Stata itself is never needed by the app) |
| Graphs, Plot builder, Visualizations shelf | same: `png()` in webR draws with cairo into its file system, Rust reads the picture | **copy as a picture**: works where the browser's clipboard takes pictures (Chrome, Edge, Safari, recent Firefox); elsewhere a PNG download |
| Exports: PNG, SVG, PDF graphs; Word tables (officer, flextable, gt); APA table as Word and CSV | same, ending in a download | none known; each is checked in Phase 6 |
| Reports through Quarto or R Markdown | **not possible**: they need Quarto and pandoc, programs on a computer | RCraft's own Word, HTML and PDF writers still work; "Download the .qmd" lets the user render it on a computer |
| RCraft's PDF manuals | same: `report` is pure Rust; the PDF opens in a new tab | none |
| Help from R (help pages of installed packages) | same: R reads its own help | none |
| Online links (reference manuals, UCLA pages, Find data) | open in a new tab, only on a click | none |
| Practice data, Plan my analysis, Keep this plan | same: datasets come with R (datasets, MASS, survival, nlme, survey); the kept plan sits in the project storage | any of those packages that webR does not bring with R is offered for install, on a yes, from webR's package repository |
| Packages window | lists and installs from **repo.r-wasm.org** (webR's CRAN builds, about 24,600 packages in the study) and r-universe, through `webr::install()`, still only after the yes | not possible: GitHub source installs (no compiler in a browser), older versions from CRAN's archive, dated snapshots, Bioconductor beyond what r-universe builds. Closest: r-universe's browser builds. A dialog whose package has no browser build is marked "desktop only" with the reason |
| Packages that call programs or the network | a few fail (anything using `system()`, some model back ends) | each such dialog is listed in the parity check as "desktop only", with why |
| R reading from the internet (`download.file`, a URL in Use my file) | only from sites that allow browser requests (CORS) | upload the file instead; the error says so |
| Feedback and ideas | same: notes kept in the browser's storage; Copy all | none (nothing is sent, as on desktop) |
| Portable R download (P1.2), installers (P8.2) | not needed in a browser | none |
| Several R sessions | one browser tab, one R | open a second tab |

## 3. Staying in step

**One codebase.** `apps/rcraft-desktop` and `apps/web` are two thin shells over the same
crates. No crate is copied for the web.

**A small seam for what differs.** Platform code sits behind two traits, chosen with
`cfg(target_arch = "wasm32")` as AGENTS.md §4 already asks:

| Trait | Lives in | Desktop side | Browser side |
|---|---|---|---|
| `RSession` (start, run, next event, interrupt, restart) | `engine` (L5) | today's `rhost::Session` (child process, pipes) | a new crate `rweb` (L2): webR in a Worker |
| `Platform` (pick a file, save a file, copy a picture, open a link, storage) | `ui-egui` (L6) | `rfd`, `arboard`, `std::fs` | uploads, downloads, browser storage, the browser's clipboard and tabs |

Work this needs inside existing crates: about 190 `std::fs` calls in `ui-egui` (fewer in
`engine`, `catalog`, `rdata`, `rpkg`) go through the seam; 25 `rfd` calls become asynchronous
(a pick or save that answers on a later frame); the few background threads (package index,
Find data, one in `app.rs`) become browser tasks; `std::time::Instant`, which crashes in a
browser, becomes `web-time` (MIT/Apache, the same as `std` on desktop). `engine` already reads
R's events once per frame, which is what a browser needs.

**Checks that keep it honest, all inside `cargo xtask ci`:**

| Check | Fails when |
|---|---|
| `cargo xtask platform` (new) | `ui-egui`, `engine` or `catalog` call `std::fs`, `std::process`, `std::thread`, `std::time::Instant`, `rfd` or `arboard` outside their platform module. A desktop-only call cannot slip in |
| `cargo xtask parity` (new) | `docs/web-parity.md` is stale. It is generated, like `docs/coverage.md`: one row per menu item, window and catalog entry, marked **same**, **limited** (with the reason and the closest equivalent) or **desktop only** (with the reason). A new entry with no row, a limited row with no equivalent, or "same" quietly turning into "limited" fails |
| Browser build | `cargo clippy --target wasm32-unknown-unknown -p rcraft-web -D warnings` and the build itself; a size limit on the compressed download |

**CI on every PR:** a fourth required job, **web**, next to windows, macos and ubuntu: the
browser build, the size limit, and a smoke test in headless Chrome (a Rust WebDriver client, no
JavaScript of ours) that opens the page with the pinned webR and runs a linear model, a plot, an
import and a Stata-mode line. Once a week, and on PRs that change the catalog, a wider job
reruns a sample of the R-verified catalog entries in webR and compares the numbers with the
pinned desktop R, since webR carries R 4.6 and the desktop pin is 4.4.3.

**Releases together.** One release tag builds the desktop downloads and the site, with the
same version and commit shown in both windows (a small About line under Help, added in
Phase 2). The site is deployed only from a
release whose CI is green, so the two never drift.

**What later features cost.** Most new work is catalog, `engine` or window code and lands in
both editions at no extra cost. A feature that touches files or the OS goes through the seam
and adds its browser side in the same PR, typically under half a session.

## 4. Privacy

The desktop app sends nothing anywhere unless the user clicks. The browser edition keeps the
same promise:

- **Hosted as static files.** The site holds only files: RCraft's program, webR's files and the
  page. There is no RCraft server, no account, no cookies, no analytics.
- **Everything runs in the user's browser.** R, the translator, the data and the results stay on
  the user's machine. Uploading a file means reading it into the browser tab; it is never sent
  to the site.
- **What the host sees:** the usual request log of any website (the address that loaded the
  page, the time, which files). The chosen host's log policy is stated on the page.
- **The host must send the two headers** for interrupting R. GitHub Pages cannot; Cloudflare
  Pages and Netlify can, free, with a `_headers` file. Picking and setting up a host is the
  owner's call (an account and a public address).

`docs/network.md` then gets a **Browser edition** section, in its own commit when the site
exists: the site itself (loading the page); webR's files (from the same site, or webR's own
servers if the owner picks that); `repo.r-wasm.org` (package list and installs, only when the
user opens Packages or says yes to an install); r-universe (only for a universe the user typed);
links that open in a new tab only on a click. Rows that cannot happen in a browser (portable R
download, CRAN archive, dated snapshots, GitHub installs) are marked "desktop only".

## 5. Phases and estimates

The pace: over the last week (PRs #104 to #128, 2026-12-05 to 12-10) the project merged about
four PRs a day across its threads; one working session usually ends in one PR. Estimates below
are for **one thread**, a session being one PR-sized piece of work.

| Phase | What is done at its end | Sessions | Calendar days | Main risks |
|---|---|---|---|---|
| **0. Decisions and pins** | Owner's yes on: host, webR served from our site, Noto Sans Mono, the AGENTS.md lines (webR worker counts as the separate process; the browser as a platform). Ask, then download webR and add the wasm target, `wasm-bindgen-cli` and chromedriver. webR version pinned | 1 | 1 | none beyond waiting for answers |
| **1. Proof of concept** | `apps/web` opens the RCraft window in a browser; the Command window runs `summary(lm(mpg ~ wt, mtcars))` through webR and Results shows R's output. Native-only calls left out with `cfg` for now | 4 to 7 | 2 to 4 | `ui-egui` hits things that do not build for the browser (threads, `Instant`); loading webR from Rust under the two headers |
| **2. The seam and CI** | `RSession` and `Platform` traits; desktop moved onto them with no change in behavior; `xtask platform`; the **web** CI job with clippy, build, size limit and smoke test | 4 to 6 | 2 to 4 | the download is too big (`statatr` alone is 125,000 lines); fix with size optimization before going on |
| **3. Files and data** | uploads, downloads, browser storage for preferences, recent files, projects (.zip); Use my file for every format webR can read; the data view and editor | 5 to 8 | 3 to 5 | 25 file dialogs turned asynchronous; keeping storage and webR's files in agreement |
| **4. Graphs and exports** | graphs, Plot builder, Visualizations shelf, save PNG/SVG/PDF, copy picture, Word and APA tables, RCraft's PDF manuals | 4 to 6 | 2 to 4 | browser differences in picture copy |
| **5. Packages and Help** | Packages window on repo.r-wasm.org and r-universe, install on a yes; R help; online links; "desktop only" marks where a package has no browser build | 4 to 6 | 2 to 4 | some packages RCraft's dialogs use may have gaps in webR's builds |
| **6. Full parity pass** | every menu, dialog and window walked in the browser: Stata mode and do-files, Plan my analysis, practice data, Find data, explanation cards, model checks, Compare models; `docs/web-parity.md` and `xtask parity`; the numbers check against desktop R | 6 to 10 | 4 to 6 | R 4.6 in webR printing differently from the pinned 4.4.3; slow fits |
| **7. Site and release** | the site live on the chosen host with the headers; deploy tied to the release tag; `docs/network.md` and a privacy note on the page; the owner opens it and runs a command (P8.5's "done") | 2 to 3 | 1 to 2 | host setup needs the owner's account |
| **Total** | | **30 to 47** | **17 to 30 working days, about 4 to 6 weeks** | |

**First milestone (end of Phase 1):** the RCraft window in a browser tab, running
`summary(lm(mpg ~ wt, mtcars))` through webR, with the same output as desktop R. Before the
proof runs in CI, it is checked on this machine with a local static server.

**Afterwards:** every PR keeps both editions working (section 3), so there is no catch-up work;
each release ships both.

## 6. What the owner decides before building

1. Go or wait for the browser edition (P8.5 is on hold since 2026-12-05).
2. The host (one that can send the two headers; Cloudflare Pages or Netlify suggested).
3. webR served from RCraft's site (recommended) or from webR's servers.
4. Noto Sans Mono for code in the browser, and whether the desktop uses it too.
5. The AGENTS.md additions, and the downloads and installs listed in Phase 0.
6. Whether **web** becomes a required check for merging (recommended, from Phase 2).
