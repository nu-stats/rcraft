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
    in_model, manual, num, p_label, Card, Elsewhere, LmFacts, Note, Picture, PictureKind, Reading,
    Remedy, Step, Tone, Topic, FOX,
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
        CheckKind::Separation => "Separation",
        CheckKind::Events => "Events per predictor",
        CheckKind::Logit => "Straight in the logit",
        CheckKind::Influence => "Cases that pull the fit",
        CheckKind::Dispersion => "Spread of the counts",
        CheckKind::Counts => "Fit of the counts",
        CheckKind::Zeros => "Zeros",
        CheckKind::Offset => "Offset",
        CheckKind::Theta => "Extra spread",
        CheckKind::Inflation => "Zero part",
    }
}

/// The test a check runs.
pub fn test(kind: CheckKind) -> &'static str {
    match kind {
        CheckKind::Spread => "Breusch–Pagan",
        CheckKind::Normal => "Shapiro–Wilk",
        CheckKind::Form => "RESET",
        CheckKind::Tangle => "VIF",
        CheckKind::Pull | CheckKind::Influence => "Cook's D",
        CheckKind::Separation => "Fitted 0 or 1",
        CheckKind::Events => "Rule of 10",
        CheckKind::Logit => "Box–Tidwell",
        CheckKind::Dispersion => "Dispersion test",
        CheckKind::Counts => "Deviance fit",
        CheckKind::Zeros => "Zero score test",
        CheckKind::Offset => "Named",
        CheckKind::Theta => "Likelihood ratio",
        CheckKind::Inflation => "Vuong",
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

/// A test's p-value under this is strong evidence, not just evidence (the
/// bar for a flag to be called serious).
pub const SERIOUS_P: f64 = 0.001;

/// Whether a flagged check is serious enough to offer another way to fit:
/// a mild flag is named and explained, and nothing else is suggested. The
/// rule is by check (the same for every model type): a test's p under
/// [`SERIOUS_P`]; a VIF of 10 or more; a Cook's D over 1; fewer than 5 events
/// per predictor; Pearson χ² / df of 2 or more (the standard errors at least
/// 41% too small); rows the model calls certain (separation) always. The
/// offset, the negative binomial's θ and the zero part's Vuong test are named, never serious.
pub fn serious(c: &Check) -> bool {
    if c.status != CheckStatus::Look {
        return false;
    }
    let strong = c.p.is_some_and(|p| p < SERIOUS_P);
    match c.kind {
        CheckKind::Spread
        | CheckKind::Normal
        | CheckKind::Form
        | CheckKind::Logit
        | CheckKind::Counts
        | CheckKind::Zeros => strong,
        CheckKind::Tangle => c.number >= 10.0,
        CheckKind::Pull | CheckKind::Influence => c.number > 1.0,
        CheckKind::Events => c.number < 5.0,
        CheckKind::Dispersion => c.number >= 2.0,
        CheckKind::Separation => true,
        CheckKind::Offset | CheckKind::Theta | CheckKind::Inflation => false,
    }
}

/// What a check found, in the words a chip, the table and a card's badge
/// use: "fine", "mild", "serious" or "comes from the design".
pub fn finding(c: &Check) -> &'static str {
    match c.status {
        CheckStatus::Look if serious(c) => "serious",
        CheckStatus::Look => "mild",
        other => status_words(other),
    }
}

/// Where a flag turns serious, for the note on a mild one.
fn serious_rule(kind: CheckKind) -> Option<&'static str> {
    match kind {
        CheckKind::Spread
        | CheckKind::Normal
        | CheckKind::Form
        | CheckKind::Logit
        | CheckKind::Counts
        | CheckKind::Zeros => Some("a p-value under .001"),
        CheckKind::Tangle => Some("a VIF of 10 or more"),
        CheckKind::Pull | CheckKind::Influence => Some("a Cook's D over 1"),
        CheckKind::Events => Some("fewer than 5 events for each predictor"),
        CheckKind::Dispersion => Some("Pearson χ² / df of 2 or more"),
        CheckKind::Separation | CheckKind::Offset | CheckKind::Theta | CheckKind::Inflation => None,
    }
}

/// A card for a check, as the reader should meet it: a mild flag gets no
/// "You could" steps and no "Try" note, only what it means and where it
/// would turn serious; a serious one keeps them. The badge says which.
fn soften(f: &LmFacts, kind: CheckKind, card: Option<Card>) -> Option<Card> {
    let mut card = card?;
    let Some(c) = f.check(kind) else {
        return Some(card);
    };
    card.badge = Some(capital(finding(c)));
    if c.status == CheckStatus::Look && !serious(c) {
        card.actions.clear();
        card.notes.retain(|n| n.lead != "Try:");
        let rule = serious_rule(kind).map_or_else(String::new, |r| {
            format!(" It would count as serious at {r}.")
        });
        let text = if kind == CheckKind::Theta {
            "Nothing is wrong: the model fits as well as a Poisson one would, and its estimates stand. No other way to fit it is suggested.".to_string()
        } else if kind == CheckKind::Inflation {
            "Nothing is wrong: the estimates stand, and the zero part adds little over a plain count model. No other way to fit it is suggested.".to_string()
        } else {
            format!(
                "A mild flag: past its cut, but not far enough to change what the model says, so no other way to fit it is suggested.{rule}"
            )
        };
        card.notes.push(Note {
            tone: Tone::Plain,
            lead: "How much it matters:".into(),
            text,
        });
    }
    Some(card)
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
pub(crate) fn cases_count(k: usize) -> String {
    if k == 1 {
        "one case".into()
    } else {
        format!("{k} cases")
    }
}

/// What a check found, after its test on its chip and in the assumptions
/// table: "fine", "worth a look", "worth a look (4 cases)", "comes from the
/// design". Every check reads alike; its numbers (the exact p, the VIF,
/// Cook's D) are in its card.
pub fn verdict(c: &Check) -> String {
    let words = finding(c);
    let over = c.df1.map_or(0, |k| k.clamp(0.0, 1e9) as usize);
    if c.kind == CheckKind::Separation && c.status == CheckStatus::Look {
        return crate::logit_checks::separation_verdict(c);
    }
    if matches!(c.kind, CheckKind::Pull | CheckKind::Influence) && over > 0 {
        format!("{words} ({})", cases_count(over))
    } else {
        words.to_string()
    }
}

/// "a, b and c".
pub(crate) fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Why there are no checks, after "Model checks", when R left them out on
/// purpose (a weighted model, or one with an offset).
pub fn skipped_note(f: &LmFacts) -> Option<&'static str> {
    match f.checks_skipped.as_str() {
        "weights" => Some(
            "not run for a weighted model: the usual residual checks assume every row \
             counts the same, and they would mislead here.",
        ),
        "offset" => Some(
            "not run for a model with an offset: the usual residual checks do not allow \
             for it, and they would mislead here.",
        ),
        _ => None,
    }
}

