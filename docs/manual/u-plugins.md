# Plugins

A plugin adds a menu entry for any R function, written as one short text file. It opens a dialog that works like every built-in one: it checks its choices, shows the R it will run, offers to install the packages it needs and has a Help page.

## Where plugins live

RCraft reads every `.toml` file in its `plugins` folder when it starts, and again on **Packages > Reload plugins**, which also says where the folder is. A file that is wrong is skipped, and Results says which file, which line and what is wrong; the others still load.

**Packages > Plugins** lists the plugins: each one's menu path, the packages it needs and whether they are installed.

- **Import** copies a plugin file in, after checking it. A file that is wrong, or whose menu path is taken, is refused.
- **Export** writes a copy where you choose, to send to someone.
- **Remove** moves the file into the `removed` folder inside the plugins folder. Nothing is deleted.

## A plugin file

This file adds **Statistics > My tools > Robust regression**:

```
menu = "Statistics > My tools > Robust regression"
about = "Robust linear regression with MASS::rlm"
needs = ["MASS"]
code = "{out} <- MASS::rlm({y} ~ {x}, data = {data})\nsummary({out})"

[[widget]]
kind = "variable"
name = "y"
label = "Outcome"
filter = "numeric"

[[widget]]
kind = "variables"
name = "x"
label = "Predictors"

[[widget]]
kind = "output"
name = "out"
label = "Put the model in"
default = "robust_fit"
```

- **menu** is the menu, any submenus and the entry's name. The first part is Data, Statistics, Graphs, Reports or Packages.
- **about** is the line under the dialog's title.
- **needs** lists the R packages the code calls.
- **code** is the R that runs. Each `{name}` is filled in from the widget of that name, and `{data}` is always the data frame the dialog works on.
- Each **widget** is one choice in the dialog: `data` (another data frame), `variable`, `variables`, `number`, `text`, `choice`, `check` or `output` (the name the result goes in).

Everything a person picks or types reaches R through the same quoting the built-in dialogs use, so a column called `home town` is safe.

## Trust

A plugin's code runs with the same rights as anything typed at the Command line. Add only plugins you trust, and read **R that will run** before you press Run.
