# Plan: a Stata-style RCraft manual

Written 3 Dec 2026, from `main` at c2eaa59. The owner asked for "a pdf manual similar to stata, organized and comprehensive".

## 1. In brief

- **Today:** the RCraft manual is a 10-chapter guide of about 430 lines (`docs/manual/*.md`). RCraft's own PDF writer (P2A.10) already gives it contents, bookmarks, an index and embedded fonts.
- **The goal:** a set of volumes laid out like Stata's: a Getting Started guide, a User's Guide, and reference volumes with **one entry for every dialog** (about 156), plus one shared index.
- **Size:** about **58 hours**, or 12 working days for one thread. After the first 8 hours, every dialog already has an entry; the rest of the time adds prose.
- **Licensing:** Stata's manuals are used only as a model for how the volumes are organized. No text is copied. Methods sections are written in RCraft's own words, from `plan/stata/*.md` (clean-room notes) and the R packages' own documentation.

## 2. The volumes

The volume codes are suggestions. The owner picks the final names (decision 1).

| Volume | What it holds | Entries |
|---|---|---|
| **[GS] Getting Started** | Install, R on first run, a first session from opening data to a saved report | Chapters |
| **[U] User's Guide** | The windows, data frames and labels, the Script and Command windows, the R code each dialog shows, Stata mode and do-files, projects, reports, packages, settings, troubleshooting | Chapters |
| **[D] Data** | Data menu and File menu dialogs | ~36 |
| **[R] Statistics** | Summaries, tests, linear and generalized models, model comparison, postestimation (margins, contrasts, diagnostics) | ~45 |
| **[XT] Panel** | Fixed and random effects, Hausman, GMM, panel IV, unit-root and serial-correlation tests | 8 |
| **[ST] Survival** | Kaplan-Meier, log-rank, Cox, competing risks, parametric survival | 6 |
| **[SVY] Survey** | Means, proportions, ratios, quantiles, regression | 5 |
| **[ME] Multilevel** | lme4 and glmmTMB mixed models, ICC | 4 |
| **[TS] Time series** | ARIMA, autocorrelations, unit roots, smoothing, VAR, forecast, plots | 7 |
| **[MV] Multivariate** | PCA, factor, cluster, discriminant | 4 |
| **[CI] Causal and selection** | 2SLS, IV probit/tobit, Heckman, treatment effects | 4 |
| **[SEM] SEM and meta-analysis** | lavaan SEM, meta-analysis, multivariate meta-analysis | 3 |
| **[BAYES] Bayesian, resampling, ML** | Bayesian regression and checks, bootstrap, permutation, machine learning | 7 |
| **[G] Graphs** | Every graph dialog and the Plot builder | 11 |
| **[SM] Stata mode** | Each Stata command RCraft accepts, the R it runs and where it differs from Stata | One per command (from `statatr`) |
| **[RPT] Reports and packages** | Reports, Packages and Help menus | ~18 |
| **Index** | One index and glossary across every volume | — |

## 3. What one entry looks like

Each reference entry follows the same order, as Stata's do:

1. **Title** and one line on what it does
2. **Menu:** for example, `Statistics > Panel > Fixed-effects regression`
3. **Description**
4. **Options:** every control in the dialog and what it does
5. **R code:** the code the dialog writes, and the packages it needs
6. **Stata equivalent:** the Stata command Stata mode maps to it
7. **Remarks and examples:** a worked example on an example data set, with the real R output
8. **Results kept:** the objects it creates and what `estat`/postestimation can use
9. **Methods and formulas**
10. **References**
11. **Also see:** related entries, as links

**Generated from the code** (items 2, 3, 4, 5, 6, 8 and 11) comes from each dialog's spec and `rcodegen::dialog_help`, so it can't drift. A test fails when a dialog has no entry.

**Written by hand** (items 7, 9 and 10) goes in `docs/manual/ref/<slug>.md`, one file per dialog.

**Example output:** a new `cargo xtask manual-examples` runs each example through R (driven as a separate process, as AGENTS.md requires). It saves the output to `docs/manual/ref/out/<slug>.txt` together with a hash of the code. A test fails when that saved output is out of date, so building the manual never needs R installed.

The same pages show in the in-app Help window, so there is one source for both.

## 4. The work, in phases

| Phase | Work | Hours |
|---|---|---|
| 1. Structure | Volumes, generated entries for all ~156 dialogs and the Stata-mode commands. PDF writer additions: volume title pages, running heads (volume and entry), cross-reference links, "Also see", two-column index, one combined PDF with a bookmark per volume plus one PDF per volume | 8 |
| 2. Guides | Rewrite [GS] and [U] at full length, with screenshots | 6 |
| 3. Reference prose | Remarks and examples, methods, references: about 15 minutes an entry. Done one volume at a time, the most-used first: [R], [D], [G], then the rest | 40 |
| 4. Example output | `cargo xtask manual-examples` and its freshness test | 2 |
| 5. Owner's read | The owner reads it, and one PR fixes what they mark | 2 + owner |
| **Total** | | **~58** |

Each phase is its own PR. Phase 3 is one PR per volume.

**Expected length:** about 400 to 600 pages in all.

## 5. How it fits the roadmap

- **New task:** this becomes **P2A.11**, with a work order in `plan/work-orders/P2A.11.md` and a line in `plan/progress.txt`. Adding a task raises the total to 109, so the figure moves from 105.5/108 (97.7%) to 105.5/109 (96.8%).
- **P8.4 (the owner reads the current manual):**
  - **Option A (suggested):** the owner reads the current short manual now. P8.4 turns `done` and 98% lands on time (106/109 = 97.2% once P2A.11 is added; 106/108 = 98.1% if P2A.11 is added after the 5 Dec count). The new manual then gets its own read in phase 5.
  - **Option B:** hold P8.4 open until phase 5. 98% then waits for the new manual, about 12 working days.
- **P8.2 (installers):** independent of this work. It touches no manual files, so it can run before, after or alongside.

## 6. Decisions for the owner

1. **Volume names and codes:** keep Stata's style (`[D]`, `[R]`, `[XT]`...) or use RCraft's own.
2. **P8.4:** option A or B (section 5).
3. **PDF files:** one combined PDF with a bookmark per volume plus one PDF per volume (suggested), or only the combined one.
4. **Methods depth:** formulas written out (suggested; like Stata's) or a plain-words summary with references.
