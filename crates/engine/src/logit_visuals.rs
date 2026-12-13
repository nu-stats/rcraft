//! P8.7o step 3: the Visualizations shelf of a logistic model in Results, the
//! counterpart of [`crate::visuals`] for `glm(..., family = binomial)` with
//! the logit link. Seven tiles, each drawn from the model's own numbers (R's,
//! sent with the summary, see [`rcraft_rproto::model`]): the odds ratios per
//! a step the reader picks, the chance along one predictor, the chance at
//! chosen levels of a second predictor (the "margins" picture), calibration
//! with each group's interval, the binned residuals ("misses by group"),
//! a table for a paper and a "what would it predict?" panel. Every interval
//! is a Wald 95% interval worked on the log-odds scale and turned into odds
//! ratios or chances at the end, as `predict(..., type = "link", se.fit =
//! TRUE)` gives it. Each tile gives the R it adds to the Script
//! ([`rcraft_catalog::logit_shelf`]). The words are general explanations
//! filled in with the model's numbers by fixed rules; no AI service.

use rcraft_catalog::logit_shelf::{self, Scale};
use rcraft_catalog::model_shelf::CURVE_POINTS;
use rcraft_rcodegen::is_syntactic;

use crate::explain::{fixed, num, trimmed, Elsewhere, LmFacts, ManualLink, Note, TermFacts, Tone};
use crate::logit::{MANUAL_PAGE, UCLA_ODDS_RATIOS};
use crate::visuals::{
    and_list, fit_of, label_of, no_lead, outcome, Apa, Code, Setting, Viz, APA_MANUAL, GELMAN_HILL,
    GELMAN_PASARICA, KASTELLEC,
};

/// What a step of a predictor is, for the odds ratios.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Per {
    /// One standard deviation in the rows used.
    #[default]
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
        per: if sd_ok(f) { Per::Sd } else { Per::Unit },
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
            Viz::Calibration => f.calibration.len() >= 2,
            Viz::Misses => f.bins.len() >= 2,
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
    /// The step the odds ratio is for, in words: "per 1 SD (0.98)".
    pub per: String,
    pub or: f64,
    pub low: f64,
    pub high: f64,
    /// The interval reaches 1: drawn faded.
    pub null: bool,
}

/// The step of each slope, in [`LmFacts::slopes`]' order, and its words.
pub(crate) fn steps(f: &LmFacts, c: &Choices, places: usize) -> Vec<(f64, String)> {
    let per = if c.per == Per::Sd && !sd_ok(f) {
        Per::Unit
    } else {
        c.per
    };
    f.slopes()
        .enumerate()
        .map(|(i, t)| match per {
            Per::Sd => {
                let sd = t.sd.unwrap_or(1.0);
                (sd, format!("per 1 SD ({})", num(sd, places)))
            }
            Per::Unit => (1.0, "per 1 unit".to_string()),
            Per::Step => {
                let k = c
                    .steps
                    .get(i)
                    .copied()
                    .filter(|k| k.is_finite() && *k > 0.0)
                    .unwrap_or(1.0);
                (k, format!("per {}", trimmed(num(k, places))))
            }
        })
        .collect()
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
                or,
                low,
                high,
                null: low <= 1.0 && high >= 1.0,
            })
        })
        .collect();
    rows.sort_by(|a, b| b.or.ln().abs().total_cmp(&a.or.ln().abs()));
    rows
}

/// The powers of ten the odds-ratio axis runs between, 1 always inside, at
/// most 24 apart.
pub fn odds_span(rows: &[OddsRow]) -> (i32, i32) {
    let lo = rows.iter().map(|r| r.low).fold(1.0_f64, f64::min);
    let hi = rows.iter().map(|r| r.high).fold(1.0_f64, f64::max);
    let a = (lo.log10().floor() as i32).clamp(-12, 0);
    let b = (hi.log10().ceil() as i32).clamp(0, 12);
    if a == b {
        (a - 1, b + 1)
    } else {
        (a, b)
    }
}

