//! P8.7o step 2: a logistic model's checks in plain words, beside
//! [`crate::checks`] for a linear model. Under a logistic model's summary the
//! same "Model checks" line opens chips and an assumptions table for
//! separation, events per predictor, tangled predictors, a straight line in
//! the logit and cases that pull the fit.
//!
//! R computes every number with fixed rules in base R (see `glm_checks` in
//! `crates/rproto/src/bootstrap.R`). Each check reads a number against a
//! usual cut: a tool for the user to read, never a verdict on the model.

use rcraft_catalog::logit_checks as steps;
use rcraft_catalog::model_checks;

use crate::checks::{
    and_list, cases_count, clustered, correlations, fit, lm_card, lower, name, p_meaning, p_side,
    pulling_rows, run, show_in_data, status_words, test, verdict, words, Assumption,
};
use crate::explain::{
    capital, in_model, num, whole, Card, CheckKind, Elsewhere, LmFacts, ManualLink, Note, Picture,
    PictureKind, Reading, Remedy, Step, Tone,
};
use crate::logit::MANUAL_PAGE;
use rcraft_rproto::model::{Check, CheckStatus};

/// UCLA OARC's lesson on logistic regression diagnostics (checked
/// 2026-12-09; listed in `docs/network.md`).
pub const UCLA_LOGIT_DIAGNOSTICS: &str =
    "https://stats.oarc.ucla.edu/stata/webbooks/logistic/chapter3/lesson-3-logistic-regression-diagnostics/";
/// UCLA OARC's FAQ on complete and quasi-complete separation (checked
/// 2026-12-09).
pub const UCLA_SEPARATION: &str = "https://stats.oarc.ucla.edu/other/mult-pkg/faq/general/faqwhat-is-complete-or-quasi-complete-separation-in-logistic-regression-and-what-are-some-strategies-to-deal-with-the-issue/";

const DIAGNOSTICS: Elsewhere = Elsewhere {
    url: UCLA_LOGIT_DIAGNOSTICS,
    label: "UCLA statistics pages › logistic regression diagnostics",
};
const SEPARATION: Elsewhere = Elsewhere {
    url: UCLA_SEPARATION,
    label: "UCLA statistics pages › complete and quasi-complete separation",
};

const ALBERT_ANDERSON: &str = "Albert, A., & Anderson, J. A. (1984). On the existence of maximum likelihood estimates in logistic regression models. Biometrika, 71(1), 1–10.";
const FIRTH: &str =
    "Firth, D. (1993). Bias reduction of maximum likelihood estimates. Biometrika, 80(1), 27–38.";
const HEINZE_SCHEMPER: &str = "Heinze, G., & Schemper, M. (2002). A solution to the problem of separation in logistic regression. Statistics in Medicine, 21(16), 2409–2419.";
const PEDUZZI: &str = "Peduzzi, P., Concato, J., Kemper, E., Holford, T. R., & Feinstein, A. R. (1996). A simulation study of the number of events per variable in logistic regression analysis. Journal of Clinical Epidemiology, 49(12), 1373–1379.";
const VITTINGHOFF: &str = "Vittinghoff, E., & McCulloch, C. E. (2007). Relaxing the rule of ten events per variable in logistic and Cox regression. American Journal of Epidemiology, 165(6), 710–718.";
const BOX_TIDWELL: &str = "Box, G. E. P., & Tidwell, P. W. (1962). Transformation of the independent variables. Technometrics, 4(4), 531–550.";
const HOSMER: &str = "Hosmer, D. W., Lemeshow, S., & Sturdivant, R. X. (2013). Applied Logistic Regression (3rd ed.). Wiley.";
const PREGIBON: &str =
    "Pregibon, D. (1981). Logistic regression diagnostics. The Annals of Statistics, 9(4), 705–724.";
const COOK: &str = "Cook, R. D. (1977). Detection of influential observation in linear regression. Technometrics, 19(1), 15–18.";

/// The usual number of events per coefficient (Peduzzi et al., 1996).
pub const EVENTS_CUT: f64 = 10.0;

/// R stops its fit after this many steps (`glm.control()`'s `maxit`).
const MAXIT: f64 = 25.0;

