//! P8.7o step 3: the Visualizations shelf of a logistic model in Results, the
//! counterpart of [`crate::visuals`] for `glm(..., family = binomial)` with
//! the logit link. Five tiles, each drawn from the model's own numbers (R's,
//! sent with the summary, see [`rcraft_rproto::model`]): the odds ratios per
//! a step the reader picks, the chance along one predictor, the chance at
//! chosen levels of a second predictor (the "margins" picture),
//! a table for a paper and a "what would it predict?" panel. Every interval
//! is a Wald 95% interval worked on the log-odds scale and turned into odds
//! ratios or chances at the end, as `predict(..., type = "link", se.fit =
//! TRUE)` gives it. Each tile gives the R it adds to the Script
//! ([`rcraft_catalog::logit_shelf`]). The words are general explanations
//! filled in with the model's numbers by fixed rules; no AI service.

use rcraft_catalog::logit_shelf::{self, Scale};
use rcraft_catalog::model_shelf::CURVE_POINTS;
use rcraft_rcodegen::is_syntactic;

use crate::explain::{
    capital, codes_note, fixed, link_lead, num, trimmed, unit, unpinned, unpinned_note, Elsewhere,
    LmFacts, ManualLink, Note, Part, TermFacts, Tone,
};
use crate::logit::{likely, yes_word, MANUAL_PAGE, UCLA_ODDS_RATIOS};
use crate::visuals::{
    and_list, fit_of, label_of, no_lead, outcome, Apa, Code, Plain, Setting, Viz, APA_MANUAL,
    GELMAN_HILL, GELMAN_PASARICA, KASTELLEC,
};

/// What a step of a predictor is, for the odds ratios.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Per {
    /// A round step for each predictor (100 lb, 10 horsepower): the largest
    /// power of ten up to its standard deviation whose odds ratio is
    /// between 0.2 and 5, so the change is one a reader can picture.
    #[default]
    Round,
    /// One standard deviation in the rows used.
    Sd,
    /// One unit, as R gives the odds ratio.
    Unit,
    /// A step the reader types for each predictor.
    Step,
}

/// Where the lines of "Chance at chosen levels" sit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Levels {
    /// The mean and one standard deviation either side.
    #[default]
    Sd,
    /// The 25th percentile, the median and the 75th percentile.
    Quartiles,
    /// Values the reader types.
    Typed,
}

/// The card's controls.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choices {
    pub per: Per,
    /// Odds ratios: the step of each slope, in [`LmFacts::slopes`]' order.
    pub steps: Vec<f64>,
    /// The predictor along the axis (Predicted chance, Chance at chosen
    /// levels).
    pub along: String,
    /// Chance at chosen levels: the predictor whose levels the lines show,
    /// where they sit, and the values typed.
    pub by: String,
    pub levels: Levels,
    pub typed: [f64; 3],
    /// What would it predict: each predictor's setting, in [`settings`]'
    /// order.
    pub values: Vec<f64>,
}

/// The controls as a reader first wants them: odds ratios per standard
/// deviation when every slope has one, a round step near it typed in, the
/// predictor with the largest z along the axis, the next one's levels at its
/// mean and one SD either side, every slider at its mean.
pub fn choices(f: &LmFacts) -> Choices {
    let ranked = ranked(f);
    let along = ranked.first().cloned().unwrap_or_default();
    let by = ranked.get(1).cloned().unwrap_or_default();
    Choices {
        per: Per::Round,
        steps: f.slopes().map(|t| nice_step(t.sd.unwrap_or(1.0))).collect(),
        typed: typed_levels(f, &by),
        along,
        by,
        levels: Levels::Sd,
        values: settings(f).iter().map(|s| s.mean).collect(),
    }
}

/// The values typed in first for the lines at levels of `by`: its quartiles
/// to two significant digits.
pub fn typed_levels(f: &LmFacts, by: &str) -> [f64; 3] {
    let q = levels_of(f, by, Levels::Quartiles, [0.0; 3]);
    let at = |i: usize| q.get(i).map_or(0.0, |(v, _)| round_to(*v));
    [at(0), at(1), at(2)]
}

/// The predictors a chance can move, the largest |z| first.
fn ranked(f: &LmFacts) -> Vec<String> {
    let mut list = predictors(f);
    list.sort_by(|a, b| b.t.abs().total_cmp(&a.t.abs()));
    list.into_iter().map(|t| t.name.clone()).collect()
}

/// A round step near `x`: 1, 2 or 5 times a power of ten.
pub fn nice_step(x: f64) -> f64 {
    if !(x.is_finite() && x > 0.0) {
        return 1.0;
    }
    let e = x.log10().floor();
    let base = 10f64.powf(e);
    let m = x / base;
    let k = if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    };
    k * base
}

/// `x` to two significant digits, for a level typed in first.
fn round_to(x: f64) -> f64 {
    if !(x.is_finite() && x != 0.0) {
        return 0.0;
    }
    let e = x.abs().log10().floor() - 1.0;
    let base = 10f64.powf(e);
    (x / base).round() * base
}

/// Whether every slope has a standard deviation (a numeric predictor).
pub fn sd_ok(f: &LmFacts) -> bool {
    f.slopes().next().is_some() && f.slopes().all(|t| t.sd.is_some_and(|s| s > 0.0))
}

/// The plain numeric predictors a chance can move: each has a mean, an SD, a
/// range in the data, and a name R can write in `data.frame()`. Empty unless
/// every slope is one, and R sent the covariance.
pub fn predictors(f: &LmFacts) -> Vec<&TermFacts> {
    let all: Vec<&TermFacts> = f
        .slopes()
        .filter(|t| {
            t.mean.is_some()
                && t.sd.is_some_and(|s| s > 0.0)
                && is_syntactic(&t.name)
                && f.range(&t.name).is_some()
        })
        .collect();
    let ok = !all.is_empty()
        && all.len() == f.slopes().count()
        && f.terms.iter().any(TermFacts::is_intercept)
        && !f.cov.is_empty()
        && f.t_crit.is_some();
    if ok {
        all
    } else {
        Vec::new()
    }
}

/// The sliders' ranges: each predictor's smallest and largest value in the
/// data, its mean in the rows the model used.
pub fn settings(f: &LmFacts) -> Vec<Setting> {
    predictors(f)
        .into_iter()
        .filter_map(|t| {
            let (min, max) = f.range(&t.name)?;
            Some(Setting {
                name: t.name.clone(),
                label: label_of(t),
                min,
                max,
                mean: t.mean?,
            })
        })
        .collect()
}

/// The tiles this model gets: those its numbers can draw, and only when R
/// sent the model's object or call (the code needs one).
pub fn offered(f: &LmFacts) -> Vec<Viz> {
    if fit_of(f).line().is_none() || f.slopes().next().is_none() {
        return Vec::new();
    }
    let movable = predictors(f).len();
    Viz::LOGIT
        .into_iter()
        .filter(|v| match v {
            Viz::OddsRatio | Viz::OddsTable => true,
            Viz::Chance | Viz::ChanceIf => movable > 0,
            Viz::AtLevels => movable > 1,
            _ => false,
        })
        .collect()
}

// ---- words ----

/// What the outcome being yes is: "gearbox is manual".
pub fn event(f: &LmFacts) -> String {
    let yes = if f.yes.is_empty() { "1" } else { &f.yes };
    format!("{} is {yes}", crate::visuals::outcome_in_words(f))
}

/// The y axis of a chance picture: "Chance that gearbox is manual".
pub fn chance_label(f: &LmFacts) -> String {
    format!("Chance that {}", event(f))
}

/// A chance in percent: whole percents, one decimal near 0% and 100%.
pub fn pct(p: f64) -> String {
    if !p.is_finite() {
        "NA".into()
    } else if p < 0.001 {
        "< 0.1%".into()
    } else if p > 0.999 {
        "> 99.9%".into()
    } else if !(0.01..=0.99).contains(&p) {
        format!("{:.1}%", p * 100.0)
    } else {
        format!("{:.0}%", p * 100.0)
    }
}

/// An odds ratio as the table writes it: 1 or more to two decimals, a
/// smaller one to two significant digits (0.13, 0.00031). R's table code
/// uses the same rule ([`logit_shelf`]).
pub fn or_text(x: f64) -> String {
    if !(x.is_finite() && x > 0.0) {
        return "NA".into();
    }
    let places = if x >= 1.0 {
        2
    } else {
        let d = 1.0 - x.log10().floor();
        if d.is_finite() {
            (d as usize).min(12)
        } else {
            12
        }
    };
    format!("{x:.places$}")
}

/// An odds ratio as a picture and its reading show it: two decimals from 1
/// to 10, so one near 1 still shows its size (1.04, not 1.0), a whole
/// number from 10 up (12), two significant digits below 1 (0.13, 0.00037).
pub fn or_short(x: f64) -> String {
    if !(x.is_finite() && x > 0.0) {
        "NA".into()
    } else if x >= 10.0 {
        format!("{x:.0}")
    } else if x >= 1.0 {
        format!("{x:.2}")
    } else {
        or_text(x)
    }
}

