//! P8.7o: cards that read a logistic model's numbers in plain words, the
//! counterpart of [`crate::explain`] for `glm(..., family = binomial)` with
//! the logit link. Each card is a general explanation of the number it is
//! about, with this model's numbers filled in by fixed rules ([`LmFacts`]
//! with `kind` [`ModelKind::Logistic`]); it reads nothing else and asks no
//! service. Exact p values follow the owner's rule ([`p_label`]).
//!
//! [`ModelKind::Logistic`]: rcraft_rproto::model::ModelKind::Logistic

use crate::explain::{
    apa_p, capital, card_step, count_words, how_often, in_model, link_lead, num, p_label,
    predictors, response_words, rows, stars_card, term_words, unit, unpinned, whole, Card,
    Elsewhere, LmFacts, ManualLink, Measure, Note, Reading, TermFacts, Tone, Topic, ALTMAN, APA,
    ASA, GELMAN_HILL,
};

/// The manual page the logistic cards' Read more opens.
pub const MANUAL_PAGE: &str = "u-reading-a-logistic-model";

/// UCLA OARC's annotated logistic regression output (checked 2026-12-09;
/// listed in `docs/network.md`): Stata's printout read line by line, the
/// same numbers as R's.
pub const UCLA_LOGIT_OUTPUT: &str =
    "https://stats.oarc.ucla.edu/stata/output/logistic-regression-analysis/";
/// UCLA OARC's FAQ on reading odds ratios (checked 2026-12-09).
pub const UCLA_ODDS_RATIOS: &str = "https://stats.oarc.ucla.edu/other/mult-pkg/faq/general/faq-how-do-i-interpret-odds-ratios-in-logistic-regression/";
/// UCLA OARC's FAQ on pseudo R-squareds (checked 2026-12-09).
pub const UCLA_PSEUDO_R2: &str =
    "https://stats.oarc.ucla.edu/other/mult-pkg/faq/general/faq-what-are-pseudo-r-squareds/";

const OUTPUT: Elsewhere = Elsewhere {
    url: UCLA_LOGIT_OUTPUT,
    label: "UCLA statistics pages › logistic regression output, annotated",
};
const ODDS: Elsewhere = Elsewhere {
    url: UCLA_ODDS_RATIOS,
    label: "UCLA statistics pages › how to read odds ratios",
};
const PSEUDO: Elsewhere = Elsewhere {
    url: UCLA_PSEUDO_R2,
    label: "UCLA statistics pages › pseudo R-squareds",
};

pub const HOSMER: &str = "Hosmer, D. W., Lemeshow, S., & Sturdivant, R. X. (2013). Applied Logistic Regression (3rd ed.). Wiley.";
pub(crate) const AGRESTI: &str = "Agresti, A. (2013). Categorical Data Analysis (3rd ed.). Wiley.";
const PEDUZZI: &str = "Peduzzi, P., Concato, J., Kemper, E., Holford, T. R., & Feinstein, A. R. (1996). A simulation study of the number of events per variable in logistic regression analysis. Journal of Clinical Epidemiology, 49(12), 1373–1379.";
const VITTINGHOFF: &str = "Vittinghoff, E., & McCulloch, C. E. (2007). Relaxing the rule of ten events per variable in logistic and Cox regression. American Journal of Epidemiology, 165(6), 710–718.";
pub(crate) const AKAIKE: &str = "Akaike, H. (1974). A new look at the statistical model identification. IEEE Transactions on Automatic Control, 19(6), 716–723.";
pub(crate) const BURNHAM: &str = "Burnham, K. P., & Anderson, D. R. (2002). Model Selection and Multimodel Inference (2nd ed.). Springer.";
pub const MCFADDEN: &str = "McFadden, D. (1974). Conditional logit analysis of qualitative choice behavior. In P. Zarembka (Ed.), Frontiers in Econometrics (pp. 105–142). Academic Press.";
const MCFADDEN_1979: &str = "McFadden, D. (1979). Quantitative methods for analysing travel behaviour of individuals: Some recent developments. In D. A. Hensher & P. R. Stopher (Eds.), Behavioural Travel Modelling (pp. 279–318). Croom Helm.";

fn manual(section: &str) -> ManualLink {
    ManualLink {
        slug: MANUAL_PAGE,
        label: format!("Reading a logistic model › {section}"),
    }
}

