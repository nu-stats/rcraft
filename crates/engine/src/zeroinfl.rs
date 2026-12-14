//! P8.7o zero-inflated: cards that read a zero-inflated model's numbers in
//! plain words, the counterpart of [`crate::poisson`] for `pscl::zeroinfl`
//! (the logit link for the zero part; Poisson or negative binomial counts).
//! The model has two parts and Results shows two tables: the count part
//! ([`ModelKind::ZeroInfl`], terms are rate ratios, read by the Poisson cards
//! with a note) and the zero part ([`ModelKind::ZeroPart`], terms are odds of
//! being a case that can only show 0, read here). A card is a general
//! explanation of a number with this model's numbers filled in by fixed
//! rules; it judges nothing for the user. The model's checks are read here
//! too.
//!
//! [`ModelKind::ZeroInfl`]: rcraft_rproto::model::ModelKind::ZeroInfl
//! [`ModelKind::ZeroPart`]: rcraft_rproto::model::ModelKind::ZeroPart

use rcraft_catalog::zeroinfl_checks as steps;
use rcraft_rproto::model::{Check, CheckStatus};

use crate::checks::{fit, run, status_words, test, tone, verdict, words, Assumption};
use crate::explain::{
    apa_p, capital, in_model, num, p_label, predictors, response_words, stars_card, term_words,
    unit, whole, Card, CheckKind, Elsewhere, LmFacts, ManualLink, Measure, Note, Reading, Remedy,
    TermFacts, Tone, Topic, ASA,
};
use crate::logit::{AGRESTI, AKAIKE, BURNHAM};
use crate::poisson::{self, CAMERON, HILBE};

/// The manual page the zero-inflated cards' Read more opens.
pub const MANUAL_PAGE: &str = "u-reading-a-zero-inflated-model";

/// UCLA OARC's R data analysis examples of zero-inflated Poisson and
/// negative binomial regression (checked 2026-12-13; listed in
/// `docs/network.md`).
pub const UCLA_ZIP_R: &str = "https://stats.oarc.ucla.edu/r/dae/zip/";
pub const UCLA_ZINB_R: &str = "https://stats.oarc.ucla.edu/r/dae/zinb/";
/// UCLA OARC's annotated output for the same two models (checked 2026-12-13).
pub const UCLA_ZIP_OUTPUT: &str =
    "https://stats.oarc.ucla.edu/stata/output/zero-inflated-poisson-regression/";
pub const UCLA_ZINB_OUTPUT: &str =
    "https://stats.oarc.ucla.edu/stata/output/zero-inflated-negative-binomial-regression/";

const LAMBERT: &str = "Lambert, D. (1992). Zero-inflated Poisson regression, with an application to defects in manufacturing. Technometrics, 34(1), 1–14.";
pub(crate) const ZEILEIS: &str = "Zeileis, A., Kleiber, C., & Jackman, S. (2008). Regression models for count data in R. Journal of Statistical Software, 27(8), 1–25.";
const VUONG: &str = "Vuong, Q. H. (1989). Likelihood ratio tests for model selection and non-nested hypotheses. Econometrica, 57(2), 307–333.";

pub(crate) fn manual(section: &str) -> ManualLink {
    ManualLink {
        slug: MANUAL_PAGE,
        label: format!("Reading a zero-inflated model › {section}"),
    }
}

/// UCLA's R example for this model's counts.
pub(crate) fn example(f: &LmFacts) -> Elsewhere {
    if f.is_zinb() {
        Elsewhere {
            url: UCLA_ZINB_R,
            label: "UCLA statistics pages › zero-inflated negative binomial regression in R, with an example",
        }
    } else {
        Elsewhere {
            url: UCLA_ZIP_R,
            label: "UCLA statistics pages › zero-inflated Poisson regression in R, with an example",
        }
    }
}

/// UCLA's annotated output for this model's counts.
fn output(f: &LmFacts) -> Elsewhere {
    if f.is_zinb() {
        Elsewhere {
            url: UCLA_ZINB_OUTPUT,
            label: "UCLA statistics pages › zero-inflated negative binomial output, annotated",
        }
    } else {
        Elsewhere {
            url: UCLA_ZIP_OUTPUT,
            label: "UCLA statistics pages › zero-inflated Poisson output, annotated",
        }
    }
}