/// The checks summed up, after "Model checks": "1 serious (cases that pull
/// the line) · 2 mild (normal residuals, functional form) · 2 fine", or
/// "all 5 fine: no problem found" when nothing is flagged. `None` when R
/// sent no checks.
pub fn summary(f: &LmFacts) -> Option<String> {
    if f.checks.is_empty() {
        return None;
    }
    let none_flagged = f.checks.iter().all(|c| c.status == CheckStatus::Fine);
    if none_flagged {
        return Some(format!("all {} fine: no problem found", f.checks.len()));
    }
    let mut parts = Vec::new();
    for word in ["serious", "mild", "comes from the design", "fine"] {
        let which: Vec<String> = f
            .checks
            .iter()
            .filter(|c| finding(c) == word)
            .map(|c| name(c.kind).to_lowercase())
            .collect();
        if which.is_empty() {
            continue;
        }
        parts.push(if word == "fine" {
            format!("{} {word}", which.len())
        } else {
            let names: Vec<&str> = which.iter().map(String::as_str).collect();
            format!("{} {word} ({})", which.len(), and_list(&names))
        });
    }
    Some(parts.join(" · "))
}

/// The model the steps work on.
pub(crate) fn fit(f: &LmFacts) -> Fit<'_> {
    Fit {
        object: &f.object,
        call: &f.call,
        data: &f.data,
    }
}

