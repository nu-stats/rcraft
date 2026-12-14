//! The RCraft manual's volumes, laid out as Stata's manuals are: two guides
//! (Getting Started and the User's Guide, the pages under `docs/manual/`) and
//! reference volumes with an entry for every dialog and for every Stata
//! command Stata mode translates.
//!
//! An entry is made from the code, so it cannot drift from it: a dialog's
//! from its spec and help page (`rcodegen::dialog_help`), a Stata command's
//! from the differences guide (`statatr::differences`). Each is written as a
//! manual page (the same Markdown the pages under `docs/manual/` use), so the
//! Help window shows it and the PDF prints it, and the manual's search finds
//! it. Text written by hand for an entry (remarks and examples, methods and
//! formulas, references) lives in `docs/manual/ref/<slug>.md` and is listed
//! in [`WRITTEN`]; it is added to the entry before "Also see".
//!
//! Only the way Stata's manuals are organised is followed. No text of
//! theirs is used: every word here is RCraft's own.

use std::sync::OnceLock;

use rcraft_rcodegen::dialog_help::{for_spec, DialogHelp};
use rcraft_rcodegen::help::page_of;
use rcraft_statatr::differences::{self, Guide};

use crate::manual::Page;

/// What a volume holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// Pages under `docs/manual/`, by name, in order.
    Guide(&'static [&'static str]),
    /// The dialogs whose menu path starts with one of these (the longest
    /// that fits wins, so a submenu can sit in another volume than its menu).
    Dialogs(&'static [&'static str]),
    /// The Stata commands Stata mode translates.
    Stata,
}

/// One volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volume {
    /// Its short name (`D`), shown in brackets: `[D]`.
    pub code: &'static str,
    pub title: &'static str,
    /// What it holds, in a sentence or two.
    pub about: &'static str,
    pub holds: Holds,
}

impl Volume {
    /// `[D] Data`.
    pub fn label(&self) -> String {
        format!("[{}] {}", self.code, self.title)
    }

    /// The name of its own page (`vol-d`).
    pub fn slug(&self) -> String {
        format!("vol-{}", self.code.to_lowercase())
    }
}

