//! A linear model's numbers (P8.7.1): what `summary(lm(...))` holds, sent by
//! R beside the table of its coefficients so Results can link each term and
//! fit measure to a card that reads it for this model. R writes them in the
//! table file's `MODEL` section, one escaped field whose text is lines of
//! tab-separated fields:
//!
//! ```text
//! kind     lm
//! formula  <the model's formula>
//! response <name>  <variable label, or empty>
//! data     <the data frame's name, when the call names one plainly>
//! n        <rows used>
//! df       <model df>  <residual df>
//! r2 | adjr2 | sigma | tcrit | sdy   <number>
//! f        <F>  <its p>
//! rows     <the data frame's rows>
//! yrange   <the outcome's smallest>  <largest>, in the data frame
//! resid    <residuals' 1st quartile>  <median>  <3rd quartile>
//! biggest  <the residual furthest from 0>  <its row's name>
//! term     <name> <estimate> <se> <t> <p> <low> <high> <beta> <sd> <mean> <label>
//! object   <the model object `summary()` was given, or empty>     (P8.7.2)
//! call     <the model's call, when it may be run again, or empty>
//! check    <kind> <status> <number> <p> <df1> <df2> <cut> <word>
//! vif      <term> <VIF, or GVIF^(1/df)> <df>
//! case     <row name> <Cook's distance>
//! vcov     <term> <its covariance with each term, in term order>   (P8.7.3)
//! xrange   <term> <its smallest value in the data frame> <largest>
//! ```
//!
//! A logistic model (`summary(glm(..., family = binomial))` with the logit
//! link, P8.7o) sends `kind logit` and the same `formula`, `response`,
//! `data`, `n`, `rows`, `object`, `call` and `term` lines, with z in a term's
//! t place and a Wald interval (`tcrit` is `qnorm(0.975)`), and `df` is the
//! likelihood-ratio test's and the residuals'. Its fit:
//!
//! ```text
//! dev      <residual deviance>  <null deviance>  <null df>
//! aic      <AIC>
//! lr       <likelihood-ratio chi-square against the intercept alone>  <its p>
//! r2mf     <McFadden's pseudo R², for an outcome of 0/1 rows>
//! iter     <Fisher scoring iterations>
//! events   <rows with the outcome yes>  <"yes" in R's words>  <"no">
//! ```
//!
//! Its checks (P8.7o step 2) come in the same `check`, `vif`, `case`, `pt`
//! and `smooth` lines as a linear model's, with the kinds `separation`
//! (number: rows with a fitted probability of 0 or 1; df1: iterations; df2:
//! 1 when the fit converged; word: the term with the largest SE), `events`
//! (number: the rarer outcome's rows per coefficient; df1: those rows; df2:
//! the coefficients; cut: 10; word: the rarer outcome), `tangle`, `logit`
//! (Box and Tidwell's likelihood-ratio test; df1; word: the predictors
//! tested) and `influence` (as `pull`). A `pt` line's fitted value is then
//! the linear predictor and its residual the standardized deviance one, and
//! `edge <row name> <row number>` lines name the rows at 0 or 1.
//!
//! The `check` lines are the model checks (P8.7.2): `kind` is `spread`,
//! `normal`, `form`, `tangle` or `pull`, and `status` is `fine`, `look` or
//! `design`; see [`Check`].
//!
//! A Poisson model (`family = poisson`, log link, P8.7o Poisson) sends
//! `kind poisson` with the same lines as a logistic model's but `r2mf` and
//! `events`, and no `object` or `call` (its checks and shelf
//! are on hold). Its own lines:
//!
//! ```text
//! offset   <the offset as the call writes it, `log(days)`, when it has one>
//! pearson  <Pearson's chi-square>        (over the residual df on `df`)
//! counts   <zeros> <rows> <mean> <largest> <zeros the model expects>   (the outcome's counts)
//! obsy     <count> ...                                                  (step 3, up to 200 rows)
//! obsx     <predictor> <value> ...                                      (step 3)
//! ```
//!
//! The shelf's lines, as a logistic model's: `vcov`, `xrange` and `xq`.
//!
//! A negative binomial model (`MASS::glm.nb`, log link, P8.7o negative
//! binomial) sends `kind negbin` with a Poisson model's lines and
//! `theta <theta> <its SE> <LR chi-square against Poisson> <p, halved>`.
//!
//! Numbers are R's to 15 significant digits, `NA` when R had none. A term
//! whose own numbers are missing is left out (it gets no card), and anything
//! that does not read gives no facts at all: the table is then shown as
//! before. Nothing here trusts the text: lengths and counts are capped.

mod names;
pub use names::{FactorKind, FactorVar, NumberVar};

/// What one coefficient stands for (N1, N6).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// A slope: each 1 more of the predictor.
    #[default]
    Number,
    /// One group against the base group (a category's level, or a 0/1
    /// variable's 1 against its 0), in words: "south", "east".
    Group { this: String, base: String },
    /// An interaction, a square or an ordered trend: named only.
    Other,
}

/// Most terms read.
pub const MAX_TERMS: usize = 500;
/// Longest name or label kept, in characters.
const MAX_WORDS: usize = 200;
/// Longest model call kept, in characters; a longer one is dropped.
const MAX_CALL: usize = 1000;
/// Most rows of the covariance matrix read.
const MAX_COV: usize = 30;
/// Most cases that pull the line read.
pub const MAX_CASES: usize = 20;
/// Most rows, normal Q–Q points and smooth points read for the checks'
/// pictures.
pub const MAX_POINTS: usize = 2000;
pub const MAX_QQ: usize = 500;
pub const MAX_SMOOTH: usize = 100;
/// Most calibration groups read.
pub const MAX_CAL: usize = 10;
/// Most binned-residual groups read.
pub const MAX_BINS: usize = 20;
/// Most groups or counts a Poisson model's pictures hold (P8.7o Poisson).
pub const MAX_GROUPS: usize = 12;
/// Most rows' counts read for the counts seen as dots (P8.7o Poisson).
pub const MAX_OBS: usize = 200;

/// Which kind of model the numbers are from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModelKind {
    /// `lm()`: the `kind lm` lines.
    #[default]
    Linear,
    /// `glm(..., family = binomial)` with the logit link (P8.7o): the
    /// `kind logit` lines. A term's `t` is then its z, its interval the Wald
    /// one, and `t_crit` is `qnorm(0.975)`.
    Logistic,
    /// `glm(..., family = poisson)` with the log link (P8.7o Poisson): the
    /// `kind poisson` lines, a term's `t` its z and its interval the Wald
    /// one, as for a logistic model.
    Poisson,
    /// `MASS::glm.nb` with the log link (P8.7o negative binomial): the
    /// `kind negbin` lines, a Poisson model's with `theta` besides.
    NegBin,
    /// `pscl::zeroinfl` with the logit link for the zero part (P8.7o
    /// zero-inflated): the `kind zeroinfl` lines hold the count part (log
    /// link, Poisson or, with `theta`, negative binomial), whose terms are
    /// rate ratios.
    ZeroInfl,
    /// The zero-inflation part of the same model: the `kind zeropart` lines,
    /// whose terms are log odds of being a case that can only show 0.
    ZeroPart,
}

