//! P8.7o Poisson: cards that read a Poisson model's numbers in plain words,
//! the counterpart of [`crate::logit`] for `glm(..., family = poisson)` with
//! the log link. Each card is a general explanation of the number it is
//! about, with this model's numbers filled in by fixed rules ([`LmFacts`]
//! with `kind` [`ModelKind::Poisson`]); it reads nothing else and asks no
//! service. A card gives a number to read and judges nothing for the user:
//! the dispersion, the zeros and the spread of the counts are things to look
//! at, not checks done for them. Exact p values follow the owner's rule
//! ([`p_label`]).
//!
//! [`ModelKind::Poisson`]: rcraft_rproto::model::ModelKind::Poisson

use crate::explain::{
    apa_p, capital, count_words, how_often, in_model, num, p_label, predictors, response_words,
    rows, stars_card, term_words, unit, whole, Card, Elsewhere, LmFacts, ManualLink, Measure, Note,
    Reading, TermFacts, Tone, Topic, ALTMAN, APA, ASA, GELMAN_HILL,
};
use crate::logit::{unit_note, AGRESTI, AKAIKE, BURNHAM};

/// The manual page the Poisson cards' Read more opens.
pub const MANUAL_PAGE: &str = "u-reading-a-poisson-model";

/// UCLA OARC's R data analysis example of Poisson regression (checked
/// 2026-12-12; listed in `docs/network.md`).
pub const UCLA_POISSON_R: &str = "https://stats.oarc.ucla.edu/r/dae/poisson-regression/";
/// UCLA OARC's annotated Poisson regression output (checked 2026-12-12): a
/// printout read line by line, the same numbers as R's.
pub const UCLA_POISSON_OUTPUT: &str =
    "https://stats.oarc.ucla.edu/stata/output/poisson-regression/";

pub(crate) const EXAMPLE: Elsewhere = Elsewhere {
    url: UCLA_POISSON_R,
    label: "UCLA statistics pages › Poisson regression in R, with an example",
};
pub(crate) const OUTPUT: Elsewhere = Elsewhere {
    url: UCLA_POISSON_OUTPUT,
    label: "UCLA statistics pages › Poisson regression output, annotated",
};

/// UCLA OARC's R data analysis example of negative binomial regression and
/// its annotated output (both checked 2026-12-13; listed in
/// `docs/network.md`).
pub const UCLA_NEGBIN_R: &str = "https://stats.oarc.ucla.edu/r/dae/negative-binomial-regression/";
pub const UCLA_NEGBIN_OUTPUT: &str =
    "https://stats.oarc.ucla.edu/stata/output/negative-binomial-regression/";

/// A negative binomial model's card points at UCLA's pages for that model;
/// every other card is left as it is.
pub(crate) fn negbin_links(mut c: Card, f: &LmFacts) -> Card {
    if f.is_negbin() {
        if c.elsewhere.url == UCLA_POISSON_R {
            c.elsewhere = Elsewhere {
                url: UCLA_NEGBIN_R,
                label: "UCLA statistics pages › negative binomial regression in R, with an example",
            };
        } else if c.elsewhere.url == UCLA_POISSON_OUTPUT {
            c.elsewhere = Elsewhere {
                url: UCLA_NEGBIN_OUTPUT,
                label: "UCLA statistics pages › negative binomial regression output, annotated",
            };
        }
    }
    c
}

pub(crate) const CAMERON: &str = "Cameron, A. C., & Trivedi, P. K. (2013). Regression Analysis of Count Data (2nd ed.). Cambridge University Press.";
pub(crate) const HILBE: &str =
    "Hilbe, J. M. (2014). Modeling Count Data. Cambridge University Press.";

/// The manual page the negative binomial cards' Read more opens.
pub const NEGBIN_MANUAL_PAGE: &str = "u-reading-a-negative-binomial-model";

pub(crate) fn manual(f: &LmFacts, section: &str) -> ManualLink {
    if f.is_zeroinfl() || f.is_zero_part() {
        crate::zeroinfl::manual(section)
    } else if f.is_negbin() {
        ManualLink {
            slug: NEGBIN_MANUAL_PAGE,
            label: format!("Reading a negative binomial model › {section}"),
        }
    } else {
        ManualLink {
            slug: MANUAL_PAGE,
            label: format!("Reading a Poisson model › {section}"),
        }
    }
}

pub(crate) const VENABLES_RIPLEY: &str = crate::poisson_checks::VENABLES_RIPLEY;
pub(crate) const HILBE_NB: &str = crate::poisson_checks::HILBE_NB;

/// The Poisson card for `topic`, or `None` when the model has no such
/// number. A check's card comes from [`crate::poisson_checks`].
pub fn card(f: &LmFacts, topic: &Topic, places: usize) -> Option<Card> {
    card_of(f, topic, places).map(|c| negbin_links(c, f))
}

fn card_of(f: &LmFacts, topic: &Topic, places: usize) -> Option<Card> {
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
            c.read_more = manual(f, "Stars and p-values");
            c.elsewhere = OUTPUT;
            c
        }),
        Topic::Measure(m) => measure_card(f, *m, places),
        Topic::Check(kind) => crate::checks::card(f, *kind, places),
    }
}

