# RCraft manual

RCraft is a window for R. You click through menus, and RCraft writes the R code, runs it in your own copy of R and shows what came back. The manual comes in volumes, as Stata's do: two guides to read through, then reference volumes with an entry for every dialog and for every Stata command Stata mode runs. Every name in blue is a link.

Go straight to the [Index by volume](manual-index) or the [Index A to Z](manual-index-az): every term in the manual, each a link to its page.

## Volumes

- [[GS](vol-gs)] [Getting Started](vol-gs)
- [[U](vol-u)] [User's Guide](vol-u)
- [[D](vol-d)] [Data](vol-d)
- [[R](vol-r)] [Statistics](vol-r)
- [[XT](vol-xt)] [Panel data](vol-xt)
- [[ST](vol-st)] [Survival analysis](vol-st)
- [[SVY](vol-svy)] [Survey data](vol-svy)
- [[ME](vol-me)] [Multilevel models](vol-me)
- [[TS](vol-ts)] [Time series](vol-ts)
- [[MV](vol-mv)] [Multivariate analysis](vol-mv)
- [[CI](vol-ci)] [Causal inference and selection](vol-ci)
- [[SEM](vol-sem)] [Structural equations and meta-analysis](vol-sem)
- [[BAYES](vol-bayes)] [Bayesian analysis, resampling and machine learning](vol-bayes)
- [[G](vol-g)] [Graphs](vol-g)
- [[RPT](vol-rpt)] [Reports and tables](vol-rpt)
- [[SM](vol-sm)] [Stata mode](vol-sm)

## [GS] Getting Started

- [Getting started](getting-started): what RCraft needs, the first start, and the parts of the window.
- [A first session](gs-first-session): example data, a summary, a plot, a model and a saved project, step by step.
- [Your own data](gs-your-data): reading your files, labels from Stata and SPSS, and writing data back out.
- [Getting help](gs-help): the Help window, each dialog's page, R's help and this manual.

## [U] User's Guide

- [The menus](menus): what each menu holds.
- [How a dialog works](u-dialogs): the parts of every dialog, its checks, and what happens after Run.
- [Variables, types and labels](u-variables): R's types, variable and value labels, and missing values.
- [The Data tab and Current data](data-and-properties): looking at the rows, the Variables and Objects tabs, and Current data.
- [The Command window](command-window): typing commands, history, Tab completion and help.
- [Stata mode and do-files](u-stata-mode): typing Stata, running a do-file, and where R and Stata differ.
- [Packages](packages): finding, installing and updating R packages, and keeping a list for a project.
- [Projects and reporting](projects-and-reporting): saving your work, the session's report and exporting a table.
- [Preferences](u-preferences): the settings kept between runs.
- [Plugins](u-plugins): a menu entry for any R function, from a short text file.
- [What RCraft sends](u-privacy): when the network is used, and what stays on your computer.
- [Troubleshooting](u-troubleshooting): when R is not found, a command hangs or a package will not install.
- [The Data menu](data-dialogs): changing variables and rows, combining and reshaping data frames.
- [The Statistics menu](statistics-dialogs): summaries, tests and models, and what to do with a fitted model.
- [Data sources by subject](data-sources): every data source RCraft knows of, by subject, and how each is reached.
- [Reading a linear model](u-reading-a-model): the links in a model's summary, and the cards that read each number.
- [Reading a logistic model](u-reading-a-logistic-model): the same links in a logistic model's summary: odds ratios, deviance, AIC and pseudo R².
- [Reading a Poisson model](u-reading-a-poisson-model): the same links in a Poisson model's summary: rate ratios, deviance, AIC and the dispersion of the counts.
- [Reading a negative binomial model](u-reading-a-negative-binomial-model): the same links for counts that spread more than Poisson allows: theta, its test against Poisson and the model checks.
- [Reading a zero-inflated model](u-reading-a-zero-inflated-model): the same links for counts with a share of cases that can only show 0: the count part, the zero part and the model checks.
- [The Graphs menu](graphs-dialogs): the plots, and the Graph tab that shows them.

## Reference volumes

Each entry gives a dialog's menu, what it does, its options, the R it writes and the packages that needs, the Stata command that does the same work, and the entries near it. A Stata command's entry says where R and Stata differ and what RCraft's R does about it.

- [[D](vol-d)] [Data](vol-d): files, variables, rows, combining and reshaping.
- [[R](vol-r)] [Statistics](vol-r): summaries, tests, linear and generalized models, and what to do with a fitted model.
- [[XT](vol-xt)] [Panel data](vol-xt), [[ST](vol-st)] [Survival analysis](vol-st), [[SVY](vol-svy)] [Survey data](vol-svy) and [[ME](vol-me)] [Multilevel models](vol-me).
- [[TS](vol-ts)] [Time series](vol-ts), [[MV](vol-mv)] [Multivariate analysis](vol-mv) and [[CI](vol-ci)] [Causal inference and selection](vol-ci).
- [[SEM](vol-sem)] [Structural equations and meta-analysis](vol-sem) and [[BAYES](vol-bayes)] [Bayesian analysis, resampling and machine learning](vol-bayes).
- [[G](vol-g)] [Graphs](vol-g) and [[RPT](vol-rpt)] [Reports and tables](vol-rpt).
- [[SM](vol-sm)] [Stata mode](vol-sm): every Stata command Stata mode runs.

## Finding things

The index lists every term in the manual, each a link to its page: the [Index by volume](manual-index) has each volume's terms from A to Z under its code, and the [Index A to Z](manual-index-az) has them all from A to Z, each with its volume's code after it, as [[D](vol-d)] for [Data](vol-d).

Type a word in the box at the top of this window and press Search: the pages of this manual, its entries and R's own help pages are listed together, best fit first. With no R running, the manual alone is searched. In the [Command window](command-window), `help rcraft` opens this page.

The manual works with no network. R's own help for a function is one click away from any page that names it, for example [lm](help:lm).

## A PDF to print

**Save as PDF**, at the top of every page of this manual, saves the whole manual as one PDF, with contents, an index and the pictures. A page in a volume also has a button that saves that volume alone. A package's page in this window (for example `help(package = "stats")`) has a Save as PDF button too: it saves that package's reference manual, made from the help installed here, with the RCraft dialogs that use each function. RCraft lays out all of them itself; nothing is downloaded.
