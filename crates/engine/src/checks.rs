//! P8.7.2: a linear model's checks in plain words. Under a linear model's
//! summary Results shows a "Model checks" line that sums them up (fine,
//! worth a look, or comes from the design); it opens a strip of chips, one
//! per check with its test and number, and the assumptions table (P8.7k).
//! A chip opens a card; a flagged one offers "you could" steps, R code from
//! [`rcraft_catalog::model_checks`] run as a command.
//!
//! R computes every number with fixed rules in base R (see `lm_checks` in
//! `crates/rproto/src/bootstrap.R`): Breusch–Pagan in Koenker's studentized
//! form, Shapiro–Wilk, Ramsey's RESET with the squares and cubes of the
//! fitted values, variance inflation factors (generalized for a term of
//! several columns) and Cook's distance over 4/n. Exact p values follow the
//! owner's rule, as in [`crate::explain`].

use rcraft_catalog::model_checks::{self, Fit};
pub use rcraft_rproto::model::{Case, Check, CheckKind, CheckStatus, Vif};

use crate::explain::{
    in_model, manual, num, p_label, Card, Elsewhere, LmFacts, Note, Reading, Remedy, Step, Tone,
    FOX,
};

/// UCLA OARC's chapter on regression diagnostics (checked 2026-12-07; listed
/// in `docs/network.md`): influence, normality, spread, collinearity, the
/// model's form and independence, in Stata, with the same ideas as here.
pub const UCLA_DIAGNOSTICS: &str = "https://stats.oarc.ucla.edu/stata/webbooks/reg/chapter2/stata-webbooksregressionwith-statachapter-2-regression-diagnostics/";

const ELSEWHERE: Elsewhere = Elsewhere {
    url: UCLA_DIAGNOSTICS,
    label: "UCLA statistics pages › regression diagnostics",
};

const BREUSCH_PAGAN: &str = "Breusch, T. S., & Pagan, A. R. (1979). A simple test for heteroscedasticity and random coefficient variation. Econometrica, 47(5), 1287–1294.";
const KOENKER: &str = "Koenker, R. (1981). A note on studentizing a test for heteroscedasticity. Journal of Econometrics, 17(1), 107–112.";
const SHAPIRO_WILK: &str = "Shapiro, S. S., & Wilk, M. B. (1965). An analysis of variance test for normality (complete samples). Biometrika, 52(3–4), 591–611.";
const RAMSEY: &str = "Ramsey, J. B. (1969). Tests for specification errors in classical linear least-squares regression analysis. Journal of the Royal Statistical Society: Series B, 31(2), 350–371.";
const FOX_MONETTE: &str = "Fox, J., & Monette, G. (1992). Generalized collinearity diagnostics. Journal of the American Statistical Association, 87(417), 178–183.";
const COOK: &str = "Cook, R. D. (1977). Detection of influential observation in linear regression. Technometrics, 19(1), 15–18.";
const MACKINNON_WHITE: &str = "MacKinnon, J. G., & White, H. (1985). Some heteroskedasticity-consistent covariance matrix estimators with improved finite sample properties. Journal of Econometrics, 29(3), 305–325.";
const EFRON_TIBSHIRANI: &str =
    "Efron, B., & Tibshirani, R. J. (1993). An Introduction to the Bootstrap. Chapman & Hall.";

/// The VIF over which a term is worth a look.
pub const VIF_CUT: f64 = 5.0;

/// A check's name on its chip.
pub fn name(kind: CheckKind) -> &'static str {
    match kind {
        CheckKind::Spread => "Spread",
        CheckKind::Normal => "Normal residuals",
        CheckKind::Form => "Functional form",
        CheckKind::Tangle => "Predictors not tangled",
        CheckKind::Pull => "Cases that pull the line",
    }
}

/// The test a check runs.
pub fn test(kind: CheckKind) -> &'static str {
    match kind {
        CheckKind::Spread => "Breusch–Pagan",
        CheckKind::Normal => "Shapiro–Wilk",
        CheckKind::Form => "RESET",
        CheckKind::Tangle => "VIF",
        CheckKind::Pull => "Cook's D",
    }
}