/// A number on the odds-ratio axis: plain, without zeros at the end.
pub fn or_tick(x: f64) -> String {
    let text = or_text(x);
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// A p value as APA writes it: three decimals without the leading zero,
/// "< .001" below that.
pub(crate) fn p_text(p: f64) -> String {
    if !p.is_finite() {
        "NA".into()
    } else if p < 0.001 {
        "< .001".into()
    } else {
        no_lead(format!("{:.3}", p.min(1.0)))
    }
}

// ---- the odds ratios ----

/// One row of the odds-ratio plot.
#[derive(Clone, Debug, PartialEq)]
pub struct OddsRow {
    pub name: String,
    pub label: String,
    /// The step the odds ratio is for, in words: "per typical change (0.98)".
    pub per: String,
    /// The step in the predictor's own units (1 SD is its SD).
    pub step: f64,
    /// The model's coefficient (log odds per unit).
    pub estimate: f64,
    pub or: f64,
    pub low: f64,
    pub high: f64,
    /// The interval reaches 1: drawn faded.
    pub null: bool,
    /// What the term stands for (N1): a group or an interaction is always
    /// for a step of 1.
    pub part: Part,
}

/// The step of each slope, in [`LmFacts::slopes`]' order, and its words, as
/// the Per buttons choose it: a round step, 1 SD, 1 unit or the step typed.
/// The figure, its R, the reading and Rocky all use these.
pub(crate) fn steps(f: &LmFacts, c: &Choices, places: usize) -> Vec<(f64, String)> {
    let per = if c.per == Per::Sd && !sd_ok(f) {
        Per::Unit
    } else {
        c.per
    };
    f.slopes()
        .enumerate()
        .map(|(i, t)| match per {
            // a group against the base, or an interaction: a step of 1 (N1)
            _ if t.part != Part::Number => (1.0, String::new()),
            Per::Round => {
                let base = if sd_ok(f) { t.sd.unwrap_or(1.0) } else { 1.0 };
                round_step(t, base)
            }
            Per::Sd => {
                let sd = t.sd.unwrap_or(1.0);
                (sd, format!("per typical change ({})", num(sd, places)))
            }
            Per::Unit => match unit(&label_of(t)) {
                Some(_) => (1.0, format!("per {}", in_units(&label_of(t), 1.0, places))),
                None => (1.0, "per 1 unit".to_string()),
            },
            Per::Step => {
                let k = c
                    .steps
                    .get(i)
                    .copied()
                    .filter(|k| k.is_finite() && *k > 0.0)
                    .unwrap_or(1.0);
                (k, format!("per {}", in_units(&label_of(t), k, places)))
            }
        })
        .collect()
}

/// A round step a reader can picture: the largest power of ten up to `base`
/// (one standard deviation) whose odds ratio is between 0.2 and 5 (0.1 for
/// weight in 1,000 lb, said "per 100 lb"; 10 for horsepower).
fn round_step(t: &TermFacts, base: f64) -> (f64, String) {
    let fits = |or: f64| (0.2..=5.0).contains(&or);
    let b = t.estimate;
    let top = if base.is_finite() && base > 0.0 {
        base.log10().floor() as i32
    } else {
        0
    };
    let said = |e: i32| {
        (
            10f64.powi(e),
            format!("per {}", step_words(&label_of(t), e)),
        )
    };
    if b.is_finite() {
        for e in (top - 14..=top).rev() {
            if fits((b * 10f64.powi(e)).exp()) {
                return said(e);
            }
        }
    }
    said(top)
}

/// Each slope's odds ratio for its step, with its 95% interval, the largest
/// effect first (the furthest from 1 on the log scale).
pub fn odds_rows(f: &LmFacts, c: &Choices, places: usize) -> Vec<OddsRow> {
    let Some(z) = f.t_crit else {
        return Vec::new();
    };
    let mut rows: Vec<OddsRow> = f
        .slopes()
        .zip(steps(f, c, places))
        .filter_map(|(t, (k, per))| {
            // a term that runs off toward infinity has no ratio to draw (N2)
            if unpinned(t) {
                return None;
            }
            let (b, lo, hi) = (
                t.estimate * k,
                (t.estimate - z * t.se) * k,
                (t.estimate + z * t.se) * k,
            );
            let (or, low, high) = (b.exp(), lo.exp(), hi.exp());
            (or.is_finite() && low.is_finite() && high.is_finite() && low > 0.0).then(|| OddsRow {
                name: t.name.clone(),
                label: label_of(t),
                per,
                step: k,
                estimate: t.estimate,
                or,
                low,
                high,
                null: low <= 1.0 && high >= 1.0,
                part: t.part.clone(),
            })
        })
        .collect();
    rows.sort_by(|a, b| b.or.ln().abs().total_cmp(&a.or.ln().abs()));
    rows
}

/// The odds-ratio axis: a log scale as far either side of 1 as the rows
/// need, give or take a tenth (2, 4, 10, then powers of ten up to a trillion), and its ticks in
/// words: "¼ the odds", "half", "same", "double", "4 times".
pub fn odds_axis(rows: &[OddsRow]) -> (f64, Vec<(f64, String)>) {
    let reach = rows
        .iter()
        .flat_map(|r| [r.low, r.high, r.or])
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v.ln().abs())
        .fold(0.0_f64, f64::max);
    let ends = [2.0, 4.0, 10.0]
        .into_iter()
        .chain((2..=12).map(|e| 10f64.powi(e)));
    let end = ends
        .clone()
        // an interval may run a tenth past the end (0.244 still fits ¼)
        .find(|e| e.ln() >= reach - 1.1f64.ln())
        .unwrap_or(1e12);
    let mut ticks: Vec<(f64, String)> = if end <= 10.0 {
        [
            (0.1, "a tenth"),
            (0.25, "¼"),
            (0.5, "half"),
            (1.0, "same"),
            (2.0, "double"),
            (4.0, "4 times"),
            (10.0, "10 times"),
        ]
        .into_iter()
        .filter(|(v, _)| *v >= 1.0 / end - 1e-9 && *v <= end + 1e-9)
        .map(|(v, w)| (v, w.to_string()))
        .collect()
    } else {
        let top = end.log10().round() as i32;
        (-top..=top)
            .map(|e| {
                let v = 10f64.powi(e);
                let w = match e {
                    0 => "same".to_string(),
                    -1 => "a tenth".to_string(),
                    e if e < 0 => format!("1/{}", commas(&format!("{:.0}", 10f64.powi(-e)))),
                    _ => format!("{} times", commas(&format!("{v:.0}"))),
                };
                (v, w)
            })
            .collect()
    };
    // the left end says what the words are about
    if let Some((_, w)) = ticks.first_mut() {
        if w == "¼" || w == "half" {
            w.push_str(" the odds");
        }
    }
    (end, ticks)
}

/// A ratio said roughly: 2723 is "2,700", 12.04 is "12", 2.53 is "2.5".
pub(crate) fn about(x: f64) -> String {
    if x >= 100.0 && x.is_finite() {
        let unit = 10f64.powi(x.log10().floor() as i32 - 1);
        commas(&format!("{:.0}", (x / unit).round() * unit))
    } else if x >= 10.0 {
        format!("{x:.0}")
    } else {
        trimmed(format!("{x:.1}"))
    }
}

/// The words for a ratio above and below 1: "higher" and "lower" for odds,
/// "more" and "fewer" for a count.
fn direction(noun: &str) -> (&'static str, &'static str) {
    if noun == "count" {
        ("more", "fewer")
    } else {
        ("higher", "lower")
    }
}

/// An odds ratio's 95% interval in words: "likely 19% to 76% lower",
/// "likely 2% to 103% higher", "likely 1.3 to 4.8 times the odds", "likely
/// 1/7,600 to 1/9 the odds", or "likely 20% lower to 30% higher" when it
/// reaches 1.
pub fn odds_range(or: f64, low: f64, high: f64) -> String {
    ratio_range(or, low, high, "odds")
}

/// [`odds_range`] for any ratio: `noun` is what it multiplies ("odds",
/// "count").
pub fn ratio_range(or: f64, low: f64, high: f64, noun: &str) -> String {
    let pct = |x: f64| {
        let v = (x - 1.0).abs() * 100.0;
        if v < 1.0 {
            trimmed(format!("{v:.1}"))
        } else {
            format!("{v:.0}")
        }
    };
    let (up, down) = direction(noun);
    if high < 0.2 {
        format!(
            "likely 1/{} to 1/{} the {noun}",
            about(1.0 / low),
            about(1.0 / high)
        )
    } else if high < 1.0 {
        format!("likely {}% to {}% {down}", pct(high), pct(low))
    } else if low > 1.0 && or >= 2.0 {
        format!("likely {} to {} times the {noun}", about(low), about(high))
    } else if low > 1.0 {
        format!("likely {}% to {}% {up}", pct(low), pct(high))
    } else {
        format!("likely {}% {down} to {}% {up}", pct(low), pct(high))
    }
}

/// A row's predictor without its unit, for the figure: "Weight".
pub fn row_name(r: &OddsRow) -> String {
    upper_first(&plain_name(&r.label))
}

/// Where each odds ratio comes from, a row per predictor: its name, the
/// model's coefficient, the step it is multiplied by, e raised to the
/// product, the odds ratio, and the odds ratio in words.
pub fn odds_math(f: &LmFacts, c: &Choices, places: usize) -> Vec<[String; 6]> {
    ratio_math(f, c, places, "odds")
}

