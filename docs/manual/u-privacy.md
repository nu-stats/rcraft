# What RCraft sends

Your data stays on your computer. R runs on your computer as a separate program, and RCraft talks to it there. Nothing is sent anywhere unless you ask for something that needs the network, and then only what that needs.

## When RCraft uses the network

Only for these, and only when you ask:

- **Finding and installing packages.** A search or a package description reads CRAN's package list from the mirror chosen in the [Packages window](packages). An install, update or older version fetches the package from there, after your yes. Bioconductor, r-universe and GitHub are used only when you look a package up there.
- **A package snapshot.** With a snapshot date set in [Preferences](u-preferences), packages come from Posit Package Manager's copy of CRAN as it was on that day.
- **Setting up R.** When no R is found, the first-run offer downloads one pinned R installer from CRAN (or Posit's prebuilt R on Linux), after your yes.
- **A package's reference manual online.** **Reference manual (PDF)** on a package's page opens the manual in your web browser.
- **Statistics pages elsewhere.** **Elsewhere** on a card in a [model's summary](u-reading-a-model) opens a page of UCLA's statistics consulting site (`stats.oarc.ucla.edu`) in your web browser. RCraft itself sends nothing.

What is sent is the search words or the package names, and nothing else: no data, no file names, no account.

## What works with no network

Everything else: reading and saving files, every dialog, [Stata mode](u-stata-mode), the [Help window](gs-help) with R's help for the installed packages, this manual and its PDFs. Help links to web pages open in your browser only when you click them.

## Code from packages and plugins

Installing a package can run code, so every install shows what will be installed and from where, and waits for your yes. Packages from Bioconductor, r-universe, GitHub or a file on your computer are labelled as not reviewed. A [plugin](u-plugins) runs whatever its code says; see [plugins](u-plugins).