/// Reading the odds-ratio plot, in plain words.
pub fn odds_reading(f: &LmFacts, c: &Choices, places: usize) -> String {
    let rows = odds_rows(f, c, places);
    if rows.is_empty() {
        return String::new();
    }
    let mut said = Vec::new();
    for (i, r) in rows.iter().take(MAX_SAID).enumerate() {
        // the first sentence names the odds in full, the others say "them"
        let odds = if i == 0 {
            format!("the odds that {}", event(f))
        } else {
            "the odds".to_string()
        };
        let interval = format!("95% interval {} to {}", or_short(r.low), or_short(r.high));
        said.push(if r.null {
            format!(
                "For {}, the {interval} includes 1, so the data cannot tell whether more of it raises or lowers {odds}.",
                plain_name(&r.label)
            )
        } else if r.or > 1.0 {
            format!(
                "More {} raises {odds}: each {} multiplies them by {} ({interval}).",
                plain_name(&r.label),
                step_more(&r.per),
                or_short(r.or)
            )
        } else {
            format!(
                "More {} lowers {odds}: each {} multiplies them by {} ({interval}), the same as dividing them by about {}.",
                plain_name(&r.label),
                step_more(&r.per),
                or_short(r.or),
                about(1.0 / r.or)
            )
        });
    }
    let mut text = said.join(" ");
    if rows.len() > MAX_SAID {
        text.push_str(&format!(
            " The other {} are in the figure.",
            num((rows.len() - MAX_SAID) as f64, 0)
        ));
    }
    if rows.len() > 1 {
        text.push_str(" Each is with the other predictors held fixed.");
    }
    text.push_str(HOW);
    text.push_str("each dot is an odds ratio and its line the 95% interval. 1 means no change: right of 1 the odds go up, left of 1 they go down. A faded dot's line crosses 1, so the data cannot tell up from down. The scale is stretched so that ×2 and ÷2 sit the same distance from 1.");
    if c.per != Per::Sd && rows.len() > 1 {
        text.push_str(" Here the steps differ in size from one predictor to the next, so the dots cannot be compared with each other; per standard deviation they can.");
    }
    text
}

/// A divisor said roughly: 2723 → "2,700", 3.4 → "3.4".
pub(crate) fn about(x: f64) -> String {
    if x >= 100.0 && x.is_finite() {
        let unit = 10f64.powi(x.log10().floor() as i32 - 1);
        let digits = format!("{:.0}", (x / unit).round() * unit);
        // a comma every three digits from the right: 2,700
        let mut out = String::new();
        for (i, d) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(d);
        }
        out
    } else {
        or_short(x)
    }
}

/// Between a card's result and how to read its figure; the window shows
/// the second part under its own heading.
pub const HOW: &str = "\n\nHow to read it: ";

/// How many predictors a reading names before it points to the figure.
pub(crate) const MAX_SAID: usize = 3;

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