/// Every volume, in the order they are printed.
pub const VOLUMES: &[Volume] = &[
    Volume {
        code: "GS",
        title: "Getting Started",
        about: "What RCraft needs and the first start, the window, a first session \
                step by step, reading your own data, and where to find help.",
        holds: Holds::Guide(&[
            "getting-started",
            "gs-first-session",
            "gs-your-data",
            "gs-help",
        ]),
    },
    Volume {
        code: "U",
        title: "User's Guide",
        about: "How RCraft works: the menus and dialogs, data and labels, the Data \
                tab, the Command window, Stata mode and do-files, packages, \
                projects and reports, preferences, plugins, what RCraft sends, \
                troubleshooting, what each menu holds, and reading a linear model.",
        holds: Holds::Guide(&[
            "index",
            "menus",
            "u-dialogs",
            "u-variables",
            "data-and-properties",
            "command-window",
            "u-stata-mode",
            "packages",
            "projects-and-reporting",
            "u-preferences",
            "u-plugins",
            "u-privacy",
            "u-troubleshooting",
            "data-dialogs",
            "statistics-dialogs",
            "data-sources",
            "u-reading-a-model",
            "u-reading-a-logistic-model",
            "u-reading-a-poisson-model",
            "u-reading-a-negative-binomial-model",
            "u-reading-a-zero-inflated-model",
            "graphs-dialogs",
        ]),
    },
    Volume {
        code: "D",
        title: "Data",
        about: "Reading and saving files, changing variables and rows, combining \
                and reshaping data frames, and the objects in the session.",
        holds: Holds::Dialogs(&[
            "File",
            "Data",
            "Help > Find data",
            "Objects > Rename",
            "Objects > Remove",
            "Objects > Save",
        ]),
    },
    Volume {
        code: "R",
        title: "Statistics",
        about: "Summaries, tests and intervals, linear and generalized models, and \
                what to do with a fitted model: fit, comparisons, predictions, \
                diagnostics, tests, contrasts and marginal effects.",
        holds: Holds::Dialogs(&[
            "Statistics > Descriptives",
            "Statistics > Tests and intervals",
            "Statistics > Linear models",
            "Statistics > Generalized models",
            "Objects > Model",
        ]),
    },
    Volume {
        code: "XT",
        title: "Panel data",
        about: "Fixed and random effects, the Hausman test, dynamic panels, panel \
                instrumental variables, and panel unit-root and serial-correlation tests.",
        holds: Holds::Dialogs(&["Statistics > Panel models"]),
    },
    Volume {
        code: "ST",
        title: "Survival analysis",
        about: "Kaplan-Meier curves, the log-rank test, Cox and parametric models, \
                and competing risks.",
        holds: Holds::Dialogs(&["Statistics > Survival"]),
    },
    Volume {
        code: "SVY",
        title: "Survey data",
        about: "Means, totals, proportions, ratios, quantiles and regression for \
                data from a survey design.",
        holds: Holds::Dialogs(&["Statistics > Survey data"]),
    },
    Volume {
        code: "ME",
        title: "Multilevel models",
        about: "Linear and generalized mixed models, and the intraclass correlation \
                after them.",
        holds: Holds::Dialogs(&[
            "Statistics > Multilevel models",
            "Objects > Model > Intraclass correlation",
        ]),
    },
    Volume {
        code: "TS",
        title: "Time series",
        about: "ARIMA models, autocorrelations, unit-root tests, exponential \
                smoothing, vector autoregression and forecasts.",
        holds: Holds::Dialogs(&["Statistics > Time series", "Objects > Model > Forecast"]),
    },
    Volume {
        code: "MV",
        title: "Multivariate analysis",
        about: "Principal components, factor analysis, cluster analysis and \
                discriminant analysis.",
        holds: Holds::Dialogs(&["Statistics > Multivariate"]),
    },
    Volume {
        code: "CI",
        title: "Causal inference and selection",
        about: "Instrumental variables, selection models and treatment effects.",
        holds: Holds::Dialogs(&[
            "Statistics > Instrumental variables",
            "Statistics > Selection models",
            "Statistics > Treatment effects",
        ]),
    },
    Volume {
        code: "SEM",
        title: "Structural equations and meta-analysis",
        about: "Structural equation models, and meta-analysis of study results.",
        holds: Holds::Dialogs(&[
            "Statistics > Structural equation model",
            "Statistics > Meta-analysis",
            "Statistics > Multivariate meta-analysis",
        ]),
    },
    Volume {
        code: "BAYES",
        title: "Bayesian analysis, resampling and machine learning",
        about: "Bayesian regression and its checks, the bootstrap and permutation \
                tests, and machine-learning models.",
        holds: Holds::Dialogs(&[
            "Statistics > Bayesian regression",
            "Objects > Model > Posterior predictions",
            "Objects > Model > Trace plots and predictive checks",
            "Objects > Model > Compare Bayesian models (loo)",
            "Statistics > Resampling",
            "Statistics > Machine learning model",
        ]),
    },
    Volume {
        code: "G",
        title: "Graphs",
        about: "Every graph dialog, the Plot builder and saving a plot.",
        holds: Holds::Dialogs(&["Graphs"]),
    },
    Volume {
        code: "RPT",
        title: "Reports and tables",
        about: "The session's report, model tables and exporting a table.",
        holds: Holds::Dialogs(&[
            "Reports",
            "Objects > Model > Model table",
            "Objects > Export table",
            "Objects > Add table to report",
        ]),
    },
    Volume {
        code: "SM",
        title: "Stata mode",
        about: "Each Stata command Stata mode runs: what it does, and where R and \
                Stata differ and what the R that RCraft writes does about it.",
        holds: Holds::Stata,
    },
];

/// The volume with this code.
pub fn volume(code: &str) -> Option<&'static Volume> {
    VOLUMES.iter().find(|v| v.code.eq_ignore_ascii_case(code))
}

/// Whether `menu` is `prefix` or sits under it.
fn under(menu: &str, prefix: &str) -> bool {
    menu == prefix
        || menu
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(" > "))
}