fn manual() -> ManualLink {
    ManualLink {
        slug: MANUAL_PAGE,
        label: "Reading a logistic model › Model checks".into(),
    }
}

/// The order of a logistic model's checks in the assumptions table.
const ORDER: [CheckKind; 5] = [
    CheckKind::Separation,
    CheckKind::Events,
    CheckKind::Logit,
    CheckKind::Tangle,
    CheckKind::Influence,
];

/// A separation check that is worth a look, after its test on its chip:
/// "worth a look (8 rows)", or "(did not converge)".
pub fn separation_verdict(c: &Check) -> String {
    let words = status_words(c.status);
    let rows = c.number.clamp(0.0, 1e9) as usize;
    if rows > 0 {
        format!("{words} ({rows} row{})", if rows == 1 { "" } else { "s" })
    } else if c.df2 == Some(0.0) {
        format!("{words} (did not converge)")
    } else {
        words.to_string()
    }
}

fn firth(f: &LmFacts) -> Option<Remedy> {
    run(
        "Firth logistic",
        "Fit the model again by Firth's penalized likelihood (base R): finite estimates under separation, and less bias with few events",
        steps::firth(fit(f)),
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
        "Add a square of each numeric predictor and test the curve against the straight line in the logit",
        steps::add_squares(fit(f), &numeric),
    )
}

fn refit(f: &LmFacts) -> Option<Remedy> {
    run(
        "Refit without them",
        "Fit the model again without these cases and show both side by side",
        steps::refit_without(fit(f), &pulling_rows(f)),
    )
}

fn show_edges(f: &LmFacts) -> Option<Remedy> {
    let rows: Vec<&str> = f.edges.iter().map(|(r, _)| r.as_str()).collect();
    let (code, name) = model_checks::show_rows(fit(f), &rows)?;
    Some(Remedy {
        label: "Show them in Data".into(),
        hover: format!("Make {name}, a data frame of the rows at 0 or 1, and show it in Data"),
        step: Step::Run {
            what: "Results > Model checks > Show them in Data".into(),
            code,
            show: Some(name),
        },
    })
}

/// The "you could" steps of a logistic model's check that is worth a look.
pub fn remedies(f: &LmFacts, kind: CheckKind) -> Vec<Remedy> {
    let steps = match kind {
        CheckKind::Separation => vec![firth(f), show_edges(f)],
        CheckKind::Events => vec![firth(f)],
        CheckKind::Logit => vec![squares(f)],
        CheckKind::Tangle => vec![correlations(f)],
        CheckKind::Influence => vec![refit(f), show_in_data(f)],
        CheckKind::Spread | CheckKind::Normal | CheckKind::Form | CheckKind::Pull => Vec::new(),
    };
    steps.into_iter().flatten().collect()
}

/// The usual remedy, for the assumptions table's Try column.
fn try_it(f: &LmFacts, kind: CheckKind) -> Option<Remedy> {
    remedies(f, kind).into_iter().next()
}

/// Why a check was flagged, or not, for the assumptions table.
pub fn why(f: &LmFacts, kind: CheckKind) -> String {
    let Some(c) = f.check(kind) else {
        return String::new();
    };
    let look = c.status == CheckStatus::Look;
    match kind {
        CheckKind::Separation => {
            let rows = c.number.clamp(0.0, 1e9) as usize;
            match (rows, c.df2 == Some(0.0)) {
                (0, false) => "not flagged: no row at 0 or 1".into(),
                (0, true) => "the fit did not converge".into(),
                (1, _) => "1 row at 0 or 1".into(),
                (k, _) => format!("{k} rows at 0 or 1"),
            }
        }
        CheckKind::Events => {
            let each = num(c.number, 1);
            if look {
                format!("{each} per coefficient, under 10")
            } else {
                format!("not flagged: {each} per coefficient")
            }
        }
        CheckKind::Logit => {
            if look {
                "x log(x) terms add to the fit".into()
            } else {
                "not flagged: no clear bend".into()
            }
        }
        CheckKind::Influence => match c.df1.map_or(0, |k| k.clamp(0.0, 1e9) as usize) {
            0 => "not flagged: no case over 4/n".into(),
            1 => "1 case pulls hard".into(),
            k => format!("{k} cases pull hard"),
        },
        _ => crate::checks::why(f, kind),
    }
}

