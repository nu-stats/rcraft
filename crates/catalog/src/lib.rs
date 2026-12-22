//! The catalog of menu entries and their coverage status.
//!
//! Every user-visible action is an entry here (AGENTS.md section 3).
//! `cargo xtask coverage` renders `docs/coverage.md` from [`ENTRIES`].
//! Entries with a dialog have a [`rcraft_rcodegen::dialog::Spec`] in an area
//! module ([`data`]).

pub mod bayes;
pub mod combine;
pub mod data;
pub mod data_tools;
pub mod examples;
pub mod generalised;
pub mod graphs;
pub mod inference;
pub mod iv;
pub mod logit_checks;
pub mod logit_shelf;
pub mod meta;
pub mod ml;
pub mod model_checks;
pub mod model_shelf;
pub mod models;
pub mod multilevel;
pub mod multivariate;
pub mod negbin_checks;
pub mod panel;
pub mod plan;
pub mod plan_file;
pub mod plot_export;
pub mod plugin;
pub mod poisson_checks;
pub mod poisson_shelf;
pub mod postest;
pub mod practice;
pub mod report;
pub mod resampling;
pub mod save;
pub mod sem;
pub mod sources;
pub mod stats;
pub mod survey;
pub mod survival;
pub mod timeseries;
pub mod zeroinfl_checks;
pub mod zeroinfl_shelf;

/// Where an entry sits in the menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Area {
    File,
    Data,
    Statistics,
    Graphs,
    Reports,
    Packages,
    Stata,
    Help,
}

impl Area {
    pub fn label(self) -> &'static str {
        match self {
            Area::File => "File",
            Area::Data => "Data",
            Area::Statistics => "Statistics",
            Area::Graphs => "Graphs",
            Area::Reports => "Reports",
            Area::Packages => "Packages",
            Area::Stata => "Stata mode",
            Area::Help => "Help",
        }
    }
}

/// The R packages that webR has no browser build of, with why: a dialog that
/// needs one is desktop only in the browser edition (found in Gate 1, P8.5). `cargo xtask parity` reads it too.
pub const NO_BROWSER_BUILD: &[(&str, &str)] = &[
    (
        "arrow",
        "webR has no build of it, so Feather files cannot be read or written in the browser. Save as Parquet, CSV, Excel or Stata instead, or use the desktop app.",
    ),
    (
        "rstanarm",
        "webR has no build of it (it needs a C++ compiler and a large runtime), so Bayesian models of this kind run only in the desktop app.",
    ),
    (
        "glmmTMB",
        "webR's copy of its helper package TMB is older than glmmTMB needs, so it cannot load in the browser. Use lme4 (Mixed model) instead, or the desktop app.",
    ),
];

/// One choice inside a dialog that the browser's R cannot run although the
/// package installs: (dialog entry, widget id, choice value, reason). The
/// dialog stays usable; with this choice picked it says "Desktop only" and
/// Run stays off. `cargo xtask parity` marks such a dialog Limited.
pub const NO_BROWSER_CHOICE: &[(&str, &str, &str, &str)] = &[(
    "Machine learning model",
    "model",
    "forest",
    "ranger installs in the browser but stops when it runs (webR's build has no threads for it), so a random forest runs only in the desktop app. The other models here run in the browser.",
)];

/// The reason a choice made in the dialog `entry` cannot run in a browser, if
/// `widget` set to `value` is one of [`NO_BROWSER_CHOICE`].
pub fn no_browser_choice(entry: &str, widget: &str, value: &str) -> Option<&'static str> {
    NO_BROWSER_CHOICE
        .iter()
        .find(|(e, w, v, _)| *e == entry && *w == widget && *v == value)
        .map(|(_, _, _, why)| *why)
}

/// Which of `needed` webR cannot provide, with the reason for each.
pub fn no_browser_build(needed: &[&str]) -> Vec<(&'static str, &'static str)> {
    NO_BROWSER_BUILD
        .iter()
        .filter(|(p, _)| needed.contains(p))
        .copied()
        .collect()
}

/// How far an entry has got. `Verified` means its generated R, run in the
/// pinned R, gives the expected result (AGENTS.md section 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Planned,
    Partial,
    Verified,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Planned => "planned",
            Status::Partial => "partial",
            Status::Verified => "verified",
        }
    }
}