/// "per 1 SD (0.98)" → "1 SD more (0.98)"; "per 10" → "10 more".
pub(crate) fn step_more(per: &str) -> String {
    let step = per.strip_prefix("per ").unwrap_or(per);
    match step.split_once(" (") {
        Some((a, b)) => format!("{a} more ({b}"),
        None => format!("{step} more"),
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

/// A picture with chances up the side, 0% to 100%: lines with their bands,
/// or the calibration groups (each a predicted chance, the share that was
/// yes, its rows) with the dashed line where the two agree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChanceChart {
    pub lines: Vec<ChanceLine>,
    pub dots: Vec<[f64; 3]>,
    pub diagonal: bool,
    pub x_label: String,
    pub y_label: String,
    /// The key's title (the predictor whose levels the lines show).
    pub key: String,
    /// A 95% interval drawn through a dot: x, low, high (calibration).
    pub bars: Vec<[f64; 3]>,
    /// Bounds drawn as a gray line above and below 0: x and the bound
    /// (binned residuals).
    pub bounds: Vec<[f64; 2]>,
    /// The y axis's ends when it is not 0% to 100% (binned residuals: a
    /// miss, either side of 0, with a dashed line at 0).
    pub y_span: Option<(f64, f64)>,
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

/// Reading the chance along a predictor.
pub fn chance_reading(f: &LmFacts, along: &str, places: usize) -> String {
    let set = settings(f);
    let (Some(rows), Some(at)) = (line_along(f, along, None), setting(&set, along)) else {
        return String::new();
    };
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return String::new();
    };
    let moves = if (last[1] - first[1]).abs() < 0.005 {
        format!("stays near {}", pct(first[1]))
    } else {
        format!(
            "{} from {} to {}",
            if last[1] > first[1] { "rises" } else { "falls" },
            pct(first[1]),
            pct(last[1])
        )
    };
    let along_words = lower_first(&at.label);
    format!(
        "As {along_words} goes from {} to {}, the chance that {} {moves}{}.{HOW}the line is the model's chance at each value of {along_words}, and the shaded band is its 95% interval: the range of chances the data fit. The line is S-shaped because a chance cannot go below 0% or above 100%, so it changes fastest near 50% and flattens out near 0% and 100%.",
        num(at.min, places),
        num(at.max, places),
        event(f),
        held_at_means(f, &set, &[along]),
    )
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

/// ", with horsepower held at its mean (147)", or the same for several, or
/// nothing when every predictor is in `moving`.
pub(crate) fn held_at_means(f: &LmFacts, set: &[Setting], moving: &[&str]) -> String {
    let held: Vec<&Setting> = set
        .iter()
        .filter(|s| !moving.contains(&s.name.as_str()))
        .collect();
    match held.as_slice() {
        [] => String::new(),
        [s] => format!(
            ", with {} held at its mean ({})",
            lower_first(&s.label),
            num(s.mean, spread_places(f, &s.name))
        ),
        _ => ", with the other predictors held at their means".to_string(),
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
                (m, format!("mean ({})", at(m))),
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
        ..ChanceChart::default()
    })
}

/// Reading the chance at chosen levels.
pub fn levels_reading(f: &LmFacts, c: &Choices) -> String {
    let set = settings(f);
    let (Some(along), Some(by)) = (setting(&set, &c.along), setting(&set, &c.by)) else {
        return String::new();
    };
    let levels = levels_of(f, &c.by, c.levels, c.typed);
    let (along_words, by_words) = (plain_name(&along.label), plain_name(&by.label));
    // the lead: which way the second predictor moves the chance, the first
    // held the same (from the sign of its coefficient and its 95% interval)
    let lead = match (f.slopes().find(|t| t.name == by.name), f.t_crit) {
        (Some(t), Some(z)) if (t.estimate - z * t.se) > 0.0 || (t.estimate + z * t.se) < 0.0 => {
            format!(
                "With {along_words} the same, more {by_words} makes it {} likely that {}.",
                if t.estimate > 0.0 { "more" } else { "less" },
                event(f)
            )
        }
        _ => format!(
            "With {along_words} the same, the data cannot tell whether more {by_words} makes it more or less likely that {}.",
            event(f)
        ),
    };
    let mut text = format!(
        "{lead} Each number in the table is the model's chance that {} for that {along_words} and {by_words}{}.",
        event(f),
        held_at_means(f, &set, &[&along.name, &by.name]),
    );
    let outside: Vec<String> = levels
        .iter()
        .filter(|(v, _)| *v < by.min - 1e-9 || *v > by.max + 1e-9)
        .map(|(_, l)| l.clone())
        .collect();
    if !outside.is_empty() {
        text.push_str(&format!(
            " {} is beyond the values of {by_words} in the data, so that line is a guess from the model's shape.",
            and_list(&outside),
        ));
    }
    text.push_str(HOW);
    text.push_str(&format!(
        "each line is the model's chance for one {by_words}, at every {along_words}; the shaded bands are 95% intervals. {} changes the chance most where it is in the middle; near 0% or 100% it barely moves it.",
        upper_first(&by_words)
    ));
    text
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
        "Worked example: where the {} in the table comes from (the mean row, the {by_label} column), for {} {} and {} {}{}. The numbers in the first line are the Log odds column of the model's table.",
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

// ---- calibration ----

/// The calibration picture: R's groups of rows by their fitted chance.
pub fn calibration_chart(f: &LmFacts) -> Option<ChanceChart> {
    if f.calibration.len() < 2 {
        return None;
    }
    let yes = if f.yes.is_empty() { "1" } else { &f.yes };
    Some(ChanceChart {
        dots: f.calibration.clone(),
        bars: f
            .calibration
            .iter()
            .zip(&f.calibration_ci)
            .map(|(g, ci)| [g[0], ci[0], ci[1]])
            .collect(),
        diagonal: true,
        x_label: "Predicted chance, the group's average".into(),
        y_label: format!("Share that was {yes}"),
        ..ChanceChart::default()
    })
}

/// Reading the calibration picture.
pub fn calibration_reading(f: &LmFacts) -> String {
    let yes = if f.yes.is_empty() { "1" } else { &f.yes };
    let mut text = format!(
        "Do the model's chances match what happened? The rows are sorted into {} groups by their predicted chance that {}.",
        num(f.calibration.len() as f64, 0),
        event(f)
    );
    let sizes: Vec<f64> = f.calibration.iter().map(|g| g[2]).collect();
    let small = sizes.iter().copied().fold(f64::INFINITY, f64::min);
    let big = sizes.iter().copied().fold(0.0_f64, f64::max);
    if let Some((g, ci)) = f
        .calibration
        .iter()
        .zip(&f.calibration_ci)
        .max_by(|(a, _), (b, _)| (a[1] - a[0]).abs().total_cmp(&(b[1] - b[0]).abs()))
    {
        text.push_str(&format!(
            " The biggest miss is the group predicted at {} on average, where {} were {yes} ({} rows).",
            pct(g[0]),
            pct(g[1]),
            num(g[2], 0)
        ));
        // whether the group's 95% interval reaches what the model predicted
        text.push_str(&if (ci[0]..=ci[1]).contains(&g[0]) {
            format!(
                " Its 95% interval, {} to {}, includes the predicted {}, so a miss that size is within what chance alone gives a group this small.",
                pct(ci[0]),
                pct(ci[1]),
                pct(g[0])
            )
        } else {
            format!(
                " Its 95% interval, {} to {}, leaves out the predicted {}.",
                pct(ci[0]),
                pct(ci[1]),
                pct(g[0])
            )
        });
    }
    text.push_str(HOW);
    text.push_str(&format!(
        "each dot is one group. Across is the chance the model predicted for it, on average; up is the share of it that was {yes}. On the dashed line the two match; above it {yes} was more common than predicted, below it less common. A bigger dot has more rows; the line through it is the 95% interval of its share, and a line that crosses the dashed line is a miss chance alone could give."
    ));
    if small.is_finite() && small < 20.0 {
        let rows = if (big - small).abs() < 0.5 {
            num(small, 0)
        } else {
            format!("{} to {}", num(small, 0), num(big, 0))
        };
        text.push_str(&format!(
            " With only {rows} rows a group, one row moves a dot by up to {}, so some scatter is expected.",
            pct(1.0 / small)
        ));
    }
    text
}

// ---- misses by group ----

/// The binned residuals (Gelman and Hill 2007): each group's average miss
/// against its average predicted chance, with the 95% bounds either side of 0.
pub fn misses_chart(f: &LmFacts) -> Option<ChanceChart> {
    if f.bins.len() < 2 {
        return None;
    }
    // the y axis: every miss and bound inside, the same either side of 0
    let top = f
        .bins
        .iter()
        .map(|b| b[1].abs().max(b[3]))
        .fold(0.0_f64, f64::max)
        .max(0.01)
        * 1.15;
    Some(ChanceChart {
        dots: f.bins.iter().map(|b| [b[0], b[1], b[2]]).collect(),
        bounds: f.bins.iter().map(|b| [b[0], b[3]]).collect(),
        y_span: Some((-top, top)),
        x_label: "Predicted chance, the group's average".into(),
        y_label: "Average miss in percentage points: what happened minus the predicted chance"
            .into(),
        ..ChanceChart::default()
    })
}

/// Reading the binned residuals.
pub fn misses_reading(f: &LmFacts) -> String {
    let yes = if f.yes.is_empty() { "1" } else { &f.yes };
    let k = f.bins.len();
    let outside: Vec<&[f64; 4]> = f.bins.iter().filter(|b| b[1].abs() > b[3]).collect();
    let mut text = format!(
        "The rows are sorted by their predicted chance that {} and put into {} groups of about {} rows. ",
        event(f),
        num(k as f64, 0),
        num(f.bins.iter().map(|b| b[2]).sum::<f64>() / k.max(1) as f64, 0),
    );
    text.push_str(&match outside.as_slice() {
        [] => format!(
            "Every group's average miss is inside its 95% bounds: in no range of predicted chances does {yes} happen clearly more or less often than predicted."
        ),
        some => {
            let groups: Vec<String> = some
                .iter()
                .map(|b| {
                    format!(
                        "the group predicted at {} on average, where {yes} came {:.0} points {} often than that",
                        pct(b[0]),
                        (b[1] * 100.0).abs(),
                        if b[1] > 0.0 { "more" } else { "less" }
                    )
                })
                .collect();
            format!(
                "{} of {} groups {} outside the 95% bounds: {}.",
                num(some.len() as f64, 0),
                num(k as f64, 0),
                if some.len() == 1 { "is" } else { "are" },
                and_list(&groups)
            )
        }
    });
    text.push_str(HOW);
    text.push_str(&format!(
        "each dot is one group. Across is the chance the model predicted for its rows, on average; up is the average miss: the share that was {yes} minus that predicted chance, so 0 is a perfect match. The gray lines are 95% bounds: with a model that fits, about 1 group in 20 falls outside them by chance alone. Several dots outside on the same side, or a run of dots above or below 0 at one end, suggest a pattern the model misses, such as a curve in a predictor."
    ));
    text
}

// ---- what would it predict ----

/// Notes under the sliders: whether the settings are inside the data, and
/// the chance read in words.
pub fn chance_notes(f: &LmFacts, values: &[f64]) -> Vec<Note> {
    let set = settings(f);
    let outside: Vec<String> = set
        .iter()
        .zip(values)
        .filter(|(s, v)| **v < s.min - 1e-9 || **v > s.max + 1e-9)
        .map(|(s, _)| s.label.clone())
        .collect();
    let mut notes = Vec::new();
    if outside.is_empty() {
        notes.push(Note {
            tone: Tone::Good,
            lead: "Inside the data:".into(),
            text: "every setting is within the values measured.".into(),
        });
    } else {
        notes.push(Note {
            tone: Tone::Warn,
            lead: "Outside the data:".into(),
            text: format!(
                "{} {} beyond the values measured, so this is a guess from the model's shape.",
                and_list(&outside),
                if outside.len() == 1 { "is" } else { "are" }
            ),
        });
    }
    if let Some(c) = predict(f, values) {
        notes.push(Note {
            tone: Tone::Plain,
            lead: "Reading it:".into(),
            text: format!(
                "at these settings the model's chance that {} is {} (95% interval {} to {}). That is, in about {} cases like this, {}; any one case either is or is not.",
                event(f),
                pct(c.p),
                pct(c.low),
                pct(c.high),
                in_100(c.p),
                event(f)
            ),
        });
    }
    notes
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
    Some(Apa {
        header: vec!["Predictor", "OR", "z", "p", "95% CI"],
        rows,
        note,
    })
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
                .map(|(t, (_, per))| (t.name.clone(), format!("{}\n{per}", label_of(t))))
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
                Per::Step => Scale::Each(&each),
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
        Viz::Calibration => {
            let yes = if f.yes.is_empty() { "1" } else { &f.yes };
            logit_shelf::calibration_plot(fit, &format!("Share that was {yes}"))?
        }
        Viz::Misses => logit_shelf::misses_plot(fit)?,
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
pub const STEYERBERG: &str = "Steyerberg, E. W. (2019). Clinical Prediction Models: A Practical Approach to Development, Validation, and Updating (2nd ed.). Springer.";
pub const VAN_CALSTER: &str = "Van Calster, B., McLernon, D. J., van Smeden, M., Wynants, L., & Steyerberg, E. W. (2019). Calibration: The Achilles heel of predictive analytics. BMC Medicine, 17, 230.";
pub const WILSON: &str = "Wilson, E. B. (1927). Probable inference, the law of succession, and statistical inference. Journal of the American Statistical Association, 22(158), 209–212.";

/// Why a tile is drawn, with the references.
pub fn sources(viz: Viz) -> Vec<&'static str> {
    match viz {
        Viz::OddsRatio => vec![GELMAN_PASARICA, KASTELLEC, HOSMER],
        Viz::Chance | Viz::ChanceIf => vec![GELMAN_HILL, HOSMER],
        Viz::AtLevels => vec![WILLIAMS, GELMAN_HILL],
        Viz::Calibration => vec![VAN_CALSTER, STEYERBERG, WILSON],
        Viz::Misses => vec![GELMAN_HILL, HOSMER],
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
        term\thp\t0.0362555960822165\t0.0177341536507693\t2.0443939302761\t0.0409146464590299\t0.00149729363040912\t0.071013898534024\tNA\t68.5628684893206\t146.6875\tHorsepower\n\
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
    fn the_shelf_offers_seven_tiles_for_a_logistic_model() {
        let f = cars();
        assert!(f.is_logistic());
        assert_eq!(crate::visuals::offered(&f), Viz::LOGIT.to_vec());
        // no covariance: only what needs none
        let mut bare = f.clone();
        bare.cov.clear();
        assert_eq!(
            offered(&bare),
            vec![
                Viz::OddsRatio,
                Viz::Calibration,
                Viz::Misses,
                Viz::OddsTable
            ]
        );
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
        assert_eq!(c.per, Per::Sd);
        assert_eq!(c.steps, vec![1.0, 50.0]);
        let rows = odds_rows(&f, &c, 2);
        let hp = rows
            .iter()
            .find(|r| r.name == "hp")
            .cloned()
            .unwrap_or_else(|| panic!("no hp"));
        // R: exp(0.0362556 * sd(hp)) and its interval
        assert!((hp.or - 12.0).abs() < 0.1, "{hp:?}");
        assert!(
            (hp.low - 1.108).abs() < 0.01 && (hp.high - 130.0).abs() < 1.0,
            "{hp:?}"
        );
        assert!(hp.per.starts_with("per 1 SD (68.56"), "{hp:?}");
        // the furthest from 1 first
        assert_eq!(rows.first().map(|r| r.name.as_str()), Some("wt"));
        c.per = Per::Unit;
        let unit = odds_rows(&f, &c, 2);
        let wt = unit
            .iter()
            .find(|r| r.name == "wt")
            .cloned()
            .unwrap_or_else(|| panic!("no wt"));
        assert_eq!(or_text(wt.or), "0.00031");
        assert_eq!(or_text(wt.low), "0.00000075");
        assert_eq!(or_text(wt.high), "0.13");
        c.per = Per::Step;
        c.steps = vec![0.5, 10.0];
        let step = odds_rows(&f, &c, 2);
        assert!(step
            .iter()
            .any(|r| r.name == "hp" && (r.or - 1.437).abs() < 0.01 && r.per == "per 10"));
        assert_eq!(odds_span(&odds_rows(&f, &choices(&f), 2)), (-6, 3));
        let text = odds_reading(&f, &c, 2);
        assert!(text.contains("the odds that am is manual"), "{text}");
        let sd = odds_reading(&f, &choices(&f), 2);
        assert!(
            sd.contains("More weight lowers the odds that am is manual"),
            "{sd}"
        );
        assert!(sd.contains("dividing them by about 2,700"), "{sd}");
        assert!(text.contains("cannot be compared"), "{text}");
        assert!(!odds_reading(&f, &choices(&f), 2).contains("cannot be compared"));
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
        let text = chance_reading(&f, "wt", 2);
        assert!(
            text.starts_with("As weight (1,000 lb) goes from 1.51 to 5.42, the chance that am is manual falls from"),
            "{text}"
        );
        assert!(
            text.contains("with horsepower held at its mean (147)."),
            "{text}"
        );
        let notes = chance_notes(&f, &[3.0, 150.0]);
        assert!(notes
            .iter()
            .any(|n| n.text.contains("51%") && n.text.contains("17% to 85%")));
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
            ["low (78)", "mean (147)", "high (215)"]
        );
        let text = levels_reading(&f, &c);
        assert!(
            text.starts_with(
                "With weight the same, more horsepower makes it more likely that am is manual."
            ),
            "{text}"
        );
        // R: predict(fit, data.frame(wt = mean(wt), hp = mean(hp)), type = "response")
        let t = levels_table(&f, &c).unwrap_or_default();
        assert_eq!(t.columns, ["low (78)", "mean (147)", "high (215)"]);
        assert_eq!(t.rows.len(), 3);
        assert_eq!(
            t.rows.get(1).and_then(|r| r.1.get(1)).map(String::as_str),
            Some("14%"),
            "{t:?}"
        );
        assert!(t.example_lead.starts_with("Worked example: where the 1% in the table comes from (the mean row, the low (78) column), for weight 3.22 and horsepower 78."), "{t:?}");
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
        assert_eq!(chart.key, "Horsepower");
        // more horsepower, a higher chance at the same weight
        let mid = |l: &ChanceLine| l.points.get(25).map_or(0.0, |p| p[1]);
        assert!(
            mid(&chart.lines[0]) < mid(&chart.lines[1])
                && mid(&chart.lines[1]) < mid(&chart.lines[2])
        );
        let text = levels_reading(&f, &c);
        assert!(text.contains("400 is beyond"), "{text}");
        c.by = "wt".into();
        assert_eq!(levels_chart(&f, &c), None);
    }

    #[test]
    fn calibration_reads_r_s_groups() {
        let f = cars();
        let chart = calibration_chart(&f).unwrap_or_default();
        assert_eq!(chart.dots.len(), 6);
        assert!(chart.diagonal);
        assert_eq!(chart.y_label, "Share that was manual");
        let text = calibration_reading(&f);
        assert!(
            text.contains("biggest miss is the group predicted at 43%"),
            "{text}"
        );
        assert!(text.contains("where 60% were manual (5 rows)"), "{text}");
        assert!(text.contains("one row moves a dot by up to 20%"), "{text}");
        assert!(
            text.contains("Its 95% interval, 23% to 88%, includes the predicted 43%"),
            "{text}"
        );
        assert_eq!(chart.bars.len(), 6);
        // the binned residuals: five groups, every miss inside its bounds
        let misses = misses_chart(&f).unwrap_or_default();
        assert_eq!((misses.dots.len(), misses.bounds.len()), (5, 5));
        assert!(misses.y_span.is_some_and(|(a, b)| a < 0.0 && b > 0.0));
        let text = misses_reading(&f);
        assert!(text.contains("put into 5 groups of about 6 rows"), "{text}");
        assert!(
            text.contains("Every group's average miss is inside its 95% bounds"),
            "{text}"
        );
        let mut off = f.clone();
        off.bins[2][1] = 0.3;
        let text = misses_reading(&off);
        assert!(
            text.contains("1 of 5 groups is outside the 95% bounds: the group predicted at 12% on average, where manual came 30 points more often than that."),
            "{text}"
        );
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
            ["Horsepower", "1.04", "2.04", ".041", "[1.00, 1.07]"]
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
            or.code
                .contains("\"hp\" = \"Horsepower\\nper 1 SD (68.56)\""),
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
        assert!(sources(Viz::Calibration).contains(&VAN_CALSTER));
    }
}
