//! P8.7.1: cards that read a linear model's numbers in plain words. Results
//! links each term, number, star and fit measure of `summary(lm(...))` to one
//! of these. The words come from fixed rules over R's numbers
//! ([`LmFacts`]), never from a service: what it is, why it matters for this
//! model, what to watch out for, where to read more (RCraft's manual, and a
//! UCLA OARC page opened in the browser only on a click), and the sources.
//!
//! Exact p values are plain decimals, "p-value: 0.00036", never scientific
//! notation; below 0.00001 they read "p-value: < .00001" (the owner's rule,
//! 2026-12-07).

pub use rcraft_rproto::model::{CheckKind, LmFacts, Part, TermFacts};

/// The manual page the cards' Read more opens.
pub const MANUAL_PAGE: &str = "u-reading-a-model";

/// UCLA OARC's annotated regression output (checked 2026-12-07; listed in
/// `docs/network.md`). It is Stata's printout, read line by line, and the
/// same numbers as R's.
pub const UCLA_REGRESSION_OUTPUT: &str =
    "https://stats.oarc.ucla.edu/stata/output/regression-analysis/";

/// What a card is about.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    /// A coefficient (its name, estimate, standard error or t), by R's name.
    Term(String),
    /// A coefficient's significance stars: its exact p.
    Stars(String),
    Measure(Measure),
    /// One of the model checks (P8.7.2).
    Check(CheckKind),
}

/// The fit measures shown as tiles under the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Measure {
    R2,
    AdjR2,
    Sigma,
    F,
    /// A logistic model's residual deviance (P8.7o).
    Deviance,
    Aic,
    /// McFadden's pseudo R².
    PseudoR2,
    /// The likelihood-ratio test against the intercept alone.
    Lr,
    /// The rows the model used.
    Rows,
    /// A Poisson model's dispersion: Pearson's chi-square over the residual
    /// degrees of freedom (the residual deviance over them when R sent no
    /// Pearson number), a number to read, not a verdict (P8.7o Poisson).
    Dispersion,
    /// A negative binomial model's theta (P8.7o negative binomial): how far
    /// the variance runs past the mean.
    Theta,
    /// A zero-inflated model's chance of an always-zero case (P8.7o
    /// zero-inflated): the average over the rows.
    ZeroShare,
}

impl Measure {
    pub const ALL: [Measure; 4] = [Measure::R2, Measure::AdjR2, Measure::Sigma, Measure::F];
    /// A logistic model's tiles (P8.7o).
    pub const LOGIT: [Measure; 5] = [
        Measure::Deviance,
        Measure::Aic,
        Measure::PseudoR2,
        Measure::Lr,
        Measure::Rows,
    ];

    /// A Poisson model's tiles (P8.7o Poisson).
    pub const POISSON: [Measure; 5] = [
        Measure::Deviance,
        Measure::Aic,
        Measure::Lr,
        Measure::Dispersion,
        Measure::Rows,
    ];

    /// A negative binomial model's tiles (P8.7o negative binomial): theta in
    /// the place of the dispersion, which its variance already allows for.
    pub const NEGBIN: [Measure; 5] = [
        Measure::Deviance,
        Measure::Aic,
        Measure::Lr,
        Measure::Theta,
        Measure::Rows,
    ];

    /// A zero-inflated Poisson model's tiles (P8.7o zero-inflated).
    pub const ZEROINFL: [Measure; 4] = [
        Measure::Aic,
        Measure::ZeroShare,
        Measure::Dispersion,
        Measure::Rows,
    ];

    /// A zero-inflated negative binomial model's tiles: theta in the place
    /// of the dispersion.
    pub const ZINB: [Measure; 4] = [
        Measure::Aic,
        Measure::ZeroShare,
        Measure::Theta,
        Measure::Rows,
    ];

    /// The tiles a model of this kind gets.
    pub fn of(facts: &LmFacts) -> &'static [Measure] {
        if facts.is_zero_part() {
            &[]
        } else if facts.is_zinb() {
            &Measure::ZINB
        } else if facts.is_zeroinfl() {
            &Measure::ZEROINFL
        } else if facts.is_logistic() {
            &Measure::LOGIT
        } else if facts.is_negbin() {
            &Measure::NEGBIN
        } else if facts.is_poisson() {
            &Measure::POISSON
        } else {
            &Measure::ALL
        }
    }

    /// The tile's name.
    pub fn name(self) -> &'static str {
        match self {
            Measure::R2 => "R²",
            Measure::AdjR2 => "Adjusted R²",
            Measure::Sigma => "Residual SE",
            Measure::F => "F test",
            Measure::Deviance => "Deviance",
            Measure::Aic => "AIC",
            Measure::PseudoR2 => "McFadden R²",
            Measure::Lr => "LR test",
            Measure::Rows => "Rows used",
            Measure::Dispersion => "Dispersion",
            Measure::Theta => "Theta",
            Measure::ZeroShare => "Extra zeros",
        }
    }

    /// The measure's value in `facts`.
    pub fn value(self, facts: &LmFacts) -> Option<f64> {
        match self {
            Measure::R2 => facts.r2,
            Measure::AdjR2 => facts.adj_r2,
            Measure::Sigma => facts.sigma,
            Measure::F => facts.f,
            Measure::Deviance => facts.deviance,
            Measure::Aic => facts.aic,
            Measure::PseudoR2 => facts.mcfadden,
            Measure::Lr => facts.lr,
            Measure::Rows => facts.n,
            Measure::Dispersion => facts.pearson_per_df().or_else(|| facts.deviance_per_df()),
            Measure::Theta => facts.theta.map(|t| t.value),
            Measure::ZeroShare => facts.zero_share.map(|z| z.mean),
        }
    }

    /// The tile's value as shown: rows as a whole number, the rest to
    /// `places` decimals.
    pub fn shown(self, facts: &LmFacts, places: usize) -> Option<String> {
        let v = self.value(facts)?;
        Some(if self == Measure::Rows {
            whole(v)
        } else {
            num(v, places)
        })
    }
}

/// One line of numbers in a card: the number, what it is, and its reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub value: String,
    pub caption: String,
    pub text: String,
}

/// The colour of a note's dot: fine, worth a look, or neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warn,
    Plain,
}

/// A short paragraph under the numbers, after a dot: a bold lead, then text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub tone: Tone,
    pub lead: String,
    pub text: String,
}

/// A link to a page of RCraft's manual.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManualLink {
    pub slug: &'static str,
    /// The way there after "RCraft manual ›": the page › its section.
    pub label: String,
}

/// A link that leaves RCraft: opened in the browser only on a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elsewhere {
    pub url: &'static str,
    pub label: &'static str,
}