/// "zero-inflated Poisson" or "zero-inflated negative binomial".
pub(crate) fn model_name(f: &LmFacts) -> &'static str {
    if f.is_zinb() {
        "zero-inflated negative binomial"
    } else {
        "zero-inflated Poisson"
    }
}

/// The card for `topic`, or `None` when the model has no such number.
pub fn card(f: &LmFacts, topic: &Topic, places: usize) -> Option<Card> {
    match topic {
        Topic::Term(name) if f.is_zero_part() => {
            let t = f.term(name)?;
            Some(if t.is_intercept() {
                zero_intercept_card(f, t, places)
            } else {
                zero_term_card(f, t, places)
            })
        }
        Topic::Term(_) => poisson::card(f, topic, places).map(|c| count_part(f, c)),
        Topic::Stars(name) => f.term(name).map(|t| {
            let mut c = stars_card(f, t);
            c.read_more = manual("Stars and p-values");
            c.elsewhere = output(f);
            c
        }),
        Topic::Measure(m) => measure_card(f, *m, places),
        Topic::Check(kind) => check_card(f, *kind, places),
    }
}

/// A count part's card from the Poisson cards, with a note on what the
/// count part is.
fn count_part(f: &LmFacts, mut c: Card) -> Card {
    c.notes.insert(
        0,
        Note {
            tone: Tone::Plain,
            lead: "The count part:".into(),
            text: format!(
                "this {} model has two parts. This number is from the part that gives the counts of the cases that can show them; the zero part (the second table) says which cases can only show 0. A rate ratio here is for the cases that can show a count.",
                model_name(f)
            ),
        },
    );
    c
}

/// The APA line of a zero-part term: the odds ratio, its interval, z and p.
fn apa_line(t: &TermFacts, places: usize) -> String {
    match t.odds_ratio() {
        Some((r, lo, hi)) => format!(
            "OR = {}, 95% CI [{}, {}], z = {}, {}",
            poisson::ratio(r, places),
            poisson::ratio(lo, places),
            poisson::ratio(hi, places),
            num(t.t, places),
            apa_p(t.p)
        ),
        None => format!(
            "b = {}, z = {}, {}",
            num(t.estimate, places),
            num(t.t, places),
            apa_p(t.p)
        ),
    }
}

/// A chance 0 to 1 as a percent: "27%".
fn pct(x: f64) -> String {
    let p = x * 100.0;
    if p < 1.0 && p > 0.0 {
        "under 1%".into()
    } else if p > 99.0 && p < 100.0 {
        "over 99%".into()
    } else {
        format!("{}%", whole(p.round()))
    }
}

fn zero_term_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let x = term_words(t);
    let null = t.is_null();
    let down = t.estimate < 0.0;
    let numeric = t.sd.is_some() || unit(&t.label).is_some();
    let lead = if null {
        format!("No clear link between {x} and being an always-zero case.")
    } else if numeric {
        format!(
            "More {x}, {} odds of an always-zero case.",
            if down { "lower" } else { "higher" }
        )
    } else {
        format!(
            "{}: {} odds of an always-zero case than the first group.",
            t.name,
            if down { "lower" } else { "higher" }
        )
    };
    let step = match (numeric, unit(&t.label)) {
        (true, Some(u)) => format!("Each extra {u}"),
        (true, None) => format!("Each extra 1 unit of {x}"),
        (false, _) => "This group, against the first,".to_string(),
    };
    let mut readings = Vec::new();
    if let Some((r, lo, hi)) = t.odds_ratio() {
        let (rs, los, his) = (
            poisson::ratio(r, places),
            poisson::ratio(lo, places),
            poisson::ratio(hi, places),
        );
        readings.push(Reading {
            value: rs.clone(),
            caption: "Odds ratio".into(),
            text: if null {
                format!(
                    "{step} multiplies the odds of an always-zero case by {rs}, but the 95% interval ({los} to {his}) includes 1, so the data cannot tell whether {x} raises or lowers them."
                )
            } else {
                format!(
                    "{step} multiplies the odds of an always-zero case by {rs} (95% interval {los} to {his}). Odds are the chance divided by 1 minus the chance."
                )
            },
        });
    }
    readings.push(Reading {
        value: p_label(t.p),
        caption: "p".into(),
        text: "How often a link this strong would turn up if the predictor had nothing to do with it. Not the chance the link is real.".into(),
    });
    let notes = vec![
        Note {
            tone: Tone::Plain,
            lead: "The zero part:".into(),
            text: format!(
                "in a {} model, some cases can only show 0, whatever the count part says. This number is about being one of those cases, not about the count. A 0 in the data can come from either part.",
                model_name(f)
            ),
        },
        Note {
            tone: Tone::Plain,
            lead: "Report:".into(),
            text: apa_line(t, places),
        },
    ];
    let (title, context) = if t.label.is_empty() {
        (t.name.clone(), in_model(f))
    } else {
        (t.label.clone(), format!("{} · {}", t.name, in_model(f)))
    };
    Card {
        title,
        context,
        badge: None,
        lead,
        readings,
        table: None,
        notes,
        read_more: manual("The zero part"),
        elsewhere: output(f),
        sources: vec![LAMBERT, ZEILEIS, AGRESTI],
        actions: Vec::new(),
        picture: None,
        raw: format!(
            "log odds {} · SE {} · z {}",
            num(t.estimate, places),
            num(t.se, places),
            num(t.t, places)
        ),
        rocky: String::new(),
    }
}