/// One menu entry.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub name: &'static str,
    pub area: Area,
    pub status: Status,
}

#[allow(dead_code)]
const fn partial(name: &'static str, area: Area) -> Entry {
    Entry {
        name,
        area,
        status: Status::Partial,
    }
}

const fn verified(name: &'static str, area: Area) -> Entry {
    Entry {
        name,
        area,
        status: Status::Verified,
    }
}

// no entry is planned now; the next planned one is written with it
#[allow(dead_code)]
const fn planned(name: &'static str, area: Area) -> Entry {
    Entry {
        name,
        area,
        status: Status::Planned,
    }
}

/// Every dialog of the catalog, once each (a spec listed in two menus is not
/// repeated).
pub fn all_specs() -> Vec<&'static rcraft_rcodegen::dialog::Spec> {
    let lists: [&[&'static rcraft_rcodegen::dialog::Spec]; 12] = [
        data::SPECS,
        data::OBJECT_SPECS,
        stats::SPECS,
        graphs::SPECS,
        postest::MODEL_SPECS,
        report::MODEL_REPORTS,
        report::TABLE_REPORTS,
        report::REPORT_SPECS,
        examples::SPECS,
        practice::SPECS,
        save::SPECS,
        plot_export::PLOT_SPECS,
    ];
    let mut out: Vec<&'static rcraft_rcodegen::dialog::Spec> = Vec::new();
    for spec in lists.iter().flat_map(|l| l.iter()) {
        if !out.iter().any(|s| s.menu == spec.menu) {
            out.push(spec);
        }
    }
    out
}

