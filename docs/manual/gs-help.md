# Getting help

Help is in one window, opened from the Help menu, from any dialog's **Help** button, or from the Command line. It holds this manual, a page for every dialog, and R's own help for every package installed here.

![The Help window on the Linear model dialog's page: what each choice means, the R it writes, and links to R's help for the functions it calls](images/help-dialog.png)

## A dialog's own page

Every dialog has a **Help** button. Its page says:

- where the dialog is in the menus, and what it does;
- **What you can set**: every choice in the dialog and what it means, with the options of each list;
- **The R it writes**: an example of its code, with a Copy button;
- **R functions it uses**: each a link to R's own help page for it.

The same page is the dialog's entry in this manual's reference volumes, with the Stata command that does the same work.

## This manual

**Help > RCraft manual** opens the manual's contents page. The manual is in volumes, as Stata's manuals are:

- two guides to read through: this Getting Started and the [User's Guide](index);
- reference volumes with an entry for every dialog: Data, Statistics, Panel data, Survival analysis, Survey data, Multilevel models, Time series, Multivariate analysis, Causal inference and selection, Structural equations and meta-analysis, Bayesian analysis and machine learning, Graphs, and Reports;
- a [Stata mode](u-stata-mode) volume, with an entry for every Stata command RCraft runs.

**Save as PDF**, at the top of every page, saves the whole manual as one PDF with its contents and index. On a page of a volume, a second button saves that volume alone. The manual needs no network.

## R's own help

R's help pages are the documentation of each function, written by the people who wrote it. RCraft shows the pages of the packages installed on this computer.

- **Help > Search R help**, or type words in the box at the top of the Help window and press Search. The manual's pages and R's help pages are listed together, best match first.
- Click a function's name on a manual page or a dialog's page to open its R help.
- **Help > Vignettes and package manuals** lists the long guides that packages ship with.
- A package's page has **Save as PDF** too: it saves that package's reference manual, made from the help installed here, with the RCraft dialogs that use each function.

## From the Command line

These open the Help window and run nothing in R:

- `?mean`, `help(mean)` or `help mean`: the help page for a function.
- `??regression` or `help search regression`: a search of the installed packages' help.
- `help rcraft`: this manual.
- **F1**: help on the word at the end of the line, or the search if there is none.

## When R and Stata differ

**Help > Stata and R: what differs** is a page for each Stata command Stata mode translates. Each says where R and Stata differ (standard errors, ties, missing values, sorting and so on) and what the R that RCraft writes does about it. The same pages are the entries of the [Stata mode volume](vol-sm).

This is the end of Getting Started. The [User's Guide](index) explains each part of RCraft in full.

## Feedback and ideas

Found something that does not work, looked for something that is not there, or thought of a way to make RCraft better? **Help > Feedback and ideas** opens a small window for a note; typing `feedback` in the [Command window](command-window) opens it too. Pick what kind of note it is (Not working, Missing or Improvement), say what happened, and press **Save note**. The Where box is filled in with the dialog you had open, if any.

The notes stay on this computer, in `feedback.md` in RCraft's folder; nothing is sent. **Copy all** puts every note on the clipboard, to paste into a message to whoever looks after RCraft for you. Each note shows whether it is new or has been reviewed.
