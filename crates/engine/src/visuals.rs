//! P8.7.3: the Visualizations shelf of a linear model in Results. Under the
//! model checks, tiles show the tables and figures usually shown with this
//! kind of model, each drawn from the model's own numbers (R's, sent with the
//! summary, see [`rcraft_rproto::model`]): a coefficient plot, the predicted
//! outcome along one predictor with the others at their means, the residuals
//! against the fitted values, a table for a paper and a "what would it
//! predict?" panel with sliders. Each gives the R it adds to the Script
//! ([`rcraft_catalog::model_shelf`]); nothing here is run until the user
//! clicks Add to Results or a Save button. The words come from fixed rules,
//! no AI service.

use rcraft_catalog::model_checks::Fit;
use rcraft_catalog::model_shelf;
use rcraft_rcodegen::is_syntactic;

use crate::explain::{
    aliased_note, capital, codes_note, fixed, higher_lower, link_lead, manual, num, response_words,
    term_words, trimmed, unit, Elsewhere, LmFacts, ManualLink, Note, Part, Picture, TermFacts,
    Tone, UCLA_REGRESSION_OUTPUT,
};

/// One of the shelf's tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Viz {
    Coef,
    Predicted,
    Resid,
    Table,
    WhatIf,
    // a logistic model's tiles (P8.7o step 3, [`crate::logit_visuals`])
    OddsRatio,
    Chance,
    AtLevels,
    OddsTable,
    ChanceIf,
    // a Poisson model's tiles (P8.7o Poisson step 3, [`crate::poisson_visuals`])
    RateRatio,
    Count,
    CountAtLevels,
    RateTable,
    CountIf,
}

impl Viz {
    /// A linear model's tiles.
    pub const ALL: [Viz; 5] = [
        Viz::Coef,
        Viz::Predicted,
        Viz::Resid,
        Viz::Table,
        Viz::WhatIf,
    ];
    /// A logistic model's tiles.
    pub const LOGIT: [Viz; 5] = [
        Viz::OddsRatio,
        Viz::Chance,
        Viz::AtLevels,
        Viz::OddsTable,
        Viz::ChanceIf,
    ];
    /// A Poisson model's tiles.
    pub const POISSON: [Viz; 5] = [
        Viz::RateRatio,
        Viz::Count,
        Viz::CountAtLevels,
        Viz::RateTable,
        Viz::CountIf,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Viz::Coef => "Which things matter most",
            Viz::Predicted => "Predicted outcome",
            Viz::Resid => "How far off the predictions are",
            Viz::Table | Viz::OddsTable | Viz::RateTable => "Table for a paper",
            Viz::WhatIf | Viz::ChanceIf | Viz::CountIf => "What would it predict?",
            Viz::RateRatio => "Rate ratios",
            Viz::Count => "Expected count",
            Viz::CountAtLevels => "Count at chosen levels",
            Viz::OddsRatio => "Odds ratios",
            Viz::Chance => "Predicted chance",
            Viz::AtLevels => "Chance at chosen levels",
        }
    }

    /// The line under a tile's title.
    pub fn about(self) -> &'static str {
        match self {
            Viz::Coef => "Slopes on one scale, with likely ranges",
            Viz::Predicted => "Others held at their averages",
            Viz::Resid => "Checks the straight line",
            Viz::Table => "APA style, with stars",
            Viz::WhatIf => "Move a slider, read the outcome",
            Viz::OddsRatio => "Multiplies the odds, with likely ranges",
            Viz::Chance => "Others held at their averages",
            Viz::AtLevels => "A line per level of another thing in the model",
            Viz::OddsTable => "APA style, odds ratios",
            Viz::ChanceIf => "Move a slider, read the chance",
            Viz::RateRatio => "Multiplies the count, with likely ranges",
            Viz::Count => "Others held at their averages",
            Viz::CountAtLevels => "A line per level of another thing in the model",
            Viz::RateTable => "APA style, rate ratios",
            Viz::CountIf => "Move a slider, read the count",
        }
    }

    /// Whether a picture file can be saved (not a table or a prediction).
    pub fn is_plot(self) -> bool {
        matches!(
            self,
            Viz::Coef
                | Viz::Predicted
                | Viz::Resid
                | Viz::OddsRatio
                | Viz::Chance
                | Viz::AtLevels
                | Viz::RateRatio
                | Viz::Count
                | Viz::CountAtLevels
        )
    }

    /// Whether the tile is a logistic model's.
    pub fn is_logit(self) -> bool {
        Viz::LOGIT.contains(&self)
    }

    /// Whether the tile is a Poisson model's.
    pub fn is_poisson(self) -> bool {
        Viz::POISSON.contains(&self)
    }
}

/// The model the shelf's R works on.
pub fn fit_of(f: &LmFacts) -> Fit<'_> {
    Fit {
        object: &f.object,
        call: &f.call,
        data: &f.data,
    }
}