/// [`odds_math`] for any ratio: `noun` is what it multiplies ("odds", "count").
pub fn ratio_math(f: &LmFacts, c: &Choices, places: usize, noun: &str) -> Vec<[String; 6]> {
    odds_rows(f, c, places)
        .iter()
        .map(|r| {
            let k = trimmed(num(r.step, places.max(2)));
            let words = r.per.strip_prefix("per ").unwrap_or(&r.per);
            let step = if words.is_empty() {
                "× 1".to_string()
            } else if words.starts_with("typical change") {
                format!("× {k} (typical change)")
            } else if words == k {
                format!("× {k}")
            } else if words == "1 unit" {
                match unit(&r.label) {
                    Some(u) => format!("× 1 ({u})"),
                    None => "× 1".to_string(),
                }
            } else {
                format!("× {k} ({words})")
            };
            [
                row_name(r),
                num(r.estimate, places),
                step,
                format!("e^({})", fixed(r.estimate * r.step, 2)),
                or_short(r.or),
                ratio_change(r.or, noun),
            ]
        })
        .collect()
}

/// Reading the odds-ratio plot, in plain words.
pub fn odds_reading(f: &LmFacts, c: &Choices, places: usize) -> Plain {
    let rows = odds_rows(f, c, places);
    let lost = unpinned_note(f);
    if rows.is_empty() {
        return if lost.is_empty() {
            Plain::default()
        } else {
            Plain {
                lead: "The data can't pin down any of the odds ratios.".into(),
                text: lost.trim().to_string(),
                rocky: crate::rocky::separation(true),
                ..Plain::default()
            }
        };
    }
    let yes = yes_word(f);
    let per_sd = matches!(c.per, Per::Round | Per::Sd) && sd_ok(f);
    // the predictor that matters most, per 1 SD (the dots may be drawn at
    // round steps of different sizes)
    let top = per_sd
        .then(|| {
            f.slopes()
                .filter(|t| !unpinned(t))
                .max_by(|a, b| sd_effect(a).total_cmp(&sd_effect(b)))
                .map(|t| t.name.clone())
        })
        .flatten();
    // the clear rows, the one that matters most first
    let mut clear: Vec<&OddsRow> = rows.iter().filter(|r| !r.null).collect();
    if let Some(i) = clear.iter().position(|r| Some(&r.name) == top.as_ref()) {
        let r = clear.remove(i);
        clear.insert(0, r);
    }
    let first = clear.first().copied();
    let lead = match first {
        None => format!("No clear link with the chance of {yes} for anything in the model."),
        Some(r) if Some(&r.name) == top.as_ref() && rows.len() > 1 => format!(
            "{} matters most: more {}, {}.",
            upper_first(&plain_name(&r.label)),
            plain_name(&r.label),
            likely(f, r.or < 1.0)
        ),
        Some(r) => match f.term(&r.name) {
            Some(t) => link_lead(t, true, &likely(f, r.or < 1.0)),
            None => format!("More {}, {}.", plain_name(&r.label), likely(f, r.or < 1.0)),
        },
    };
    let mut said: Vec<String> = clear
        .iter()
        .take(MAX_SAID)
        .enumerate()
        .map(|(i, r)| {
            let (each, or) = (each_more(r), r.or);
            let of = if i == 0 {
                format!(" of {yes}")
            } else {
                String::new()
            };
            format!("{each} goes with {}{of}.", odds_change(or))
        })
        .collect();
    let nulls: Vec<String> = rows
        .iter()
        .filter(|r| r.null)
        .map(|r| plain_name(&r.label))
        .collect();
    if !nulls.is_empty() && first.is_some() {
        said.push(format!(
            "The line for {} crosses \"same\": no clear link.",
            and_list(&nulls)
        ));
    } else if clear.len() > MAX_SAID {
        said.push("The rest are in the figure.".into());
    }
    let mut how = String::from(
        "Right of \"same\" the odds go up; left of it they go down. A faded dot's line crosses \"same\", so the data can't tell up from down.",
    );
    if rows.len() > 1 {
        how.push_str(" Each is with the other things in the model held the same.");
    }
    let round = c.per == Per::Round;
    if per_sd && round && rows.len() > 1 {
        how.push_str(" Each dot is for a round step that's easy to picture; which matters most is judged by a typical change in each.");
    } else if !per_sd && rows.len() > 1 {
        how.push_str(
            " The steps differ in size, so the dots can't be compared; pick Typical change to compare them.",
        );
    }
    let raw = format!(
        "Odds ratios, 95% intervals: {}",
        rows.iter()
            .map(|r| format!(
                "{}{} {} [{}, {}]",
                row_name(r),
                if r.per.is_empty() {
                    String::new()
                } else {
                    format!(" {}", r.per)
                },
                or_short(r.or),
                or_short(r.low),
                or_short(r.high)
            ))
            .collect::<Vec<_>>()
            .join(" · ")
    );
    let rocky = match first {
        None => crate::rocky::no_link(),
        Some(r) => {
            let or = r.or;
            if or > 1.0 {
                crate::rocky::odds_up(&odds_change(or))
            } else {
                crate::rocky::odds_down(&odds_change(or))
            }
        }
    };
    Plain {
        lead,
        text: format!(
            "{}{}{lost}{}",
            said.join(" "),
            codes_note(f),
            crate::explain::aliased_note(f)
        )
        .trim()
        .to_string(),
        how,
        raw,
        rocky,
    }
}

/// The start of a sentence on a row's step: "Each 0.98 more weight (a
/// typical step)", "Each 1,000 lb more weight", "Each 10 more horsepower".
pub(crate) fn each_more(r: &OddsRow) -> String {
    match &r.part {
        Part::Group { this, base } => return format!("{} compared with {base}", capital(this)),
        Part::Other => return capital(&plain_name(&r.label)),
        Part::Number => {}
    }
    let words = plain_name(&r.label);
    let step = r.per.strip_prefix("per ").unwrap_or(&r.per);
    if let Some(sd) = step.strip_prefix("typical change (") {
        format!(
            "Each {} more {words} (a typical step)",
            sd.trim_end_matches(')')
        )
    } else if step == "1 unit" {
        match unit(&r.label) {
            Some(u) => format!("Each {u} more {words}"),
            None => format!("Each 1 more {words}"),
        }
    } else {
        format!("Each {step} more {words}")
    }
}

/// How far one slope moves the outcome per 1 SD, on the log-odds scale.
pub(crate) fn sd_effect(t: &TermFacts) -> f64 {
    (t.estimate * t.sd.unwrap_or(0.0)).abs()
}

/// A power of ten of a predictor's units in words: 10⁻¹ of "1,000 lb" is
/// "100 lb", 10¹ with no unit is "10", 10⁻¹ of "cm" is "0.1 cm".
fn step_words(label: &str, e: i32) -> String {
    let p = 10f64.powi(e);
    match unit(label) {
        Some(u) => {
            // a unit with a number in front ("1,000 lb") scales by it
            let (lead, rest) = u.split_once(' ').unwrap_or((u, ""));
            match lead.replace(',', "").parse::<f64>() {
                Ok(n) if n > 0.0 && !rest.is_empty() => {
                    format!("{} {rest}", round_number(p * n))
                }
                _ => format!("{} {u}", round_number(p)),
            }
        }
        None => round_number(p),
    }
}

/// A step in a predictor's units: 0.5 of "1,000 lb" is "500 lb", 10 of
/// "hp" is "10 hp", 10 with no unit is "10".
fn in_units(label: &str, k: f64, places: usize) -> String {
    let said = |x: f64| {
        if x >= 1000.0 && (x - x.round()).abs() < 1e-9 {
            commas(&format!("{x:.0}"))
        } else {
            trimmed(num(x, places))
        }
    };
    match unit(label) {
        Some(u) => {
            let (lead, rest) = u.split_once(' ').unwrap_or((u, ""));
            match lead.replace(',', "").parse::<f64>() {
                Ok(n) if n > 0.0 && !rest.is_empty() => format!("{} {rest}", said(k * n)),
                _ => format!("{} {u}", said(k)),
            }
        }
        None => said(k),
    }
}

/// A round number in words: 100, 1,000, 0.1, 0.01.
fn round_number(x: f64) -> String {
    if x >= 1.0 {
        commas(&format!("{x:.0}"))
    } else {
        let d = (-x.log10().floor()).clamp(0.0, 12.0) as usize;
        trimmed(format!("{x:.d$}"))
    }
}

/// A run of digits with a comma every three from the right: 2,700.
fn commas(digits: &str) -> String {
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// An odds ratio as a change a reader can picture: "55% lower odds", "44%
/// higher odds", "2.5 times the odds".
pub fn odds_change(or: f64) -> String {
    ratio_change(or, "odds")
}

/// [`odds_change`] for any ratio: `noun` is what it multiplies ("odds",
/// "count").
pub fn ratio_change(or: f64, noun: &str) -> String {
    let times = about;
    if !(or.is_finite() && or > 0.0) {
        return format!("{noun} the data can't pin down");
    }
    let percent = |x: f64| {
        if x < 1.0 {
            trimmed(format!("{x:.1}"))
        } else {
            format!("{x:.0}")
        }
    };
    let (up, down) = direction(noun);
    let tail = if noun == "count" {
        String::new()
    } else {
        format!(" {noun}")
    };
    if or >= 2.0 {
        format!("{} times the {noun}", times(or))
    } else if or < 0.2 {
        format!("1/{} the {noun}", times(1.0 / or))
    } else if or >= 1.0 {
        format!("{}% {up}{tail}", percent((or - 1.0) * 100.0))
    } else {
        format!("{}% {down}{tail}", percent((1.0 - or) * 100.0))
    }
}

/// How many predictors a reading names before it points to the figure.
pub(crate) const MAX_SAID: usize = 2;

/// "Weight (1,000 lb)" → "weight (1,000 lb)", for the middle of a sentence;
/// a name that starts with two capitals (an abbreviation) is kept.
pub(crate) fn lower_first(label: &str) -> String {
    let mut chars = label.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_uppercase() && !b.is_uppercase() => {
            a.to_lowercase().chain(label.chars().skip(1)).collect()
        }
        _ => label.to_string(),
    }
}

