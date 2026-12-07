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

pub use rcraft_rproto::model::{LmFacts, TermFacts};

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
}

/// The fit measures shown as tiles under the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Measure {
    R2,
    AdjR2,
    Sigma,
    F,
}

impl Measure {
    pub const ALL: [Measure; 4] = [Measure::R2, Measure::AdjR2, Measure::Sigma, Measure::F];

    /// The tile's name.
    pub fn name(self) -> &'static str {
        match self {
            Measure::R2 => "R²",
            Measure::AdjR2 => "Adjusted R²",
            Measure::Sigma => "Residual SE",
            Measure::F => "F test",
        }
    }

    /// The measure's value in `facts`.
    pub fn value(self, facts: &LmFacts) -> Option<f64> {
        match self {
            Measure::R2 => facts.r2,
            Measure::AdjR2 => facts.adj_r2,
            Measure::Sigma => facts.sigma,
            Measure::F => facts.f,
        }
    }
}

/// One line of numbers in a card: the number, what it is, and its reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub value: String,
    pub caption: String,
    pub text: String,
}

/// A link to a page of RCraft's manual.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManualLink {
    pub slug: &'static str,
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
    /// The line under the title: what it is about, in which model.
    pub context: String,
    /// A pill beside the title ("null finding at the 5% level").
    pub badge: Option<String>,
    pub readings: Vec<Reading>,
    /// Headed paragraphs: what it is, why it matters here, watch out.
    pub sections: Vec<(String, String)>,
    pub read_more: ManualLink,
    pub elsewhere: Elsewhere,
    pub sources: Vec<&'static str>,
}

impl Card {
    /// The sources, one a line, for Copy citations.
    pub fn citations(&self) -> String {
        self.sources.join("\n")
    }
}

const FOX: &str =
    "Fox, J. (2016). Applied Regression Analysis and Generalized Linear Models (3rd ed.). Sage.";
const ASA: &str = "Wasserstein, R. L., & Lazar, N. A. (2016). The ASA statement on p-values: Context, process, and purpose. The American Statistician, 70(2), 129–133.";
const GELMAN_HILL: &str = "Gelman, A., & Hill, J. (2007). Data Analysis Using Regression and Multilevel/Hierarchical Models. Cambridge University Press.";
const KVALSETH: &str =
    "Kvålseth, T. O. (1985). Cautionary note about R². The American Statistician, 39(4), 279–285.";
const ALTMAN: &str = "Altman, D. G., & Bland, J. M. (1995). Absence of evidence is not evidence of absence. BMJ, 311(7003), 485.";

const ELSEWHERE: Elsewhere = Elsewhere {
    url: UCLA_REGRESSION_OUTPUT,
    label: "UCLA statistics pages › regression output, annotated",
};