/// The logistic card for `topic`, or `None` when the model has no such
/// number; a check goes to [`crate::checks::card`] (P8.7o step 2).
pub fn card(f: &LmFacts, topic: &Topic, places: usize) -> Option<Card> {
    match topic {
        Topic::Term(name) => {
            let t = f.term(name)?;
            Some(if t.is_intercept() {
                intercept_card(f, t, places)
            } else {
                term_card(f, t, places)
            })
        }
        Topic::Stars(name) => f.term(name).map(|t| {
            let mut c = stars_card(f, t);
            c.read_more = manual("Stars and p-values");
            c.elsewhere = OUTPUT;
            c
        }),
        Topic::Measure(m) => measure_card(f, *m, places),
        Topic::Check(kind) => crate::checks::card(f, *kind, places),
    }
}

/// "am is 1": the outcome whose odds the model gives.
fn yes(f: &LmFacts) -> String {
    let y = response_words(f);
    if f.yes.is_empty() {
        format!("{y} is yes (1, or its second level)")
    } else {
        format!("{y} is {}", f.yes)
    }
}

/// The logistic curve: a log odds as a probability.
fn probability(log_odds: f64) -> f64 {
    1.0 / (1.0 + (-log_odds).exp())
}

/// A probability as a percentage: "71%", or "0.4%" below 1%.
fn percent(p: f64) -> String {
    let x = (p * 100.0).clamp(0.0, 100.0);
    if x > 0.0 && x < 1.0 {
        format!("{x:.1}%")
    } else {
        format!("{x:.0}%")
    }
}

/// The APA line for a term: the odds ratio, its interval, z and p.
pub fn apa_line(t: &TermFacts, places: usize) -> String {
    let or = t.odds_ratio().map_or_else(
        || format!("b = {}, ", num(t.estimate, places)),
        |(r, lo, hi)| {
            format!(
                "OR = {}, 95% CI [{}, {}], ",
                num(r, places),
                num(lo, places),
                num(hi, places)
            )
        },
    );
    format!("{or}z = {}, {}", num(t.t, places), apa_p(t.p))
}

/// "manual", or "a yes for am": the outcome in a few words.
pub(crate) fn yes_word(f: &LmFacts) -> String {
    let y = response_words(f);
    if f.yes.is_empty() {
        format!("a yes for {y}")
    } else if f.yes.parse::<f64>().is_ok() {
        format!("{y} = {}", f.yes)
    } else {
        f.yes.clone()
    }
}

/// "more likely manual" for a named outcome, "a higher chance of am = 1"
/// for a coded one, where "likely 1" would not read.
pub(crate) fn likely(f: &LmFacts, down: bool) -> String {
    let what = yes_word(f);
    let named = !f.yes.is_empty() && f.yes.parse::<f64>().is_err();
    match (named, down) {
        (true, true) => format!("less likely {what}"),
        (true, false) => format!("more likely {what}"),
        (false, true) => format!("a lower chance of {what}"),
        (false, false) => format!("a higher chance of {what}"),
    }
}

/// "4% higher odds" or "6.10 times the odds", from an odds ratio.
fn odds_words(r: f64, places: usize) -> String {
    if (0.1..=10.0).contains(&r) {
        let change = ((r - 1.0) * 100.0).abs();
        format!(
            "{}% {} odds",
            num(change, if change < 1.0 { 1 } else { 0 }),
            if r < 1.0 { "lower" } else { "higher" }
        )
    } else {
        format!("{} times the odds", num(r, places))
    }
}

