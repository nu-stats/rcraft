# RCraft in a browser: the plan (P8.5, revised 2026-12-10)

**Status: a plan for the owner to approve. Nothing is built.** P8.5 stays on hold in
`plan/progress.txt` until the owner says go.

The owner's words: "start an overall plan and time estimates for the web-version of rcraft... I
want it to look the same and have the same functionalities and it will be updated as the app
is... so they stay in step". On the first draft: "too many unknowables and too much risk". And
the bar: "it has got to be better and faster and more reliable... it is the apple of statistics".

**In short:** one codebase, two builds. The same window code draws the same window in a browser
tab, and R runs in the browser through webR (R compiled to WebAssembly). The first draft's
biggest unknowns are now **measured**, not guessed (section 1). Four smaller ones remain, and a
**2 to 3 day test (Gate 1)** settles each one with a number, with a rule to stop if the bar is
missed. Then **24 to 34 working sessions, about 3½ to 5 weeks** on one thread, each phase ending
at a gate with speed and reliability targets it must meet.

## 1. What is now known (measured 2026-12-10, nothing committed)

On a throwaway copy, with no downloads and nothing kept in the repo:

| Question in the first draft | Now known | How it was checked |
|---|---|---|
| Does the window code build for a browser? | **Yes.** All of `ui-egui` (28,600 lines), `engine`, `catalog` and the Stata translator build for the browser. Only **46 places** stop it, all expected: 25 file dialogs, 4 clipboard copies, the software-drawn window, the desktop start-up, and two internet downloaders (portable R, package index). Each was left out with a few lines | `cargo check` for the browser target, offline |
| Does it look the same? | **Yes. The real RCraft window drew in a browser tab**: menus, panes, Results, Command window, the linen look and Inter, unchanged. R was not connected in this test, so the window said so | built, served on this machine, opened in a browser |
| How big is the download? | RCraft's program: **19.8 MB, 8.2 MB compressed**, before any size tuning (tuning usually saves a further 20 to 30%). webR adds R itself (about 12 MB before compression, from the study) | release build, measured |
| Will it crash in a browser? | The first test run crashed at once: the background thread that starts R. Browsers have no threads and no `Instant` clock, so Rust's standard library stops the program there. The full list is known: **5 threads and 33 clock calls**, plus about 190 file calls (those return errors, they do not crash) | ran it; counted the rest |
| Does the browser build stay working on its own? | **No.** The shared crates built for the browser in November, but `rhost` stopped building on 2026-12-01 (the portable R download) and nobody noticed, because CI does not check it. This is the case for a CI check | `cargo check` |
| webR: version, license, channel | webR **0.6.1** (2026-11-10) carries **R 4.6.0**. Its R binaries are **GPL-3**; its scripts and loader are **MIT**. It talks to the page in one of two ways: a **fast channel** that needs the site to send two headers and lets **Stop** interrupt R, or a **plain channel** that works on any host but cannot interrupt R | webR's documentation and release pages |
| Tools on this machine | The browser target and `wasm-bindgen` 0.2.129 (matching the project's lock file) are already installed. Missing: `wasm-opt` (size tuning) and `chromedriver` (browser tests in CI) | checked |

The 27 R packages RCraft's dialogs name (`needs:` in `crates/catalog`): MASS, arrow, boot, fixest,
flextable, forecast, ggplot2, glmmTMB, gt, haven, lavaan, lme4, lmtest, marginaleffects, metafor,
nnet, officer, openxlsx2, plm, rstanarm, sampleSelection, sandwich, survey, tidymodels, urca, vars,
writexl. The November study found most of them in webR's repository and **arrow missing**; the
rest are checked in Gate 1.

## 2. The bar: better, faster, more reliable

The edition ships only when it meets these, measured on the owner's laptop and in CI. They are
proposals for the owner to set; Gate 1 measures them first.

| | Target |
|---|---|
| **Fast: window on screen** | under 2 s on a first visit, under 1 s after |
| **Fast: R ready** | under 10 s on a first visit, under 4 s after (files cached by the browser) |
| **Fast: a model** | `summary(lm(...))` back in under 1 s; heavier fits within 2× desktop R |
| **Small** | RCraft's program at most 8 MB compressed |
| **Reliable: never crash** | no thread, clock or OS call outside the platform layer, checked by `xtask` (section 4); if R's worker dies, the window stays and offers a restart, as on desktop |
| **Reliable: Stop works** | Stop interrupts R, as on desktop (needs the fast channel, section 5) |
| **Reliable: nothing lost** | the script, project and settings survive a page reload and a closed tab |
| **Same results** | the R-verified catalog entries, rerun in webR, match desktop R to the digits RCraft shows |
| **Better** | nothing to install: a link opens RCraft, on any computer with a modern browser, a Chromebook included |

## 3. Same look, same features

**Look.** The same `ui-egui` window, drawn by eframe's web runner on a full-page canvas (shown to
work above). A new `apps/web` shell (package `rcraft-web`, about 100 lines) starts it. Code text:
a browser cannot read the computer's fonts, so the web build compiles in a monospace font: Noto
Sans Mono, already in `assets/fonts/noto/`, which the desktop can use too so code looks identical.