// ---- chances ----

/// The chance the model gives at one setting of the predictors, with its
/// 95% interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chance {
    pub p: f64,
    pub low: f64,
    pub high: f64,
}

fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// The chance at `values`, one for each predictor in [`settings`]' order:
/// the log odds and their standard error from the coefficients and their
/// covariance, then turned into a chance.
pub fn predict(f: &LmFacts, values: &[f64]) -> Option<Chance> {
    let set = settings(f);
    if set.len() != values.len() || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let x = |name: &str| -> Option<f64> {
        if name == "(Intercept)" {
            Some(1.0)
        } else {
            let i = set.iter().position(|s| s.name == name)?;
            values.get(i).copied()
        }
    };
    let mut eta = 0.0;
    let mut var = 0.0;
    for a in &f.terms {
        let xa = x(&a.name)?;
        eta += a.estimate * xa;
        for b in &f.terms {
            var += xa * x(&b.name)? * f.covariance(&a.name, &b.name)?;
        }
    }
    let z = f.t_crit?;
    if !(eta.is_finite() && var.is_finite()) || var < -1e-9 {
        return None;
    }
    let se = var.max(0.0).sqrt();
    Some(Chance {
        p: logistic(eta),
        low: logistic(eta - z * se),
        high: logistic(eta + z * se),
    })
}

/// The chance along `along`, the predictor `fixed` names at its value and
/// the others at their means: x, the chance and the edges of its 95%
/// interval.
pub fn line_along(f: &LmFacts, along: &str, fixed: Option<(&str, f64)>) -> Option<Vec<[f64; 4]>> {
    let set = settings(f);
    let i = set.iter().position(|s| s.name == along)?;
    let at = set.get(i)?;
    let mut out = Vec::with_capacity(CURVE_POINTS);
    for k in 0..CURVE_POINTS {
        let x = at.min + (at.max - at.min) * k as f64 / (CURVE_POINTS - 1) as f64;
        let values: Vec<f64> = set
            .iter()
            .enumerate()
            .map(|(j, s)| match fixed {
                _ if j == i => x,
                Some((name, v)) if name == s.name => v,
                _ => s.mean,
            })
            .collect();
        let c = predict(f, &values)?;
        out.push([x, c.p, c.low, c.high]);
    }
    Some(out)
}

/// One line of a chance picture: its words in the key and its points (x,
/// chance, lower and upper edge of the 95% band).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChanceLine {
    pub label: String,
    pub points: Vec<[f64; 4]>,
}

/// A picture with chances up the side, 0% to 100%: lines with their bands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChanceChart {
    pub lines: Vec<ChanceLine>,
    pub x_label: String,
    pub y_label: String,
    /// The key's title (the predictor whose levels the lines show).
    pub key: String,
}

pub(crate) fn setting<'a>(set: &'a [Setting], name: &str) -> Option<&'a Setting> {
    set.iter().find(|s| s.name == name)
}

/// The chance along `along`, the others at their means.
pub fn chance_chart(f: &LmFacts, along: &str) -> Option<ChanceChart> {
    let set = settings(f);
    let at = setting(&set, along)?;
    Some(ChanceChart {
        lines: vec![ChanceLine {
            label: String::new(),
            points: line_along(f, along, None)?,
        }],
        x_label: at.label.clone(),
        y_label: chance_label(f),
        ..ChanceChart::default()
    })
}

/// A chance for a sentence: "over 99.9%", "under 0.1%", "51%".
pub fn pct_said(p: f64) -> String {
    let text = pct(p);
    if let Some(rest) = text.strip_prefix("> ") {
        format!("over {rest}")
    } else if let Some(rest) = text.strip_prefix("< ") {
        format!("under {rest}")
    } else {
        text
    }
}

/// "More weight, less likely manual.", or no clear link, from a slope's
/// sign and its 95% interval.
fn chance_lead(f: &LmFacts, t: &TermFacts, x: &str) -> String {
    if t.is_null() {
        format!(
            "No clear link between {x} and the chance of {}.",
            yes_word(f)
        )
    } else {
        format!("More {x}, {}.", likely(f, t.estimate < 0.0))
    }
}

/// Reading the chance along a predictor.
pub fn chance_reading(f: &LmFacts, along: &str, places: usize) -> Plain {
    let set = settings(f);
    let (Some(rows), Some(at), Some(t)) = (
        line_along(f, along, None),
        setting(&set, along),
        f.slopes().find(|t| t.name == along),
    ) else {
        return Plain::default();
    };
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Plain::default();
    };
    let x = plain_name(&at.label);
    let (from, to) = (pct_said(first[1]), pct_said(last[1]));
    let moves = if (last[1] - first[1]).abs() < 0.005 {
        format!("stays near {from}")
    } else {
        format!(
            "{} from {from} to {to}",
            if last[1] > first[1] { "rises" } else { "falls" }
        )
    };
    let text = format!(
        "As {x} goes from {} to {}, the chance of {} {moves}{}. The band shows how sure the line is.",
        num(at.min, places),
        num(at.max, places),
        yes_word(f),
        held_at_means(f, &set, &[along]),
    );
    let raw = format!(
        "95% band: {} to {} at {}; {} to {} at {}",
        pct(first[2]),
        pct(first[3]),
        num(at.min, places),
        pct(last[2]),
        pct(last[3]),
        num(at.max, places)
    );
    let rocky = if t.is_null() {
        crate::rocky::no_link()
    } else {
        crate::rocky::chance_slide(&from, &to, last[1] < first[1])
    };
    Plain {
        lead: chance_lead(f, t, &x),
        text,
        how: "The line bends into an S because a chance can't go below 0% or above 100%: it moves fastest near 50% and flattens out at the ends.".into(),
        raw,
        rocky,
    }
}

/// The decimals a value of predictor `name` is shown with: as many as its
/// spread needs.
pub(crate) fn spread_places(f: &LmFacts, name: &str) -> usize {
    match f.slopes().find(|t| t.name == name).and_then(|t| t.sd) {
        Some(s) if s >= 10.0 => 0,
        Some(s) if s >= 1.0 => 1,
        _ => 2,
    }
}

/// ", with horsepower held at its average (147)", or the same for several, or
/// nothing when every predictor is in `moving`.
pub(crate) fn held_at_means(f: &LmFacts, set: &[Setting], moving: &[&str]) -> String {
    let held: Vec<&Setting> = set
        .iter()
        .filter(|s| !moving.contains(&s.name.as_str()))
        .collect();
    match held.as_slice() {
        [] => String::new(),
        [s] => format!(
            ", with {} held at its average ({})",
            plain_name(&s.label),
            num(s.mean, spread_places(f, &s.name))
        ),
        _ => ", with the others held at their averages".to_string(),
    }
}

/// The levels of `by` the lines sit at, with their words in the key.
pub fn levels_of(f: &LmFacts, by: &str, levels: Levels, typed: [f64; 3]) -> Vec<(f64, String)> {
    let Some(t) = f.slopes().find(|t| t.name == by) else {
        return Vec::new();
    };
    // the same decimals for every line, as many as the predictor's spread needs
    let places = spread_places(f, &t.name);
    let at = |v: f64| num(v, places);
    match levels {
        Levels::Sd => match (t.mean, t.sd) {
            (Some(m), Some(s)) => vec![
                (m - s, format!("low ({})", at(m - s))),
                (m, format!("average ({})", at(m))),
                (m + s, format!("high ({})", at(m + s))),
            ],
            _ => Vec::new(),
        },
        Levels::Quartiles => match f.quartiles(by) {
            Some([a, b, c]) => vec![
                (a, format!("25th percentile ({})", at(a))),
                (b, format!("median ({})", at(b))),
                (c, format!("75th percentile ({})", at(c))),
            ],
            None => Vec::new(),
        },
        Levels::Typed => typed
            .iter()
            .filter(|v| v.is_finite())
            .map(|v| (*v, trimmed(num(*v, 4))))
            .collect(),
    }
}