fn term_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let x = term_words(t);
    let null = t.is_null();
    let n = rows(f);
    let down = t.estimate < 0.0;
    let numeric = t.sd.is_some() || unit(&t.label).is_some();
    let what = yes_word(f);
    // separation: the estimate runs off toward infinity, so its odds ratio,
    // interval and p say nothing (sweep 2026-12-15, N2)
    let lost = unpinned(t);
    let lead = if lost {
        format!(
            "The data can't pin down the link between {x} and the chance of {what}: the estimate runs off toward infinity."
        )
    } else if null {
        format!("No clear link between {x} and the chance of {what}.")
    } else {
        link_lead(t, numeric, &likely(f, down))
    };
    let step = card_step(t, numeric);
    let mut readings = Vec::new();
    let mut odds_line = String::new();
    if let (false, Some((r, lo, hi))) = (lost, t.odds_ratio()) {
        let (lo, hi) = (num(lo, places), num(hi, places));
        odds_line = odds_words(r, places);
        readings.push(Reading {
            value: num(r, places),
            caption: "Odds ratio".into(),
            text: if null {
                format!("1 would mean no change. Range: {lo} to {hi}, which includes 1.")
            } else {
                format!("{step} gives {odds_line} of {what}. Range: {lo} to {hi}.")
            },
        });
    }
    if !null && !lost && numeric {
        let points = t.estimate.abs() / 4.0 * 100.0;
        if points.is_finite() && points < 100.0 {
            readings.push(Reading {
                value: format!(
                    "{}{} pts",
                    if down { "−" } else { "+" },
                    num(points, places.min(1))
                ),
                caption: "Chance".into(),
                text: format!(
                    "{step} {} the chance of {what} by up to about {} percentage {}.",
                    if down { "lowers" } else { "raises" },
                    num(points, if points < 10.0 { 1 } else { 0 }),
                    if (points - 1.0).abs() < 0.05 {
                        "point"
                    } else {
                        "points"
                    }
                ),
            });
        }
    }
    readings.push(Reading {
        value: p_label(t.p),
        caption: if lost {
            "Not to be trusted".into()
        } else if null {
            "Not significant".into()
        } else {
            "Significant".into()
        },
        text: if lost {
            "With an estimate this unsteady, the p-value says nothing. The usual cause is separation: some values of the predictors give only yes or only no. See the separation check in Model checks.".to_string()
        } else if null {
            format!(
                "The data can't rule out no link. {} rows may be too few to see a small one.",
                capital(&n)
            )
        } else {
            format!(
                "Chance alone would give a result this strong {}.",
                crate::rocky::one_in(t.p)
            )
        },
    });
    let raw = format!(
        "Log odds {} · SE {} · z {}: the raw numbers behind it.",
        num(t.estimate, places),
        num(t.se, places),
        num(t.t, places)
    );
    let mut notes = Vec::new();
    if !null {
        notes.push(crate::explain::held_note(f, t));
        notes.push(Note {
            tone: Tone::Plain,
            lead: "Odds aren't chances:".into(),
            text: "doubling the odds doesn't double the chance.".into(),
        });
        notes.extend(unit_note(t));
    }
    notes.push(Note {
        tone: Tone::Plain,
        lead: "Report:".into(),
        text: apa_line(t, places),
    });
    let rocky = if lost {
        crate::rocky::separation(true)
    } else if null || odds_line.is_empty() {
        crate::rocky::no_link()
    } else {
        let scene = if down {
            crate::rocky::odds_down(&odds_line)
        } else {
            crate::rocky::odds_up(&odds_line)
        };
        format!("{scene} {}", crate::rocky::luck(t.p))
    };
    let (title, context) = if t.label.is_empty() {
        (t.name.clone(), in_model(f))
    } else {
        (capital(&t.label), format!("{} · {}", t.name, in_model(f)))
    };
    Card {
        title,
        context,
        badge: None,
        lead,
        readings,
        table: None,
        notes,
        read_more: manual(if null {
            "Results that are not significant"
        } else {
            "Coefficients and odds ratios"
        }),
        elsewhere: ODDS,
        sources: if null {
            vec![ALTMAN, ASA, HOSMER]
        } else {
            vec![HOSMER, GELMAN_HILL, ASA]
        },
        actions: Vec::new(),
        picture: None,
        raw,
        rocky,
    }
}