/// A negative binomial model's theta (P8.7o negative binomial): the size
/// parameter of the distribution, which sets how far the variance runs past
/// the mean (variance = mean + mean² / theta), its standard error, and the
/// likelihood-ratio test of the extra spread against the Poisson model of
/// the same formula (its p halved, as the Poisson model sits on the edge).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Theta {
    pub value: f64,
    pub se: Option<f64>,
    pub lr: Option<f64>,
    pub lr_p: Option<f64>,
}

/// A zero-inflated model's share of cases the zero part says can only show
/// 0 (P8.7o zero-inflated): the average over the rows, and the smallest and
/// largest row's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZeroShare {
    pub mean: f64,
    pub min: f64,
    pub max: f64,
}

/// The counts a Poisson model's outcome holds, in the rows used (P8.7o
/// Poisson): how many are zero, their mean and largest, and how many zeros
/// the fitted model expects (the sum of `dpois(0, fitted)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CountFacts {
    pub zeros: f64,
    pub rows: f64,
    pub mean: f64,
    pub max: f64,
    pub expected_zeros: Option<f64>,
    /// The share of rows whose expected count is under 5 (P8.7o Poisson,
    /// step 2): where the chi-square approximation of a fit test is rough.
    pub small: Option<f64>,
}

/// The dispersion test's auxiliary regression (P8.7o Poisson, step 2): `a`
/// in Var = (1 + a) mean, its standard error and t (Cameron and Trivedi).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dispersion {
    pub alpha: f64,
    pub se: f64,
    pub t: f64,
}

/// What a linear (or logistic, P8.7o) model's summary says, as numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LmFacts {
    pub kind: ModelKind,
    pub formula: String,
    /// The response as the formula writes it (`mpg`, `log(mpg)`).
    pub response: String,
    /// Its variable label in the data frame, or empty.
    pub response_label: String,
    /// The data frame's name, or empty.
    pub data: String,
    /// Rows the model used.
    pub n: Option<f64>,
    /// Degrees of freedom of the model (the F test's first) and the residuals.
    pub df_model: Option<f64>,
    pub df_resid: Option<f64>,
    pub r2: Option<f64>,
    pub adj_r2: Option<f64>,
    /// The residual standard error.
    pub sigma: Option<f64>,
    pub f: Option<f64>,
    pub f_p: Option<f64>,
    /// `qt(0.975, df_resid)`: how many standard errors a 95% interval reaches.
    pub t_crit: Option<f64>,
    /// The response's standard deviation (for standardized slopes).
    pub sd_y: Option<f64>,
    /// The data frame's rows (more than `n` when some were left out).
    pub rows: Option<f64>,
    /// The outcome's smallest and largest value in the data frame.
    pub y_min: Option<f64>,
    pub y_max: Option<f64>,
    /// The residuals' quartiles.
    pub resid_q1: Option<f64>,
    pub resid_median: Option<f64>,
    pub resid_q3: Option<f64>,
    /// The residual furthest from zero, and its row's name.
    pub biggest: Option<f64>,
    pub biggest_row: String,
    pub terms: Vec<TermFacts>,
    /// The model object `summary()` was given (`fit`), or empty.
    pub object: String,
    /// The model's call as R deparses it, when it may be run again, or empty.
    pub call: String,
    /// Why R ran no checks, when it ran none on purpose: "weights" or
    /// "offset" (the usual residual checks assume each row counts the same).
    pub checks_skipped: String,
    /// The model checks, in the order R sent them (P8.7.2).
    pub checks: Vec<Check>,
    /// Each term's variance inflation factor.
    pub vifs: Vec<Vif>,
    /// The cases that pull the line, the largest Cook's distance first.
    pub cases: Vec<Case>,
    /// What the checks' pictures draw: rows (2000 at most, evenly spread),
    /// the normal Q–Q points (theoretical, sample), the Q–Q line's intercept
    /// and slope, and a lowess smooth of the standardized residuals on the
    /// fitted values.
    pub points: Vec<Point>,
    pub qq: Vec<[f64; 2]>,
    pub qq_line: Option<(f64, f64)>,
    pub smooth: Vec<[f64; 2]>,
    /// The residuals' shape.
    pub shape: Option<Shape>,
    /// The coefficients' covariance matrix, one row per term in the order R
    /// sent them (P8.7.3); empty when R sent none that lines up.
    pub cov: Vec<(String, Vec<f64>)>,
    /// Each numeric predictor's smallest and largest value in the data frame.
    pub ranges: Vec<(String, f64, f64)>,
    /// A logistic model's fit (P8.7o): the residual and null deviance and
    /// the null's degrees of freedom, AIC, the likelihood-ratio test against
    /// the intercept alone and its p, McFadden's pseudo R² (only for an
    /// outcome of 0/1 rows), and the Fisher scoring iterations.
    pub deviance: Option<f64>,
    pub null_deviance: Option<f64>,
    pub df_null: Option<f64>,
    pub aic: Option<f64>,
    pub lr: Option<f64>,
    pub lr_p: Option<f64>,
    pub mcfadden: Option<f64>,
    pub iter: Option<f64>,
    /// Rows whose outcome is yes, and the outcome's "yes" and "no" as R
    /// names them (a factor's second and first level, `TRUE`, or `1`).
    pub events: Option<f64>,
    pub yes: String,
    pub no: String,
    /// A logistic model's rows whose fitted probability is 0 or 1, with
    /// their row number among the rows used (P8.7o step 2).
    pub edges: Vec<(String, Option<usize>)>,
    /// Each numeric predictor's quartiles in the rows the model used (P8.7o
    /// step 3).
    pub quartiles: Vec<(String, [f64; 3])>,
    /// A logistic model's calibration groups: each group's average fitted
    /// chance, the share of it that was yes, and its rows (P8.7o step 3).
    pub calibration: Vec<[f64; 3]>,
    /// The Wilson 95% interval of each calibration group's share, one for
    /// each of [`LmFacts::calibration`] (P8.7o.3).
    pub calibration_ci: Vec<[f64; 2]>,
    /// A logistic model's binned residuals: each group's average fitted
    /// chance, average miss, rows, and the 95% bound of the miss (P8.7o.3).
    pub bins: Vec<[f64; 4]>,
    /// A Poisson model's offset as R's call writes it (`log(days)`), or
    /// empty when it has none (P8.7o Poisson).
    pub offset: String,
    /// Pearson's chi-square of a Poisson model, over the residual degrees of
    /// freedom in [`LmFacts::df_resid`].
    pub pearson: Option<f64>,
    /// The outcome's counts (zeros, mean, variance, largest), when R could
    /// see the fitted model.
    pub counts: Option<CountFacts>,
    /// The dispersion test's regression (P8.7o Poisson, step 2).
    pub dispersion: Option<Dispersion>,
    /// A Poisson model's rows put in groups by fitted count: each group's
    /// average fitted count, average squared miss and rows (step 2).
    pub spread: Vec<[f64; 3]>,
    /// A count from 0 up, the rows observed with it and the rows the model
    /// expects with it (step 2).
    pub count_table: Vec<[f64; 3]>,
    /// Up to 200 rows' counts (divided by each row's exposure when the model
    /// has an offset, so rates) and each numeric predictor's values, in the
    /// rows' order, for the counts seen as dots (step 3).
    pub obs_y: Vec<f64>,
    pub obs_x: Vec<(String, Vec<f64>)>,
    /// A negative binomial model's theta (P8.7o negative binomial).
    pub theta: Option<Theta>,
    /// A zero-inflated model's chance of an always-zero case (P8.7o
    /// zero-inflated).
    pub zero_share: Option<ZeroShare>,
    /// A zero-inflated model's zero part (P8.7o zero-inflated shelf): its
    /// terms, and the joint covariance of the count terms followed by the
    /// zero terms (`jvcov`), so an expected count can be worked on both.
    pub zero_terms: Vec<TermFacts>,
    pub jcov: Vec<(String, Vec<f64>)>,
    /// A zero-inflated model's log likelihood and the numbers it estimated.
    pub loglik: Option<(f64, f64)>,
    /// The predictors that are categories, and the numeric ones that are 0/1
    /// or look like codes for groups (sweep 2026-12-15, N1): what
    /// [`TermFacts::part`] is worked out from.
    pub factors: Vec<names::FactorVar>,
    pub numbers: Vec<names::NumberVar>,
    /// The terms R dropped as redundant: an exact combination of the others,
    /// shown as NA in the table, with no numbers of their own (sweep
    /// 2026-12-15, N3).
    pub aliased: Vec<String>,
}