/// An explanation card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    /// Beside the title, dim: R's name and the model, or what a measure is.
    pub context: String,
    /// A pill at the right of the title line ("Usually not read on its own").
    pub badge: Option<String>,
    /// The answer in one bold line of everyday words, over the numbers, or
    /// empty (the plain-words cards, 2026-12-10).
    pub lead: String,
    pub readings: Vec<Reading>,
    /// A small table under a heading: each row's name, stars and p.
    pub table: Option<(String, Vec<[String; 3]>)>,
    pub notes: Vec<Note>,
    pub read_more: ManualLink,
    pub elsewhere: Elsewhere,
    pub sources: Vec<&'static str>,
    /// "You could" steps, run from the card (P8.7.2).
    pub actions: Vec<Remedy>,
    /// A check's picture, drawn over the notes (P8.7.2).
    pub picture: Option<Picture>,
    /// The numbers behind the readings that a reader seldom needs (log
    /// odds, SE, z, t), on one gray line, or empty.
    pub raw: String,
    /// "Let's ask Rocky": the card's own numbers in a scene from
    /// Rocky (1976), drawn in a box of its own, or empty. A made-up scene,
    /// never a quote from the film.
    pub rocky: String,
}

/// What a check's picture draws (P8.7.2): points or bars, and the lines a
/// reader judges them by. The numbers are R's, sent with the summary.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub kind: PictureKind,
    /// Each point's x and y, or each bar's place and height.
    pub points: Vec<[f64; 2]>,
    /// Points or bars drawn in the accent color, with their names.
    pub marked: Vec<([f64; 2], String)>,
    /// A dashed line, its intercept and slope (the Q–Q line).
    pub line: Option<(f64, f64)>,
    /// A level line and its label ("0", "4/n = 0.125", "VIF 5").
    pub level: Option<(f64, String)>,
    /// A band round the curve: each x with its lower and upper edge (P8.7.3).
    pub band: Vec<[f64; 3]>,
    /// A smooth curve through the points.
    pub curve: Vec<[f64; 2]>,
    /// The bars' names, under them.
    pub names: Vec<String>,
    pub x_label: String,
    pub y_label: String,
}

// R's numbers are finite here (NA and Inf are left out), so equality is
// reflexive, as `Eq` asks.
impl Eq for Picture {}

/// How a picture draws its numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PictureKind {
    #[default]
    Points,
    Bars,
}

/// A step a card or the assumptions table offers (P8.7.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remedy {
    /// The button's words.
    pub label: String,
    /// What it does, on hover.
    pub hover: String,
    pub step: Step,
}

/// What a remedy does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Run this R as a command (`what` names it in History), then show the
    /// data frame `show` in Data, when there is one.
    Run {
        what: String,
        code: String,
        show: Option<String>,
    },
    /// Open Objects > Model > Robust standard errors on this model object,
    /// where a cluster variable can be named.
    RobustDialog(String),
    /// Ask where to save, then run `body` (R that draws a picture) onto a
    /// `png` or `pdf` file there (P8.7.3).
    SaveAs {
        what: String,
        body: String,
        ext: &'static str,
    },
    /// Ask where to save, then run R that writes the table for a paper as a
    /// `csv` or `docx` file there: `before` and `after` are the code on either
    /// side of the file's path (P8.7.3b).
    SaveTable {
        what: String,
        before: String,
        after: String,
        ext: &'static str,
    },
}

impl Card {
    /// The sources, one a line, for Copy citations.
    pub fn citations(&self) -> String {
        self.sources.join("\n")
    }
}

pub(crate) const FOX: &str =
    "Fox, J. (2016). Applied Regression Analysis and Generalized Linear Models (3rd ed.). Sage.";
pub(crate) const ASA: &str = "Wasserstein, R. L., & Lazar, N. A. (2016). The ASA statement on p-values: Context, process, and purpose. The American Statistician, 70(2), 129–133.";
pub(crate) const GELMAN_HILL: &str = "Gelman, A., & Hill, J. (2007). Data Analysis Using Regression and Multilevel/Hierarchical Models. Cambridge University Press.";
const KVALSETH: &str =
    "Kvålseth, T. O. (1985). Cautionary note about R². The American Statistician, 39(4), 279–285.";
pub(crate) const ALTMAN: &str = "Altman, D. G., & Bland, J. M. (1995). Absence of evidence is not evidence of absence. BMJ, 311(7003), 485.";
pub(crate) const APA: &str = "American Psychological Association. (2020). Publication Manual of the American Psychological Association (7th ed.).";
pub(crate) const AIKEN_WEST: &str =
    "Aiken, L. S., & West, S. G. (1991). Multiple Regression: Testing and Interpreting Interactions. Sage.";

const ELSEWHERE: Elsewhere = Elsewhere {
    url: UCLA_REGRESSION_OUTPUT,
    label: "UCLA statistics pages › regression output, annotated",
};

pub(crate) fn manual(section: &str) -> ManualLink {
    ManualLink {
        slug: MANUAL_PAGE,
        label: format!("Reading a linear model › {section}"),
    }
}

/// An exact p value as the cards write it: a plain decimal to five places,
/// or "< .00001" below that. Never scientific notation.
pub fn p_value(p: f64) -> String {
    if !p.is_finite() {
        "NA".into()
    } else if p < 0.00001 {
        "< .00001".into()
    } else {
        format!("{:.5}", p.min(1.0))
    }
}

/// "p-value: 0.00036", as the cards write an exact p.
pub fn p_label(p: f64) -> String {
    format!("p-value: {}", p_value(p))
}

/// p inside a sentence: "p = 0.00036", or "p < .00001".
pub fn p_inline(p: f64) -> String {
    let v = p_value(p);
    if v.starts_with('<') {
        format!("p {v}")
    } else {
        format!("p = {v}")
    }
}

/// p after "is": "0.00036", or "below .00001".
fn p_is(p: f64) -> String {
    let v = p_value(p);
    match v.strip_prefix("< ") {
        Some(rest) => format!("below {rest}"),
        None => v,
    }
}

/// p as APA writes it: "p = .199", or "p < .001".
pub(crate) fn apa_p(p: f64) -> String {
    if p < 0.001 {
        "p < .001".to_string()
    } else {
        format!("p = {}", format!("{:.3}", p).trim_start_matches('0'))
    }
}

/// R's significance stars for `p`.
pub fn stars(p: f64) -> &'static str {
    if p < 0.001 {
        "***"
    } else if p < 0.01 {
        "**"
    } else if p < 0.05 {
        "*"
    } else if p < 0.1 {
        "."
    } else {
        ""
    }
}