/// What a check found, in words.
pub fn status_words(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Fine => "fine",
        CheckStatus::Look => "worth a look",
        CheckStatus::Design => "comes from the design",
    }
}

/// The note's tone for a status.
pub fn tone(status: CheckStatus) -> Tone {
    match status {
        CheckStatus::Fine => Tone::Good,
        CheckStatus::Look => Tone::Warn,
        CheckStatus::Design => Tone::Plain,
    }
}

/// "4 cases", "one case".
fn cases_count(k: usize) -> String {
    if k == 1 {
        "one case".into()
    } else {
        format!("{k} cases")
    }
}

/// The number on a check's chip, after its test: "p-value: 0.65969",
/// "max 2.87 (wt)", "max 0.35 · 4 cases".
pub fn chip_number(c: &Check, places: usize) -> String {
    match c.kind {
        CheckKind::Spread | CheckKind::Normal | CheckKind::Form => {
            c.p.map_or_else(|| num(c.number, places), p_label)
        }
        CheckKind::Tangle => format!("max {} ({})", num(c.number, places), c.word),
        CheckKind::Pull => {
            let over = c.df1.map_or(0, |k| k.clamp(0.0, 1e9) as usize);
            if over == 0 {
                format!("max {} · none over 4/n", num(c.number, places))
            } else {
                format!("max {} · {}", num(c.number, places), cases_count(over))
            }
        }
    }
}

/// "a, b and c".
fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The checks summed up, after "Model checks": "3 worth a look (normal
/// residuals, functional form, cases that pull the line) · 2 fine". `None`
/// when R sent no checks.
pub fn summary(f: &LmFacts) -> Option<String> {
    if f.checks.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for status in [CheckStatus::Look, CheckStatus::Design, CheckStatus::Fine] {
        let which: Vec<String> = f
            .checks
            .iter()
            .filter(|c| c.status == status)
            .map(|c| name(c.kind).to_lowercase())
            .collect();
        if which.is_empty() {
            continue;
        }
        let words = status_words(status);
        parts.push(if status == CheckStatus::Fine {
            format!("{} {words}", which.len())
        } else {
            let names: Vec<&str> = which.iter().map(String::as_str).collect();
            format!("{} {words} ({})", which.len(), and_list(&names))
        });
    }
    Some(parts.join(" · "))
}

/// The model the steps work on.
fn fit(f: &LmFacts) -> Fit<'_> {
    Fit {
        object: &f.object,
        call: &f.call,
        data: &f.data,
    }
}

fn run(label: &str, hover: &str, code: Option<String>) -> Option<Remedy> {
    Some(Remedy {
        label: label.into(),
        hover: hover.into(),
        step: Step::Run {
            what: format!("Results > Model checks > {label}"),
            code: code?,
            show: None,
        },
    })
}

fn hc3(f: &LmFacts) -> Option<Remedy> {
    run(
        "Robust HC3 errors",
        "The same coefficients with standard errors that do not assume a constant spread (base R, no package)",
        model_checks::robust_hc3(fit(f)),
    )
}

fn boot(f: &LmFacts) -> Option<Remedy> {
    run(
        "Bootstrap intervals",
        "95% intervals from 2,000 resamples of the rows, which do not assume normal residuals",
        model_checks::bootstrap(fit(f)),
    )
}

fn squares(f: &LmFacts) -> Option<Remedy> {
    let numeric: Vec<&str> = f
        .slopes()
        .filter(|t| t.beta.is_some())
        .map(|t| t.name.as_str())
        .collect();
    run(
        "Try a curve",
        "Add a square of each numeric predictor and test the curve against the straight line",
        model_checks::add_squares(fit(f), &numeric),
    )
}

fn correlations(f: &LmFacts) -> Option<Remedy> {
    run(
        "See how they correlate",
        "The correlations between the predictors",
        model_checks::correlations(fit(f)),
    )
}

fn pulling_rows(f: &LmFacts) -> Vec<&str> {
    f.cases.iter().map(|c| c.row.as_str()).collect()
}

fn refit(f: &LmFacts) -> Option<Remedy> {
    run(
        "Refit without them",
        "Fit the model again without these cases and show both side by side",
        model_checks::refit_without(fit(f), &pulling_rows(f)),
    )
}