fn intercept_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let k = f.slopes().count();
    let all = predictors(f);
    let what = yes_word(f);
    let at_zero = match k {
        0 => String::new(),
        1 => format!(" when {all} is 0"),
        _ => format!(" when {all} are all 0"),
    };
    let chance = percent(probability(t.estimate));
    let mut notes = Vec::new();
    if k > 0 {
        let at_means: Option<f64> = f
            .slopes()
            .map(|s| s.mean.map(|m| s.estimate * m))
            .sum::<Option<f64>>()
            .map(|s| s + t.estimate);
        notes.push(Note {
            tone: Tone::Plain,
            lead: "To make it useful,".into(),
            text: format!(
                "center {all} on their averages. Then it gives the chance of {what} for a typical case{}.",
                at_means.map_or_else(String::new, |v| format!(
                    ", {}",
                    percent(probability(v))
                ))
            ),
        });
    }
    Card {
        title: "(Intercept)".into(),
        context: in_model(f),
        badge: Some("Usually not read on its own".into()),
        lead: if k == 0 {
            format!("The overall chance of {what}: {chance}.")
        } else {
            "The starting point of the curve.".into()
        },
        readings: vec![Reading {
            value: chance,
            caption: "Chance".into(),
            text: if k == 0 {
                format!("The chance of {what} across all the cases.")
            } else {
                format!("The chance of {what}{at_zero}. If no case is near that, it only places the curve. Not a finding to report.")
            },
        }],
        table: None,
        notes,
        read_more: manual("The intercept"),
        elsewhere: OUTPUT,
        sources: vec![HOSMER, GELMAN_HILL],
        actions: Vec::new(),
        picture: None,
        raw: format!(
            "Log odds {} · SE {} · z {} · {}: the raw numbers behind it.",
            num(t.estimate, places),
            num(t.se, places),
            num(t.t, places),
            crate::explain::p_inline(t.p)
        ),
        rocky: crate::rocky::start(),
    }
}