/// The volume a dialog's menu path belongs in: the one with the longest
/// prefix that fits.
pub fn volume_of_menu(menu: &str) -> Option<&'static Volume> {
    VOLUMES
        .iter()
        .filter_map(|v| match v.holds {
            Holds::Dialogs(prefixes) => prefixes
                .iter()
                .filter(|p| under(menu, p))
                .map(|p| p.len())
                .max()
                .map(|n| (n, v)),
            _ => None,
        })
        .max_by_key(|(n, _)| *n)
        .map(|(_, v)| v)
}

/// The volume a guide page is in.
pub fn volume_of_page(slug: &str) -> Option<&'static Volume> {
    VOLUMES
        .iter()
        .find(|v| matches!(v.holds, Holds::Guide(pages) if pages.contains(&slug)))
}

/// A name for a page made from words: lower case, a dash between words.
pub fn slugify(words: &str) -> String {
    let mut out = String::new();
    for c in words.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// A dialog's entry's name.
pub fn dialog_slug(entry: &str) -> String {
    format!("ref-{}", slugify(entry))
}

/// A Stata command's entry's name.
pub fn stata_slug(command: &str) -> String {
    format!("stata-{}", slugify(command))
}

/// The Stata commands that do what each dialog does, as Stata mode reads
/// them; each has a page in the differences guide (a test checks). Dialogs
/// with no such command are not listed.
pub const STATA_OF: &[(&str, &[&str])] = &[
    ("Join", &["merge"]),
    ("Append", &["append"]),
    ("Aggregate", &["collapse"]),
    ("Wide to long", &["reshape"]),
    ("Long to wide", &["reshape"]),
    ("Duplicates", &["duplicates"]),
    ("Drop missing values", &["drop"]),
    ("Sort rows", &["sort", "gsort"]),
    ("Filter rows", &["keep", "drop"]),
    ("New variable", &["generate", "egen"]),
    ("Rename variable", &["rename"]),
    ("Variable label", &["label"]),
    ("Value labels", &["label"]),
    ("Labelled to factor", &["decode"]),
    ("Recode", &["recode"]),
    ("Convert type", &["destring", "tostring", "recast"]),
    ("Reference level", &["fvset"]),
    ("Text file", &["import", "insheet"]),
    ("Excel workbook", &["import"]),
    ("Stata, SPSS or SAS", &["use", "import"]),
    ("Save workspace", &["save"]),
    ("Summary statistics", &["summarize", "tabstat"]),
    ("Frequency table", &["tabulate"]),
    ("Cross-tabulation", &["tabulate"]),
    ("Correlation", &["correlate", "pwcorr"]),
    ("Missing-data patterns", &["misstable"]),
    ("Normality test", &["swilk", "sktest"]),
    ("One-sample t-test", &["ttest"]),
    ("Two-sample t-test", &["ttest"]),
    ("Paired t-test", &["ttest"]),
    ("Test of proportions", &["prtest"]),
    ("Exact binomial test", &["bitest"]),
    ("Fisher's exact test", &["tabulate"]),
    ("Mann-Whitney test", &["ranksum"]),
    ("Wilcoxon signed-rank test", &["signrank"]),
    ("Kruskal-Wallis test", &["kwallis"]),
    ("Variance test", &["sdtest", "robvar"]),
    ("Agreement (kappa)", &["kap"]),
    ("Agreement of several raters (Fleiss' kappa)", &["kap"]),
    ("Reliability (intraclass correlation)", &["icc"]),
    ("Linear model", &["regress"]),
    ("One-way ANOVA", &["oneway", "anova"]),
    ("Factorial ANOVA", &["anova"]),
    ("Logistic model", &["logit", "logistic"]),
    ("Poisson model", &["poisson"]),
    ("Negative binomial model", &["nbreg"]),
    ("Ordinal model", &["ologit"]),
    ("Multinomial model", &["mlogit"]),
    ("Model fit", &["estat", "fitstat"]),
    ("Compare models", &["lrtest", "estimates"]),
    ("Predicted values and residuals", &["predict"]),
    ("Model diagnostics", &["estat"]),
    ("Diagnostic plots", &["rvfplot", "avplot"]),
    ("Test terms", &["test", "testparm"]),
    ("Average marginal effects", &["margins"]),
    ("Sums of squares (Type II/III)", &["anova"]),
    ("Custom contrasts", &["contrast"]),
    ("Model table", &["esttab", "estimates"]),
    ("Export table", &["putexcel", "esttab"]),
    ("Fixed-effects regression", &["xtreg", "areg", "reghdfe"]),
    ("Panel model", &["xtreg"]),
    ("Hausman test (fixed or random effects)", &["hausman"]),
    ("Dynamic panel model (GMM)", &["xtdpdsys"]),
    ("Panel unit-root test", &["xtunitroot"]),
    ("Intraclass correlation", &["icc"]),
    ("Kaplan-Meier survival curves", &["sts"]),
    ("Log-rank test", &["sts"]),
    ("Cox proportional hazards model", &["stcox"]),
    ("Parametric survival model", &["streg"]),
    ("Survey means and totals", &["svy", "mean", "total"]),
    ("Survey proportions and tables", &["svy", "proportion"]),
    ("Survey ratios", &["svy", "ratio"]),
    ("Survey regression", &["svy"]),
    ("ARIMA model", &["arima"]),
    ("Autocorrelations", &["corrgram"]),
    ("Unit-root test", &["dfuller", "pperron", "dfgls"]),
    ("Principal components", &["pca"]),
    ("Factor analysis", &["factor"]),
    ("Cluster analysis", &["cluster"]),
    ("Discriminant analysis", &["discrim"]),
    ("Two-stage least squares", &["ivregress"]),
    ("IV probit or tobit", &["ivprobit"]),
    ("Heckman selection model", &["heckman"]),
    ("Bootstrap", &["bootstrap"]),
    ("Permutation test", &["permute"]),
    ("Histogram", &["histogram"]),
    ("Density plot", &["kdensity"]),
    ("Box plot", &["graph"]),
    ("Bar chart", &["graph"]),
    ("Normal Q-Q plot", &["qnorm"]),
    ("Scatter plot", &["twoway"]),
    ("Line plot", &["twoway"]),
    ("Scatter plot matrix", &["graph"]),
];

/// The Stata commands for a dialog.
pub fn stata_of(entry: &str) -> &'static [&'static str] {
    STATA_OF
        .iter()
        .find(|(e, _)| *e == entry)
        .map_or(&[], |(_, c)| *c)
}

