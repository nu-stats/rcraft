//! P8.7o Poisson, step 2: a Poisson model's checks in plain words, beside
//! [`crate::checks`] for a linear model and [`crate::logit_checks`] for a
//! logistic one. Under a Poisson model's summary the same "Model checks" line
//! opens chips and an assumptions table for the spread of the counts, the fit
//! of the counts, zeros, cases that pull the fit and the offset, when the
//! model has one.
//!
//! R computes every number with fixed rules in base R (see `poisson_checks`
//! in `crates/rproto/src/bootstrap.R`). Each check reads a number against a
//! usual cut that its card names: a tool for the user to read, never a
//! verdict on the model. The offset is named and not judged.

use rcraft_catalog::logit_checks as logit_steps;
use rcraft_catalog::negbin_checks as nb_steps;
use rcraft_catalog::poisson_checks as steps;
use rcraft_rproto::model::{Check, CheckStatus};

use crate::checks::{
    and_list, bend, cases_count, fit, name, pulling_rows, run, show_in_data, status_words, test,
    verdict, words, Assumption, BEND,
};
use crate::explain::{
    capital, in_model, num, p_label, whole, Card, CheckKind, Elsewhere, LmFacts, ManualLink, Note,
    Picture, PictureKind, Reading, Remedy, Tone, ASA,
};
use crate::logit::AGRESTI;
use crate::logit_checks::{cooks_picture, COOK, PREGIBON};
use crate::poisson::{CAMERON, EXAMPLE, HILBE, OUTPUT};

const CAMERON_TRIVEDI_1990: &str = "Cameron, A. C., & Trivedi, P. K. (1990). Regression-based tests for overdispersion in the Poisson model. Journal of Econometrics, 46(3), 347–364.";
pub(crate) const VENABLES_RIPLEY: &str =
    "Venables, W. N., & Ripley, B. D. (2002). Modern Applied Statistics with S (4th ed.). Springer.";
pub(crate) const HILBE_NB: &str =
    "Hilbe, J. M. (2011). Negative Binomial Regression (2nd ed.). Cambridge University Press.";
const VAN_DEN_BROEK: &str = "van den Broek, J. (1995). A score test for zero inflation in a Poisson distribution. Biometrics, 51(2), 738–743.";

/// A Pearson χ² / df over this is worth a look; the test's p under
/// [`P_CUT`] is too.
pub const DISPERSION_CUT: f64 = 1.5;
/// A p-value under this is worth a look.
pub const P_CUT: f64 = 0.05;
/// A Pearson χ² / df under 1 over this reads as less spread than Poisson.
const UNDER: f64 = 1.0 / DISPERSION_CUT;
/// Expected counts under this make a chi-square approximation rough.
const SMALL: f64 = 5.0;

fn manual(f: &LmFacts) -> ManualLink {
    crate::poisson::manual(f, "Model checks")
}

/// The order of a Poisson model's checks in the assumptions table.
const ORDER: [CheckKind; 5] = [
    CheckKind::Dispersion,
    CheckKind::Counts,
    CheckKind::Zeros,
    CheckKind::Influence,
    CheckKind::Offset,
];

/// The order of a negative binomial model's checks in the assumptions table.
const NB_ORDER: [CheckKind; 6] = [
    CheckKind::Theta,
    CheckKind::Dispersion,
    CheckKind::Counts,
    CheckKind::Zeros,
    CheckKind::Influence,
    CheckKind::Offset,
];

/// "Poisson" or "negative binomial": the model the counts are read against.
fn model_name(f: &LmFacts) -> &'static str {
    if f.is_negbin() {
        "negative binomial"
    } else {
        "Poisson"
    }
}

/// The test a check runs, by the model's own name for it.
fn test_of(f: &LmFacts, kind: CheckKind) -> &'static str {
    match (f.is_negbin(), kind) {
        (true, CheckKind::Dispersion) => "Pearson χ² / df",
        (true, CheckKind::Zeros) => "Zero gap test",
        _ => test(kind),
    }
}

/// How often a p this size turns up, in words.
fn how(p: f64) -> String {
    if p >= 0.995 {
        "almost every time".into()
    } else if p >= 0.5 {
        format!(
            "in about {} of every 100 samples",
            whole((p * 100.0).round())
        )
    } else {
        crate::rocky::one_in(p)
    }
}

/// What a test's p says, in plain words.
pub fn p_meaning(kind: CheckKind, p: Option<f64>) -> String {
    let (holds, what) = match kind {
        CheckKind::Dispersion => (
            "the counts varied just as a Poisson model expects",
            "this much extra spread or more",
        ),
        CheckKind::Counts => (
            "the model fit the counts",
            "a deviance this large or larger",
        ),
        CheckKind::Zeros => (
            "the model gave the right number of zeros",
            "a gap this big, either way,",
        ),
        CheckKind::Theta => (
            "the counts varied just as a Poisson model expects, with no extra spread",
            "a likelihood-ratio chi-square this large or larger",
        ),
        _ => return String::new(),
    };
    match p {
        Some(p) => format!("If {holds}, {what} would turn up {}.", how(p)),
        None => "R gave no p-value here.".into(),
    }
}

fn p_reading(c: &Check) -> Reading {
    Reading {
        value: c.p.map_or_else(|| "NA".into(), p_label),
        caption: String::new(),
        text: p_meaning(c.kind, c.p),
    }
}

fn quasi(f: &LmFacts) -> Option<Remedy> {
    run(
        "Quasi-Poisson refit",
        "Fit the model again as quasi-Poisson beside this one: the same estimates, standard errors scaled by the square root of the dispersion",
        steps::quasi(fit(f)),
    )
}

fn robust(f: &LmFacts) -> Option<Remedy> {
    run(
        "Robust errors",
        "The same coefficients with robust (sandwich) standard errors, written out in base R",
        steps::robust(fit(f)),
    )
}

fn negative_binomial(f: &LmFacts) -> Option<Remedy> {
    run(
        "Negative binomial",
        "Fit a negative binomial model beside this one (MASS, which comes with R) and test the extra spread",
        steps::negative_binomial(fit(f)),
    )
}