/// One row as the checks' pictures draw it.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// Its row number among the rows the model used, from 1.
    pub row: usize,
    pub fitted: f64,
    /// The standardized residual.
    pub resid: f64,
    pub cooks: Option<f64>,
}

/// The residuals' shape, for the words under the pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Skewness: over 0 for a long upper tail.
    pub skew: f64,
    /// Excess kurtosis: over 0 for heavier tails than a normal curve.
    pub kurtosis: f64,
    /// The spread of the residuals in the top third of the fitted values
    /// over that in the bottom third.
    pub spread_ratio: Option<f64>,
}

/// What a model check looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckKind {
    /// The spread of the residuals: Breusch–Pagan.
    Spread,
    /// Normal residuals: Shapiro–Wilk.
    Normal,
    /// The functional form: Ramsey's RESET.
    Form,
    /// Predictors not tangled: the variance inflation factors.
    Tangle,
    /// Cases that pull the line: Cook's distance.
    Pull,
    /// A logistic model (P8.7o): fitted probabilities of 0 or 1, or a fit
    /// that did not converge.
    Separation,
    /// A logistic model: the rarer outcome's rows per coefficient.
    Events,
    /// A logistic model: a straight line in the logit, Box and Tidwell.
    Logit,
    /// A logistic model: cases that pull the fit, Cook's distance.
    Influence,
    /// A Poisson model (P8.7o Poisson, step 2): more spread than the mean,
    /// Pearson's chi-square over its df and a test of it.
    Dispersion,
    /// A Poisson model: the deviance goodness of fit of the counts.
    Counts,
    /// A Poisson model: zeros observed against zeros expected.
    Zeros,
    /// A Poisson model: the offset or exposure, named and not judged.
    Offset,
    /// A negative binomial model (P8.7o negative binomial): theta, and the
    /// likelihood-ratio test of the extra spread against a Poisson model.
    Theta,
    /// A zero-inflated model (P8.7o zero-inflated): whether the zero part is
    /// needed, Vuong's test of the model against the same counts without it.
    Inflation,
}

impl CheckKind {
    pub const ALL: [CheckKind; 15] = [
        CheckKind::Spread,
        CheckKind::Normal,
        CheckKind::Form,
        CheckKind::Tangle,
        CheckKind::Pull,
        CheckKind::Separation,
        CheckKind::Events,
        CheckKind::Logit,
        CheckKind::Influence,
        CheckKind::Dispersion,
        CheckKind::Counts,
        CheckKind::Zeros,
        CheckKind::Offset,
        CheckKind::Theta,
        CheckKind::Inflation,
    ];

    fn from_word(word: &str) -> Option<CheckKind> {
        Some(match word {
            "spread" => CheckKind::Spread,
            "normal" => CheckKind::Normal,
            "form" => CheckKind::Form,
            "tangle" => CheckKind::Tangle,
            "pull" => CheckKind::Pull,
            "separation" => CheckKind::Separation,
            "events" => CheckKind::Events,
            "logit" => CheckKind::Logit,
            "influence" => CheckKind::Influence,
            "dispersion" => CheckKind::Dispersion,
            "counts" => CheckKind::Counts,
            "zeros" => CheckKind::Zeros,
            "offset" => CheckKind::Offset,
            "theta" => CheckKind::Theta,
            "inflation" => CheckKind::Inflation,
            _ => return None,
        })
    }
}

/// What a check found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckStatus {
    Fine,
    /// Worth a look.
    Look,
    /// Flagged, but it comes from the design (x beside its square).
    Design,
}

/// One model check's numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub kind: CheckKind,
    pub status: CheckStatus,
    /// The test's number: BP, W, F, the largest VIF or the largest Cook's D.
    pub number: f64,
    pub p: Option<f64>,
    /// Degrees of freedom (BP's, RESET's two); for `pull`, how many cases
    /// are over the cut.
    pub df1: Option<f64>,
    pub df2: Option<f64>,
    /// The cut a number is judged by (4/n for Cook's distance).
    pub cut: Option<f64>,
    /// The term with the largest VIF, or the row with the largest Cook's D.
    pub word: String,
}

/// A term's variance inflation factor (GVIF^(1/df) for a term of several
/// columns).
#[derive(Clone, Debug, PartialEq)]
pub struct Vif {
    pub term: String,
    pub value: f64,
    pub df: f64,
}

/// A case that pulls the line.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub row: String,
    pub cooks: f64,
    /// Its row number among the rows the model used, from 1.
    pub index: Option<usize>,
}

// R's numbers are never NaN here (NA reads as `None`), so equality is
// reflexive, as `Eq` asks.
impl Eq for LmFacts {}

/// One coefficient.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TermFacts {
    /// As R names the coefficient (`wt`, `factor(cyl)6`, `(Intercept)`).
    pub name: String,
    pub estimate: f64,
    pub se: f64,
    pub t: f64,
    pub p: f64,
    /// The 95% interval.
    pub low: f64,
    pub high: f64,
    /// The standardized slope, for a plain numeric predictor.
    pub beta: Option<f64>,
    /// The predictor's standard deviation and mean.
    pub sd: Option<f64>,
    pub mean: Option<f64>,
    /// Its variable label, or empty.
    pub label: String,
    /// What the coefficient stands for: a slope, one group against the base
    /// group, or something else (an interaction, a square). The label above is
    /// filled in plain words for the last two (N1, N6).
    pub part: Part,
    /// A numeric predictor whose values look like codes for groups (value
    /// labels, or 3 to 5 whole numbers): a 1-unit step may mean nothing.
    pub codes: bool,
}