/// Text written by hand for an entry, by the entry's name: its remarks and
/// examples, methods and formulas, and references, as `##` sections. Each
/// file is `docs/manual/ref/<slug>.md`.
pub const WRITTEN: &[(&str, &str)] = &[];

/// One line, as a list item or paragraph of a page must be.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A function as a link to R's help when R's help can be asked for it, else
/// as code.
fn function_link(f: &str) -> String {
    if page_of(f).is_some() {
        format!("[{f}](help:{f})")
    } else {
        format!("`{f}`")
    }
}

/// A list of words: `a`, `a and b`, `a, b and c`.
fn and_list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// One generated page, with the volume it is in.
struct Made {
    volume: &'static str,
    slug: String,
    title: String,
    text: String,
}

/// A dialog's entry, as a manual page.
fn dialog_page(help: &DialogHelp, volume: &Volume, also: &[(String, String)]) -> String {
    let mut t = format!("# {}\n\n{}\n\n", help.title, one_line(&help.about));
    // the volume's code stays out of the link: a link's words hold no brackets
    t.push_str(&format!(
        "## Menu\n\n`{}`, in [{}] [{}]({}).\n\n",
        help.menu,
        volume.code,
        volume.title,
        volume.slug()
    ));
    if !help.options.is_empty() {
        t.push_str("## Options\n\n");
        for o in &help.options {
            let text = one_line(&o.text);
            if text.is_empty() {
                t.push_str(&format!("- **{}**\n", one_line(&o.label)));
            } else {
                t.push_str(&format!("- **{}**: {text}\n", one_line(&o.label)));
            }
        }
        t.push('\n');
    }
    t.push_str("## R code\n\n");
    if help.needs.is_empty() {
        t.push_str("It needs base R only.");
    } else {
        let needs: Vec<String> = help.needs.iter().map(|p| format!("`{p}`")).collect();
        t.push_str(&format!(
            "It needs the package{} {}.",
            if needs.len() == 1 { "" } else { "s" },
            and_list(&needs)
        ));
    }
    if let Some((style, more)) = &help.other_style {
        let more: Vec<String> = more.iter().map(|p| format!("`{p}`")).collect();
        if more.is_empty() {
            t.push_str(&format!(" It can also write the {style} style."));
        } else {
            t.push_str(&format!(
                " It can also write the {style} style, which needs {}.",
                and_list(&more)
            ));
        }
    }
    t.push_str("\n\n");
    if let Some(code) = &help.example {
        t.push_str("For example, with invented names, it writes:\n\n```\n");
        t.push_str(code.trim_end());
        t.push_str("\n```\n\n");
    }
    if !help.functions.is_empty() {
        let links: Vec<String> = help.functions.iter().map(|f| function_link(f)).collect();
        t.push_str(&format!(
            "R's help for what it calls: {}.\n\n",
            links.join(", ")
        ));
    }
    let stata = stata_of(&help.title);
    if !stata.is_empty() {
        t.push_str("## Stata equivalent\n\n");
        t.push_str("In Stata mode, the same work is done by:\n\n");
        for c in stata {
            t.push_str(&format!("- [{c}]({})\n", stata_slug(c)));
        }
        t.push('\n');
    }
    if let Some((_, written)) = WRITTEN
        .iter()
        .find(|(slug, _)| *slug == dialog_slug(&help.title))
    {
        t.push_str(written.trim());
        t.push_str("\n\n");
    }
    if !also.is_empty() {
        t.push_str("## Also see\n\n");
        for (slug, title) in also {
            t.push_str(&format!("- [{title}]({slug})\n"));
        }
    }
    t
}