fn manual(section: &str) -> ManualLink {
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

/// A whole number with thousands separators: 2,745.
fn whole(x: f64) -> String {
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

/// A label as it reads inside a sentence: its first letter small unless the
/// word is all capitals (`Weight (1,000 lb)` reads "weight (1,000 lb)", GDP
/// stays GDP).
fn in_sentence(text: &str) -> String {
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

/// A term's name in words: its label, or R's name for it.
fn term_words(t: &TermFacts) -> String {
    if t.label.is_empty() {
        t.name.clone()
    } else {
        in_sentence(&t.label)
    }
}

/// The response in words.
fn response_words(f: &LmFacts) -> String {
    if f.response_label.is_empty() {
        f.response.clone()
    } else {
        in_sentence(&f.response_label)
    }
}

/// "a, b and c".
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The other predictors, for "holding ... fixed"; `None` when there are none.
fn others(f: &LmFacts, t: &TermFacts) -> Option<String> {
    let names: Vec<String> = f
        .slopes()
        .filter(|o| o.name != t.name)
        .map(term_words)
        .collect();
    match names.len() {
        0 => None,
        1..=4 => Some(and_list(&names)),
        _ => Some("the other predictors".into()),
    }
}

fn rows(f: &LmFacts) -> String {
    f.n.map_or_else(|| "the".into(), whole)
}

/// "in mpg ~ wt + hp + drat".
fn in_model(f: &LmFacts) -> String {
    if f.formula.is_empty() {
        "in this linear model".into()
    } else {
        format!("in {}", f.formula)
    }
}

/// The APA line for a term: b, its interval, t and p as papers write them.
pub fn apa_line(f: &LmFacts, t: &TermFacts, places: usize) -> String {
    let df = f
        .df_resid
        .map_or_else(String::new, |d| format!("({})", whole(d)));
    let p = if t.p < 0.001 {
        "p < .001".to_string()
    } else {
        format!("p = {}", format!("{:.3}", t.p).trim_start_matches('0'))
    };
    format!(
        "b = {}, 95% CI [{}, {}], t{df} = {}, {p}",
        num(t.estimate, places),
        num(t.low, places),
        num(t.high, places),
        num(t.t, places)
    )
}

/// The card for `topic`, or `None` when the model has no such number.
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
        Topic::Stars(name) => f.term(name).map(|t| stars_card(f, t)),
        Topic::Measure(m) => measure_card(f, *m, places),
    }
}

fn term_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let x = term_words(t);
    let y = response_words(f);
    let null = t.is_null();
    let held = others(f, t).map_or_else(String::new, |o| format!(", holding {o} fixed"));
    let n = rows(f);
    let mut readings = Vec::new();
    let size = if null {
        format!(
            "Not read as a size. The data fit no link between {x} and {y}{} ({}).",
            others(f, t).map_or_else(String::new, |o| format!(" once {o} are held fixed")),
            p_label(t.p)
        )
    } else {
        let way = if t.estimate < 0.0 { "lower" } else { "higher" };
        let what = if t.beta.is_some() {
            format!("Each one-unit rise in {x}")
        } else {
            // a factor's level or an interaction: no one-unit reading of its own
            format!("A one-unit change in {} (for a factor's level: being in it rather than the first level)", t.name)
        };
        format!(
            "{what} goes with {y} {} {way} on average{held}.",
            num(t.estimate.abs(), places)
        )
    };
    readings.push(Reading {
        value: num(t.estimate, places.max(3)),
        caption: "Estimate".into(),
        text: size,
    });
    if let (Some(beta), Some(sd)) = (t.beta, t.sd) {
        let way = if beta < 0.0 { "lower" } else { "higher" };
        let in_y = f.sd_y.map_or_else(String::new, |s| {
            format!(" ({} {})", num(beta.abs() * s, places), f.response)
        });
        let mut text = format!(
            "One standard deviation more {x} (one SD is {} in {}) goes with {} standard deviations {way} {y}{in_y}.",
            num(sd, places),
            t.name,
            num(beta.abs(), places)
        );
        let mut betas: Vec<f64> = f.slopes().filter_map(|o| o.beta.map(f64::abs)).collect();
        if betas.len() >= 2 {
            betas.sort_by(|a, b| b.total_cmp(a));
            let rank = betas.iter().position(|b| *b <= beta.abs()).unwrap_or(0);
            let place = match (betas.len(), rank) {
                (2, 0) => "the larger of the two".to_string(),
                (2, _) => "the smaller of the two".to_string(),
                (k, r) if r + 1 == k => format!("the smallest of the {k}"),
                (k, 0) => format!("the largest of the {k}"),
                (k, r) => format!("number {} of the {k}, largest first", r + 1),
            };
            text.push_str(&format!(" On this common scale it is {place}."));
        }
        readings.push(Reading {
            value: num(beta, places),
            caption: "Standardized β".into(),
            text,
        });
    }
    readings.push(Reading {
        value: num(t.se, places.max(3)),
        caption: "Std. error".into(),
        text: format!(
            "How far the estimate would move from sample to sample. 95% interval: {} to {}{}.",
            num(t.low, places.max(3)),
            num(t.high, places.max(3)),
            if null { ", which includes zero" } else { "" }
        ),
    });
    let far = f.t_crit.is_some_and(|c| t.t.abs() > c);
    readings.push(Reading {
        value: num(t.t, places),
        caption: "t value".into(),
        text: format!(
            "The estimate is {} standard errors {} zero; {}.",
            num(t.t.abs(), places),
            if t.t < 0.0 { "below" } else { "above" },
            if far {
                "far more than chance alone tends to give"
            } else {
                "chance alone often gives that much"
            }
        ),
    });
    let p_text = if null {
        format!(
            "Above 0.05, so the null (no link) is not rejected. That is not proof of no link: with {n} rows a small one may be too small to see."
        )
    } else {
        let once = if t.p < 0.00001 {
            "fewer than once in 100,000 samples".to_string()
        } else {
            format!("about once in {} samples", whole((1.0 / t.p).round()))
        };
        format!(
            "If {x} had no link with {y}, an estimate this far from zero would turn up {once}. It is not the chance the finding is wrong, nor how big the effect is."
        )
    };
    readings.push(Reading {
        value: p_label(t.p),
        caption: String::new(),
        text: p_text,
    });
    let sections = if null {
        vec![(
            "How it is usually reported".to_string(),
            format!(
                "As a null finding, with its size and interval, without reading the size: {}.",
                apa_line(f, t, places)
            ),
        )]
    } else {
        vec![(
            "Watch out".to_string(),
            format!(
                "These {n} rows show an association, not proof that {x} causes the change in {y}."
            ),
        )]
    };
    let context = if t.label.is_empty() {
        in_model(f)
    } else {
        format!("{} · {}", t.label, in_model(f))
    };
    Card {
        title: t.name.clone(),
        context,
        badge: null.then(|| "null finding at the 5% level".to_string()),
        readings,
        sections,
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
    }
}