/// The chance along `c.along`, a line at each level of `c.by`.
pub fn levels_chart(f: &LmFacts, c: &Choices) -> Option<ChanceChart> {
    let set = settings(f);
    let along = setting(&set, &c.along)?;
    let by = setting(&set, &c.by)?;
    if along.name == by.name {
        return None;
    }
    let lines: Vec<ChanceLine> = levels_of(f, &c.by, c.levels, c.typed)
        .into_iter()
        .filter_map(|(v, label)| {
            Some(ChanceLine {
                label,
                points: line_along(f, &c.along, Some((&c.by, v)))?,
            })
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(ChanceChart {
        lines,
        x_label: along.label.clone(),
        y_label: chance_label(f),
        key: by.label.clone(),
    })
}

/// Reading the chance at chosen levels.
pub fn levels_reading(f: &LmFacts, c: &Choices) -> Plain {
    let set = settings(f);
    let (Some(along), Some(by), Some(t)) = (
        setting(&set, &c.along),
        setting(&set, &c.by),
        f.slopes().find(|t| t.name == c.by),
    ) else {
        return Plain::default();
    };
    let levels = levels_of(f, &c.by, c.levels, c.typed);
    let (along_words, by_words) = (plain_name(&along.label), plain_name(&by.label));
    let yes = yes_word(f);
    let lead = if t.is_null() {
        format!(
            "At the same {along_words}, no clear link between {by_words} and the chance of {yes}."
        )
    } else {
        format!(
            "At the same {along_words}, more {by_words}, {}.",
            likely(f, t.estimate < 0.0)
        )
    };
    // the chance at the axis predictor's average, one for each level
    let by_places = spread_places(f, &by.name);
    let at_mean: Vec<(String, String)> = levels
        .iter()
        .filter_map(|(v, _)| {
            let values: Vec<f64> = set
                .iter()
                .map(|s| if s.name == by.name { *v } else { s.mean })
                .collect();
            Some((pct_said(predict(f, &values)?.p), num(*v, by_places)))
        })
        .collect();
    let said: Vec<String> = at_mean
        .iter()
        .enumerate()
        .map(|(i, (p, v))| {
            if i == 0 {
                format!("{p} at {by_words} {v}")
            } else {
                format!("{p} at {v}")
            }
        })
        .collect();
    let mut text = format!(
        "At average {along_words} ({}), the chance of {yes} is {}{}.",
        num(along.mean, spread_places(f, &along.name)),
        and_list(&said),
        held_at_means(f, &set, &[&along.name, &by.name]),
    );
    let outside: Vec<String> = levels
        .iter()
        .filter(|(v, _)| *v < by.min - 1e-9 || *v > by.max + 1e-9)
        .map(|(v, _)| num(*v, by_places))
        .collect();
    if !outside.is_empty() {
        text.push_str(&format!(
            " {} is beyond the {by_words} in the data, so that line is a guess.",
            upper_first(&and_list(&outside)),
        ));
    }
    let kind = match c.levels {
        Levels::Sd => "the average and 1 standard deviation either side",
        Levels::Quartiles => "the quartiles",
        Levels::Typed => "the values typed",
    };
    let raw = format!(
        "Lines at {kind}: {} · 95% bands on each line",
        levels
            .iter()
            .map(|(v, _)| num(*v, by_places))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let chances: Vec<String> = at_mean.iter().map(|(p, _)| p.clone()).collect();
    let rocky = if t.is_null() || chances.is_empty() {
        crate::rocky::no_link()
    } else {
        crate::rocky::chance_levels(&chances.join(" to "), t.estimate < 0.0)
    };
    Plain {
        lead,
        text,
        how: format!(
            "Each line is one level of {by_words}; its shaded band shows how sure the line is. The lines sit furthest apart near 50%, where a chance moves most."
        ),
        raw,
        rocky,
    }
}

/// "Weight (1,000 lb)" → "weight": a predictor's name for a sentence,
/// without its unit.
pub(crate) fn plain_name(label: &str) -> String {
    let name = match label.split_once(" (") {
        Some((a, _)) if label.ends_with(')') && !a.is_empty() => a,
        _ => label,
    };
    lower_first(name)
}

pub(crate) fn upper_first(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|a| a.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The table under "Chance at chosen levels": the chance at low, mean and
/// high values of the predictor along the bottom (rows) for each level of
/// the lines (columns).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelsTable {
    /// "Chance that gearbox is manual".
    pub title: String,
    /// Over the row labels: the predictor along the bottom.
    pub rows_name: String,
    /// Over the columns: the predictor of the lines.
    pub columns_name: String,
    pub columns: Vec<String>,
    /// A row's label and one chance for each column.
    pub rows: Vec<(String, Vec<String>)>,
    /// One cell worked out by hand: what it is, then the lines of sums.
    pub example_lead: String,
    pub example: Vec<String>,
}

/// The chances behind [`levels_reading`], as a table.
pub fn levels_table(f: &LmFacts, c: &Choices) -> Option<LevelsTable> {
    let set = settings(f);
    let along = setting(&set, &c.along)?;
    let by = setting(&set, &c.by)?;
    if along.name == by.name {
        return None;
    }
    let columns = levels_of(f, &c.by, c.levels, c.typed);
    let rows: Vec<(String, Vec<String>)> = levels_of(f, &c.along, Levels::Sd, c.typed)
        .into_iter()
        .filter_map(|(a, label)| {
            let cells: Option<Vec<String>> = columns
                .iter()
                .map(|(b, _)| {
                    let values: Vec<f64> = set
                        .iter()
                        .map(|s| {
                            if s.name == along.name {
                                a
                            } else if s.name == by.name {
                                *b
                            } else {
                                s.mean
                            }
                        })
                        .collect();
                    Some(pct(predict(f, &values)?.p))
                })
                .collect();
            Some((label, cells?))
        })
        .collect();
    let (example_lead, example) = columns
        .first()
        .and_then(|(b, label)| worked_example(f, &set, along, by, *b, label))
        .unwrap_or_default();
    (!rows.is_empty() && !columns.is_empty()).then(|| LevelsTable {
        example_lead,
        example,
        title: chance_label(f),
        rows_name: along.label.clone(),
        columns_name: by.label.clone(),
        columns: columns.into_iter().map(|(_, l)| l).collect(),
        rows,
    })
}

/// The table's cell in the mean row and the first column, worked out from
/// the model's coefficients: the log odds as a sum, then the chance.
fn worked_example(
    f: &LmFacts,
    set: &[Setting],
    along: &Setting,
    by: &Setting,
    by_value: f64,
    by_label: &str,
) -> Option<(String, Vec<String>)> {
    let b0 = f.terms.iter().find(|t| t.is_intercept())?.estimate;
    // each slope with its value: the axis at its mean, the lines' predictor
    // at the column's level, any other at its mean
    let terms: Vec<(f64, String, f64, usize)> = f
        .slopes()
        .map(|t| {
            let s = setting(set, &t.name)?;
            let x = if t.name == by.name { by_value } else { s.mean };
            Some((
                t.estimate,
                plain_name(&s.label),
                x,
                spread_places(f, &t.name),
            ))
        })
        .collect::<Option<_>>()?;
    let eta = b0 + terms.iter().map(|(b, _, x, _)| b * x).sum::<f64>();
    let p = 1.0 / (1.0 + (-eta).exp());
    if !eta.is_finite() || !p.is_finite() {
        return None;
    }
    let signed = |x: f64, first: bool| {
        if first {
            if x < 0.0 {
                format!("-{}", sig(-x))
            } else {
                sig(x)
            }
        } else if x < 0.0 {
            format!(" - {}", sig(-x))
        } else {
            format!(" + {}", sig(x))
        }
    };
    let mut names = signed(b0, true);
    let mut values = signed(b0, true);
    let mut products = signed(b0, true);
    for (b, name, x, places) in &terms {
        names.push_str(&format!("{} × {name}", signed(*b, false)));
        values.push_str(&format!("{} × {}", signed(*b, false), num(*x, *places)));
        products.push_str(&signed(b * x, false));
    }
    let lead = format!(
        "Worked out by hand: the {} in the {by_label} column, for {} {} and {} {}{}. Multiply each number in the model's Log odds column by its value, add them up, then turn the total into a chance.",
        pct(p),
        plain_name(&along.label),
        num(along.mean, spread_places(f, &along.name)),
        plain_name(&by.label),
        num(by_value, spread_places(f, &by.name)),
        held_at_means(f, set, &[&along.name, &by.name]),
    );
    let lines = vec![
        format!("log odds = {names}"),
        format!("         = {values}"),
        format!("         = {products} = {:.2}", eta),
        format!(
            "chance   = 1 / (1 + e^({:.2})) = {}",
            -eta + 0.0,
            example_pct(p)
        ),
    ];
    Some((lead, lines))
}

/// The worked example's chance with one more decimal than the table:
/// 1.3%, 66.6%.
fn example_pct(p: f64) -> String {
    let x = p * 100.0;
    if (0.1..=99.9).contains(&x) {
        format!("{x:.1}%")
    } else {
        pct(p)
    }
}

/// A coefficient or product with four significant digits: 18.87, 8.083,
/// 0.03626.
pub(crate) fn sig(x: f64) -> String {
    let a = x.abs();
    let d = if a > 0.0 && a.is_finite() {
        (3 - a.log10().floor() as i32).clamp(0, 6) as usize
    } else {
        2
    };
    format!("{x:.d$}")
}

// ---- what would it predict ----

/// Notes under the sliders: whether the settings are inside the data.
pub fn chance_notes(f: &LmFacts, values: &[f64]) -> Vec<Note> {
    let set = settings(f);
    let outside: Vec<String> = set
        .iter()
        .zip(values)
        .filter(|(s, v)| **v < s.min - 1e-9 || **v > s.max + 1e-9)
        .map(|(s, _)| s.label.clone())
        .collect();
    if outside.is_empty() {
        vec![Note {
            tone: Tone::Good,
            lead: "Inside the data:".into(),
            text: "every setting is within the values measured.".into(),
        }]
    } else {
        vec![Note {
            tone: Tone::Warn,
            lead: "Outside the data:".into(),
            text: format!(
                "{} {} beyond the values measured, so this is a guess from the model's shape.",
                and_list(&outside),
                if outside.len() == 1 { "is" } else { "are" }
            ),
        }]
    }
}

/// Reading the chance at the sliders' settings.
pub fn chance_if_reading(f: &LmFacts, values: &[f64]) -> Option<Plain> {
    let c = predict(f, values)?;
    let yes = yes_word(f);
    Some(Plain {
        lead: format!("A {} chance of {yes} at these settings.", pct_said(c.p)),
        text: format!(
            "In about {} cases like this, the outcome is {yes}; any one case either is or isn't. The chance itself is likely between {} and {}.",
            in_100(c.p),
            pct_said(c.low),
            pct_said(c.high)
        ),
        how: String::new(),
        raw: format!(
            "{}: {} (95% interval {} to {}), worked out on the log-odds scale",
            chance_label(f),
            pct(c.p),
            pct(c.low),
            pct(c.high)
        ),
        rocky: crate::rocky::tonight(&pct_said(c.p), &in_100(c.p)),
    })
}

/// A chance as "51 of every 100", "fewer than 1 of every 100" or "more than
/// 99 of every 100".
fn in_100(p: f64) -> String {
    let n = (p * 100.0).round();
    if n < 1.0 {
        "fewer than 1 of every 100".into()
    } else if n > 99.0 {
        "more than 99 of every 100".into()
    } else {
        format!("{} of every 100", num(n, 0))
    }
}

// ---- the table for a paper ----

/// The table: each slope's odds ratio, its 95% interval, z and p, and the
/// note with N, McFadden's R² and the likelihood-ratio test.
pub fn table(f: &LmFacts) -> Option<Apa> {
    let z = f.t_crit?;
    let rows: Vec<Vec<String>> = f
        .slopes()
        .map(|t| {
            if unpinned(t) {
                return not_estimable(t);
            }
            vec![
                label_of(t),
                or_text(t.estimate.exp()),
                fixed(t.t, 2),
                p_text(t.p),
                // the interval last, as the owner asked (2026-12-10)
                format!(
                    "[{}, {}]",
                    or_text((t.estimate - z * t.se).exp()),
                    or_text((t.estimate + z * t.se).exp())
                ),
            ]
        })
        .collect();
    if rows.is_empty() {
        return None;
    }
    let mut note = format!("Note. N = {}.", num(f.n?, 0));
    if let Some(r2) = f.mcfadden {
        note.push_str(&format!(" McFadden R² = {}.", no_lead(format!("{r2:.2}"))));
    }
    if let (Some(lr), Some(df), Some(p)) = (f.lr, f.df_model, f.lr_p) {
        let p = if p < 0.001 {
            "< .001".to_string()
        } else {
            format!("= {}", p_text(p))
        };
        note.push_str(&format!(" χ²({}) = {lr:.2}, p {p}.", num(df, 0)));
    }
    note.push_str(" OR = odds ratio for one unit more of the predictor; CI = confidence interval.");
    if f.slopes().any(unpinned) {
        note.push_str(NOT_ESTIMABLE);
    }
    Some(Apa {
        header: vec!["Predictor", "OR", "z", "p", "95% CI"],
        rows,
        note,
    })
}

/// The end of a table's note when a row is a dash (N2), as R's table code
/// writes it.
pub(crate) const NOT_ESTIMABLE: &str = " — = not estimable: the estimate runs off toward infinity (separation, or a group with only one outcome).";

/// A table row for a term that runs off toward infinity: its name and dashes.
pub(crate) fn not_estimable(t: &TermFacts) -> Vec<String> {
    let mut row = vec![label_of(t)];
    row.extend(std::iter::repeat_n("—".to_string(), 4));
    row
}

/// Each slope's name and the words the table shows for it.
fn table_labels(f: &LmFacts) -> Vec<(String, String)> {
    f.slopes().map(|t| (t.name.clone(), label_of(t))).collect()
}

/// The R that writes the table to a `csv` or `docx` file, in two halves with
/// the file's path between them.
pub fn table_file(f: &LmFacts, ext: &str) -> Option<(String, String)> {
    let labels = table_labels(f);
    let labels: Vec<(&str, &str)> = labels
        .iter()
        .map(|(n, l)| (n.as_str(), l.as_str()))
        .collect();
    logit_shelf::odds_file_parts(fit_of(f), &labels, ext)
}

// ---- the R each tile adds ----

/// The R a tile adds, with the picture's drawing alone as `body` when it can
/// be saved.
pub fn code(f: &LmFacts, viz: Viz, c: &Choices) -> Option<Code> {
    let fit = fit_of(f);
    let others = |skip: &[&str]| -> Vec<String> {
        predictors(f)
            .into_iter()
            .map(|t| t.name.clone())
            .filter(|n| !skip.contains(&n.as_str()))
            .collect()
    };
    let set = settings(f);
    let body = match viz {
        Viz::OddsRatio => {
            let per = if c.per == Per::Sd && !sd_ok(f) {
                Per::Unit
            } else {
                c.per
            };
            let words = steps(f, c, 2);
            let labels: Vec<(String, String)> = f
                .slopes()
                .zip(&words)
                .map(|(t, (_, per))| {
                    let name = upper_first(&plain_name(&label_of(t)));
                    (t.name.clone(), format!("{name}\n{per}"))
                })
                .collect();
            let labels: Vec<(&str, &str)> = labels
                .iter()
                .map(|(n, l)| (n.as_str(), l.as_str()))
                .collect();
            let each: Vec<(&str, f64)> = f
                .slopes()
                .zip(&words)
                .map(|(t, (k, _))| (t.name.as_str(), *k))
                .collect();
            let scale = match per {
                Per::Sd => Scale::Sd,
                Per::Unit => Scale::Unit,
                Per::Round | Per::Step => Scale::Each(&each),
            };
            logit_shelf::odds_plot(fit, scale, &labels)?
        }
        Viz::Chance => {
            let at = setting(&set, &c.along)?;
            let others = others(&[&c.along]);
            let others: Vec<&str> = others.iter().map(String::as_str).collect();
            logit_shelf::chance_plot(fit, &c.along, &others, &at.label, &chance_label(f))?
        }
        Viz::AtLevels => {
            let along = setting(&set, &c.along)?;
            let by = setting(&set, &c.by)?;
            let levels = levels_of(f, &c.by, c.levels, c.typed);
            let levels: Vec<(f64, &str)> = levels.iter().map(|(v, l)| (*v, l.as_str())).collect();
            let others = others(&[&c.along, &c.by]);
            let others: Vec<&str> = others.iter().map(String::as_str).collect();
            logit_shelf::levels_plot(
                fit,
                &c.along,
                &c.by,
                &levels,
                &others,
                (&along.label, &chance_label(f), &by.label),
            )?
        }
        Viz::OddsTable => {
            let labels = table_labels(f);
            let labels: Vec<(&str, &str)> = labels
                .iter()
                .map(|(n, l)| (n.as_str(), l.as_str()))
                .collect();
            return Some(Code {
                code: logit_shelf::odds_table(fit, &labels)?,
                body: None,
            });
        }
        Viz::ChanceIf => {
            if set.len() != c.values.len() {
                return None;
            }
            let pairs: Vec<(&str, f64)> = set
                .iter()
                .map(|s| s.name.as_str())
                .zip(c.values.iter().copied())
                .collect();
            return Some(Code {
                code: logit_shelf::chance_if(fit, &pairs)?,
                body: None,
            });
        }
        _ => return None,
    };
    Some(Code {
        code: body.clone(),
        body: Some(body),
    })
}

// ---- the words round each tile ----

pub const HOSMER: &str = "Hosmer, D. W., Lemeshow, S., & Sturdivant, R. X. (2013). Applied Logistic Regression (3rd ed.). Wiley.";
pub const WILLIAMS: &str = "Williams, R. (2012). Using the margins command to estimate and interpret adjusted predictions and marginal effects. The Stata Journal, 12(2), 308–331.";

/// Why a tile is drawn, with the references.
pub fn sources(viz: Viz) -> Vec<&'static str> {
    match viz {
        Viz::OddsRatio => vec![GELMAN_PASARICA, KASTELLEC, HOSMER],
        Viz::Chance | Viz::ChanceIf => vec![GELMAN_HILL, HOSMER],
        Viz::AtLevels => vec![WILLIAMS, GELMAN_HILL],
        Viz::OddsTable => vec![APA_MANUAL, HOSMER],
        _ => Vec::new(),
    }
}

/// Where the manual says more.
pub fn read_more() -> ManualLink {
    ManualLink {
        slug: MANUAL_PAGE,
        label: "Reading a logistic model › Visualizations".into(),
    }
}

pub const ELSEWHERE: Elsewhere = Elsewhere {
    url: UCLA_ODDS_RATIOS,
    label: "UCLA statistics pages › how to read odds ratios",
};

/// The outcome's name for a reader, as [`crate::visuals::outcome`].
pub fn outcome_name(f: &LmFacts) -> String {
    outcome(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::parse_lm;

    /// R 4.4.3's numbers for `glm(am ~ wt + hp, family = binomial, data =
    /// mtcars)`, with am read as a gearbox that is manual.
    const CARS: &str = "kind\tlogit\n\
        formula\tam ~ wt + hp\n\
        response\tam\t\n\
        data\tmtcars\n\
        n\t32\n\
        df\t2\t29\n\
        dev\t10.059110472267\t43.2297332768578\t31\n\
        aic\t16.059110472267\n\
        lr\t33.1706228045908\t6.31519e-08\n\
        tcrit\t1.95996398454005\n\
        object\tfit\n\
        r2mf\t0.767310441563468\n\
        events\t13\tmanual\tautomatic\n\
        term\t(Intercept)\t18.8662987172041\t7.44355806020527\t2.5345807159169\t0.0112581987166137\t4.27719300236893\t33.4554044320393\tNA\tNA\tNA\t\n\
        term\twt\t-8.08347518244463\t3.0686751130547\t-2.63419061472362\t0.00843381259970702\t-14.0979678842862\t-2.06898248060305\tNA\t0.978457442989697\t3.21725\tWeight (1,000 lb)\n\
        term\thp\t0.0362555960822165\t0.0177341536507693\t2.0443939302761\t0.0409146464590299\t0.00149729363040912\t0.071013898534024\tNA\t68.5628684893206\t146.6875\tHorsepower (hp)\n\
        xq\twt\t2.58125\t3.325\t3.61\n\
        xq\thp\t96.5\t123\t180\n\
        vcov\t(Intercept)\t55.4065565956469\t-22.0370575808231\t0.0778178878033295\n\
        vcov\twt\t-22.0370575808231\t9.41676694948125\t-0.0418323880355644\n\
        vcov\thp\t0.0778178878033295\t-0.0418323880355644\t0.000314500205709096\n\
        xrange\twt\t1.513\t5.424\n\
        xrange\thp\t52\t335\n\
        cal\t0.0013920333612995\t0\t6\t0\t0.390334287902165\n\
        cal\t0.00916768477407668\t0\t5\t2.77555756156289e-17\t0.434482464783175\n\
        cal\t0.032905587760639\t0\t5\t2.77555756156289e-17\t0.434482464783175\n\
        cal\t0.430043671141551\t0.6\t5\t0.230724281276013\t0.882379225767352\n\
        cal\t0.934846463924609\t0.8\t5\t0.375534629762525\t0.96377589136757\n\
        cal\t0.992805126971302\t1\t6\t0.609665712097835\t1\n\
        bin\t0.0013920333612995\t-0.0013920333612995\t6\t0.0298328538728959\n\
        bin\t0.0102284153680071\t-0.0102284153680071\t6\t0.0805089448113481\n\
        bin\t0.12445824731695\t0.0183988955401925\t7\t0.244539681440613\n\
        bin\t0.855375930277472\t-0.0220425969441384\t6\t0.281430568324235\n\
        bin\t0.989544856391524\t0.0104551436084759\t7\t0.075349749895914\n";

    fn cars() -> LmFacts {
        parse_lm(CARS).unwrap_or_default()
    }

    #[test]
    fn the_shelf_offers_five_tiles_for_a_logistic_model() {
        let f = cars();
        assert!(f.is_logistic());
        assert_eq!(crate::visuals::offered(&f), Viz::LOGIT.to_vec());
        // no covariance: only what needs none
        let mut bare = f.clone();
        bare.cov.clear();
        assert_eq!(offered(&bare), vec![Viz::OddsRatio, Viz::OddsTable]);
        // one predictor: no levels of a second
        let mut one = f.clone();
        one.terms.retain(|t| t.name != "hp");
        assert!(!offered(&one).contains(&Viz::AtLevels));
        // no object or call: nothing
        let mut none = f;
        none.object.clear();
        assert!(offered(&none).is_empty());
        assert!(crate::visuals::why_none(&none).contains("glm("));
    }

    #[test]
    fn the_odds_ratios_follow_the_step_chosen() {
        let f = cars();
        let mut c = choices(&f);
        // a round step by default: the largest power of ten up to 1 SD whose
        // odds ratio is easy to picture
        assert_eq!(c.per, Per::Round);
        assert_eq!(c.steps, vec![1.0, 50.0]);
        let rows = odds_rows(&f, &c, 2);
        let hp = rows
            .iter()
            .find(|r| r.name == "hp")
            .cloned()
            .unwrap_or_else(|| panic!("no hp"));
        // R: exp(0.0362556 * 10) and its interval
        assert!((hp.or - 1.437).abs() < 0.001, "{hp:?}");
        assert!(
            (hp.low - 1.015).abs() < 0.001 && (hp.high - 2.034).abs() < 0.001,
            "{hp:?}"
        );
        assert_eq!((hp.per.as_str(), hp.step), ("per 10 hp", 10.0));
        let wt = rows
            .iter()
            .find(|r| r.name == "wt")
            .cloned()
            .unwrap_or_else(|| panic!("no wt"));
        assert_eq!(
            (wt.per.as_str(), or_text(wt.or)),
            ("per 100 lb", "0.45".to_string())
        );
        assert_eq!(
            (or_text(wt.low), or_text(wt.high)),
            ("0.24".to_string(), "0.81".to_string())
        );
        // the furthest from 1 first
        assert_eq!(rows.first().map(|r| r.name.as_str()), Some("wt"));
        // 1 SD is 1 SD, as the button says: 12 for horsepower
        c.per = Per::Sd;
        let sd = odds_rows(&f, &c, 2);
        assert!(sd.iter().any(|r| r.name == "hp"
            && (r.or - 12.0).abs() < 0.1
            && r.per.starts_with("per typical change (68.56")));
        // 1 unit is 1 unit: 0.00031 for weight, as R gives it
        c.per = Per::Unit;
        let unit = odds_rows(&f, &c, 2);
        let wt = unit
            .iter()
            .find(|r| r.name == "wt")
            .cloned()
            .unwrap_or_else(|| panic!("no wt"));
        assert_eq!(wt.per, "per 1,000 lb");
        assert_eq!(or_text(wt.or), "0.00031");
        assert_eq!(or_text(wt.low), "0.00000075");
        assert_eq!(or_text(wt.high), "0.13");
        // a step typed is the step drawn
        c.per = Per::Step;
        c.steps = vec![0.5, 10.0];
        let step = odds_rows(&f, &c, 2);
        assert!(step
            .iter()
            .any(|r| r.name == "hp" && (r.or - 1.437).abs() < 0.01 && r.per == "per 10 hp"));
        assert!(step.iter().any(|r| r.name == "wt" && r.per == "per 500 lb"));
        // the axis: ¼ to 4 times, in words (0.244 runs just past ¼)
        let (end, ticks) = odds_axis(&odds_rows(&f, &choices(&f), 2));
        assert_eq!(end, 4.0);
        assert_eq!(
            ticks.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>(),
            ["¼ the odds", "half", "same", "double", "4 times"]
        );
        // where the numbers come from
        let math = odds_math(&f, &choices(&f), 2);
        assert_eq!(
            math.first().cloned().unwrap_or_default(),
            [
                "Weight",
                "−8.08",
                "× 0.1 (100 lb)",
                "e^(−0.81)",
                "0.45",
                "55% lower odds"
            ]
            .map(String::from)
        );
        assert_eq!(
            math.get(1).cloned().unwrap_or_default(),
            [
                "Horsepower",
                "0.036",
                "× 10 (10 hp)",
                "e^(0.36)",
                "1.44",
                "44% higher odds"
            ]
            .map(String::from)
        );
        // the steps typed: 0.5 for weight is said as it is drawn
        let step = odds_reading(&f, &c, 2);
        assert!(
            step.text
                .contains("Each 500 lb more weight goes with 1/57 the odds of "),
            "{}",
            step.all()
        );
        assert!(
            step.text
                .contains("Each 10 hp more horsepower goes with 44% higher odds."),
            "{}",
            step.all()
        );
        assert!(
            step.how.contains("The steps differ in size"),
            "{}",
            step.all()
        );
        // the round step: per 100 lb and per 10 horsepower
        let sd = odds_reading(&f, &choices(&f), 2);
        assert!(
            sd.lead.starts_with("Weight matters most: more weight, "),
            "{}",
            sd.all()
        );
        assert!(
            sd.text
                .contains("Each 100 lb more weight goes with 55% lower odds"),
            "{}",
            sd.all()
        );
        assert!(!sd.all().contains("divides"), "{}", sd.all());
        assert!(!sd.how.contains("The steps differ in size"), "{}", sd.all());
        assert_eq!(
            sd.rocky,
            "Each extra night out with Paulie gives Rocky 55% lower odds of going the distance with Apollo Creed."
        );
        assert!(
            sd.raw.contains(
                "Weight per 100 lb 0.45 [0.24, 0.81] · Horsepower per 10 hp 1.44 [1.02, 2.03]"
            ),
            "{}",
            sd.raw
        );
    }

    #[test]
    fn an_odds_ratio_is_said_as_a_change_to_picture() {
        assert_eq!(odds_change(0.446), "55% lower odds");
        assert_eq!(odds_change(1.437), "44% higher odds");
        assert_eq!(odds_change(2.5), "2.5 times the odds");
        assert_eq!(odds_change(1.004), "0.4% higher odds");
        assert_eq!(odds_change(0.00037), "1/2,700 the odds");
        assert_eq!(odds_change(12.04), "12 times the odds");
        // a count says "fewer" and "more", never "lower count"
        assert_eq!(ratio_change(0.45, "count"), "55% fewer");
        assert_eq!(ratio_change(1.437, "count"), "44% more");
        assert_eq!(ratio_change(2.5, "count"), "2.5 times the count");
        assert_eq!(ratio_change(0.00037, "count"), "1/2,700 the count");
        assert_eq!(
            ratio_range(0.45, 0.24, 0.81, "count"),
            "likely 19% to 76% fewer"
        );
        assert_eq!(
            ratio_range(1.0, 0.8, 1.3, "count"),
            "likely 20% fewer to 30% more"
        );
        assert_eq!(
            ratio_range(0.45, 0.24, 0.81, "odds"),
            "likely 19% to 76% lower"
        );
        assert_eq!(
            odds_range(0.00037, 0.000001, 0.13),
            "likely 1/1,000,000 to 1/7.7 the odds"
        );
        assert_eq!(odds_range(0.446, 0.244, 0.813), "likely 19% to 76% lower");
        assert_eq!(odds_range(1.437, 1.0151, 2.034), "likely 2% to 103% higher");
        assert_eq!(
            odds_range(2.5, 1.3, 4.8),
            "likely 1.3 to 4.8 times the odds"
        );
        assert_eq!(odds_range(0.9, 0.8, 1.3), "likely 20% lower to 30% higher");
        assert_eq!(round_number(100.0), "100");
        assert_eq!(round_number(1000.0), "1,000");
        assert_eq!(round_number(0.01), "0.01");
        assert_eq!(step_words("Weight (1,000 lb)", -1), "100 lb");
        assert_eq!(step_words("Height (cm)", 1), "10 cm");
        assert_eq!(step_words("Horsepower", 1), "10");
    }

    #[test]
    fn a_chance_comes_from_the_log_odds_and_their_errors() {
        let f = cars();
        // R: predict(fit, data.frame(wt = 3, hp = 150), type = "link", se.fit = TRUE)
        let c = predict(&f, &[3.0, 150.0]).unwrap_or_else(|| panic!("no chance"));
        assert!((c.p - 0.513549827130129).abs() < 1e-9, "{c:?}");
        assert!((c.low - 0.168755677591274).abs() < 1e-9, "{c:?}");
        assert!((c.high - 0.845912714874364).abs() < 1e-9, "{c:?}");
        assert_eq!(predict(&f, &[3.0]), None);
        let line = line_along(&f, "wt", None).unwrap_or_default();
        assert_eq!(line.len(), CURVE_POINTS);
        assert!(
            line.first().is_some_and(|r| r[1] > 0.99) && line.last().is_some_and(|r| r[1] < 0.01)
        );
        assert!(line.iter().all(|r| r[2] <= r[1] && r[1] <= r[3]));
        let read = chance_reading(&f, "wt", 2);
        assert!(
            read.text
                .starts_with("As weight goes from 1.51 to 5.42, the chance of "),
            "{}",
            read.all()
        );
        assert!(read.text.contains(" falls from "), "{}", read.all());
        assert!(
            read.text
                .contains("with horsepower held at its average (147)."),
            "{}",
            read.all()
        );
        let read = chance_if_reading(&f, &[3.0, 150.0]).unwrap_or_default();
        assert!(read.lead.starts_with("A 51% chance of "), "{}", read.all());
        assert!(
            read.text.contains("likely between 17% and 85%"),
            "{}",
            read.all()
        );
        assert!(read.rocky.contains("a 51% chance"), "{}", read.rocky);
        assert!(chance_notes(&f, &[3.0, 150.0])
            .iter()
            .any(|n| n.tone == Tone::Good));
        assert!(chance_notes(&f, &[9.0, 150.0])
            .iter()
            .any(|n| n.tone == Tone::Warn));
    }

    #[test]
    fn the_lines_sit_at_the_levels_chosen() {
        let f = cars();
        let mut c = choices(&f);
        assert_eq!((c.along.as_str(), c.by.as_str()), ("wt", "hp"));
        let sd = levels_of(&f, "hp", Levels::Sd, c.typed);
        assert_eq!(
            sd.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>(),
            ["low (78)", "average (147)", "high (215)"]
        );
        let read = levels_reading(&f, &c);
        assert!(
            read.lead
                .starts_with("At the same weight, more horsepower, "),
            "{}",
            read.all()
        );
        assert!(
            read.text
                .contains("1% at horsepower 78, 14% at 147 and 66% at 215"),
            "{}",
            read.all()
        );
        assert!(read.rocky.contains("1% to 14% to 66%"), "{}", read.rocky);
        // R: predict(fit, data.frame(wt = mean(wt), hp = mean(hp)), type = "response")
        let t = levels_table(&f, &c).unwrap_or_default();
        assert_eq!(t.columns, ["low (78)", "average (147)", "high (215)"]);
        assert_eq!(t.rows.len(), 3);
        assert_eq!(
            t.rows.get(1).and_then(|r| r.1.get(1)).map(String::as_str),
            Some("14%"),
            "{t:?}"
        );
        assert!(t.example_lead.starts_with("Worked out by hand: the 1% in the low (78) column, for weight 3.22 and horsepower 78"), "{t:?}");
        assert_eq!(t.example.len(), 4);
        assert!(
            t.example[0].starts_with("log odds = 18.87 - 8.083 × weight + 0.03626 × horsepower"),
            "{t:?}"
        );
        assert!(t.example[2].ends_with("= -4.31"), "{t:?}");
        assert!(
            t.example[3] == "chance   = 1 / (1 + e^(4.31)) = 1.3%",
            "{t:?}"
        );
        let q = levels_of(&f, "hp", Levels::Quartiles, c.typed);
        assert_eq!(
            q.iter().map(|(v, _)| *v).collect::<Vec<_>>(),
            [96.5, 123.0, 180.0]
        );
        assert_eq!(c.typed, [97.0, 120.0, 180.0]);
        c.levels = Levels::Typed;
        c.typed = [100.0, 150.0, 400.0];
        let chart = levels_chart(&f, &c).unwrap_or_default();
        assert_eq!(chart.lines.len(), 3);
        assert_eq!(chart.key, "Horsepower (hp)");
        // more horsepower, a higher chance at the same weight
        let mid = |l: &ChanceLine| l.points.get(25).map_or(0.0, |p| p[1]);
        assert!(
            mid(&chart.lines[0]) < mid(&chart.lines[1])
                && mid(&chart.lines[1]) < mid(&chart.lines[2])
        );
        let text = levels_reading(&f, &c).all();
        assert!(text.contains("400 is beyond"), "{text}");
        c.by = "wt".into();
        assert_eq!(levels_chart(&f, &c), None);
    }

    #[test]
    fn the_table_is_written_as_apa_writes_it() {
        let f = cars();
        let t = table(&f).unwrap_or_else(|| panic!("no table"));
        assert_eq!(t.header, ["Predictor", "OR", "z", "p", "95% CI"]);
        assert_eq!(
            t.rows.first().cloned().unwrap_or_default(),
            [
                "Weight (1,000 lb)",
                "0.00031",
                "−2.63",
                ".008",
                "[0.00000075, 0.13]"
            ]
        );
        assert_eq!(
            t.rows.get(1).cloned().unwrap_or_default(),
            ["Horsepower (hp)", "1.04", "2.04", ".041", "[1.00, 1.07]"]
        );
        assert_eq!(
            t.note,
            "Note. N = 32. McFadden R² = .77. χ²(2) = 33.17, p < .001. OR = odds ratio for one unit more of the predictor; CI = confidence interval."
        );
        assert_eq!(pct(0.0005), "< 0.1%");
        assert_eq!(pct(0.005), "0.5%");
        assert_eq!(pct(0.5135), "51%");
        assert_eq!(or_tick(0.000001), "0.000001");
        assert_eq!(or_tick(100.0), "100");
        assert_eq!(nice_step(68.56), 50.0);
        assert_eq!(nice_step(0.978), 1.0);
    }

    #[test]
    fn each_tile_has_its_code_and_the_plots_a_body_to_save() {
        let f = cars();
        let c = choices(&f);
        for viz in Viz::LOGIT {
            let code = code(&f, viz, &c).unwrap_or_else(|| panic!("no code for {viz:?}"));
            assert_eq!(viz.is_plot(), code.body.is_some(), "{viz:?}");
            assert!(code.code.starts_with("local({\n  fit <- fit\n"), "{viz:?}");
        }
        let or = code(&f, Viz::OddsRatio, &c).unwrap_or_default();
        assert!(
            or.code.contains("\"hp\" = \"Horsepower\\nper 10 hp\"")
                && or.code.contains("k <- c(\"wt\" = 0.1, \"hp\" = 10)"),
            "{}",
            or.code
        );
        let lv = code(&f, Viz::AtLevels, &c).unwrap_or_default();
        assert!(
            lv.code.contains("new <- data.frame(wt = x, hp = at[i])"),
            "{}",
            lv.code
        );
        let what = code(&f, Viz::ChanceIf, &c).unwrap_or_default();
        assert!(
            what.code
                .contains("new <- data.frame(wt = 3.21725, hp = 146.6875)"),
            "{}",
            what.code
        );
        assert_eq!(
            crate::visuals::code(&f, Viz::OddsRatio, true, "wt", &[]),
            None
        );
        assert!(table_file(&f, "csv").is_some());
    }
}