impl TermFacts {
    /// Whether this is the intercept.
    pub fn is_intercept(&self) -> bool {
        self.name == "(Intercept)"
    }

    /// Whether the 95% interval reaches zero: a null finding at the 5% level.
    pub fn is_null(&self) -> bool {
        self.low <= 0.0 && self.high >= 0.0
    }

    /// For a logistic model: the odds ratio and its 95% interval, the
    /// estimate and interval on the log-odds scale raised to e (P8.7o).
    /// `None` for a part that overflows.
    pub fn odds_ratio(&self) -> Option<(f64, f64, f64)> {
        let (r, lo, hi) = (self.estimate.exp(), self.low.exp(), self.high.exp());
        (r.is_finite() && lo.is_finite() && hi.is_finite()).then_some((r, lo, hi))
    }

    /// For a Poisson model: the rate ratio and its 95% interval, the log
    /// rate and its interval raised to e (P8.7o Poisson). `None` for a part
    /// that overflows.
    pub fn rate_ratio(&self) -> Option<(f64, f64, f64)> {
        self.odds_ratio()
    }
}

impl LmFacts {
    /// Whether these are a logistic model's numbers (P8.7o).
    pub fn is_logistic(&self) -> bool {
        self.kind == ModelKind::Logistic
    }

    /// Whether these are a Poisson model's numbers (P8.7o Poisson).
    pub fn is_poisson(&self) -> bool {
        self.kind == ModelKind::Poisson
    }

    /// Whether these are a negative binomial model's numbers (P8.7o negative
    /// binomial).
    pub fn is_negbin(&self) -> bool {
        self.kind == ModelKind::NegBin
    }

    /// Whether these are a model of counts, Poisson or negative binomial:
    /// the same cards, each with its own words for the spread.
    pub fn is_count(&self) -> bool {
        self.is_poisson() || self.is_negbin() || self.is_zeroinfl()
    }

    /// Whether these are the count part of a zero-inflated model (P8.7o
    /// zero-inflated).
    pub fn is_zeroinfl(&self) -> bool {
        self.kind == ModelKind::ZeroInfl
    }

    /// Whether these are the zero part of a zero-inflated model.
    pub fn is_zero_part(&self) -> bool {
        self.kind == ModelKind::ZeroPart
    }

    /// Whether the counts of a zero-inflated model are negative binomial
    /// (it has a theta) and not Poisson.
    pub fn is_zinb(&self) -> bool {
        self.is_zeroinfl() && self.theta.is_some()
    }

    /// The residual deviance over the residual degrees of freedom.
    pub fn deviance_per_df(&self) -> Option<f64> {
        let (d, df) = (self.deviance?, self.df_resid?);
        (df > 0.0).then_some(d / df).filter(|x| x.is_finite())
    }

    /// Pearson's chi-square over the residual degrees of freedom.
    pub fn pearson_per_df(&self) -> Option<f64> {
        let (x, df) = (self.pearson?, self.df_resid?);
        (df > 0.0).then_some(x / df).filter(|x| x.is_finite())
    }

    /// The term R names `name`.
    pub fn term(&self, name: &str) -> Option<&TermFacts> {
        self.terms.iter().find(|t| t.name == name)
    }

    /// The terms other than the intercept.
    pub fn slopes(&self) -> impl Iterator<Item = &TermFacts> {
        self.terms.iter().filter(|t| !t.is_intercept())
    }

    /// The covariance of the coefficients `a` and `b`, when R sent it.
    pub fn covariance(&self, a: &str, b: &str) -> Option<f64> {
        let j = self.cov.iter().position(|(name, _)| name == b)?;
        let (_, row) = self.cov.iter().find(|(name, _)| name == a)?;
        row.get(j).copied()
    }

    /// The predictor `name`'s quartiles in the rows the model used.
    pub fn quartiles(&self, name: &str) -> Option<[f64; 3]> {
        self.quartiles
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, q)| *q)
    }

    /// The predictor `name`'s smallest and largest value in the data frame.
    pub fn range(&self, name: &str) -> Option<(f64, f64)> {
        self.ranges
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, lo, hi)| (*lo, *hi))
    }

    /// The check of `kind`, when R sent one.
    pub fn check(&self, kind: CheckKind) -> Option<&Check> {
        self.checks.iter().find(|c| c.kind == kind)
    }
}

