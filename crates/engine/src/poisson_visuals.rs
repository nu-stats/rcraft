//! P8.7o Poisson step 3: the Visualizations shelf of a Poisson model in
//! Results, the counterpart of [`crate::logit_visuals`] for `glm(..., family =
//! poisson)` with the log link. A negative binomial model (`MASS::glm.nb`, log
//! link; P8.7o negative binomial step 3) has the same five tiles: its
//! expected counts and rate ratios are worked the same way, and only the
//! range a single case may show (`qnbinom` with theta, not `qpois`), the
//! table's note (theta) and the words differ. Five tiles, each drawn from the model's own
//! numbers (R's, sent with the summary, see [`rcraft_rproto::model`]): the
//! rate ratios per a step the reader picks, the expected count along one
//! predictor (with the counts seen as dots when there are few rows), the
//! expected count at chosen levels of a second predictor, a table for a
//! paper and a "what would it predict?" panel. Every interval is a Wald 95%
//! interval worked on the log scale and turned into rate ratios or counts at
//! the end, as `predict(..., type = "link", se.fit = TRUE)` gives it; a
//! single case's range is a Poisson interval (`qpois`) from the expected
//! count, which assumes the model's spread. A model with an offset has the
//! offset fixed at its median in the rows used, and the pictures say so.
//! Each tile gives the R it adds to the Script
//! ([`rcraft_catalog::poisson_shelf`]). The words are general explanations
//! filled in with the model's numbers by fixed rules; no AI service. They
//! show what the model gives and judge nothing for the reader.

use rcraft_catalog::logit_shelf::Scale;
use rcraft_catalog::model_shelf::CURVE_POINTS;
use rcraft_catalog::{poisson_shelf, zeroinfl_shelf};

use crate::explain::{
    capital, codes_note, fixed, link_lead, num, trimmed, whole, Elsewhere, LmFacts, ManualLink,
    Note, Tone, ASA,
};
use crate::logit_visuals::{self as lv, ChanceLine, Choices, Levels, LevelsTable, Per};

/// How many predictors a reading names before it points to the figure.
const MAX_SAID: usize = 3;
use crate::poisson::{self, count_or_rate, count_quantity, CAMERON, HILBE};
use crate::visuals::{
    and_list, fit_of, label_of, Apa, Code, Plain, Setting, Viz, APA_MANUAL, GELMAN_HILL,
    GELMAN_PASARICA, KASTELLEC,
};

/// The controls as a reader first wants them: as for a logistic model, the
/// rate ratios per a round step.
pub fn choices(f: &LmFacts) -> Choices {
    lv::choices(f)
}

/// The plain numeric predictors an expected count can move.
pub fn settings(f: &LmFacts) -> Vec<Setting> {
    if f.is_zeroinfl() && !zero_part_fits(f) {
        return Vec::new();
    }
    lv::settings(f)
}

/// Whether a zero-inflated model's expected count can be worked: R sent the
/// zero part's terms and the joint covariance, and the zero part has only
/// the intercept and predictors the count part has too, so one setting of
/// the sliders fills both.
pub fn zero_part_fits(f: &LmFacts) -> bool {
    let names: Vec<&str> = lv::predictors(f).iter().map(|t| t.name.as_str()).collect();
    f.is_zeroinfl()
        && !f.zero_terms.is_empty()
        && f.jcov.len() == f.terms.len() + f.zero_terms.len()
        && f.zero_terms
            .iter()
            .all(|t| t.is_intercept() || names.contains(&t.name.as_str()))
}

/// The tiles this model gets: those its numbers can draw, and only for an
/// unweighted model whose fit R found (the counts are sent then) and, with an
/// offset, whose offset R measured.
pub fn offered(f: &LmFacts) -> Vec<Viz> {
    if fit_of(f).line().is_none() || f.slopes().next().is_none() || f.counts.is_none() {
        return Vec::new();
    }
    let movable = settings(f).len();
    Viz::POISSON
        .into_iter()
        .filter(|v| match v {
            Viz::RateRatio | Viz::RateTable => true,
            Viz::Count | Viz::CountIf => movable > 0,
            Viz::CountAtLevels => movable > 1,
            _ => false,
        })
        .collect()
}

/// Why a tile is not on the shelf, one line each, for under the tiles.
pub fn gate_notes(f: &LmFacts) -> Vec<String> {
    let mut out = Vec::new();
    let shown = offered(f);
    if shown.is_empty() {
        return out;
    }
    let movable = settings(f).len();
    if f.is_zeroinfl() && !zero_part_fits(f) {
        out.push(
            "Expected count, Count at chosen levels and What would it predict? are on hold for this model: they need the zero part to use only predictors the count part has, and every predictor to be a plain number."
                .to_string(),
        );
    } else if movable == 0 {
        out.push(
            "Expected count, Count at chosen levels and What would it predict? are on hold for this model: they need every predictor to be a plain number, and a factor, or a term such as log(x), is not drawn yet."
                .to_string(),
        );
    } else if !shown.contains(&Viz::CountAtLevels) {
        out.push("Count at chosen levels needs two predictors.".to_string());
    }
    out
}

// ---- words ----

/// What the shelf draws, in a sentence: "expected number of carburetors", or,
/// for a model with an offset, a rate: "expected rate of carb per unit of
/// days" (the owner, 2026-12-12: with an exposure the model describes rates,
/// not the number of events).
fn what(f: &LmFacts) -> String {
    let base = count_quantity(f);
    if f.offset.is_empty() {
        return base;
    }
    let rate = poisson::rate_quantity(f);
    match poisson::exposure(f) {
        Some(e) => format!("{rate} per unit of {e}"),
        None => format!("{rate} for one unit of exposure (the offset set to 0)"),
    }
}

/// ", with horsepower held at its mean (147)": the others held at their means.
fn held(f: &LmFacts, set: &[Setting], moving: &[&str]) -> String {
    lv::held_at_means(f, set, moving)
}

/// The y axis of a picture: "Expected number of carburetors", or, with an
/// offset, "Expected rate of carb per unit of days".
pub fn count_label(f: &LmFacts) -> String {
    capital(&what(f))
}

/// For a model with an offset: the sentence that says what a rate is here,
/// for under a picture; empty without one.
fn rate_words(f: &LmFacts) -> String {
    if f.offset.is_empty() {
        return String::new();
    }
    match poisson::exposure(f) {
        Some(e) => format!(
            " The model has an offset, {}, so it describes rates: the expected count for each unit of {e}, not the number of events in a case's own {e}.",
            f.offset
        ),
        None => format!(
            " The model has an offset, {}, so it describes rates: the expected count with the offset set to 0, one unit of exposure, not the number of events in a case's own exposure.",
            f.offset
        ),
    }
}

/// A count as the pictures write it: a whole number with separators from
/// 100, one decimal from 10, two significant digits below.
pub fn count_text(x: f64) -> String {
    if !x.is_finite() {
        "NA".into()
    } else if x >= 100.0 {
        whole(x)
    } else if x >= 10.0 {
        format!("{x:.1}")
    } else {
        num(x, 2)
    }
}

/// A range of single counts: "0 to 6".
fn range_text(r: (u64, u64)) -> String {
    format!("{} to {}", whole(r.0 as f64), whole(r.1 as f64))
}

/// A rate ratio as the table writes it: `places` decimals from 1 up, and two
/// significant digits (at least `places` decimals) below. R's table code uses
/// the same rule ([`poisson_shelf`]).
pub fn ratio_text(x: f64, places: usize) -> String {
    if !(x.is_finite() && x > 0.0) {
        return "NA".into();
    }
    let shown = if x >= 1.0 {
        places
    } else {
        let d = 1.0 - x.log10().floor();
        if d.is_finite() {
            (d as usize).clamp(places, 12)
        } else {
            12
        }
    };
    format!("{x:.shown$}")
}

/// The decimals of the table's rate ratios: three when any slope's is within
/// a tenth of 1, else two.
pub fn ratio_places(f: &LmFacts) -> usize {
    if f.slopes().any(|t| (t.estimate.exp() - 1.0).abs() < 0.1) {
        3
    } else {
        2
    }
}

// ---- the rate ratios ----