/// A Stata command's entry, as a manual page.
fn stata_page(g: &Guide, dialogs: &[(String, String)]) -> String {
    let mut t = format!("# {}\n\n{}\n\n", g.command, one_line(g.about));
    if !g.points.is_empty() {
        t.push_str("## Where R and Stata differ\n\n");
        for p in g.points {
            t.push_str(&format!(
                "- **{}**: {}\n",
                one_line(p.topic),
                one_line(p.text)
            ));
        }
        t.push('\n');
    }
    if !dialogs.is_empty() {
        t.push_str("## Also see\n\nThe dialogs that do the same work:\n\n");
        for (slug, title) in dialogs {
            t.push_str(&format!("- [{title}]({slug})\n"));
        }
    }
    t
}

/// A volume's own page: what it holds, and a link to each entry.
fn volume_page(v: &Volume, entries: &[(String, String)]) -> String {
    let mut t = format!("# {}\n\n{}\n\n", v.label(), v.about);
    if let Holds::Guide(pages) = v.holds {
        for slug in pages {
            if let Some(p) = crate::manual::PAGES.iter().find(|p| p.slug == *slug) {
                t.push_str(&format!("- [{}]({})\n", p.title, p.slug));
            }
        }
    } else {
        t.push_str(&format!("It has {} entries.\n\n", entries.len()));
        for (slug, title) in entries {
            t.push_str(&format!("- [{title}]({slug})\n"));
        }
    }
    t
}

