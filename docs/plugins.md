# Dialog-spec plugins

A plugin adds a menu entry for any R function with one text file. No Rust, no
rebuild. RCraft reads every `.toml` file in its `plugins` folder when it
starts and when you choose **Packages > Reload plugins** (which also says where
the folder is: `%LOCALAPPDATA%\RCraft\plugins` on Windows,
`~/Library/Application Support/RCraft/plugins` on macOS,
`~/.local/share/rcraft/plugins` on Linux; create it if it is not there).

A file that is wrong is skipped, and Results says which file, which line and
what is wrong. The other plugins still load.

## A file

```toml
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

| Key | |
|---|---|
| `menu` | Required. The menu, any submenus and the entry's name, joined by ` > `. The first part is Data, Statistics, Graphs, Reports or Packages. A path that a built-in entry or another plugin already has is refused. |
| `about` | One line shown under the dialog's title and on the entry's tooltip. |
| `needs` | R packages the code calls. The dialog checks they are installed and offers to install them (with the usual confirmation). |
| `code` | Required. The R that runs. |

## The code template

`{name}` is replaced by what the person chose in the widget called `name`.
`{data}` is always the data frame the dialog works on and needs no widget.
`{name:string}` writes a variable, variables or data widget as an R string
(`"my value"`) instead of a name, for `d[["my value"]]`. `{{` and `}}` are
single braces. Any other `{` is plain R (`if (a) { b }` needs no escape).

Every choice goes in through the same quoting the built-in dialogs use, so a
column called `home town` becomes `` `home town` ``. Each placeholder must have a
widget, and each widget must be used.

## Widgets

Each `[[widget]]` has `kind`, `name` (letters, digits and `_`; not `data`),
and optionally `label` and `hint`.

| `kind` | Fills `{name}` with | Other keys |
|---|---|---|
| `data` | another data frame of the workspace, as a name | |
| `variable` | one column, as a name (`NULL` when not required and none is chosen) | `filter`, `required` (default true) |
| `variables` | several columns, each a name, joined | `filter`, `min` (default 1), `join` (default `" + "`) |
| `number` | a number, as typed | `default` |
| `text` | the text as an R string | `default`, `as = "string"` (default), `"expression"` (R as typed; brackets and quotes must balance) or `"name"` |
| `choice` | the chosen option's value, as written | `options`, `default` |
| `check` | `TRUE` or `FALSE` | `default` |
| `output` | the name the result is put in | `default` (default `result`) |

`filter` limits the columns offered: `"numeric"`, `"text"`, `"factor"`,
`"logical"`, `"date"` or `"any"`, or a list of them.

`options` is a list of strings, or of `{ value = "psi.huber", label = "Huber" }`.
The value goes into the code as written, so write the quotes yourself when R
needs them: `options = ["\"M\"", "\"MM\""]`.

## Limits

A file is at most 64 KB, with at most 40 widgets, 60 options a choice and
20,000 characters of code. The code runs with the same rights as anything else
typed into RCraft: only add plugins you trust, and read what the dialog shows
under "R that will run" before you press Run.

## Managing and sharing

**Packages > Plugins** lists the files in the plugins folder: each one's menu
path, the R packages it needs and whether they are installed (the Installed
packages list tells it; until R has listed them it says "not checked yet"). A
file that is wrong is listed with what is wrong.

- **Import** copies a `.toml` file in. It is checked first, as at start: a file
  that is wrong, larger than 64 KB, or whose menu path is taken is refused and
  nothing is copied. A file of the same name is never overwritten.
- **Export** writes a copy of a plugin file where you choose, byte for byte, so
  it can be sent to someone and imported there.
- **Remove** moves the file into the `removed` folder inside the plugins folder
  (a second file of the same name gets a number). Nothing is deleted; move the
  file back to use it again.

What a file may use, by format version, is listed in `docs/coverage.md`
under "Plugin format"; it is generated from the same lists the loader reads.
