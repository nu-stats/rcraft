# Network use

RCraft contacts these services only when the user asks, and sends only the
search text or package names (AGENTS.md section 1). Adding a host is its own
commit and updates this file. Hosts and endpoints below are the plan; each is
confirmed against the service's public documentation when its task is built.

| Purpose | Service | Task |
|---|---|---|
| CRAN package index, task views, binaries | CRAN mirror chosen by the user (default the cloud mirror): `src/contrib/PACKAGES.gz`, `web/packages/packages.rds` and `src/contrib/Views.rds` (the task views, about 70 KB) for the index (all exist, checked 2026-10-28); when the user picks **Binary for this R** in Find, the `PACKAGES.gz` of the binary folder R names (`bin/windows/contrib/<x.y>/`, about 1 MB, or the macOS one, about 2.7 MB; checked 2026-11-14) | P1A.1, P1A.3, P1A.5, P3.2 (the "Install" button in Use my file, for readxl and haven) |
| Older versions of a CRAN package | only when the user clicks **List older versions** on a package's page: `<mirror>/src/contrib/Archive/<package>/` (a folder listing, read for its file names; checked 2026-11-14); then, after the yes, R fetches `<mirror>/src/contrib/Archive/<package>/<package>_<version>.tar.gz` | P1A.5 |
| Bioconductor packages | `bioconductor.org`: `config.yaml` (which release is for this R) and `packages/<release>/bioc/VIEWS` (the list), when the user looks Bioconductor up; then BiocManager's own requests during an install the user said yes to | P1A providers |
| r-universe packages | `<universe>.r-universe.dev`, only for a universe the user typed: `src/contrib/PACKAGES.gz`, then R's install from it | P1A providers |
| GitHub installs | only for an `owner/repo` the user typed: `raw.githubusercontent.com` (its DESCRIPTION), then, after the yes, `github.com/<owner>/<repo>/archive/<ref>.tar.gz` (which redirects to `codeload.github.com`), fetched by R | P1A providers |
| A package's reference manual | only when the user clicks **Reference manual (PDF)** on a package page: the user's browser opens `<mirror>/web/packages/<package>/<package>.pdf` (for a package that comes with R, `<mirror>/doc/manuals/r-release/fullrefman.pdf`) on the mirror chosen in the Packages window. RCraft itself sends nothing (checked 2026-10-29: both exist) | P2A.4 |
| Download counts (optional) | public CRAN download-logs service | P1A.3 |
| Dated package snapshot | only when the user types a snapshot date in Edit > Preferences: R installs from `https://packagemanager.posit.co/cran/<date>` instead of the CRAN mirror, and the package index refresh reads `src/contrib/PACKAGES.gz` there (Posit Package Manager serves CRAN as it was on that day; nothing is sent beyond the package names of an install). A date after today is refused. An older version of one package is still read from CRAN's Archive on the chosen mirror, which a snapshot may not hold | P9.3 |
| Portable R download | only after the user says yes to the first-run offer (shown when no R is found): the one pinned file in `ENVIRONMENT` for this system, from CRAN's cloud mirror `cloud.r-project.org` (Windows `bin/windows/base/old/<ver>/R-<ver>-win.exe`, macOS `bin/macosx/big-sur-<arch>/base/R-<ver>-<arch>.pkg`) or, on Linux, Posit's prebuilt R `cdn.posit.co/r/<distro>/R-<ver>-<distro>.tar.gz`; nothing else is sent (all nine exist, checked 2026-11-30) | P1.2 |
| Statistics explanations elsewhere | only when the user clicks the **Elsewhere** link on an explanation card (a measure, coefficient, standard error, t or p value, or a method in Results): the user's browser opens the matching page of UCLA OARC Statistical Methods and Data Analytics, `stats.oarc.ucla.edu` (the owner's yes, 2026-12-05). RCraft itself sends nothing and copies none of the pages' text. Pages used: the annotated regression output, `stats.oarc.ucla.edu/stata/output/regression-analysis/` (checked 2026-12-07); regression diagnostics, `stats.oarc.ucla.edu/stata/webbooks/reg/chapter2/stata-webbooksregressionwith-statachapter-2-regression-diagnostics/` (checked 2026-12-07, the model checks' cards); for a logistic model (checked 2026-12-09), the annotated logistic regression output, `stats.oarc.ucla.edu/stata/output/logistic-regression-analysis/`, the FAQ on reading odds ratios, `stats.oarc.ucla.edu/other/mult-pkg/faq/general/faq-how-do-i-interpret-odds-ratios-in-logistic-regression/`, and the FAQ on pseudo R-squareds, `stats.oarc.ucla.edu/other/mult-pkg/faq/general/faq-what-are-pseudo-r-squareds/`; for a logistic model's checks (checked 2026-12-09), the lesson on logistic regression diagnostics, `stats.oarc.ucla.edu/stata/webbooks/logistic/chapter3/lesson-3-logistic-regression-diagnostics/`, and the FAQ on separation, `stats.oarc.ucla.edu/other/mult-pkg/faq/general/faqwhat-is-complete-or-quasi-complete-separation-in-logistic-regression-and-what-are-some-strategies-to-deal-with-the-issue/`; for a Poisson model (checked 2026-12-12), the R data analysis example of Poisson regression, `stats.oarc.ucla.edu/r/dae/poisson-regression/`, and the annotated Poisson regression output, `stats.oarc.ucla.edu/stata/output/poisson-regression/`; for a negative binomial model (checked 2026-12-13), the R data analysis example, `stats.oarc.ucla.edu/r/dae/negative-binomial-regression/`, and the annotated output, `stats.oarc.ucla.edu/stata/output/negative-binomial-regression/`; for a zero-inflated model (checked 2026-12-13), the R data analysis examples, `stats.oarc.ucla.edu/r/dae/zip/` and `stats.oarc.ucla.edu/r/dae/zinb/`, and the annotated outputs, `stats.oarc.ucla.edu/stata/output/zero-inflated-poisson-regression/` and `stats.oarc.ucla.edu/stata/output/zero-inflated-negative-binomial-regression/` | P8.7.1 (cards in a linear model's summary), P8.7.2 (Model checks), P8.7o (cards in a logistic model's summary, and its Model checks), P8.7o Poisson (cards in a Poisson model's summary), P8.7o negative binomial (cards and Model checks of a negative binomial model), P8.7o zero-inflated (cards and Model checks of a zero-inflated model) |