fn show_in_data(f: &LmFacts) -> Option<Remedy> {
    let (code, name) = model_checks::show_rows(fit(f), &pulling_rows(f))?;
    Some(Remedy {
        label: "Show them in Data".into(),
        hover: format!("Make {name}, a data frame of these rows, and show it in Data"),
        step: Step::Run {
            what: "Results > Model checks > Show them in Data".into(),
            code,
            show: Some(name),
        },
    })
}

fn clustered(f: &LmFacts) -> Option<Remedy> {
    (!f.object.is_empty()).then(|| Remedy {
        label: "Clustered errors".into(),
        hover: "Open Robust standard errors, where you name the variable whose groups hold related rows. A mixed model is the other usual answer.".into(),
        step: Step::RobustDialog(f.object.clone()),
    })
}

/// The "you could" steps of a check that is worth a look.
pub fn remedies(f: &LmFacts, kind: CheckKind) -> Vec<Remedy> {
    let steps = match kind {
        CheckKind::Spread => vec![hc3(f)],
        CheckKind::Normal => vec![boot(f)],
        CheckKind::Form => vec![squares(f)],
        CheckKind::Tangle => vec![correlations(f)],
        CheckKind::Pull => vec![refit(f), hc3(f), show_in_data(f)],
    };
    steps.into_iter().flatten().collect()
}

/// The words for "p ≥ 0.05" or "p < 0.05".
fn p_side(p: Option<f64>) -> &'static str {
    if p.is_some_and(|p| p < 0.05) {
        "p < 0.05"
    } else {
        "p ≥ 0.05"
    }
}

/// "the 32 rows", or "the rows".
fn the_rows(f: &LmFacts) -> String {
    f.n.map_or_else(|| "the rows".into(), |n| format!("the {n:.0} rows"))
}

