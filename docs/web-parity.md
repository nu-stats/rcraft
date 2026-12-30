# What the browser edition does, next to the desktop app

Each row says whether a feature works the same in the browser edition, works with a limit (and
what to do instead), or is desktop only (and why).

The file has two kinds of part. The tables up to "Big files, measured" are written by hand, one
topic at a time, with what was checked in the browser. The last part, "Every menu item, window and
dialog", is written by `cargo xtask parity` from the window's own source and the catalog (one row for
every menu item, window, pane and dialog); ci fails when it is out of date, or when a menu item or
window has no row, or a "limited" or "desktop only" row has no reason (`xtask/src/parity.rs`).

**Same** means the same R code runs and gives the same result. In the browser, R packages come
from webR's own package site the first time a file needs them (the "needs the R package" card
installs them) and are kept in the browser's storage for the next visit, put back before anything asks for them (a private window keeps nothing). Packages built for another R (webR updated) are not put back.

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
| A dialog that needs a package webR lacks (Feather needs `arrow`; Bayesian models need `rstanarm`; the glmmTMB mixed model needs a newer `TMB` than webR has) | the dialog offers to install it | the dialog shows "Desktop only" and the reason; Run stays off | Desktop only | The list is `NO_BROWSER_BUILD` in `crates/catalog/src/lib.rs`; a test keeps it in step with the dialogs |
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
| Permutation test (the dialog, 50,000 shuffles by default) | one R | the same shuffles from the same seed, worked out a block at a time (means, medians, correlation) or by the helpers (a regression coefficient) | Same results, faster | The p-value, the statistic and the seed afterwards are desktop's; the replicates are identical for medians, correlation and coefficient and within 1e-13 for means. 300 rows, 50,000 shuffles, 4 helpers: desktop R 1.9 s (means), 5.3 s (medians), 2.7 s (correlation), 3.7 s (coefficient), 3.7 s (means within 4 strata); the browser before 9.9, 33.4, 32.6, 26.4 and 27.9 s; now 1.6, 2.3, 4.7, 5.2 and 5.3 s. Only the loops and statistics the dialog writes are recognized; a permutation loop you write yourself runs in the one R as before |
| Cross-validation (tidymodels `tune_grid`), simulations | one R | one R | Same results, slower | A simulation draws inside the work, so sharing it would give draws other than desktop's (for the owner to decide); nothing RCraft writes uses `parallel`, so a pool of helpers would not speed it up. Measured on one quiet machine, desktop R 4.4.3 / browser on one R: 20,000 draws of a t statistic 0.25 / 1.1 s; 2,000 `lm` fits 0.75 / 2.3 s; 1,000 `glm` fits 0.97 / 2.2 s; 1,000 shuffles with `aov` in your own loop 0.80 / 2.3 s (2 to 5 times). Cross-validation (glmnet, 10 penalties, once the tidymodels packages are in): 5 folds 0.27 / 1.5 s, 10 folds 0.57 / 2.7 s (about 5 times, a few seconds) |
| Stata mode `permute` and `simulate` | one R | one R | Same | The translated commands run in a loop that carries state between rounds; not shared |
| Stata mode, the first command (`sum`, `regress`, ...) | the tidyverse packages are in the R installation | R in the browser starts without `dplyr`, which the Stata helpers use; the first Stata line stops with "The R package dplyr is not installed" and a card with "Install dplyr and run again" (one click: it downloads dplyr and what it needs from webR's package site, then sends the same Stata line again) | Same after one click, once per browser | Nothing is downloaded until the button is pressed. The packages are kept in the browser's storage and put back at the next visit (a Results line says so); a Stata line of several commands, or one that was not translated, gets "Install dplyr" only. Checked in the browser: `sum mpg` on `mtcars` gave the table after the one click |
| Cross-origin isolation | not needed | needed (the page waits for R at its console while the helpers work); without it everything runs in the one R | Same | The page address `?helpers=N` sets the number of helpers (0 to 8), for trying the pool out |

## Projects, settings and the Help window

| What | Desktop | Browser | Status | Notes |
|---|---|---|---|---|
| File > Save project, Open project | a folder with the project file, script, log, saved objects, package list and plan | the same files in one `.zip`, downloaded and chosen back | Same | Open asks for a zip; a project folder zipped by hand opens too. A script with unsaved changes asks first (Save, Don't save, Cancel), as on the desktop |
| Kept workspace (data and objects) | none | R saves every object after commands; the bytes are kept in the browser's database and offered back with the script | Browser only | Up to 400 MB; the Results pane's past text is not kept (rerun the script). Needs a browser that allows storage |
| Preferences (Edit > Preferences) | a file in RCraft's own folder | the browser's own storage for the page (`localStorage`) | Same | Kept between visits on the same computer and browser; clearing the site's data or a private window forgets them |
| Autosave and restore (script, plan) | none: the desktop asks before closing a script that is not saved | the script and plan are kept in the browser's storage two seconds after a change; the next visit offers to restore them | Browser only | Data frames and results are not kept yet; run the script again. Needs a browser that allows storage (not a private window) |
| Help window: Save as PDF (the manual, a volume, a package's reference manual) | the system's save dialog; fonts compiled in | nothing yet; the four PDF fonts are fetched from the site's own `fonts/` folder on the first ask, then kept | Same | The PDF is made in the page and downloaded. The first press fetches the fonts ("Preparing the PDF…"), then it saves by itself; one press is enough. The program is 0.8 MB smaller compressed. The whole manual and each volume fetch the manual's pictures first ("Fetching the manual's pictures…"); checked in the browser: the whole manual saved as `RCraft-manual.pdf`, 673 pages, 7.1 MB, all 26 pictures in it; one volume ([U]) saved as `RCraft-manual-U.pdf`, 93 pages, 5.5 MB, 23 pictures, with one press |
| R stops by itself (`q()`, a crash, a worker the browser ended) | R's process ends; the status bar said "R stopped. Session > Restart R" and nothing ran until a click | webR cannot end its process, so `q()` leaves R stuck in the middle of quitting; a worker can also vanish without a word | Same | Now on both: RCraft starts a new R by itself, says so in Results ("R has stopped", then "RCraft started a new R by itself"; script, results and history are kept, the objects are gone). In the browser `q()` and `quit()` are replaced in R's start-up (a `QUIT` frame; the page ends the worker), Stop ends a worker that does not answer after 10 s, and a command R has not begun after 60 s ends it too. At most three restarts a minute; an R that keeps stopping stays stopped with "R keeps stopping" |
| Quotes and `detectCores()` | R on Windows prints straight quotes; `detectCores()` asks the system | webR's R printed curly quotes, and `detectCores()` gave NA (so `mclapply(mc.cores = detectCores())` stopped) | Same | The browser's R is set to straight quotes (as the Windows desktop) and answers `detectCores()` from the browser's thread count. A Mac or Linux desktop prints curly quotes, which the browser does not |

## Stata mode: asdoc documents (Phase 5b)

| What | Desktop | Browser | Status | Notes |
|---|---|---|---|---|
| `asdoc` and `asdocx` writing a Word, Rich Text, Excel, HTML, LaTeX or Markdown file (P2C.17a) | R writes the file where `save()` says (or `myfile.docx` in R's folder) | the same R code writes it in R's own files; no package is fetched | Same | Checked in the browser: all nine expected files of `stata_asdoc/text.do` (`.docx`, `.xlsx`, `.rtf`, `.html`, `.tex`, `.md`), each downloaded and compared by SHA-256 with the file the desktop test expects: every one equal, byte for byte |
| The `Click to Open File:  name` line | the name is a link that opens the file with the program the computer uses for it | the name is a link that downloads the newest copy of the file from R's own files, under that name | Limited | A browser cannot open a file in Word, so it downloads it; the file is read at the click, so a download after more `asdoc` lines has all of them. A file that is gone (erased, or a visit that did not keep it) says "name is not there any more. Run the asdoc line again to write it." Checked in the browser with the nine files and with an erased one. The same link in the do-file window's detail of a line (File > Run do-file) downloads too |
| The document after the page is closed or reloaded, or a project is opened | the file stays on the disk | R's files start empty on every visit, so the documents asdoc keeps in R's workspace (which the kept workspace and the project zip already save) are written again, where their file is missing, once the workspace is loaded | Limited | Checked in the browser: reload, Restore, then the links gave the same bytes as before the reload; and Save project, reload, Start fresh, Open project with that zip (a Stata-mode project, which has `script.do` in it), then the links gave the same bytes again (P2C.17w2b; before it the browser took that zip for a folder with a do-file and said "script.do is not a zip"). A document of a file the user erased comes back too, as the page cannot tell an erased file from one a new visit never had. The tables and pictures of later asdoc phases (P2C.17b, c and after) are checked in the browser in their own phases |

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

<!-- parity:begin: written by `cargo xtask parity`, edit xtask/src/parity.rs -->

## Every menu item, window and dialog

Written by `cargo xtask parity` (ci checks that it is current). **Same**: the same code runs and gives the same result. **Limited**: it works, with the limit and the equivalent given. **Desktop only**: the browser cannot do it, and says so with the reason.

| | Same | Limited | Desktop only |
|---|---:|---:|---:|
| Menu items (40) | 18 | 16 | 6 |
| Windows (13) | 7 | 5 | 1 |
| Panes (8) | 5 | 3 | 0 |
| Dialogs (142) | 135 | 1 | 6 |

### Menu items

| Menu item | Status | In the browser |
|---|---|---|
| File > Use my file… | Limited | Pick a file and answer the questions on the next step (a browser cannot open a file by itself). Feather needs `arrow`, which webR lacks; a packed file over 64 MB must be unpacked first. See "Opening data files" |
| File > Example data… | Same |  |
| File > Practice data… | Same |  |
| File > Run do-file… | Limited | Pick the do-file and the files it reads together, or a folder or a zip. A data file over 64 MB inside a folder is not found beside the do-file |
| File > Open a folder… | Limited | Browser only: a folder cannot be looked into, so its files are all given to R, keeping their layout, and its do-file opens |
| File > Open script… | Limited | Pick a file; it is read into the Script pane |
| File > Save script | Limited | Downloads a fresh copy under the script's name (`script.R` if new): a browser cannot ask where to save |
| File > Save script as… | Limited | Downloads under the name typed |
| File > Save session as… | Limited | Downloads the R script, Quarto or R Markdown file |
| File > Open project… | Same | A project is one `.zip` in the browser; a folder zipped by hand opens too |
| File > Open recent project | Desktop only | Projects are not folders in a browser, so there is no list of them; open the `.zip` again. The item is not shown |
| File > Save project… | Same | Downloads one `.zip` with the project's script, objects, log, package list and plan |
| File > Save session as Quarto project… | Same | Downloads one `.zip` with `_quarto.yml` and the document |
| File > Quit | Desktop only | A page cannot close itself; close the tab. The item is not shown |
| Edit > Clear results | Same |  |
| Edit > Copy session log | Limited | Needs the browser to allow the clipboard; if it refuses, the text is selected so it can be copied by hand |
| Edit > Copy session as script | Limited | Same as Copy session log |
| Edit > Preferences… | Limited | Kept in the browser's storage for the page. The package snapshot row (a dated CRAN snapshot) is not shown, since webR has none |
| Edit > Accent | Same |  |
| Edit > Appearance | Same |  |
| Statistics > Plan my analysis… | Same | The plan is worked out in the page; nothing is sent |
| Graphs > Export plot… | Limited | Downloads the PNG, SVG or PDF |
| Packages > Find and install… | Limited | Searches webR's own list (names and versions, no titles), fetched when the user presses Download; install asks first |
| Packages > Installed packages… | Limited | Lists what webR's R has, with what this page installed. There is no Update all: each visit fetches a package fresh from webR's site |
| Packages > Project package list… | Limited | Kept in the project's `.zip`; installs come from webR's package site, and last until the page is closed or reloaded |
| Packages > Packages from another R version… | Desktop only | A browser has one R, so there is no other version to copy from |
| Packages > Plugins… | Desktop only | A plugin is a `.toml` file in a folder of RCraft's own, which a page does not have. The item is not shown. On hold: keeping plugins in the browser's storage |
| Packages > Reload plugins | Desktop only | As Plugins. The item is not shown |
| Session > Stop the running command | Same | Interrupts R as on desktop when the host sends the two cross-origin headers; without them it restarts R |
| Session > Restart R | Same | Starts a fresh R in a new worker; objects kept in the browser's storage are offered back |
| Session > Working folder… | Desktop only | R in a browser has one folder of its own (`/home/web_user`). The item is not shown, and the folder in the status bar is not clickable |
| Session > New R session | Same | Each session is its own copy of webR (about 70 MB each) |
| Session > Rename this session… | Same |  |
| Session > Close this session… | Same |  |
| Help > RCraft manual | Same | The pictures are fetched from the site the first time a page shows one |
| Help > Search R help… | Same | The help pages of webR's R |
| Help > Vignettes and package manuals… | Same | Package manuals are saved as PDF in the page |
| Help > Find data… | Limited | Links open in a new tab, only on a click |
| Help > Stata and R: what differs… | Same |  |
| Help > Feedback and ideas… | Limited | Notes are kept in this browser, for this page only (clearing the site's data forgets them); Copy all puts them on the clipboard |

### Windows

| Window | Status | In the browser |
|---|---|---|
| Restore your last session? | Same | Browser only: offered after a reload or a closed tab, from the browser's storage |
| Save the script? | Same |  |
| Close session | Same |  |
| Rename session | Same |  |
| Feedback and ideas | Limited | Notes are kept in this browser; see the menu row |
| Help | Same | The manual, R help and package manuals; Save as PDF is made in the page |
| Use my file | Limited | Two steps: pick the file, then answer. See "Opening data files" |
| Packages | Limited | Four tabs and a task-views card: Find, Installed, Project list and Other sources; Task views, Bioconductor, GitHub and "From another R" say desktop only, with why |
| Plan my analysis | Same |  |
| Plugins | Desktop only | See the menu row. Not reachable in the browser |
| Numbers in Results | Same | Asked on a first visit |
| Preferences | Limited | See the menu row |
| Find data | Limited | Links open in a new tab, only on a click |

### Panes

| Pane | Status | In the browser |
|---|---|---|
| Dialogs (one for every catalog entry) | Same | One window code and one list of dialogs serve both editions; a dialog that needs a package webR lacks says desktop only (the dialog table below) |
| Script pane, Command window, History | Same | Stata mode and Tab completion included |
| Variables and Objects tabs | Same |  |
| Data tab (the data view and editor) | Limited | Same table, with R's memory for the whole table at about 4 times its size in the page; above 300 MB a table stays in R and the view says so |
| Results pane, model cards, the Visualizations shelf, Compare models | Same |  |
| Graph tab | Limited | Save, Export and Copy download or use the clipboard; see "Results" |
| Run do-file window | Limited | Same window; the files it reads come in with it (several files, a folder or a zip) |
| Stata mode (translator and corpus) | Same | Runs through R; the first Stata line asks for `dplyr` once per page |

### Dialogs

One row for every dialog of the catalog. A dialog is **Desktop only** when every style it can write needs an R package webR has no build of (`NO_BROWSER_BUILD` in `crates/catalog/src/lib.rs`), and **Limited** when only some styles do.

| Dialog | Status | In the browser |
|---|---|---|
| Data > Combine > Aggregate | Same |  |
| Data > Combine > Append | Same |  |
| Data > Combine > Join | Same |  |
| Data > Convert type | Same |  |
| Data > Date > Date part | Same |  |
| Data > Date > Text to date | Same |  |
| Data > Factor > Combine levels | Same |  |
| Data > Factor > Reference level | Same |  |
| Data > Factor > Reorder levels | Same |  |
| Data > Filter rows | Same |  |
| Data > Labelled to factor | Same |  |
| Data > New variable | Same |  |
| Data > Recode variable | Same |  |
| Data > Rename variable | Same |  |
| Data > Reshape > Long to wide | Same |  |
| Data > Reshape > Wide to long | Same |  |
| Data > Rows > Drop missing values | Same |  |
| Data > Rows > Duplicates | Same |  |
| Data > Rows > Random sample | Same |  |
| Data > Sort rows | Same |  |
| Data > Text > Case and spaces | Same |  |
| Data > Text > Extract part | Same |  |
| Data > Text > Find and replace | Same |  |
| Data > Value labels | Same |  |
| Data > Variable label | Same |  |
| File > Example data | Same |  |
| File > Practice data | Same |  |
| File > Save data as > Excel workbook | Same |  |
| File > Save data as > Feather | Desktop only | needs arrow: webR has no build of it, so Feather files cannot be read or written in the browser. Save as Parquet, CSV, Excel or Stata instead, or use the desktop app. |
| File > Save data as > Parquet | Same |  |
| File > Save data as > R data | Same |  |
| File > Save data as > Stata, SPSS or SAS | Same |  |
| File > Save data as > Text file | Same |  |
| File > Save workspace | Same |  |
| Graphs > Export plot | Same |  |
| Graphs > One variable > Bar chart | Same |  |
| Graphs > One variable > Box plot | Same |  |
| Graphs > One variable > Density plot | Same |  |
| Graphs > One variable > Histogram | Same |  |
| Graphs > One variable > Normal Q-Q plot | Same |  |
| Graphs > Plot builder | Same |  |
| Graphs > Several variables > Heatmap | Same |  |
| Graphs > Several variables > Scatter plot matrix | Same |  |
| Graphs > Two variables > Line plot | Same |  |
| Graphs > Two variables > Scatter plot | Same |  |
| Help > Find data | Same |  |
| Objects > Add table to report | Same |  |
| Objects > Export table | Same |  |
| Objects > Model > Average marginal effects | Same |  |
| Objects > Model > Compare Bayesian models (loo) | Desktop only | needs rstanarm: webR has no build of it (it needs a C++ compiler and a large runtime), so Bayesian models of this kind run only in the desktop app. |
| Objects > Model > Compare models | Same |  |
| Objects > Model > Custom contrasts | Same |  |
| Objects > Model > Diagnostic plots | Same |  |
| Objects > Model > Diagnostics | Same |  |
| Objects > Model > Fit statistics | Same |  |
| Objects > Model > Forecast | Same |  |
| Objects > Model > Intraclass correlation | Same |  |
| Objects > Model > Model table | Same |  |
| Objects > Model > Posterior predictions | Desktop only | needs rstanarm: webR has no build of it (it needs a C++ compiler and a large runtime), so Bayesian models of this kind run only in the desktop app. |
| Objects > Model > Predicted values and residuals | Same |  |
| Objects > Model > Robust standard errors | Same |  |
| Objects > Model > Sums of squares (Type II/III) | Same |  |
| Objects > Model > Test terms | Same |  |
| Objects > Model > Trace plots and predictive checks | Desktop only | needs rstanarm: webR has no build of it (it needs a C++ compiler and a large runtime), so Bayesian models of this kind run only in the desktop app. |
| Objects > Remove | Same |  |
| Objects > Rename | Same |  |
| Objects > Save | Same |  |
| Reports > Add plot to report | Same |  |
| Reports > Add text to report | Same |  |
| Reports > Clear report | Same |  |
| Reports > Report contents | Same |  |
| Reports > Save report | Same |  |
| Statistics > Bayesian regression | Desktop only | needs rstanarm: webR has no build of it (it needs a C++ compiler and a large runtime), so Bayesian models of this kind run only in the desktop app. |
| Statistics > Descriptives > Correlation | Same |  |
| Statistics > Descriptives > Cross-tabulation | Same |  |
| Statistics > Descriptives > Frequency table | Same |  |
| Statistics > Descriptives > Missing-data patterns | Same |  |
| Statistics > Descriptives > Normality test | Same |  |
| Statistics > Descriptives > Summary statistics | Same |  |
| Statistics > Generalized models > Logistic model | Same |  |
| Statistics > Generalized models > Multinomial model | Same |  |
| Statistics > Generalized models > Negative binomial model | Same |  |
| Statistics > Generalized models > Ordinal model | Same |  |
| Statistics > Generalized models > Poisson model | Same |  |
| Statistics > Instrumental variables > IV probit or tobit | Same |  |
| Statistics > Instrumental variables > Two-stage least squares | Same |  |
| Statistics > Linear models > Factorial ANOVA | Same |  |
| Statistics > Linear models > Linear model | Same |  |
| Statistics > Linear models > One-way ANOVA | Same |  |
| Statistics > Machine learning model | Limited | the choice model = forest does not run in the browser: ranger installs in the browser but stops when it runs (webR's build has no threads for it), so a random forest runs only in the desktop app. The other models here run in the browser. |
| Statistics > Meta-analysis | Same |  |
| Statistics > Multilevel models > Linear mixed model | Same |  |
| Statistics > Multilevel models > Logistic or Poisson mixed model | Same |  |
| Statistics > Multilevel models > Mixed model (glmmTMB) | Desktop only | needs glmmTMB: webR's copy of its helper package TMB is older than glmmTMB needs, so it cannot load in the browser. Use lme4 (Mixed model) instead, or the desktop app. |
| Statistics > Multivariate > Cluster analysis | Same |  |
| Statistics > Multivariate > Discriminant analysis | Same |  |
| Statistics > Multivariate > Factor analysis | Same |  |
| Statistics > Multivariate > Principal components | Same |  |
| Statistics > Multivariate meta-analysis | Same |  |
| Statistics > Panel models > Dynamic panel model (GMM) | Same |  |
| Statistics > Panel models > Fixed-effects count or binary model | Same |  |
| Statistics > Panel models > Fixed-effects regression | Same |  |
| Statistics > Panel models > Hausman test (fixed or random effects) | Same |  |
| Statistics > Panel models > Panel instrumental variables | Same |  |
| Statistics > Panel models > Panel model | Same |  |
| Statistics > Panel models > Panel serial-correlation test | Same |  |
| Statistics > Panel models > Panel unit-root test | Same |  |
| Statistics > Resampling > Bootstrap | Same |  |
| Statistics > Resampling > Permutation test | Same |  |
| Statistics > Selection models > Heckman selection model | Same |  |
| Statistics > Structural equation model | Same |  |
| Statistics > Survey data > Means and totals | Same |  |
| Statistics > Survey data > Proportions and tables | Same |  |
| Statistics > Survey data > Quantiles | Same |  |
| Statistics > Survey data > Ratios | Same |  |
| Statistics > Survey data > Regression | Same |  |
| Statistics > Survival > Competing-risks model | Same |  |
| Statistics > Survival > Cox proportional hazards model | Same |  |
| Statistics > Survival > Kaplan-Meier survival curves | Same |  |
| Statistics > Survival > Log-rank test | Same |  |
| Statistics > Survival > Parametric survival model | Same |  |
| Statistics > Survival > Survival curves from a Cox model | Same |  |
| Statistics > Tests and intervals > Agreement (kappa) | Same |  |
| Statistics > Tests and intervals > Agreement of several raters | Same |  |
| Statistics > Tests and intervals > Exact binomial test | Same |  |
| Statistics > Tests and intervals > Fisher's exact test | Same |  |
| Statistics > Tests and intervals > Kruskal-Wallis test | Same |  |
| Statistics > Tests and intervals > Mann-Whitney test | Same |  |
| Statistics > Tests and intervals > One-sample t-test | Same |  |
| Statistics > Tests and intervals > Paired t-test | Same |  |
| Statistics > Tests and intervals > Reliability (intraclass correlation) | Same |  |
| Statistics > Tests and intervals > Test of proportions | Same |  |
| Statistics > Tests and intervals > Two-sample t-test | Same |  |
| Statistics > Tests and intervals > Variance test | Same |  |
| Statistics > Tests and intervals > Wilcoxon signed-rank test | Same |  |
| Statistics > Time series > ARIMA model | Same |  |
| Statistics > Time series > Autocorrelations | Same |  |
| Statistics > Time series > Exponential smoothing | Same |  |
| Statistics > Time series > Time-series plot | Same |  |
| Statistics > Time series > Unit-root test | Same |  |
| Statistics > Time series > Vector autoregression | Same |  |
| Statistics > Treatment effects > Treatment effects | Same |  |

<!-- parity:end -->
