# Getting started

RCraft is a window for R. You choose what to do from menus and dialogs, or type R or Stata at the Command line, and RCraft writes the R code, runs it in R and shows what came back. Every number on the screen comes from R, and every menu choice leaves R code behind that you can read, copy, save and run again without RCraft.

This volume takes you from starting RCraft to a saved piece of work. Read the chapters in order the first time:

- This chapter: what RCraft needs, the first start, and the parts of the window.
- [A first session](gs-first-session): load example data, summarise it, draw it, fit a model and save the work, step by step.
- [Your own data](gs-your-data): reading your files, and writing data back out.
- [Getting help](gs-help): the [Help window](gs-help), each dialog's own page, R's help and this manual.

## What RCraft needs

RCraft drives R as a separate program. It does not contain R and never changes the R it finds, so the same R keeps working on its own, in RStudio or at a terminal.

- **An R installation.** RCraft looks in the usual places for each system and uses the newest R it finds. The top right of the window shows its version, for example `R 4.4.3`.
- **R packages, only when a dialog needs one.** Most dialogs use base R. A dialog that needs a package names it and offers to install it, and nothing is installed without your yes. See [Packages](packages).
- **No network** for anything but what you ask for: a package search, an install, an update. See [What RCraft sends](u-privacy).

## The first start

When RCraft finds an R, it starts it and the status line at the bottom says **R ready**. That is all.

When it finds none, the Results pane offers to set up R for RCraft. The offer says which R version it would fetch, how large the download is, where it comes from and what R's licence is (GPL-2 | GPL-3); nothing is fetched until you press the button. The download runs in the background with a progress bar and a Cancel button, its checksum is checked before anything runs, and R is installed into RCraft's own folder, where it does not touch any other R. Once it is set up, RCraft starts it.

If you would rather install R yourself, install it from CRAN in the usual way and start RCraft again.

## The window

![The RCraft window after a linear model: Variables, Current data and History on the left, the Script editor at the top, Results in the middle and the Command line at the bottom](images/window.png)

The window has four areas:

- **The menu bar.** File, Edit, Data, Statistics, Graphs, Reports, Packages, Session and Help. Data, Statistics and Graphs open dialogs on the data frame you are working on. See [the menus](menus).
- **The left side.** The **Variables** tab lists the columns of the data frame you are working on, and the box at its top chooses that data frame. The **Objects** tab lists everything in R's workspace. Under them, **Current data** describes the data frame or the variable you clicked, and **History** lists what you have run. See [the Data tab and Current data](data-and-properties).
- **The middle.** The **Script** editor at the top holds a longer script. Under it, **Results** shows each command and what R printed, **Data** shows a data frame in a grid, and **Graph** shows the plots you have drawn.
- **The bottom.** The **Command** line, where you type R (or Stata, with the Stata switch on) and press Enter. The status line under it says whether R is ready or busy, which data frame is in use and how large it is, and the working folder R reads and writes files in.

The panes can be resized by dragging the lines between them.

## Three things to know from the start

1. **Nothing runs until you say so.** A dialog shows the R it will run, and runs it only when you press **Run**. Installing, updating or removing a package always asks first.
2. **The R is yours.** Each command goes into History and the session's log. **File > Save session as** writes it all out as an R script or a Quarto or R Markdown document. See [projects and reporting](projects-and-reporting).
3. **R does the work.** RCraft never works out a statistic itself. When R warns or fails, Results shows R's own words, in orange or red.

Next: [a first session](gs-first-session).