fn measure_card(f: &LmFacts, m: Measure, places: usize) -> Option<Card> {
    let value = m.value(f)?;
    let shown = m.shown(f, places)?;
    let all = predictors(f);
    let k = f.slopes().count();
    let n = rows(f);
    let estimated = f.terms.len();
    let (title, about, readings, notes, section, elsewhere, sources) = match m {
        Measure::Deviance => {
            let mut readings = vec![Reading {
                value: shown,
                caption: "Residual deviance".into(),
                text: format!(
                    "How far the model's predicted probabilities are from the outcomes of the {n} rows, summed (for rows of 0 and 1, −2 times the log likelihood). Smaller is closer; on its own it has no scale."
                ),
            }];
            if let Some(d0) = f.null_deviance {
                let df = f
                    .df_null
                    .map_or_else(String::new, |d| format!(", on {} degrees of freedom", whole(d)));
                readings.push(Reading {
                    value: num(d0, places),
                    caption: "Null deviance".into(),
                    text: format!(
                        "The same for the intercept alone, which gives every row the overall share of yes{df}."
                    ),
                });
            }
            if let (Some(lr), Some(df)) = (f.lr, f.df_model) {
                readings.push(Reading {
                    value: num(lr, places),
                    caption: "The drop".into(),
                    text: format!(
                        "Adding {all} lowers the deviance by {} on {} degree{} of freedom: the likelihood-ratio test (the LR test tile).",
                        num(lr, places),
                        whole(df),
                        if (df - 1.0).abs() < f64::EPSILON { "" } else { "s" }
                    ),
                });
            }
            (
                "Deviance",
                "how far the fit is from the outcomes",
                readings,
                vec![Note {
                    tone: Tone::Plain,
                    lead: "Read against another deviance:".into(),
                    text: "for rows of 0 and 1 the deviance alone is not a test of fit; it is read against the null deviance, or between models fitted to the same rows.".into(),
                }],
                "Deviance and AIC",
                OUTPUT,
                vec![HOSMER, AGRESTI],
            )
        }
        Measure::Aic => (
            "AIC",
            "fit with a charge for each number estimated",
            vec![Reading {
                value: shown,
                caption: "AIC".into(),
                text: format!(
                    "−2 times the log likelihood plus 2 for each number the model estimated (here {}). Lower is better, but only between models of the same outcome fitted to the same rows.",
                    count_words(estimated as f64)
                ),
            }],
            vec![Note {
                tone: Tone::Plain,
                lead: "On its own it means nothing:".into(),
                text: "AIC compares models. A difference under about 2 is usually read as small (Burnham and Anderson).".into(),
            }],
            "Deviance and AIC",
            OUTPUT,
            vec![AKAIKE, BURNHAM],
        ),
        Measure::PseudoR2 => (
            "McFadden R²",
            "a pseudo R²",
            vec![Reading {
                value: shown,
                caption: "McFadden R²".into(),
                text: format!(
                    "Adding {all} cuts the misfit by {}, compared with a model with no predictors.",
                    percent(value)
                ),
            }],
            vec![
                Note {
                    tone: Tone::Warn,
                    lead: "Not the R² from OLS.".into(),
                    text: "It is not the % of variance explained, and it runs much lower: 0.2 to 0.4 is already excellent (McFadden, 1979).".into(),
                },
            ],
            "Pseudo R²",
            PSEUDO,
            vec![MCFADDEN, MCFADDEN_1979],
        ),
        Measure::Lr => {
            let p = f.lr_p;
            let beats = p.is_some_and(|p| p < 0.05);
            let (together, fit, not_fit) = if k > 1 {
                (format!("Together, {all}"), "fit", "do not fit")
            } else {
                (capital(&all), "fits", "does not fit")
            };
            let y = &f.response;
            let mut readings = vec![Reading {
                value: shown,
                caption: "χ²".into(),
                text: if beats {
                    format!("{together} {fit} {y} better than the intercept alone, by more than chance alone tends to give.")
                } else {
                    format!("{together} {not_fit} {y} better than the intercept alone by more than chance alone could give.")
                },
            }];
            if let Some(df) = f.df_model {
                readings.push(Reading {
                    value: whole(df),
                    caption: "Degrees of freedom".into(),
                    text: format!(
                        "{} coefficient{} tested: the model's numbers beyond the intercept.",
                        whole(df),
                        if (df - 1.0).abs() < f64::EPSILON { "" } else { "s" }
                    ),
                });
            }
            if let Some(p) = p {
                readings.push(Reading {
                    value: p_label(p),
                    caption: String::new(),
                    text: format!(
                        "If none of the predictors mattered, a drop in deviance this large would turn up {}.",
                        how_often(p)
                    ),
                });
            }
            let mut notes = Vec::new();
            if let (Some(df), Some(p)) = (f.df_model, p) {
                let size = f
                    .n
                    .map_or_else(String::new, |used| format!(", N = {}", whole(used)));
                notes.push(Note {
                    tone: Tone::Good,
                    lead: "Report:".into(),
                    text: format!(
                        "χ²({}{size}) = {}, {}.",
                        whole(df),
                        num(value, places),
                        apa_p(p)
                    ),
                });
            }
            notes.push(Note {
                tone: Tone::Plain,
                lead: "It plays the part".into(),
                text: "of a linear model's F test: the residual deviance compared with the null deviance.".into(),
            });
            (
                "Likelihood-ratio test",
                "does the model beat the intercept alone?",
                readings,
                notes,
                "The likelihood-ratio test",
                OUTPUT,
                vec![HOSMER, APA],
            )
        }
        Measure::Rows => {
            let mut readings = vec![Reading {
                value: shown,
                caption: "Rows used".into(),
                text: match f.rows {
                    Some(r) if (r - value).abs() < 0.5 => {
                        format!("All {} rows of {}.", whole(r), data_words(f))
                    }
                    Some(r) if r > value => format!(
                        "{} of the {} rows of {}: {} left out, each missing a variable the model uses.",
                        whole(value),
                        whole(r),
                        data_words(f),
                        whole(r - value)
                    ),
                    _ => "The rows R fitted the model to.".into(),
                },
            }];
            let mut notes = Vec::new();
            if let Some(ev) = f.events {
                let other = value - ev;
                readings.push(Reading {
                    value: whole(ev),
                    caption: "Outcome yes".into(),
                    text: format!(
                        "{} rows have {}, and {} have {} ({} yes).",
                        whole(ev),
                        yes(f),
                        whole(other),
                        if f.no.is_empty() { "the other value" } else { &f.no },
                        percent(if value > 0.0 { ev / value } else { 0.0 })
                    ),
                });
                let rare = ev.min(other);
                if estimated > 0 && rare >= 0.0 {
                    notes.push(Note {
                        tone: Tone::Plain,
                        lead: "Events per coefficient:".into(),
                        text: format!(
                            "a common rule of thumb asks for about 10 rows of the rarer outcome for each coefficient estimated (Peduzzi and others, 1996); later work finds it can often be relaxed (Vittinghoff and McCulloch, 2007). Here: {} rows of the rarer outcome for {} coefficients, {} each.",
                            whole(rare),
                            count_words(estimated as f64),
                            num(rare / estimated as f64, 1)
                        ),
                    });
                }
            }
            (
                "Rows used",
                "the rows the model was fitted to",
                readings,
                notes,
                "Rows used",
                OUTPUT,
                vec![PEDUZZI, VITTINGHOFF],
            )
        }
        Measure::R2
        | Measure::AdjR2
        | Measure::Sigma
        | Measure::F
        | Measure::Dispersion
        | Measure::Theta
        | Measure::ZeroShare => {
            return None
        }
    };
    // the answer first, and the same numbers in a scene from Rocky
    let beats = f.lr_p.is_some_and(|p| p < 0.05);
    let (lead, rocky) = match m {
        Measure::Deviance => (
            "How far the predictions miss. Smaller is closer.".to_string(),
            crate::rocky::misfit(),
        ),
        Measure::Aic => (
            "For choosing between models: lower is better.".to_string(),
            crate::rocky::simplest(),
        ),
        Measure::PseudoR2 => (
            if value >= 0.2 {
                "An excellent fit.".to_string()
            } else {
                "A modest fit.".to_string()
            },
            crate::rocky::guesswork(&percent(value), value >= 0.2),
        ),
        Measure::Lr => (
            if beats {
                "The model predicts far better than a blind guess.".to_string()
            } else {
                "The model predicts no better than a blind guess.".to_string()
            },
            crate::rocky::whole_plan(beats),
        ),
        _ => (
            f.n.map_or_else(
                || "The cases the model used.".to_string(),
                |n| format!("{} cases used.", whole(n)),
            ),
            crate::rocky::sessions(&rows(f)),
        ),
    };
    Some(Card {
        title: title.to_string(),
        context: format!("{about} · {}", in_model(f)),
        badge: None,
        lead,
        readings,
        table: None,
        notes,
        read_more: manual(section),
        elsewhere,
        sources,
        actions: Vec::new(),
        picture: None,
        raw: String::new(),
        rocky,
    })
}