/// The exposure the offset is the log of: `days` for `log(days)`.
pub fn exposure(f: &LmFacts) -> Option<String> {
    let inner = f
        .offset
        .trim()
        .strip_prefix("log(")?
        .strip_suffix(')')?
        .trim();
    let plain = !inner.is_empty()
        && inner
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    plain.then(|| inner.to_string())
}

/// What the model gives, without its article: "expected count of carb",
/// "expected number of carburetors" for a label that begins "Number of", or
/// "expected rate of carb" when the model has an offset.
fn quantity(f: &LmFacts) -> String {
    quantity_of(f, !f.offset.is_empty())
}

/// "expected count of carb" whatever the offset.
pub(crate) fn count_quantity(f: &LmFacts) -> String {
    quantity_of(f, false)
}

/// "expected rate of carb" whatever the offset.
pub(crate) fn rate_quantity(f: &LmFacts) -> String {
    quantity_of(f, true)
}

fn quantity_of(f: &LmFacts, rate: bool) -> String {
    let y = response_words(f);
    let lower = y.to_lowercase();
    let core = ["number of ", "count of ", "counts of "]
        .iter()
        .find(|p| lower.starts_with(**p))
        .and_then(|p| y.get(p.len()..))
        .filter(|c| !c.trim().is_empty());
    match (rate, core) {
        (false, Some(c)) => format!("expected number of {c}"),
        (false, None) => format!("expected count of {y}"),
        (true, Some(c)) => format!("expected rate of {c}"),
        (true, None) => format!("expected rate of {y}"),
    }
}

/// "the expected count of carb", or "the expected rate of carb" when the
/// model has an offset.
fn what(f: &LmFacts) -> String {
    format!("the {}", quantity(f))
}

/// "count" or "rate", by whether the model has an offset.
pub(crate) fn count_or_rate(f: &LmFacts) -> &'static str {
    if f.offset.is_empty() {
        "count"
    } else {
        "rate"
    }
}

/// "the offset log(days), so a rate per day" or the like, for a note.
fn offset_words(f: &LmFacts) -> String {
    match exposure(f) {
        Some(e) => format!(
            "this model has an offset, {}, so it describes the count for each unit of {e}",
            f.offset
        ),
        None => format!(
            "this model has an offset, {}, which is added to the log of the expected count with no coefficient of its own",
            f.offset
        ),
    }
}

/// The APA line for a term: the rate ratio, its interval, z and p.
pub fn apa_line(t: &TermFacts, places: usize) -> String {
    let rr = t.rate_ratio().map_or_else(
        || format!("b = {}, ", num(t.estimate, places)),
        |(r, lo, hi)| {
            format!(
                "RR = {}, 95% CI [{}, {}], ",
                ratio(r, places),
                ratio(lo, places),
                ratio(hi, places)
            )
        },
    );
    format!("{rr}z = {}, {}", num(t.t, places), apa_p(t.p))
}

/// A ratio for reading: one more decimal when it is within a tenth of 1, so
/// 1.0055 per unit reads 1.006 and not 1.01.
pub fn ratio(x: f64, places: usize) -> String {
    if x.is_finite() && (x - 1.0).abs() < 0.1 {
        num(x, places + 1)
    } else {
        num(x, places)
    }
}

/// "4% higher" or "20% lower", for a ratio between a tenth and ten.
fn percent_words(r: f64) -> Option<String> {
    if !(0.1..=10.0).contains(&r) {
        return None;
    }
    let change = ((r - 1.0) * 100.0).abs();
    Some(format!(
        "{}% {}",
        num(change, if change < 1.0 { 1 } else { 0 }),
        if r < 1.0 { "lower" } else { "higher" }
    ))
}