/// The outcome's name for a reader: its label, else R's name.
/// The outcome as a sentence holds it: a label starts in lower case.
pub fn outcome_in_words(f: &LmFacts) -> String {
    let out = outcome(f);
    let mut chars = out.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b))
            if a.is_uppercase() && !b.is_uppercase() && !f.response_label.is_empty() =>
        {
            a.to_lowercase().chain(out.chars().skip(1)).collect()
        }
        _ => out,
    }
}

pub fn outcome(f: &LmFacts) -> String {
    if f.response_label.is_empty() {
        f.response.clone()
    } else {
        f.response_label.clone()
    }
}

pub(crate) fn label_of(t: &TermFacts) -> String {
    if t.label.is_empty() {
        t.name.clone()
    } else {
        t.label.clone()
    }
}

/// Whether every slope is a plain numeric predictor with a standardized
/// slope (so the standardized plot and the table's β are R's too).
pub fn standardized_ok(f: &LmFacts) -> bool {
    f.slopes().next().is_some()
        && f.sd_y.is_some_and(|s| s > 0.0)
        && f.slopes().all(|t| t.beta.is_some() && t.sd.is_some())
        && f.terms.iter().any(TermFacts::is_intercept)
}

/// The plain numeric predictors a prediction can move: each has a mean, a
/// range in the data, and a name R can write in `data.frame()`. Empty unless
/// every slope is one, and R sent the covariance.
pub fn predictors(f: &LmFacts) -> Vec<&TermFacts> {
    let all: Vec<&TermFacts> = f
        .slopes()
        .filter(|t| {
            t.beta.is_some()
                && t.mean.is_some()
                && is_syntactic(&t.name)
                && f.range(&t.name).is_some()
        })
        .collect();
    let ok = !all.is_empty()
        && all.len() == f.slopes().count()
        && f.terms.iter().any(TermFacts::is_intercept)
        && !f.cov.is_empty()
        && f.sigma.is_some()
        && f.t_crit.is_some();
    if ok {
        all
    } else {
        Vec::new()
    }
}

/// The tiles this model gets: those the model's numbers can draw, and only
/// when R sent the model's object or call (the code needs one).
pub fn offered(f: &LmFacts) -> Vec<Viz> {
    // a zero-inflated model's figures are on its count part's table; the
    // zero part's table has none
    if f.is_zero_part() {
        return Vec::new();
    }
    if f.is_logistic() {
        return crate::logit_visuals::offered(f);
    }
    if f.is_count() {
        return crate::poisson_visuals::offered(f);
    }
    if fit_of(f).line().is_none() || f.slopes().next().is_none() {
        return Vec::new();
    }
    Viz::ALL
        .into_iter()
        .filter(|v| match v {
            Viz::Coef => true,
            Viz::Resid => !f.points.is_empty(),
            Viz::Table => standardized_ok(f),
            Viz::Predicted | Viz::WhatIf => !predictors(f).is_empty(),
            _ => false,
        })
        .collect()
}

/// The predictor the curve starts with: the one with the largest standardized
/// slope.
pub fn default_predictor(f: &LmFacts) -> Option<String> {
    predictors(f)
        .into_iter()
        .max_by(|a, b| {
            let (x, y) = (a.beta.unwrap_or(0.0).abs(), b.beta.unwrap_or(0.0).abs());
            x.total_cmp(&y)
        })
        .map(|t| t.name.clone())
}

// ---- the coefficient plot ----

/// One row of the coefficient plot.
#[derive(Clone, Debug, PartialEq)]
pub struct CoefRow {
    pub name: String,
    pub label: String,
    pub est: f64,
    pub low: f64,
    pub high: f64,
    /// The interval reaches zero: drawn faded.
    pub null: bool,
    /// What the term stands for (N1).
    pub part: Part,
}

/// Each slope with its 95% interval, the largest effect first. Standardized,
/// each is scaled by the predictor's SD over the outcome's.
pub fn coef_rows(f: &LmFacts, standardized: bool) -> Vec<CoefRow> {
    let standardized = standardized && standardized_ok(f);
    let mut rows: Vec<CoefRow> = f
        .slopes()
        .filter_map(|t| {
            let k = if standardized { t.sd? / f.sd_y? } else { 1.0 };
            let (est, low, high) = (t.estimate * k, t.low * k, t.high * k);
            (est.is_finite() && low.is_finite() && high.is_finite()).then(|| CoefRow {
                name: t.name.clone(),
                label: label_of(t),
                est,
                low,
                high,
                null: t.is_null(),
                part: t.part.clone(),
            })
        })
        .collect();
    rows.sort_by(|a, b| b.est.abs().total_cmp(&a.est.abs()));
    rows
}

pub(crate) fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A reading in plain words (P8.7p batch 3): the answer in one bold line,
/// two or three plain sentences with the numbers, how to read the figure,
/// the raw numbers on one gray line and a "Let's ask Rocky" scene with the
/// same numbers. Each is a general explanation filled in with the model's
/// numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plain {
    pub lead: String,
    pub text: String,
    /// How to read the figure, or empty.
    pub how: String,
    pub raw: String,
    pub rocky: String,
}