/// "the data frame cars", or "the data".
fn data_words(f: &LmFacts) -> String {
    if f.data.is_empty() {
        "the data".into()
    } else {
        format!("the data frame {}", f.data)
    }
}

/// A short reminder on a coefficient card when one unit is an awkward step
/// for a numeric predictor: its odds ratio per unit very close to 1 (a tiny
/// step: the log odds move less than ln 1.1) or very far from it (a huge
/// step: more than ln 10). The owner's wording, 2026-12-10.
pub fn unit_note(t: &TermFacts) -> Option<Note> {
    let b = t.estimate.abs();
    let numeric = t.sd.is_some() || unit(&t.label).is_some();
    if !numeric || !b.is_finite() || b == 0.0 || (0.1_f64.ln_1p()..=10f64.ln()).contains(&b) {
        return None;
    }
    let per = match unit(&t.label) {
        Some(u) => u.to_string(),
        None => format!("one unit of {}", term_words(t)),
    };
    Some(Note {
        tone: Tone::Plain,
        lead: "Per unit:".into(),
        text: if b < 1.0 {
            format!("the coefficient is per {per}. Multiplying by a larger amount (per 10, 100 or 1,000) can make it more intuitive.")
        } else {
            format!("the coefficient is per {per}. A smaller amount (per a tenth or a hundredth) can make it more intuitive.")
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::{parse_lm, ModelKind};

    /// `glm(am ~ wt + hp, binomial, cars)` as R 4.4.3 sends it, with a label
    /// on wt.
    const CARS: &str = "kind\tlogit\n\
        formula\tam ~ wt + hp\n\
        response\tam\t\n\
        data\tcars\n\
        n\t32\n\
        df\t2\t29\n\
        dev\t10.059110472267\t43.2297332768578\t31\n\
        aic\t16.059110472267\n\
        lr\t33.1706228045908\t6.26744854783834e-08\n\
        tcrit\t1.95996398454005\n\
        iter\t8\n\
        rows\t32\n\
        object\tfit\n\
        call\t\n\
        r2mf\t0.767310373907582\n\
        events\t13\t1\t0\n\
        term\t(Intercept)\t18.8662987172041\t7.44355806020527\t2.5345807159169\t0.0112581987166137\t4.27719300236893\t33.4554044320393\tNA\tNA\tNA\t\n\
        term\twt\t-8.08347518244463\t3.0686751130547\t-2.63419061472362\t0.00843381259970702\t-14.0979678842862\t-2.06898248060305\tNA\t0.978457442989697\t3.21725\tWeight (1,000 lb)\n\
        term\thp\t0.0362555960822165\t0.0177341536507693\t2.0443939302761\t0.0409146464590299\t0.00149729363040912\t0.071013898534024\tNA\t68.5628684893206\t146.6875\t\n";

    fn cars() -> LmFacts {
        parse_lm(CARS).unwrap_or_default()
    }

    fn text(c: &Card) -> String {
        let mut out = vec![c.title.clone(), c.context.clone(), c.lead.clone()];
        for r in &c.readings {
            out.push(format!("{} | {} | {}", r.value, r.caption, r.text));
        }
        for n in &c.notes {
            out.push(format!("{} {}", n.lead, n.text));
        }
        out.push(format!("raw: {}", c.raw));
        out.push(format!("rocky: {}", c.rocky));
        out.join("\n")
    }

    fn card_of(f: &LmFacts, topic: Topic) -> Card {
        card(f, &topic, 2).unwrap_or_else(|| panic!("no card for {topic:?}"))
    }

    #[test]
    fn the_numbers_read_back_as_a_logistic_model() {
        let f = cars();
        assert_eq!(f.kind, ModelKind::Logistic);
        assert!(f.is_logistic());
        assert_eq!(f.events, Some(13.0));
        assert_eq!(f.yes, "1");
        assert_eq!(f.df_null, Some(31.0));
        assert_eq!(f.terms.len(), 3);
        assert_eq!(
            Measure::of(&f).iter().map(|m| m.name()).collect::<Vec<_>>(),
            ["Deviance", "AIC", "McFadden R²", "LR test", "Rows used"]
        );
        assert_eq!(Measure::Rows.shown(&f, 2).as_deref(), Some("32"));
        assert_eq!(Measure::PseudoR2.shown(&f, 2).as_deref(), Some("0.77"));
        // a linear model keeps its own tiles
        assert_eq!(Measure::of(&LmFacts::default()), &Measure::ALL);
    }

    #[test]
    fn a_terms_card_reads_its_odds_ratio_in_general_words_with_the_numbers() {
        let f = cars();
        let c = card_of(&f, Topic::Term("wt".into()));
        let t = text(&c);
        assert_eq!(c.title, "Weight (1,000 lb)");
        assert_eq!(c.context, "wt · in am ~ wt + hp");
        assert!(t.contains("More weight, a lower chance of am = 1."), "{t}");
        // exp(-8.083) = 0.000308: two significant digits
        assert!(t.contains("0.00031 | Odds ratio | Each extra 1,000 lb gives 0.00031 times the odds of am = 1. Range: 0.00000075 to 0.13."), "{t}");
        assert!(t.contains("p-value: 0.00843 | Significant | Chance alone would give a result this strong about 1 time in 119."), "{t}");
        assert!(
            t.contains("Hp held the same. A link, not proof of cause."),
            "{t}"
        );
        assert!(t.contains("Odds aren't chances"), "{t}");
        assert!(
            t.contains("OR = 0.00031, 95% CI [0.00000075, 0.13], z = −2.63, p = .008"),
            "{t}"
        );
        assert!(t.contains("raw: Log odds −8.08 · SE 3.07 · z −2.63"), "{t}");
        assert!(
            t.contains(
                "rocky: Each extra night out with Paulie gives Rocky 0.00031 times the odds"
            ),
            "{t}"
        );
        assert_eq!(c.read_more.slug, MANUAL_PAGE);
        assert_eq!(c.elsewhere.url, UCLA_ODDS_RATIOS);
        // hp: a small step per unit reads as a percent
        let t = text(&card_of(&f, Topic::Term("hp".into())));
        assert!(t.contains("More hp, a higher chance of am = 1."), "{t}");
        assert!(
            t.contains("1.04 | Odds ratio | Each extra hp gives 4% higher odds of am = 1."),
            "{t}"
        );
        assert!(
            t.contains(
                "rocky: Each extra morning run up the art museum steps gives Rocky 4% higher odds"
            ),
            "{t}"
        );
    }

    #[test]
    fn an_awkward_unit_gets_a_short_reminder() {
        let f = cars();
        let t = text(&card_of(&f, Topic::Term("hp".into())));
        assert!(t.contains("Per unit: the coefficient is per one unit of hp. Multiplying by a larger amount (per 10, 100 or 1,000) can make it more intuitive."), "{t}");
        let t = text(&card_of(&f, Topic::Term("wt".into())));
        assert!(t.contains("Per unit: the coefficient is per 1,000 lb. A smaller amount (per a tenth or a hundredth) can make it more intuitive."), "{t}");
        // a coefficient that reads well per unit gets none
        let mut ok = f
            .terms
            .iter()
            .find(|t| t.name == "hp")
            .cloned()
            .unwrap_or_else(|| panic!("no hp"));
        ok.estimate = 0.5;
        assert_eq!(unit_note(&ok), None);
    }

    #[test]
    fn the_intercept_the_stars_and_a_null_term() {
        let f = cars();
        let t = text(&card_of(&f, Topic::Term("(Intercept)".into())));
        assert!(t.contains("The starting point of the curve."), "{t}");
        assert!(
            t.contains("The chance of am = 1 when weight and hp are all 0."),
            "{t}"
        );
        assert!(
            t.contains("center weight and hp on their averages. Then it gives the chance of am = 1 for a typical case, 14%."),
            "{t}"
        );
        assert!(t.contains("rocky: Rocky with no training at all"), "{t}");
        let c = card_of(&f, Topic::Stars("hp".into()));
        assert_eq!(c.title, "*");
        assert_eq!(c.read_more.slug, MANUAL_PAGE);
        assert_eq!(c.elsewhere.url, UCLA_LOGIT_OUTPUT);
        // a null term: its odds ratio's interval includes 1
        let mut g = cars();
        if let Some(t) = g.terms.iter_mut().find(|t| t.name == "hp") {
            t.low = -0.01;
            t.p = 0.2;
        }
        let t = text(&card_of(&g, Topic::Term("hp".into())));
        assert!(
            t.contains("No clear link between hp and the chance of am = 1."),
            "{t}"
        );
        assert!(t.contains("Not significant"), "{t}");
        assert!(t.contains("rocky: Feeding his turtles"), "{t}");
        assert!(!t.contains("pts"), "{t}");
    }

    #[test]
    fn the_fit_measures_cards() {
        let f = cars();
        let t = text(&card_of(&f, Topic::Measure(Measure::Lr)));
        assert!(
            t.contains("Together, weight and hp fit am better than the intercept alone"),
            "{t}"
        );
        assert!(t.contains("χ²(2, N = 32) = 33.17, p < .001."), "{t}");
        assert!(t.contains("p-value: < .00001"), "{t}");
        let t = text(&card_of(&f, Topic::Measure(Measure::PseudoR2)));
        assert!(t.contains("An excellent fit."), "{t}");
        assert!(
            t.contains("Adding weight and hp cuts the misfit by 77%, compared with a model with no predictors."),
            "{t}"
        );
        assert!(
            t.contains("Not the R² from OLS. It is not the % of variance explained"),
            "{t}"
        );
        assert!(t.contains("rocky: Nobody saw Rocky coming"), "{t}");
        assert!(!t.contains("Nagelkerke"), "{t}");
        let t = text(&card_of(&f, Topic::Measure(Measure::Aic)));
        assert!(
            t.contains("plus 2 for each number the model estimated (here three)"),
            "{t}"
        );
        let t = text(&card_of(&f, Topic::Measure(Measure::Deviance)));
        assert!(t.contains("43.23 | Null deviance"), "{t}");
        assert!(
            t.contains("lowers the deviance by 33.17 on 2 degrees of freedom"),
            "{t}"
        );
        let t = text(&card_of(&f, Topic::Measure(Measure::Rows)));
        assert!(t.contains("All 32 rows of the data frame cars."), "{t}");
        assert!(
            t.contains("13 rows have am is 1") || t.contains("13 rows have"),
            "{t}"
        );
        assert!(
            t.contains("Here: 13 rows of the rarer outcome for three coefficients, 4.3 each."),
            "{t}"
        );
        // a linear model's measures have no logistic card, and back
        assert!(card(&f, &Topic::Measure(Measure::R2), 2).is_none());
        assert!(card(&f, &Topic::Check(crate::explain::CheckKind::Spread), 2).is_none());
    }

    #[test]
    fn nothing_overflows_or_panics_on_odd_numbers() {
        let mut f = cars();
        for t in &mut f.terms {
            t.estimate = 800.0;
            t.high = 900.0;
        }
        f.events = Some(0.0);
        f.n = Some(0.0);
        for t in f.terms.clone() {
            let c = card_of(&f, Topic::Term(t.name.clone()));
            assert!(!c.readings.iter().any(|r| r.caption == "Odds ratio"));
        }
        for m in Measure::LOGIT {
            let _ = card(&f, &Topic::Measure(m), 2);
        }
        assert!(card(&LmFacts::default(), &Topic::Term("wt".into()), 2).is_none());
    }
}