**How R runs.** webR runs R in a **Web Worker**, the browser's separate process: its own memory,
talking only by messages. RCraft's program and R's are never linked, which keeps AGENTS.md §1.
RCraft writes its requests to R's console and reads the answers back, with the same `rproto`
frames as today: `bootstrap.R`'s request loop becomes one handler that both builds call. webR is
loaded from Rust through `wasm-bindgen` (no handwritten JavaScript) and served from RCraft's own
site, unmodified, with its license and source link, fetched by the build and checked against a
SHA-256 in `ENVIRONMENT`, never committed.

**R helpers (the owner's yes of 2026-12-11, from DotCraft's web page).** One R in one Web Worker
runs everything in line: a bootstrap of 2,000 small `lm` refits takes 3.3 s in the browser against
0.9 s on desktop, and a command sent while RCraft is asking R something in the background is
refused. DotCraft's page starts one fewer worker than the computer has cores, at most 8, and
splits each job across them. RCraft does the same with extra copies of webR, started from Rust
(no handwritten JavaScript):

- **One helper for RCraft's own background questions** (the object list, help, package checks),
  so the user's R is never busy with them and a typed command is never refused.
- **A pool for jobs RCraft writes itself that split cleanly:** bootstraps, cross-validation,
  permutation tests and simulations. Each helper gets its share of the repetitions, its own seed
  stream (`RNGkind("L'Ecuyer-CMRG")`, as R's `parallel` package does, so results do not depend on
  the number of helpers), and a copy of the data it needs. The pool starts the first time such a
  job runs, not when the page opens, with one fewer helper than the computer's cores, at most 8,
  and closes when idle. A single fit (one big `glm`) is not split, and code the user types runs in
  their own R as before.

Measured 2026-12-11 on the owner's 24-core laptop (a trial page, not yet in RCraft):

| R helpers | 2,000 bootstrap `lm` refits | Against desktop R (0.9 s) |
|---|---|---|
| 1 (today) | 3.3 s | 3.7× slower |
| 2 | 1.6 to 1.8 s | 1.9× slower |
| 4 | 0.85 to 0.93 s | about the same |
| 8 | 0.55 to 0.67 s | faster |

Each helper starts in 0.45 to 0.85 s, because webR's files are already loaded, and uses about
70 MB (8 added about 560 MB, all given back when they closed). Copying a large data frame into
each helper takes time, so a job with big data uses fewer helpers. The same pool can later speed
up desktop RCraft with extra R processes.

**Features.** Everything that is R or Rust works the same: the dialogs and catalog, the Command
window, scripts, History, Results with linked output and explanation cards, model checks, Compare
models, the Visualizations shelf, the data view and editor, Stata mode and the do-file window,
Plan my analysis, practice data, Find data, R help, RCraft's own PDF manuals, Word and APA tables,
and graphs as PNG, SVG and PDF. Files come in by upload and go out as downloads; projects,
scripts and settings are kept in the browser's own storage, with a project download as one .zip.

**What a browser cannot do, and the closest equivalent:**

