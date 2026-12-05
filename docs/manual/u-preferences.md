# Preferences

**Edit > Preferences** holds the settings RCraft keeps from one run to the next. A change takes effect at once.

## The settings

- **Code style**: the style every dialog opens in, when it offers one: **Base R**, which needs no package, or **Tidyverse (dplyr)**. A dialog that offers only one style keeps its own.
- **Package snapshot**: a date, as `YYYY-MM-DD`. Packages are then installed as CRAN had them on that day, from Posit Package Manager's dated copy of CRAN, so a project gets the same versions on every computer. Left empty, packages come from the CRAN mirror chosen in the [Packages window](packages). A date after today is refused.
- **Theme**: light, dark, or the computer's own setting (the default). Also on **Edit > Appearance**.
- **Accent colour**: the colour the window adds to buttons and tabs: Teal (the default), Blue, Indigo, Plum, Forest, Amber or Rose. Also on **Edit > Accent**.
- **Font size**: the size of the window's text, from 10 to 24 points (14 by default).

**Reset to defaults** puts every setting back as it was when RCraft was installed.

## Where they are kept

The settings are kept in a small text file, `preferences.txt`, in RCraft's own folder, along with the list of recent files and the [plugins](u-plugins) folder. A file that is missing or damaged means the defaults: a bad line costs only that one setting, and RCraft starts as usual.

RCraft's own folder is `%LOCALAPPDATA%\RCraft` on Windows, `~/Library/Application Support/RCraft` on macOS and `~/.local/share/rcraft` on Linux. The packages RCraft installs go into a library of its own, kept apart for each version of R, so your other R libraries are not touched.