/// A logistic model's card for a check, or `None` when R sent none of that
/// kind.
pub fn card(f: &LmFacts, kind: CheckKind, places: usize) -> Option<Card> {
    if kind == CheckKind::Tangle {
        let mut c = lm_card(f, kind, places)?;
        c.read_more = manual();
        c.elsewhere = DIAGNOSTICS;
        c.notes.push(yours());
        return Some(c);
    }
    let c = f.check(kind)?;
    let look = c.status == CheckStatus::Look;
    let mut notes = Vec::new();
    let mut readings = Vec::new();
    let mut picture = None;
    let (lead, elsewhere, sources): (&str, Elsewhere, Vec<&'static str>) = match kind {
        CheckKind::Separation => {
            let rows = c.number.clamp(0.0, 1e9) as usize;
            let named: Vec<&str> = f.edges.iter().map(|(r, _)| r.as_str()).take(8).collect();
            readings.push(Reading {
                value: whole(c.number),
                caption: "rows at 0 or 1".into(),
                text: if named.is_empty() {
                    "Rows whose fitted probability is 0 or 1 to R's precision.".into()
                } else {
                    format!(
                        "Rows whose fitted probability is 0 or 1 to R's precision: {}{}.",
                        and_list(&named),
                        if rows > named.len() { " and more" } else { "" }
                    )
                },
            });
            if let Some(iter) = c.df1 {
                let settled = c.df2 != Some(0.0);
                readings.push(Reading {
                    value: whole(iter),
                    caption: "iterations".into(),
                    text: if settled {
                        format!(
                            "R's fit settled after {} steps (it stops at {}).",
                            whole(iter),
                            whole(MAXIT)
                        )
                    } else {
                        format!(
                            "R's fit did not settle in {} steps: the numbers are where it stopped.",
                            whole(iter)
                        )
                    },
                });
            }
            if let Some(t) = f.term(&c.word) {
                readings.push(Reading {
                    value: num(t.se, places),
                    caption: "largest SE".into(),
                    text: format!(
                        "{}: under separation a standard error grows very large next to its estimate.",
                        c.word
                    ),
                });
            }
            notes.push(if look {
                Note {
                    tone: Tone::Warn,
                    lead: "Past the usual cut:".into(),
                    text: if rows > 0 {
                        format!("{} sit at a fitted probability of 0 or 1. A predictor, or a mix of them, splits the yes and no rows there, so the coefficients involved drift toward infinity and their size, SE and p are not to be read. Look at which predictor does it and why: a category with only yes or only no, or a predictor that settles the outcome.", if rows == 1 { "One row".to_string() } else { format!("{rows} rows") })
                    } else {
                        "R's fit did not converge, which separation often causes; the numbers are where it stopped.".into()
                    },
                }
            } else {
                Note {
                    tone: Tone::Good,
                    lead: "Under the usual cut:".into(),
                    text: "no row has a fitted probability of 0 or 1, and R's fit settled.".into(),
                }
            });
            picture = separation_picture(f);
            if picture.is_some() {
                notes.push(Note {
                    tone: Tone::Plain,
                    lead: "In the picture:".into(),
                    text: "each row at its fitted log odds, at 1 for yes and 0 for no, with the logistic curve. Where the yes and no rows overlap along the log odds, the model is unsure; where they do not overlap at all, that is separation.".into(),
                });
            }
            (
                "Do the yes and no rows overlap along the fitted log odds? When a predictor, or a mix of them, splits them perfectly, the fitted probabilities run to 0 or 1 and the coefficients have no finite value. R's warning \"fitted probabilities numerically 0 or 1 occurred\" says the same.",
                SEPARATION,
                vec![ALBERT_ANDERSON, HEINZE_SCHEMPER, FIRTH],
            )
        }
        CheckKind::Events => {
            let rare = c.df1.unwrap_or_default();
            let k = c.df2.unwrap_or_default();
            let which = if c.word.is_empty() {
                String::new()
            } else {
                format!(" ({})", c.word)
            };
            readings.push(Reading {
                value: num(c.number, 1),
                caption: "per coefficient".into(),
                text: format!(
                    "{} rows of the rarer outcome{which} for {} coefficient{} beyond the intercept.",
                    whole(rare),
                    whole(k),
                    if (k - 1.0).abs() < f64::EPSILON { "" } else { "s" }
                ),
            });
            notes.push(if look {
                Note {
                    tone: Tone::Warn,
                    lead: "Under the rule of 10:".into(),
                    text: "with fewer events per coefficient, coefficients tend to be biased away from 0 and their intervals can be off. The rule is a rough guide: later work finds 5 to 9 often enough (Vittinghoff and McCulloch). Firth's penalized fit lowers the bias; fewer predictors is the other usual answer.".into(),
                }
            } else {
                Note {
                    tone: Tone::Good,
                    lead: "At or over the rule of 10:".into(),
                    text: "the rarer outcome has about 10 rows or more for each coefficient.".into(),
                }
            });
            notes.push(Note {
                tone: Tone::Plain,
                lead: "No p-value:".into(),
                text: "a count read against a rule of thumb, not a test.".into(),
            });
            (
                "Are there enough rows of the rarer outcome for the number of coefficients? A common rule of thumb asks for about 10 per coefficient (Peduzzi and others).",
                DIAGNOSTICS,
                vec![PEDUZZI, VITTINGHOFF, FIRTH],
            )
        }
        CheckKind::Logit => {
            readings.push(Reading {
                value: num(c.number, places),
                caption: format!("χ² ({} df)", c.df1.map_or_else(|| "NA".into(), whole)),
                text: format!(
                    "How much the x log(x) terms lower the deviance. Tested: {}.",
                    if c.word.is_empty() { "none" } else { &c.word }
                ),
            });
            readings.push(Reading {
                value: c.p.map_or_else(|| "NA".into(), crate::explain::p_label),
                caption: String::new(),
                text: p_meaning(kind, c.p),
            });
            let tested: Vec<&str> = c.word.split(", ").collect();
            let untested: Vec<&str> = f
                .slopes()
                .filter(|t| t.sd.is_some() && !tested.contains(&t.name.as_str()))
                .map(|t| t.name.as_str())
                .collect();
            if !untested.is_empty() {
                notes.push(Note {
                    tone: Tone::Plain,
                    lead: "Not tested:".into(),
                    text: format!(
                        "{}: Box–Tidwell needs a predictor whose values are all above 0 (a square of it can still be tried).",
                        and_list(&untested)
                    ),
                });
            }
            notes.push(if look {
                Note {
                    tone: Tone::Warn,
                    lead: "Past the usual cut:".into(),
                    text: format!("the x log(x) terms help ({}), so the log odds may bend with a predictor rather than follow a straight line. A single coefficient then averages over the curve.", p_side(c.p)),
                }
            } else {
                Note {
                    tone: Tone::Good,
                    lead: "Under the usual cut:".into(),
                    text: format!("the x log(x) terms add nothing clear ({}).", p_side(c.p)),
                }
            });
            picture = residual_picture(f);
            if picture.is_some() {
                notes.push(Note {
                    tone: Tone::Plain,
                    lead: "In the picture:".into(),
                    text: "each row's standardized deviance residual against its fitted log odds. With a 0/1 outcome the points fall in two bands, so read the smooth curve through them: a clear bend away from 0 hints at a curve the model misses.".into(),
                });
            }
            (
                "Do the log odds change in a straight line with each numeric predictor? Box–Tidwell adds x log(x) for each predictor tested and asks whether the fit improves.",
                DIAGNOSTICS,
                vec![BOX_TIDWELL, HOSMER],
            )
        }
        CheckKind::Influence => {
            let rows = pulling_rows(f);
            if let Some(cut) = c.cut {
                readings.push(Reading {
                    value: num(cut, places.max(3)),
                    caption: "4/n".into(),
                    text: format!(
                        "The usual cut for a closer look: 4 divided by the {} rows.",
                        f.n.map_or_else(|| "number of".into(), whole)
                    ),
                });
            }
            readings.extend(f.cases.iter().map(|case| Reading {
                value: num(case.cooks, places),
                caption: "Cook's D".into(),
                text: case.row.clone(),
            }));
            notes.push(if rows.is_empty() {
                Note {
                    tone: Tone::Good,
                    lead: "Under the usual cut:".into(),
                    text: "no case has a Cook's distance over 4/n.".into(),
                }
            } else {
                let over = c.df1.map_or(rows.len(), |k| k.clamp(0.0, 1e9) as usize);
                let named = if over > rows.len() {
                    format!("{} (the first {} named)", cases_count(over), rows.len())
                } else {
                    cases_count(over)
                };
                Note {
                    tone: Tone::Warn,
                    lead: "Past the usual cut:".into(),
                    text: format!("{named} over 4/n: {}. A case over the cut is not wrong: check it is entered right, then see whether the coefficients change without it. In a logistic model a large distance often comes from a row whose outcome the model found unlikely.", and_list(&rows)),
                }
            });
            notes.push(Note {
                tone: Tone::Plain,
                lead: "No p-value:".into(),
                text: "Cook's D is a measure read against a cut (4/n), not a test.".into(),
            });
            picture = cooks_picture(f, c);
            (
                "Does any case move the fit much on its own? Cook's distance, carried over to logistic models by Pregibon, measures how far the coefficients shift when a case is left out.",
                DIAGNOSTICS,
                vec![PREGIBON, COOK, HOSMER],
            )
        }
        CheckKind::Spread
        | CheckKind::Normal
        | CheckKind::Form
        | CheckKind::Pull
        | CheckKind::Tangle => {
            return None;
        }
    };
    let w = words(kind);
    notes.push(Note {
        tone: Tone::Plain,
        lead: "What to look for:".into(),
        text: lower(w.look_for),
    });
    notes.push(Note {
        tone: Tone::Plain,
        lead: "If it fails:".into(),
        text: format!(
            "the estimates: {}. The p-values: {}.",
            lower(w.estimates),
            lower(w.p_values)
        ),
    });
    notes.push(yours());
    Some(Card {
        title: name(kind).into(),
        context: format!("{} · {}", test(kind), in_model(f)),
        badge: Some(capital(status_words(c.status))),
        lead: lead.into(),
        readings,
        table: None,
        notes,
        read_more: manual(),
        elsewhere,
        sources,
        actions: if look { remedies(f, kind) } else { Vec::new() },
        picture,
        raw: String::new(),
        rocky: String::new(),
    })
}