fn squares(f: &LmFacts) -> Option<Remedy> {
    let numeric: Vec<&str> = f
        .slopes()
        .filter(|t| t.sd.is_some())
        .map(|t| t.name.as_str())
        .collect();
    run(
        "Try a curve",
        "Add a square of each numeric predictor and test the curve against the straight line in the log count",
        logit_steps::add_squares(fit(f), &numeric),
    )
}

fn refit(f: &LmFacts) -> Option<Remedy> {
    run(
        "Refit without them",
        "Fit the model again without these cases and show both side by side",
        steps::refit_without(fit(f), &pulling_rows(f)),
    )
}

fn counts_table(f: &LmFacts) -> Option<Remedy> {
    run(
        "Counts seen and expected",
        "Print the rows with each count, as the data show them and as the model expects them",
        steps::count_table(fit(f)),
    )
}

/// The "you could" steps of a Poisson model's check that is worth a look.
pub fn remedies(f: &LmFacts, kind: CheckKind) -> Vec<Remedy> {
    if f.is_negbin() {
        return negbin_remedies(f, kind);
    }
    let steps = match kind {
        CheckKind::Dispersion => vec![quasi(f), robust(f), negative_binomial(f)],
        CheckKind::Counts => vec![squares(f), quasi(f)],
        CheckKind::Zeros => vec![negative_binomial(f), counts_table(f)],
        CheckKind::Influence => vec![refit(f), show_in_data(f)],
        _ => Vec::new(),
    };
    steps.into_iter().flatten().collect()
}

/// The "you could" steps of a negative binomial model's check that is worth
/// a look.
fn negbin_remedies(f: &LmFacts, kind: CheckKind) -> Vec<Remedy> {
    let robust = || {
        run(
            "Robust errors",
            "The same coefficients with robust (sandwich) standard errors, written out in base R, with theta held at its estimate",
            nb_steps::robust(fit(f)),
        )
    };
    let squares = || {
        let numeric: Vec<&str> = f
            .slopes()
            .filter(|t| t.sd.is_some())
            .map(|t| t.name.as_str())
            .collect();
        run(
            "Try a curve",
            "Add a square of each numeric predictor and test the curve against the straight line in the log rate",
            nb_steps::add_squares(fit(f), &numeric),
        )
    };
    let steps = match kind {
        CheckKind::Theta => vec![run(
            "Poisson beside it",
            "Fit a Poisson model of the same formula beside this one and test the extra spread",
            nb_steps::poisson_beside(fit(f)),
        )],
        CheckKind::Dispersion | CheckKind::Counts => vec![squares(), robust()],
        CheckKind::Zeros => vec![run(
            "Counts seen and expected",
            "Print the rows with each count, as the data show them and as the model expects them",
            nb_steps::count_table(fit(f)),
        )],
        CheckKind::Influence => vec![refit(f), show_in_data(f)],
        _ => Vec::new(),
    };
    steps.into_iter().flatten().collect()
}

/// The usual remedy, for the assumptions table's Try column.
fn try_it(f: &LmFacts, kind: CheckKind) -> Option<Remedy> {
    remedies(f, kind).into_iter().next()
}

/// More zeros, fewer or about as many as the model expects, by a fixed rule:
/// over or under two thirds / one and a half times, and at least one row
/// apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zeros {
    More,
    Fewer,
    About,
}

fn zeros_of(c: &Check) -> Option<(f64, f64, f64, Zeros)> {
    let (seen, rows, expected) = (c.df1?, c.df2?, c.cut?);
    let how = if seen - expected >= 1.0 && seen > expected * DISPERSION_CUT {
        Zeros::More
    } else if expected - seen >= 1.0 && seen < expected * UNDER {
        Zeros::Fewer
    } else {
        Zeros::About
    };
    Some((seen, rows, expected, how))
}

/// Why a check was flagged, or not, for the assumptions table.
pub fn why(f: &LmFacts, kind: CheckKind) -> String {
    let Some(c) = f.check(kind) else {
        return String::new();
    };
    let look = c.status == CheckStatus::Look;
    match kind {
        CheckKind::Dispersion => {
            let r = num(c.number, 2);
            if look && c.number > c.cut.unwrap_or(DISPERSION_CUT) {
                format!("{r} over 1.5")
            } else if look {
                format!("{r}, and the test finds extra spread")
            } else if c.number < UNDER {
                format!("not flagged: {r}, less spread than {}", model_name(f))
            } else {
                format!("not flagged: {r}, near 1")
            }
        }
        CheckKind::Counts => {
            if look {
                "the deviance is large for its df".into()
            } else {
                "not flagged: the deviance fits its df".into()
            }
        }
        CheckKind::Zeros => match zeros_of(c) {
            Some((seen, _, expected, _)) if look => {
                format!(
                    "{} zeros against {} expected",
                    whole(seen),
                    num(expected, 1)
                )
            }
            Some((seen, _, expected, _)) => format!(
                "not flagged: {} zeros, {} expected",
                whole(seen),
                num(expected, 1)
            ),
            None => String::new(),
        },
        CheckKind::Influence => crate::logit_checks::why(f, kind),
        CheckKind::Theta => {
            let theta = c.cut.map_or_else(|| "NA".into(), |t| num(t, 2));
            let p = c.p.map_or_else(|| "NA".into(), crate::explain::p_value);
            if look {
                format!("theta {theta}: no clear extra spread over Poisson (p-value {p})")
            } else {
                format!("not flagged: theta {theta}, more spread than Poisson (p-value {p})")
            }
        }
        CheckKind::Offset => format!("named, not judged: {}", c.word),
        _ => String::new(),
    }
}

/// A Poisson model's card for a check, or `None` when R sent none of that
/// kind.
pub fn card(f: &LmFacts, kind: CheckKind, places: usize) -> Option<Card> {
    card_of(f, kind, places).map(|c| crate::poisson::negbin_links(c, f))
}