pub(crate) fn run(label: &str, hover: &str, code: Option<String>) -> Option<Remedy> {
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

pub(crate) fn correlations(f: &LmFacts) -> Option<Remedy> {
    run(
        "See how they correlate",
        "The correlations between the predictors",
        model_checks::correlations(fit(f)),
    )
}

pub(crate) fn pulling_rows(f: &LmFacts) -> Vec<&str> {
    f.cases.iter().map(|c| c.row.as_str()).collect()
}

fn refit(f: &LmFacts) -> Option<Remedy> {
    run(
        "Refit without them",
        "Fit the model again without these cases and show both side by side",
        model_checks::refit_without(fit(f), &pulling_rows(f)),
    )
}

pub(crate) fn show_in_data(f: &LmFacts) -> Option<Remedy> {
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

/// The "you could" steps of a check that is worth a look.
pub fn remedies(f: &LmFacts, kind: CheckKind) -> Vec<Remedy> {
    if f.is_zeroinfl() {
        return crate::zeroinfl::remedies(f, kind);
    }
    if f.is_count() {
        return crate::poisson_checks::remedies(f, kind);
    }
    let steps = match kind {
        CheckKind::Spread => vec![hc3(f)],
        CheckKind::Normal => vec![boot(f)],
        CheckKind::Form => vec![squares(f)],
        CheckKind::Tangle => vec![correlations(f)],
        CheckKind::Pull => vec![refit(f), hc3(f), show_in_data(f)],
        CheckKind::Separation | CheckKind::Events | CheckKind::Logit | CheckKind::Influence => {
            return crate::logit_checks::remedies(f, kind);
        }
        CheckKind::Dispersion
        | CheckKind::Counts
        | CheckKind::Zeros
        | CheckKind::Offset
        | CheckKind::Theta
        | CheckKind::Inflation => Vec::new(),
    };
    steps.into_iter().flatten().collect()
}

/// "the 32 rows", or "the rows".
fn the_rows(f: &LmFacts) -> String {
    f.n.map_or_else(|| "the rows".into(), |n| format!("the {n:.0} rows"))
}

/// The card for a check, or `None` when R sent none of that kind.
pub fn card(f: &LmFacts, kind: CheckKind, places: usize) -> Option<Card> {
    let card = if f.is_zeroinfl() {
        crate::zeroinfl::card(f, &Topic::Check(kind), places)
    } else if f.is_logistic() {
        crate::logit_checks::card(f, kind, places)
    } else if f.is_count() {
        crate::poisson_checks::card(f, kind, places)
    } else {
        lm_card(f, kind, places)
    };
    soften(f, kind, card)
}

/// A linear model's card for a check (and a logistic model's VIF card).
pub(crate) fn lm_card(f: &LmFacts, kind: CheckKind, places: usize) -> Option<Card> {
    let c = f.check(kind)?;
    let p = || Reading {
        value: c.p.map_or_else(|| "NA".into(), p_label),
        caption: String::new(),
        text: p_meaning(kind, c.p),
    };
    let n = f.n.map_or_else(|| "NA".into(), |n| format!("{n:.0}"));
    let df = |x: Option<f64>| x.map_or_else(|| "NA".into(), |d| format!("{d:.0}"));
    let look = c.status == CheckStatus::Look;
    let mut notes = Vec::new();
    let try_note = |text: String| Note {
        tone: Tone::Warn,
        lead: "Try:".into(),
        text,
    };
    let (lead, readings, raw, rocky, sources) = match kind {
        CheckKind::Separation
        | CheckKind::Events
        | CheckKind::Logit
        | CheckKind::Influence
        | CheckKind::Dispersion
        | CheckKind::Counts
        | CheckKind::Zeros
        | CheckKind::Offset
        | CheckKind::Theta
        | CheckKind::Inflation => {
            return None;
        }
        CheckKind::Spread => {
            if look {
                notes.push(try_note("robust (HC3) standard errors, which don't assume an even spread. The estimates themselves are fine.".into()));
            }
            (
                if look {
                    "The spread changes. The p-values may be off.".to_string()
                } else {
                    "The spread stays even. Nothing to fix.".to_string()
                },
                vec![p()],
                format!(
                    "Breusch–Pagan χ²({}) = {} · {n} rows",
                    df(c.df1),
                    num(c.number, places)
                ),
                crate::rocky::spread(look),
                vec![BREUSCH_PAGAN, KOENKER, MACKINNON_WHITE],
            )
        }
        CheckKind::Normal => {
            if look {
                notes.push(try_note("bootstrap intervals, which don't need a bell shape. The estimates themselves are fine.".into()));
            }
            if f.n.is_some_and(|n| n >= 200.0) {
                notes.push(Note {
                    tone: Tone::Plain,
                    lead: "With many rows:".into(),
                    text: "this test flags tiny departures, and the p-values hold up anyway. Trust the picture.".into(),
                });
            }
            (
                if look {
                    "The misses aren't bell-shaped. The p-values may be off.".to_string()
                } else {
                    "The misses are bell-shaped. Nothing to fix.".to_string()
                },
                vec![p()],
                format!(
                    "Shapiro–Wilk W = {} · {n} rows",
                    num(c.number, places.max(3))
                ),
                crate::rocky::bell(look),
                vec![SHAPIRO_WILK, EFRON_TIBSHIRANI],
            )
        }
        CheckKind::Form => {
            if look {
                notes.push(try_note(
                    "adding a square of a predictor. Until then, a slope averages over a curve."
                        .into(),
                ));
            }
            (
                if look {
                    "The line bends. A curve may fit better.".to_string()
                } else {
                    "A straight line fits. Nothing to fix.".to_string()
                },
                vec![p()],
                format!(
                    "RESET F({}, {}) = {} · {n} rows",
                    df(c.df1),
                    df(c.df2),
                    num(c.number, places)
                ),
                crate::rocky::bend(look),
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
            let lead = match c.status {
                CheckStatus::Fine => "Each predictor's effect can be told apart.".to_string(),
                CheckStatus::Look => {
                    notes.push(try_note("dropping or combining predictors that measure the same thing. The estimates are fine, but their p-values rise.".into()));
                    format!(
                        "{} move together. Their effects are hard to tell apart.",
                        capital(&and_list(&over))
                    )
                }
                CheckStatus::Design => {
                    notes.push(Note {
                        tone: Tone::Plain,
                        lead: "By design:".into(),
                        text: "each shares a variable with another term (a square or an interaction). That is expected; centering the variable lowers it.".into(),
                    });
                    format!(
                        "{} move together, by design. That's expected.",
                        capital(&and_list(&over))
                    )
                }
            };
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
                        "Its uncertainty is {} times what it would be on its own.",
                        num(v.value.max(0.0).sqrt(), places)
                    ),
                })
                .collect();
            (
                lead,
                readings,
                "VIF: over 5 is the usual cut (some use 10). A measure, not a test, so no p-value."
                    .to_string(),
                crate::rocky::tangle(c.status == CheckStatus::Fine),
                vec![FOX_MONETTE, FOX],
            )
        }
        CheckKind::Pull => {
            let rows = pulling_rows(f);
            let lead = if rows.is_empty() {
                "No case pulls the line much on its own.".to_string()
            } else {
                let over = c.df1.map_or(rows.len(), |k| k.clamp(0.0, 1e9) as usize);
                notes.push(try_note("check they're entered right, then refit without them and compare. A case over the cut isn't wrong.".into()));
                if c.number > 1.0 {
                    notes.push(Note {
                        tone: Tone::Warn,
                        lead: "Over 1:".into(),
                        text: format!("{} on its own moves the fit a lot.", c.word),
                    });
                }
                format!(
                    "{} {} the line hard: {}.",
                    capital(&cases_count(over)),
                    if over == 1 { "pulls" } else { "pull" },
                    and_list(&rows)
                )
            };
            let readings = f
                .cases
                .iter()
                .map(|case| Reading {
                    value: num(case.cooks, places),
                    caption: "Cook's D".into(),
                    text: case.row.clone(),
                })
                .collect();
            (
                lead,
                readings,
                format!(
                    "Cook's D: over 4/n = {} is the usual cut. A measure, not a test, so no p-value.",
                    c.cut.map_or_else(|| "NA".into(), |x| num(x, places.max(3)))
                ),
                crate::rocky::pull(!rows.is_empty()),
                vec![COOK, FOX],
            )
        }
    };
    if let Some(text) = seen(f, kind, places) {
        notes.push(Note {
            tone: Tone::Plain,
            lead: "In the picture:".into(),
            text,
        });
    }
    Some(Card {
        title: name(kind).into(),
        context: format!("{} · {}", test(kind), in_model(f)),
        badge: Some(capital(status_words(c.status))),
        lead,
        readings,
        table: None,
        notes,
        read_more: manual("Model checks"),
        elsewhere: ELSEWHERE,
        sources,
        actions: if look { remedies(f, kind) } else { Vec::new() },
        picture: picture(f, kind),
        raw: if raw.ends_with('.') {
            raw
        } else {
            format!("{raw}: the raw numbers behind it.")
        },
        rocky,
    })
}