impl Plain {
    /// Every part, for a search in a test.
    pub fn all(&self) -> String {
        [&self.lead, &self.text, &self.how, &self.raw, &self.rocky]
            .iter()
            .filter(|s| !s.is_empty())
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The slopes on the gray line: "weight −0.52 [−0.79, −0.26] · ...", at
/// most six.
fn raw_rows(rows: &[CoefRow], places: usize) -> String {
    let mut parts: Vec<String> = rows
        .iter()
        .take(6)
        .map(|r| {
            format!(
                "{} {} [{}, {}]",
                r.label,
                num(r.est, places),
                num(r.low, places),
                num(r.high, places)
            )
        })
        .collect();
    if rows.len() > 6 {
        parts.push("…".into());
    }
    parts.join(" · ")
}

/// Reading the coefficient plot, in plain words.
pub fn coef_reading(f: &LmFacts, standardized: bool, places: usize) -> Plain {
    let standardized = standardized && standardized_ok(f);
    let rows = coef_rows(f, standardized);
    let y = response_words(f);
    if rows.is_empty() {
        return Plain::default();
    }
    let words = |r: &CoefRow| {
        f.slopes()
            .find(|t| t.name == r.name)
            .map_or_else(|| r.label.clone(), term_words)
    };
    let first = rows.iter().position(|r| !r.null);
    let lead = match first.and_then(|i| rows.get(i).map(|r| (i, r))) {
        None => format!("No clear link with {y} for anything in the model."),
        Some((0, r)) if standardized && rows.len() > 1 => format!(
            "{} matters most: more {}, {}.",
            capital(&words(r)),
            words(r),
            higher_lower(f, r.est < 0.0)
        ),
        Some((_, r)) => match f.slopes().find(|t| t.name == r.name) {
            Some(t) => link_lead(t, true, &higher_lower(f, r.est < 0.0)),
            None => format!("More {}, {}.", words(r), higher_lower(f, r.est < 0.0)),
        },
    };
    let mut said = Vec::new();
    if standardized {
        let ranked: Vec<String> = rows
            .iter()
            .filter(|r| !r.null)
            .take(2)
            .map(|r| format!("{} ({})", words(r), num(r.est, places)))
            .collect();
        match ranked.as_slice() {
            [] => {}
            [one] => said.push(format!(
                "The dots share one scale, so they can be compared: {one} moves {y} most."
            )),
            [a, b, ..] => said.push(format!(
                "The dots share one scale, so they can be compared: {a} moves {y} most, then {b}."
            )),
        }
    } else if let Some(r) = first.and_then(|i| rows.get(i)) {
        let t = f.slopes().find(|t| t.name == r.name);
        // a group reads against its base group, never "each 1 more" (N1)
        let step = match (&r.part, t.and_then(|t| unit(&t.label))) {
            (Part::Group { this, base }, _) => format!("{} compared with {base}", capital(this)),
            (Part::Other, _) => capital(&words(r)),
            (Part::Number, Some(u)) => format!("Each {u} more {}", words(r)),
            (Part::Number, None) => format!("Each 1 more {}", words(r)),
        };
        said.push(format!(
            "{step} goes with {} {}. The units differ from dot to dot, so the sizes can't be compared; pick Slopes on one scale to compare them.",
            num(r.est.abs(), places),
            higher_lower(f, r.est < 0.0)
        ));
    }
    let nulls: Vec<String> = rows.iter().filter(|r| r.null).map(&words).collect();
    if !nulls.is_empty() && first.is_some() {
        said.push(format!(
            "The line for {} crosses 0: no clear link.",
            and_list(&nulls)
        ));
    }
    let how = if rows.len() > 1 {
        "Each dot is with the other things in the model held the same. A faded dot's line crosses 0, so the data can't tell up from down.".to_string()
    } else {
        "A faded dot's line crosses 0, so the data can't tell up from down.".to_string()
    };
    let raw = format!(
        "{}, 95% intervals: {}",
        if standardized { "Standardized β" } else { "b" },
        raw_rows(&rows, places)
    );
    let held = rows.len() > 1;
    let rocky = match first.and_then(|i| rows.get(i)) {
        None => crate::rocky::no_link(),
        Some(r) if standardized => {
            // how many times as much as the next dot, one decimal
            let next = first
                .and_then(|i| rows.get(i + 1))
                .filter(|n| n.est != 0.0 && (r.est / n.est).is_finite())
                .map(|n| {
                    let times = (r.est / n.est).abs();
                    let said = if times < 1.05 {
                        "1".to_string()
                    } else {
                        trimmed(format!("{times:.1}"))
                    };
                    (said, n.est < 0.0)
                });
            crate::rocky::ruler(r.est < 0.0, next.as_ref().map(|(t, d)| (t.as_str(), *d)))
        }
        Some(r) => crate::rocky::slope(&num(r.est.abs(), places), r.est < 0.0, held),
    };
    Plain {
        lead,
        text: format!("{}{}{}", said.join(" "), codes_note(f), aliased_note(f))
            .trim()
            .to_string(),
        how,
        raw,
        rocky,
    }
}

// ---- predictions ----

/// The outcome the model predicts at one setting of the predictors.
#[derive(Clone, Debug, PartialEq)]
pub struct Prediction {
    pub fit: f64,
    /// The 95% interval of the average outcome at this setting.
    pub average: (f64, f64),
    /// The 95% interval of one new case at this setting.
    pub one: (f64, f64),
}

/// The predictors, as a slider needs them: each with its range and mean.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub name: String,
    pub label: String,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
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

/// The prediction at `values`, one for each predictor in [`settings`]' order.
pub fn predict(f: &LmFacts, values: &[f64]) -> Option<Prediction> {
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
    let mut fit = 0.0;
    let mut var = 0.0;
    for a in &f.terms {
        let xa = x(&a.name)?;
        fit += a.estimate * xa;
        for b in &f.terms {
            var += xa * x(&b.name)? * f.covariance(&a.name, &b.name)?;
        }
    }
    let (sigma, t) = (f.sigma?, f.t_crit?);
    if !(fit.is_finite() && var.is_finite()) || var < -1e-9 {
        return None;
    }
    let var = var.max(0.0);
    let (se_average, se_one) = (var.sqrt(), (var + sigma * sigma).sqrt());
    Some(Prediction {
        fit,
        average: (fit - t * se_average, fit + t * se_average),
        one: (fit - t * se_one, fit + t * se_one),
    })
}

/// The curve along `var`, the others at their means: x, the fit and the
/// edges of the 95% interval of the average.
pub fn curve(f: &LmFacts, var: &str) -> Option<Vec<[f64; 4]>> {
    let set = settings(f);
    let i = set.iter().position(|s| s.name == var)?;
    let at = set.get(i)?;
    let steps = model_shelf::CURVE_POINTS;
    let mut out = Vec::with_capacity(steps);
    for k in 0..steps {
        let x = at.min + (at.max - at.min) * k as f64 / (steps - 1) as f64;
        let values: Vec<f64> = set
            .iter()
            .enumerate()
            .map(|(j, s)| if j == i { x } else { s.mean })
            .collect();
        let p = predict(f, &values)?;
        out.push([x, p.fit, p.average.0, p.average.1]);
    }
    Some(out)
}

/// The picture of the curve with its band.
pub fn curve_picture(f: &LmFacts, var: &str) -> Option<Picture> {
    let rows = curve(f, var)?;
    let set = settings(f);
    let at = set.iter().find(|s| s.name == var)?;
    Some(Picture {
        curve: rows.iter().map(|r| [r[0], r[1]]).collect(),
        band: rows.iter().map(|r| [r[0], r[2], r[3]]).collect(),
        x_label: at.label.clone(),
        y_label: outcome(f),
        ..Picture::default()
    })
}

/// Reading the predicted curve.
pub fn curve_reading(f: &LmFacts, var: &str, places: usize) -> Plain {
    let (Some(rows), Some(at)) = (
        curve(f, var),
        settings(f).into_iter().find(|s| s.name == var),
    ) else {
        return Plain::default();
    };
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Plain::default();
    };
    let Some(t) = f.slopes().find(|t| t.name == var) else {
        return Plain::default();
    };
    let (x, y) = (term_words(t), response_words(f));
    let down = last[1] < first[1];
    let lead = if t.is_null() {
        format!("No clear link between {x} and {y}.")
    } else {
        format!("More {x}, {}.", higher_lower(f, down))
    };
    let (from, to) = (num(first[1], places), num(last[1], places));
    let others = settings(f).len() > 1;
    let text = format!(
        "As {x} goes from {} to {}, the predicted {y} goes from {from} to {to}{}. The band shows how sure the line is; a single row can land well outside it.",
        num(at.min, places),
        num(at.max, places),
        if others {
            ", with the others held at their averages"
        } else {
            ""
        },
    );
    let raw = format!(
        "95% interval of the average: {} to {} at {}; {} to {} at {}",
        num(first[2], places),
        num(first[3], places),
        num(at.min, places),
        num(last[2], places),
        num(last[3], places),
        num(at.max, places)
    );
    let rocky = if t.is_null() {
        crate::rocky::no_link()
    } else {
        crate::rocky::slide(&from, &to, down)
    };
    Plain {
        lead,
        text,
        how: "The line is the model's prediction at each value; the shaded band shows how sure the line is. The “What would it predict?” tile shows how far one single case can land.".into(),
        raw,
        rocky,
    }
}

/// Notes under the sliders: whether the settings are inside the data.
pub fn what_if_notes(f: &LmFacts, values: &[f64]) -> Vec<Note> {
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
                "{} {} beyond the values measured, so this is a guess from the straight line.",
                and_list(&outside),
                if outside.len() == 1 { "is" } else { "are" }
            ),
        }]
    }
}