struct Built {
    pages: Vec<Page>,
    /// Each volume's code, with its own page and its entries, by place in `pages`.
    volumes: Vec<(&'static str, usize, Vec<usize>)>,
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn built() -> &'static Built {
    static BUILT: OnceLock<Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        // the dialogs, in the catalog's order, each in its volume
        let specs = rcraft_catalog::all_specs();
        let helps: Vec<(DialogHelp, &'static Volume)> = specs
            .iter()
            .filter_map(|s| Some((for_spec(*s), volume_of_menu(s.menu)?)))
            .collect();
        let mut made: Vec<Made> = Vec::new();
        for (help, volume) in &helps {
            // also see: the other dialogs on the same submenu
            let parent = help.menu.rsplit_once(" > ").map_or("", |(p, _)| p);
            let also: Vec<(String, String)> = helps
                .iter()
                .filter(|(h, _)| {
                    h.title != help.title
                        && h.menu.rsplit_once(" > ").map_or("", |(p, _)| p) == parent
                })
                .take(12)
                .map(|(h, _)| (dialog_slug(&h.title), h.title.clone()))
                .collect();
            made.push(Made {
                volume: volume.code,
                slug: dialog_slug(&help.title),
                title: help.title.clone(),
                text: dialog_page(help, volume, &also),
            });
        }
        // the Stata commands, in the guide's order, past the general page
        for g in differences::GUIDES
            .iter()
            .filter(|g| g.command != "general")
        {
            let dialogs: Vec<(String, String)> = helps
                .iter()
                .filter(|(h, _)| stata_of(&h.title).contains(&g.command))
                .map(|(h, _)| (dialog_slug(&h.title), h.title.clone()))
                .collect();
            made.push(Made {
                volume: "SM",
                slug: stata_slug(g.command),
                title: g.command.to_string(),
                text: stata_page(g, &dialogs),
            });
        }
        let mut pages = Vec::new();
        let mut volumes = Vec::new();
        for v in VOLUMES {
            let mine: Vec<&Made> = made.iter().filter(|m| m.volume == v.code).collect();
            let list: Vec<(String, String)> = mine
                .iter()
                .map(|m| (m.slug.clone(), m.title.clone()))
                .collect();
            let own = pages.len();
            pages.push(Page {
                slug: leak(v.slug()),
                title: leak(v.label()),
                text: leak(volume_page(v, &list)),
            });
            let mut entries = Vec::new();
            for m in mine {
                // two dialogs of one name keep the first
                if pages.iter().any(|p: &Page| p.slug == m.slug) {
                    continue;
                }
                entries.push(pages.len());
                pages.push(Page {
                    slug: leak(m.slug.clone()),
                    title: leak(m.title.clone()),
                    text: leak(m.text.clone()),
                });
            }
            volumes.push((v.code, own, entries));
        }
        Built { pages, volumes }
    })
}

/// Every page made here: each volume's own page, then its entries.
pub fn pages() -> &'static [Page] {
    &built().pages
}

/// A volume's own page and its entries, in order (none for a guide, whose
/// pages are under `docs/manual/`).
pub fn volume_pages(code: &str) -> Option<(&'static Page, Vec<&'static Page>)> {
    let b = built();
    let (_, own, entries) = b
        .volumes
        .iter()
        .find(|(c, _, _)| c.eq_ignore_ascii_case(code))?;
    let own = b.pages.get(*own)?;
    Some((
        own,
        entries.iter().filter_map(|k| b.pages.get(*k)).collect(),
    ))
}

/// The volume a page is in: a guide page's, a volume's own, or an entry's.
pub fn volume_of(slug: &str) -> Option<&'static Volume> {
    if let Some(v) = volume_of_page(slug) {
        return Some(v);
    }
    let b = built();
    b.volumes.iter().find_map(|(code, own, entries)| {
        let here = std::iter::once(own)
            .chain(entries)
            .any(|k| b.pages.get(*k).is_some_and(|p| p.slug == slug));
        if here {
            volume(code)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_lower_case_words_with_dashes() {
        assert_eq!(slugify("Agreement (kappa)"), "agreement-kappa");
        assert_eq!(
            slugify("Sums of squares (Type II/III)"),
            "sums-of-squares-type-ii-iii"
        );
        assert_eq!(slugify("  "), "");
        assert_eq!(dialog_slug("Sort rows"), "ref-sort-rows");
        assert_eq!(stata_slug("_pctile"), "stata-pctile");
    }

    #[test]
    fn a_submenu_can_sit_in_another_volume_than_its_menu() {
        let code = |menu: &str| volume_of_menu(menu).map(|v| v.code);
        assert_eq!(code("Data > Sort rows"), Some("D"));
        assert_eq!(code("Objects > Model > Test terms"), Some("R"));
        assert_eq!(code("Objects > Model > Forecast"), Some("TS"));
        assert_eq!(
            code("Objects > Model > Posterior predictions"),
            Some("BAYES")
        );
        assert_eq!(code("Statistics > Panel models > Panel model"), Some("XT"));
        // a prefix fits whole words only
        assert_eq!(code("Datasets > x"), None);
        assert_eq!(code("Nowhere"), None);
    }
}