/// What a test's p says, in plain words.
pub fn p_meaning(kind: CheckKind, p: Option<f64>) -> String {
    let holds = match kind {
        CheckKind::Spread => "the spread stayed even",
        CheckKind::Normal => "the misses were bell-shaped",
        CheckKind::Form => "a straight line fit",
        CheckKind::Logit => "the odds changed in a straight line",
        CheckKind::Dispersion
        | CheckKind::Counts
        | CheckKind::Zeros
        | CheckKind::Theta
        | CheckKind::Inflation => {
            return crate::poisson_checks::p_meaning(kind, p);
        }
        CheckKind::Offset
        | CheckKind::Tangle
        | CheckKind::Pull
        | CheckKind::Separation
        | CheckKind::Events
        | CheckKind::Influence => return String::new(),
    };
    let Some(p) = p else {
        return "R gave no p-value here.".into();
    };
    format!(
        "If {holds}, a result this far out would turn up {}.",
        crate::rocky::one_in(p)
    )
}

/// A check's words in the assumptions table and its card.
pub(crate) struct Words {
    pub(crate) assumption: &'static str,
    pub(crate) estimates: &'static str,
    pub(crate) p_values: &'static str,
}

pub(crate) fn words(kind: CheckKind) -> Words {
    let (assumption, _look_for, estimates, p_values) = match kind {
        CheckKind::Form => (
            "A straight line",
            "A curve in the residuals against the fitted values",
            "Slopes average over a curve, so they can mislead",
            "Can mislead, as the curve sits in the errors",
        ),
        CheckKind::Spread => (
            "Constant spread",
            "A funnel in the residuals against the fitted values",
            "Still unbiased, but less precise",
            "Standard errors and p-values can be off",
        ),
        CheckKind::Normal => (
            "Normal residuals",
            "Points off the line in a normal Q–Q plot",
            "Not biased",
            "Can be off in small samples; fine in large ones",
        ),
        CheckKind::Tangle => (
            "Predictors not tangled",
            "A VIF over 5 (some use 10)",
            "Unbiased, but they swing from sample to sample",
            "Standard errors grow, so p-values rise",
        ),
        CheckKind::Pull => (
            "No case pulls the line",
            "A case far from the rest in its predictors and its outcome",
            "One case can move a slope",
            "Can move with it",
        ),
        CheckKind::Separation => (
            "No separation",
            "Fitted probabilities of 0 or 1, huge coefficients and standard errors, or a fit that did not converge",
            "Drift toward infinity; the reported ones are not to be read",
            "Unreliable: the Wald tests lose power",
        ),
        CheckKind::Events => (
            "Enough events",
            "Fewer than about 10 rows of the rarer outcome per coefficient",
            "Biased away from 0, more so with few events",
            "Intervals can be too narrow or too wide",
        ),
        CheckKind::Logit => (
            "Straight in the logit",
            "x log(x) terms that add to the fit (Box–Tidwell), or a bend in the residuals against the log odds",
            "A coefficient averages over a curve",
            "Can mislead, as the curve sits in the errors",
        ),
        CheckKind::Influence => (
            "No case pulls the fit",
            "A case with a large Cook's distance: an unusual predictor value with a surprising outcome",
            "One case can move a coefficient",
            "Can move with it",
        ),
        CheckKind::Dispersion => (
            "Mean equals variance",
            "Pearson χ² / df over 1.5, or squared misses climbing above the mean",
            "Not biased if the mean is right",
            "Too small when the counts vary more than Poisson (too large when less)",
        ),
        CheckKind::Counts => (
            "Log-linear form",
            "A large deviance for its df, or a curve in the residuals against the fitted log count",
            "Average over a curve or a missing term, so they can mislead",
            "Can mislead, as what is missing sits in the errors",
        ),
        CheckKind::Zeros => (
            "No excess zeros",
            "More rows with a count of 0 than the model expects",
            "Pulled toward lower rates, as zeros blend a second process in",
            "Can be off",
        ),
        CheckKind::Offset => (
            "Exposure counted by the offset",
            "Not tested: whether the offset is the right exposure",
            "Rates shift with a wrong exposure",
            "Unchanged by the offset itself",
        ),
        CheckKind::Inflation => (
            "The zero part earns its place",
            "No clear gain over the same counts without a zero part",
            "Unchanged: the count part is read as before",
            "Close to those of the counts without a zero part when it adds little",
        ),
        CheckKind::Theta => (
            "Counts spread beyond Poisson",
            "No clear extra spread over Poisson, so theta is poorly pinned down",
            "Unchanged: the same log-linear mean as Poisson",
            "Close to Poisson's when there is no extra spread",
        ),
    };
    Words {
        assumption,
        estimates,
        p_values,
    }
}

/// How far the residuals' smooth curve bends: its ends' mean less its
/// middle's, in standardized residuals (over 0 for a U, under for an arch).
pub(crate) fn bend(f: &LmFacts) -> Option<f64> {
    let k = f.smooth.len();
    if k < 6 {
        return None;
    }
    let mean = |ys: &[[f64; 2]]| ys.iter().map(|p| p[1]).sum::<f64>() / ys.len().max(1) as f64;
    let edge = (k * 15 / 100).max(1);
    let ends = (mean(f.smooth.get(..edge)?) + mean(f.smooth.get(k - edge..)?)) / 2.0;
    let middle = mean(
        f.smooth
            .get(k * 35 / 100..(k * 65 / 100).max(k * 35 / 100 + 1))?,
    );
    Some(ends - middle)
}