fn zero_intercept_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let chance = |b: f64| 1.0 / (1.0 + (-b).exp());
    let (p, lo, hi) = (chance(t.estimate), chance(t.low), chance(t.high));
    let all = predictors(f);
    let at_zero = match f.slopes().count() {
        0 => String::new(),
        1 => format!(" when {all} is 0"),
        _ => format!(" when {all} are all 0"),
    };
    Card {
        title: "Intercept".into(),
        context: format!("(Intercept) · {}", in_model(f)),
        badge: Some("Usually not read on its own".into()),
        lead: format!(
            "The chance of an always-zero case{at_zero} is about {}.",
            pct(p)
        ),
        readings: vec![Reading {
            value: pct(p),
            caption: "Chance".into(),
            text: format!(
                "The log odds {} turned into a chance{at_zero}: {} (95% interval {} to {}).",
                num(t.estimate, places),
                pct(p),
                pct(lo),
                pct(hi)
            ),
        }],
        table: None,
        notes: vec![Note {
            tone: Tone::Plain,
            lead: "Read it with care:".into(),
            text: "a predictor at 0 is often outside the data, so this is a starting point for the other rows more than a finding.".into(),
        }],
        read_more: manual("The zero part"),
        elsewhere: output(f),
        sources: vec![LAMBERT, ZEILEIS],
        actions: Vec::new(),
        picture: None,
        raw: format!(
            "log odds {} · SE {}",
            num(t.estimate, places),
            num(t.se, places)
        ),
        rocky: String::new(),
    }
}