/// The inventory. Seeded from ROADMAP.md; grows with each phase.
pub const ENTRIES: &[Entry] = &[
    verified("Use my file", Area::File),
    verified("Example data", Area::File),
    verified("Practice data", Area::File),
    verified("Practice survey data", Area::Help),
    verified("Text file", Area::File),
    verified("Excel workbook", Area::File),
    verified("Stata, SPSS or SAS", Area::File),
    verified("R data", Area::File),
    verified("Parquet", Area::File),
    verified("Feather", Area::File),
    verified("Save workspace", Area::File),
    verified("New variable", Area::Data),
    verified("Recode", Area::Data),
    verified("Convert type", Area::Data),
    verified("Reference level", Area::Data),
    verified("Combine levels", Area::Data),
    verified("Reorder levels", Area::Data),
    verified("Text case and spaces", Area::Data),
    verified("Find and replace text", Area::Data),
    verified("Extract part of text", Area::Data),
    verified("Text to date", Area::Data),
    verified("Date part", Area::Data),
    verified("Filter rows", Area::Data),
    verified("Sort rows", Area::Data),
    verified("Rename variable", Area::Data),
    verified("Variable label", Area::Data),
    verified("Value labels", Area::Data),
    verified("Labelled to factor", Area::Data),
    verified("Rename object", Area::Data),
    verified("Remove object", Area::Data),
    verified("Save object", Area::File),
    verified("Join", Area::Data),
    verified("Append", Area::Data),
    verified("Aggregate", Area::Data),
    verified("Wide to long", Area::Data),
    verified("Long to wide", Area::Data),
    verified("Duplicates", Area::Data),
    verified("Random sample", Area::Data),
    verified("Drop missing values", Area::Data),
    verified("Summary statistics", Area::Statistics),
    verified("Frequency table", Area::Statistics),
    verified("Cross-tabulation", Area::Statistics),
    verified("Correlation", Area::Statistics),
    verified("Missing-data patterns", Area::Statistics),
    verified("Normality test", Area::Statistics),
    verified("One-sample t-test", Area::Statistics),
    verified("Two-sample t-test", Area::Statistics),
    verified("Paired t-test", Area::Statistics),
    verified("Test of proportions", Area::Statistics),
    verified("Exact binomial test", Area::Statistics),
    verified("Fisher's exact test", Area::Statistics),
    verified("Mann-Whitney test", Area::Statistics),
    verified("Wilcoxon signed-rank test", Area::Statistics),
    verified("Kruskal-Wallis test", Area::Statistics),
    verified("Variance test", Area::Statistics),
    verified("Agreement (kappa)", Area::Statistics),
    verified(
        "Agreement of several raters (Fleiss' kappa)",
        Area::Statistics,
    ),
    verified("Reliability (intraclass correlation)", Area::Statistics),
    verified("Linear model", Area::Statistics),
    verified("One-way ANOVA", Area::Statistics),
    verified("Factorial ANOVA", Area::Statistics),
    verified("Logistic model", Area::Statistics),
    verified("Poisson model", Area::Statistics),
    verified("Negative binomial model", Area::Statistics),
    verified("Ordinal model", Area::Statistics),
    verified("Multinomial model", Area::Statistics),
    verified("Fixed-effects regression", Area::Statistics),
    verified("Fixed-effects count or binary model", Area::Statistics),
    verified("Panel model", Area::Statistics),
    verified("Hausman test (fixed or random effects)", Area::Statistics),
    verified("Dynamic panel model (GMM)", Area::Statistics),
    verified("Panel instrumental variables", Area::Statistics),
    verified("Panel unit-root test", Area::Statistics),
    verified("Panel serial-correlation test", Area::Statistics),
    verified("Principal components", Area::Statistics),
    verified("Factor analysis", Area::Statistics),
    verified("Cluster analysis", Area::Statistics),
    verified("Discriminant analysis", Area::Statistics),
    verified("Bootstrap", Area::Statistics),
    verified("Permutation test", Area::Statistics),
    verified("Bayesian regression", Area::Statistics),
    verified("Posterior predictions", Area::Statistics),
    verified("Trace plots and predictive checks", Area::Statistics),
    verified("Compare Bayesian models (loo)", Area::Statistics),
    verified("Kaplan-Meier survival curves", Area::Statistics),
    verified("Log-rank test", Area::Statistics),
    verified("Cox proportional hazards model", Area::Statistics),
    verified("Survival curves from a Cox model", Area::Statistics),
    verified("Competing-risks model", Area::Statistics),
    verified("Parametric survival model", Area::Statistics),
    verified("Survey means and totals", Area::Statistics),
    verified("Survey proportions and tables", Area::Statistics),
    verified("Survey ratios", Area::Statistics),
    verified("Survey quantiles", Area::Statistics),
    verified("Survey regression", Area::Statistics),
    verified("Two-stage least squares", Area::Statistics),
    verified("IV probit or tobit", Area::Statistics),
    verified("Heckman selection model", Area::Statistics),
    verified("Treatment effects", Area::Statistics),
    verified("Structural equation model", Area::Statistics),
    verified("Meta-analysis", Area::Statistics),
    verified("Multivariate meta-analysis", Area::Statistics),
    verified("Linear mixed model", Area::Statistics),
    verified("Logistic or Poisson mixed model", Area::Statistics),
    verified("Mixed model (glmmTMB)", Area::Statistics),
    verified("Intraclass correlation", Area::Statistics),
    verified("ARIMA model", Area::Statistics),
    verified("Autocorrelations", Area::Statistics),
    verified("Unit-root test", Area::Statistics),
    verified("Exponential smoothing", Area::Statistics),
    verified("Vector autoregression", Area::Statistics),
    verified("Forecast", Area::Statistics),
    verified("Time-series plot", Area::Statistics),
    verified("Machine learning model", Area::Statistics),
    verified("Model fit", Area::Statistics),
    verified("Compare models", Area::Statistics),
    verified("Predicted values and residuals", Area::Statistics),
    verified("Model diagnostics", Area::Statistics),
    verified("Diagnostic plots", Area::Statistics),
    verified("Robust standard errors", Area::Statistics),
    verified("Test terms", Area::Statistics),
    verified("Sums of squares (Type II/III)", Area::Statistics),
    verified("Custom contrasts", Area::Statistics),
    verified("Average marginal effects", Area::Statistics),
    verified("Histogram", Area::Graphs),
    verified("Density plot", Area::Graphs),
    verified("Box plot", Area::Graphs),
    verified("Bar chart", Area::Graphs),
    verified("Normal Q-Q plot", Area::Graphs),
    verified("Scatter plot", Area::Graphs),
    verified("Line plot", Area::Graphs),
    verified("Scatter plot matrix", Area::Graphs),
    verified("Heatmap", Area::Graphs),
    verified("Plot builder", Area::Graphs),
    verified("Export plot", Area::Graphs),
    verified("Model table", Area::Reports),
    verified("Export table", Area::Reports),
    verified("Add table to report", Area::Reports),
    verified("Add plot to report", Area::Reports),
    verified("Add text to report", Area::Reports),
    verified("Report contents", Area::Reports),
    verified("Save report", Area::Reports),
    verified("Clear report", Area::Reports),
    verified("Search packages", Area::Packages),
    verified("Browse task views", Area::Packages),
    verified("Describe package", Area::Packages),
    verified("Install package", Area::Packages),
    verified("Installed packages", Area::Packages),
    verified("Update packages", Area::Packages),
    verified("Stata mode switch", Area::Stata),
    verified("Translate Stata code", Area::Stata),
    verified("Translate do-file", Area::Stata),
    verified("Open do-file and run", Area::Stata),
    verified("Do-file dry-run report", Area::Stata),
    verified("Stata and R side by side", Area::Stata),
    verified("Stata differences guide", Area::Stata),
    verified("Help topic", Area::Help),
    verified("Search help", Area::Help),
    verified("Vignettes", Area::Help),
    verified("RCraft manual", Area::Help),
    verified("Plan my analysis", Area::Statistics),
    verified("Save the plan", Area::Statistics),
    verified("Add the plan to the report", Area::Statistics),
    verified("Export the plan as a pre-registration", Area::Statistics),
    verified("Find data", Area::Help),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_dialog_starts_in_the_preferred_style_when_it_offers_it() {
        use rcraft_rcodegen::dialog::{Dialog, Style};
        for spec in all_specs() {
            for preferred in [Style::Base, Style::Tidyverse] {
                let start = spec.start_style(preferred);
                assert!(spec.styles.contains(&start), "{}", spec.entry);
                if spec.styles.contains(&preferred) {
                    assert_eq!(start, preferred, "{}", spec.entry);
                } else {
                    assert_eq!(Some(&start), spec.styles.first(), "{}", spec.entry);
                }
            }
        }
    }

    #[test]
    fn every_dialog_has_a_help_page_with_an_example_and_function_links() {
        let specs = all_specs();
        assert!(specs.len() > 60, "{} dialogs", specs.len());
        let mut without_example: Vec<&str> = Vec::new();
        for spec in specs {
            let page = rcraft_rcodegen::dialog_help::for_spec(spec);
            assert!(!page.about.is_empty(), "{}: no about", spec.entry);
            assert_eq!(page.options.len(), spec.widgets.len(), "{}", spec.entry);
            assert!(
                page.options.iter().all(|o| !o.label.is_empty()),
                "{}: an option has no label",
                spec.entry
            );
            if page.example.is_none() {
                without_example.push(spec.entry);
            }
            assert!(
                !page.functions.is_empty() || page.example.is_none(),
                "{}: code with no function calls",
                spec.entry
            );
        }
        assert!(
            without_example.is_empty(),
            "no example could be made for: {without_example:?}"
        );
    }

    /// Writes every dialog's help page to `RCRAFT_HELP_PAGES` (a file), for
    /// reading them all through (P8.4). Does nothing without it.
    #[test]
    fn help_pages_can_be_written_out_for_review() {
        let Ok(path) = std::env::var("RCRAFT_HELP_PAGES") else {
            return;
        };
        let mut out = String::new();
        for spec in all_specs() {
            let p = rcraft_rcodegen::dialog_help::for_spec(spec);
            out.push_str(&format!(
                "=== {} [{}]
{}
",
                p.title, p.menu, p.about
            ));
            for o in &p.options {
                out.push_str(&format!(
                    "  - {}: {}
",
                    o.label, o.text
                ));
            }
            if !p.needs.is_empty() {
                out.push_str(&format!(
                    "  needs: {}
",
                    p.needs.join(", ")
                ));
            }
            for n in &p.notes {
                out.push_str(&format!(
                    "  note: {n}
"
                ));
            }
            out.push_str(&format!(
                "  example: {}

",
                p.example.as_deref().unwrap_or("(none)")
            ));
        }
        assert!(std::fs::write(path, out).is_ok());
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<&str> = ENTRIES.iter().map(|e| e.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
    }
}