/// Reading the prediction at the sliders' settings.
pub fn what_if_reading(f: &LmFacts, values: &[f64], places: usize) -> Option<Plain> {
    let p = predict(f, values)?;
    let n = |x: f64| num(x, places);
    let y = response_words(f);
    Some(Plain {
        lead: format!("A case like this: about {} {y}.", n(p.fit)),
        text: format!(
            "The average for cases like this is likely between {} and {}. A single case could land anywhere from {} to {}.",
            n(p.average.0),
            n(p.average.1),
            n(p.one.0),
            n(p.one.1)
        ),
        how: String::new(),
        raw: format!(
            "95% interval of the average: {} to {} · 95% prediction interval for one case: {} to {}",
            num(p.average.0, places + 1),
            num(p.average.1, places + 1),
            num(p.one.0, places + 1),
            num(p.one.1, places + 1)
        ),
        rocky: crate::rocky::call(
            &n(p.fit),
            (&n(p.average.0), &n(p.average.1)),
            (&n(p.one.0), &n(p.one.1)),
        ),
    })
}

// ---- the table for a paper ----

/// The table as it is written in a paper.
#[derive(Clone, Debug, PartialEq)]
pub struct Apa {
    pub header: Vec<&'static str>,
    /// One cell for each column of the header.
    pub rows: Vec<Vec<String>>,
    pub note: String,
}