/// A number for reading: `places` decimals, or enough for two significant
/// digits when it is small (0.0322 reads 0.032, not 0.03), with a true minus.
pub fn num(x: f64, places: usize) -> String {
    if !x.is_finite() {
        return "NA".into();
    }
    let a = x.abs();
    let mut decimals = places.min(10);
    if a > 0.0 && a < 0.1 {
        // 0.0322: the first digit is in the 2nd place, so 3 places give two
        let first = -a.log10().floor();
        if first.is_finite() && (1.0..9.0).contains(&first) {
            decimals = decimals.max(first as usize + 1);
        }
    }
    let shown = format!("{a:.decimals$}");
    let zero = shown.chars().all(|c| c == '0' || c == '.');
    if x < 0.0 && !zero {
        format!("−{shown}")
    } else {
        shown
    }
}

/// `places` decimals exactly, with a true minus: the 95% interval as the
/// table shows it.
pub fn fixed(x: f64, places: usize) -> String {
    if !x.is_finite() {
        return "NA".into();
    }
    let places = places.min(10);
    let shown = format!("{:.places$}", x.abs());
    let zero = shown.chars().all(|c| c == '0' || c == '.');
    if x < 0.0 && !zero {
        format!("−{shown}")
    } else {
        shown
    }
}

/// A number without the zeros at the end of its decimals: 10.40 reads 10.4.
pub(crate) fn trimmed(text: String) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// A whole number with thousands separators: 2,745.
pub(crate) fn whole(x: f64) -> String {
    let digits = format!("{:.0}", x.abs().min(1e15));
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A small count in words: "three slopes".
pub(crate) fn count_words(k: f64) -> String {
    const WORDS: [&str; 11] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    if k.fract() == 0.0 && (0.0..=10.0).contains(&k) {
        WORDS
            .get(k as usize)
            .map_or_else(|| whole(k), |w| (*w).to_string())
    } else {
        whole(k)
    }
}

/// A label as it reads inside a sentence: its first letter small unless the
/// word is all capitals (`Weight (1,000 lb)` reads "weight (1,000 lb)", GDP
/// stays GDP).
pub(crate) fn in_sentence(text: &str) -> String {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase() => a
            .to_lowercase()
            .chain(std::iter::once(b))
            .chain(chars)
            .collect(),
        _ => text.to_string(),
    }
}

/// Text with its first letter made a capital, to start a sentence.
pub(crate) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(a) => a.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A label's unit in brackets at its end: "Weight (1,000 lb)" has "1,000 lb".
pub(crate) fn unit(label: &str) -> Option<&str> {
    let open = label.rfind(" (")?;
    let inside = label.get(open + 2..)?.strip_suffix(')')?.trim();
    (!inside.is_empty()).then_some(inside)
}

/// A label without its unit: "Weight (1,000 lb)" is "Weight".
pub(crate) fn without_unit(label: &str) -> &str {
    match (unit(label), label.rfind(" (")) {
        (Some(_), Some(open)) => label.get(..open).map_or(label, str::trim),
        _ => label,
    }
}

/// A term in words, short: its label without the unit ("weight"), or R's name.
pub(crate) fn term_words(t: &TermFacts) -> String {
    if t.label.is_empty() {
        t.name.clone()
    } else {
        in_sentence(without_unit(&t.label))
    }
}

/// A sentence on a term with a link (sweep 2026-12-15, N1): "More weight,
/// {tail}." for a slope, "South compared with east: {tail}." for one group
/// against the base group, and "{Term}: {tail}." for an interaction or a
/// square. A term the facts could not place, and not `numeric`, is a group
/// against the first (R sent no categories).
pub(crate) fn link_lead(t: &TermFacts, numeric: bool, tail: &str) -> String {
    match &t.part {
        Part::Group { this, base } => format!("{} compared with {base}: {tail}.", capital(this)),
        Part::Other => format!("{}: {tail}.", capital(&term_words(t))),
        Part::Number if numeric => format!("More {}, {tail}.", term_words(t)),
        Part::Number => format!("{}: {tail} than the first group.", capital(&term_words(t))),
    }
}

/// The start of a term card's sentence on its step (N1): "Each extra
/// 1,000 lb", "Each extra weight", "South, against east,", or "This group,
/// against the first,".
pub(crate) fn card_step(t: &TermFacts, numeric: bool) -> String {
    match (&t.part, numeric, unit(&t.label)) {
        (Part::Group { this, base }, _, _) => format!("{}, against {base},", capital(this)),
        (Part::Other, _, _) => capital(&term_words(t)),
        (Part::Number, true, Some(u)) => format!("Each extra {u}"),
        (Part::Number, true, None) => format!("Each extra {}", term_words(t)),
        (Part::Number, false, _) => "This group, against the first,".to_string(),
    }
}

/// The numeric predictors whose values look like codes for groups, as a
/// note (N1): a 1-unit step between codes may mean nothing. Empty when none.
pub(crate) fn codes_note(f: &LmFacts) -> String {
    let codes: Vec<String> = f
        .slopes()
        .filter(|t| t.codes && t.part == Part::Number)
        .map(term_words)
        .collect();
    match codes.as_slice() {
        [] => String::new(),
        [one] => format!(
            " {} has only a few whole-number values. If they stand for groups and not amounts, a 1-unit step means nothing; treat it as a category instead.",
            capital(one)
        ),
        many => format!(
            " {} have only a few whole-number values each. If they stand for groups and not amounts, a 1-unit step means nothing; treat them as categories instead.",
            capital(&and_list(many))
        ),
    }
}

/// Whether a logistic or count model's term runs off toward infinity
/// (sweep 2026-12-15, N2): R's numbers are not finite, or the standard error
/// is over 5 on the log scale for a typical change (an SD; a step of 1 for a
/// group or a 0/1 variable). Separation, or a group with all zeros, does
/// this: the ratio, its interval and p then say nothing.
pub(crate) fn unpinned(t: &TermFacts) -> bool {
    let scale = t.sd.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
    !(t.estimate.is_finite() && t.se.is_finite()) || t.se * scale > 5.0
}

/// The terms that run off toward infinity, as a sentence after a reading
/// (N2): " The data can't pin down x and z: …". Empty when none.
pub(crate) fn unpinned_note(f: &LmFacts) -> String {
    let lost: Vec<String> = f.slopes().filter(|t| unpinned(t)).map(term_words).collect();
    if lost.is_empty() {
        return String::new();
    }
    let (them, runs) = if lost.len() == 1 {
        ("it", "its estimate runs")
    } else {
        ("them", "their estimates run")
    };
    format!(
        " The data can't pin down {}: {runs} off toward infinity, so the figure leaves {them} out. The usual cause is separation, where some values give only one outcome (or only zeros); see Model checks.",
        and_list(&lost)
    )
}