fn term_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let x = term_words(t);
    let null = t.is_null();
    let n = rows(f);
    let down = t.estimate < 0.0;
    let numeric = t.sd.is_some() || unit(&t.label).is_some();
    let lead = if null {
        format!("No clear link between {x} and {}.", what(f))
    } else if numeric {
        format!(
            "More {x}, a {} {}.",
            if down { "lower" } else { "higher" },
            quantity(f)
        )
    } else {
        format!(
            "{}: a {} {} than the first group.",
            t.name,
            if down { "lower" } else { "higher" },
            quantity(f)
        )
    };
    let step = match (numeric, unit(&t.label)) {
        (true, Some(u)) => format!("Each extra {u}"),
        (true, None) => format!("Each extra 1 unit of {x}"),
        (false, _) => "This group, against the first,".to_string(),
    };
    let mut readings = Vec::new();
    let rr = t.rate_ratio();
    if let Some((r, lo, hi)) = rr {
        let (lo, hi) = (ratio(lo, places), ratio(hi, places));
        readings.push(Reading {
            value: ratio(r, places),
            caption: "Rate ratio".into(),
            text: if null {
                format!("1 would mean no change. Range: {lo} to {hi}, which includes 1.")
            } else {
                format!(
                    "{step} multiplies {} by {}{}. Range: {lo} to {hi}.",
                    what(f),
                    ratio(r, places),
                    percent_words(r).map_or_else(String::new, |p| format!(" ({p})")),
                )
            },
        });
    }
    readings.push(Reading {
        value: p_label(t.p),
        caption: if null {
            "Not significant".into()
        } else {
            "Significant".into()
        },
        text: if null {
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
        "Log rate {} · SE {} · z {}: the raw numbers behind it.",
        num(t.estimate, places),
        num(t.se, places),
        num(t.t, places)
    );
    let mut notes = Vec::new();
    if !null {
        notes.push(crate::explain::held_note(f, t));
        if let Some((r, _, _)) = rr {
            let twice = r * r;
            notes.push(Note {
                tone: Tone::Plain,
                lead: "Multiplies, not adds:".into(),
                text: if numeric && twice.is_finite() {
                    format!(
                        "a rate ratio acts on {} itself. {step} multiplies it by {}; two such steps multiply it by {}, each applying to the result of the one before. It does not add a fixed number of counts, so the change in the count is bigger where the expected count is bigger.",
                        what(f),
                        ratio(r, places),
                        ratio(twice, places)
                    )
                } else {
                    format!(
                        "a rate ratio acts on {} itself. It does not add a fixed number of counts, so the change in the count is bigger where the expected count is bigger.",
                        what(f)
                    )
                },
            });
        }
        notes.extend(unit_note(t));
    }
    if !f.offset.is_empty() {
        notes.push(Note {
            tone: Tone::Plain,
            lead: "Offset:".into(),
            text: format!(
                "{}; a rate ratio then compares rates, with the exposure held the same.",
                capital(&offset_words(f))
            ),
        });
    }
    notes.push(Note {
        tone: Tone::Plain,
        lead: "Spread:".into(),
        text: match f.theta {
            _ if f.is_zeroinfl() => "the SE and the interval are for the count part with the zero part held as estimated, and take the model's spread as given. The checks look at the spread and at the zeros.".into(),
            Some(th) if f.is_negbin() => format!(
                "the SE and the interval take theta ({}) as known, though it was estimated from the same data, so they are a little narrower than they would be if its own uncertainty were counted. The Theta tile and the checks look at the spread.",
                num(th.value, places)
            ),
            _ => "the SE and the interval take the Poisson model's spread as given: a count that varies about as much as its expected value. If the counts vary more than that, the SE and the interval are narrower than the data's spread supports. The Dispersion tile gives a number to look at.".into(),
        },
    });
    notes.push(Note {
        tone: Tone::Plain,
        lead: "Report:".into(),
        text: apa_line(t, places),
    });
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
        read_more: manual(
            f,
            if null {
                "Results that are not significant"
            } else {
                "Coefficients and rate ratios"
            },
        ),
        elsewhere: EXAMPLE,
        sources: if null {
            vec![ALTMAN, ASA, CAMERON]
        } else {
            vec![CAMERON, GELMAN_HILL, ASA, APA]
        },
        actions: Vec::new(),
        picture: None,
        raw,
        rocky: term_scene(t, null, down, places),
    }
}

fn intercept_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let k = f.slopes().count();
    let all = predictors(f);
    let kind = count_or_rate(f);
    let at_zero = match k {
        0 => String::new(),
        1 => format!(" when {all} is 0"),
        _ => format!(" when {all} are all 0"),
    };
    let base = t.estimate.exp();
    let at_means: Option<f64> = f
        .slopes()
        .map(|s| s.mean.map(|m| s.estimate * m))
        .sum::<Option<f64>>()
        .map(|s| (s + t.estimate).exp())
        .filter(|v| v.is_finite());
    let per = match exposure(f) {
        Some(e) if !f.offset.is_empty() => format!(", for one unit of {e}"),
        _ if !f.offset.is_empty() => format!(", with the offset {} at 0", f.offset),
        _ => String::new(),
    };
    let mut readings = Vec::new();
    if base.is_finite() {
        readings.push(Reading {
            value: num(base, places),
            caption: format!("Expected {kind}"),
            text: if k == 0 {
                format!("The {}{per}, the same for every row.", quantity(f))
            } else {
                format!("The {}{at_zero}{per}. If no row is near that, it only places the model. Not a finding to report.", quantity(f))
            },
        });
    }
    let mut notes = Vec::new();
    if k > 0 {
        if let Some(v) = at_means {
            notes.push(Note {
                tone: Tone::Plain,
                lead: "To make it useful,".into(),
                text: format!(
                    "center {all} on their averages. Then it gives the expected {kind} for a typical row: {}{per}.",
                    num(v, places)
                ),
            });
        } else {
            notes.push(Note {
                tone: Tone::Plain,
                lead: "To make it useful,".into(),
                text: format!(
                    "center {all} on their averages. Then it gives the expected {kind} for a typical row."
                ),
            });
        }
    }
    Card {
        title: "(Intercept)".into(),
        context: in_model(f),
        badge: Some("Usually not read on its own".into()),
        lead: if k == 0 {
            format!("The overall {}.", quantity(f))
        } else {
            "The starting point of the model.".into()
        },
        readings,
        table: None,
        notes,
        read_more: manual(f, "The intercept"),
        elsewhere: OUTPUT,
        sources: vec![CAMERON, GELMAN_HILL],
        actions: Vec::new(),
        picture: None,
        raw: format!(
            "Log rate {} · SE {} · z {} · {}: the raw numbers behind it. Raised to e it is the expected {kind}.",
            num(t.estimate, places),
            num(t.se, places),
            num(t.t, places),
            p_label(t.p)
        ),
        rocky: crate::rocky::count_start(),
    }
}

