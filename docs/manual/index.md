# RCraft manual

RCraft is a window for R. You click through menus, and RCraft writes the R code, runs it in your own copy of R and shows what came back. The manual comes in volumes, as Stata's do: two guides to read through, then reference volumes with an entry for every dialog and for every Stata command Stata mode runs.

- [Getting started](getting-started): finding R, the panes, your first data file and your first model.
- [The menus](menus): what each menu holds.
- [The Data menu](data-dialogs): changing variables and rows, combining and reshaping data frames.
- [The Statistics menu](statistics-dialogs): summaries, tests and models, and what to do with a fitted model.
- [The Graphs menu](graphs-dialogs): the plots, and the Graph tab that shows them.
- [The Data tab and Properties](data-and-properties): looking at the rows, the Variables and Objects tabs, and Properties.
- [The Command window](command-window): typing commands, history, Tab completion, Stata mode and help.
- [Packages](packages): finding, installing and updating R packages, and keeping a list for a project.
- [Projects and reporting](projects-and-reporting): saving your work, the session's report and exporting a table.

## Reference volumes

Each entry gives a dialog's menu, what it does, its options, the R it writes and the packages that needs, the Stata command that does the same work, and the entries near it. A Stata command's entry says where R and Stata differ and what RCraft's R does about it.

- [D] [Data](vol-d): files, variables, rows, combining and reshaping.
- [R] [Statistics](vol-r): summaries, tests, linear and generalised models, and what to do with a fitted model.
- [XT] [Panel data](vol-xt), [ST] [Survival analysis](vol-st), [SVY] [Survey data](vol-svy) and [ME] [Multilevel models](vol-me).
- [TS] [Time series](vol-ts), [MV] [Multivariate analysis](vol-mv) and [CI] [Causal inference and selection](vol-ci).
- [SEM] [Structural equations and meta-analysis](vol-sem) and [BAYES] [Bayesian analysis, resampling and machine learning](vol-bayes).
- [G] [Graphs](vol-g) and [RPT] [Reports and tables](vol-rpt).
- [SM] [Stata mode](vol-sm): every Stata command Stata mode runs.

## Finding things

Type a word in the box at the top of this window and press Search: the pages of this manual, its entries and R's own help pages are listed together, best fit first. With no R running, the manual alone is searched. In the Command window, `help rcraft` opens this page.

The manual works with no network. R's own help for a function is one click away from any page that names it, for example [lm](help:lm).

## A PDF to print

**Save as PDF**, at the top of every page of this manual, saves the whole manual as one PDF, with contents, an index and the pictures. A page in a volume also has a button that saves that volume alone. A package's page in this window (for example `help(package = "stats")`) has a Save as PDF button too: it saves that package's reference manual, made from the help installed here, with the RCraft dialogs that use each function. RCraft lays out all of them itself; nothing is downloaded.