| Cannot | Closest equivalent |
|---|---|
| Data larger than R's 4 GB in a browser (often less) | a warning before import, pointing to the desktop app |
| Work in a folder on the disk | the project kept in the browser, plus .zip download and upload; on Chrome and Edge, a real folder through the browser's folder access |
| Quarto and R Markdown reports (they need programs on the computer) | RCraft's own Word, HTML and PDF reports; the .qmd as a download |
| Feather files (no arrow for webR) | Parquet, CSV, Excel or Stata files; the dialog says why |
| Packages from GitHub source, older versions, dated snapshots | webR's repository and r-universe; a dialog whose package has no browser build is marked "desktop only" with the reason |
| Copying a picture, in browsers that do not allow it | a PNG download |
| R reading websites that block browser requests | upload the file instead; the message says so |

## 4. Staying in step

- **One codebase.** `apps/rcraft-desktop` and `apps/web` are two thin shells over the same crates.
- **A small seam.** What differs sits behind two traits: `RSession` in `engine` (desktop: today's
  child process; browser: a new `rweb` crate for webR) and `Platform` in `ui-egui` (file pick and
  save, clipboard, links, storage). The 46 places found above move behind them.
- **`cargo xtask platform`** fails when window, engine or catalog code calls threads, the clock,
  files, processes or native dialogs directly. A desktop-only call cannot slip in, so the crash
  list above cannot grow.
- **`cargo xtask parity`** writes `docs/web-parity.md` (like `docs/coverage.md`): one row per menu
  item, window and catalog entry, marked same, limited (with its equivalent) or desktop only (with
  why). It fails when a row is missing or a "same" turns "limited" without a reason.
- **A required "web" CI job** on every PR, beside windows, macos and ubuntu: the browser build,
  the size limit, and a headless-browser test that runs a model, a plot, an import and a Stata
  line. Weekly, and on catalog PRs, the R-verified entries are rerun in webR against desktop R.
- **Released together:** one release tag builds the desktop downloads and the site, with the same
  version shown in both.
- **Later features:** most are window, engine or catalog code and land in both at once. One that
  touches files or the OS adds its browser side in the same PR.

## 5. Privacy and hosting

The site only serves files; there is no RCraft server, account, cookie or analytics. R, the
data and the results stay in the user's browser; an "upload" only reads a file into the tab.
The host sees the usual request log of any website.

Hosting decides whether Stop can interrupt R. **Recommended: a host that sends the two headers**
(Cloudflare Pages or Netlify, both free), so Stop works as on desktop. GitHub Pages cannot send
them: there, webR switches itself to the plain channel, and Stop could only restart R. If the
headers ever go missing, the site still starts.

**Decided 2026-12-21 (the owner's words: "i want rcraftweb hosted on git with other websites"; Private
repo, unlisted page).** GitHub's free plan refuses Pages on a private repository, so on 2026-12-22 the owner chose a
public repository with an unlisted page. The site is a separate repository of the owner's, served by GitHub Pages from
`main` like the owner's other web apps, and linked nowhere (its name and address are kept out of this public
repository, so the page stays unlisted; `cargo xtask web-publish` reads the repository from `RCRAFT_WEB_REPO`). Stop works there through a small MIT service
worker (`assets/web/coi-serviceworker.js`, unmodified from gzuidhof/coi-serviceworker, licence beside it)
that adds the two headers in the visitor's own browser (P8.5.15). webR is not copied into the repository:
the page loads 0.6.1 from webR's own public site, `webr.r-wasm.org/v0.6.1/`, which sends the CORS and
cross-origin headers a page needs (`cargo xtask web --remote-webr`). `cargo xtask web-publish <release-tag>`
builds and pushes it. If that site ever stops serving 0.6.1, the fallback is to copy webR's files in
(`cargo xtask web` without the flag), with R's and webR's notices and a source link beside them.

`docs/network.md` then gets a **Browser edition** section, in its own commit when the site
exists: the site itself; `repo.r-wasm.org` and r-universe only when the user opens Packages or
says yes to an install; links that open a new tab only on a click. Rows a browser cannot use
(portable R, CRAN archive, snapshots, GitHub installs) are marked desktop only.

## 6. Phases, gates and estimates