fn measure_card(f: &LmFacts, m: Measure, places: usize) -> Option<Card> {
    let value = m.value(f)?;
    let shown = m.shown(f, places)?;
    let y = response_words(f);
    let n =
        f.n.map_or_else(|| "the rows".into(), |n| format!("the {} rows", whole(n)));
    let (title, about, lead, readings, notes, section, sources) = match m {
        Measure::Aic => (
            "AIC",
            "fit with a charge for each number estimated",
            "For choosing between models: lower is better.".to_string(),
            vec![Reading {
                value: shown,
                caption: "AIC".into(),
                text: format!(
                    "−2 times the log likelihood plus 2 for each number the model estimated (here {}, the two parts together). Lower is better, but only between models of the same outcome fitted to the same rows.",
                    f.loglik.map_or_else(|| "NA".into(), |(_, k)| whole(k))
                ),
            }],
            vec![Note {
                tone: Tone::Plain,
                lead: "On its own it means nothing:".into(),
                text: "a single AIC has no scale. Compare it with the same counts fitted without a zero part: the step of the Zero part check puts them side by side.".into(),
            }],
            "Deviance and AIC",
            vec![AKAIKE, BURNHAM],
        ),
        Measure::ZeroShare => {
            let (min, max) = f.zero_share.map_or((0.0, 0.0), |z| (z.min, z.max));
            (
                "Extra zeros",
                "how many cases the zero part says can only show 0",
                format!("About {} of the cases are always-zero cases.", pct(value)),
                vec![Reading {
                    value: pct(value),
                    caption: "Average chance".into(),
                    text: format!(
                        "The average, over {n}, of the chance the zero part gives that a case can only show 0. Row by row it runs from {} to {}.",
                        pct(min),
                        pct(max)
                    ),
                }],
                vec![Note {
                    tone: Tone::Plain,
                    lead: "Not the share of zeros:".into(),
                    text: "the zeros in the data are more than this, because the count part gives zeros too, as a count of 0 among the cases that can show a count.".into(),
                }],
                "The zero part",
                vec![LAMBERT, ZEILEIS],
            )
        }
        Measure::Dispersion => (
            "Dispersion",
            "how far the counts vary from what the model expects",
            "Near 1 is what the model itself expects.".to_string(),
            vec![Reading {
                value: shown,
                caption: "Pearson χ² / df".into(),
                text: "The squared Pearson residuals summed (each miss over the spread the model expects), over the residual degrees of freedom. Near 1, the counts vary as the model expects; well over 1, they vary more.".into(),
            }],
            vec![Note {
                tone: Tone::Plain,
                lead: "A number to read, not a verdict:".into(),
                text: "how far from 1 matters depends on your question and how many rows there are.".into(),
            }],
            "Model checks",
            vec![CAMERON, ZEILEIS],
        ),
        Measure::Theta => {
            let th = f.theta?;
            let mut readings = vec![Reading {
                value: shown,
                caption: "Theta".into(),
                text: format!(
                    "How far the counts of {y} run past what a Poisson count would. The variance is the mean plus the mean squared over theta, so a small theta is a lot of extra spread and a large one is close to Poisson."
                ),
            }];
            if let Some(se) = th.se {
                readings.push(Reading {
                    value: num(se, places),
                    caption: "SE of theta".into(),
                    text: "Its standard error.".into(),
                });
            }
            if let (Some(lr), Some(p)) = (th.lr, th.lr_p) {
                readings.push(Reading {
                    value: num(lr, places),
                    caption: "Against zero-inflated Poisson".into(),
                    text: format!(
                        "The likelihood-ratio chi-square of the extra spread, against the zero-inflated Poisson model with the same parts, on 1 degree of freedom, p {}. The p is halved because the Poisson model sits on the edge of the negative binomial one.",
                        p_label(p)
                    ),
                });
            }
            (
                "Theta",
                "the extra spread of the counts",
                "A small theta means the counts vary a lot more than Poisson.".to_string(),
                readings,
                vec![Note {
                    tone: Tone::Plain,
                    lead: "Not the dispersion:".into(),
                    text: "theta is the spread the model estimates. It is not the Pearson χ² / df ratio of the Spread of the counts check.".into(),
                }],
                "Model checks",
                vec![HILBE, ZEILEIS],
            )
        }
        Measure::Rows => (
            "Rows used",
            "the rows the model used",
            format!("The model used {n}."),
            vec![Reading {
                value: shown,
                caption: "Rows".into(),
                text: format!(
                    "The rows with every variable the model needs, in both parts. A row missing any of them is left out. {}",
                    f.rows
                        .filter(|r| (*r - value).abs() > 0.5)
                        .map_or_else(String::new, |r| format!("The data frame has {}.", whole(r)))
                ),
            }],
            Vec::new(),
            "Results that are not significant",
            vec![ZEILEIS],
        ),
        _ => return None,
    };
    Some(Card {
        title: title.into(),
        context: format!("{about} · {}", in_model(f)),
        badge: None,
        lead,
        readings,
        table: None,
        notes,
        read_more: manual(section),
        elsewhere: output(f),
        sources,
        actions: Vec::new(),
        picture: None,
        raw: String::new(),
        rocky: String::new(),
    })
}

// ---- the checks ----

/// The order of the checks in the assumptions table.
const ORDER: [CheckKind; 5] = [
    CheckKind::Inflation,
    CheckKind::Theta,
    CheckKind::Dispersion,
    CheckKind::Zeros,
    CheckKind::Offset,
];