/// Reading the rate-ratio plot, in plain words: the answer first, the
/// changes in words, how to read the picture, the rate ratios on one gray
/// line and a Rocky scene.
pub fn rate_reading(f: &LmFacts, c: &Choices, places: usize) -> Plain {
    let rows = lv::odds_rows(f, c, places);
    if rows.is_empty() {
        return Plain::default();
    }
    let what = what(f);
    let per_sd = matches!(c.per, Per::Round | Per::Sd) && lv::sd_ok(f);
    // the predictor that matters most, per a typical change (the dots may be
    // drawn at round steps of different sizes)
    let top = per_sd
        .then(|| {
            f.slopes()
                .max_by(|a, b| lv::sd_effect(a).total_cmp(&lv::sd_effect(b)))
                .map(|t| t.name.clone())
        })
        .flatten();
    // the clear rows, the one that matters most first
    let mut clear: Vec<&lv::OddsRow> = rows.iter().filter(|r| !r.null).collect();
    if let Some(i) = clear.iter().position(|r| Some(&r.name) == top.as_ref()) {
        let r = clear.remove(i);
        clear.insert(0, r);
    }
    let first = clear.first().copied();
    let amount = |r: &lv::OddsRow| if r.or < 1.0 { "a lower" } else { "a higher" };
    let lead = match first {
        None => format!("No clear link with the {what} for anything in the model."),
        Some(r) if Some(&r.name) == top.as_ref() && rows.len() > 1 => format!(
            "{} matters most: more {}, {} {what}.",
            lv::upper_first(&lv::plain_name(&r.label)),
            lv::plain_name(&r.label),
            amount(r)
        ),
        Some(r) => match f.term(&r.name) {
            Some(t) => link_lead(t, true, &format!("{} {what}", amount(r))),
            None => format!("More {}, {} {what}.", lv::plain_name(&r.label), amount(r)),
        },
    };
    let mut said: Vec<String> = clear
        .iter()
        .take(MAX_SAID)
        .enumerate()
        .map(|(i, r)| {
            let (each, change) = (lv::each_more(r), lv::ratio_change(r.or, "count"));
            if i == 0 {
                format!(
                    "For the {what}, {} goes with {change}.",
                    lv::lower_first(&each)
                )
            } else {
                format!("{each} goes with {change}.")
            }
        })
        .collect();
    let nulls: Vec<String> = rows
        .iter()
        .filter(|r| r.null)
        .map(|r| lv::plain_name(&r.label))
        .collect();
    if !nulls.is_empty() && first.is_some() {
        said.push(format!(
            "The line for {} crosses \"same\": no clear link.",
            and_list(&nulls)
        ));
    } else if clear.len() > MAX_SAID {
        said.push("The rest are in the figure.".into());
    }
    let mut text = said.join(" ");
    text.push_str(&rate_words(f));
    text.push_str(&codes_note(f));
    text.push_str(&crate::explain::aliased_note(f));
    text.push_str(&crate::explain::unpinned_note(f));
    let noun = count_or_rate(f);
    let mut how = format!(
        "Right of \"same\" the expected {noun} goes up; left of it, down. A faded dot's line crosses \"same\", so the data can't tell up from down. A ratio multiplies the count, so the same ratio is a bigger change in a bigger count.",
    );
    if f.is_zeroinfl() {
        how.push_str(" These rate ratios are for the count part: they compare cases that can have counts. What moves the chance of an always-zero case is in the zero part's table, as odds ratios.");
    }
    if rows.len() > 1 {
        how.push_str(" Each is with the other things in the model held the same.");
    }
    if per_sd && c.per == Per::Round && rows.len() > 1 {
        how.push_str(" Each dot is for a round step that's easy to picture; which matters most is judged by a typical change in each.");
    } else if !per_sd && rows.len() > 1 {
        how.push_str(
            " The steps differ in size, so the dots can't be compared; pick Typical change to compare them.",
        );
    }
    let raw = format!(
        "Rate ratios, 95% intervals: {}",
        rows.iter()
            .map(|r| format!(
                "{}{} {} [{}, {}]",
                lv::row_name(r),
                if r.per.is_empty() {
                    String::new()
                } else {
                    format!(" {}", r.per)
                },
                lv::or_short(r.or),
                lv::or_short(r.low),
                lv::or_short(r.high)
            ))
            .collect::<Vec<_>>()
            .join(" · ")
    );
    let rocky = match first {
        None => crate::rocky::no_link(),
        Some(r) => crate::rocky::count_slope(&lv::or_short(r.or), r.or < 1.0),
    };
    Plain {
        lead,
        text,
        how,
        raw,
        rocky,
    }
}

// ---- counts ----

/// The expected count the model gives at one setting of the predictors, with
/// the 95% interval of the average.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Count {
    /// The expected count: for a zero-inflated model, counting the cases
    /// that can only have zero.
    pub mu: f64,
    /// A zero-inflated model's count part's mean and its chance of an
    /// always-zero case (the same mean and 0 for any other model).
    pub count_mu: f64,
    pub zero: f64,
    pub low: f64,
    pub high: f64,
}

/// The expected count at `values`, one for each predictor in [`settings`]'
/// order: the log count and its standard error from the coefficients and
/// their covariance, then turned into counts. A model's offset is left out:
/// what comes is the expected count for one unit of exposure, a rate.
pub fn predict(f: &LmFacts, values: &[f64]) -> Option<Count> {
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
    if f.is_zeroinfl() {
        return predict_zeroinfl(f, &x);
    }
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
    let c = Count {
        mu: eta.exp(),
        count_mu: eta.exp(),
        zero: 0.0,
        low: (eta - z * se).exp(),
        high: (eta + z * se).exp(),
    };
    (c.mu.is_finite() && c.low.is_finite() && c.high.is_finite()).then_some(c)
}

/// A zero-inflated model's expected count at one setting: the count part's
/// mean times the chance of not being an always-zero case. On the log scale
/// that is the count part's linear predictor minus ln(1 + e^z), z the zero
/// part's; its standard error is the delta method's, from the joint
/// covariance of the count and zero coefficients (the gradient is x for each
/// count coefficient and minus the chance of a zero case times x for each
/// zero one). A model's offset is left out: a rate for one unit of exposure.
fn predict_zeroinfl(f: &LmFacts, x: &dyn Fn(&str) -> Option<f64>) -> Option<Count> {
    if !zero_part_fits(f) {
        return None;
    }
    let z = f.t_crit?;
    let (mut eta, mut zeta) = (0.0, 0.0);
    let mut xs = Vec::with_capacity(f.terms.len() + f.zero_terms.len());
    for a in &f.terms {
        let xa = x(&a.name)?;
        eta += a.estimate * xa;
        xs.push(xa);
    }
    for a in &f.zero_terms {
        let xa = x(&a.name)?;
        zeta += a.estimate * xa;
        xs.push(xa);
    }
    // ln(1 + e^zeta) without overflow
    let soft = zeta.max(0.0) + (-zeta.abs()).exp().ln_1p();
    let pi = 1.0 / (1.0 + (-zeta).exp());
    let n = f.terms.len();
    let grad: Vec<f64> = xs
        .iter()
        .enumerate()
        .map(|(i, v)| if i < n { *v } else { -pi * v })
        .collect();
    let mut var = 0.0;
    for (i, gi) in grad.iter().enumerate() {
        for (j, gj) in grad.iter().enumerate() {
            var += gi * gj * f.jcov.get(i)?.1.get(j)?;
        }
    }
    let log_mean = eta - soft;
    if !(log_mean.is_finite() && var.is_finite()) || var < -1e-9 {
        return None;
    }
    let se = var.max(0.0).sqrt();
    let c = Count {
        mu: log_mean.exp(),
        count_mu: eta.exp(),
        zero: pi,
        low: (log_mean - z * se).exp(),
        high: (log_mean + z * se).exp(),
    };
    (c.mu.is_finite() && c.low.is_finite() && c.high.is_finite()).then_some(c)
}

