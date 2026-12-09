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
| Statistics explanations elsewhere | only when the user clicks the **Elsewhere** link on an explanation card (a measure, coefficient, standard error, t or p value, or a method in Results): the user's browser opens the matching page of UCLA OARC Statistical Methods and Data Analytics, `stats.oarc.ucla.edu` (the owner's yes, 2026-12-05). RCraft itself sends nothing and copies none of the pages' text. Pages used: the annotated regression output, `stats.oarc.ucla.edu/stata/output/regression-analysis/` (checked 2026-12-07); regression diagnostics, `stats.oarc.ucla.edu/stata/webbooks/reg/chapter2/stata-webbooksregressionwith-statachapter-2-regression-diagnostics/` (checked 2026-12-07, the model checks' cards); for a logistic model (checked 2026-12-09), the annotated logistic regression output, `stats.oarc.ucla.edu/stata/output/logistic-regression-analysis/`, the FAQ on reading odds ratios, `stats.oarc.ucla.edu/other/mult-pkg/faq/general/faq-how-do-i-interpret-odds-ratios-in-logistic-regression/`, and the FAQ on pseudo R-squareds, `stats.oarc.ucla.edu/other/mult-pkg/faq/general/faq-what-are-pseudo-r-squareds/` | P8.7.1 (cards in a linear model's summary), P8.7.2 (Model checks), P8.7o (cards in a logistic model's summary) |

Help > Find data (P8.6b) is a list built into RCraft; RCraft contacts none of
its sites, and a source opens in the user's browser only when clicked.

Help (Phase 2A) works offline from installed packages. Online links open in
the user's browser only on click.