/// The "you could" steps of a check that is worth a look.
pub fn remedies(f: &LmFacts, kind: CheckKind) -> Vec<Remedy> {
    let seen = || {
        run(
            "Counts seen and expected",
            "Print the rows with each count, as the data show them and as the model expects them",
            steps::count_table(fit(f)),
        )
    };
    let list = match kind {
        CheckKind::Inflation => vec![
            run(
                "Without a zero part",
                "Fit the same counts without a zero part beside this model and print Vuong's test of the two (pscl)",
                steps::without_zero_part(fit(f), f.is_zinb()),
            ),
            seen(),
        ],
        CheckKind::Zeros | CheckKind::Dispersion => vec![seen()],
        _ => Vec::new(),
    };
    list.into_iter().flatten().collect()
}

/// Why a check was flagged, or not, in a short phrase for the assumptions
/// table.
pub fn why(f: &LmFacts, kind: CheckKind) -> String {
    let Some(c) = f.check(kind) else {
        return String::new();
    };
    let look = c.status == CheckStatus::Look;
    match kind {
        CheckKind::Inflation if look => "the zero part gives no clear gain".into(),
        CheckKind::Inflation => "not flagged: the zero part improves the fit".into(),
        CheckKind::Theta if look => "no clear extra spread over Poisson".into(),
        CheckKind::Theta => "not flagged: the counts spread beyond Poisson".into(),
        CheckKind::Dispersion if look => "the counts vary more than the model expects".into(),
        CheckKind::Dispersion => "not flagged: about the spread the model expects".into(),
        CheckKind::Zeros if look => "zeros seen and expected differ".into(),
        CheckKind::Zeros => "not flagged: about the zeros the model expects".into(),
        CheckKind::Offset => "named, not judged".into(),
        _ => String::new(),
    }
}