/// The range of counts 95% of single cases fall in for a zero-inflated
/// model at this setting: the 2.5th and the 97.5th percentile of a mix of
/// always-zero cases (chance `zero`) and a Poisson or negative binomial
/// count with mean `count_mu`.
fn single_case_zeroinfl(f: &LmFacts, c: &Count) -> Option<(u64, u64)> {
    let q = |p: f64| -> Option<u64> {
        if p <= c.zero {
            return Some(0);
        }
        let inner = (p - c.zero) / (1.0 - c.zero);
        match (f.is_zinb(), f.theta.as_ref()) {
            (true, Some(t)) => qnbinom(inner, c.count_mu, t.value),
            (true, None) => None,
            _ => qpois(inner, c.count_mu),
        }
    };
    Some((q(0.025)?, q(0.975)?))
}

/// The range of counts 95% of single cases fall in at the setting `c`.
pub fn single_case_at(f: &LmFacts, c: &Count) -> Option<(u64, u64)> {
    if f.is_zeroinfl() {
        single_case_zeroinfl(f, c)
    } else {
        single_case_of(f, c.mu)
    }
}

/// The largest mean [`qpois`] works with.
const QPOIS_MAX: f64 = 1e9;

/// `ln(k!)`, exact for small `k`, Stirling's series from 20.
fn ln_factorial(k: u64) -> f64 {
    if k < 20 {
        (2..=k).map(|i| (i as f64).ln()).sum()
    } else {
        let x = k as f64;
        x * x.ln() - x + 0.5 * (2.0 * std::f64::consts::PI * x).ln() + 1.0 / (12.0 * x)
            - 1.0 / (360.0 * x * x * x)
    }
}

/// R's `qpois(p, mu)`: the smallest count whose chance of being that or fewer
/// reaches `p`. `None` for a `p` outside 0 to 1, or a `mu` that is not
/// positive and finite or is over a billion.
pub fn qpois(p: f64, mu: f64) -> Option<u64> {
    if !(p > 0.0 && p < 1.0 && mu.is_finite() && mu > 0.0 && mu <= QPOIS_MAX) {
        return None;
    }
    // far above the mean the chances are 0 to rounding: start 14 spreads
    // below it, where what is left out is under 1e-40
    let mut k: u64 = if mu > 700.0 {
        (mu - 14.0 * mu.sqrt()).floor().max(0.0) as u64
    } else {
        0
    };
    let ln_mu = mu.ln();
    let mut log_pmf = -mu + k as f64 * ln_mu - ln_factorial(k);
    let target = p * (1.0 - 64.0 * f64::EPSILON);
    let mut total = 0.0;
    loop {
        total += log_pmf.exp();
        if total >= target {
            return Some(k);
        }
        k += 1;
        log_pmf += ln_mu - (k as f64).ln();
        if k as f64 > mu + 1000.0 + 20.0 * mu.sqrt() {
            return None;
        }
    }
}

/// The range of counts 95% of single cases fall in, from a Poisson
/// distribution with the expected count as its mean: the 2.5th and the 97.5th
/// percentile. It assumes the model's spread.
pub fn single_case(mu: f64) -> Option<(u64, u64)> {
    Some((qpois(0.025, mu)?, qpois(0.975, mu)?))
}

/// The largest mean [`qnbinom`] works with.
const QNBINOM_MAX: f64 = 1e7;
/// The most steps [`qnbinom`] takes before it gives up.
const QNBINOM_STEPS: u64 = 5_000_000;

/// `ln(Gamma(x))` for `x > 0`: the argument is shifted up to 20, then
/// Stirling's series.
fn ln_gamma(x: f64) -> f64 {
    let mut x = x;
    let mut shift = 0.0;
    while x < 20.0 {
        shift += x.ln();
        x += 1.0;
    }
    (x - 0.5) * x.ln() - x + 0.5 * (2.0 * std::f64::consts::PI).ln() + 1.0 / (12.0 * x)
        - 1.0 / (360.0 * x * x * x)
        + 1.0 / (1260.0 * x.powi(5))
        - shift
}

/// R's `qnbinom(p, size = theta, mu = mu)`: the smallest count whose chance
/// of being that or fewer reaches `p`, for a negative binomial distribution
/// with mean `mu` and shape `theta`. `None` for a `p` outside 0 to 1, a `mu`
/// or `theta` that is not positive and finite, a `mu` over ten million, or a
/// distribution so wide that it would take millions of steps.
pub fn qnbinom(p: f64, mu: f64, theta: f64) -> Option<u64> {
    if !(p > 0.0
        && p < 1.0
        && mu.is_finite()
        && mu > 0.0
        && mu <= QNBINOM_MAX
        && theta.is_finite()
        && theta > 0.0)
    {
        return None;
    }
    // the chance of a count k: Gamma(k + theta) / (Gamma(theta) k!) q^theta
    // (1 - q)^k with q = theta / (theta + mu); from 700 the start is 14
    // spreads below the mean, where what is left out is far under 1e-40
    let q = theta / (theta + mu);
    let (ln_q, ln_1q) = (q.ln(), (mu / (theta + mu)).ln());
    let spread = (mu + mu * mu / theta).sqrt();
    let mut k: u64 = if mu > 700.0 {
        (mu - 14.0 * spread).floor().max(0.0) as u64
    } else {
        0
    };
    let start = k;
    let mut log_pmf = ln_gamma(k as f64 + theta) - ln_gamma(theta) - ln_factorial(k)
        + theta * ln_q
        + k as f64 * ln_1q;
    let target = p * (1.0 - 64.0 * f64::EPSILON);
    let mut total = 0.0;
    loop {
        total += log_pmf.exp();
        if total >= target {
            return Some(k);
        }
        log_pmf += ((k as f64 + theta) / (k as f64 + 1.0)).ln() + ln_1q;
        k += 1;
        if k - start > QNBINOM_STEPS {
            return None;
        }
    }
}

/// The range of counts 95% of single cases fall in for this model: from a
/// Poisson distribution, or, for a negative binomial model, from one with
/// its theta, whose mean is the expected count. It assumes the model's
/// spread.
pub fn single_case_of(f: &LmFacts, mu: f64) -> Option<(u64, u64)> {
    match (f.is_negbin(), f.theta.as_ref()) {
        (true, Some(t)) => Some((qnbinom(0.025, mu, t.value)?, qnbinom(0.975, mu, t.value)?)),
        (true, None) => None,
        _ => single_case(mu),
    }
}

/// The expected count along `along`, the predictor `fixed` names at its value
/// and the others at their means: x, the count and the edges of its 95%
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
        out.push([x, c.mu, c.low, c.high]);
    }
    Some(out)
}

/// A picture with counts up the side: lines with their bands (x, expected
/// count, lower and upper edge of the 95% band), and the counts seen as dots
/// (x, count) when there are few enough rows and no offset.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CountChart {
    pub lines: Vec<ChanceLine>,
    pub dots: Vec<[f64; 2]>,
    pub x_label: String,
    pub y_label: String,
    /// The key's title (the predictor whose levels the lines show).
    pub key: String,
}

impl CountChart {
    /// The top of the y axis: the largest band edge or count seen, and at
    /// least 1.
    pub fn y_top(&self) -> f64 {
        let lines = self
            .lines
            .iter()
            .flat_map(|l| l.points.iter().map(|p| p[3]));
        let dots = self.dots.iter().map(|d| d[1]);
        lines
            .chain(dots)
            .filter(|v| v.is_finite())
            .fold(1.0, f64::max)
    }
}

/// Whether the counts seen are drawn as dots: R sent them (up to 200 rows),
/// each a rate (its count over its own exposure) when the model has an
/// offset.
pub fn dots_shown(f: &LmFacts) -> bool {
    !f.obs_y.is_empty() && f.obs_x.iter().all(|(_, v)| v.len() == f.obs_y.len())
}

/// The counts seen against predictor `name`, one dot for each row.
fn dots_for(f: &LmFacts, name: &str) -> Vec<[f64; 2]> {
    if !dots_shown(f) {
        return Vec::new();
    }
    f.obs_x
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, xs)| xs.iter().zip(&f.obs_y).map(|(x, y)| [*x, *y]).collect())
        .unwrap_or_default()
}

/// The expected count along `along`, the others at their means.
pub fn count_chart(f: &LmFacts, along: &str) -> Option<CountChart> {
    let set = settings(f);
    let at = lv::setting(&set, along)?;
    Some(CountChart {
        lines: vec![ChanceLine {
            label: String::new(),
            points: line_along(f, along, None)?,
        }],
        dots: dots_for(f, along),
        x_label: at.label.clone(),
        y_label: count_label(f),
        ..CountChart::default()
    })
}