/// A bend this size is a curve.
pub(crate) const BEND: f64 = 0.25;
/// A band this many times wider at one end is a funnel.
const FUNNEL: f64 = 1.5;
/// Skewness and excess kurtosis this far from 0 show in a Q–Q plot.
const SKEW: f64 = 0.5;
const KURTOSIS: f64 = 1.0;

/// Why the check was flagged, or not, in a short phrase for the
/// assumptions table: a link to its card.
pub fn why(f: &LmFacts, kind: CheckKind) -> String {
    if f.is_zeroinfl() {
        return crate::zeroinfl::why(f, kind);
    }
    let Some(c) = f.check(kind) else {
        return String::new();
    };
    let look = c.status == CheckStatus::Look;
    let ratio = f.shape.as_ref().and_then(|s| s.spread_ratio);
    let skew = f.shape.as_ref().map_or(0.0, |s| s.skew);
    let kurtosis = f.shape.as_ref().map_or(0.0, |s| s.kurtosis);
    let phrase = match kind {
        CheckKind::Separation | CheckKind::Events | CheckKind::Logit | CheckKind::Influence => {
            return if f.is_count() {
                crate::poisson_checks::why(f, kind)
            } else {
                crate::logit_checks::why(f, kind)
            };
        }
        CheckKind::Dispersion
        | CheckKind::Counts
        | CheckKind::Zeros
        | CheckKind::Offset
        | CheckKind::Theta
        | CheckKind::Inflation => {
            return crate::poisson_checks::why(f, kind);
        }
        CheckKind::Spread => match (look, ratio) {
            (true, Some(r)) if r >= FUNNEL => "the band fans out",
            (true, Some(r)) if r <= 1.0 / FUNNEL => "the band narrows",
            (true, _) => "the spread changes",
            (false, Some(r)) if !(1.0 / FUNNEL..FUNNEL).contains(&r) => {
                "not flagged: no clear funnel"
            }
            (false, _) => "not flagged: an even band",
        },
        CheckKind::Normal => match look {
            true if skew > SKEW => "a long upper tail",
            true if skew < -SKEW => "a long lower tail",
            true if kurtosis > KURTOSIS => "heavy tails",
            true => "points off the line",
            false => "not flagged: points near the line",
        },
        CheckKind::Form => match (look, bend(f)) {
            (true, Some(b)) if b > BEND => "a U-shaped curve the line misses",
            (true, Some(b)) if b < -BEND => "an arch the line misses",
            (true, _) => "a curve the line misses",
            (false, _) => "not flagged: no clear curve",
        },
        CheckKind::Tangle => {
            return match c.status {
                CheckStatus::Look => format!("{} over 5", over_five(f).join(", ")),
                CheckStatus::Design => "over 5 by design (a square or interaction)".into(),
                CheckStatus::Fine => "not flagged: every VIF under 5".into(),
            }
        }
        CheckKind::Pull => {
            let over = c.df1.map_or(0, |k| k.clamp(0.0, 1e9) as usize);
            return match over {
                0 => "not flagged: no case over 4/n".into(),
                1 => "1 case pulls hard".into(),
                k => format!("{k} cases pull hard"),
            };
        }
    };
    phrase.into()
}

fn over_five(f: &LmFacts) -> Vec<&str> {
    f.vifs
        .iter()
        .filter(|v| v.value > VIF_CUT)
        .map(|v| v.term.as_str())
        .collect()
}