Help > Find data (P8.6b) is a list built into RCraft; RCraft contacts none of
its sites, and a source opens in the user's browser only when clicked.

Help (Phase 2A) works offline from installed packages. Online links open in
the user's browser only on click.

## Browser edition (P8.5)

The browser edition is a static site. It has no RCraft server, account, cookie or analytics, and R, the data and the
results stay in the user's browser tab; an "upload" only reads a file into the tab. The one difference from the rule at
the top: R is the product there, so the page loads webR when it opens, without a click. Everything else still waits for
the user.

| Purpose | Host | When |
|---|---|---|
| The site itself: the program, fonts, manual pictures and the header helper | GitHub Pages, from a separate repository of the owner's that holds only the built site (an unlisted page: it works for anyone with the link and is linked nowhere, so its address is not written in this repository). GitHub sees the usual request log of a website | when the page opens |
| R in the browser: webR's loader, its R program (WebAssembly) and R's base library, version 0.6.1 as pinned in `ENVIRONMENT` | `webr.r-wasm.org/v0.6.1/`, webR's own public site (it sends the CORS and cross-origin headers a page needs). Nothing of webR or R is copied into the site's repository | when the page opens |
| Packages for R in the browser | `repo.r-wasm.org` (webR's package site), and an r-universe only for a universe the user typed | only when the user opens Packages or says yes to an install |
| Links to other pages (explanations, manuals, data sources) | open in a new tab | only on a click |

Only the user's own typing (package names, search text) goes to those hosts; the site sends nothing about the session. The
header helper (`coi-serviceworker.js`, MIT) runs in the visitor's browser and adds the two headers (COOP and COEP) that let
Stop interrupt R, because GitHub Pages cannot send them; it contacts nothing. Without it the page still starts, and Stop
could only restart R.

Rows of the table at the top that a browser cannot use are **desktop only**: the portable R download, the CRAN archive and
dated snapshots, GitHub installs, Bioconductor through BiocManager, and the package index fetched by RCraft itself
(`rpkg`). Packages in the browser come from webR's repository, with the "desktop only" marks of `docs/web-parity.md`.