/// "the data frame cars", or "the data".
fn data_words(f: &LmFacts) -> String {
    if f.data.is_empty() {
        "the data".into()
    } else {
        format!("the data frame {}", f.data)
    }
}

fn measure_card(f: &LmFacts, m: Measure, places: usize) -> Option<Card> {
    let value = m.value(f)?;
    let shown = m.shown(f, places)?;
    let all = predictors(f);
    let n = rows(f);
    let estimated = f.terms.len();
    let y = response_words(f);
    let (title, about, lead, readings, notes, section, elsewhere, sources) = match m {
        Measure::Deviance => {
            let mut readings = vec![Reading {
                value: shown,
                caption: "Residual deviance".into(),
                text: format!(
                    "How far the model's expected counts are from the counts of the {n} rows, summed: twice the log likelihood's gap to a model that matches every count. 0 would be a match; on its own the number has no scale."
                ),
            }];
            if let Some(df) = f.df_resid {
                readings.push(Reading {
                    value: whole(df),
                    caption: "Degrees of freedom".into(),
                    text: "The rows less the numbers the model estimated: the residual degrees of freedom the deviance is read against.".into(),
                });
            }
            if let Some(d0) = f.null_deviance {
                let df = f
                    .df_null
                    .map_or_else(String::new, |d| format!(", on {} degrees of freedom", whole(d)));
                readings.push(Reading {
                    value: num(d0, places),
                    caption: "Null deviance".into(),
                    text: format!(
                        "The same for the intercept alone, which gives every row the overall average count{df}."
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
                "how far the fit is from the counts",
                "How far the model's expected counts miss the counts. Smaller is closer.".to_string(),
                readings,
                vec![Note {
                    tone: Tone::Plain,
                    lead: "Read against its degrees of freedom:".into(),
                    text: if f.is_negbin() {
                        "for a negative binomial model, worked out with theta held at its estimate, a residual deviance near its degrees of freedom is what the model itself expects. With small expected counts that comparison is rough (Hilbe, 2011).".into()
                    } else {
                        "for a Poisson model whose expected counts are not small, a residual deviance near its degrees of freedom is what the model itself expects; the Dispersion tile gives it as a ratio. With small expected counts that comparison is rough (Cameron and Trivedi, 2013).".into()
                    },
                }],
                "Deviance and AIC",
                OUTPUT,
                vec![AGRESTI, CAMERON],
            )
        }
        Measure::Aic => (
            "AIC",
            "fit with a charge for each number estimated",
            "For choosing between models: lower is better.".to_string(),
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
        Measure::Lr => {
            let p = f.lr_p;
            let beats = p.is_some_and(|p| p < 0.05);
            let k = f.slopes().count();
            let (together, fit, not_fit) = if k > 1 {
                (format!("Together, {all}"), "fit", "do not fit")
            } else {
                (capital(&all), "fits", "does not fit")
            };
            let mut readings = vec![Reading {
                value: shown,
                caption: "χ²".into(),
                text: if beats {
                    format!("{together} {fit} the counts of {y} better than the intercept alone, by more than chance alone tends to give.")
                } else {
                    format!("{together} {not_fit} the counts of {y} better than the intercept alone by more than chance alone could give.")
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
            notes.push(if f.is_negbin() {
                Note {
                    tone: Tone::Plain,
                    lead: "Takes theta as given:".into(),
                    text: "like the SEs, the test holds theta at its estimate; the model with no predictors is fitted with the same theta. The Theta tile says how much the counts spread beyond Poisson.".into(),
                }
            } else {
                Note {
                    tone: Tone::Plain,
                    lead: "Takes the Poisson spread as given:".into(),
                    text: "like the SEs, the test assumes the counts vary about as much as their expected values. If they vary more, the drop looks larger than it should; the Dispersion tile gives a number to look at.".into(),
                }
            });
            (
                "Likelihood-ratio test",
                "does the model beat the intercept alone?",
                if beats {
                    "The model fits the counts better than the intercept alone.".to_string()
                } else {
                    "The model does not fit the counts better than the intercept alone.".to_string()
                },
                readings,
                notes,
                "The likelihood-ratio test",
                OUTPUT,
                vec![AGRESTI, APA],
            )
        }
        Measure::Dispersion => {
            let mut readings = Vec::new();
            if let Some(r) = f.pearson_per_df() {
                readings.push(Reading {
                    value: num(r, places),
                    caption: "Pearson χ² / df".into(),
                    text: format!(
                        "Pearson's chi-square, {}, divided by the {} residual degrees of freedom. About 1 when the counts vary as much as the Poisson model expects; above 1 when they vary more, below 1 when they vary less.",
                        f.pearson.map_or_else(String::new, |x| num(x, places)),
                        f.df_resid.map_or_else(String::new, whole)
                    ),
                });
            }
            if let Some(r) = f.deviance_per_df() {
                readings.push(Reading {
                    value: num(r, places),
                    caption: "Deviance / df".into(),
                    text: format!(
                        "The residual deviance, {}, divided by the same degrees of freedom. A second reading of the same thing; with small expected counts it is the rougher of the two.",
                        f.deviance.map_or_else(String::new, |x| num(x, places)),
                    ),
                });
            }
            if let Some(c) = f.counts {
                let expected = c.expected_zeros.map_or_else(String::new, |e| {
                    format!("; the fitted model expects about {}", num(e, 1))
                });
                readings.push(Reading {
                    value: whole(c.zeros),
                    caption: "Zeros".into(),
                    text: format!(
                        "{} of the {} rows have a count of 0{expected}. The largest count is {}.",
                        whole(c.zeros),
                        whole(c.rows),
                        whole(c.max)
                    ),
                });
            }
            let mut notes = Vec::new();
            if let Some(r) = f.pearson_per_df().filter(|r| *r > 0.0) {
                notes.push(Note {
                    tone: Tone::Plain,
                    lead: "What it does to the SEs:".into(),
                    text: format!(
                        "a quasi-Poisson model multiplies each of this model's SEs by the square root of Pearson χ² / df, here {}. The Poisson model dialog's Family list fits it; Statistics > Generalized models also has a negative binomial model.",
                        num(r.sqrt(), places)
                    ),
                });
            } else if f.pearson.is_none() {
                notes.push(Note {
                    tone: Tone::Plain,
                    lead: "Pearson's chi-square:".into(),
                    text: "it is given when RCraft can see the fitted model: the object named in summary(fit), or a glm() call of plain arguments.".into(),
                });
            }
            notes.push(Note {
                tone: Tone::Plain,
                lead: "Yours to judge:".into(),
                text: "this is a number to read, not a test result. How far from 1 matters depends on your question, the size of the counts and how many rows there are. Zeros and the spread of the counts are worth looking at in your data too.".into(),
            });
            (
                "Dispersion",
                "do the counts vary as the Poisson model expects?",
                "A number to read: about 1 when the counts vary as much as a Poisson model expects.".to_string(),
                readings,
                notes,
                "Dispersion",
                EXAMPLE,
                vec![CAMERON, HILBE],
            )
        }
        Measure::Theta => {
            let th = f.theta?;
            let mut readings = vec![Reading {
                value: shown,
                caption: "theta".into(),
                text: format!(
                    "How far the counts spread beyond Poisson. A row's variance is its expected count plus the square of that over theta, so a smaller theta is more spread; a very large theta is a Poisson model.{}",
                    th.se.map_or_else(String::new, |se| format!(" Its standard error is {}.", num(se, places)))
                ),
            }];
            if let (Some(lr), Some(p)) = (th.lr, th.lr_p) {
                readings.push(Reading {
                    value: num(lr, places),
                    caption: "LR χ² against Poisson".into(),
                    text: format!(
                        "Twice the gap between this model's log likelihood and a Poisson model's of the same formula, on 1 degree of freedom. Its p-value is halved, as the Poisson model sits on the edge of the negative binomial (theta at infinity): {}.",
                        p_label(p)
                    ),
                });
            }
            let mut notes = vec![Note {
                tone: Tone::Plain,
                lead: "Not the dispersion:".into(),
                text: "the negative binomial model already allows the variance to grow with the mean, so its Pearson χ² / df, about 1 when the model fits, is among the checks, not a tile.".into(),
            }];
            if let (Some(lr), Some(p)) = (th.lr, th.lr_p) {
                notes.push(Note {
                    tone: Tone::Good,
                    lead: "Report:".into(),
                    text: format!(
                        "θ = {}{}; LR χ²(1) = {} against Poisson, {}.",
                        num(th.value, places),
                        th.se.map_or_else(String::new, |se| format!(" (SE {})", num(se, places))),
                        num(lr, places),
                        apa_p(p)
                    ),
                });
            }
            (
                "Theta",
                "how far the counts spread beyond Poisson",
                format!("Theta is {}: the larger it is, the closer the counts are to a Poisson model's.", num(th.value, places)),
                readings,
                notes,
                "Theta",
                EXAMPLE,
                vec![crate::poisson::HILBE_NB, VENABLES_RIPLEY, CAMERON],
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
            if let Some(c) = f.counts {
                readings.push(Reading {
                    value: whole(c.zeros),
                    caption: "Zeros".into(),
                    text: format!(
                        "{} of the {} rows have a count of 0; the counts average {} and the largest is {}.",
                        whole(c.zeros),
                        whole(c.rows),
                        num(c.mean, places),
                        whole(c.max)
                    ),
                });
            }
            (
                "Rows used",
                "the rows the model was fitted to",
                f.n.map_or_else(
                    || "The rows the model used.".to_string(),
                    |n| format!("{} rows used.", whole(n)),
                ),
                readings,
                vec![Note {
                    tone: Tone::Plain,
                    lead: "Worth looking at:".into(),
                    text: "the counts themselves. How many are 0, and how far apart the small and the large ones are, show whether the model's shape suits them; the Theta or Dispersion tile gives the spread as one number.".into(),
                }],
                "Rows used",
                EXAMPLE,
                vec![HILBE, CAMERON],
            )
        }
        Measure::R2
        | Measure::AdjR2
        | Measure::Sigma
        | Measure::F
        | Measure::PseudoR2
        | Measure::ZeroShare => return None,
    };
    Some(Card {
        title: title.to_string(),
        context: format!("{about} · {}", in_model(f)),
        badge: None,
        lead,
        readings,
        table: None,
        notes,
        read_more: manual(f, section),
        elsewhere,
        sources,
        actions: Vec::new(),
        picture: None,
        raw: String::new(),
        rocky: match m {
            Measure::Deviance => crate::rocky::misfit(),
            Measure::Aic => crate::rocky::simplest(),
            Measure::Lr => crate::rocky::whole_plan(f.lr_p.is_some_and(|p| p < 0.05)),
            Measure::Theta => crate::rocky::extra_spread(
                f.theta.is_some_and(|t| t.lr_p.is_some_and(|p| p < 0.05)),
            ),
            Measure::Dispersion => match f.pearson_per_df() {
                Some(r) => crate::rocky::count_spread(r > 1.5, r < 1.0 / 1.5),
                None => String::new(),
            },
            _ => crate::rocky::sessions(&rows(f)),
        },
    })
}

/// The scene for a term: the rate ratio at work, or no link when it is null.
fn term_scene(t: &TermFacts, null: bool, down: bool, places: usize) -> String {
    match t.rate_ratio() {
        Some((r, _, _)) if !null => format!(
            "{} {}",
            crate::rocky::count_slope(&ratio(r, places), down),
            crate::rocky::luck(t.p)
        ),
        _ => crate::rocky::no_link(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::{parse_lm, ModelKind};

    /// `glm(carb ~ wt + hp, poisson, cars)` as R 4.4.3 sends it, with a label
    /// on wt.
    const CARS: &str = "kind\tpoisson\n\
        formula\tcarb ~ wt + hp\n\
        response\tcarb\t\n\
        data\tcars\n\
        n\t32\n\
        df\t2\t29\n\
        dev\t12.2780388367179\t27.0433574501321\t31\n\
        aic\t107.643688494126\n\
        lr\t14.7653186134143\t0.000621944743052761\n\
        tcrit\t1.95996398454005\n\
        iter\t4\n\
        rows\t32\n\
        pearson\t13.3258599892822\n\
        counts\t0\t32\t2.8125\t8\t2.97848876486436\n\
        term\t(Intercept)\t0.13878829120667\t0.398665909128093\t0.348131826747386\t0.727741183257023\t-0.642582532548309\t0.920159114961649\tNA\tNA\tNA\t\n\
        term\twt\t0.00448193576039678\t0.130971865563885\t0.0342205995241826\t0.97270124011507\t-0.252218203732839\t0.261182075253633\tNA\t0.978457442989697\t3.21725\tWeight (1,000 lb)\n\
        term\thp\t0.00548724024869095\t0.00164414587828072\t3.33744123388183\t0.000845536001988402\t0.00226477354193075\t0.00870970695545114\tNA\t68.5628684893206\t146.6875\t\n";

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
        out.join("\n")
    }

    fn card_of(f: &LmFacts, topic: Topic) -> Card {
        card(f, &topic, 2).unwrap_or_else(|| panic!("no card for {topic:?}"))
    }

    #[test]
    fn the_numbers_read_back_as_a_poisson_model() {
        let f = cars();
        assert_eq!(f.kind, ModelKind::Poisson);
        assert!(f.is_poisson() && !f.is_logistic());
        assert_eq!(f.terms.len(), 3);
        assert_eq!(f.counts.map(|c| c.zeros), Some(0.0));
        assert_eq!(
            Measure::of(&f).iter().map(|m| m.name()).collect::<Vec<_>>(),
            ["Deviance", "AIC", "LR test", "Dispersion", "Rows used"]
        );
        // Pearson's chi-square over the residual df: 13.33 / 29
        assert_eq!(Measure::Dispersion.shown(&f, 2).as_deref(), Some("0.46"));
        // no Pearson number: the deviance over its df stands in
        let mut g = cars();
        g.pearson = None;
        assert_eq!(Measure::Dispersion.shown(&g, 2).as_deref(), Some("0.42"));
        assert_eq!(Measure::Rows.shown(&f, 2).as_deref(), Some("32"));
        assert_eq!(Measure::Aic.shown(&f, 2).as_deref(), Some("107.64"));
        // a linear model keeps its own tiles
        assert_eq!(Measure::of(&LmFacts::default()), &Measure::ALL);
    }

    #[test]
    fn a_terms_card_reads_its_rate_ratio_in_general_words_with_the_numbers() {
        let f = cars();
        let c = card_of(&f, Topic::Term("hp".into()));
        let t = text(&c);
        assert_eq!(c.title, "hp");
        assert_eq!(c.context, "in carb ~ wt + hp");
        assert!(
            t.contains("More hp, a higher expected count of carb."),
            "{t}"
        );
        // exp(0.005487) = 1.0055: one more decimal so it is not 1.01
        assert!(t.contains("1.006 | Rate ratio | Each extra 1 unit of hp multiplies the expected count of carb by 1.006 (0.6% higher). Range: 1.002 to 1.009."), "{t}");
        assert!(
            t.contains("p-value: 0.00085 | Significant | Chance alone would give a result this strong about 1 time in 1,183."),
            "{t}"
        );
        assert!(
            t.contains("Weight held the same. A link, not proof of cause.")
                || t.contains("Wt held the same. A link, not proof of cause."),
            "{t}"
        );
        assert!(
            t.contains("Multiplies, not adds: a rate ratio acts on the expected count of carb itself. Each extra 1 unit of hp multiplies it by 1.006; two such steps multiply it by 1.011, each applying to the result of the one before."),
            "{t}"
        );
        assert!(t.contains("Per unit: the coefficient is per one unit of hp. Multiplying by a larger amount (per 10, 100 or 1,000) can make it more intuitive."), "{t}");
        assert!(
            t.contains("Spread: the SE and the interval take the Poisson model's spread as given"),
            "{t}"
        );
        assert!(
            t.contains("Report: RR = 1.006, 95% CI [1.002, 1.009], z = 3.34, p < .001"),
            "{t}"
        );
        assert!(
            t.contains("raw: Log rate 0.0055 · SE 0.0016 · z 3.34"),
            "{t}"
        );
        assert_eq!(c.read_more.slug, MANUAL_PAGE);
        assert_eq!(c.elsewhere.url, UCLA_POISSON_R);
        assert!(c.rocky.contains("Rocky"));
        // counts, not odds or chances
        assert!(!t.to_lowercase().contains("odds"), "{t}");
        assert!(!t.contains("chance of"), "{t}");
    }

    #[test]
    fn a_null_term_is_not_read_as_an_effect() {
        let f = cars();
        let c = card_of(&f, Topic::Term("wt".into()));
        let t = text(&c);
        assert_eq!(c.title, "Weight (1,000 lb)");
        assert_eq!(c.context, "wt · in carb ~ wt + hp");
        assert!(
            t.contains("No clear link between weight and the expected count of carb."),
            "{t}"
        );
        assert!(t.contains("1.004 | Rate ratio | 1 would mean no change. Range: 0.78 to 1.30, which includes 1."), "{t}");
        assert!(t.contains("p-value: 0.97270 | Not significant"), "{t}");
        assert!(!t.contains("Multiplies, not adds"), "{t}");
        assert_eq!(
            c.read_more.label,
            "Reading a Poisson model › Results that are not significant"
        );
    }

    #[test]
    fn a_label_that_says_number_of_reads_as_a_number() {
        let mut f = cars();
        f.response_label = "Number of carburetors".into();
        let t = text(&card_of(&f, Topic::Term("hp".into())));
        assert!(
            t.contains("More hp, a higher expected number of carburetors."),
            "{t}"
        );
        assert!(
            t.contains("multiplies the expected number of carburetors by 1.006"),
            "{t}"
        );
        f.offset = "log(days)".into();
        let t = text(&card_of(&f, Topic::Term("hp".into())));
        assert!(
            t.contains("More hp, a higher expected rate of carburetors."),
            "{t}"
        );
    }

    #[test]
    fn an_offset_makes_it_a_rate() {
        let mut f = cars();
        f.offset = "log(days)".into();
        assert_eq!(exposure(&f).as_deref(), Some("days"));
        let t = text(&card_of(&f, Topic::Term("hp".into())));
        assert!(
            t.contains("More hp, a higher expected rate of carb."),
            "{t}"
        );
        assert!(
            t.contains("multiplies the expected rate of carb by 1.006"),
            "{t}"
        );
        assert!(t.contains("Offset: This model has an offset, log(days), so it describes the count for each unit of days; a rate ratio then compares rates, with the exposure held the same."), "{t}");
        let t = text(&card_of(&f, Topic::Term("(Intercept)".into())));
        assert!(t.contains("Expected rate"), "{t}");
        assert!(t.contains("for one unit of days"), "{t}");
        // an offset that is not log(name) is told as it is
        f.offset = "log(days + 1)".into();
        assert_eq!(exposure(&f), None);
        let t = text(&card_of(&f, Topic::Term("hp".into())));
        assert!(
            t.contains("This model has an offset, log(days + 1), which is added"),
            "{t}"
        );
    }

    #[test]
    fn the_intercept_and_the_stars() {
        let f = cars();
        let c = card_of(&f, Topic::Term("(Intercept)".into()));
        let t = text(&c);
        assert!(t.contains("The starting point of the model."), "{t}");
        // exp(0.1388) = 1.15
        assert!(
            t.contains(
                "1.15 | Expected count | The expected count of carb when weight and hp are all 0."
            ),
            "{t}"
        );
        // exp(0.1388 + 0.004482 * 3.21725 + 0.005487 * 146.6875) = exp(0.9582) = 2.61
        assert!(
            t.contains("it gives the expected count for a typical row: 2.61."),
            "{t}"
        );
        let c = card_of(&f, Topic::Stars("hp".into()));
        assert_eq!(c.title, "***");
        assert_eq!(c.read_more.slug, MANUAL_PAGE);
        assert_eq!(c.elsewhere.url, UCLA_POISSON_OUTPUT);
    }

    #[test]
    fn the_fit_measures_cards() {
        let f = cars();
        let t = text(&card_of(&f, Topic::Measure(Measure::Lr)));
        assert!(
            t.contains(
                "Together, weight and hp fit the counts of carb better than the intercept alone"
            ),
            "{t}"
        );
        assert!(t.contains("χ²(2, N = 32) = 14.77, p < .001."), "{t}");
        assert!(t.contains("p-value: 0.00062"), "{t}");
        let t = text(&card_of(&f, Topic::Measure(Measure::Deviance)));
        assert!(t.contains("27.04 | Null deviance"), "{t}");
        assert!(t.contains("29 | Degrees of freedom"), "{t}");
        assert!(
            t.contains("lowers the deviance by 14.77 on 2 degrees of freedom"),
            "{t}"
        );
        let t = text(&card_of(&f, Topic::Measure(Measure::Aic)));
        assert!(
            t.contains("plus 2 for each number the model estimated (here three)"),
            "{t}"
        );
        let t = text(&card_of(&f, Topic::Measure(Measure::Rows)));
        assert!(t.contains("All 32 rows of the data frame cars."), "{t}");
        assert!(
            t.contains(
                "0 of the 32 rows have a count of 0; the counts average 2.81 and the largest is 8."
            ),
            "{t}"
        );
        // a Poisson model has no linear measures and no check cards
        assert!(card(&f, &Topic::Measure(Measure::R2), 2).is_none());
        assert!(card(&f, &Topic::Measure(Measure::PseudoR2), 2).is_none());
        assert!(card(&f, &Topic::Check(crate::explain::CheckKind::Spread), 2).is_none());
    }

    #[test]
    fn the_dispersion_card_gives_numbers_and_no_verdict() {
        let f = cars();
        let c = card_of(&f, Topic::Measure(Measure::Dispersion));
        let t = text(&c);
        assert_eq!(c.title, "Dispersion");
        assert_eq!(
            c.lead,
            "A number to read: about 1 when the counts vary as much as a Poisson model expects."
        );
        assert!(
            t.contains("0.46 | Pearson χ² / df | Pearson's chi-square, 13.33, divided by the 29 residual degrees of freedom."),
            "{t}"
        );
        assert!(
            t.contains("0.42 | Deviance / df | The residual deviance, 12.28, divided"),
            "{t}"
        );
        assert!(
            t.contains("0 | Zeros | 0 of the 32 rows have a count of 0; the fitted model expects about 3.0. The largest count is 8."),
            "{t}"
        );
        // sqrt(0.4595) = 0.68
        assert!(
            t.contains("multiplies each of this model's SEs by the square root of Pearson χ² / df, here 0.68."),
            "{t}"
        );
        assert!(
            t.contains("Yours to judge: this is a number to read, not a test result."),
            "{t}"
        );
        for word in [
            "overdispersed",
            "violat",
            "fails",
            "problem",
            "bad ",
            "good ",
        ] {
            assert!(!t.to_lowercase().contains(word), "{word}: {t}");
        }
        // without Pearson's number the card says why
        let mut g = cars();
        g.pearson = None;
        let t = text(&card_of(&g, Topic::Measure(Measure::Dispersion)));
        assert!(!t.contains("Pearson χ² / df |"), "{t}");
        assert!(
            t.contains("it is given when RCraft can see the fitted model"),
            "{t}"
        );
    }

    #[test]
    fn the_counts_lines_read_back_and_odd_ones_are_left_out() {
        let odd = CARS.replace(
            "counts\t0\t32\t2.8125\t8\t2.97848876486436",
            "counts\t40\t32\t2.8\t8\t3",
        );
        assert_eq!(parse_lm(&odd).map(|f| f.counts), Some(None));
        let odd = CARS.replace("2.97848876486436", "99");
        assert_eq!(
            parse_lm(&odd)
                .and_then(|f| f.counts)
                .map(|c| c.expected_zeros),
            Some(None)
        );
        let odd = CARS.replace("pearson\t13.3258599892822", "pearson\t-3");
        assert_eq!(parse_lm(&odd).map(|f| f.pearson), Some(None));
    }

    #[test]
    fn nothing_overflows_or_panics_on_odd_numbers() {
        let mut f = cars();
        for t in &mut f.terms {
            t.estimate = 800.0;
            t.high = 900.0;
        }
        f.n = Some(0.0);
        f.df_resid = Some(0.0);
        for t in f.terms.clone() {
            let c = card_of(&f, Topic::Term(t.name.clone()));
            assert!(!c.readings.iter().any(|r| r.caption == "Rate ratio"));
        }
        for m in Measure::POISSON {
            let _ = card(&f, &Topic::Measure(m), 2);
        }
        assert_eq!(Measure::Dispersion.value(&f), None);
        assert!(card(&LmFacts::default(), &Topic::Term("wt".into()), 2).is_none());
    }
}