/// The note every logistic check card ends with: the check is a tool.
fn yours() -> Note {
    Note {
        tone: Tone::Plain,
        lead: "Yours to judge:".into(),
        text: "a check reads a number against a usual cut. Whether it matters depends on your question and your data.".into(),
    }
}

/// Each row at its fitted log odds and its outcome (0 or 1, from the sign of
/// its deviance residual), with the logistic curve; the rows at 0 or 1
/// marked.
fn separation_picture(f: &LmFacts) -> Option<Picture> {
    let points: Vec<[f64; 2]> = f
        .points
        .iter()
        .map(|p| [p.fitted, if p.resid > 0.0 { 1.0 } else { 0.0 }])
        .collect();
    let (lo, hi) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[0]), hi.max(p[0]))
        });
    if points.is_empty() || !lo.is_finite() || !hi.is_finite() || hi <= lo {
        return None;
    }
    let curve = (0..=60)
        .map(|i| {
            let x = lo + (hi - lo) * f64::from(i) / 60.0;
            [x, 1.0 / (1.0 + (-x).exp())]
        })
        .collect();
    let marked = f
        .edges
        .iter()
        .filter_map(|(row, index)| {
            let p = f.points.iter().find(|p| Some(p.row) == *index)?;
            Some((
                [p.fitted, if p.resid > 0.0 { 1.0 } else { 0.0 }],
                row.clone(),
            ))
        })
        .collect();
    Some(Picture {
        points,
        marked,
        curve,
        x_label: "Fitted log odds".into(),
        y_label: "Outcome (1 yes, 0 no) and fitted probability".into(),
        ..Picture::default()
    })
}