fn number(field: Option<&str>) -> Option<f64> {
    field?.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A row number from 1, as R sent it.
fn row_number(field: Option<&str>) -> Option<usize> {
    number(field)
        .filter(|r| *r >= 1.0 && *r <= 1e12 && r.fract() == 0.0)
        .map(|r| r as usize)
}

fn words(field: Option<&str>) -> String {
    field
        .unwrap_or_default()
        .trim()
        .chars()
        .take(MAX_WORDS)
        .collect()
}

/// Reads the `MODEL` text R wrote. `None` when it is not a linear model's.
pub fn parse_lm(text: &str) -> Option<LmFacts> {
    let mut facts = LmFacts::default();
    let mut kind = None;
    for line in text.lines() {
        let mut fields = line.split('\t');
        let key = fields.next().unwrap_or_default();
        let mut next = || fields.next();
        match key {
            "kind" => {
                kind = match next() {
                    Some("lm") => Some(ModelKind::Linear),
                    Some("logit") => Some(ModelKind::Logistic),
                    Some("poisson") => Some(ModelKind::Poisson),
                    Some("negbin") => Some(ModelKind::NegBin),
                    Some("zeroinfl") => Some(ModelKind::ZeroInfl),
                    Some("zeropart") => Some(ModelKind::ZeroPart),
                    _ => None,
                }
            }
            "dev" => {
                facts.deviance = number(next());
                facts.null_deviance = number(next());
                facts.df_null = number(next());
            }
            "aic" => facts.aic = number(next()),
            "lr" => {
                facts.lr = number(next());
                facts.lr_p = number(next()).filter(|p| (0.0..=1.0).contains(p));
            }
            "r2mf" => facts.mcfadden = number(next()),
            "offset" => facts.offset = words(next()),
            "theta" => {
                let value = number(next()).filter(|t| *t > 0.0);
                let se = number(next()).filter(|s| *s >= 0.0);
                let lr = number(next()).filter(|x| *x >= 0.0);
                let lr_p = number(next()).filter(|p| (0.0..=1.0).contains(p));
                facts.theta = value.map(|value| Theta {
                    value,
                    se,
                    lr,
                    lr_p,
                });
            }
            "zshare" => {
                let (mean, min, max) = (number(next()), number(next()), number(next()));
                if let (Some(mean), Some(min), Some(max)) = (mean, min, max) {
                    if (0.0..=1.0).contains(&min) && min <= mean && mean <= max && max <= 1.0 {
                        facts.zero_share = Some(ZeroShare { mean, min, max });
                    }
                }
            }
            "loglik" => {
                let (value, df) = (number(next()), number(next()));
                if let (Some(value), Some(df)) = (value, df) {
                    if df >= 1.0 {
                        facts.loglik = Some((value, df));
                    }
                }
            }
            "pearson" => facts.pearson = number(next()).filter(|x| *x >= 0.0),
            "counts" => {
                let mut n = || number(next());
                let (zeros, rows, mean, max, expected) = (n(), n(), n(), n(), n());
                let small = n();
                if let (Some(zeros), Some(rows), Some(mean), Some(max)) = (zeros, rows, mean, max) {
                    if rows >= 1.0 && (0.0..=rows).contains(&zeros) && mean >= 0.0 && max >= 0.0 {
                        facts.counts = Some(CountFacts {
                            zeros,
                            rows,
                            mean,
                            max,
                            expected_zeros: expected.filter(|e| (0.0..=rows).contains(e)),
                            small: small.filter(|s| (0.0..=1.0).contains(s)),
                        });
                    }
                }
            }
            "disp" => {
                let (alpha, se, t) = (number(next()), number(next()), number(next()));
                if let (Some(alpha), Some(se), Some(t)) = (alpha, se, t) {
                    facts.dispersion = Some(Dispersion { alpha, se, t });
                }
            }
            "var" if facts.spread.len() < MAX_GROUPS => {
                let (mean, var, n) = (number(next()), number(next()), number(next()));
                if let (Some(mean), Some(var), Some(n)) = (mean, var, n) {
                    if mean > 0.0 && var >= 0.0 && n > 0.0 {
                        facts.spread.push([mean, var, n]);
                    }
                }
            }
            "cnt" if facts.count_table.len() < MAX_GROUPS => {
                let (value, seen, expected) = (number(next()), number(next()), number(next()));
                if let (Some(value), Some(seen), Some(expected)) = (value, seen, expected) {
                    if value >= 0.0 && value.fract() == 0.0 && seen >= 0.0 && expected >= 0.0 {
                        facts.count_table.push([value, seen, expected]);
                    }
                }
            }
            "obsy" if facts.obs_y.is_empty() => {
                facts.obs_y = std::iter::from_fn(&mut next)
                    .map_while(|x| number(Some(x)))
                    .take(MAX_OBS)
                    .collect();
            }
            "obsx" if facts.obs_x.len() < MAX_COV => {
                let name = words(next());
                let values: Vec<f64> = std::iter::from_fn(&mut next)
                    .map_while(|x| number(Some(x)))
                    .take(MAX_OBS)
                    .collect();
                if !name.is_empty() {
                    facts.obs_x.push((name, values));
                }
            }
            "iter" => facts.iter = number(next()),
            "events" => {
                facts.events = number(next()).filter(|e| *e >= 0.0);
                facts.yes = words(next());
                facts.no = words(next());
            }
            "formula" => facts.formula = words(next()),
            "response" => {
                facts.response = words(next());
                facts.response_label = words(next());
            }
            "data" => facts.data = words(next()),
            "n" => facts.n = number(next()),
            "df" => {
                facts.df_model = number(next());
                facts.df_resid = number(next());
            }
            "r2" => facts.r2 = number(next()),
            "adjr2" => facts.adj_r2 = number(next()),
            "sigma" => facts.sigma = number(next()),
            "f" => {
                facts.f = number(next());
                facts.f_p = number(next());
            }
            "tcrit" => facts.t_crit = number(next()),
            "sdy" => facts.sd_y = number(next()),
            "rows" => facts.rows = number(next()),
            "yrange" => {
                facts.y_min = number(next());
                facts.y_max = number(next());
            }
            "resid" => {
                facts.resid_q1 = number(next());
                facts.resid_median = number(next());
                facts.resid_q3 = number(next());
            }
            "biggest" => {
                facts.biggest = number(next());
                facts.biggest_row = words(next());
            }
            "object" => facts.object = words(next()),
            "skipped" => {
                if let Some(w @ ("weights" | "offset")) = next() {
                    facts.checks_skipped = w.to_string();
                }
            }
            "call" => {
                let call = next().unwrap_or_default().trim();
                if call.chars().count() <= MAX_CALL && !call.chars().any(char::is_control) {
                    facts.call = call.to_string();
                }
            }
            "check" if facts.checks.len() < CheckKind::ALL.len() => {
                let kind = next().and_then(CheckKind::from_word);
                let status = match next() {
                    Some("fine") => Some(CheckStatus::Fine),
                    Some("look") => Some(CheckStatus::Look),
                    Some("design") => Some(CheckStatus::Design),
                    _ => None,
                };
                let mut n = || number(next());
                let (value, p, df1, df2, cut) = (n(), n(), n(), n(), n());
                let word = words(next());
                if let (Some(kind), Some(status), Some(value)) = (kind, status, value) {
                    if facts.check(kind).is_none() {
                        facts.checks.push(Check {
                            kind,
                            status,
                            number: value,
                            p: p.filter(|p| (0.0..=1.0).contains(p)),
                            df1,
                            df2,
                            cut,
                            word,
                        });
                    }
                }
            }
            "vif" if facts.vifs.len() < MAX_TERMS => {
                let term = words(next());
                let (value, df) = (number(next()), number(next()));
                if let (false, Some(value), Some(df)) = (term.is_empty(), value, df) {
                    facts.vifs.push(Vif { term, value, df });
                }
            }
            "xq" if facts.quartiles.len() < MAX_TERMS => {
                let name = words(next());
                let (a, b, c) = (number(next()), number(next()), number(next()));
                if let (false, Some(a), Some(b), Some(c)) = (name.is_empty(), a, b, c) {
                    if a <= b && b <= c {
                        facts.quartiles.push((name, [a, b, c]));
                    }
                }
            }
            "cal" if facts.calibration.len() < MAX_CAL => {
                let (p, obs, n) = (number(next()), number(next()), number(next()));
                let (lo, hi) = (number(next()), number(next()));
                if let (Some(p), Some(obs), Some(n), Some(lo), Some(hi)) = (p, obs, n, lo, hi) {
                    let unit = 0.0..=1.0;
                    if unit.contains(&p)
                        && unit.contains(&obs)
                        && n > 0.0
                        && unit.contains(&lo)
                        && unit.contains(&hi)
                        && lo <= hi
                    {
                        facts.calibration.push([p, obs, n]);
                        facts.calibration_ci.push([lo, hi]);
                    }
                }
            }
            "bin" if facts.bins.len() < MAX_BINS => {
                let (p, miss, n, bound) = (
                    number(next()),
                    number(next()),
                    number(next()),
                    number(next()),
                );
                if let (Some(p), Some(miss), Some(n), Some(bound)) = (p, miss, n, bound) {
                    if (0.0..=1.0).contains(&p)
                        && (-1.0..=1.0).contains(&miss)
                        && n > 0.0
                        && bound >= 0.0
                    {
                        facts.bins.push([p, miss, n, bound]);
                    }
                }
            }
            "edge" if facts.edges.len() < MAX_CASES => {
                let row = words(next());
                let index = row_number(next());
                if !row.is_empty() {
                    facts.edges.push((row, index));
                }
            }
            "case" if facts.cases.len() < MAX_CASES => {
                let row = words(next());
                let cooks = number(next());
                let index = row_number(next());
                if let (false, Some(cooks)) = (row.is_empty(), cooks) {
                    facts.cases.push(Case { row, cooks, index });
                }
            }
            "pt" if facts.points.len() < MAX_POINTS => {
                let row = row_number(next());
                let (fitted, resid, cooks) = (number(next()), number(next()), number(next()));
                if let (Some(row), Some(fitted), Some(resid)) = (row, fitted, resid) {
                    facts.points.push(Point {
                        row,
                        fitted,
                        resid,
                        cooks,
                    });
                }
            }
            "qq" if facts.qq.len() < MAX_QQ => {
                if let (Some(x), Some(y)) = (number(next()), number(next())) {
                    facts.qq.push([x, y]);
                }
            }
            "qqline" => {
                if let (Some(a), Some(b)) = (number(next()), number(next())) {
                    facts.qq_line = Some((a, b));
                }
            }
            "smooth" if facts.smooth.len() < MAX_SMOOTH => {
                if let (Some(x), Some(y)) = (number(next()), number(next())) {
                    facts.smooth.push([x, y]);
                }
            }
            "shape" => {
                if let (Some(skew), Some(kurtosis)) = (number(next()), number(next())) {
                    facts.shape = Some(Shape {
                        skew,
                        kurtosis,
                        spread_ratio: number(next()).filter(|r| *r > 0.0),
                    });
                }
            }
            "vcov" if facts.cov.len() < MAX_COV => {
                let name = words(next());
                let row: Vec<f64> = std::iter::from_fn(&mut next)
                    .map_while(|x| number(Some(x)))
                    .collect();
                if !name.is_empty() {
                    facts.cov.push((name, row));
                }
            }
            "jvcov" if facts.jcov.len() < MAX_COV => {
                let name = words(next());
                let row: Vec<f64> = std::iter::from_fn(&mut next)
                    .map_while(|x| number(Some(x)))
                    .collect();
                if !name.is_empty() {
                    facts.jcov.push((name, row));
                }
            }
            "xrange" if facts.ranges.len() < MAX_TERMS => {
                let name = words(next());
                let (lo, hi) = (number(next()), number(next()));
                if let (false, Some(lo), Some(hi)) = (name.is_empty(), lo, hi) {
                    if lo <= hi {
                        facts.ranges.push((name, lo, hi));
                    }
                }
            }
            "fvar" if facts.factors.len() < MAX_TERMS => {
                if let Some(v) = names::FactorVar::read(&mut next) {
                    facts.factors.push(v);
                }
            }
            "aliased" if facts.aliased.len() < MAX_TERMS => {
                let name = words(next());
                if !name.is_empty() {
                    facts.aliased.push(name);
                }
            }
            "nvar" if facts.numbers.len() < MAX_TERMS => {
                if let Some(v) = names::NumberVar::read(&mut next) {
                    facts.numbers.push(v);
                }
            }
            "term" | "zterm" if facts.terms.len() < MAX_TERMS => {
                let name = words(next());
                let mut n = || number(next());
                let (estimate, se, t, p, low, high) = (n(), n(), n(), n(), n(), n());
                let (beta, sd, mean) = (n(), n(), n());
                let label = words(next());
                if let (Some(estimate), Some(se), Some(t), Some(p), Some(low), Some(high)) =
                    (estimate, se, t, p, low, high)
                {
                    if !name.is_empty() && (0.0..=1.0).contains(&p) && low <= high {
                        let into = if key == "zterm" {
                            &mut facts.zero_terms
                        } else {
                            &mut facts.terms
                        };
                        into.push(TermFacts {
                            name,
                            estimate,
                            se,
                            t,
                            p,
                            low,
                            high,
                            beta,
                            sd,
                            mean,
                            label,
                            ..TermFacts::default()
                        });
                    }
                }
            }
            _ => {}
        }
    }
    // a covariance that is not square, or does not name the terms in order,
    // is no covariance
    let square = facts.cov.len() == facts.terms.len()
        && facts
            .cov
            .iter()
            .zip(&facts.terms)
            .all(|((name, row), t)| *name == t.name && row.len() == facts.terms.len());
    if !square {
        facts.cov.clear();
    }
    // the joint covariance is kept only when it is square over the count
    // terms and then the zero terms, in order
    let names: Vec<&str> = facts
        .terms
        .iter()
        .chain(&facts.zero_terms)
        .map(|t| t.name.as_str())
        .collect();
    let joint = facts.jcov.len() == names.len()
        && facts
            .jcov
            .iter()
            .zip(&names)
            .all(|((name, row), n)| name == n && row.len() == names.len());
    if !joint {
        facts.jcov.clear();
    }
    // the counts' points are drawn only when every predictor has one for each
    // count
    if facts
        .obs_x
        .iter()
        .any(|(_, v)| v.len() != facts.obs_y.len())
    {
        facts.obs_y.clear();
        facts.obs_x.clear();
    }
    names::name_terms(&mut facts);
    facts.kind = kind?;
    (!facts.terms.is_empty()).then_some(facts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MTCARS: &str = "kind\tlm\n\
        formula\tmpg ~ wt + hp + drat\n\
        response\tmpg\tMiles per gallon\n\
        data\tcars\n\
        n\t32\n\
        df\t3\t28\n\
        r2\t0.836879050234795\n\
        adjr2\t0.819401805617095\n\
        sigma\t2.56126284913069\n\
        f\t47.8839238415892\t3.76830236826147e-11\n\
        tcrit\t2.04840714179524\n\
        sdy\t6.0269480520891\n\
        rows\t32\n\
        yrange\t10.4\t33.9\n\
        resid\t-1.83743272017268\t-0.509922938073589\t0.968136907997376\n\
        biggest\t5.70783262075688\tToyota Corolla\n\
        term\t(Intercept)\t29.3949344581365\t6.15630336511379\t4.77477029879816\t5.13367815303997e-05\t16.7843186779793\t42.0055502382936\tNA\tNA\tNA\t\n\
        term\twt\t-3.22795405462965\t0.796398311619574\t-4.05319047960462\t0.00036429613462881\t-4.85930204386486\t-1.59660606539444\t-0.524048928758645\t0.978457442989742\t3.21725\tWeight (1,000 lb)\n\
        term\thp\t-0.0322304032498208\t0.00892454338118451\t-3.61143443123059\t0.00117841456578498\t-0.0505115016491007\t-0.013949304850541\t-0.366654711518428\t68.5628684893219\t146.6875\t\n\
        term\tdrat\t1.61504853615887\t1.22698265641299\t1.31627658118686\t0.198755387404911\t-0.898311500096409\t4.12840857241414\t0.143278505562619\t0.534678736071075\t3.5965625\t\n\
        object\tfit\n\
        call\tlm(formula = mpg ~ wt + hp + drat, data = cars)\n\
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

    /// The mtcars model's numbers and checks, as R 4.4.3 sends them.
    fn mtcars() -> LmFacts {
        parse_lm(MTCARS).unwrap_or_default()
    }

    #[test]
    fn a_models_checks_read_back() {
        let f = mtcars();
        assert_eq!(f.object, "fit");
        assert_eq!(f.call, "lm(formula = mpg ~ wt + hp + drat, data = cars)");
        assert_eq!(f.checks.len(), 5);
        let spread = f.check(CheckKind::Spread).cloned();
        let spread = spread.unwrap_or_else(|| panic!("no spread check"));
        assert_eq!(spread.status, CheckStatus::Fine);
        assert_eq!(spread.df1, Some(3.0));
        assert!(spread.p.is_some_and(|p| (p - 0.6597).abs() < 1e-4));
        assert_eq!(
            f.check(CheckKind::Form).map(|c| (c.status, c.df2)),
            Some((CheckStatus::Look, Some(26.0)))
        );
        assert_eq!(
            f.check(CheckKind::Tangle).map(|c| c.word.as_str()),
            Some("wt")
        );
        assert_eq!(f.vifs.len(), 3);
        let pull = f.check(CheckKind::Pull).cloned();
        let pull = pull.unwrap_or_else(|| panic!("no pull check"));
        assert_eq!((pull.df1, pull.cut), (Some(4.0), Some(0.125)));
        let rows: Vec<&str> = f.cases.iter().map(|c| c.row.as_str()).collect();
        assert_eq!(
            rows,
            [
                "Chrysler Imperial",
                "Maserati Bora",
                "Toyota Corolla",
                "Lotus Europa"
            ]
        );
    }

    #[test]
    fn odd_checks_are_left_out() {
        let base = "kind\tlm\nterm\tx\t1\t1\t1\t0.5\t0\t2\n";
        let f = parse_lm(&format!(
            "{base}check\tnope\tfine\t1\ncheck\tspread\tmaybe\t1\ncheck\tform\tlook\tNA\n\
             check\tnormal\tlook\t0.9\t7\ncheck\tnormal\tfine\t0.9\t0.5\n\
             vif\t\t2\t1\nvif\tx\tInf\t1\ncase\t\t0.3\ncase\ta\tabc\n\
             call\t{}\n",
            "x".repeat(MAX_CALL + 1)
        ))
        .unwrap_or_default();
        // one normal check (the first), its p of 7 dropped
        assert_eq!(f.checks.len(), 1);
        assert_eq!(f.checks.first().map(|c| c.p), Some(None));
        assert!(f.vifs.is_empty() && f.cases.is_empty());
        assert!(f.call.is_empty(), "a call too long to trust");
        let many: String = std::iter::once(base.to_string())
            .chain((0..100).map(|i| format!("case\tr{i}\t0.5\n")))
            .collect();
        assert_eq!(parse_lm(&many).unwrap_or_default().cases.len(), MAX_CASES);
    }

    #[test]
    fn the_pictures_numbers_read_back_and_odd_ones_are_left_out() {
        let text = concat!(
            "kind\tlm\n",
            "term\tx\t1\t1\t1\t0.5\t0\t2\n",
            "case\tChrysler Imperial\t0.35\t17\n",
            "case\tOdd\t0.2\t1.5\n",
            "pt\t1\t22.1\t-0.4\t0.01\n",
            "pt\t2\t21.0\t0.3\tNA\n",
            "pt\t0\t20\t0.1\t0.1\n",
            "pt\t3\tNA\t0.1\t0.1\n",
            "qq\t-1.2\t-1.5\n",
            "qqline\t-0.19\t0.86\n",
            "smooth\t9.8\t0.88\n",
            "shape\t0.9\t0.08\t1.56\n",
        );
        let f = parse_lm(text).unwrap_or_default();
        assert_eq!(f.cases.first().and_then(|c| c.index), Some(17));
        assert_eq!(f.cases.get(1).map(|c| c.index), Some(None));
        assert_eq!(f.points.len(), 2);
        assert_eq!(f.points.get(1).map(|p| p.cooks), Some(None));
        assert_eq!((f.qq.len(), f.smooth.len()), (1, 1));
        assert_eq!(f.qq_line, Some((-0.19, 0.86)));
        assert_eq!(f.shape.map(|s| s.spread_ratio), Some(Some(1.56)));
        let mut many = String::from("kind\tlm\nterm\tx\t1\t1\t1\t0.5\t0\t2\n");
        for i in 1..=MAX_POINTS + 5 {
            many.push_str(&format!("pt\t{i}\t1\t1\t1\n"));
        }
        assert_eq!(parse_lm(&many).unwrap_or_default().points.len(), MAX_POINTS);
    }

    #[test]
    fn a_linear_models_numbers_read_back() {
        let f = parse_lm(MTCARS).unwrap_or_default();
        assert_eq!(f.formula, "mpg ~ wt + hp + drat");
        assert_eq!(f.response_label, "Miles per gallon");
        assert_eq!(f.data, "cars");
        assert_eq!(f.n, Some(32.0));
        assert_eq!((f.df_model, f.df_resid), (Some(3.0), Some(28.0)));
        assert_eq!(f.terms.len(), 4);
        assert_eq!(
            (f.rows, f.y_min, f.y_max),
            (Some(32.0), Some(10.4), Some(33.9))
        );
        assert_eq!(f.resid_q3, Some(0.968136907997376));
        assert_eq!(f.biggest_row, "Toyota Corolla");
        let wt = f.term("wt").cloned().unwrap_or_default();
        assert_eq!(wt.label, "Weight (1,000 lb)");
        assert!(!wt.is_null());
        assert!(f.term("drat").is_some_and(TermFacts::is_null));
        assert!(f.term("(Intercept)").is_some_and(|t| t.beta.is_none()));
        assert_eq!(f.slopes().count(), 3);
    }

    #[test]
    fn the_covariance_and_ranges_read_back_and_odd_ones_are_left_out() {
        let terms = "term\ta\t1\t1\t1\t0.5\t0\t2\nterm\tb\t1\t1\t1\t0.5\t0\t2\n";
        let ok = format!(
            "kind\tlm\n{terms}vcov\ta\t4\t-1\nvcov\tb\t-1\t2\nxrange\tb\t1.5\t9\nxrange\tc\t3\t1\nxrange\td\tx\t1\n"
        );
        let f = parse_lm(&ok).unwrap_or_default();
        assert_eq!(f.covariance("a", "b"), Some(-1.0));
        assert_eq!(f.covariance("b", "b"), Some(2.0));
        assert_eq!(f.covariance("a", "z"), None);
        assert_eq!(f.range("b"), Some((1.5, 9.0)));
        assert_eq!(f.range("c"), None, "upside-down range");
        assert_eq!(f.range("d"), None, "not a number");
        // a matrix that is short, out of order or not numbers is no matrix
        for bad in [
            "vcov\ta\t4\t-1\n",
            "vcov\tb\t4\t-1\nvcov\ta\t-1\t2\n",
            "vcov\ta\t4\nvcov\tb\t-1\t2\n",
            "vcov\ta\t4\tx\nvcov\tb\t-1\t2\n",
        ] {
            let f = parse_lm(&format!("kind\tlm\n{terms}{bad}")).unwrap_or_default();
            assert!(f.cov.is_empty(), "{bad}");
        }
        // at most 30 rows are read
        let many: String = std::iter::once("kind\tlm\n".to_string())
            .chain((0..40).map(|i| format!("vcov\tx{i}\t1\n")))
            .chain(std::iter::once(terms.to_string()))
            .collect();
        assert!(parse_lm(&many).unwrap_or_default().cov.is_empty());
    }
    #[test]
    fn calibration_groups_and_binned_residuals_read_back_and_odd_ones_are_left_out() {
        let terms = "term\ta\t1\t1\t1\t0.5\t0\t2\n";
        let text = format!(
            "kind\tlogit\n{terms}\
             cal\t0.4\t0.6\t5\t0.23\t0.88\n\
             cal\t0.4\t0.6\t5\t0.9\t0.2\n\
             cal\t0.4\t0.6\t5\n\
             cal\t0.4\t1.6\t5\t0.2\t0.9\n\
             bin\t0.12\t0.018\t7\t0.24\n\
             bin\t0.12\t-1.5\t7\t0.24\n\
             bin\t0.12\t0.018\t0\t0.24\n\
             bin\t0.12\t0.018\t7\t-0.1\n"
        );
        let f = parse_lm(&text).unwrap_or_default();
        assert_eq!(f.calibration, [[0.4, 0.6, 5.0]]);
        assert_eq!(f.calibration_ci, [[0.23, 0.88]]);
        assert_eq!(f.bins, [[0.12, 0.018, 7.0, 0.24]]);
        // at most 20 groups are read
        let many: String = std::iter::once(format!("kind\tlogit\n{terms}"))
            .chain((0..30).map(|_| "bin\t0.5\t0\t3\t0.1\n".to_string()))
            .collect();
        assert_eq!(parse_lm(&many).unwrap_or_default().bins.len(), MAX_BINS);
    }
    #[test]
    fn odd_text_gives_no_facts_and_no_panic() {
        assert!(parse_lm("").is_none());
        assert!(parse_lm("kind\tglm\nterm\tx\t1\t1\t1\t0.5\t0\t2").is_none());
        assert!(parse_lm("kind\tlm").is_none(), "no terms");
        // a term short of numbers, a p above 1 and an upside-down interval are left out
        let f = parse_lm(
            "kind\tlm\nterm\tx\t1\nterm\ty\t1\t1\t1\t2\t0\t1\nterm\tz\t1\t1\t1\t0.5\t2\t1",
        );
        assert!(f.is_none());
        let f = parse_lm("kind\tlm\nterm\tx\t1\t1\t1\t0.5\t0\t2\tNA\tInf\tx\t\nr2\tabc");
        let f = f.unwrap_or_default();
        assert_eq!(f.terms.len(), 1);
        assert_eq!(f.r2, None);
        assert_eq!(f.terms.first().and_then(|t| t.sd), None);
        let long = format!(
            "kind\tlm\nformula\t{}\nterm\tx\t1\t1\t1\t0.5\t0\t2",
            "a".repeat(5000)
        );
        assert_eq!(parse_lm(&long).unwrap_or_default().formula.len(), MAX_WORDS);
        let many: String = std::iter::once("kind\tlm\n".to_string())
            .chain((0..1000).map(|i| format!("term\tx{i}\t1\t1\t1\t0.5\t0\t2\n")))
            .collect();
        assert_eq!(parse_lm(&many).unwrap_or_default().terms.len(), MAX_TERMS);
    }

    #[test]
    fn a_negative_binomial_models_theta_is_read_and_a_bad_one_is_dropped() {
        let base = "kind\tnegbin\nterm\tx\t1\t1\t1\t0.5\t0\t2\n";
        let f = parse_lm(&format!("{base}theta\t2.5\t0.4\t30\t0.0001\n")).unwrap_or_default();
        assert!(f.is_negbin() && f.is_count() && !f.is_poisson());
        assert_eq!(
            f.theta,
            Some(Theta {
                value: 2.5,
                se: Some(0.4),
                lr: Some(30.0),
                lr_p: Some(0.0001)
            })
        );
        // a theta that is not positive is no theta; a p above 1 is dropped
        assert_eq!(
            parse_lm(&format!("{base}theta\t0\t1\t1\t0.5\n"))
                .unwrap_or_default()
                .theta,
            None
        );
        let g = parse_lm(&format!("{base}theta\t3\tNA\t1\t7\n")).unwrap_or_default();
        assert_eq!(g.theta.map(|t| (t.se, t.lr_p)), Some((None, None)));
        assert!(
            parse_lm("kind\tpoisson\nterm\tx\t1\t1\t1\t0.5\t0\t2").is_some_and(|f| f.is_count())
        );
    }

    #[test]
    fn a_zero_inflated_models_two_parts_and_their_numbers_are_read() {
        let term = "term\tx\t1\t1\t1\t0.5\t0\t2\n";
        let f = parse_lm(&format!(
            "kind\tzeroinfl\n{term}theta\t2.3\t0.5\tNA\tNA\nzshare\t0.3\t0.1\t0.7\nloglik\t-614.8\t5\ncheck\tinflation\tlook\t-1.2\t0.11\t3\t5\t-1.5\t\n"
        ))
        .unwrap_or_default();
        assert!(f.is_zeroinfl() && f.is_zinb() && f.is_count() && !f.is_poisson());
        assert!(!f.is_zero_part() && !f.is_negbin() && !f.is_logistic());
        assert_eq!(
            f.zero_share,
            Some(ZeroShare {
                mean: 0.3,
                min: 0.1,
                max: 0.7
            })
        );
        assert_eq!(f.loglik, Some((-614.8, 5.0)));
        assert_eq!(
            f.check(CheckKind::Inflation).map(|c| c.status),
            Some(CheckStatus::Look)
        );
        // without a theta it is the Poisson counts
        let p = parse_lm(&format!("kind\tzeroinfl\n{term}")).unwrap_or_default();
        assert!(p.is_zeroinfl() && !p.is_zinb());
        // the zero part is its own model
        let z = parse_lm(&format!("kind\tzeropart\n{term}")).unwrap_or_default();
        assert!(z.is_zero_part() && !z.is_count());
        // a share that is out of order or a log likelihood on no numbers is dropped
        let bad = parse_lm(&format!(
            "kind\tzeroinfl\n{term}zshare\t0.9\t0.1\t0.5\nloglik\t-3\t0\n"
        ))
        .unwrap_or_default();
        assert_eq!((bad.zero_share, bad.loglik), (None, None));
        assert_eq!(CheckKind::ALL.len(), 15);
    }
}