fn intercept_card(f: &LmFacts, t: &TermFacts, places: usize) -> Card {
    let y = response_words(f);
    let zeros = if f.slopes().next().is_some() {
        " when every predictor is 0 (and each factor at its first level)"
    } else {
        ": with no predictors, the mean"
    };
    Card {
        title: "Intercept".into(),
        context: in_model(f),
        badge: None,
        readings: vec![
            Reading {
                value: num(t.estimate, places),
                caption: "Estimate".into(),
                text: format!(
                    "The {y} the line gives{zeros}. When 0 lies outside the data it is not read on its own; it sets where the line sits."
                ),
            },
            Reading {
                value: num(t.se, places),
                caption: "Std. error".into(),
                text: format!(
                    "How far it would move from sample to sample (95% interval {} to {}). It is large when 0 is far from the data; centring the predictors (taking their means away) gives an intercept for the average row.",
                    num(t.low, places),
                    num(t.high, places)
                ),
            },
            Reading {
                value: p_label(t.p),
                caption: String::new(),
                text: "Tests whether the line's height at 0 is 0, which is seldom a question worth asking.".into(),
            },
        ],
        sections: Vec::new(),
        read_more: manual("The intercept"),
        elsewhere: ELSEWHERE,
        sources: vec![GELMAN_HILL],
    }
}

fn stars_card(f: &LmFacts, t: &TermFacts) -> Card {
    let shown = stars(t.p);
    Card {
        title: if shown.is_empty() {
            "No stars".into()
        } else {
            shown.into()
        },
        context: if t.is_intercept() {
            format!("Intercept · {}", in_model(f))
        } else {
            format!("{} · {}", t.name, in_model(f))
        },
        badge: None,
        readings: vec![Reading {
            value: p_label(t.p),
            caption: String::new(),
            text: format!(
                "The stars only say which line p falls under: *** below 0.001, ** below 0.01, * below 0.05, . below 0.1. A paper usually gives the exact p (here {}) or the interval.",
                p_label(t.p)
            ),
        }],
        sections: Vec::new(),
        read_more: manual("Coefficients"),
        elsewhere: ELSEWHERE,
        sources: vec![ASA],
    }
}