/// The assumptions table of a zero-inflated model.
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
            try_it: if c.status == CheckStatus::Look {
                remedies(f, kind).into_iter().next()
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

fn p_reading(c: &Check, holds: &str, what: &str) -> Reading {
    Reading {
        value: c.p.map_or_else(|| "NA".into(), p_label),
        caption: "p".into(),
        text: match c.p {
            Some(p) => format!(
                "If {holds}, {what} would turn up {}.",
                if p >= 0.5 {
                    format!(
                        "in about {} of every 100 samples",
                        whole((p * 100.0).round())
                    )
                } else {
                    crate::rocky::one_in(p)
                }
            ),
            None => "R gave no p-value here.".into(),
        },
    }
}

fn status_note(c: &Check, look: &str, fine: &str) -> Note {
    Note {
        tone: tone(c.status),
        lead: format!("{}:", capital(status_words(c.status))),
        text: if c.status == CheckStatus::Look {
            look.into()
        } else {
            fine.into()
        },
    }
}

fn check_card(f: &LmFacts, kind: CheckKind, places: usize) -> Option<Card> {
    let c = f.check(kind)?;
    let look = c.status == CheckStatus::Look;
    let mut readings = Vec::new();
    let mut notes = Vec::new();
    let (title, lead, sources): (&str, &str, Vec<&'static str>) = match kind {
        CheckKind::Inflation => {
            readings.push(Reading {
                value: num(c.number, places),
                caption: "Vuong z".into(),
                text: "The AIC-corrected Vuong statistic for this model against the same counts fitted without a zero part. Below 0 favors the zero-inflated model; above 0 favors the model without a zero part.".into(),
            });
            readings.push(p_reading(
                c,
                "the zero part made no difference",
                "a statistic this far below 0, or further,",
            ));
            if let Some(raw) = c.cut {
                readings.push(Reading {
                    value: num(raw, places),
                    caption: "Without the AIC correction".into(),
                    text:
                        "The same statistic without the charge for the zero part's extra numbers."
                            .into(),
                });
            }
            notes.push(status_note(
                c,
                "the zero part does not clearly improve on the same counts without one. A model without a zero part is simpler and may do as well.",
                "the zero part improves on the same counts without one, so the extra zeros are worth modeling apart.",
            ));
            notes.push(Note {
                tone: Tone::Plain,
                lead: "A tool, not a verdict:".into(),
                text: "Vuong's test compares two models that are not nested, so it asks which is closer to the data, not whether either is true. The Zeros check looks at the zeros themselves.".into(),
            });
            (
                "Is the zero part needed?",
                if look {
                    "The zero part does not clearly beat the same counts without one."
                } else {
                    "The zero part improves on the same counts without one."
                },
                vec![VUONG, ZEILEIS],
            )
        }
        CheckKind::Theta => {
            readings.push(Reading {
                value: num(c.number, places),
                caption: "χ²".into(),
                text: "The likelihood-ratio chi-square of the extra spread, against the zero-inflated Poisson model with the same parts, on 1 degree of freedom.".into(),
            });
            readings.push(p_reading(
                c,
                "the counts varied as a Poisson model expects once the zeros are apart",
                "a chi-square this large",
            ));
            notes.push(status_note(
                c,
                "the counts do not clearly vary beyond Poisson once the zero part takes the extra zeros, so the simpler zero-inflated Poisson model may do. The p is halved because Poisson sits on the edge of the negative binomial.",
                "the counts vary more than Poisson even with the zero part, so the negative binomial counts are worth their extra number.",
            ));
            (
                "Extra spread",
                if look {
                    "No clear extra spread over Poisson."
                } else {
                    "The counts spread beyond Poisson."
                },
                vec![HILBE, ZEILEIS],
            )
        }
        CheckKind::Dispersion => {
            readings.push(Reading {
                value: num(c.number, places),
                caption: "Pearson χ² / df".into(),
                text: format!(
                    "The squared Pearson residuals summed, over {} degrees of freedom. Near 1, the counts vary as the model expects.",
                    c.df1.map_or_else(|| "the residual".into(), whole)
                ),
            });
            notes.push(status_note(
                c,
                "over 1.5, the counts vary more than the model expects, so the SEs are probably too small.",
                "not over 1.5: the counts vary about as the model expects.",
            ));
            (
                "Spread of the counts",
                if look {
                    "The counts vary more than the model expects."
                } else {
                    "The counts vary about as the model expects."
                },
                vec![CAMERON, ZEILEIS],
            )
        }
        CheckKind::Zeros => {
            let (zeros, rows, expected) = (c.df1?, c.df2?, c.cut?);
            readings.push(Reading {
                value: whole(zeros),
                caption: "Zeros seen".into(),
                text: format!(
                    "Of {} rows, {} have a count of 0.",
                    whole(rows),
                    whole(zeros)
                ),
            });
            readings.push(Reading {
                value: num(expected, 1),
                caption: "Zeros expected".into(),
                text: "What the whole model expects: the always-zero cases plus the zeros of the counts, summed over the rows.".into(),
            });
            readings.push(p_reading(
                c,
                "the model gave the right number of zeros",
                "a gap this big, either way,",
            ));
            notes.push(status_note(
                c,
                "the zeros seen and expected differ by more than chance would. A rough test: it treats each row's chance of a 0 as known.",
                "the zeros seen are close to the zeros expected.",
            ));
            (
                "Zeros",
                if look {
                    "The zeros seen differ from the zeros expected."
                } else {
                    "The model gives about the zeros the data show."
                },
                vec![ZEILEIS, CAMERON],
            )
        }
        CheckKind::Offset => {
            readings.push(Reading {
                value: c.word.clone(),
                caption: "Offset".into(),
                text: "The exposure the counts are measured over, added to the log of the expected count with no coefficient of its own.".into(),
            });
            notes.push(Note {
                tone: Tone::Plain,
                lead: "Named, not judged:".into(),
                text: "whether the offset is the right exposure comes from how the data were collected. The offset is in the count part only; the zero part does not use it.".into(),
            });
            (
                "Offset",
                "The count part describes rates.",
                vec![CAMERON, ZEILEIS],
            )
        }
        _ => return None,
    };
    let mut sources = sources;
    sources.push(ASA);
    Some(Card {
        title: title.into(),
        context: in_model(f),
        badge: None,
        lead: lead.into(),
        readings,
        table: None,
        notes,
        read_more: manual("Model checks"),
        elsewhere: example(f),
        sources,
        actions: if look { remedies(f, kind) } else { Vec::new() },
        picture: None,
        raw: String::new(),
        rocky: String::new(),
    })
}