/// Reading the expected count along a predictor, in plain words.
pub fn count_reading(f: &LmFacts, along: &str, places: usize) -> Plain {
    let set = settings(f);
    let (Some(rows), Some(at), Some(t)) = (
        line_along(f, along, None),
        lv::setting(&set, along),
        f.slopes().find(|t| t.name == along),
    ) else {
        return Plain::default();
    };
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Plain::default();
    };
    let what = what(f);
    let moves = if (last[1] - first[1]).abs() < 0.005 {
        format!("stays near {}", count_text(first[1]))
    } else {
        format!(
            "{} from {} to {}",
            if last[1] > first[1] { "rises" } else { "falls" },
            count_text(first[1]),
            count_text(last[1])
        )
    };
    let x = lv::plain_name(&at.label);
    let lead = if t.is_null() {
        format!("No clear link between {x} and the {what}.")
    } else {
        format!(
            "More {x}, a {} {what}.",
            if t.estimate < 0.0 { "lower" } else { "higher" }
        )
    };
    let mut text = format!(
        "As {x} goes from {} to {}, the {what} {moves}{}. The band shows how sure the line is.",
        trimmed(num(at.min, places)),
        trimmed(num(at.max, places)),
        held(f, &set, &[along]),
    );
    if dots_shown(f) {
        text.push_str(if f.offset.is_empty() {
            " The circles are the counts seen, each at its own values of the other things in the model, so they scatter around the line instead of sitting on it."
        } else {
            " The circles are the rates seen: each row's count divided by its own exposure, at its own values of the other things in the model, so they scatter around the line instead of sitting on it."
        });
    }
    text.push_str(&rate_words(f));
    let raw = format!(
        "95% band: {} to {} at {}; {} to {} at {}",
        count_text(first[2]),
        count_text(first[3]),
        trimmed(num(at.min, places)),
        count_text(last[2]),
        count_text(last[3]),
        trimmed(num(at.max, places)),
    );
    let rocky = if t.is_null() {
        crate::rocky::no_link()
    } else {
        crate::rocky::count_slide(
            &count_text(first[1]),
            &count_text(last[1]),
            last[1] < first[1],
        )
    };
    Plain {
        lead,
        text,
        how: if f.is_zeroinfl() {
            "The line is the expected count, counting the cases that can only have zero. The band is for the average count of cases like this, not for any one case: single cases scatter around it, as the \u{201c}What would it predict?\u{201d} panel shows. Both the count part and the chance of an always-zero case move the line, so it need not bend the way a plain count model's line does.".into()
        } else {
            "The line bends because the model multiplies the count by the same amount for each added step, so it climbs faster as it gets higher and flattens toward 0 as it falls. The band is for the average count of cases like this, not for any one case: single cases scatter around it, as the \u{201c}What would it predict?\u{201d} panel shows.".into()
        },
        raw,
        rocky,
    }
}

/// The chart of "Count at chosen levels": a line at each level of `c.by`.
pub fn levels_chart(f: &LmFacts, c: &Choices) -> Option<CountChart> {
    let set = settings(f);
    let along = lv::setting(&set, &c.along)?;
    let by = lv::setting(&set, &c.by)?;
    if along.name == by.name {
        return None;
    }
    let lines: Vec<ChanceLine> = lv::levels_of(f, &c.by, c.levels, c.typed)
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
    Some(CountChart {
        lines,
        x_label: along.label.clone(),
        y_label: count_label(f),
        key: by.label.clone(),
        ..CountChart::default()
    })
}

/// Reading the count at chosen levels, in plain words.
pub fn levels_reading(f: &LmFacts, c: &Choices) -> Plain {
    let set = settings(f);
    let (Some(along), Some(by), Some(t)) = (
        lv::setting(&set, &c.along),
        lv::setting(&set, &c.by),
        f.slopes().find(|t| t.name == c.by),
    ) else {
        return Plain::default();
    };
    let levels = lv::levels_of(f, &c.by, c.levels, c.typed);
    let (along_words, by_words) = (lv::plain_name(&along.label), lv::plain_name(&by.label));
    let what = what(f);
    let lead = if t.is_null() {
        format!("At the same {along_words}, no clear link between {by_words} and the {what}.")
    } else {
        format!(
            "At the same {along_words}, more {by_words}, a {} {what}.",
            if t.estimate < 0.0 { "lower" } else { "higher" }
        )
    };
    // the count at the axis predictor's average, one for each level
    let by_places = lv::spread_places(f, &by.name);
    let at_mean: Vec<(String, String)> = levels
        .iter()
        .filter_map(|(v, _)| {
            let values: Vec<f64> = set
                .iter()
                .map(|s| if s.name == by.name { *v } else { s.mean })
                .collect();
            Some((count_text(predict(f, &values)?.mu), num(*v, by_places)))
        })
        .collect();
    let said: Vec<String> = at_mean
        .iter()
        .enumerate()
        .map(|(i, (n, v))| {
            if i == 0 {
                format!("{n} at {by_words} {v}")
            } else {
                format!("{n} at {v}")
            }
        })
        .collect();
    let mut text = format!(
        "At average {along_words} ({}), the {what} is {}{}.",
        num(along.mean, lv::spread_places(f, &along.name)),
        and_list(&said),
        held(f, &set, &[&along.name, &by.name]),
    );
    let outside: Vec<String> = levels
        .iter()
        .filter(|(v, _)| *v < by.min - 1e-9 || *v > by.max + 1e-9)
        .map(|(v, _)| num(*v, by_places))
        .collect();
    if !outside.is_empty() {
        text.push_str(&format!(
            " {} is beyond the {by_words} in the data, so that line is a guess.",
            lv::upper_first(&and_list(&outside)),
        ));
    }
    text.push_str(&rate_words(f));
    let kind = match c.levels {
        Levels::Sd => "the average and a typical change either side",
        Levels::Quartiles => "the quarter points",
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
    let counts: Vec<String> = at_mean.iter().map(|(n, _)| n.clone()).collect();
    let rocky = if t.is_null() || counts.is_empty() {
        crate::rocky::no_link()
    } else {
        crate::rocky::count_levels(&counts.join(" to "), t.estimate < 0.0)
    };
    Plain {
        lead,
        text,
        how: if f.is_zeroinfl() {
            format!("Each line is one level of {by_words}, counting the cases that can only have zero; its band shows how sure the line is. The count part and the chance of an always-zero case both move, so the lines are not stretched copies of each other.")
        } else {
            format!(
                "Each line is one level of {by_words}; its band shows how sure the line is. The model multiplies, so the lines are stretched copies of each other: the same ratio apart at every {along_words}, which looks like a bigger gap where the counts are bigger."
            )
        },
        raw,
        rocky,
    }
}

/// The table under "Count at chosen levels": the expected count at low, mean
/// and high values of the predictor along the bottom (rows) for each level of
/// the lines (columns).
pub fn levels_table(f: &LmFacts, c: &Choices) -> Option<LevelsTable> {
    let set = settings(f);
    let along = lv::setting(&set, &c.along)?;
    let by = lv::setting(&set, &c.by)?;
    if along.name == by.name {
        return None;
    }
    let columns = lv::levels_of(f, &c.by, c.levels, c.typed);
    let rows: Vec<(String, Vec<String>)> = lv::levels_of(f, &c.along, Levels::Sd, c.typed)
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
                    Some(count_text(predict(f, &values)?.mu))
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
        title: count_label(f),
        rows_name: along.label.clone(),
        columns_name: by.label.clone(),
        columns: columns.into_iter().map(|(_, l)| l).collect(),
        rows,
    })
}