The pace: in the last week (PRs #104 to #128) the project merged about four PRs a day across its
threads; one working session usually ends in one PR. Estimates are for **one thread**. Each phase
ends at a gate: its targets from section 2 are measured, and **a missed target stops the work
and comes back to the owner** rather than rolling on.

| Phase | Done at its gate | Sessions | Working days | Risk left |
|---|---|---|---|---|
| **0. Unknowns measured** | done today (section 1) | 0 | 0 | none |
| **1. Gate 1: R in the browser** | the RCraft window runs `summary(lm(mpg ~ wt, mtcars))` through webR, with the same output as desktop R. Measured: load times, model speed, the 27 packages against webR's repository, which packages webR brings with R, numbers against desktop R on a sample. **Stop rule:** if the console route needs webR's in-page objects or handwritten JavaScript, or a speed target is missed by more than 2×, stop and report | 3 to 4 | 2 to 3 | low: the window is proven; this tests the R link |
| **2. Seam, guards and CI** | `RSession` and `Platform`; the 46 places and the 38 crash spots behind them; desktop unchanged; `xtask platform`; the web CI job with the size limit | 3 to 5 | 2 to 3 | low: every place is already listed |
| **3. Files, data, storage** | uploads, downloads, browser storage with autosave, projects as .zip, Use my file, data view and editor; "nothing lost" target met | 4 to 6 | 3 to 4 | medium: 25 file dialogs become two-step (pick now, answer on the next frame) |
| **4. Graphs and exports** | graphs, Plot builder, Visualizations shelf, PNG/SVG/PDF, picture copy, Word and APA tables, PDF manuals | 3 to 4 | 2 to 3 | low |
| **5. Packages and Help** | Packages window on webR's repository and r-universe, install on a yes; R help; "desktop only" marks | 3 to 4 | 2 to 3 | low once Gate 1 has the package list |
| **5a. R helpers** (done 2026-12-19, PRs #202 to #204) | one helper for background questions (a typed command is never refused); the pool for bootstraps and for the regression-coefficient permutation test, started on first use, one fewer than the cores, at most 8; results the same for any number of helpers; the bootstrap within 2× desktop R (1.4× measured). The other permutation statistics are answered a block of shuffles at a time on one R (at or under desktop's time for means and medians, about 2× for correlation and strata). Cross-validation (glmnet, under a second on desktop) and simulations stay on one R, which measured 2 to 5× desktop; a `parallel` back end for hand-written parallel code was judged not worth building. Measure on a quiet computer: the first figures here were taken under load and were wrong | 2 to 3 | 1 to 2 | low: measured on a trial page (section 3) |
| **5b. asdoc and the Feedback menu** (owner yes 2026-12-18) | built only after the desktop versions land, since both are shared code. Stata mode's asdoc tables (clean-room, from asdocx's public pages only) save as browser downloads. The Feedback menu (after Help) collects every feedback note into one list to review, edit or delete; Submit downloads the list for the Craft comments review and opens a pre-filled email (email can be turned off; the address is a setting, never in the code). The GitHub-issue Submit is on hold | 1 to 2 | 1 | low: the browser adds only its downloads and a check |
| **6. Parity, speed and reliability pass** | every menu, dialog and window walked in the browser; `xtask parity` and `docs/web-parity.md`; every section 2 target met | 6 to 8 | 4 to 5 | medium: slow fits or a package gap found late |
| **7. Site and release** (built 2026-12-21, P8.5.15: public site repository, unlisted page, GitHub Pages, header helper; see section 5) | the site live with the two headers; deploy from the release tag; `docs/network.md`; the owner opens it and runs a command (P8.5's "done") | 2 to 3 | 1 to 2 | the host needs the owner's account |
| **Total** | | **27 to 39** | **18 to 26, about 3½ to 5 weeks** | |

## 7. Decisions for the owner

1. Go for Gate 1, or keep P8.5 on hold. Gate 1 needs a yes to download webR's release files (from
   GitHub) and to read webR's package list.
2. The targets in section 2: keep, tighten or loosen.
3. The host: one with the two headers (Stop interrupts) or GitHub Pages (Stop restarts R).
4. Noto Sans Mono for code, in the browser only or on desktop too.
5. Separately, and useful even without a go: a small PR that adds the browser build check to CI
   and fixes `rhost` so it builds for the browser again (about one session), so the work measured
   today cannot quietly break again.