/// What the check's picture shows, and what that means for the model.
fn seen(f: &LmFacts, kind: CheckKind, places: usize) -> Option<String> {
    let c = f.check(kind)?;
    let look = c.status == CheckStatus::Look;
    Some(match kind {
        CheckKind::Separation
        | CheckKind::Events
        | CheckKind::Logit
        | CheckKind::Influence
        | CheckKind::Dispersion
        | CheckKind::Counts
        | CheckKind::Zeros
        | CheckKind::Offset
        | CheckKind::Theta
        | CheckKind::Inflation => {
            return None;
        }
        CheckKind::Spread => {
            f.points.first()?;
            let ratio = f.shape.as_ref().and_then(|s| s.spread_ratio);
            let (wide, mut text) = match ratio {
                Some(r) if r >= FUNNEL => (true, format!("the band of residuals widens toward the higher fitted values, a funnel: about {} times as wide in the top third as in the bottom third. The model is surer of some predictions than the usual standard errors allow.", num(r, 1))),
                Some(r) if r <= 1.0 / FUNNEL => (true, format!("the band of residuals narrows toward the higher fitted values: about {} times as wide in the bottom third as in the top third. The model is surer of some predictions than the usual standard errors allow.", num(1.0 / r, 1))),
                _ => (false, "an even band around 0 from left to right, with no funnel: the residuals spread about as far for low fitted values as for high ones.".to_string()),
            };
            if wide && !look {
                text.push_str(&format!(" The test finds no clear change, so with {} a difference this size can come by chance.", the_rows(f)));
            } else if !wide && look {
                text.push_str(" The test still finds a change, which can come from a few rows far out at one edge.");
            }
            text
        }
        CheckKind::Normal => {
            f.qq.first()?;
            let shape = f.shape.as_ref()?;
            let mut parts = Vec::new();
            if shape.skew > SKEW {
                parts.push(format!("the points climb above the line at the upper right: the largest residuals are bigger than a normal curve gives, a long upper tail (skewness {})", num(shape.skew, places)));
            } else if shape.skew < -SKEW {
                parts.push(format!("the points drop below the line at the lower left: the most negative residuals are further out than a normal curve gives, a long lower tail (skewness {})", num(shape.skew, places)));
            }
            if shape.kurtosis > KURTOSIS {
                parts.push(format!("the points bend away from the line at both ends: heavier tails than a normal curve (excess kurtosis {})", num(shape.kurtosis, places)));
            } else if shape.kurtosis < -KURTOSIS {
                parts.push(format!("the points flatten at both ends: lighter tails than a normal curve (excess kurtosis {})", num(shape.kurtosis, places)));
            }
            if parts.is_empty() {
                if look {
                    "the points stray from the line only a little, but the test picks it up."
                        .to_string()
                } else {
                    "the points follow the line closely, with small wiggles at the ends: about what a normal curve gives.".to_string()
                }
            } else {
                let mut text = parts.join("; and ");
                text.push_str(if look {
                    ". The slopes are not biased by it; their p-values and intervals lean on the normal curve, more so with few rows."
                } else {
                    ". The test does not find it clear, so it may be chance."
                });
                text
            }
        }
        CheckKind::Form => {
            let b = bend(f)?;
            let mut text = if b > BEND {
                "the smooth curve through the residuals dips below 0 in the middle and rises above it at both ends, a U shape: the outcome bends in a way the straight line misses, so the line runs too high in the middle and too low at both ends.".to_string()
            } else if b < -BEND {
                "the smooth curve through the residuals rises above 0 in the middle and dips below it at both ends, an arch: the outcome bends in a way the straight line misses, so the line runs too low in the middle and too high at both ends.".to_string()
            } else {
                "the smooth curve through the residuals stays near 0 from left to right: no clear curve the line misses.".to_string()
            };
            if b.abs() > BEND && !look {
                text.push_str(" The test does not find it clear, so it may be chance.");
            } else if b.abs() <= BEND && look {
                text.push_str(" The test still finds a curve: a predictor or a term may be missing, or the bend sits in one predictor only.");
            }
            text
        }
        CheckKind::Tangle => {
            let top = f.vifs.iter().max_by(|a, b| a.value.total_cmp(&b.value))?;
            let over = over_five(f);
            let tail = match c.status {
                CheckStatus::Fine => "Every bar is under the line at 5: the predictors overlap too little to blur their slopes.".to_string(),
                CheckStatus::Look => format!("{} {} over the line at 5: {} moves so closely with the others that its slope is hard to tell apart from theirs.", and_list(&over), if over.len() == 1 { "stands" } else { "stand" }, if over.len() == 1 { "it" } else { "each" }),
                CheckStatus::Design => format!("{} {} over the line at 5, but each shares a variable with another term, so the overlap is built in.", and_list(&over), if over.len() == 1 { "stands" } else { "stand" }),
            };
            format!(
                "the tallest bar is {}, at {}: its standard error is {} times what it would be if the other predictors were unrelated to it. {tail}",
                top.term,
                num(top.value, places),
                num(top.value.max(0.0).sqrt(), places)
            )
        }
        CheckKind::Pull => {
            f.points.first()?;
            let cut = c
                .cut
                .map_or_else(String::new, |cut| format!(" ({})", num(cut, places.max(3))));
            if f.cases.is_empty() {
                format!("every bar stays under the 4/n line{cut}: no case moves the fitted line much on its own.")
            } else {
                let named: Vec<String> = f
                    .cases
                    .iter()
                    .map(|case| format!("{} ({})", case.row, num(case.cooks, places)))
                    .collect();
                let named: Vec<&str> = named.iter().map(String::as_str).collect();
                let top = f.cases.first().map_or("", |case| case.row.as_str());
                let over_one = f.cases.iter().filter(|case| case.cooks > 1.0).count();
                let one = if over_one == 0 {
                    "None is over 1, the mark of a case that changes the fit on its own."
                        .to_string()
                } else {
                    format!(
                        "{} over 1: on its own it changes the fit.",
                        cases_count(over_one)
                    )
                };
                format!(
                    "{} {} over the 4/n line{cut}: {}. Leaving out {top} moves the fitted values most. A large Cook's D comes from a case unusual in its predictors, far from the line, or both, so it tugs the slopes toward itself. {one} Refit without them to see how much the findings move.",
                    capital(&cases_count(f.cases.len())),
                    if f.cases.len() == 1 { "rises" } else { "rise" },
                    and_list(&named),
                )
            }
        }
    })
}

/// The picture for a check: the residuals against the fitted values, the
/// normal Q–Q plot, the VIFs or each row's Cook's distance.
pub(crate) fn picture(f: &LmFacts, kind: CheckKind) -> Option<Picture> {
    let resid = || -> Vec<[f64; 2]> { f.points.iter().map(|p| [p.fitted, p.resid]).collect() };
    let picture = match kind {
        CheckKind::Separation
        | CheckKind::Events
        | CheckKind::Logit
        | CheckKind::Influence
        | CheckKind::Dispersion
        | CheckKind::Counts
        | CheckKind::Zeros
        | CheckKind::Offset
        | CheckKind::Theta
        | CheckKind::Inflation => {
            return None;
        }
        CheckKind::Spread | CheckKind::Form => Picture {
            points: resid(),
            level: Some((0.0, "0".into())),
            curve: if kind == CheckKind::Form {
                f.smooth.clone()
            } else {
                Vec::new()
            },
            x_label: "Fitted values".into(),
            y_label: "Standardized residuals".into(),
            ..Picture::default()
        },
        CheckKind::Normal => Picture {
            points: f.qq.clone(),
            line: f.qq_line,
            x_label: "Normal quantiles".into(),
            y_label: "Standardized residuals, sorted".into(),
            ..Picture::default()
        },
        CheckKind::Tangle => Picture {
            kind: PictureKind::Bars,
            points: f
                .vifs
                .iter()
                .enumerate()
                .map(|(i, v)| [i as f64 + 1.0, v.value])
                .collect(),
            marked: f
                .vifs
                .iter()
                .enumerate()
                .filter(|(_, v)| v.value > VIF_CUT)
                .map(|(i, v)| ([i as f64 + 1.0, v.value], v.term.clone()))
                .collect(),
            level: Some((VIF_CUT, "5".into())),
            names: f.vifs.iter().map(|v| v.term.clone()).collect(),
            x_label: String::new(),
            y_label: "VIF".into(),
            ..Picture::default()
        },
        CheckKind::Pull => {
            let cut = f.check(kind).and_then(|c| c.cut);
            Picture {
                kind: PictureKind::Bars,
                points: f
                    .points
                    .iter()
                    .filter_map(|p| Some([p.row as f64, p.cooks?]))
                    .collect(),
                marked: f
                    .cases
                    .iter()
                    .filter_map(|c| Some(([c.index? as f64, c.cooks], c.row.clone())))
                    .collect(),
                level: cut.map(|cut| (cut, "4/n".into())),
                x_label: "Row".into(),
                y_label: "Cook's D".into(),
                ..Picture::default()
            }
        }
    };
    (!picture.points.is_empty()).then_some(picture)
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
    /// The check and its result: "RESET · worth a look".
    pub result: String,
    /// Why it was flagged, or not: "a long upper tail".
    pub why: String,
    pub estimates: &'static str,
    pub p_values: &'static str,
    /// The usual remedy.
    pub try_it: Option<Remedy>,
}

