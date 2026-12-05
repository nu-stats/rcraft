# How a dialog works

Every entry of the Data, Statistics, Graphs and Reports menus, and of a fitted model's Model menu, opens a dialog. They all work the same way, so this chapter is about all of them; each dialog's own entry in the reference volumes says what its choices mean.

![The Filter rows dialog: keep the rows where mpg > 20, in a new data frame called efficient](images/dialog-filter-rows.png)

## The parts of a dialog

From top to bottom:

1. **What it does**, in a line, and the data frame it works on: the one chosen at the top of the [Variables tab](data-and-properties).
2. **The choices.** Variables are picked from lists that offer only the columns that fit (a number for an outcome, say). Some choices are lists of options, boxes to tick, numbers, or short pieces of R such as a condition.
3. **Where the result goes.** A Data dialog has **Put the result in**: the data frame's own name replaces it, a new name keeps the original and makes a new data frame. A model has **Save the model as** (`model` for a linear model), the name the fitted model keeps in R.
4. **Code style**, in the dialogs that offer one: **Base R**, which needs no package, or **Tidyverse (dplyr)**. The default comes from **Edit > Preferences**.
5. **R that will run**: the exact code, shown once every choice is made.
6. **Run**, **Cancel** and **Help**.

## Checks before it runs

A choice that is missing or does not fit says so under it, in orange, and **Run** stays greyed out until it is put right. Examples: no outcome chosen, a name for the result that R would not accept, a number outside its range, a condition with an unclosed bracket. These checks are made in RCraft before R is asked anything.

A dialog that needs a data frame is greyed out in its menu until one is loaded. A dialog that needs a second data frame (Join, Append) says so until there is one.

## Packages a dialog needs

A dialog that uses a package names it. When the package is not installed, the dialog says so and offers to install it. The install list says what will be installed and from where, and nothing happens until you say yes. See [Packages](packages).

## After Run

The code goes to R exactly as shown, as if you had typed it. Then:

- **Results** shows the code and what R printed. Warnings are in orange and errors in red, in R's own words.
- **History** lists it; click it to put the code back in the Command line.
- **The session's log and script** keep it, so **File > Save session as** writes it out with the rest, and a [project](projects-and-reporting) saves it.
- **Variables, Objects and the Data tab** follow any change R made to the data.

A dialog does nothing R could not do with the same code typed at the Command line. Copying the code from **R that will run** into the Script editor is a good way to learn R.

## Help for a dialog

**Help** opens the dialog's own page in the [Help window](gs-help): every choice and what it means, an example of the R it writes, and links to R's help for the functions it calls. See [getting help](gs-help).

## Dialogs from plugins

A dialog can also come from a [plugin](u-plugins): a short text file that adds a menu entry for any R function. It works the same way as a built-in dialog. See [plugins](u-plugins).