/// The terms R dropped as redundant, as a sentence after a reading (sweep
/// 2026-12-15, N3). Empty when none.
pub(crate) fn aliased_note(f: &LmFacts) -> String {
    let words: Vec<String> = f.aliased.iter().map(|a| f.plain_name(a)).collect();
    // R's own name stays as it is at the start of a sentence; plain words get a capital
    let raw_first = words.first().is_some_and(|w| f.aliased.contains(w));
    let start = |s: &str| if raw_first { s.to_string() } else { capital(s) };
    match words.as_slice() {
        [] => String::new(),
        [one] => format!(
            " {} was left out: it is an exact combination of the other predictors, so it adds nothing they don't already say (NA in the table).",
            start(one)
        ),
        many => format!(
            " {} were left out: each is an exact combination of the other predictors, so they add nothing the others don't already say (NA in the table).",
            start(&and_list(many))
        ),
    }
}

/// The card of a term R dropped as redundant (N3): why its row is NA, and
/// what to do.
fn aliased_card(f: &LmFacts, name: &str) -> Card {
    let words = f.plain_name(name);
    let context = if words == name {
        in_model(f)
    } else {
        format!("{name} · {}", in_model(f))
    };
    let r_name = name;
    let name = words.as_str();
    let start = |s: &str| {
        if name == r_name {
            s.to_string()
        } else {
            capital(s)
        }
    };
    Card {
        title: start(name),
        context,
        badge: None,
        lead: format!(
            "{} was left out of the model: it adds nothing new.",
            start(name)
        ),
        readings: vec![Reading {
            value: "NA".into(),
            caption: "No estimate".into(),
            text: format!(
                "{} is an exact combination of the other predictors (a copy, a multiple, or a sum of them), so the data can't tell its effect apart from theirs. R drops it and fits the model without it; the other numbers are the same as if it were never there.",
                start(name)
            ),
        }],
        table: None,
        notes: vec![Note {
            tone: Tone::Plain,
            lead: "What to do:".into(),
            text: format!(
                "take {name} out of the model, or the predictor it repeats. If it shouldn't repeat anything, check how it was made."
            ),
        }],
        read_more: manual("Coefficients"),
        elsewhere: ELSEWHERE,
        sources: vec![GELMAN_HILL],
        actions: Vec::new(),
        picture: None,
        raw: format!("{r_name}: not defined because of singularities (R's words)."),
        rocky: String::new(),
    }
}

/// How a term is named in a list of rows: its label in full, or R's name.
pub(crate) fn row_name(t: &TermFacts) -> String {
    if t.label.is_empty() {
        t.name.clone()
    } else {
        t.label.clone()
    }
}

/// The response in words, in full ("miles per gallon").
pub(crate) fn response_words(f: &LmFacts) -> String {
    if f.response_label.is_empty() {
        f.response.clone()
    } else {
        in_sentence(&f.response_label)
    }
}

/// Whether the response is a count of things ("Miles per gallon"), so a
/// change reads "3.23 fewer miles per gallon" rather than "3.23 lower".
fn counted(f: &LmFacts) -> bool {
    let first = f
        .response_label
        .split_whitespace()
        .next()
        .unwrap_or_default();
    first.chars().count() > 3 && first.ends_with('s') && !first.ends_with("ss")
}

/// "a, b and c".
pub(crate) fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The other predictors in words, and how many; `None` when there are none.
pub(crate) fn others(f: &LmFacts, t: &TermFacts) -> Option<(String, usize)> {
    let names: Vec<String> = f
        .slopes()
        .filter(|o| o.name != t.name)
        .map(term_words)
        .collect();
    match names.len() {
        0 => None,
        k @ 1..=4 => Some((and_list(&names), k)),
        k => Some(("the other predictors".into(), k)),
    }
}

/// The predictors in words: "weight, horsepower and rear axle ratio".
pub(crate) fn predictors(f: &LmFacts) -> String {
    let names: Vec<String> = f.slopes().map(term_words).collect();
    if names.len() > 4 {
        format!("the {} predictors", names.len())
    } else {
        and_list(&names)
    }
}

pub(crate) fn rows(f: &LmFacts) -> String {
    f.n.map_or_else(|| "the".into(), whole)
}

/// "in mpg ~ wt + hp + drat".
pub(crate) fn in_model(f: &LmFacts) -> String {
    if f.formula.is_empty() {
        "in this linear model".into()
    } else {
        format!("in {}", f.formula)
    }
}

/// How often an estimate this far from zero turns up by chance.
pub(crate) fn how_often(p: f64) -> String {
    if p < 0.00001 {
        "fewer than once in 100,000 samples".to_string()
    } else {
        format!("about once in {} samples", whole((1.0 / p).round()))
    }
}

/// The APA line for a term: b, its interval, t and p as papers write them.
pub fn apa_line(f: &LmFacts, t: &TermFacts, places: usize) -> String {
    let df = f
        .df_resid
        .map_or_else(String::new, |d| format!("({})", whole(d)));
    format!(
        "b = {}, 95% CI [{}, {}], t{df} = {}, {}",
        num(t.estimate, places),
        num(t.low, places),
        num(t.high, places),
        num(t.t, places),
        apa_p(t.p)
    )
}

/// The card for `topic`, or `None` when the model has no such number.
pub fn card(f: &LmFacts, topic: &Topic, places: usize) -> Option<Card> {
    if let Topic::Term(name) | Topic::Stars(name) = topic {
        if f.aliased.contains(name) {
            return Some(aliased_card(f, name));
        }
    }
    if f.is_zeroinfl() || f.is_zero_part() {
        return crate::zeroinfl::card(f, topic, places);
    }
    if f.is_logistic() {
        return crate::logit::card(f, topic, places);
    }
    if f.is_count() {
        return crate::poisson::card(f, topic, places);
    }
    match topic {
        Topic::Term(name) => {
            let t = f.term(name)?;
            Some(if t.is_intercept() {
                intercept_card(f, t, places)
            } else {
                term_card(f, t, places)
            })
        }
        Topic::Stars(name) => f.term(name).map(|t| stars_card(f, t)),
        Topic::Measure(m) => measure_card(f, *m, places),
        Topic::Check(kind) => crate::checks::card(f, *kind, places),
    }
}

/// How a term's standardized slope ranks among the others'.
/// "Heavier cars" style answers need the outcome's words: "lower mpg".
pub(crate) fn higher_lower(f: &LmFacts, down: bool) -> String {
    let y = response_words(f);
    if counted(f) {
        format!("{} {y}", if down { "fewer" } else { "more" })
    } else {
        format!("{} {y}", if down { "lower" } else { "higher" })
    }
}

/// "Weight held the same. A link, not proof of cause."
pub(crate) fn held_note(f: &LmFacts, t: &TermFacts) -> Note {
    let held = others(f, t).map_or_else(String::new, |(o, _)| {
        format!("{} held the same. ", capital(&o))
    });
    Note {
        tone: Tone::Plain,
        lead: String::new(),
        text: format!("{held}A link, not proof of cause."),
    }
}