/// The assumptions table: a row for each check R sent, in the order of the
/// chips, then independence, which comes from the design.
pub fn assumptions(f: &LmFacts) -> Vec<Assumption> {
    let mut rows = if f.is_zeroinfl() {
        crate::zeroinfl::assumptions(f)
    } else if f.is_logistic() {
        crate::logit_checks::assumptions(f)
    } else if f.is_count() {
        crate::poisson_checks::assumptions(f)
    } else {
        lm_assumptions(f)
    };
    // a Try link only for a serious flag; a mild one is read, not acted on
    for row in &mut rows {
        if row
            .kind
            .and_then(|k| f.check(k))
            .is_some_and(|c| !serious(c))
        {
            row.try_it = None;
        }
    }
    rows
}

/// A linear model's rows (and a logistic model's VIF row).
fn lm_assumptions(f: &LmFacts) -> Vec<Assumption> {
    let mut rows = Vec::new();
    for kind in CheckKind::ALL {
        let Some(c) = f.check(kind) else { continue };
        let result = format!("{} · {}", test(kind), verdict(c));
        let w = words(kind);
        let try_it = match kind {
            CheckKind::Form => squares(f),
            CheckKind::Spread => hc3(f),
            CheckKind::Normal => boot(f),
            CheckKind::Tangle => correlations(f),
            CheckKind::Pull => refit(f),
            CheckKind::Separation
            | CheckKind::Events
            | CheckKind::Logit
            | CheckKind::Influence
            | CheckKind::Dispersion
            | CheckKind::Counts
            | CheckKind::Zeros
            | CheckKind::Offset
            | CheckKind::Theta
            | CheckKind::Inflation => None,
        };
        // a Try link only for a check that is worth a look
        let try_it = if c.status == CheckStatus::Look {
            try_it
        } else {
            None
        };
        rows.push(Assumption {
            name: w.assumption,
            kind: Some(kind),
            status: c.status,
            result,
            why: why(f, kind),
            estimates: w.estimates,
            p_values: w.p_values,
            try_it,
        });
    }
    if !rows.is_empty() {
        rows.push(Assumption {
            name: "Independent rows",
            kind: None,
            status: CheckStatus::Design,
            result: "Comes from the design: how the rows were collected".into(),
            why: "Not tested: rows from the same person, place or time".into(),
            estimates: "Usually unbiased",
            p_values: "Too small when rows are related",
            try_it: None,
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

    /// The same checks, each flagged far enough to count as serious.
    fn mtcars_serious() -> LmFacts {
        let mut f = mtcars();
        for c in &mut f.checks {
            match c.kind {
                CheckKind::Normal | CheckKind::Form => c.p = Some(0.0004),
                CheckKind::Pull => c.number = 1.4,
                _ => {}
            }
        }
        f
    }

    #[test]
    fn the_checks_line_sums_them_up() {
        let f = mtcars();
        assert_eq!(
            summary(&f).as_deref(),
            Some(
                "3 mild (normal residuals, functional form and cases that pull the line) · 2 fine"
            )
        );
        assert_eq!(
            summary(&mtcars_serious()).as_deref(),
            Some("3 serious (normal residuals, functional form and cases that pull the line) · 2 fine")
        );
        // nothing flagged: said plainly
        let mut clean = mtcars();
        for c in &mut clean.checks {
            c.status = CheckStatus::Fine;
        }
        assert_eq!(
            summary(&clean).as_deref(),
            Some("all 5 fine: no problem found")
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
    fn every_chip_reads_alike_and_the_numbers_are_in_the_card() {
        let f = mtcars();
        let chip = |k| f.check(k).map(verdict).unwrap_or_default();
        assert_eq!(chip(CheckKind::Spread), "fine");
        assert_eq!(chip(CheckKind::Normal), "mild");
        assert_eq!(chip(CheckKind::Form), "mild");
        assert_eq!(chip(CheckKind::Tangle), "fine");
        assert_eq!(chip(CheckKind::Pull), "mild (4 cases)");
        // the exact p by the owner's rule, in the card
        assert_eq!(
            card_of(&f, CheckKind::Normal)
                .readings
                .first()
                .map(|r| r.value.as_str()),
            Some("p-value: 0.01744")
        );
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
        let mut f2 = f.clone();
        f2.checks = vec![tiny];
        assert_eq!(
            card_of(&f2, CheckKind::Spread)
                .readings
                .first()
                .map(|r| r.value.as_str()),
            Some("p-value: < .00001")
        );
        assert_eq!(test(CheckKind::Pull), "Cook's D");
    }

    #[test]
    fn a_serious_check_offers_its_steps_and_a_mild_or_fine_one_none() {
        // mild: said, with where it turns serious, and no steps
        let mild = card_of(&mtcars(), CheckKind::Pull);
        assert_eq!(mild.badge.as_deref(), Some("Mild"));
        assert!(mild.actions.is_empty());
        assert!(!mild.notes.iter().any(|n| n.lead == "Try:"));
        assert!(
            mild.notes.iter().any(|n| n.lead == "How much it matters:"
                && n.text
                    .contains("It would count as serious at a Cook's D over 1.")),
            "{:?}",
            mild.notes
        );
        let f = mtcars_serious();
        let pull = card_of(&f, CheckKind::Pull);
        assert_eq!(pull.badge.as_deref(), Some("Serious"));
        assert!(pull.notes.iter().any(|n| n.lead == "Try:"));
        let labels: Vec<&str> = pull.actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Refit without them",
                "Robust HC3 errors",
                "Show them in Data"
            ]
        );
        let text = pull.lead.clone();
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
        assert!(!spread.notes.iter().any(|n| n.lead == "Try:"));
        assert!(
            spread.raw.starts_with("Breusch–Pagan χ²(3) = "),
            "{}",
            spread.raw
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
        let mut bare = mtcars_serious();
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
        let rows = assumptions(&f);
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
            Some("Breusch–Pagan · fine")
        );
        assert_eq!(
            rows.get(4).map(|r| r.result.as_str()),
            Some("Cook's D · mild (4 cases)")
        );
        // a mild flag has no Try link; a serious one has
        assert!(rows.iter().all(|r| r.try_it.is_none()));
        let rows = assumptions(&mtcars_serious());
        assert!(rows
            .iter()
            .take(5)
            .all(|r| r.try_it.is_some() == (r.status == CheckStatus::Look)));
        let last = rows.last().cloned().unwrap_or_else(|| panic!());
        assert_eq!(last.status, CheckStatus::Design);
        assert_eq!(last.try_it, None);
        assert!(assumptions(&LmFacts::default()).is_empty());
    }

    #[test]
    fn a_tests_p_is_read_out_and_what_significant_means() {
        let f = mtcars();
        let normal = card_of(&f, CheckKind::Normal);
        assert_eq!(
            normal.lead,
            "The misses aren't bell-shaped. The p-values may be off."
        );
        let p = normal
            .readings
            .first()
            .map(|r| r.text.clone())
            .unwrap_or_default();
        assert_eq!(
            p,
            "If the misses were bell-shaped, a result this far out would turn up about 1 time in 57."
        );
        assert!(
            normal.raw.starts_with("Shapiro–Wilk W = "),
            "{}",
            normal.raw
        );
        assert!(normal.rocky.contains("wild haymakers"), "{}", normal.rocky);
        let spread = card_of(&f, CheckKind::Spread);
        assert_eq!(spread.lead, "The spread stays even. Nothing to fix.");
        assert!(spread.rocky.contains("round 15"), "{}", spread.rocky);
        assert!(p_meaning(CheckKind::Form, Some(1e-6)).contains("less than 1 time in 100,000"));
        // VIF and Cook's D have no p, and say so
        let pull = card_of(&f, CheckKind::Pull);
        assert!(
            pull.raw.contains("not a test, so no p-value."),
            "{}",
            pull.raw
        );
        // every card gives the answer, the raw numbers and Rocky
        for kind in f.checks.iter().map(|c| c.kind) {
            let c = card_of(&f, kind);
            assert!(!c.lead.is_empty(), "{kind:?}");
            assert!(c.raw.ends_with('.'), "{kind:?}");
            assert!(!c.rocky.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn why_a_check_was_flagged_follows_its_picture() {
        let mut f = mtcars();
        // without the pictures' numbers: the plain phrase, and no picture
        assert_eq!(why(&f, CheckKind::Normal), "points off the line");
        assert_eq!(why(&f, CheckKind::Pull), "4 cases pull hard");
        assert_eq!(why(&f, CheckKind::Tangle), "not flagged: every VIF under 5");
        assert!(card_of(&f, CheckKind::Normal).picture.is_none());
        f.shape = Some(rcraft_rproto::model::Shape {
            skew: -0.9,
            kurtosis: 0.0,
            spread_ratio: Some(1.0),
        });
        f.qq = vec![[-1.0, -1.4], [0.0, 0.0], [1.0, 0.9]];
        f.smooth = (0..10)
            .map(|i| [f64::from(i), -((f64::from(i) - 4.5).powi(2)) / 10.0 + 1.0])
            .collect();
        assert_eq!(why(&f, CheckKind::Normal), "a long lower tail");
        assert_eq!(why(&f, CheckKind::Form), "an arch the line misses");
        assert_eq!(why(&f, CheckKind::Spread), "not flagged: an even band");
        let normal = card_of(&f, CheckKind::Normal);
        assert_eq!(normal.picture.map(|p| p.points.len()), Some(3));
        let seen: String = normal
            .notes
            .iter()
            .filter(|n| n.lead == "In the picture:")
            .map(|n| n.text.clone())
            .collect();
        assert!(seen.contains("a long lower tail"), "{seen}");
        let tangle = card_of(&f, CheckKind::Tangle);
        let bars = tangle.picture.unwrap_or_else(|| panic!("no VIF bars"));
        assert_eq!(bars.names, ["wt", "hp", "drat"]);
        assert!(bars.marked.is_empty());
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
