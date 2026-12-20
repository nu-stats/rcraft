| File > Save project, Open project | a folder with the project file, script, log, saved objects, package list and plan | the same files in one `.zip`, downloaded and chosen back | Same | Open asks for a zip; a project folder zipped by hand opens too. A script with unsaved changes asks first (Save, Don't save, Cancel), as on the desktop |
| Kept workspace (data and objects) | none | R saves every object after commands; the bytes are kept in the browser's database and offered back with the script | Browser only | Up to 400 MB; the Results pane's past text is not kept (rerun the script). Needs a browser that allows storage |
| Preferences (Edit > Preferences) | a file in RCraft's own folder | the browser's own storage for the page (`localStorage`) | Same | Kept between visits on the same computer and browser; clearing the site's data or a private window forgets them |
| Autosave and restore (script, plan) | none: the desktop asks before closing a script that is not saved | the script and plan are kept in the browser's storage two seconds after a change; the next visit offers to restore them | Browser only | Data frames and results are not kept yet; run the script again. Needs a browser that allows storage (not a private window) |
| Help window: Save as PDF (the manual, a volume, a package's reference manual) | the system's save dialog; fonts compiled in | nothing yet; the four PDF fonts are fetched from the site's own `fonts/` folder on the first ask, then kept | Same | The PDF is made in the page and downloaded. The first press fetches the fonts ("Preparing the PDF…"), then it saves by itself; one press is enough. The program is 0.8 MB smaller compressed. The whole manual and each volume fetch the manual's pictures first ("Fetching the manual's pictures…"); checked in the browser: the whole manual saved as `RCraft-manual.pdf`, 673 pages, 7.1 MB, all 26 pictures in it; one volume ([U]) saved as `RCraft-manual-U.pdf`, 93 pages, 5.5 MB, 23 pictures, with one press |
# What the browser edition does, next to the desktop app

Each row says whether a feature works the same in the browser edition, works with a limit (and
what to do instead), or is desktop only (and why). The rest of the file, one row per menu item,
window and catalog entry, and the `cargo xtask parity` check that keeps it complete, come with
Phase 6 of `plan/web-edition.md`. This first part covers opening data files (P8.5.3, step 8 of
`plan/web-data-formats.md`).

**Same** means the same R code runs and gives the same result. In the browser, R packages come
from webR's own package site the first time a file needs them (the "needs the R package" card
installs them) and stay until the page is closed or reloaded.

## Opening data files (File > Use my file)

| Format | Desktop | Browser | Status | Notes |
|---|---|---|---|---|
| Text: csv, tsv, txt, tab, dat, psv | base R (`read.csv` family) | same | Same | RCraft guesses the layout from the file's first bytes in both |
| Packed text: gzip, bzip2, xz, zstd, zip, tar and nested | RCraft unpacks, R reads the file inside | same | Limited | The browser unpacks up to 1,000 MB (desktop 4 GB), and does not unpack a packed file over 64 MB: unpack it on the computer first, or use the desktop app |
| 7-Zip, RAR | refused, with why | same | Same | |
| Excel: xlsx, xlsm, xls | `readxl` | same | Same | Sheet list and preview as on desktop |
| Stata dta | `haven` | same | Same | Value and variable labels kept |
| SPSS sav, zsav | `haven` | same | Same | Labels kept |
| SPSS por | `haven` | same | Same | Not tried in the browser: no `.por` file at hand |
| SAS xpt | `haven` | same | Same | |
| SAS sas7bdat, with a format catalogue (sas7bcat) | `haven`; the catalogue is found next to the file | `haven`; the catalogue is given with the file (picked or dropped together, or in the same folder or zip) | Limited | A browser cannot look next to a file. Not tried with a real catalogue |
| R: rds, RData, rda | base R | same | Same | |
| Parquet | `nanoparquet` | same | Same | Flat tables; nested columns are not read (in either edition) |
| Feather, Arrow IPC | `arrow` | none | Desktop only | `arrow` is not on webR's package site. A Rust reader is on hold |
| A do-file and the data it reads | files on the disk | Run do-file… with several files, a whole folder (File > Open a folder…), or a zip of the folder | Limited | In the browser, a data file over 64 MB in the folder is not found beside the do-file. The do-file window offers to install the R packages the do-file needs, from webR's package site |
| Big files | limited by the computer's memory | R runs out near 2 GB: a text table up to about 300 MB opens and shows; at 500 MB R reads it but cannot show it in the Data view | Limited | See "Big files, measured" below. Above 200 MB the dialog notes the browser's limited memory and points to the desktop app; it never refuses |

## Saving data (File > Save data as)

| Format | Desktop | Browser | Status | Notes |
|---|---|---|---|---|
| Text, R data | R writes the file where the user chose | R writes the file in its own files; RCraft hands it to the user as a download under the name typed | Same | Checked in the browser with a csv and an .rds |
| Excel, Stata, SPSS, SAS | same as above | same as above, once the package is installed from webR's package site | Same, not yet tried in the browser | |
| Parquet | `nanoparquet` | same | Same | Saved and read with the same package in both editions |
| Feather | `arrow` | none | Desktop only | Saving uses `arrow`, which is not on webR's package site |
| Any file over 1,000 MB | written | not downloaded, with a message | Limited | |

## Results

| What | Desktop | Browser | Status | Notes |
|---|---|---|---|---|
| Tables R prints (data frames, matrices, model summaries), model cards, Model checks, the Visualizations shelf | R writes each table to a file RCraft reads | the same, in R's own files | Same | Checked with a linear and a logistic model |
| Plots (Graph tab, "Add to Results" from the shelf) | R draws each page as a PNG RCraft reads | the same, in R's own files | Same | Checked with a scatter plot and the shelf's Residuals vs fitted |
| Graph tab: Save as PNG, Export… | the system's save dialog | downloaded (`plot.png`) | Limited | Export checked with PNG, SVG (`plot.svg`) and PDF (`plot.pdf`); the file is the same R code as on the desktop |
| Graph tab: Copy | a picture on the clipboard | the plot's PNG on the browser's clipboard (`image/png`) | Limited | The browser must allow it: it asks for a click on the page, and a refusal shows in red under the plot. Checked with the browser's clipboard call stood in for (this test browser denies clipboard writes): RCraft handed over a valid PNG and showed "Copied to the clipboard as a picture"; the refusal showed the browser's words |
| Copy (a table in Results, and the Copy table button of a model's table) | the table as cells (HTML) with plain text beside it | the same, as `text/html` and `text/plain` on the browser's clipboard; plain text alone if the browser refuses | Limited | Same limit as the plot's Copy. Checked as above: "Copied." with both kinds handed over, and "Copied as text." after a refusal. The shelf cards' own Copy table button copies plain text on both |

## Saving other files

| What | Desktop | Browser | Status | Notes |
|---|---|---|---|---|
| File > Save script, Save script as | the system's save dialog | downloaded under the script's name (`script.R` if new) | Limited | A browser cannot ask where to save; each Save downloads a fresh copy |
| File > Save session as (R, Quarto, R Markdown) | the system's save dialog | downloaded under the session's name | Limited | Same |
| The plan as a pre-registration, the do-file window's R, Quarto and log, the package list, a plug-in export, result tables as CSV | the system's save dialog | the file is downloaded under the suggested name | Same | The browser asks where to put it, by its own rules |
| File > Save session as Quarto project | a folder with `_quarto.yml` and the session's `.qmd` | one `.zip` with the same two files, downloaded | Same | Unpack it, then `quarto render` |
| Visualizations shelf: picture (PNG, PDF), table (Word, CSV) | the system's save dialog; R writes it | R writes it; downloaded under `model.png`, `table.csv` and so on | Limited | Checked with PNG, CSV and Word. The first Word save fetches `flextable` and `officer` (about 35 packages with their dependencies) from webR's package site, a few seconds on a fast line; later saves are at once. The table in the file is the card's table (checked by reading it back). The shelf's PDF uses the same R device as Export plot, which was checked. |
| Objects > Export table (a data frame as Word, web page, rich text, LaTeX, Excel or Markdown) | the system's save dialog; R writes it (`gt`, `openxlsx2`, `flextable`, `officer`) | "Suggest a name", R writes it, downloaded under that name; the four packages are fetched from webR's package site on the first press of the Install button | Same | All six kinds checked in the browser, each downloaded and read back: .docx (14,346 bytes), .html (11,563), .rtf (4,748), .tex (365), .xlsx (5,657; the sheet covers the header and six rows) and .md (189). Same R code as on the desktop |
| Help window: the manual's pictures (screenshots) | compiled into the program | downloaded from the site's own `manual/` folder the first time a page shows one, then kept | Same | The pages show the same pictures; a page shows its picture a moment after opening. The program is 3.9 MB smaller compressed. Saving the manual as a PDF fetches every picture first (the row above) |

## Packages

| What | Desktop | Browser | Status | Notes |
|---|---|---|---|---|
| Packages > Find and install… (find a package, read about it, install) | searches CRAN's list on this computer (about 15 MB, from the mirror), with titles | searches webR's own list, fetched by the page from `repo.r-wasm.org` when the user presses Download (about 1 MB, 24,640 packages): names, versions and what each needs, no titles; kept until the page closes. Install asks "This will install", then webR fetches the browser build | Limited | The tab is called "Find packages". The mirror row, "Older versions" and the build filter are gone (webR has one kind of build). Checked with `praise`: found, installed, loaded |
| Packages: Task views | CRAN's task views | a "Desktop only" card with the reason | Desktop only | CRAN's files cannot be read by a page, and webR has only part of CRAN |
| Packages: Other sources, r-universe | builds from source | looks a universe up in its browser-built list (`<universe>.r-universe.dev/bin/emscripten/contrib/4.6/PACKAGES.gz`) and installs with `webr::install`, after the user says yes | Works (badgen installed from the "jeroen" universe in the browser) | Only packages the universe has built for the browser are shown |
| Packages: Other sources, Bioconductor, GitHub, a file on this computer | builds from source | a "Desktop only" note with the reason | Desktop only | The browser's R cannot build a package from source |
| Packages: From another R | packages kept for another R version | a "Desktop only" card with the reason | Desktop only | A browser has one R |
| A dialog that needs a package webR lacks (Feather needs `arrow`; Bayesian models need `rstanarm`) | the dialog offers to install it | the dialog shows "Desktop only" and the reason; Run stays off | Desktop only | The list is `NO_BROWSER_BUILD` in `spec_dialog.rs`; a test keeps it in step with the dialogs |
| Help > Search R help, `?name` | R's own help pages for the installed packages | the same pages, from webR's R; See also links and Run examples work | Works | Checked with `lm`: 117 pages found, the page opens |

## R helpers (Phase 5a)

The browser runs one R in one Web Worker. RCraft starts more copies of webR, each in a Worker of its
own, so that work which splits cleanly does not wait for the one R. They are started from Rust, never
linked, and hold no files of the user's except the data of the job.

| What | Desktop | Browser | Status | Notes |
|---|---|---|---|---|
| Bootstrap (`boot::boot`, the Bootstrap dialog, a typed `boot::boot(...)`) | one R runs every replicate | the replicates are shared among helpers: one fewer than the computer's cores, at most 8, started the first time a bootstrap is big enough (about 1.5 seconds of work or more) and closed a minute after the last one | Same results, faster | The numbers are those of desktop R for the same seed and the same for any number of helpers: `boot` makes the resampling rows itself and the helpers only run your statistic on them, so estimates, `boot.ci` (percentile, BCa) and the seed are identical. 2,000 `lm` refits, measured in a Chrome-based preview while the computer was busy: desktop R 1.0 s; the browser with one R 3.65 s; 1 helper 3.67 s; 4 helpers 1.38 s (2.2 s the first time, which starts them); 8 helpers 1.75 s. Four or eight helpers are within 2× of desktop here; more helpers did not help on this computer. Each helper takes about 70 MB |
| Bootstrap that cannot be shared (a statistic that uses an object in your workspace, a function or a package the helpers lack, `sim = "parametric"`, weights, `simple = TRUE`, `parallel`) | one R | runs in the one R, exactly as before | Same | Never wrong, only slower. The helper's reason is written to the browser console |
| Warnings raised inside a shared bootstrap's statistic | shown | not shown | Limited | Each helper's R drops them |
| Stop during a shared bootstrap | interrupts R | closes the helpers and ends the command as stopped; the next bootstrap starts them again | Same | Checked: a 30,000-replicate bootstrap stopped, R answered the next command |
| Help > Search R help, package manuals, while a command is running | the question waits for the command | a second R (started the first time a question comes while R is busy) answers, and the question never waits | Browser only | When R is free the user's own R answers, as on desktop. A question the helper cannot answer (a package installed since the page opened) is asked again of the user's R. The workspace list and Data view always come from the user's R |
| Permutation test (the dialog, 50,000 shuffles by default) | one R | the same shuffles from the same seed, worked out a block at a time (means, medians, correlation) or by the helpers (a regression coefficient) | Same results, faster | The p-value, the statistic and the seed afterwards are desktop's; the replicates are identical for correlation and coefficient (and for medians on Windows, Linux and in the browser), and within 1e-13 for means and for medians on Apple-silicon desktops (R's `mean` there has no extended precision). 300 rows, 50,000 shuffles, on a quiet computer, desktop R 4.4.3 / the browser with one R / the browser now (8 helpers where they are used): means 1.9 / 6.3 / 1.4 s; medians 4.4 / 16.7 / 1.8 s; correlation 1.9 / 8.9 / 3.9 s; regression coefficient (one other predictor) 3 to 4 / 7.6 / 3.3 s; means within 4 strata 4.0 / 12.1 / 8.1 s. So one R in the browser takes 2 to 5 times desktop's time on these loops, and the new way is at or under desktop's time for means, medians and the coefficient and about twice it for correlation and strata (each shuffle there is a call of its own, which the browser does slowly). Times from a busy computer overstate the browser by a factor of 2 or more. Only the loops and statistics the dialog writes (inside `local()`) are recognized; a permutation loop you write yourself runs in the one R as before |
| Cross-validation (tidymodels `tune_grid`), simulations | one R | one R | Same results, slower | Cross-validation is under a second on desktop (glmnet), so nothing was needed. A simulation draws inside the work, so sharing it would give draws other than desktop's (for the owner to decide). Measured on one R on a quiet computer, desktop R 4.4.3 / browser: 20,000 draws of a t statistic 0.25 / 1.1 s (4.5 times); 2,000 `lm` fits 0.75 / 2.3 s (3 times); 1,000 `glm` fits 0.97 / 2.2 s (2.2 times); 1,000 shuffles with `aov` in your own loop 0.80 / 2.3 s (2.9 times). So one R in the browser is about 2 to 5 times slower than desktop; the tinier the work in each round, the larger the gap, because each call into R costs more there |
| Stata mode `permute` and `simulate` | one R | one R | Same | The translated commands run in a loop that carries state between rounds; not shared |
| Stata mode, the first command (`sum`, `regress`, ...) | the tidyverse packages are in the R installation | R in the browser starts without `dplyr`, which the Stata helpers use; the first Stata line stops with "The R package dplyr is not installed" and a card with "Install dplyr and run again" (one click: it downloads dplyr and what it needs from webR's package site, then sends the same Stata line again) | Same after one click | Nothing is downloaded until the button is pressed. The package is kept until the page is closed or reloaded, then asked for again; a Stata line of several commands, or one that was not translated, gets "Install dplyr" only. Checked in the browser: `sum mpg` on `mtcars` gave the table after the one click |
| Cross-origin isolation | not needed | needed (the page waits for R at its console while the helpers work); without it everything runs in the one R | Same | The page address `?helpers=N` sets the number of helpers (0 to 8), for trying the pool out |

## Big files, measured

Measured with webR 0.6.1 in Chrome on Windows (see `plan/web-data-formats.md`, sections 10
and 12).

A table of four columns (whole number, two decimals, short text), saved as csv, opened with
File > Use my file and imported, in a fresh page each time:

| File | Rows | Import, with the table in the Data view | R's memory at its peak | R's memory after | RCraft's own memory in the page |
|---|---|---|---|---|---|
| 100 MB | 3.8 million | under 30 seconds | 455 MB | 115 MB | 419 MB |
| 300 MB | 11.2 million | about 2 minutes | 1,262 MB | 332 MB | 1,021 MB |
| 500 MB | 18.3 million | R read it in about 3 minutes, then ran out of memory bringing it to the Data view | 1,858 MB | 497 MB | not reached |

- R in webR ran out near 2 GB, well short of the 4 GB a browser program can have in theory.
- At 500 MB the table stays in R, and R keeps working: commands and models can use it. The Data
  view says so in plain words, and points to the desktop app for very big tables.
- RCraft's own memory in the page holds the table for the Data view: about four times its size
  in R. It is on hold as a later improvement.
- The note in the dialog (above 200 MB: "This is a large file…") stays where it is: below
  300 MB everything worked, and above it the time grows quickly.