fn term_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let x = term_words(t);
    let y = response_words(f);
    let null = t.is_null();
    let n = rows(f);
    let down = t.estimate < 0.0;
    let numeric = t.beta.is_some() || unit(&t.label).is_some();
    let lead = if null {
        format!("No clear link between {x} and {y}.")
    } else {
        link_lead(t, numeric, &higher_lower(f, down))
    };
    let amount = num(t.estimate.abs(), places);
    let range = format!(
        "Range: {} to {}.",
        fixed(t.low, places),
        fixed(t.high, places)
    );
    let caption = match (&t.part, numeric, unit(&t.label)) {
        (Part::Group { base, .. }, _, _) => format!("Against {base}"),
        (Part::Other, _, _) => "Estimate".into(),
        (Part::Number, true, Some(u)) => format!("Per {u}"),
        (Part::Number, true, None) => "Per 1 unit".into(),
        (Part::Number, false, _) => "Against the first group".into(),
    };
    let size = if counted(f) {
        format!(
            "About {amount} {} {y}. {range}",
            if down { "fewer" } else { "more" }
        )
    } else {
        format!(
            "{} {} by about {amount}. {range}",
            capital(&y),
            if down { "drops" } else { "rises" }
        )
    };
    let readings = vec![
        Reading {
            value: num(t.estimate, places),
            caption,
            text: size,
        },
        Reading {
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
        },
    ];
    let beta = t
        .beta
        .map_or_else(String::new, |b| format!("β {} · ", num(b, places)));
    let raw = format!(
        "{beta}SE {} · t {}: the raw numbers behind it.",
        num(t.se, places),
        num(t.t, places)
    );
    let mut notes = Vec::new();
    if !null {
        notes.push(held_note(f, t));
    }
    notes.push(Note {
        tone: Tone::Plain,
        lead: "Report:".into(),
        text: apa_line(f, t, places),
    });
    let held = others(f, t).is_some();
    let rocky = if null {
        crate::rocky::no_link()
    } else {
        format!(
            "{} {}",
            crate::rocky::slope(&amount, down, held),
            crate::rocky::luck(t.p)
        )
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
            "Coefficients"
        }),
        elsewhere: ELSEWHERE,
        sources: if null {
            vec![ALTMAN, ASA]
        } else {
            vec![GELMAN_HILL, ASA]
        },
        actions: Vec::new(),
        picture: None,
        raw,
        rocky,
    }
}

fn intercept_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let y = response_words(f);
    let k = f.slopes().count();
    let all = predictors(f);
    let text = match k {
        0 => format!("The average {y}."),
        1 => format!("The predicted {y} when {all} is 0."),
        _ => format!("The predicted {y} when {all} are all 0."),
    };
    let mut notes = Vec::new();
    if k > 0 {
        // with every predictor at its mean the line gives the mean of y
        let at_means: Option<f64> = f
            .slopes()
            .map(|s| s.mean.map(|m| s.estimate * m))
            .sum::<Option<f64>>()
            .map(|s| s + t.estimate);
        notes.push(Note {
            tone: Tone::Plain,
            lead: "To make it useful,".into(),
            text: format!(
                "center {all} on their averages. Then this number is the {y} of a typical case{}.",
                at_means.map_or_else(String::new, |v| format!(", {}", num(v, places)))
            ),
        });
    }
    Card {
        title: "(Intercept)".into(),
        context: in_model(f),
        badge: Some("Usually not read on its own".into()),
        lead: if k == 0 {
            format!("The average {y}.")
        } else {
            "The starting point of the line.".into()
        },
        readings: vec![Reading {
            value: num(t.estimate, places),
            caption: "Intercept".into(),
            text: if k == 0 {
                text
            } else {
                format!("{text} If no case is near that, it only places the line. Not a finding to report.")
            },
        }],
        table: None,
        notes,
        read_more: manual("The intercept"),
        elsewhere: ELSEWHERE,
        sources: vec![AIKEN_WEST, GELMAN_HILL],
        actions: Vec::new(),
        picture: None,
        raw: format!(
            "SE {} · t {} · {}: the raw numbers behind it.",
            num(t.se, places),
            num(t.t, places),
            p_inline(t.p)
        ),
        rocky: crate::rocky::start(),
    }
}

pub(crate) fn stars_card(f: &LmFacts, t: &TermFacts) -> Card {
    let shown = stars(t.p);
    let means = match shown {
        "***" => "Three stars mean p is below 0.001.",
        "**" => "Two stars mean p is below 0.01.",
        "*" => "One star means p is below 0.05.",
        "." => "A dot means p is below 0.1 but not below 0.05.",
        _ => "No stars mean p is 0.1 or more.",
    };
    let x = if t.is_intercept() {
        "the intercept".to_string()
    } else {
        term_words(t)
    };
    let reading = if t.is_intercept() || t.is_null() {
        ".".to_string()
    } else {
        format!(
            ": if {x} had no link with {}, an estimate this far from zero would turn up {}.",
            f.response,
            how_often(t.p)
        )
    };
    let lead = format!(
        "{means} The exact p-value for {x} is {}{reading}",
        p_is(t.p)
    );
    let rows: Vec<[String; 3]> = f
        .terms
        .iter()
        .map(|o| {
            let s = stars(o.p);
            let null = !o.is_intercept() && o.is_null();
            [
                row_name(o),
                if s.is_empty() {
                    "none".into()
                } else {
                    s.into()
                },
                format!(
                    "{}{}",
                    p_label(o.p),
                    if null { " · null at the 5% level" } else { "" }
                ),
            ]
        })
        .collect();
    Card {
        title: if shown.is_empty() {
            "No stars".into()
        } else {
            shown.into()
        },
        context: format!("on the {} row", row_name(t)),
        badge: None,
        lead,
        readings: Vec::new(),
        table: Some(("Exact probabilities in this model".into(), rows)),
        notes: vec![Note {
            tone: Tone::Plain,
            lead: "Stars only sort p into bins,".into(),
            text: "so a paper reports the exact p (APA: to two or three decimals, and p < .001 below that).".into(),
        }],
        read_more: manual("Stars and p-values"),
        elsewhere: ELSEWHERE,
        sources: vec![ASA, APA],
        actions: Vec::new(),
        picture: None,
        raw: String::new(),
        rocky: String::new(),
    }
}