/// APA's stars: * p < .05, ** p < .01, *** p < .001.
fn apa_stars(p: f64) -> &'static str {
    if p < 0.001 {
        "***"
    } else if p < 0.01 {
        "**"
    } else if p < 0.05 {
        "*"
    } else {
        ""
    }
}

/// A number with its leading zero dropped, as APA writes a β or an R².
pub(crate) fn no_lead(text: String) -> String {
    if let Some(rest) = text.strip_prefix("−0.") {
        format!("−.{rest}")
    } else if let Some(rest) = text.strip_prefix("0.") {
        format!(".{rest}")
    } else {
        text
    }
}

/// The table: b with stars, SE and β for each slope, and its note.
pub fn apa(f: &LmFacts) -> Option<Apa> {
    if !standardized_ok(f) {
        return None;
    }
    let rows = f
        .slopes()
        .map(|t| {
            vec![
                label_of(t),
                format!("{}{}", fixed(t.estimate, 2), apa_stars(t.p)),
                fixed(t.se, 2),
                no_lead(fixed(t.beta.unwrap_or(0.0), 2)),
            ]
        })
        .collect();
    let mut note = format!("Note. N = {}.", num(f.n?, 0));
    if let Some(r2) = f.r2 {
        note.push_str(&format!(" R² = {}.", no_lead(fixed(r2, 2))));
    }
    note.push_str(" * p < .05. ** p < .01. *** p < .001.");
    Some(Apa {
        header: vec!["Predictor", "b", "SE", "β"],
        rows,
        note,
    })
}

impl Apa {
    /// The table as tab-separated lines, which paste as cells into Word.
    pub fn text(&self) -> String {
        let mut out = String::from("Table 1\n");
        out.push_str(&self.header.join("\t"));
        out.push('\n');
        for row in &self.rows {
            out.push_str(&row.join("\t"));
            out.push('\n');
        }
        out.push_str(&self.note);
        out.push('\n');
        out
    }
}

// ---- the R each tile adds ----

/// The R a tile adds, with the picture's drawing alone as `body` when it can
/// be saved. `standardized` and `var` are the tile's choices; `values` the
/// sliders'.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Code {
    pub code: String,
    /// The R that draws a picture, to run onto a file, for the plots.
    pub body: Option<String>,
}

/// Each slope's name and the words the table shows for it.
fn table_labels(f: &LmFacts) -> Vec<(&str, String)> {
    f.slopes().map(|t| (t.name.as_str(), label_of(t))).collect()
}

/// The R that writes the table for a paper to a `csv` or `docx` file, in two
/// halves with the file's path (an R string) between them: the path is not
/// known until the file is chosen. See [`model_shelf::apa_file`].
pub fn table_file(f: &LmFacts, ext: &str) -> Option<(String, String)> {
    if !standardized_ok(f) {
        return None;
    }
    let labels = table_labels(f);
    let labels: Vec<(&str, &str)> = labels.iter().map(|(n, l)| (*n, l.as_str())).collect();
    model_shelf::apa_file_parts(fit_of(f), &labels, ext)
}

/// The terms R dropped as redundant, which `predict()` still asks for
/// (sweep 2026-12-15, N3).
fn dropped(f: &LmFacts) -> Vec<&str> {
    f.aliased.iter().map(String::as_str).collect()
}