/// The card for a check, or `None` when R sent none of that kind.
pub fn card(f: &LmFacts, kind: CheckKind, places: usize) -> Option<Card> {
    let c = f.check(kind)?;
    let p = || Reading {
        value: c.p.map_or_else(|| "NA".into(), p_label),
        caption: String::new(),
        text: "How often a result this far out would turn up by chance if the assumption held."
            .into(),
    };
    let df = |x: Option<f64>| x.map_or_else(|| "NA".into(), |d| format!("{d:.0}"));
    let look = c.status == CheckStatus::Look;
    let mut notes = Vec::new();
    let (lead, readings, section, sources) = match kind {
        CheckKind::Spread => {
            notes.push(if look {
                Note {
                    tone: Tone::Warn,
                    lead: "Worth a look:".into(),
                    text: format!("the spread of the residuals changes with the predictors ({}). The estimates stay unbiased, but the usual standard errors and p-values may be off; robust (HC3) errors do not assume a constant spread.", p_side(c.p)),
                }
            } else {
                Note {
                    tone: Tone::Good,
                    lead: "All well:".into(),
                    text: format!("nothing says the spread changes with the predictors ({}).", p_side(c.p)),
                }
            });
            notes.push(Note {
                tone: Tone::Plain,
                lead: "A test, not a picture:".into(),
                text: "the residuals against the fitted values (Objects > Model > Diagnostic plots) show the funnel, if there is one.".into(),
            });
            (
                "Does the spread of the residuals stay the same across the fitted values? The usual standard errors assume it does.",
                vec![
                    Reading {
                        value: num(c.number, places),
                        caption: format!("BP (χ², {} df)", df(c.df1)),
                        text: "Koenker's form of Breusch–Pagan: the rows times the R² of the squared residuals on the predictors.".into(),
                    },
                    p(),
                ],
                "Model checks",
                vec![BREUSCH_PAGAN, KOENKER, MACKINNON_WHITE],
            )
        }
        CheckKind::Normal => {
            notes.push(if look {
                Note {
                    tone: Tone::Warn,
                    lead: "Worth a look:".into(),
                    text: format!("the residuals stray from a normal curve ({}). That does not bias the estimates, but with {} the p-values and intervals may be off; bootstrap intervals do not assume normal residuals.", p_side(c.p), the_rows(f)),
                }
            } else {
                Note {
                    tone: Tone::Good,
                    lead: "All well:".into(),
                    text: format!("nothing says the residuals stray from a normal curve ({}).", p_side(c.p)),
                }
            });
            if f.n.is_some_and(|n| n >= 200.0) {
                notes.push(Note {
                    tone: Tone::Plain,
                    lead: "With many rows".into(),
                    text: "the test flags departures too small to matter, and the t tests lean on large numbers anyway. Look at the normal Q–Q plot.".into(),
                });
            }
            (
                "Are the residuals roughly normal? The t tests and intervals assume they are, which matters most in small samples.",
                vec![
                    Reading {
                        value: num(c.number, places.max(3)),
                        caption: "W".into(),
                        text: "Shapiro–Wilk's W: 1 for residuals exactly on a normal curve, lower the further they stray.".into(),
                    },
                    p(),
                ],
                "Model checks",
                vec![SHAPIRO_WILK, EFRON_TIBSHIRANI],
            )
        }
        CheckKind::Form => {
            notes.push(if look {
                Note {
                    tone: Tone::Warn,
                    lead: "Worth a look:".into(),
                    text: format!("the squares and cubes of the fitted values help ({}), so the link may be a curve, or a term may be missing. The slopes then average over a curve, and their p-values can mislead.", p_side(c.p)),
                }
            } else {
                Note {
                    tone: Tone::Good,
                    lead: "All well:".into(),
                    text: format!("the squares and cubes of the fitted values add nothing clear ({}): a straight line fits.", p_side(c.p)),
                }
            });
            (
                "Is a straight line the right shape? RESET adds the squares and cubes of the fitted values and asks whether they help.",
                vec![
                    Reading {
                        value: num(c.number, places),
                        caption: format!("F ({} and {} df)", df(c.df1), df(c.df2)),
                        text: "What the squares and cubes add, against the noise left over.".into(),
                    },
                    p(),
                ],
                "Model checks",
                vec![RAMSEY, FOX],
            )
        }
        CheckKind::Tangle => {
            let over: Vec<&str> = f
                .vifs
                .iter()
                .filter(|v| v.value > VIF_CUT)
                .map(|v| v.term.as_str())
                .collect();
            notes.push(match c.status {
                CheckStatus::Fine => Note {
                    tone: Tone::Good,
                    lead: "All well:".into(),
                    text: "every VIF is under 5 (some use 10).".into(),
                },
                CheckStatus::Look => Note {
                    tone: Tone::Warn,
                    lead: "Worth a look:".into(),
                    text: format!("{} over 5. The estimates stay unbiased but swing from sample to sample, and their standard errors grow, so their p-values rise.", and_list(&over)),
                },
                CheckStatus::Design => Note {
                    tone: Tone::Plain,
                    lead: "Comes from the design:".into(),
                    text: format!("{} over 5, but each shares a variable with another term (a square or an interaction). That tangle is built in and is no problem by itself; centering the variable lowers it.", and_list(&over)),
                },
            });
            let readings = f
                .vifs
                .iter()
                .take(8)
                .map(|v| Reading {
                    value: num(v.value, places),
                    caption: if v.df > 1.5 {
                        format!("{} (GVIF^(1/{:.0}))", v.term, v.df)
                    } else {
                        v.term.clone()
                    },
                    text: format!(
                        "Its standard error is {} times what it would be if the other predictors were unrelated to it.",
                        num(v.value.max(0.0).sqrt(), places)
                    ),
                })
                .collect();
            (
                "Do the predictors move together so closely that their slopes are hard to tell apart? A VIF says how many times a slope's variance is inflated by the others.",
                readings,
                "Model checks",
                vec![FOX_MONETTE, FOX],
            )
        }
        CheckKind::Pull => {
            let rows = pulling_rows(f);
            if rows.is_empty() {
                notes.push(Note {
                    tone: Tone::Good,
                    lead: "All well:".into(),
                    text: "no case has a Cook's distance over 4/n.".into(),
                });
            } else {
                let over = c.df1.map_or(rows.len(), |k| k.clamp(0.0, 1e9) as usize);
                let named = if over > rows.len() {
                    format!("{} (the first {} named)", cases_count(over), rows.len())
                } else {
                    cases_count(over)
                };
                notes.push(Note {
                    tone: Tone::Warn,
                    lead: "Worth a look:".into(),
                    text: format!("{named} over 4/n: {}. A case over the cut is not wrong: check it is entered right, then see whether the findings change without it.", and_list(&rows)),
                });
                if c.number > 1.0 {
                    notes.push(Note {
                        tone: Tone::Warn,
                        lead: "Over 1:".into(),
                        text: format!("{} on its own moves the fit a lot.", c.word),
                    });
                }
            }
            let mut readings = Vec::new();
            if let Some(cut) = c.cut {
                readings.push(Reading {
                    value: num(cut, places.max(3)),
                    caption: "4/n".into(),
                    text: format!(
                        "The usual cut for a closer look: 4 divided by {}.",
                        the_rows(f)
                    ),
                });
            }
            readings.extend(f.cases.iter().take(6).map(|case| Reading {
                value: num(case.cooks, places),
                caption: "Cook's D".into(),
                text: case.row.clone(),
            }));
            (
                "Does any case move the fitted line much on its own? Cook's distance measures how far all the fitted values shift when a case is left out.",
                readings,
                "Model checks",
                vec![COOK, FOX],
            )
        }
    };
    Some(Card {
        title: name(kind).into(),
        context: format!("{} · {}", test(kind), in_model(f)),
        badge: Some(capital(status_words(c.status))),
        lead: lead.into(),
        readings,
        table: None,
        notes,
        read_more: manual(section),
        elsewhere: ELSEWHERE,
        sources,
        actions: if look { remedies(f, kind) } else { Vec::new() },
    })
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// One row of the assumptions table (P8.7k).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assumption {
    pub name: &'static str,
    /// The check it comes from, for a click on the row; `None` for
    /// independence, which no test on the residuals settles.
    pub kind: Option<CheckKind>,
    pub status: CheckStatus,
    /// The check and its result: "RESET, p-value: 0.01502".
    pub result: String,
    pub look_for: &'static str,
    pub estimates: &'static str,
    pub p_values: &'static str,
    /// The usual remedy.
    pub try_it: Option<Remedy>,
}