fn card_of(f: &LmFacts, kind: CheckKind, places: usize) -> Option<Card> {
    let c = f.check(kind)?;
    let look = c.status == CheckStatus::Look;
    let m = model_name(f);
    let nb = f.is_negbin();
    let mut notes = Vec::new();
    let mut readings = Vec::new();
    let mut picture = None;
    let plain = |lead: &str, text: String| Note {
        tone: Tone::Plain,
        lead: lead.into(),
        text,
    };
    let try_note = |text: &str| Note {
        tone: Tone::Warn,
        lead: "Try:".into(),
        text: text.into(),
    };
    let (lead, raw, elsewhere, sources): (String, String, Elsewhere, Vec<&'static str>) = match kind
    {
        CheckKind::Dispersion => {
            let ratio = c.number;
            let cut = c.cut.unwrap_or(DISPERSION_CUT);
            let df = c.df1.map_or_else(|| "NA".into(), whole);
            readings.push(Reading {
                    value: num(ratio, places),
                    caption: "Pearson χ² / df".into(),
                    text: format!(
                        "Pearson's chi-square{} over the {df} residual degrees of freedom. About 1 when the counts vary as a {m} model expects; the usual cut for a look is {}.",
                        f.pearson.map_or_else(String::new, |x| format!(", {},", num(x, places))),
                        num(cut, 1)
                    ),
                });
            if c.p.is_some() {
                readings.push(p_reading(c));
            }
            if let Some(d) = f.dispersion {
                readings.push(Reading {
                        value: num(1.0 + d.alpha, places),
                        caption: "variance ÷ mean".into(),
                        text: format!(
                            "Cameron and Trivedi's test regresses ((y − mean)² − y) / mean on a constant: a = {}, SE {}, t = {}{}. The variance is estimated as (1 + a) = {} times the mean. The test is one-sided: more spread than Poisson.",
                            num(d.alpha, places),
                            num(d.se, places),
                            num(d.t, places),
                            f.n.map_or_else(String::new, |n| format!(" on {} df", whole(n - 1.0))),
                            num(1.0 + d.alpha, places)
                        ),
                    });
            }
            picture = spread_picture(f);
            if let Some(text) = spread_seen(f) {
                notes.push(plain("In the picture:", text));
            }
            notes.push(plain(
                "What to look for:",
                format!(
                    "{} a Pearson χ² / df over {}.{}",
                    if nb {
                        "dots well above the dashed curve, or"
                    } else {
                        "dots well above the dashed line, or"
                    },
                    num(cut, 1),
                    if nb {
                        String::new()
                    } else {
                        format!(" The test's p-value under {P_CUT} is a second reason to look.")
                    }
                ),
            ));
            let root = ratio.max(0.0).sqrt();
            notes.push(plain(
                    "What a flag does:",
                    if ratio >= 1.0 {
                        format!(
                            "extra spread leaves the estimates about right but makes the standard errors too small, by about a factor of {} here, so p-values come out too small and intervals too narrow.",
                            num(root, places)
                        )
                    } else {
                        format!(
                            "less spread than {m} leaves the estimates about right and makes the standard errors too large, by about a factor of {} here, so p-values come out too large and intervals too wide.",
                            num(if root > 0.0 { 1.0 / root } else { 0.0 }, places)
                        )
                    },
                ));
            if look && nb {
                notes.push(try_note("a curve in a predictor or a missing term, or robust errors. A negative binomial model already lets the variance grow with the mean, so spread left over often means the mean is missing something."));
            } else if look {
                notes.push(try_note("a quasi-Poisson refit (standard errors scaled by √(Pearson χ² / df)), robust errors, or a negative binomial model, whose variance grows with the mean."));
            }
            (
                if look && ratio > cut {
                    format!(
                            "The counts vary more than a {m} model expects: Pearson χ² / df is {}, over {}.",
                            num(ratio, places),
                            num(cut, 1)
                        )
                } else if look {
                    format!(
                            "The counts vary a little more than a {m} model expects: Pearson χ² / df is {}, and the test picks it up.",
                            num(ratio, places)
                        )
                } else if ratio < UNDER {
                    format!(
                        "The counts vary less than a {m} model expects: Pearson χ² / df is {}.",
                        num(ratio, places)
                    )
                } else {
                    format!(
                        "The counts vary about as a {m} model expects: Pearson χ² / df is {}.",
                        num(ratio, places)
                    )
                },
                if nb {
                    format!(
                        "Pearson χ² / df = {} on {df} df · usual cut {} · theta {}",
                        num(ratio, places),
                        num(cut, 1),
                        f.theta
                            .map_or_else(|| "NA".into(), |t| num(t.value, places))
                    )
                } else {
                    format!(
                            "Pearson χ² / df = {} on {df} df · usual cut {} · dispersion test: a = {}, p one-sided",
                            num(ratio, places),
                            num(cut, 1),
                            f.dispersion.map_or_else(|| "NA".into(), |d| num(d.alpha, places))
                        )
                },
                EXAMPLE,
                if nb {
                    vec![HILBE_NB, VENABLES_RIPLEY, CAMERON, ASA]
                } else {
                    vec![CAMERON_TRIVEDI_1990, CAMERON, HILBE, ASA]
                },
            )
        }
        CheckKind::Counts => {
            let df = c.df1.map_or_else(|| "NA".into(), whole);
            readings.push(Reading {
                    value: num(c.number, places),
                    caption: "residual deviance".into(),
                    text: format!(
                        "The model's residual deviance on {df} residual degrees of freedom. If the model fit the counts, it would be about as large as its degrees of freedom."
                    ),
                });
            readings.push(p_reading(c));
            if let Some(share) = f.counts.and_then(|k| k.small).filter(|s| *s >= 0.2) {
                notes.push(plain(
                        "Small counts:",
                        format!(
                            "{} of the rows have an expected count under {}, where this chi-square approximation is rough. Read the p-value loosely.",
                            pct(share),
                            num(SMALL, 0)
                        ),
                    ));
            }
            picture = residual_picture(f);
            if let Some(text) = residual_seen(f) {
                notes.push(plain("In the picture:", text));
            }
            notes.push(plain(
                "What to look for:",
                "a curve in the smooth line, or well over 5% of the dots beyond ±2.".into(),
            ));
            notes.push(plain(
                    "What a flag does:",
                    format!("a poor fit says the log-linear form misses something: a curve, a term or an interaction, or spread beyond the {m} model's. The estimates then average over what is missing, and the p-values can mislead. This test fails for extra spread too, so read it beside the spread of the counts."),
                ));
            if look {
                notes.push(try_note(if nb {
                    "a curve in a predictor or a missing term, or robust errors."
                } else {
                    "a curve in a predictor, a missing term, or a quasi-Poisson refit if the spread is the cause."
                }));
            }
            (
                if look {
                    format!(
                        "The log-linear model fits the counts less well than a {m} model should."
                    )
                } else {
                    format!("The log-linear model fits the counts about as a {m} model should.")
                },
                format!(
                    "Deviance = {} on {df} df · usual cut: p-value under {P_CUT}",
                    num(c.number, places)
                ),
                OUTPUT,
                vec![AGRESTI, CAMERON, HILBE, ASA],
            )
        }
        CheckKind::Zeros => {
            let (seen, rows, expected, how) = zeros_of(c).unwrap_or((0.0, 0.0, 0.0, Zeros::About));
            readings.push(Reading {
                    value: whole(seen),
                    caption: "zeros seen".into(),
                    text: format!(
                        "Of the {} rows, {} have a count of 0. The model expects about {}: the sum, over the rows, of the chance that its count is 0.",
                        whole(rows),
                        whole(seen),
                        num(expected, 1)
                    ),
                });
            readings.push(Reading {
                    value: num(c.number, places),
                    caption: if nb { "gap χ²" } else { "score χ²" }.into(),
                    text: if nb {
                        "The squared gap between the zeros seen and the zeros expected, over the variance of the number of zeros (the sum, over the rows, of the chance of a zero times the chance of not), on 1 degree of freedom. It counts a gap either way. A rough test: it does not allow for the model's numbers having been estimated.".into()
                    } else {
                        "van den Broek's score test for extra zeros in a Poisson model, on 1 degree of freedom. It counts a gap either way.".into()
                    },
                });
            readings.push(p_reading(c));
            picture = zeros_picture(f, look);
            if picture.is_some() {
                notes.push(plain(
                        "In the picture:",
                        format!(
                            "the bars are the rows seen with each count, the line the rows the model expects. {}",
                            match how {
                                Zeros::More => "The bar at 0 stands above the line: more zeros than the model gives.",
                                Zeros::Fewer => "The bar at 0 falls short of the line: fewer zeros than the model gives.",
                                Zeros::About => "The bar at 0 sits near the line.",
                            }
                        ),
                    ));
            }
            notes.push(plain(
                    "What to look for:",
                    format!("a bar at 0 well over the line (more than 1.5 times the expected zeros, with a p-value under 0.05 on the {}).", if nb { "gap test" } else { "score test" }),
                ));
            notes.push(plain(
                    "What a flag does:",
                    "extra zeros often mean a second process (some rows can never have a count) or extra spread. The model then pulls its expected counts down to cover them: the estimates blend two processes, and the p-values can mislead.".into(),
                ));
            if how == Zeros::Fewer {
                notes.push(plain(
                        "Fewer zeros:",
                        format!("when the data hold no zeros at all, the counts may start at 1 (a zero-truncated count). A {m} model still expects some zeros, so its expected counts run too low. This check does not flag it."),
                    ));
            }
            if look {
                notes.push(try_note(if nb {
                    "a zero-inflated or hurdle model (the pscl package, which RCraft would install only on your yes) separates the zeros. A negative binomial model already allows extra zeros through its spread."
                } else {
                    "a negative binomial model if extra spread is behind the zeros. A zero-inflated or hurdle model (the pscl package, which RCraft would install only on your yes) separates the zeros."
                }));
            }
            (
                match how {
                    Zeros::More => format!(
                        "More zeros than the model expects: {} seen against about {}.",
                        whole(seen),
                        num(expected, 1)
                    ),
                    Zeros::Fewer => format!(
                        "Fewer zeros than the model expects: {} seen against about {}.",
                        whole(seen),
                        num(expected, 1)
                    ),
                    Zeros::About => format!(
                        "About as many zeros as the model expects: {} seen against about {}.",
                        whole(seen),
                        num(expected, 1)
                    ),
                },
                if nb {
                    format!(
                        "Gap χ²(1) = {} · zeros expected = the sum of the chance of a zero, from the negative binomial distribution = {}",
                        num(c.number, places),
                        num(expected, 2)
                    )
                } else {
                    format!(
                        "Score χ²(1) = {} · zeros expected = the sum of exp(−expected count) = {}",
                        num(c.number, places),
                        num(expected, 2)
                    )
                },
                EXAMPLE,
                if nb {
                    vec![HILBE_NB, CAMERON, ASA]
                } else {
                    vec![VAN_DEN_BROEK, CAMERON, HILBE, ASA]
                },
            )
        }
        CheckKind::Theta => {
            let theta = f.theta.map(|t| t.value).or(c.cut);
            let shown = theta.map_or_else(|| "NA".into(), |t| num(t, places));
            readings.push(Reading {
                value: shown.clone(),
                caption: "theta".into(),
                text: format!(
                    "How much the counts spread beyond Poisson: a row's variance is its expected {} plus the square of that over theta. A smaller theta means more spread; a very large one means the counts vary about as Poisson expects.{}",
                    "count",
                    f.theta
                        .and_then(|t| t.se)
                        .map_or_else(String::new, |se| format!(" Its standard error is {}.", num(se, places)))
                ),
            });
            readings.push(Reading {
                value: num(c.number, places),
                caption: "LR χ²".into(),
                text: "The likelihood-ratio test of the extra spread: twice the gap between the negative binomial model's log likelihood and the Poisson model's, on 1 degree of freedom, its p-value halved because Poisson sits on the edge of the negative binomial (theta at infinity).".into(),
            });
            readings.push(p_reading(c));
            notes.push(plain(
                "What to look for:",
                "a p-value of 0.05 or more: the data show no clear extra spread, theta is then poorly pinned down, and a Poisson model may do as well.".into(),
            ));
            notes.push(plain(
                "What a flag does:",
                "the rate ratios barely change, but a negative binomial model with a theta the data cannot pin down gives wide, unsteady intervals. A Poisson model, read beside it, is simpler.".into(),
            ));
            if look {
                notes.push(try_note("a Poisson model beside this one, to compare the estimates, the standard errors and the AIC."));
            }
            (
                if look {
                    format!("The data show no clear extra spread over Poisson: theta is {shown}, and the test does not set it apart.")
                } else {
                    format!("The counts spread more than a Poisson model allows: theta is {shown}, and the test sets it apart from Poisson.")
                },
                format!(
                    "theta = {shown} · LR χ²(1) = {} · p halved · usual cut: p-value under {P_CUT}",
                    num(c.number, places)
                ),
                EXAMPLE,
                vec![HILBE_NB, VENABLES_RIPLEY, CAMERON, ASA],
            )
        }
        CheckKind::Influence => {
            let rows = pulling_rows(f);
            readings.extend(f.cases.iter().map(|case| Reading {
                value: num(case.cooks, places),
                caption: "Cook's D".into(),
                text: case.row.clone(),
            }));
            let lead = if rows.is_empty() {
                "No case pulls the fit much on its own.".to_string()
            } else {
                let over = c.df1.map_or(rows.len(), |k| k.clamp(0.0, 1e9) as usize);
                notes.push(try_note("check they're entered right, then refit without them and compare. A case over the cut isn't wrong: often it's a count the model found unlikely."));
                format!(
                    "{} {} the fit hard: {}.",
                    capital(&cases_count(over)),
                    if over == 1 { "pulls" } else { "pull" },
                    and_list(&rows)
                )
            };
            picture = cooks_picture(f, c);
            notes.push(plain(
                "What to look for:",
                "a bar over the 4/n line, most of all one far above the rest.".into(),
            ));
            notes.push(plain(
                    "What a flag does:",
                    "one case can move a coefficient, and the p-values move with it. A very large count or an unusual predictor value tugs the fit toward itself.".into(),
                ));
            (
                    lead,
                    format!(
                        "Cook's D: over 4/n = {} is the usual cut. A measure, not a test, so no p-value.",
                        c.cut.map_or_else(|| "NA".into(), |x| num(x, places.max(3)))
                    ),
                    OUTPUT,
                    vec![PREGIBON, COOK, HILBE],
                )
        }
        CheckKind::Offset => {
            let (median, low, high) = (c.number, c.df1, c.df2);
            readings.push(Reading {
                    value: c.word.clone(),
                    caption: "offset".into(),
                    text: "Added to the log of each row's expected count with no coefficient of its own (its coefficient is fixed at 1).".into(),
                });
            if let (Some(low), Some(high)) = (low, high) {
                readings.push(Reading {
                        value: num(median.exp(), places),
                        caption: "median exposure".into(),
                        text: format!(
                            "If the offset is the log of the exposure (days, people, miles), the exposure runs from {} to {}, with a median of {}.",
                            num(low.exp(), places),
                            num(high.exp(), places),
                            num(median.exp(), places)
                        ),
                    });
            }
            notes.push(plain(
                    "What it does:",
                    "the coefficients become rates: a rate ratio multiplies the expected count per unit of exposure, not the count itself.".into(),
                ));
            notes.push(plain(
                    "Named, not judged:",
                    "no check can tell whether this is the right exposure. A wrong one shifts every rate.".into(),
                ));
            (
                format!(
                    "The model counts per unit of exposure: its offset is {}.",
                    c.word
                ),
                format!(
                    "Offset {} · median {} from {} to {} on the log scale",
                    c.word,
                    num(median, places),
                    low.map_or_else(|| "NA".into(), |x| num(x, places)),
                    high.map_or_else(|| "NA".into(), |x| num(x, places))
                ),
                EXAMPLE,
                vec![CAMERON, HILBE],
            )
        }
        _ => return None,
    };
    notes.push(yours());
    let rocky = match kind {
        CheckKind::Dispersion => crate::rocky::count_spread(
            look || c.number > c.cut.unwrap_or(DISPERSION_CUT),
            !look && c.number < UNDER,
        ),
        CheckKind::Counts => crate::rocky::count_fit(look),
        CheckKind::Theta => crate::rocky::extra_spread(!look),
        CheckKind::Zeros => {
            let how = zeros_of(c).map(|z| z.3);
            crate::rocky::count_zeros(how == Some(Zeros::More), how == Some(Zeros::Fewer))
        }
        CheckKind::Influence => crate::rocky::pull(c.df1.is_some_and(|k| k >= 1.0)),
        CheckKind::Offset => crate::rocky::exposure(
            &crate::poisson::exposure(f).unwrap_or_else(|| "unit of exposure".into()),
        ),
        _ => String::new(),
    };
    Some(Card {
        title: name(kind).into(),
        context: format!("{} · {}", test_of(f, kind), in_model(f)),
        badge: Some(capital(status_words(c.status))),
        lead,
        readings,
        table: None,
        notes,
        read_more: manual(f),
        elsewhere,
        sources,
        actions: if look { remedies(f, kind) } else { Vec::new() },
        picture,
        raw: if raw.ends_with('.') {
            raw
        } else {
            format!("{raw}: the raw numbers behind it.")
        },
        rocky,
    })
}

/// "3 of 10 rows"-style share: 0.35 reads "35%".
fn pct(share: f64) -> String {
    format!("{}%", whole((share * 100.0).round()))
}

/// The note every Poisson check card ends with: the check is a tool.
fn yours() -> Note {
    Note {
        tone: Tone::Plain,
        lead: "Yours to judge:".into(),
        text: "a check reads a number against a usual cut. Whether it matters depends on your question and your data."
            .into(),
    }
}

/// Each group's average expected count against its average squared miss,
/// with the line where the two are equal.
fn spread_picture(f: &LmFacts) -> Option<Picture> {
    let points: Vec<[f64; 2]> = f.spread.iter().map(|g| [g[0], g[1]]).collect();
    // a negative binomial model's variance is the mean plus its square over
    // theta: a curve in place of the line
    let curve = match f.theta {
        Some(t) if f.is_negbin() && points.len() >= 3 => {
            let hi = points.iter().map(|p| p[0]).fold(0.0_f64, f64::max);
            (0..=40)
                .map(|i| {
                    let x = hi * f64::from(i) / 40.0;
                    [x, x + x * x / t.value]
                })
                .collect()
        }
        _ => Vec::new(),
    };
    (points.len() >= 3).then(|| Picture {
        points,
        line: if f.is_negbin() {
            None
        } else {
            Some((0.0, 1.0))
        },
        curve,
        x_label: "Average expected count".into(),
        y_label: "Average squared miss (the variance)".into(),
        ..Picture::default()
    })
}

fn spread_seen(f: &LmFacts) -> Option<String> {
    let k = f.spread.len();
    let first = f.spread.first()?;
    let last = f.spread.last()?;
    if k < 3 {
        return None;
    }
    let above = f.spread.iter().filter(|g| g[1] > g[0]).count();
    Some(format!(
        "each dot is a group of about {} rows with similar expected counts: its place across is the group's average expected count, its height the average squared miss, an estimate of the variance there. {} {above} of the {k} dots sit above it. In the group with the highest expected counts the variance is {} times the mean ({} against {}).",
        whole(first.get(2).copied().unwrap_or(0.0)),
        match f.theta {
            Some(t) if f.is_negbin() => format!(
                "On the curve the variance is the mean plus its square over theta ({}), as the negative binomial model assumes.",
                num(t.value, 2)
            ),
            _ => "On the dashed line the two are equal, as a Poisson model assumes.".to_string(),
        },
        num(last.get(1).copied().unwrap_or(0.0) / last.first().copied().unwrap_or(1.0).max(f64::MIN_POSITIVE), 2),
        num(last.get(1).copied().unwrap_or(0.0), 2),
        num(last.first().copied().unwrap_or(0.0), 2),
    ))
}

/// The standardized Pearson residuals against the fitted log counts, with
/// R's lowess smooth.
fn residual_picture(f: &LmFacts) -> Option<Picture> {
    let picture = Picture {
        points: f.points.iter().map(|p| [p.fitted, p.resid]).collect(),
        level: Some((0.0, "0".into())),
        curve: f.smooth.clone(),
        x_label: "Fitted log count".into(),
        y_label: "Standardized Pearson residuals".into(),
        ..Picture::default()
    };
    (!picture.points.is_empty()).then_some(picture)
}

fn residual_seen(f: &LmFacts) -> Option<String> {
    let n = f.points.len();
    if n == 0 {
        return None;
    }
    let beyond = f.points.iter().filter(|p| p.resid.abs() > 2.0).count();
    let curve = match bend(f) {
        Some(b) if b > BEND => {
            "the smooth line dips below 0 in the middle and rises at both ends, a U shape"
        }
        Some(b) if b < -BEND => {
            "the smooth line rises above 0 in the middle and falls at both ends, an arch"
        }
        Some(_) => "the smooth line stays near 0 from left to right",
        None => "the smooth line is too short to read",
    };
    Some(format!(
        "each dot is a row: its standardized Pearson residual (how far its count is from the model's expected count, in standard-deviation units) against the model's fitted log count. The dots fall in bands when the counts are small. {} ({}) lie beyond ±2, where about 5% is usual for a model that fits; {curve}.",
        if beyond == 1 { "1 dot".to_string() } else { format!("{beyond} dots") },
        pct(beyond as f64 / n as f64),
    ))
}

/// The rows seen with each count as bars, the rows the model expects as a
/// line; the bar at 0 marked when it is flagged.
fn zeros_picture(f: &LmFacts, look: bool) -> Option<Picture> {
    if f.count_table.is_empty() {
        return None;
    }
    Some(Picture {
        kind: PictureKind::Bars,
        points: f.count_table.iter().map(|r| [r[0], r[1]]).collect(),
        marked: if look {
            f.count_table
                .first()
                .map(|r| ([r[0], r[1]], "zeros".to_string()))
                .into_iter()
                .collect()
        } else {
            Vec::new()
        },
        curve: f.count_table.iter().map(|r| [r[0], r[2]]).collect(),
        x_label: "Count".into(),
        y_label: "Rows with this count (bars seen, line expected)".into(),
        ..Picture::default()
    })
}

/// The assumptions table of a Poisson model: a row for each check R sent,
/// then independence, which comes from the design.
pub fn assumptions(f: &LmFacts) -> Vec<Assumption> {
    let mut rows = Vec::new();
    let order: &[CheckKind] = if f.is_negbin() { &NB_ORDER } else { &ORDER };
    for &kind in order {
        let Some(c) = f.check(kind) else { continue };
        let w = words(kind);
        let (assumption, p_values) = match (f.is_negbin(), kind) {
            (true, CheckKind::Dispersion) => (
                "Variance follows the model",
                "Too small when the counts vary more than the model allows (too large when less)",
            ),
            _ => (w.assumption, w.p_values),
        };
        rows.push(Assumption {
            name: assumption,
            kind: Some(kind),
            status: c.status,
            result: format!("{} · {}", test_of(f, kind), verdict(c)),
            why: why(f, kind),
            estimates: w.estimates,
            p_values,
            try_it: if c.status == CheckStatus::Look {
                try_it(f, kind)
            } else {
                None
            },
        });
    }
    if !rows.is_empty() {
        rows.push(Assumption {
            name: "Independent counts",
            kind: None,
            status: CheckStatus::Design,
            result: "Comes from the design: how the rows were collected".into(),
            why: "Not tested: rows from the same person, place or time".into(),
            estimates: "Usually unbiased",
            p_values: "Too small when counts are related",
            try_it: None,
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::parse_lm;

    /// An overdispersed model with zeros and an offset, in the lines R sends.
    const SIM: &str = "kind\tpoisson\n\
        formula\tclaims ~ age + offset(log(years))\n\
        response\tclaims\t\n\
        data\tcl\n\
        n\t40\n\
        df\t1\t38\n\
        pearson\t95\n\
        offset\tlog(years)\n\
        object\tfit\n\
        call\tglm(formula = claims ~ age, family = poisson, data = cl, offset = log(years))\n\
        counts\t12\t40\t2.1\t9\t3.5\t0.6\n\
        term\t(Intercept)\t-1\t0.2\t-5\t0.00001\t-1.4\t-0.6\tNA\tNA\tNA\t\n\
        term\tage\t0.03\t0.01\t3\t0.003\t0.01\t0.05\tNA\t8\t40\t\n\
        check\tdispersion\tlook\t2.5\t0.0123\t38\tNA\t1.5\t\n\
        disp\t1.4\t0.5\t2.8\n\
        var\t0.8\t0.9\t10\n\
        var\t1.5\t2.5\t10\n\
        var\t2.5\t5\t10\n\
        var\t4\t12\t10\n\
        check\tcounts\tlook\t80\t0.00007\t38\tNA\tNA\t\n\
        check\tzeros\tlook\t9\t0.0012\t12\t40\t5.4\t\n\
        cnt\t0\t12\t5.4\n\
        cnt\t1\t8\t9.1\n\
        cnt\t2\t6\t8\n\
        check\tinfluence\tlook\t0.4\tNA\t2\tNA\t0.1\tA\n\
        case\tA\t0.4\t3\n\
        case\tB\t0.2\t5\n\
        check\toffset\tdesign\t0.5\tNA\t-0.7\t1.6\tNA\tlog(years)\n\
        pt\t3\t1.5\t2.5\t0.4\n\
        pt\t5\t2.5\t-1.2\t0.2\n\
        pt\t7\t0.5\t0.2\t0.01\n";

    fn sim() -> LmFacts {
        parse_lm(SIM).unwrap_or_default()
    }

    fn all_text(c: &Card) -> String {
        let mut out = vec![c.lead.clone()];
        out.extend(
            c.readings
                .iter()
                .map(|r| format!("{} | {} | {}", r.value, r.caption, r.text)),
        );
        out.extend(c.notes.iter().map(|n| format!("{} {}", n.lead, n.text)));
        out.join("\n")
    }

    #[test]
    fn the_chips_and_the_table_read_each_check() {
        let f = sim();
        assert_eq!(f.checks.len(), 5);
        assert_eq!(
            crate::checks::summary(&f).as_deref(),
            Some("2 serious (spread of the counts and fit of the counts) · 2 mild (zeros and cases that pull the fit) · 1 comes from the design (offset)")
        );
        let rows = assumptions(&f);
        let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            [
                "Mean equals variance",
                "Log-linear form",
                "No excess zeros",
                "No case pulls the fit",
                "Exposure counted by the offset",
                "Independent counts"
            ]
        );
        let row = |k| rows.iter().find(|r| r.kind == Some(k)).cloned();
        assert_eq!(
            row(CheckKind::Dispersion).map(|r| r.why),
            Some("2.50 over 1.5".into())
        );
        assert_eq!(
            row(CheckKind::Zeros).map(|r| r.why),
            Some("12 zeros against 5.4 expected".into())
        );
        assert_eq!(
            row(CheckKind::Offset).map(|r| (r.result, r.why)),
            Some((
                "Named · comes from the design".into(),
                "named, not judged: log(years)".into()
            ))
        );
        assert_eq!(
            row(CheckKind::Dispersion)
                .and_then(|r| r.try_it)
                .map(|t| t.label),
            Some("Quasi-Poisson refit".into())
        );
        assert_eq!(
            row(CheckKind::Counts)
                .and_then(|r| r.try_it)
                .map(|t| t.label),
            Some("Try a curve".into())
        );
    }

    #[test]
    fn each_card_reads_its_numbers_and_leaves_the_call_to_the_user() {
        let f = sim();
        let c = card(&f, CheckKind::Dispersion, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(
            t.contains("The counts vary more than a Poisson model expects: Pearson χ² / df is 2.50, over 1.5."),
            "{t}"
        );
        assert!(t.contains("2.50 | Pearson χ² / df | Pearson's chi-square, 95.00, over the 38 residual degrees"), "{t}");
        assert!(t.contains("p-value: 0.01230"), "{t}");
        assert!(
            t.contains("this much extra spread or more would turn up about 1 time in 81."),
            "{t}"
        );
        assert!(
            t.contains("2.40 | variance ÷ mean | Cameron and Trivedi's test"),
            "{t}"
        );
        assert!(t.contains("on 39 df"), "{t}");
        assert!(t.contains("4 of the 4 dots sit above it"), "{t}");
        assert!(
            t.contains("makes the standard errors too small, by about a factor of 1.58"),
            "{t}"
        );
        assert!(t.contains("Yours to judge:"), "{t}");
        assert!(c.rocky.contains("flurry"), "{}", c.rocky);
        assert_eq!(
            c.actions
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            ["Quasi-Poisson refit", "Robust errors", "Negative binomial"]
        );
        assert_eq!(c.picture.as_ref().map(|p| p.line), Some(Some((0.0, 1.0))));
        let c = card(&f, CheckKind::Counts, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(
            t.contains("60% of the rows have an expected count under 5"),
            "{t}"
        );
        assert!(t.contains("This test fails for extra spread too"), "{t}");
        let c = card(&f, CheckKind::Zeros, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(
            t.contains("More zeros than the model expects: 12 seen against about 5.4."),
            "{t}"
        );
        assert!(t.contains("pscl package"), "{t}");
        assert_eq!(c.picture.as_ref().map(|p| p.marked.len()), Some(1));
        assert_eq!(
            c.actions
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            ["Negative binomial", "Counts seen and expected"]
        );
        let c = card(&f, CheckKind::Influence, 2).unwrap_or_else(|| panic!("no card"));
        assert!(all_text(&c).contains("2 cases pull the fit hard: A and B."));
        assert_eq!(
            c.actions
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            ["Refit without them", "Show them in Data"]
        );
        let c = card(&f, CheckKind::Offset, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(t.contains("its offset is log(years)"), "{t}");
        assert!(t.contains("Named, not judged:"), "{t}");
        assert!(c.actions.is_empty());
        assert_eq!(c.badge.as_deref(), Some("Comes from the design"));
        // a linear model's kinds have no Poisson card
        assert!(card(&f, CheckKind::Spread, 2).is_none());
        assert!(card(&LmFacts::default(), CheckKind::Zeros, 2).is_none());
    }

    #[test]
    fn a_fine_model_says_so_and_fewer_zeros_are_named() {
        let text = SIM
            .replace(
                "check\tdispersion\tlook\t2.5\t0.0123",
                "check\tdispersion\tfine\t0.46\t1",
            )
            .replace(
                "check\tzeros\tlook\t9\t0.0012\t12\t40\t5.4",
                "check\tzeros\tfine\t2\t0.15\t0\t40\t3",
            )
            .replace("check\tcounts\tlook", "check\tcounts\tfine");
        let f = parse_lm(&text).unwrap_or_default();
        let c = card(&f, CheckKind::Dispersion, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(
            t.contains(
                "The counts vary less than a Poisson model expects: Pearson χ² / df is 0.46."
            ),
            "{t}"
        );
        assert!(t.contains("p-value: 1.00000"), "{t}");
        assert!(t.contains("almost every time"), "{t}");
        assert!(t.contains("makes the standard errors too large"), "{t}");
        assert!(c.actions.is_empty());
        let c = card(&f, CheckKind::Zeros, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(
            t.contains("Fewer zeros than the model expects: 0 seen against about 3.0."),
            "{t}"
        );
        assert!(t.contains("zero-truncated"), "{t}");
        assert_eq!(
            why(&f, CheckKind::Zeros),
            "not flagged: 0 zeros, 3.0 expected"
        );
        assert_eq!(
            why(&f, CheckKind::Counts),
            "not flagged: the deviance fits its df"
        );
    }

    /// A negative binomial model's lines: theta, a spread check without the
    /// regression test, and zeros expected by the negative binomial.
    const NB: &str = "kind\tnegbin\n\
        formula\tclaims ~ age + offset(log(years))\n\
        response\tclaims\t\n\
        data\tcl\n\
        n\t40\n\
        df\t1\t38\n\
        pearson\t52\n\
        offset\tlog(years)\n\
        theta\t1.8\t0.5\t25\t0.00001\n\
        object\tfit\n\
        call\tMASS::glm.nb(formula = claims ~ age + offset(log(years)), data = cl)\n\
        counts\t12\t40\t2.1\t9\t6.5\t0.6\n\
        term\t(Intercept)\t-1\t0.2\t-5\t0.00001\t-1.4\t-0.6\tNA\tNA\tNA\t\n\
        term\tage\t0.03\t0.01\t3\t0.003\t0.01\t0.05\tNA\t8\t40\t\n\
        check\tdispersion\tlook\t1.8\tNA\t38\tNA\t1.5\t\n\
        var\t0.8\t0.9\t10\n\
        var\t1.5\t2.5\t10\n\
        var\t2.5\t5\t10\n\
        var\t4\t12\t10\n\
        check\ttheta\tfine\t25\t0.00001\t1\tNA\t1.8\t\n\
        check\tcounts\tfine\t40\t0.4\t38\tNA\tNA\t\n\
        check\tzeros\tlook\t6\t0.014\t12\t40\t6.5\t\n\
        cnt\t0\t12\t6.5\n\
        cnt\t1\t8\t9.1\n\
        cnt\t2\t6\t8\n\
        check\toffset\tdesign\t0.5\tNA\t-0.7\t1.6\tNA\tlog(years)\n";

    #[test]
    fn a_negative_binomial_models_checks_speak_of_theta_and_the_negative_binomial() {
        let f = parse_lm(NB).unwrap_or_default();
        assert_eq!(f.checks.len(), 5);
        let rows = assumptions(&f);
        let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            [
                "Counts spread beyond Poisson",
                "Variance follows the model",
                "Log-linear form",
                "No excess zeros",
                "Exposure counted by the offset",
                "Independent counts"
            ]
        );
        assert_eq!(
            why(&f, CheckKind::Theta),
            "not flagged: theta 1.80, more spread than Poisson (p-value 0.00001)"
        );
        assert_eq!(why(&f, CheckKind::Zeros), "12 zeros against 6.5 expected");
        let c = card(&f, CheckKind::Theta, 2).unwrap_or_else(|| panic!("no card"));
        assert_eq!(c.read_more.slug, "u-reading-a-negative-binomial-model");
        assert_eq!(c.elsewhere.url, crate::poisson::UCLA_NEGBIN_R);
        assert!(
            c.lead
                .starts_with("The counts spread more than a Poisson model allows: theta is 1.80"),
            "{}",
            c.lead
        );
        let c = card(&f, CheckKind::Dispersion, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(
            t.contains("vary more than a negative binomial model expects"),
            "{t}"
        );
        assert!(
            !t.contains("Cameron and Trivedi's test") && !t.contains("quasi-Poisson"),
            "{t}"
        );
        assert_eq!(c.elsewhere.url, crate::poisson::UCLA_NEGBIN_R);
        assert!(c
            .picture
            .is_some_and(|p| p.line.is_none() && p.curve.len() > 10));
        let c = card(&f, CheckKind::Zeros, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(t.contains("gap χ²") && t.contains("rough test"), "{t}");
        assert_eq!(c.elsewhere.url, crate::poisson::UCLA_NEGBIN_R);
        // the steps a flagged zeros check offers are the negative binomial's
        let labels: Vec<String> = remedies(&f, CheckKind::Zeros)
            .into_iter()
            .map(|r| r.label)
            .collect();
        assert_eq!(labels, ["Counts seen and expected"]);
    }
}