pub fn code(f: &LmFacts, viz: Viz, standardized: bool, var: &str, values: &[f64]) -> Option<Code> {
    let fit = fit_of(f);
    let out = outcome(f);
    let body = match viz {
        Viz::Coef => model_shelf::coef_plot(fit, standardized && standardized_ok(f), &out)?,
        Viz::Predicted => {
            let others: Vec<&str> = predictors(f)
                .into_iter()
                .map(|t| t.name.as_str())
                .filter(|n| *n != var)
                .collect();
            model_shelf::predicted_plot_dropped(fit, var, &others, &dropped(f), &out)?
        }
        Viz::Resid => model_shelf::residuals_plot(fit)?,
        Viz::Table => {
            let labels = table_labels(f);
            let labels: Vec<(&str, &str)> = labels.iter().map(|(n, l)| (*n, l.as_str())).collect();
            return Some(Code {
                code: model_shelf::apa_table(fit, &labels)?,
                body: None,
            });
        }
        Viz::WhatIf => {
            let set = settings(f);
            if set.len() != values.len() {
                return None;
            }
            let pairs: Vec<(&str, f64)> = set
                .iter()
                .map(|s| s.name.as_str())
                .zip(values.iter().copied())
                .collect();
            return Some(Code {
                code: model_shelf::what_if_dropped(fit, &pairs, &dropped(f))?,
                body: None,
            });
        }
        // a logistic model's tiles have their own choices
        _ => return None,
    };
    Some(Code {
        code: body.clone(),
        body: Some(body),
    })
}

// ---- the residuals' picture ----

/// The residuals against the fitted values, the cases that pull the line
/// named.
pub fn residuals_picture(f: &LmFacts) -> Option<Picture> {
    let points: Vec<[f64; 2]> = f.points.iter().map(|p| [p.fitted, p.resid]).collect();
    if points.is_empty() {
        return None;
    }
    let marked = f
        .cases
        .iter()
        .filter_map(|c| {
            let p = f.points.iter().find(|p| Some(p.row) == c.index)?;
            Some(([p.fitted, p.resid], c.row.clone()))
        })
        .collect();
    Some(Picture {
        points,
        marked,
        level: Some((0.0, "0".into())),
        curve: f.smooth.clone(),
        x_label: "What the model predicts".into(),
        y_label: "How far off, in typical misses".into(),
        ..Picture::default()
    })
}

/// Reading the residuals' picture: a general guide, with the cases Model
/// checks marks.
pub fn residuals_reading(f: &LmFacts) -> Plain {
    let names: Vec<String> = f.cases.iter().take(4).map(|c| c.row.clone()).collect();
    let mut text = String::from(
        "A bend in the curve means a straight line misses a curve. A funnel means the misses grow or shrink as the predictions change.",
    );
    if !names.is_empty() {
        text.push_str(&format!(
            " Marked: {}, the {} that pull the line most.",
            and_list(&names),
            if names.len() == 1 { "case" } else { "cases" }
        ));
    }
    let rows =
        f.n.map_or_else(|| num(f.points.len() as f64, 0), |n| num(n, 0));
    Plain {
        lead: "Look for an even cloud around 0.".into(),
        text,
        how: "Each point is one row: across, what the model predicts; up, how far the real value lands from it. The curve follows the middle of the points; it should stay near 0.".into(),
        raw: format!("Standardized residuals against fitted values · {rows} rows · lowess smooth"),
        rocky: crate::rocky::cloud(names.len()),
    }
}

// ---- the words round each tile ----

pub const GELMAN_PASARICA: &str = "Gelman, A., Pasarica, C., & Dodhia, R. (2002). Let’s practice what we preach: Turning tables into graphs. The American Statistician, 56(2), 121–130.";
pub const KASTELLEC: &str = "Kastellec, J. P., & Leoni, E. L. (2007). Using graphs instead of tables in political science. Perspectives on Politics, 5(4), 755–771.";
pub const APA_MANUAL: &str = "American Psychological Association. (2020). Publication Manual of the American Psychological Association (7th ed.).";
pub const GELMAN_HILL: &str = "Gelman, A., & Hill, J. (2007). Data Analysis Using Regression and Multilevel/Hierarchical Models. Cambridge University Press.";

/// Why a tile is drawn, with the references.
pub fn sources(viz: Viz) -> Vec<&'static str> {
    match viz {
        Viz::Coef => vec![GELMAN_PASARICA, KASTELLEC],
        Viz::Predicted | Viz::WhatIf => vec![GELMAN_HILL],
        Viz::Resid => vec![crate::explain::FOX, GELMAN_HILL],
        Viz::Table => vec![APA_MANUAL, GELMAN_PASARICA],
        _ if viz.is_poisson() => crate::poisson_visuals::sources(viz),
        _ => crate::logit_visuals::sources(viz),
    }
}

/// Where the manual and the UCLA pages say more.
pub fn read_more() -> ManualLink {
    manual("Visualizations")
}

