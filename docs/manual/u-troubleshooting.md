# Troubleshooting

What to do when something does not go as expected. RCraft is built never to crash: when something fails, it says what, in plain words, with R's own message under it.

## R is not found

When RCraft finds no R, Results offers to set up R for RCraft. Either accept the offer (see [getting started](getting-started)) or install R from CRAN and start RCraft again. RCraft looks in the usual places on each system and uses the newest R it finds.

## A command takes too long

**Session > Stop the running command** interrupts R. What R had done before the stop is kept.

If R does not answer at all, **Session > Restart R** starts a fresh R. The objects in the old session are lost, so save what you need first; a saved [project](projects-and-reporting) brings them back.

## A dialog is greyed out

A dialog that needs a data frame stays greyed out until one is loaded: use **File > Use my file** or **File > Example data**, and check the data frame chosen at the top of the [Variables tab](data-and-properties). Inside a dialog, **Run** stays greyed out until every choice is right; the choice in orange says what is missing. **Export plot** waits for a plot to be drawn.

## R says an object, a function or a column is not found

When R stops with `object 'wtt' not found`, `could not find function "lmm"` or `undefined columns selected`, a card opens under the error. R's own message and the line you ran stay as they are in Results, the log and the Script.

- **Did you mean `wt`?** RCraft compares the missing name with the columns of the data frames the line names, then with the objects in your session (and the data sets R ships with); for a function, with the functions R can see. Upper and lower case count as a near miss, and so does a swap of two letters. A name of one or two letters is never guessed at. When one name is clearly the closest it is offered alone; when several are equally close, up to three are listed. No service is asked: the rules are fixed.
- **Corrected line** shows your line with that one name changed, only where the name is a whole name that R looked up: not inside a quoted string or a comment, not after `$`, not the name of an argument, not the thing being assigned to. For a function, only where it is called.
- **Use it and run again** runs the corrected line as a new command, so it shows in Results, History and the Script like any other. A command of more than twelve lines is not offered to run again; correct it in the Script.
- **Show the variables** opens the Variables list (on the data frame the line names, when it is one of yours) and writes the column names under the card.
- **Explain this error** reads the error in plain words: what R said, the usual cause and what to check. It says only what R's message supports; it never guesses at a cause.

When no name is close, the card says so and offers only the last two buttons.

## A package will not install

The [Packages window](packages) reads R's message and says in plain words what went wrong and what to do on this system:

- **No compiler.** The package had to be built from source and this computer has no compiler. Ask for a ready-built package instead (on Windows and macOS CRAN has them for most packages), or install the tools: Rtools on Windows, the Xcode command line tools on macOS, the build tools of your Linux distribution.
- **A missing system library.** The package needs a library from the operating system. The message names it, and on Linux it is installed with the distribution's package manager.
- **The library cannot be written.** The folder is locked, for example when another R has the package loaded. Close the other R and try again.
- **The mirror cannot be reached.** Check the network, or pick another mirror in the Packages window.
- **It needs a newer R.** The package needs a newer R than this one. Install a newer R, or install an older version of the package (**List older versions** on its page).

A message RCraft does not recognise is shown as R gave it.

## A Stata command does not run

In [Stata mode](u-stata-mode), a line that does not translate is marked with the reason, and nothing runs for it. The [Stata mode volume](vol-sm) lists every command that does. When a result differs from Stata's, the note under the line and **Help > Stata and R: what differs** say why. See [Stata mode and do-files](u-stata-mode).

## The numbers differ from another program

R, Stata, SPSS and SAS sometimes make different default choices: how standard errors are worked out, how ties are broken, which rows are dropped. Each dialog's entry in the reference volumes says what R does, and its R help page says more. Read **R that will run** to see exactly what was asked.

## Starting fresh

**Edit > Preferences > Reset to defaults** puts every setting back. Deleting `preferences.txt` from RCraft's own folder (see [preferences](u-preferences)) does the same. RCraft never changes your own R or your own R library.