/// The assumptions table: a row for each check R sent, in the order of the
/// chips, then independence, which comes from the design.
pub fn assumptions(f: &LmFacts, places: usize) -> Vec<Assumption> {
    let mut rows = Vec::new();
    for kind in CheckKind::ALL {
        let Some(c) = f.check(kind) else { continue };
        let result = match kind {
            CheckKind::Tangle => format!("Largest VIF {} ({})", num(c.number, places), c.word),
            CheckKind::Pull => format!(
                "Cook's D up to {}; {} over 4/n",
                num(c.number, places),
                c.df1.map_or(0.0, |k| k.max(0.0))
            ),
            _ => format!("{}, {}", test(kind), chip_number(c, places)),
        };
        let (name, look_for, estimates, p_values, try_it) = match kind {
            CheckKind::Form => (
                "A straight line",
                "A curve in the residuals against the fitted values",
                "Slopes average over a curve, so they can mislead",
                "Can mislead, as the curve sits in the errors",
                squares(f),
            ),
            CheckKind::Spread => (
                "Constant spread",
                "A funnel in the residuals against the fitted values",
                "Still unbiased, but less precise",
                "Standard errors and p-values can be off",
                hc3(f),
            ),
            CheckKind::Normal => (
                "Normal residuals",
                "Points off the line in a normal Q–Q plot",
                "Not biased",
                "Can be off in small samples; fine in large ones",
                boot(f),
            ),
            CheckKind::Tangle => (
                "Predictors not tangled",
                "A VIF over 5 (some use 10)",
                "Unbiased, but they swing from sample to sample",
                "Standard errors grow, so p-values rise",
                correlations(f),
            ),
            CheckKind::Pull => (
                "No case pulls the line",
                "A case far from the rest in its predictors and its outcome",
                "One case can move a slope",
                "Can move with it",
                refit(f),
            ),
        };
        rows.push(Assumption {
            name,
            kind: Some(kind),
            status: c.status,
            result: format!("{result} · {}", status_words(c.status)),
            look_for,
            estimates,
            p_values,
            try_it,
        });
    }
    if !rows.is_empty() {
        rows.push(Assumption {
            name: "Independent rows",
            kind: None,
            status: CheckStatus::Design,
            result: "Comes from the design: how the rows were collected".into(),
            look_for: "Rows from the same person, place or time",
            estimates: "Usually unbiased",
            p_values: "Too small when rows are related",
            try_it: clustered(f),
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::parse_lm;

    /// R 4.4.3's checks for `fit <- lm(mpg ~ wt + hp + drat, data = mtcars)`.
    const MTCARS: &str = "kind\tlm\n\
        formula\tmpg ~ wt + hp + drat\n\
        response\tmpg\t\n\
        data\tmtcars\n\
        n\t32\n\
        term\t(Intercept)\t29.3949344581365\t6.15630336511379\t4.77477029879816\t5.13367815303997e-05\t16.7843186779793\t42.0055502382936\tNA\tNA\tNA\t\n\
        term\twt\t-3.22795405462965\t0.796398311619574\t-4.05319047960462\t0.00036429613462881\t-4.85930204386486\t-1.59660606539444\t-0.524048928758645\t0.978457442989742\t3.21725\t\n\
        term\thp\t-0.0322304032498208\t0.00892454338118451\t-3.61143443123059\t0.00117841456578498\t-0.0505115016491007\t-0.013949304850541\t-0.366654711518428\t68.5628684893219\t146.6875\t\n\
        term\tdrat\t1.61504853615887\t1.22698265641299\t1.31627658118686\t0.198755387404911\t-0.898311500096409\t4.12840857241414\t0.143278505562619\t0.534678736071075\t3.5965625\t\n\
        object\tfit\n\
        call\tlm(formula = mpg ~ wt + hp + drat, data = mtcars)\n\
        check\tspread\tfine\t1.59869410024249\t0.659685959976301\t3\tNA\tNA\t\n\
        check\tnormal\tlook\t0.91717652739393\t0.017441982094882\tNA\tNA\tNA\t\n\
        check\tform\tlook\t4.95544015668624\t0.0150215536902512\t2\t26\tNA\t\n\
        vif\twt\t2.86944521411761\t1\n\
        vif\thp\t1.76930767523933\t1\n\
        vif\tdrat\t2.03383663985139\t1\n\
        check\ttangle\tfine\t2.86944521411761\tNA\tNA\tNA\tNA\twt\n\
        check\tpull\tlook\t0.349146804639623\tNA\t4\tNA\t0.125\tChrysler Imperial\n\
        case\tChrysler Imperial\t0.349146804639623\n\
        case\tMaserati Bora\t0.19999111991147\n\
        case\tToyota Corolla\t0.155869909443778\n\
        case\tLotus Europa\t0.153787555490393\n";

    fn mtcars() -> LmFacts {
        parse_lm(MTCARS).unwrap_or_default()
    }

    #[test]
    fn the_checks_line_sums_them_up() {
        let f = mtcars();
        assert_eq!(
            summary(&f).as_deref(),
            Some("3 worth a look (normal residuals, functional form and cases that pull the line) · 2 fine")
        );
        assert_eq!(summary(&LmFacts::default()), None);
        let mut d = mtcars();
        for c in &mut d.checks {
            if c.kind == CheckKind::Tangle {
                c.status = CheckStatus::Design;
            }
        }
        assert!(summary(&d)
            .is_some_and(|s| s.contains("1 comes from the design (predictors not tangled)")));
    }

    #[test]
    fn each_chip_shows_its_test_and_number_by_the_owners_p_rule() {
        let f = mtcars();
        let chip = |k| f.check(k).map(|c| chip_number(c, 2)).unwrap_or_default();
        assert_eq!(chip(CheckKind::Spread), "p-value: 0.65969");
        assert_eq!(chip(CheckKind::Normal), "p-value: 0.01744");
        assert_eq!(chip(CheckKind::Form), "p-value: 0.01502");
        assert_eq!(chip(CheckKind::Tangle), "max 2.87 (wt)");
        assert_eq!(chip(CheckKind::Pull), "max 0.35 · 4 cases");
        let tiny = Check {
            kind: CheckKind::Spread,
            status: CheckStatus::Look,
            number: 40.0,
            p: Some(3e-9),
            df1: Some(3.0),
            df2: None,
            cut: None,
            word: String::new(),
        };
        assert_eq!(chip_number(&tiny, 2), "p-value: < .00001");
        assert_eq!(test(CheckKind::Pull), "Cook's D");
    }

    #[test]
    fn a_flagged_check_offers_its_steps_and_a_fine_one_none() {
        let f = mtcars();
        let pull = card_of(&f, CheckKind::Pull);
        assert_eq!(pull.badge.as_deref(), Some("Worth a look"));
        let labels: Vec<&str> = pull.actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Refit without them",
                "Robust HC3 errors",
                "Show them in Data"
            ]
        );
        let text: String = pull.notes.iter().map(|n| n.text.clone()).collect();
        assert!(
            text.contains("Chrysler Imperial, Maserati Bora, Toyota Corolla and Lotus Europa"),
            "{text}"
        );
        match pull.actions.get(2).map(|a| &a.step) {
            Some(Step::Run { show, code, .. }) => {
                assert_eq!(show.as_deref(), Some("mtcars_cases"));
                assert!(code.contains("\"Lotus Europa\""));
            }
            other => panic!("{other:?}"),
        }
        let spread = card_of(&f, CheckKind::Spread);
        assert!(spread.actions.is_empty());
        assert_eq!(spread.notes.first().map(|n| n.tone), Some(Tone::Good));
        assert_eq!(
            spread.readings.first().map(|r| r.caption.as_str()),
            Some("BP (χ², 3 df)")
        );
        let form = card_of(&f, CheckKind::Form);
        match form.actions.first().map(|a| &a.step) {
            Some(Step::Run { code, .. }) => {
                assert!(code.contains("I(wt^2) + I(hp^2) + I(drat^2)"), "{code}")
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(card_of(&f, CheckKind::Normal).actions.len(), 1);
        assert!(card(&LmFacts::default(), CheckKind::Spread, 2).is_none());
        // no object, no call: only the step that needs no model
        let mut bare = mtcars();
        bare.object.clear();
        bare.call.clear();
        let left: Vec<String> = card_of(&bare, CheckKind::Pull)
            .actions
            .into_iter()
            .map(|a| a.label)
            .collect();
        assert_eq!(left, ["Show them in Data"]);
    }

    fn card_of(f: &LmFacts, kind: CheckKind) -> Card {
        card(f, kind, 2).unwrap_or_else(|| panic!("no card for {kind:?}"))
    }

    #[test]
    fn the_assumptions_table_has_a_row_each_and_independence_last() {
        let f = mtcars();
        let rows = assumptions(&f, 2);
        let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            [
                "Constant spread",
                "Normal residuals",
                "A straight line",
                "Predictors not tangled",
                "No case pulls the line",
                "Independent rows"
            ]
        );
        assert_eq!(
            rows.first().map(|r| r.result.as_str()),
            Some("Breusch–Pagan, p-value: 0.65969 · fine")
        );
        assert_eq!(
            rows.get(4).map(|r| r.result.as_str()),
            Some("Cook's D up to 0.35; 4 over 4/n · worth a look")
        );
        assert!(rows.iter().take(5).all(|r| r.try_it.is_some()));
        let last = rows.last().cloned().unwrap_or_else(|| panic!());
        assert_eq!(last.status, CheckStatus::Design);
        assert_eq!(
            last.try_it.map(|t| t.step),
            Some(Step::RobustDialog("fit".into()))
        );
        assert!(assumptions(&LmFacts::default(), 2).is_empty());
    }

    #[test]
    fn read_more_opens_the_manuals_section_on_the_checks() {
        let c = card_of(&mtcars(), CheckKind::Spread);
        assert_eq!(c.read_more.label, "Reading a linear model › Model checks");
        assert!(
            crate::manual::page(c.read_more.slug).is_some_and(|p| p.text.contains(
                "
## Model checks
"
            ))
        );
    }
}