/// The standardized deviance residuals against the fitted log odds, with
/// R's lowess smooth.
fn residual_picture(f: &LmFacts) -> Option<Picture> {
    let picture = Picture {
        points: f.points.iter().map(|p| [p.fitted, p.resid]).collect(),
        level: Some((0.0, "0".into())),
        curve: f.smooth.clone(),
        x_label: "Fitted log odds".into(),
        y_label: "Standardized deviance residuals".into(),
        ..Picture::default()
    };
    (!picture.points.is_empty()).then_some(picture)
}

/// Each row's Cook's distance, the cases over 4/n marked.
fn cooks_picture(f: &LmFacts, c: &Check) -> Option<Picture> {
    let picture = Picture {
        kind: PictureKind::Bars,
        points: f
            .points
            .iter()
            .filter_map(|p| Some([p.row as f64, p.cooks?]))
            .collect(),
        marked: f
            .cases
            .iter()
            .filter_map(|case| Some(([case.index? as f64, case.cooks], case.row.clone())))
            .collect(),
        level: c.cut.map(|cut| (cut, "4/n".into())),
        x_label: "Row".into(),
        y_label: "Cook's D".into(),
        ..Picture::default()
    };
    (!picture.points.is_empty()).then_some(picture)
}

/// The assumptions table of a logistic model: a row for each check R sent,
/// then independence, which comes from the design.
pub fn assumptions(f: &LmFacts) -> Vec<Assumption> {
    let mut rows = Vec::new();
    for kind in ORDER {
        let Some(c) = f.check(kind) else { continue };
        let w = words(kind);
        rows.push(Assumption {
            name: w.assumption,
            kind: Some(kind),
            status: c.status,
            result: format!("{} · {}", test(kind), verdict(c)),
            why: why(f, kind),
            estimates: w.estimates,
            p_values: w.p_values,
            try_it: try_it(f, kind),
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
            try_it: clustered(f),
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::parse_lm;

    /// `glm(am ~ wt + hp, binomial, cars)`'s checks as R 4.4.3 sends them,
    /// and a separated fit's.
    const CARS: &str = "kind\tlogit\n\
        formula\tam ~ wt + hp\n\
        response\tam\t\n\
        data\tcars\n\
        n\t32\n\
        object\tfit\n\
        events\t13\t1\t0\n\
        term\t(Intercept)\t18.87\t7.44\t2.53\t0.0113\t4.28\t33.46\tNA\tNA\tNA\t\n\
        term\twt\t-8.08\t3.07\t-2.63\t0.0084\t-14.1\t-2.07\tNA\t0.98\t3.22\t\n\
        term\thp\t0.036\t0.0177\t2.04\t0.0409\t0.0015\t0.071\tNA\t68.6\t146.7\t\n\
        check\tseparation\tfine\t0\tNA\t8\t1\tNA\t(Intercept)\n\
        check\tevents\tlook\t6.5\tNA\t13\t2\t10\t1\n\
        vif\twt\t2.4443\t1\n\
        vif\thp\t2.4443\t1\n\
        check\ttangle\tfine\t2.4443\tNA\tNA\tNA\tNA\twt\n\
        check\tlogit\tfine\t1.13179\t0.567852\t2\tNA\tNA\twt, hp\n\
        check\tinfluence\tlook\t0.791791\tNA\t2\tNA\t0.125\tToyota Corona\n\
        case\tToyota Corona\t0.791791\t21\n\
        case\tMazda RX4 Wag\t0.203404\t2\n\
        pt\t2\t-1.5\t1.2\t0.2\n\
        pt\t21\t2.1\t-2.3\t0.79\n\
        pt\t5\t0.3\t0.8\t0.01\n";

    fn cars() -> LmFacts {
        parse_lm(CARS).unwrap_or_default()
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
        let f = cars();
        assert_eq!(f.checks.len(), 5);
        assert_eq!(
            crate::checks::summary(&f).as_deref(),
            Some("2 worth a look (events per predictor and cases that pull the fit) · 3 fine")
        );
        let rows = assumptions(&f);
        let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            [
                "No separation",
                "Enough events",
                "Straight in the logit",
                "Predictors not tangled",
                "No case pulls the fit",
                "Independent rows"
            ]
        );
        let row = |k| rows.iter().find(|r| r.kind == Some(k)).cloned();
        assert_eq!(
            row(CheckKind::Events).map(|r| r.why),
            Some("6.5 per coefficient, under 10".into())
        );
        assert_eq!(
            row(CheckKind::Influence).map(|r| r.result),
            Some("Cook's D · worth a look (2 cases)".into())
        );
        assert_eq!(
            row(CheckKind::Separation).map(|r| r.why),
            Some("not flagged: no row at 0 or 1".into())
        );
        // the Try links are the usual steps
        assert_eq!(
            row(CheckKind::Events)
                .and_then(|r| r.try_it)
                .map(|t| t.label),
            Some("Firth logistic".into())
        );
        assert_eq!(
            row(CheckKind::Logit)
                .and_then(|r| r.try_it)
                .map(|t| t.label),
            Some("Try a curve".into())
        );
    }

    #[test]
    fn each_card_reads_its_numbers_and_leaves_the_call_to_the_user() {
        let f = cars();
        let c = card(&f, CheckKind::Events, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(t.contains("6.5 | per coefficient | 13 rows of the rarer outcome (1) for 2 coefficients beyond the intercept."), "{t}");
        assert!(t.contains("Under the rule of 10:"), "{t}");
        assert!(t.contains("Yours to judge:"), "{t}");
        assert_eq!(
            c.actions
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            ["Firth logistic"]
        );
        let c = card(&f, CheckKind::Logit, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&c);
        assert!(t.contains("Tested: wt, hp."), "{t}");
        assert!(
            t.contains(
                "Box–Tidwell starts from the idea that the log odds change in a straight line"
            ),
            "{t}"
        );
        assert!(c.actions.is_empty());
        let c = card(&f, CheckKind::Influence, 2).unwrap_or_else(|| panic!("no card"));
        assert!(all_text(&c).contains("2 cases over 4/n: Toyota Corona and Mazda RX4 Wag."));
        assert_eq!(c.picture.as_ref().map(|p| p.marked.len()), Some(2));
        // the VIF card is the linear model's, sent to the logistic page
        let c = card(&f, CheckKind::Tangle, 2).unwrap_or_else(|| panic!("no card"));
        assert_eq!(c.read_more.slug, MANUAL_PAGE);
        assert_eq!(c.elsewhere.url, UCLA_LOGIT_DIAGNOSTICS);
        // a linear model's kinds have no logistic card
        assert!(card(&f, CheckKind::Spread, 2).is_none());
        assert!(card(&LmFacts::default(), CheckKind::Events, 2).is_none());
    }

    #[test]
    fn separation_reads_the_rows_at_zero_or_one() {
        let text = CARS
            .replace(
                "check\tseparation\tfine\t0\tNA\t8\t1\tNA\t(Intercept)",
                "check\tseparation\tlook\t2\tNA\t25\t0\tNA\twt\nedge\tFiat 128\t2\nedge\tHonda Civic\t5",
            );
        let f = parse_lm(&text).unwrap_or_default();
        let c = f
            .check(CheckKind::Separation)
            .cloned()
            .unwrap_or_else(|| panic!("no check"));
        assert_eq!(separation_verdict(&c), "worth a look (2 rows)");
        assert_eq!(why(&f, CheckKind::Separation), "2 rows at 0 or 1");
        let card = card(&f, CheckKind::Separation, 2).unwrap_or_else(|| panic!("no card"));
        let t = all_text(&card);
        assert!(t.contains("Fiat 128 and Honda Civic"), "{t}");
        assert!(t.contains("did not settle in 25 steps"), "{t}");
        assert!(t.contains("3.07 | largest SE | wt:"), "{t}");
        assert_eq!(card.elsewhere.url, UCLA_SEPARATION);
        let pic = card.picture.unwrap_or_default();
        assert_eq!(pic.marked.len(), 2);
        assert!(pic.points.iter().all(|p| p[1] == 0.0 || p[1] == 1.0));
        // not converged, no row at the edge
        let mut c2 = c.clone();
        c2.number = 0.0;
        assert_eq!(separation_verdict(&c2), "worth a look (did not converge)");
    }
}
