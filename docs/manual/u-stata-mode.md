# Stata mode and do-files

RCraft reads Stata. Type a Stata command and RCraft translates it into R, runs the R, and prints the result as Stata lays it out. A whole do-file runs the same way. The point is to let you keep the commands you know while the work is done, and kept, in R.

![Stata mode: summarize and regress typed as Stata, with the regression printed as Stata prints it](images/stata-mode.png)

## Turning it on

The **Stata** switch beside **Command**, and beside **Script**, turns Stata mode on for that pane. The Command line then says "Type Stata and press Enter", the Script editor takes Stata, and **Copy R** copies the R a Stata script became.

In Stata mode:

- Each line shows in Results as Stata would show it, with the R it became under it and a note on anything that differs.
- **Tab** completes Stata commands, the variables of the data in memory, and file names.
- **Up** and **Down** recall the Stata you typed, not the R.
- The data in memory is a data frame in R. Stata's one dataset is the data frame shown in Variables.

## What it translates

Data management, macros, loops and programs, the core statistics, panel, survival, survey and IV models, graphs and many community commands from SSC. The [Stata mode volume](vol-sm) has an entry for every command that translates. Each line is one of:

- **translated**: it runs as R;
- **translated with a note**: it runs, and the note says where R's answer differs from Stata's and what was done about it;
- **not translated**: marked, with the reason, and never guessed at. Nothing runs for that line.

A value only R knows (such as `r(mean)` after `summarize`, or `_rc` after `capture`) is worked out with R while the commands run.

## Run a do-file

**File > Run do-file**, or a `.do` file dropped on the window, opens the do-file window. It reads the file and never changes it.

![The do-file window on a four-line do-file: what it holds, the files it reads, and each Stata line beside its R](images/dofile-window.png)

1. **The scan.** Before anything runs, the window goes through the file without R and says what it holds: how many lines translate, how many have a note, the macros and loops, what does not translate and why, the files and folders it names (and whether they are there), and the R packages it needs.
2. **Runs in** is the folder the do-file's paths are read from. **Change** picks another.
3. **Run on R** sends it to R a line at a time, each Stata line beside its R. At the first problem the window asks whether to stop or go on.
4. Afterwards, **Save as R script** and **Save as Quarto** write the R it became, **Save log** writes what it printed, and **Copy summary** copies the scan.

## When R and Stata differ

The same data can give slightly different answers in R and Stata: a standard error worked out another way, ties broken in another order, a missing value treated otherwise. Wherever it could, the R that RCraft writes does what Stata does, and the results are checked against Stata 19. Where it cannot, the note under the line says so. **Help > Stata and R: what differs** has a page for every command, and each command's entry in the Stata mode volume has the same points.

## Moving to R

Every Stata line leaves its R behind. **Copy R**, the do-file window's **Save as R script**, and **File > Save session as** all give you R you can run without RCraft, which is a gentle way to learn R from commands you already know.