pub const ELSEWHERE: Elsewhere = Elsewhere {
    url: UCLA_REGRESSION_OUTPUT,
    label: "UCLA statistics pages › regression output, annotated",
};

/// What a tile cannot be drawn without, for the line under the shelf when
/// the shelf is empty.
pub fn why_none(f: &LmFacts) -> &'static str {
    if f.is_zero_part() {
        return "The figures for a zero-inflated model are on its count part's table.";
    }
    if f.is_zeroinfl() {
        return "The shelf is for a zero-inflated model without weights, whose fit RCraft could find again, and whose zero part has an intercept and only predictors the count part has.";
    }
    if fit_of(f).line().is_none() && (f.is_logistic() || f.is_count()) {
        "The shelf needs the model saved as an object, as in fit <- glm(...) then summary(fit)."
    } else if f.is_negbin() && f.counts.is_none() {
        "The shelf is for a negative binomial model without weights, whose fit RCraft could find again."
    } else if f.is_poisson() && f.counts.is_none() {
        "The shelf is for a Poisson model without weights, whose fit RCraft could find again."
    } else if fit_of(f).line().is_none() {
        "The shelf needs the model saved as an object, as in fit <- lm(...) then summary(fit)."
    } else {
        "No figure can be drawn from this model."
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::parse_lm;

    /// R 4.4.3's numbers for `lm(mpg ~ wt + hp + drat, data = mtcars)`.
    fn mtcars() -> LmFacts {
        parse_lm(include_str!("../tests/mtcars_model.txt")).unwrap_or_default()
    }

    #[test]
    fn the_shelf_offers_what_the_model_can_draw() {
        let f = mtcars();
        assert_eq!(offered(&f), Viz::ALL.to_vec());
        // no object or call: no shelf
        let bare = LmFacts {
            object: String::new(),
            call: String::new(),
            ..f.clone()
        };
        assert!(offered(&bare).is_empty());
        assert!(why_none(&bare).contains("saved as an object"));
        // no covariance: no prediction tiles
        let no_cov = LmFacts {
            cov: Vec::new(),
            ..f.clone()
        };
        let tiles = offered(&no_cov);
        assert!(!tiles.contains(&Viz::WhatIf) && !tiles.contains(&Viz::Predicted));
        assert!(tiles.contains(&Viz::Coef));
        // a factor predictor (no standardized slope): no table
        let mut factor = f;
        if let Some(t) = factor.terms.iter_mut().find(|t| t.name == "hp") {
            t.beta = None;
        }
        assert!(!offered(&factor).contains(&Viz::Table));
        assert!(offered(&factor).contains(&Viz::Coef));
    }

    #[test]
    fn the_coefficient_plot_orders_by_effect_and_fades_the_null() {
        let f = mtcars();
        let rows = coef_rows(&f, true);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["wt", "hp", "drat"]);
        let wt = rows.first().cloned().unwrap_or_else(|| panic!("no row"));
        assert!((wt.est + 0.524).abs() < 1e-3, "{wt:?}");
        assert!((wt.low + 0.789).abs() < 1e-2 && (wt.high + 0.259).abs() < 1e-2);
        assert!(rows.last().is_some_and(|r| r.null));
        // own units keep R's estimates
        let own = coef_rows(&f, false);
        assert!(own
            .first()
            .is_some_and(|r| r.name == "hp" || r.name == "wt"));
        assert!(own
            .iter()
            .any(|r| r.name == "wt" && (r.est + 3.228).abs() < 1e-3));
        let p = coef_reading(&f, true, 2);
        assert_eq!(
            p.lead,
            "Weight matters most: more weight, fewer miles per gallon."
        );
        let text = p.all();
        assert!(
            text.contains("The line for drat crosses 0: no clear link."),
            "{text}"
        );
        assert!(p.how.contains("faded"), "{text}");
        assert!(
            p.raw.starts_with("Standardized β, 95% intervals: "),
            "{text}"
        );
        assert!(
            p.rocky.starts_with("Mickey sizes up all of Rocky's habits with one ruler: nights out with Paulie matter most, about "),
            "{text}"
        );
        assert!(coef_reading(&f, false, 2)
            .text
            .contains("can't be compared"));
    }

    #[test]
    fn a_prediction_uses_the_coefficients_and_their_covariance() {
        let f = mtcars();
        let set = settings(&f);
        assert_eq!(set.len(), 3);
        // at the means the average's interval is the narrowest
        let at_means: Vec<f64> = set.iter().map(|s| s.mean).collect();
        let p = predict(&f, &at_means).unwrap_or_else(|| panic!("no prediction"));
        assert!((p.fit - 20.0906).abs() < 1e-3, "{p:?}");
        // the pictures' numbers, as R's predict() gives them
        let q = predict(&f, &[3.0, 150.0, 3.6]).unwrap_or_else(|| panic!("no prediction"));
        assert!((q.fit - 20.69069).abs() < 1e-4, "{q:?}");
        assert!((q.average.0 - 19.68625).abs() < 1e-4 && (q.average.1 - 21.69513).abs() < 1e-4);
        assert!((q.one.0 - 15.34889).abs() < 1e-4 && (q.one.1 - 26.03248).abs() < 1e-4);
        let wide = predict(&f, &[5.0, 300.0, 3.0]).unwrap_or_else(|| panic!("no prediction"));
        assert!(wide.average.1 - wide.average.0 > p.average.1 - p.average.0);
        // one case varies more than the average of cases
        assert!(p.one.1 - p.one.0 > p.average.1 - p.average.0);
        assert_eq!(predict(&f, &[1.0]), None);
        assert_eq!(predict(&f, &[f64::NAN, 1.0, 1.0]), None);
        let c = curve(&f, "wt").unwrap_or_default();
        assert_eq!(c.len(), model_shelf::CURVE_POINTS);
        assert!(c.first().is_some_and(|r| r[1] > r[0] || r[1] > 20.0));
        assert!(curve(&f, "nope").is_none());
        assert_eq!(default_predictor(&f).as_deref(), Some("wt"));
        let notes = what_if_notes(&f, &[3.0, 150.0, 3.6]);
        assert!(notes.iter().any(|n| n.tone == Tone::Good));
        let read = what_if_reading(&f, &[3.0, 150.0, 3.6], 1).unwrap_or_default();
        assert_eq!(read.lead, "A case like this: about 20.7 miles per gallon.");
        assert!(
            read.text.contains("between 19.7 and 21.7"),
            "{}",
            read.all()
        );
        assert!(read.text.contains("15.3 to 26.0"), "{}", read.all());
        assert!(read.rocky.contains("20.7"), "{}", read.rocky);
        let notes = what_if_notes(&f, &[9.0, 150.0, 3.6]);
        assert!(notes
            .iter()
            .any(|n| n.tone == Tone::Warn && n.text.contains("Weight (1,000 lb) is beyond")));
    }

    #[test]
    fn the_table_for_a_paper_is_written_as_apa_writes_it() {
        let f = mtcars();
        let t = apa(&f).unwrap_or_else(|| panic!("no table"));
        assert_eq!(t.rows.first().map(|r| r[1].as_str()), Some("−3.23***"));
        assert_eq!(t.rows.get(1).map(|r| r[3].as_str()), Some("−.37"));
        assert_eq!(t.rows.get(2).map(|r| r[3].as_str()), Some(".14"));
        assert_eq!(
            t.note,
            "Note. N = 32. R² = .84. * p < .05. ** p < .01. *** p < .001."
        );
        assert!(t.text().starts_with("Table 1\nPredictor\tb\tSE\tβ\n"));
    }

    #[test]
    fn each_tile_has_its_code_and_the_plots_a_body_to_save() {
        let f = mtcars();
        let coef = code(&f, Viz::Coef, true, "wt", &[]).unwrap_or_default();
        assert!(coef.body.is_some() && coef.code.contains("dotchart"));
        let pred = code(&f, Viz::Predicted, true, "wt", &[]).unwrap_or_default();
        assert!(pred.code.contains("hp = mean(mf$hp)") && !pred.code.contains("wt = mean"));
        let table = code(&f, Viz::Table, true, "", &[]).unwrap_or_default();
        assert!(table.body.is_none() && table.code.contains("Table 1"));
        let what = code(&f, Viz::WhatIf, true, "", &[3.0, 150.0, 3.6]).unwrap_or_default();
        assert!(what
            .code
            .contains("new <- data.frame(wt = 3, hp = 150, drat = 3.6)"));
        assert_eq!(code(&f, Viz::WhatIf, true, "", &[3.0]), None);
        for v in Viz::ALL {
            assert_eq!(
                v.is_plot(),
                code(&f, v, true, "wt", &[3.0, 150.0, 3.6])
                    .and_then(|c| c.body)
                    .is_some()
            );
        }
    }

    #[test]
    fn the_residuals_picture_names_the_cases_that_pull() {
        let mut f = mtcars();
        f.points = vec![
            rcraft_rproto::model::Point {
                row: 17,
                fitted: 12.0,
                resid: 2.2,
                cooks: Some(0.3),
            },
            rcraft_rproto::model::Point {
                row: 1,
                fitted: 20.0,
                resid: 0.1,
                cooks: None,
            },
        ];
        if let Some(c) = f.cases.first_mut() {
            c.index = Some(17);
        }
        let pic = residuals_picture(&f).unwrap_or_default();
        assert_eq!(pic.points.len(), 2);
        assert_eq!(pic.marked.len(), 1);
        let read = residuals_reading(&f);
        assert_eq!(read.lead, "Look for an even cloud around 0.");
        assert!(read.text.contains("Chrysler Imperial"), "{}", read.all());
        assert!(read.rocky.contains("far from the rest"), "{}", read.rocky);
        f.points.clear();
        assert!(residuals_picture(&f).is_none());
    }
}