/// The table's cell in the mean row and the first column, worked out from the
/// model's coefficients: the log count as a sum, then the count.
fn worked_example(
    f: &LmFacts,
    set: &[Setting],
    along: &Setting,
    by: &Setting,
    by_value: f64,
    by_label: &str,
) -> Option<(String, Vec<String>)> {
    let b0 = f.terms.iter().find(|t| t.is_intercept())?.estimate;
    let terms: Vec<(f64, String, f64, usize)> = f
        .slopes()
        .map(|t| {
            let s = lv::setting(set, &t.name)?;
            let x = if t.name == by.name { by_value } else { s.mean };
            Some((
                t.estimate,
                lv::plain_name(&s.label),
                x,
                lv::spread_places(f, &t.name),
            ))
        })
        .collect::<Option<_>>()?;
    let eta = b0 + terms.iter().map(|(b, _, x, _)| b * x).sum::<f64>();
    let mu = eta.exp();
    if !eta.is_finite() || !mu.is_finite() {
        return None;
    }
    let signed = |x: f64, first: bool| {
        if first {
            if x < 0.0 {
                format!("-{}", lv::sig(-x))
            } else {
                lv::sig(x)
            }
        } else if x < 0.0 {
            format!(" - {}", lv::sig(-x))
        } else {
            format!(" + {}", lv::sig(x))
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
        "Worked example: where the {} in the table comes from (the mean row, the {by_label} column), for {} {} and {} {}{}. The numbers in the first line are the Log rate column of the model's table.",
        count_text(mu),
        lv::plain_name(&along.label),
        num(along.mean, lv::spread_places(f, &along.name)),
        lv::plain_name(&by.label),
        num(by_value, lv::spread_places(f, &by.name)),
        held(f, set, &[&along.name, &by.name]),
    );
    let lines = vec![
        format!("log count = {names}"),
        format!("          = {values}"),
        format!("          = {products} = {eta:.2}"),
        format!("count     = e^({eta:.2}) = {}", count_text(mu)),
    ];
    Some((lead, lines))
}

// ---- what would it predict ----

/// Notes under the sliders: whether the settings are inside the data.
pub fn count_notes(f: &LmFacts, values: &[f64]) -> Vec<Note> {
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

/// Reading the expected count at the sliders' settings, in plain words.
pub fn count_if_reading(f: &LmFacts, values: &[f64]) -> Option<Plain> {
    let c = predict(f, values)?;
    let what = what(f);
    let single = single_case_at(f, &c);
    let unit = unit_words(f);
    let mut text = format!(
        "The average for cases like this is likely between {} and {}.",
        count_text(c.low),
        count_text(c.high)
    );
    if let Some(r) = single {
        text.push_str(&format!(
            " A single case with {unit}could show anywhere from {} events: about 95 of every 100 cases like this fall in that range, if the counts spread {}.",
            range_text(r),
            spread_words(f)
        ));
    }
    let raw = format!(
        "{}: {} (95% interval of the average {} to {}){}",
        count_label(f),
        count_text(c.mu),
        count_text(c.low),
        count_text(c.high),
        single.map_or(String::new(), |r| format!(
            "; a single case {}, with the counts spreading {}",
            range_text(r),
            spread_words(f)
        ))
    );
    Some(Plain {
        lead: format!(
            "About {} for the {what} at these settings.",
            count_text(c.mu)
        ),
        text,
        how: String::new(),
        raw,
        rocky: crate::rocky::count_tonight(&count_text(c.mu), single.map(range_text).as_deref()),
    })
}

// ---- the table for a paper ----

/// "for one unit of days ": what a single case is taken to have, for a model
/// with an offset (the offset set to 0); empty without one.
fn unit_words(f: &LmFacts) -> String {
    if f.offset.is_empty() {
        return String::new();
    }
    match poisson::exposure(f) {
        Some(e) => format!("one unit of {e} "),
        None => "one unit of exposure ".to_string(),
    }
}

/// How the counts spread, for the single case's range: "as a Poisson model
/// says", or, for a negative binomial model, "as this model says, with its
/// theta".
pub fn spread_words(f: &LmFacts) -> &'static str {
    if f.is_zinb() {
        "as a zero-inflated negative binomial model says, with its theta"
    } else if f.is_zeroinfl() {
        "as a zero-inflated Poisson model says"
    } else if f.is_negbin() {
        "as a negative binomial model says, with its theta"
    } else {
        "as a Poisson model says"
    }
}

/// The sentence the table's note ends with when the model has an offset.
pub fn offset_note(f: &LmFacts) -> String {
    if f.offset.is_empty() {
        String::new()
    } else {
        format!(
            " The model has an offset ({}), so rate ratios compare rates, that is, counts for the same exposure.",
            f.offset
        )
    }
}

/// The table: each slope's rate ratio, z, p and 95% interval, and the note
/// with N and the likelihood-ratio test.
pub fn table(f: &LmFacts) -> Option<Apa> {
    if f.is_zeroinfl() {
        return table_zeroinfl(f);
    }
    let z = f.t_crit?;
    let places = ratio_places(f);
    let rows: Vec<Vec<String>> = f
        .slopes()
        .map(|t| {
            if crate::explain::unpinned(t) {
                return lv::not_estimable(t);
            }
            vec![
                label_of(t),
                ratio_text(t.estimate.exp(), places),
                fixed(t.t, 2),
                lv::p_text(t.p),
                format!(
                    "[{}, {}]",
                    ratio_text((t.estimate - z * t.se).exp(), places),
                    ratio_text((t.estimate + z * t.se).exp(), places)
                ),
            ]
        })
        .collect();
    if rows.is_empty() {
        return None;
    }
    let mut note = format!("Note. N = {}.", num(f.n?, 0));
    if let (Some(lr), Some(df), Some(p)) = (f.lr, f.df_model, f.lr_p) {
        let p = if p < 0.001 {
            "< .001".to_string()
        } else {
            format!("= {}", lv::p_text(p))
        };
        note.push_str(&format!(" χ²({}) = {lr:.2}, p {p}.", num(df, 0)));
    }
    note.push_str(" RR = rate ratio for one unit more of the predictor; CI = confidence interval.");
    if f.slopes().any(crate::explain::unpinned) {
        note.push_str(lv::NOT_ESTIMABLE);
    }
    if let (true, Some(t)) = (f.is_negbin(), f.theta.as_ref()) {
        match t.se {
            Some(se) => note.push_str(&format!(" θ = {:.2} (SE = {se:.2}).", t.value)),
            None => note.push_str(&format!(" θ = {:.2}.", t.value)),
        }
    }
    note.push_str(&offset_note(f));
    Some(Apa {
        header: vec!["Predictor", "RR", "z", "p", "95% CI"],
        rows: rows.into_iter().map(|r| r.into_iter().collect()).collect(),
        note,
    })
}

/// A zero-inflated model's table: the count part's rate ratios and the
/// zero part's odds ratios, each under a heading row, with z, p and the 95%
/// interval; the note has N and, for a negative binomial, theta.
fn table_zeroinfl(f: &LmFacts) -> Option<Apa> {
    let z = f.t_crit?;
    let slopes = |ts: &[rcraft_rproto::model::TermFacts]| -> Vec<rcraft_rproto::model::TermFacts> {
        ts.iter().filter(|t| !t.is_intercept()).cloned().collect()
    };
    let (count, zero) = (slopes(&f.terms), slopes(&f.zero_terms));
    if count.is_empty() {
        return None;
    }
    let places = if count
        .iter()
        .chain(&zero)
        .any(|t| (t.estimate.exp() - 1.0).abs() < 0.1)
    {
        3
    } else {
        2
    };
    let row = |t: &rcraft_rproto::model::TermFacts| -> Vec<String> {
        vec![
            label_of(t),
            ratio_text(t.estimate.exp(), places),
            fixed(t.t, 2),
            lv::p_text(t.p),
            format!(
                "[{}, {}]",
                ratio_text((t.estimate - z * t.se).exp(), places),
                ratio_text((t.estimate + z * t.se).exp(), places)
            ),
        ]
    };
    let head = |title: &str| -> Vec<String> {
        vec![
            title.to_string(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ]
    };
    let mut rows = vec![head("Count part (rate ratios)")];
    rows.extend(count.iter().map(row));
    rows.push(head("Zero part (odds ratios)"));
    rows.extend(zero.iter().map(row));
    let mut note = format!(
        "Note. N = {}. Ratios are the exponentials of the coefficients: rate ratios for the count part, odds ratios for the chance of an always-zero case; CI = confidence interval.",
        num(f.n?, 0)
    );
    if let (true, Some(t)) = (f.is_zinb(), f.theta.as_ref()) {
        match t.se {
            Some(se) => note.push_str(&format!(" θ = {:.2} (SE = {se:.2}).", t.value)),
            None => note.push_str(&format!(" θ = {:.2}.", t.value)),
        }
    }
    note.push_str(&offset_note(f));
    Some(Apa {
        header: vec!["Predictor", "Ratio", "z", "p", "95% CI"],
        rows,
        note,
    })
}

/// Each slope's name and the words the table shows for it.
fn table_labels(f: &LmFacts) -> Vec<(String, String)> {
    f.slopes().map(|t| (t.name.clone(), label_of(t))).collect()
}

/// The zero part's slopes' names and the words the table shows for them.
fn zero_labels(f: &LmFacts) -> Vec<(String, String)> {
    f.zero_terms
        .iter()
        .filter(|t| !t.is_intercept())
        .map(|t| (t.name.clone(), label_of(t)))
        .collect()
}

/// The R that writes the table to a `csv` or `docx` file, in two halves with
/// the file's path between them.
pub fn table_file(f: &LmFacts, ext: &str) -> Option<(String, String)> {
    let labels = table_labels(f);
    let labels: Vec<(&str, &str)> = labels
        .iter()
        .map(|(n, l)| (n.as_str(), l.as_str()))
        .collect();
    if f.is_zeroinfl() {
        let zero = zero_labels(f);
        let zero: Vec<(&str, &str)> = zero.iter().map(|(n, l)| (n.as_str(), l.as_str())).collect();
        return zeroinfl_shelf::rate_file_parts(
            fit_of(f),
            &labels,
            &zero,
            &offset_note(f),
            f.is_zinb(),
            ext,
        );
    }
    poisson_shelf::rate_file_parts(fit_of(f), &labels, &offset_note(f), f.is_negbin(), ext)
}

// ---- the R each tile adds ----

/// The R a tile adds, with the picture's drawing alone as `body` when it can
/// be saved.
pub fn code(f: &LmFacts, viz: Viz, c: &Choices) -> Option<Code> {
    let fit = fit_of(f);
    let others = |skip: &[&str]| -> Vec<String> {
        lv::predictors(f)
            .into_iter()
            .map(|t| t.name.clone())
            .filter(|n| !skip.contains(&n.as_str()))
            .collect()
    };
    let set = settings(f);
    let body = match viz {
        Viz::RateRatio => {
            let per = if c.per == Per::Sd && !lv::sd_ok(f) {
                Per::Unit
            } else {
                c.per
            };
            let words = lv::steps(f, c, 2);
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
                Per::Round | Per::Step => Scale::Each(&each),
            };
            if f.is_zeroinfl() {
                zeroinfl_shelf::rate_plot(fit, scale, &labels, !f.offset.is_empty())?
            } else {
                poisson_shelf::rate_plot(fit, scale, &labels, !f.offset.is_empty())?
            }
        }
        Viz::Count => {
            let at = lv::setting(&set, &c.along)?;
            let others = others(&[&c.along]);
            let others: Vec<&str> = others.iter().map(String::as_str).collect();
            let labels = (at.label.as_str(), count_label(f));
            if f.is_zeroinfl() {
                zeroinfl_shelf::count_plot(
                    fit,
                    &c.along,
                    &others,
                    (labels.0, &labels.1),
                    dots_shown(f),
                )?
            } else {
                poisson_shelf::count_plot(
                    fit,
                    &c.along,
                    &others,
                    (labels.0, &labels.1),
                    dots_shown(f),
                )?
            }
        }
        Viz::CountAtLevels => {
            let along = lv::setting(&set, &c.along)?;
            let by = lv::setting(&set, &c.by)?;
            let levels = lv::levels_of(f, &c.by, c.levels, c.typed);
            let levels: Vec<(f64, &str)> = levels.iter().map(|(v, l)| (*v, l.as_str())).collect();
            let others = others(&[&c.along, &c.by]);
            let others: Vec<&str> = others.iter().map(String::as_str).collect();
            let labels = (along.label.as_str(), count_label(f), by.label.as_str());
            let labels = (labels.0, labels.1.as_str(), labels.2);
            if f.is_zeroinfl() {
                zeroinfl_shelf::levels_plot(fit, &c.along, &c.by, &levels, &others, labels)?
            } else {
                poisson_shelf::levels_plot(fit, &c.along, &c.by, &levels, &others, labels)?
            }
        }
        Viz::RateTable => {
            let labels = table_labels(f);
            let labels: Vec<(&str, &str)> = labels
                .iter()
                .map(|(n, l)| (n.as_str(), l.as_str()))
                .collect();
            let code = if f.is_zeroinfl() {
                let zero = zero_labels(f);
                let zero: Vec<(&str, &str)> =
                    zero.iter().map(|(n, l)| (n.as_str(), l.as_str())).collect();
                zeroinfl_shelf::rate_table(fit, &labels, &zero, &offset_note(f), f.is_zinb())?
            } else {
                poisson_shelf::rate_table(fit, &labels, &offset_note(f), f.is_negbin())?
            };
            return Some(Code { code, body: None });
        }
        Viz::CountIf => {
            if set.len() != c.values.len() {
                return None;
            }
            let pairs: Vec<(&str, f64)> = set
                .iter()
                .map(|s| s.name.as_str())
                .zip(c.values.iter().copied())
                .collect();
            let note = if f.offset.is_empty() {
                String::new()
            } else {
                format!(" ({})", unit_words(f).trim_end())
            };
            return Some(Code {
                code: if f.is_zeroinfl() {
                    zeroinfl_shelf::count_if(fit, &pairs, &note, f.is_zinb())?
                } else {
                    poisson_shelf::count_if(fit, &pairs, &note, f.is_negbin())?
                },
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

/// Why a tile is drawn, with the references.
pub fn sources(viz: Viz) -> Vec<&'static str> {
    match viz {
        Viz::RateRatio => vec![GELMAN_PASARICA, KASTELLEC, CAMERON, HILBE],
        Viz::Count | Viz::CountIf => vec![GELMAN_HILL, CAMERON],
        Viz::CountAtLevels => vec![lv::WILLIAMS, GELMAN_HILL],
        Viz::RateTable => vec![APA_MANUAL, CAMERON, ASA],
        _ => Vec::new(),
    }
}

/// Where the manual says more.
pub fn read_more(f: &LmFacts) -> ManualLink {
    poisson::manual(f, "Visualizations")
}

/// Where UCLA's pages say more: its R example for this kind of model.
pub fn elsewhere(f: &LmFacts) -> Elsewhere {
    if f.is_zeroinfl() {
        crate::zeroinfl::example(f)
    } else if f.is_negbin() {
        Elsewhere {
            url: poisson::UCLA_NEGBIN_R,
            label: "UCLA statistics pages › negative binomial regression in R, with an example",
        }
    } else {
        poisson::EXAMPLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::parse_lm;

    /// R 4.4.3's numbers for `glm(carb ~ wt + hp, family = poisson, data =
    /// mtcars)`, with the shelf's lines.
    const CARS: &str = "kind\tpoisson\n\
        formula\tcarb ~ wt + hp\n\
        response\tcarb\tNumber of carburetors\n\
        data\tmtcars\n\
        n\t32\n\
        df\t2\t29\n\
        dev\t12.27804\t27.04336\t31\n\
        aic\t107.6437\n\
        lr\t14.76532\t0.000619\n\
        tcrit\t1.95996398454005\n\
        object\tfit\n\
        counts\t0\t32\t2.8125\t8\t2.978489\t0.5\n\
        term\t(Intercept)\t0.13878829120667\t0.398665909128093\t0.348131826747386\t0.727741183257023\t-0.642582\t0.920158\tNA\tNA\tNA\t\n\
        term\twt\t0.00448193576039678\t0.130971865563885\t0.0342205995241826\t0.97270124011507\t-0.252216\t0.261180\tNA\t0.97845742\t3.21725\tWeight (1,000 lb)\n\
        term\thp\t0.00548724024869095\t0.00164414587828072\t3.33744123388183\t0.000845536001988402\t0.002265\t0.008710\tNA\t68.56287\t146.6875\tHorsepower\n\
        xq\twt\t2.58125\t3.325\t3.61\n\
        xq\thp\t96.5\t123\t180\n\
        vcov\t(Intercept)\t0.158934507100929\t-0.038976253603667188\t-7.61874953446615e-05\n\
        vcov\twt\t-0.0389762536036672\t0.017153629569284339\t-0.000115261726362404\n\
        vcov\thp\t-7.61874953446615e-05\t-0.000115261726362404\t2.70321566906749e-06\n\
        xrange\twt\t1.513\t5.424\n\
        xrange\thp\t52\t335\n\
        cnt\t0\t0\t2.978489\n\
        cnt\t1\t7\t6.296785\n\
        cnt\t2\t10\t7.129998\n\
        cnt\t3\t3\t5.867785\n\
        cnt\t4\t10\t4.016043\n\
        cnt\t5\t0\t2.470054\n\
        cnt\t6\t1\t1.43225\n\
        cnt\t7\t0\t0.8070614\n\
        cnt\t8\t1\t0.450397\n\
        obsy\t4\t4\t1\t1\t2\n\
        obsx\twt\t2.62\t2.875\t2.32\t3.215\t3.44\n\
        obsx\thp\t110\t110\t93\t110\t175\n";

    fn cars() -> LmFacts {
        parse_lm(CARS).unwrap_or_default()
    }

    #[test]
    fn the_shelf_offers_five_tiles_for_a_poisson_model() {
        let f = cars();
        assert!(f.is_poisson());
        assert_eq!(crate::visuals::offered(&f), Viz::POISSON.to_vec());
        // no covariance: only what needs none
        let mut bare = f.clone();
        bare.cov.clear();
        assert_eq!(offered(&bare), vec![Viz::RateRatio, Viz::RateTable]);
        // one predictor: no lines at levels of a second
        let mut one = f.clone();
        one.terms.retain(|t| t.name != "hp");
        one.cov.clear();
        assert!(!offered(&one).contains(&Viz::CountAtLevels));
        // a factor predictor: the rate ratios and the table, the rest said to be on hold
        let mut factor = f.clone();
        if let Some(t) = factor.terms.iter_mut().find(|t| t.name == "hp") {
            t.mean = None;
            t.sd = None;
        }
        assert_eq!(offered(&factor), vec![Viz::RateRatio, Viz::RateTable]);
        assert!(gate_notes(&factor)[0].contains("plain number"));
        // a weighted model, or one whose fit was not found: no counts, no shelf
        let mut weighted = f.clone();
        weighted.counts = None;
        assert!(offered(&weighted).is_empty());
        assert!(crate::visuals::why_none(&weighted).contains("without weights"));
        // a model with an offset has the whole shelf, as rates
        let mut off = f.clone();
        off.offset = "log(days)".into();
        assert_eq!(offered(&off).len(), 5);
        // no object or call: nothing
        let mut none = f;
        none.object.clear();
        assert!(offered(&none).is_empty());
        assert!(crate::visuals::why_none(&none).contains("glm("));
    }

    #[test]
    fn the_rate_ratios_follow_the_step_chosen() {
        let f = cars();
        let mut c = choices(&f);
        assert_eq!(c.per, Per::Round);
        // a round step: 10 hp and 100 lb
        let round = lv::odds_rows(&f, &c, 2);
        assert!(
            round.iter().any(|r| r.name == "hp" && r.per == "per 10"),
            "{round:?}"
        );
        c.per = Per::Sd;
        let rows = lv::odds_rows(&f, &c, 2);
        // R: exp(0.00548724 * sd(hp)) = 1.457
        let hp = rows
            .iter()
            .find(|r| r.name == "hp")
            .cloned()
            .unwrap_or_else(|| panic!("no hp"));
        assert!((hp.or - 1.4568).abs() < 1e-3, "{hp:?}");
        assert!(!hp.null);
        assert!(rows.iter().any(|r| r.name == "wt" && r.null));
        c.per = Per::Unit;
        let p = rate_reading(&f, &c, 2);
        assert_eq!(
            p.lead,
            "More horsepower, a higher expected number of carburetors."
        );
        assert!(
            p.text
                .contains("The line for weight crosses \"same\": no clear link."),
            "{}",
            p.text
        );
        assert!(p.how.contains("pick Typical change"), "{}", p.how);
        assert!(
            p.raw.starts_with("Rate ratios, 95% intervals: "),
            "{}",
            p.raw
        );
        assert!(p.rocky.contains("times the punches Rocky lands in a round"));
        assert!(!rate_reading(&f, &choices(&f), 2)
            .how
            .contains("pick Typical change"));
    }

    #[test]
    fn an_expected_count_comes_from_the_log_count_and_its_errors() {
        let f = cars();
        // R: predict(fit, data.frame(wt = 3, hp = 150), type = "link", se.fit = TRUE), exp'd
        let c = predict(&f, &[3.0, 150.0]).unwrap_or_else(|| panic!("no count"));
        assert!((c.mu - 2.652016).abs() < 1e-5, "{c:?}");
        assert!(
            (c.low - 2.108537).abs() < 1e-5 && (c.high - 3.335578).abs() < 1e-5,
            "{c:?}"
        );
        // R: qpois(c(0.025, 0.975), 2.652016)
        assert_eq!(single_case(c.mu), Some((0, 6)));
        assert_eq!(predict(&f, &[3.0]), None);
        // an offset is left out: a rate for one unit of exposure, in words
        let mut off = f.clone();
        off.offset = "log(days)".into();
        let o = predict(&off, &[3.0, 150.0]).unwrap_or_else(|| panic!("no count"));
        assert_eq!(o, c);
        assert_eq!(
            count_label(&off),
            "Expected rate of carburetors per unit of days"
        );
        assert!(
            rate_words(&off).contains("so it describes rates"),
            "{}",
            rate_words(&off)
        );
        let line = line_along(&f, "wt", None).unwrap_or_default();
        assert_eq!(line.len(), CURVE_POINTS);
        assert!(line.iter().all(|r| r[2] <= r[1] && r[1] <= r[3]));
        let reading = count_reading(&f, "hp", 2);
        let text = reading.text.clone();
        assert_eq!(
            reading.lead,
            "More horsepower, a higher expected number of carburetors."
        );
        assert!(
            text.starts_with(
                "As horsepower goes from 52 to 335, the expected number of carburetors rises from"
            ),
            "{text}"
        );
        assert!(
            text.contains("with weight held at its average (3.22)"),
            "{text}"
        );
        assert!(text.contains("The circles are the counts seen"), "{text}");
        assert!(reading.raw.starts_with("95% band: "), "{}", reading.raw);
        assert!(reading.rocky.contains("climb from"), "{}", reading.rocky);
        let with_offset = count_reading(&off, "hp", 2).text;
        assert!(
            with_offset.contains("the expected rate of carburetors per unit of days"),
            "{with_offset}"
        );
        assert!(
            with_offset.contains("The circles are the rates seen"),
            "{with_offset}"
        );
        assert!(count_chart(&off, "hp").is_some_and(|c| c.y_label
            == "Expected rate of carburetors per unit of days"
            && c.dots.len() == 5));
        let rr = rate_reading(&off, &choices(&off), 2).all();
        assert!(
            rr.contains("raises the expected rate")
                || rr.contains("lowers the expected rate")
                || rr.contains("expected rate"),
            "{rr}"
        );
        assert!(!rr.contains("expected count goes"), "{rr}");
        assert!(rate_reading(&f, &choices(&f), 2)
            .all()
            .contains("the expected count goes up"));
        let chart = count_chart(&f, "hp").unwrap_or_default();
        assert_eq!(chart.dots.len(), 5);
        assert!(chart.y_top() >= 4.0);
        let notes = count_notes(&f, &[3.0, 150.0]);
        assert!(notes.iter().all(|n| n.tone == Tone::Good));
        let p = count_if_reading(&f, &[3.0, 150.0]).unwrap_or_default();
        assert_eq!(
            p.lead,
            "About 2.65 for the expected number of carburetors at these settings."
        );
        assert!(
            p.text.contains("likely between 2.11 and 3.34"),
            "{}",
            p.text
        );
        assert!(p.text.contains("from 0 to 6 events"), "{}", p.text);
        assert!(
            p.raw.contains("95% interval of the average 2.11 to 3.34"),
            "{}",
            p.raw
        );
        assert!(p.rocky.contains("about 2.65 punches"), "{}", p.rocky);
        assert!(count_notes(&f, &[9.0, 150.0])
            .iter()
            .any(|n| n.tone == Tone::Warn));
    }

    #[test]
    fn qnbinom_is_rs() {
        // R: qnbinom(c(0.025, 0.975), size = theta, mu = mu)
        for (mu, theta, lo, hi) in [
            (0.3, 0.5, 0, 2),
            (2.65, 1.5, 0, 10),
            (2.65, 100.0, 0, 6),
            (12.0, 0.8, 0, 50),
            (150.0, 3.0, 30, 363),
            (1e4, 2.5, 1661, 25667),
            (5e5, 40.0, 357202, 666435),
            (40.0, 1e5, 28, 53),
            (3.0, 0.05, 0, 34),
        ] {
            assert_eq!(qnbinom(0.025, mu, theta), Some(lo), "{mu} {theta}");
            assert_eq!(qnbinom(0.975, mu, theta), Some(hi), "{mu} {theta}");
        }
        assert_eq!(qnbinom(0.5, 0.0, 1.0), None);
        assert_eq!(qnbinom(0.5, 3.0, 0.0), None);
        assert_eq!(qnbinom(0.5, 3.0, f64::NAN), None);
        assert_eq!(qnbinom(1.0, 3.0, 1.0), None);
        assert_eq!(qnbinom(0.5, 1e9, 1.0), None);
        // too wide to walk: gives up, never loops for long
        assert_eq!(qnbinom(0.99999, 1e6, 0.001), None);
        assert_eq!(qnbinom(0.99, 1e6, 0.001), Some(24259));
        // Gamma(5) = 24, Gamma(0.5) = sqrt(pi)
        assert!((ln_gamma(5.0) - 24f64.ln()).abs() < 1e-12);
        assert!((ln_gamma(0.5) - std::f64::consts::PI.sqrt().ln()).abs() < 1e-12);
    }

    #[test]
    fn qpois_is_rs() {
        // R: qpois(c(0.025, 0.975), mu)
        for (mu, lo, hi) in [
            (0.5, 0, 2),
            (3.0, 0, 7),
            (10.0, 4, 17),
            (100.0, 81, 120),
            (1234.5, 1166, 1304),
        ] {
            assert_eq!(qpois(0.025, mu), Some(lo), "{mu}");
            assert_eq!(qpois(0.975, mu), Some(hi), "{mu}");
        }
        assert_eq!(qpois(0.5, 0.0), None);
        assert_eq!(qpois(0.5, f64::NAN), None);
        assert_eq!(qpois(1.0, 3.0), None);
        assert_eq!(qpois(0.5, 1e12), None);
        // a huge mean still comes out near mean ± 1.96 spreads, in time
        let big = qpois(0.975, 5e7).unwrap_or(0) as f64;
        assert!(
            (big - (5e7 + 1.959964 * 5e7_f64.sqrt())).abs() < 5.0,
            "{big}"
        );
    }

    #[test]
    fn the_lines_sit_at_the_levels_chosen() {
        let f = cars();
        let c = choices(&f);
        assert_eq!(c.along, "hp");
        assert_eq!(c.by, "wt");
        let chart = levels_chart(&f, &c).unwrap_or_default();
        assert_eq!(chart.lines.len(), 3);
        assert_eq!(chart.key, "Weight (1,000 lb)");
        let p = levels_reading(&f, &c);
        assert_eq!(
            p.lead,
            "At the same horsepower, no clear link between weight and the expected number of carburetors."
        );
        assert!(
            p.text
                .starts_with("At average horsepower (147), the expected number of carburetors is "),
            "{}",
            p.text
        );
        assert!(
            p.raw
                .starts_with("Lines at the average and a typical change either side"),
            "{}",
            p.raw
        );
        let t = levels_table(&f, &c).unwrap_or_default();
        assert_eq!(t.columns.len(), 3);
        assert_eq!(t.rows.len(), 3);
        assert!(
            t.example_lead.starts_with("Worked example: where the "),
            "{t:?}"
        );
        assert_eq!(t.example.len(), 4);
        assert!(
            t.example[0].starts_with("log count = 0.1388 + 0.004482 × weight"),
            "{t:?}"
        );
        assert!(t.example[3].starts_with("count     = e^("), "{t:?}");
        // the mean row's mean column is the count at the means
        let at_means: Vec<f64> = settings(&f).iter().map(|s| s.mean).collect();
        let mu = predict(&f, &at_means)
            .unwrap_or_else(|| panic!("no count"))
            .mu;
        assert_eq!(t.rows[1].1[1], count_text(mu));
        let mut same = c.clone();
        same.by = same.along.clone();
        assert_eq!(levels_chart(&f, &same), None);
    }

    #[test]
    fn the_table_is_written_as_apa_writes_it() {
        let f = cars();
        let t = table(&f).unwrap_or_else(|| panic!("no table"));
        assert_eq!(t.header, ["Predictor", "RR", "z", "p", "95% CI"]);
        // wt's rate ratio is within a tenth of 1: three decimals all round
        assert_eq!(
            t.rows.first().cloned().unwrap_or_default(),
            [
                "Weight (1,000 lb)",
                "1.004",
                "0.03",
                ".973",
                "[0.777, 1.298]"
            ]
        );
        assert_eq!(
            t.rows.get(1).cloned().unwrap_or_default(),
            ["Horsepower", "1.006", "3.34", "< .001", "[1.002, 1.009]"]
        );
        assert_eq!(
            t.note,
            "Note. N = 32. χ²(2) = 14.77, p < .001. RR = rate ratio for one unit more of the predictor; CI = confidence interval."
        );
        let mut off = f;
        off.offset = "log(days)".into();
        assert!(table(&off)
            .is_some_and(|t| t.note.ends_with(" The model has an offset (log(days)), so rate ratios compare rates, that is, counts for the same exposure.")));
        assert_eq!(ratio_text(0.00031, 2), "0.00031");
        assert_eq!(ratio_text(0.5, 3), "0.500");
        assert_eq!(ratio_text(12.345, 2), "12.35");
        assert_eq!(ratio_text(f64::NAN, 2), "NA");
        assert_eq!(count_text(1234.6), "1,235");
        assert_eq!(count_text(12.34), "12.3");
        assert_eq!(count_text(2.652), "2.65");
        assert_eq!(count_text(0.031), "0.031");
    }

    #[test]
    fn each_tile_has_its_code_and_the_plots_a_body_to_save() {
        let f = cars();
        let c = choices(&f);
        for viz in Viz::POISSON {
            let code = code(&f, viz, &c).unwrap_or_else(|| panic!("no code for {viz:?}"));
            assert_eq!(viz.is_plot(), code.body.is_some(), "{viz:?}");
            assert!(code.code.starts_with("local({\n  fit <- fit\n"), "{viz:?}");
        }
        let rr = code(&f, Viz::RateRatio, &c).unwrap_or_default();
        assert!(
            rr.code.contains("\"hp\" = \"Horsepower\\nper 10\""),
            "{}",
            rr.code
        );
        let lv_code = code(&f, Viz::CountAtLevels, &c).unwrap_or_default();
        assert!(
            lv_code.code.contains("expect(data.frame(hp = x, wt = v))"),
            "{}",
            lv_code.code
        );
        let what = code(&f, Viz::CountIf, &c).unwrap_or_default();
        assert!(
            what.code
                .contains("new <- data.frame(wt = 3.21725, hp = 146.6875)"),
            "{}",
            what.code
        );
        // the dots are in the code exactly when the window draws them
        assert!(code(&f, Viz::Count, &c)
            .unwrap_or_default()
            .code
            .contains("graphics::points"));
        let mut off = f.clone();
        off.offset = "log(days)".into();
        assert!(code(&off, Viz::Count, &c)
            .unwrap_or_default()
            .code
            .contains("graphics::points(mf$hp, seen"));
        assert!(code(&off, Viz::CountIf, &c)
            .unwrap_or_default()
            .code
            .contains("at these settings (one unit of days)"));
        assert_eq!(code(&f, Viz::Coef, &c), None);
        assert!(table_file(&f, "csv").is_some());
        assert!(sources(Viz::RateTable).contains(&ASA));
    }
}