fn measure_card(f: &LmFacts, m: Measure, places: usize) -> Option<Card> {
    let value = m.value(f)?;
    let ys = f.response.clone();
    let k = f.df_model.unwrap_or(f.slopes().count() as f64);
    let all = predictors(f);
    let pct = |x: f64| format!("{:.0}%", (x * 100.0).clamp(0.0, 100.0));
    let shown = num(value, places);
    let n = rows(f);
    let (title, about, readings, notes, section, sources) = match m {
        Measure::Deviance
        | Measure::Aic
        | Measure::PseudoR2
        | Measure::Lr
        | Measure::Rows
        | Measure::Dispersion
        | Measure::Theta
        | Measure::ZeroShare => {
            return None;
        }
        Measure::R2 => {
            let mut readings = vec![Reading {
                value: shown.clone(),
                caption: "R²".into(),
                text: format!(
                    "{} account for {} of the differences in {ys}; {} is left unexplained.",
                    capital(&if f.slopes().count() > 1 {
                        format!("{all} together")
                    } else {
                        all.clone()
                    }),
                    pct(value),
                    pct(1.0 - value)
                ),
            }];
            if let Some(a) = f.adj_r2 {
                readings.push(Reading {
                    value: num(a, places),
                    caption: "Adjusted R²".into(),
                    text: "R² with a charge for each predictor: the one to compare models with different numbers of predictors.".into(),
                });
            }
            (
                "R²".to_string(),
                "the share explained",
                readings,
                vec![Note {
                    tone: Tone::Warn,
                    lead: String::new(),
                    text: "A high R² does not mean the model is right or causal, and it never falls when a predictor is added. Look at the residuals too.".into(),
                }],
                "Measures of fit",
                vec![KVALSETH, FOX],
            )
        }
        Measure::AdjR2 => {
            let mut readings = vec![Reading {
                value: shown.clone(),
                caption: "Adjusted R²".into(),
                text: "R² with a charge for each predictor. It can fall when a predictor adds less than chance would, so it suits comparing models with different numbers of predictors on the same rows.".into(),
            }];
            if let Some(gap) = f.r2.map(|r| r - value) {
                let predictors = if (k - 1.0).abs() < f64::EPSILON {
                    "one predictor".to_string()
                } else {
                    format!("{} predictors", count_words(k))
                };
                readings.push(Reading {
                    value: num(gap, places),
                    caption: "Below R²".into(),
                    text: if gap < 0.05 {
                        format!("A small charge for {predictors}.")
                    } else {
                        format!("A large charge for {predictors}: some may add little.")
                    },
                });
            }
            (
                "Adjusted R²".to_string(),
                "R² with a charge for each predictor",
                readings,
                vec![Note {
                    tone: Tone::Plain,
                    lead: "Not a test:".into(),
                    text: "Objects > Model > Compare models gives the F test between a model and a larger one.".into(),
                }],
                "Measures of fit",
                vec![KVALSETH, FOX],
            )
        }
        Measure::Sigma => {
            let mut readings = vec![Reading {
                value: shown.clone(),
                caption: "Residual SE".into(),
                text: format!(
                    "A row's actual {ys} is typically about {shown} {ys} away from what the model predicts for it."
                ),
            }];
            if let (Some(df), Some(used)) = (f.df_resid, f.n) {
                let estimated = used - df;
                let which = if f.terms.iter().any(TermFacts::is_intercept)
                    && (f.slopes().count() as f64 + 1.0 - estimated).abs() < 0.5
                {
                    let k = f.slopes().count();
                    format!(
                        " (the intercept and {} slope{})",
                        count_words(k as f64),
                        if k == 1 { "" } else { "s" }
                    )
                } else {
                    String::new()
                };
                readings.push(Reading {
                    value: whole(df),
                    caption: "Degrees of freedom".into(),
                    text: format!(
                        "{n} rows minus the {} numbers the model estimated{which}.",
                        whole(estimated)
                    ),
                });
            }
            if let Some(big) = f.biggest {
                let row = if f.biggest_row.is_empty() {
                    "One row".to_string()
                } else if f.biggest_row.chars().all(|c| c.is_ascii_digit()) {
                    format!("Row {}", f.biggest_row)
                } else {
                    f.biggest_row.clone()
                };
                let half = match (f.resid_q1, f.resid_q3) {
                    (Some(a), Some(b)) => format!(
                        " Half the rows miss by {} to {} {ys}.",
                        num(a, places),
                        num(b, places)
                    ),
                    _ => String::new(),
                };
                readings.push(Reading {
                    value: num(big, places),
                    caption: "Biggest miss".into(),
                    text: format!(
                        "{row} gets {} {ys} {} than predicted.{half}",
                        num(big.abs(), places),
                        if big < 0.0 { "less" } else { "more" }
                    ),
                });
            }
            let mut notes = Vec::new();
            if let (Some(lo), Some(hi)) = (f.y_min, f.y_max) {
                let spread = hi - lo;
                if spread > 0.0 {
                    let share = value / spread;
                    let (tone, size) = if share < 0.15 {
                        (Tone::Good, "small")
                    } else if share < 0.3 {
                        (Tone::Plain, "moderate")
                    } else {
                        (Tone::Warn, "large")
                    };
                    notes.push(Note {
                        tone,
                        lead: "Read it next to the outcome:".into(),
                        text: format!(
                            "{ys} runs from {} to {}, so a typical miss of {shown} is {size}.",
                            trimmed(num(lo, places)),
                            trimmed(num(hi, places))
                        ),
                    });
                }
            }
            (
                "Residual SE".to_string(),
                "the typical miss",
                readings,
                notes,
                "Measures of fit",
                vec![FOX, GELMAN_HILL],
            )
        }
        Measure::F => {
            let one = f.slopes().count() == 1;
            let p = f.f_p;
            let beats = p.is_some_and(|p| p < 0.05);
            let mut readings = vec![Reading {
                value: shown.clone(),
                caption: "F".into(),
                text: match (one, beats) {
                    (true, true) => format!(
                        "{} explains far more of {ys} than chance alone would.",
                        capital(&all)
                    ),
                    (true, false) => format!(
                        "{} explains no more of {ys} than chance alone could.",
                        capital(&all)
                    ),
                    (false, true) => {
                        format!("Together, {all} explain far more of {ys} than chance alone would.")
                    }
                    (false, false) => {
                        format!("Together, {all} explain no more of {ys} than chance alone could.")
                    }
                },
            }];
            if let (Some(a), Some(b)) = (f.df_model, f.df_resid) {
                let left = f.n.map_or_else(String::new, |used| {
                    format!(": {n} rows minus the {} numbers estimated", whole(used - b))
                });
                readings.push(Reading {
                    value: format!("{} and {}", whole(a), whole(b)),
                    caption: "Degrees of freedom".into(),
                    text: format!(
                        "{} predictor{} tested, and {} left over{left}.",
                        whole(a),
                        if (a - 1.0).abs() < f64::EPSILON {
                            ""
                        } else {
                            "s"
                        },
                        whole(b)
                    ),
                });
            }
            if let Some(p) = p {
                readings.push(Reading {
                    value: p_label(p),
                    caption: String::new(),
                    text: if one {
                        format!(
                            "If {all} did not matter, a fit this good would turn up {}.",
                            how_often(p)
                        )
                    } else {
                        format!(
                            "If none of the {} mattered, a fit this good would turn up {}.",
                            count_words(k),
                            how_often(p)
                        )
                    },
                });
            }
            let mut notes = Vec::new();
            if let (Some(a), Some(b), Some(p)) = (f.df_model, f.df_resid, p) {
                let r2 = f.r2.map_or_else(String::new, |r| {
                    format!(", R² = {}", format!("{r:.2}").trim_start_matches('0'))
                });
                notes.push(Note {
                    tone: Tone::Good,
                    lead: "Report:".into(),
                    text: format!(
                        "F({}, {}) = {}, {}{r2}.",
                        whole(a),
                        whole(b),
                        num(value, places),
                        apa_p(p)
                    ),
                });
            }
            if one {
                notes.push(Note {
                    tone: Tone::Plain,
                    lead: "With one predictor".into(),
                    text: "it is the same test as that slope's t (F is t squared).".into(),
                });
            }
            (
                "F test".to_string(),
                "does the model beat a plain average?",
                readings,
                notes,
                "The F test",
                vec![FOX, APA],
            )
        }
    };
    // the answer first, and the same numbers in a scene from Rocky
    let (lead, rocky) = match m {
        Measure::R2 => (
            format!(
                "{} explain {} of the differences in {ys}.",
                capital(&all),
                if value >= 0.5 {
                    "most"
                } else if value >= 0.2 {
                    "some"
                } else {
                    "little"
                }
            ),
            crate::rocky::share(&pct(value), &pct(1.0 - value)),
        ),
        Measure::AdjR2 => (
            "R² with a charge for each predictor.".to_string(),
            crate::rocky::charge(&pct(value.max(0.0))),
        ),
        Measure::Sigma => (
            format!("The model typically misses by about {shown} {ys}."),
            crate::rocky::miss(&format!("{shown} punches")),
        ),
        _ => {
            let beats = f.f_p.is_some_and(|p| p < 0.05);
            (
                if beats {
                    "The model does far better than a plain average.".to_string()
                } else {
                    "The model does no better than a plain average.".to_string()
                },
                crate::rocky::whole_plan(beats),
            )
        }
    };
    Some(Card {
        title,
        context: format!("{about} · {}", in_model(f)),
        badge: None,
        lead,
        readings,
        table: None,
        notes,
        read_more: manual(section),
        elsewhere: ELSEWHERE,
        sources,
        actions: Vec::new(),
        picture: None,
        raw: String::new(),
        rocky,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::model::parse_lm;

    /// R 4.4.3's numbers for `lm(mpg ~ wt + hp + drat, data = cars)`, cars
    /// being `mtcars` with labels on mpg and wt.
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
        term\tdrat\t1.61504853615887\t1.22698265641299\t1.31627658118686\t0.198755387404911\t-0.898311500096409\t4.12840857241414\t0.143278505562619\t0.534678736071075\t3.5965625\t\n";

    fn facts() -> LmFacts {
        parse_lm(MTCARS).unwrap_or_default()
    }

    fn all_text(c: &Card) -> String {
        let mut s = format!("{}\n{}\n{}\n", c.title, c.context, c.lead);
        for r in &c.readings {
            s.push_str(&format!("{} {} {}\n", r.value, r.caption, r.text));
        }
        if let Some((heading, rows)) = &c.table {
            s.push_str(&format!("{heading}\n"));
            for row in rows {
                s.push_str(&format!("{}\n", row.join(" ")));
            }
        }
        for n in &c.notes {
            let line = format!("{:?}: {} {}\n", n.tone, n.lead, n.text);
            s.push_str(&line.replace(":  ", ": "));
        }
        s.push_str(&format!("raw: {}\nrocky: {}\n", c.raw, c.rocky));
        s
    }

    #[test]
    fn p_values_are_plain_decimals_never_e_notation() {
        assert_eq!(p_label(0.00036429613462881), "p-value: 0.00036");
        assert_eq!(p_label(0.198755387404911), "p-value: 0.19876");
        assert_eq!(p_label(5.13e-05), "p-value: 0.00005");
        assert_eq!(p_label(3.77e-11), "p-value: < .00001");
        assert_eq!(p_label(0.0), "p-value: < .00001");
        assert_eq!(p_label(1.0), "p-value: 1.00000");
        assert_eq!(p_value(f64::NAN), "NA");
    }

    #[test]
    fn numbers_read_with_a_true_minus_and_two_digits_when_small() {
        assert_eq!(num(-3.22795, 2), "−3.23");
        assert_eq!(num(-0.0322304, 2), "−0.032");
        assert_eq!(num(0.00892454, 2), "0.0089");
        assert_eq!(num(0.836879, 2), "0.84");
        assert_eq!(num(-0.0001, 2), "−0.00010");
        assert_eq!(num(-0.0, 2), "0.00");
        assert_eq!(num(1e-300, 2), "0.00");
        assert_eq!(num(f64::INFINITY, 2), "NA");
        assert_eq!(whole(2745.0), "2,745");
        assert_eq!(whole(32.0), "32");
        assert_eq!(whole(1_000_000.0), "1,000,000");
        assert_eq!(fixed(-0.0139, 2), "−0.01");
        assert_eq!(fixed(4.1284, 2), "4.13");
        assert_eq!(trimmed("10.40".into()), "10.4");
        assert_eq!(trimmed("34.00".into()), "34");
        assert_eq!(count_words(3.0), "three");
        assert_eq!(count_words(12.0), "12");
    }

    #[test]
    fn no_card_text_shows_e_notation() {
        let f = facts();
        let mut topics: Vec<Topic> = f
            .terms
            .iter()
            .flat_map(|t| [Topic::Term(t.name.clone()), Topic::Stars(t.name.clone())])
            .collect();
        topics.extend(Measure::ALL.map(Topic::Measure));
        for topic in topics {
            let c = card(&f, &topic, 2).unwrap_or_else(|| panic!("{topic:?}"));
            let text = all_text(&c);
            let chars: Vec<char> = text.chars().collect();
            let e_notation = chars.windows(3).any(|w| {
                w[0].is_ascii_digit() && w[1] == 'e' && (w[2] == '-' || w[2].is_ascii_digit())
            });
            assert!(!e_notation, "{topic:?}: {text}");
            assert!(!text.contains("NA"), "{topic:?}: {text}");
            assert_eq!(c.read_more.slug, MANUAL_PAGE);
            assert!(c.elsewhere.url.starts_with("https://stats.oarc.ucla.edu/"));
            assert!(!c.sources.is_empty());
        }
    }

    #[test]
    fn a_slope_reads_in_its_own_units_with_the_others_held() {
        let c = card(&facts(), &Topic::Term("wt".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.title, "Weight (1,000 lb)");
        assert_eq!(c.context, "wt · in mpg ~ wt + hp + drat");
        assert_eq!(c.badge, None);
        let text = all_text(&c);
        for want in [
            "More weight, fewer miles per gallon.",
            "−3.23 Per 1,000 lb About 3.23 fewer miles per gallon. Range: −4.86 to −1.60.",
            "p-value: 0.00036 Significant Chance alone would give a result this strong about 1 time in 2,745.",
            "Plain: Hp and drat held the same. A link, not proof of cause.",
            "Plain: Report: b = −3.23, 95% CI [−4.86, −1.60], t(28) = −4.05, p < .001",
            "raw: β −0.52 · SE 0.80 · t −4.05: the raw numbers behind it.",
            "rocky: Every extra hour Rocky spends collecting debts for the loan shark means about 3.23 fewer punches",
        ] {
            assert!(text.contains(want), "{want}\n---\n{text}");
        }
        assert_eq!(c.read_more.label, "Reading a linear model › Coefficients");
        assert_eq!(c.sources, vec![GELMAN_HILL, ASA]);
    }

    #[test]
    fn a_null_term_says_so_and_how_it_is_reported() {
        let c = card(&facts(), &Topic::Term("drat".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.title, "drat");
        let text = all_text(&c);
        for want in [
            "No clear link between drat and miles per gallon.",
            "Not significant The data can't rule out no link. 32 rows may be too few to see a small one.",
            "Plain: Report: b = 1.62, 95% CI [−0.90, 4.13], t(28) = 1.32, p = .199",
            "rocky: Feeding his turtles, Cuff and Link, shows no clear link",
        ] {
            assert!(text.contains(want), "{want}\n---\n{text}");
        }
        assert_eq!(
            c.read_more.label,
            "Reading a linear model › Results that are not significant"
        );
        assert_eq!(c.sources, vec![ALTMAN, ASA]);
    }

    #[test]
    fn the_intercept_and_the_stars_have_their_cards() {
        let f = facts();
        let c = card(&f, &Topic::Term("(Intercept)".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.title, "(Intercept)");
        assert_eq!(c.badge.as_deref(), Some("Usually not read on its own"));
        let text = all_text(&c);
        for want in [
            "The starting point of the line.",
            "The predicted miles per gallon when weight, hp and drat are all 0.",
            "Plain: To make it useful, center weight, hp and drat on their averages. Then this number is the miles per gallon of a typical case, 20.09.",
            "raw: SE 6.16 · t 4.77 · p = 0.00005",
            "rocky: Rocky with no training at all is the starting point",
        ] {
            assert!(text.contains(want), "{want}\n---\n{text}");
        }
        let c = card(&f, &Topic::Stars("wt".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.title, "***");
        assert_eq!(c.context, "on the Weight (1,000 lb) row");
        assert!(
            c.lead.starts_with(
                "Three stars mean p is below 0.001. The exact p-value for weight is 0.00036: if weight had no link with mpg"
            ),
            "{}",
            c.lead
        );
        let (heading, rows) = c.table.clone().unwrap_or_default();
        assert_eq!(heading, "Exact probabilities in this model");
        assert_eq!(rows.len(), 4);
        assert_eq!(
            rows.last().cloned().unwrap_or_default(),
            [
                "drat".to_string(),
                "none".into(),
                "p-value: 0.19876 · null at the 5% level".into()
            ]
        );
        assert_eq!(c.sources, vec![ASA, APA]);
        let c = card(&f, &Topic::Stars("drat".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.title, "No stars");
        assert!(c.lead.starts_with("No stars mean p is 0.1 or more."));
        assert!(card(&f, &Topic::Term("nope".into()), 2).is_none());
    }

    #[test]
    fn the_fit_measures_read_this_model() {
        let f = facts();
        let text = |m| all_text(&card(&f, &Topic::Measure(m), 2).unwrap_or_else(|| panic!()));
        let r2 = text(Measure::R2);
        assert!(
            r2.contains("Weight, hp and drat together account for 84% of the differences in mpg; 16% is left unexplained."),
            "{r2}"
        );
        assert!(r2.contains("0.82 Adjusted R²"), "{r2}");
        let adj = text(Measure::AdjR2);
        assert!(
            adj.contains("0.017 Below R² A small charge for three predictors."),
            "{adj}"
        );
        let rse = text(Measure::Sigma);
        for want in [
            "Residual SE\nthe typical miss · in mpg ~ wt + hp + drat",
            "2.56 Residual SE A row's actual mpg is typically about 2.56 mpg away from what the model predicts for it.",
            "28 Degrees of freedom 32 rows minus the 4 numbers the model estimated (the intercept and three slopes).",
            "5.71 Biggest miss Toyota Corolla gets 5.71 mpg more than predicted. Half the rows miss by −1.84 to 0.97 mpg.",
            "Good: Read it next to the outcome: mpg runs from 10.4 to 33.9, so a typical miss of 2.56 is small.",
        ] {
            assert!(rse.contains(want), "{want}\n---\n{rse}");
        }
        let ft = text(Measure::F);
        for want in [
            "F test\ndoes the model beat a plain average? · in mpg ~ wt + hp + drat",
            "47.88 F Together, weight, hp and drat explain far more of mpg than chance alone would.",
            "3 and 28 Degrees of freedom 3 predictors tested, and 28 left over: 32 rows minus the 4 numbers estimated.",
            "p-value: < .00001  If none of the three mattered, a fit this good would turn up fewer than once in 100,000 samples.",
            "Good: Report: F(3, 28) = 47.88, p < .001, R² = .84.",
        ] {
            assert!(ft.contains(want), "{want}\n---\n{ft}");
        }
        let c = card(&f, &Topic::Measure(Measure::F), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.citations(), format!("{FOX}\n{APA}"));
    }

    #[test]
    fn read_more_opens_a_page_the_manual_has() {
        assert!(crate::manual::page(MANUAL_PAGE).is_some());
    }

    #[test]
    fn a_labelled_word_reads_in_a_sentence() {
        assert_eq!(in_sentence("Weight (1,000 lb)"), "weight (1,000 lb)");
        assert_eq!(in_sentence("GDP per head"), "GDP per head");
        assert_eq!(in_sentence("x"), "x");
        assert_eq!(in_sentence(""), "");
        assert_eq!(unit("Weight (1,000 lb)"), Some("1,000 lb"));
        assert_eq!(without_unit("Weight (1,000 lb)"), "Weight");
        assert_eq!(unit("Weight"), None);
        assert_eq!(unit("Odd ("), None);
        assert_eq!(capital("weight"), "Weight");
        assert_eq!(
            and_list(&["a".into(), "b".into(), "c".into()]),
            "a, b and c"
        );
    }
}