fn measure_card(f: &LmFacts, m: Measure, places: usize) -> Option<Card> {
    let value = m.value(f)?;
    let y = response_words(f);
    let names: Vec<String> = f.slopes().map(term_words).collect();
    let k = f.df_model.unwrap_or(names.len() as f64);
    let k_words = |k: f64| {
        if (k - 1.0).abs() < f64::EPSILON {
            "one predictor".to_string()
        } else {
            format!("{} predictors", whole(k))
        }
    };
    let together = match names.len() {
        0 => "the model".to_string(),
        1 => names.first().cloned().unwrap_or_default(),
        2..=4 => format!("{} together", and_list(&names)),
        _ => format!("the {} predictors together", names.len()),
    };
    let pct = |x: f64| format!("{:.0}%", (x * 100.0).clamp(0.0, 100.0));
    let shown = num(value, places);
    let (what, why, watch, section, sources) = match m {
        Measure::R2 => {
            let ar2 = f
                .adj_r2
                .map_or_else(String::new, |a| format!(" ({})", num(a, places)));
            (
                format!(
                    "The share of the differences in {y} that the model accounts for. {shown} means {together} account for {} of them.",
                    pct(value)
                ),
                format!(
                    "{} is left unexplained. R² never falls when you add a predictor, even a useless one, so to compare models use Adjusted R²{ar2} or AIC.",
                    pct(1.0 - value)
                ),
                "A high R² does not mean the model is right or causal. Check the residuals too.".to_string(),
                "Measures of fit",
                vec![KVALSETH, FOX],
            )
        }
        Measure::AdjR2 => {
            let gap = f.r2.map(|r| r - value);
            let charge = gap.map_or_else(String::new, |g| {
                format!(
                    " Here it is {} below R², {} for {}.",
                    num(g, places),
                    if g < 0.05 {
                        "a small charge"
                    } else {
                        "a large charge: some predictors may add little"
                    },
                    k_words(k)
                )
            });
            (
                format!(
                    "R² with a charge for each predictor: {shown} here. It can fall when a predictor adds less than chance would."
                ),
                format!("Use it to compare models with different numbers of predictors on the same rows.{charge}"),
                "Still not a test; Objects > Model > Compare models gives the F test between nested models.".to_string(),
                "Measures of fit",
                vec![KVALSETH, FOX],
            )
        }
        Measure::Sigma => {
            let df = f.df_resid.map_or_else(String::new, |d| {
                format!(", on {} degrees of freedom", whole(d))
            });
            (
                format!(
                    "The typical distance between a row's {y} and the line: about {shown} {}{df}.",
                    f.response
                ),
                format!(
                    "It is in the units of {}, so it is easy to judge: a prediction for one row is usually off by up to about {} either way.",
                    f.response,
                    num(2.0 * value, 1)
                ),
                "It assumes the spread is even; the Breusch–Pagan test in Objects > Model > Diagnostics checks that.".to_string(),
                "Measures of fit",
                vec![FOX],
            )
        }
        Measure::F => {
            let dfs = match (f.df_model, f.df_resid) {
                (Some(a), Some(b)) => format!("({}, {})", whole(a), whole(b)),
                _ => String::new(),
            };
            let p = f
                .f_p
                .map_or_else(String::new, |p| format!(", {}", p_label(p)));
            let watch = if names.len() == 1 {
                "With one predictor it is the same test as that slope's t (F is t squared)."
            } else {
                "Almost always small with real predictors, so it is rarely the finding a paper reports."
            };
            (
                format!(
                    "Tests whether all {} slopes are zero together: F{dfs} = {shown}{p}.",
                    whole(k)
                ),
                format!(
                    "A small p says the predictors together tell you something about {y}. It says nothing about which one."
                ),
                watch.to_string(),
                "The F test",
                vec![FOX, ASA],
            )
        }
    };
    Some(Card {
        title: match m {
            Measure::Sigma => "Residual standard error".into(),
            _ => m.name().into(),
        },
        context: format!("{shown} {}", in_model(f)),
        badge: None,
        readings: Vec::new(),
        sections: vec![
            ("What it is".into(), what),
            ("Why it matters here".into(), why),
            ("Watch out".into(), watch),
        ],
        read_more: manual(section),
        elsewhere: ELSEWHERE,
        sources,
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
        term\t(Intercept)\t29.3949344581365\t6.15630336511379\t4.77477029879816\t5.13367815303997e-05\t16.7843186779793\t42.0055502382936\tNA\tNA\tNA\t\n\
        term\twt\t-3.22795405462965\t0.796398311619574\t-4.05319047960462\t0.00036429613462881\t-4.85930204386486\t-1.59660606539444\t-0.524048928758645\t0.978457442989742\t3.21725\tWeight (1,000 lb)\n\
        term\thp\t-0.0322304032498208\t0.00892454338118451\t-3.61143443123059\t0.00117841456578498\t-0.0505115016491007\t-0.013949304850541\t-0.366654711518428\t68.5628684893219\t146.6875\t\n\
        term\tdrat\t1.61504853615887\t1.22698265641299\t1.31627658118686\t0.198755387404911\t-0.898311500096409\t4.12840857241414\t0.143278505562619\t0.534678736071075\t3.5965625\t\n";

    fn facts() -> LmFacts {
        parse_lm(MTCARS).unwrap_or_default()
    }

    fn all_text(c: &Card) -> String {
        let mut s = format!("{}\n{}\n", c.title, c.context);
        for r in &c.readings {
            s.push_str(&format!("{} {} {}\n", r.value, r.caption, r.text));
        }
        for (h, t) in &c.sections {
            s.push_str(&format!("{h}: {t}\n"));
        }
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
        assert_eq!(c.title, "wt");
        assert_eq!(c.context, "Weight (1,000 lb) · in mpg ~ wt + hp + drat");
        assert_eq!(c.badge, None);
        let text = all_text(&c);
        assert!(
            text.contains("Each one-unit rise in weight (1,000 lb) goes with miles per gallon 3.23 lower on average, holding hp and drat fixed."),
            "{text}"
        );
        assert!(text.contains("−0.52 Standardized β"), "{text}");
        assert!(
            text.contains("On this common scale it is the largest of the 3."),
            "{text}"
        );
        assert!(text.contains("95% interval: −4.859 to −1.597."), "{text}");
        assert!(
            text.contains("4.05 standard errors below zero; far more than chance"),
            "{text}"
        );
        assert!(text.contains("p-value: 0.00036"), "{text}");
        assert!(text.contains("about once in 2,745 samples"), "{text}");
        assert!(
            text.contains("Watch out: These 32 rows show an association"),
            "{text}"
        );
        assert_eq!(c.sources, vec![GELMAN_HILL, ASA]);
    }

    #[test]
    fn a_null_term_says_so_and_how_it_is_reported() {
        let c = card(&facts(), &Topic::Term("drat".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.badge.as_deref(), Some("null finding at the 5% level"));
        let text = all_text(&c);
        assert!(text.contains("Not read as a size."), "{text}");
        assert!(text.contains("which includes zero"), "{text}");
        assert!(
            text.contains("not proof of no link: with 32 rows"),
            "{text}"
        );
        assert!(
            text.contains("b = 1.62, 95% CI [−0.90, 4.13], t(28) = 1.32, p = .199"),
            "{text}"
        );
        assert!(text.contains("the smallest of the 3"), "{text}");
        assert_eq!(
            c.read_more.label,
            "Reading a linear model › Results that are not significant"
        );
        assert_eq!(c.sources, vec![ALTMAN, ASA]);
    }

    #[test]
    fn the_intercept_stars_and_measures_have_their_cards() {
        let f = facts();
        let c = card(&f, &Topic::Term("(Intercept)".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.title, "Intercept");
        assert!(all_text(&c).contains("p-value: 0.00005"));
        let c = card(&f, &Topic::Stars("wt".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.title, "***");
        assert!(all_text(&c).contains("here p-value: 0.00036"));
        let c = card(&f, &Topic::Stars("drat".into()), 2).unwrap_or_else(|| panic!());
        assert_eq!(c.title, "No stars");
        let c = card(&f, &Topic::Measure(Measure::R2), 2).unwrap_or_else(|| panic!());
        let text = all_text(&c);
        assert!(
            text.contains("weight (1,000 lb), hp and drat together account for 84% of them."),
            "{text}"
        );
        assert!(text.contains("16% is left unexplained"), "{text}");
        assert!(text.contains("Adjusted R² (0.82)"), "{text}");
        let c = card(&f, &Topic::Measure(Measure::AdjR2), 2).unwrap_or_else(|| panic!());
        assert!(
            all_text(&c).contains("Here it is 0.017 below R², a small charge for 3 predictors.")
        );
        let c = card(&f, &Topic::Measure(Measure::Sigma), 2).unwrap_or_else(|| panic!());
        let text = all_text(&c);
        assert!(
            text.contains("about 2.56 mpg, on 28 degrees of freedom."),
            "{text}"
        );
        assert!(text.contains("up to about 5.1 either way"), "{text}");
        let c = card(&f, &Topic::Measure(Measure::F), 2).unwrap_or_else(|| panic!());
        let text = all_text(&c);
        assert!(
            text.contains("F(3, 28) = 47.88, p-value: < .00001."),
            "{text}"
        );
        assert_eq!(c.citations(), format!("{FOX}\n{ASA}"));
        assert!(card(&f, &Topic::Term("nope".into()), 2).is_none());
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
        assert_eq!(
            and_list(&["a".into(), "b".into(), "c".into()]),
            "a, b and c"
        );
    }
}
