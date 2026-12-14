//! P8.7.4: Compare models. Linear models pinned in a session are put side by
//! side (and, since P8.7o, logistic models, which are compared with the
//! likelihood-ratio test in place of the F test, McFadden's R² and the
//! deviance in place of R² and adjusted R²; the two kinds are never mixed): each term with its estimate and R's stars, R², adjusted R², AIC, BIC
//! and the rows used, and a verdict in plain words: whether the rows used are
//! the same (the comparison is not valid when they are not), and which model
//! fits better (R's F test of nested models, AIC and BIC for any). Every
//! number is R's ([`CompareFacts`], read from R's own lines); the words come
//! from fixed rules, never from a service. Exact p values are plain decimals,
//! "p-value: 0.19876", and "p-value: < .00001" below that.

use rcraft_catalog::model_checks::Fit;
use rcraft_catalog::model_compare::{self, Family};
pub use rcraft_rproto::compare::{
    parse_compare, Coef, CompareFacts, ModelRow, Step as TestStep, MAX_MODELS,
};
pub use rcraft_rproto::model::ModelKind;

use crate::explain::{
    fixed, manual, num, p_label, stars, Elsewhere, LmFacts, ManualLink, Note, Tone,
    UCLA_REGRESSION_OUTPUT,
};

/// A linear model kept for Compare models: what is needed to run it again
/// and to name it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pin {
    /// The model object, or empty.
    pub object: String,
    /// The model's call, or empty.
    pub call: String,
    /// The data frame the call names, or empty.
    pub data: String,
    pub formula: String,
    /// Rows used and R², to tell a model pinned twice.
    pub n: Option<f64>,
    pub r2: Option<f64>,
    /// Which kind of model: linear, logistic (`glm(..., family = binomial)`)
    /// or Poisson (`glm(..., family = poisson)`).
    pub kind: ModelKind,
}

impl Eq for Pin {}

impl Pin {
    /// A pin of the model `facts` came from; `None` when RCraft has neither
    /// its object nor a call that may be run again.
    pub fn from_facts(f: &LmFacts) -> Option<Pin> {
        if f.object.is_empty() && f.call.is_empty() {
            return None;
        }
        Some(Pin {
            object: f.object.clone(),
            call: f.call.clone(),
            data: f.data.clone(),
            formula: f.formula.clone(),
            n: f.n,
            r2: f.r2.or(f.mcfadden),
            kind: f.kind,
        })
    }

    fn fit(&self) -> Fit<'_> {
        Fit {
            object: &self.object,
            call: &self.call,
            data: &self.data,
        }
    }
}

/// The R that compares `pins`: the printed version (`show`) or the one run
/// out of sight to fill the window. `common` fits each model again on the
/// rows every model can use. `None` when the kinds of model are mixed.
pub fn code(pins: &[Pin], common: bool, show: bool) -> Option<String> {
    let kind = pins.first()?.kind;
    if pins.iter().any(|p| p.kind != kind) {
        return None;
    }
    let family = match kind {
        ModelKind::Linear => Family::Linear,
        ModelKind::Logistic => Family::Logistic,
        ModelKind::Poisson => Family::Poisson,
        ModelKind::ZeroInfl => Family::ZeroInfl,
        ModelKind::NegBin => Family::NegBin,
        // a zero part is compared with its count part
        ModelKind::ZeroPart => return None,
    };
    let fits: Vec<Fit> = pins.iter().map(Pin::fit).collect();
    model_compare::compare(&fits, common, show, family)
}

/// Whether the models can be fitted again on the rows they share: they all
/// read one plain data frame.
pub fn can_refit(pins: &[Pin]) -> bool {
    let fits: Vec<Fit> = pins.iter().map(Pin::fit).collect();
    model_compare::shared_data(&fits).is_some()
}

/// A model's name for a reader: "Model 1".
pub fn label(i: usize) -> String {
    model_compare::label(i)
}

// ---- the table ----

/// One term's row: its estimate with R's stars and its standard error in each
/// model, empty where a model has no such term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermRow {
    pub name: String,
    pub cells: Vec<String>,
    pub ses: Vec<String>,
}

/// A fit measure's row, with the column of the best model when there is one
/// to name (the lowest AIC or BIC, the highest adjusted R²).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FitRow {
    pub name: &'static str,
    pub cells: Vec<String>,
    pub best: Option<usize>,
}

/// The models side by side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// "Model 1", ... with each model's formula under it.
    pub models: Vec<(String, String)>,
    pub terms: Vec<TermRow>,
    pub fit: Vec<FitRow>,
    /// The kind of model: logistic estimates are log odds, Poisson ones log
    /// counts.
    pub kind: ModelKind,
}

/// The kind of model the facts are of; linear when R did not say.
pub fn kind_of(f: &CompareFacts) -> ModelKind {
    if f.is_logistic() {
        ModelKind::Logistic
    } else if f.is_poisson() {
        ModelKind::Poisson
    } else if f.is_negbin() {
        ModelKind::NegBin
    } else if f.is_zeroinfl() {
        ModelKind::ZeroInfl
    } else {
        ModelKind::Linear
    }
}

/// The index of the smallest (or largest) value, when it is alone.
fn best_of(values: &[Option<f64>], lowest: bool) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, v) in values.iter().enumerate() {
        let v = (*v)?;
        best = match best {
            Some((_, b)) if (lowest && v >= b) || (!lowest && v <= b) => best,
            _ => Some((i, v)),
        };
    }
    best.map(|(i, _)| i)
}

/// Whether the measures can be compared across the models: the same rows and
/// the same outcome.
pub fn comparable(f: &CompareFacts) -> bool {
    f.rows_same && f.response_same && f.kind_same()
}

/// The coefficient of `model` named `name`.
fn coef_of<'a>(model: &'a ModelRow, name: &str) -> Option<&'a Coef> {
    model.coefs.iter().find(|c| c.name == name)
}

/// The table: terms in the order models first name them, the intercept first
/// when there is one.
pub fn table(f: &CompareFacts, places: usize) -> Table {
    let mut names: Vec<&str> = Vec::new();
    for m in &f.models {
        for c in &m.coefs {
            if !names.contains(&c.name.as_str()) {
                names.push(&c.name);
            }
        }
    }
    // the intercepts first (a zero-inflated model has one for each part)
    let (first, rest): (Vec<&str>, Vec<&str>) =
        names.iter().partition(|n| n.ends_with("(Intercept)"));
    names = first.into_iter().chain(rest).collect();
    let terms = names
        .into_iter()
        .map(|name| TermRow {
            name: name.to_string(),
            cells: f
                .models
                .iter()
                .map(|m| {
                    coef_of(m, name).map_or(String::new(), |c| {
                        format!("{}{}", num(c.estimate, places.max(3)), stars(c.p))
                    })
                })
                .collect(),
            ses: f
                .models
                .iter()
                .map(|m| {
                    coef_of(m, name)
                        .map_or(String::new(), |c| format!("({})", num(c.se, places.max(3))))
                })
                .collect(),
        })
        .collect();
    let col = |get: fn(&ModelRow) -> Option<f64>| -> Vec<Option<f64>> {
        f.models.iter().map(get).collect()
    };
    let shown = |values: &[Option<f64>], text: &dyn Fn(f64) -> String| -> Vec<String> {
        values
            .iter()
            .map(|v| v.map_or("NA".to_string(), text))
            .collect()
    };
    let (r2, adj, aic, bic, n) = (
        col(|m| m.r2),
        col(|m| m.adj_r2),
        col(|m| m.aic),
        col(|m| m.bic),
        col(|m| m.n),
    );
    let ok = comparable(f);
    let pick = |v: &[Option<f64>], lowest: bool| if ok { best_of(v, lowest) } else { None };
    let kind = kind_of(f);
    let mut fit = if matches!(kind, ModelKind::ZeroInfl | ModelKind::NegBin) {
        // the log likelihood always rises when a term is added, so it names no best
        let ll = col(|m| m.log_lik);
        let disp = col(|m| m.dispersion);
        vec![
            FitRow {
                name: "Log likelihood",
                cells: shown(&ll, &|x| fixed(x, 2)),
                best: None,
            },
            FitRow {
                name: "Pearson χ² / df",
                cells: shown(&disp, &|x| fixed(x, 2)),
                best: None,
            },
        ]
    } else if kind == ModelKind::Poisson {
        // the deviance always falls when a term is added, so it names no best
        let dev = col(|m| m.deviance);
        let disp = col(|m| m.dispersion);
        vec![
            FitRow {
                name: "Deviance",
                cells: shown(&dev, &|x| fixed(x, 2)),
                best: None,
            },
            FitRow {
                name: "Pearson χ² / df",
                cells: shown(&disp, &|x| fixed(x, 2)),
                best: None,
            },
        ]
    } else if kind == ModelKind::Logistic {
        let dev = col(|m| m.deviance);
        vec![
            FitRow {
                name: "McFadden R²",
                cells: shown(&r2, &|x| fixed(x, 3)),
                best: None,
            },
            FitRow {
                name: "Deviance",
                cells: shown(&dev, &|x| fixed(x, 2)),
                best: None,
            },
        ]
    } else {
        vec![
            FitRow {
                name: "R²",
                cells: shown(&r2, &|x| fixed(x, 3)),
                best: None,
            },
            FitRow {
                name: "Adjusted R²",
                cells: shown(&adj, &|x| fixed(x, 3)),
                best: pick(&adj, false),
            },
        ]
    };
    fit.extend([
        FitRow {
            name: "AIC",
            cells: shown(&aic, &|x| fixed(x, 2)),
            best: pick(&aic, true),
        },
        FitRow {
            name: "BIC",
            cells: shown(&bic, &|x| fixed(x, 2)),
            best: pick(&bic, true),
        },
        FitRow {
            name: "Rows used",
            cells: shown(&n, &|x| num(x, 0)),
            best: None,
        },
    ]);
    Table {
        models: f
            .models
            .iter()
            .map(|m| (m.label.clone(), m.formula.clone()))
            .collect(),
        terms,
        fit,
        kind,
    }
}

impl Table {
    /// The table as tab-separated lines, which paste as cells into Word:
    /// each estimate with its stars and its standard error under it.
    pub fn text(&self) -> String {
        let mut out = String::from("Table 1\n");
        out.push_str("Term");
        for (label, _) in &self.models {
            out.push('\t');
            out.push_str(label);
        }
        out.push('\n');
        for t in &self.terms {
            out.push_str(&t.name);
            for c in &t.cells {
                out.push('\t');
                out.push_str(c);
            }
            out.push('\n');
            for s in &t.ses {
                out.push('\t');
                out.push_str(s);
            }
            out.push('\n');
        }
        for row in &self.fit {
            out.push_str(row.name);
            for c in &row.cells {
                out.push('\t');
                out.push_str(c);
            }
            out.push('\n');
        }
        out.push_str(match self.kind {
            ModelKind::Logistic => "Note. Estimates are log odds; standard errors in parentheses. *** p < .001. ** p < .01. * p < .05. . p < .1.\n",
            ModelKind::ZeroInfl => "Note. Estimates are log expected counts (log rates when a model has an offset) for the count part and log odds of an always-zero case for the zero part; standard errors in parentheses. *** p < .001. ** p < .01. * p < .05. . p < .1.\n",
            ModelKind::Poisson | ModelKind::NegBin | ModelKind::ZeroPart => "Note. Estimates are log expected counts (log rates when a model has an offset); standard errors in parentheses. *** p < .001. ** p < .01. * p < .05. . p < .1.\n",
            ModelKind::Linear => "Note. Standard errors in parentheses. *** p < .001. ** p < .01. * p < .05. . p < .1.\n",
        });
        out
    }
}

// ---- the verdict ----

fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

fn whole(x: f64) -> String {
    num(x, 0)
}

/// The terms the larger model has that the smaller does not.
fn added(small: &ModelRow, big: &ModelRow) -> Vec<String> {
    big.coefs
        .iter()
        .filter(|c| !small.coefs.iter().any(|s| s.name == c.name))
        .map(|c| c.name.clone())
        .collect()
}

/// How an information criterion reads a gap from the lowest (Burnham and
/// Anderson 2002): under 2 the models are about equally supported, 2 to 10
/// the higher one is less supported, over 10 it has essentially no support.
fn gap_reading(delta: f64) -> &'static str {
    if delta < 2.0 {
        "about equally well supported"
    } else if delta <= 10.0 {
        "less well supported"
    } else {
        "essentially unsupported"
    }
}

/// One information criterion's sentence: who is lowest, and how far the
/// others are.
fn criterion(name: &str, f: &CompareFacts, get: fn(&ModelRow) -> Option<f64>) -> Option<String> {
    let values: Vec<Option<f64>> = f.models.iter().map(get).collect();
    let best = best_of(&values, true)?;
    let low = values.get(best).copied().flatten()?;
    let best_label = &f.models.get(best)?.label;
    let others: Vec<String> = f
        .models
        .iter()
        .zip(&values)
        .enumerate()
        .filter(|(i, _)| *i != best)
        .filter_map(|(_, (m, v))| {
            let d = (*v)? - low;
            Some(format!(
                "{} is {} higher ({})",
                m.label,
                fixed(d, 2),
                gap_reading(d)
            ))
        })
        .collect();
    let mut text = format!("{name} is lowest for {best_label} ({}).", fixed(low, 2));
    if !others.is_empty() {
        text.push_str(&format!(" {}.", capital_first(&and_list(&others))));
    }
    Some(text)
}

fn capital_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(a) => a.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn note(tone: Tone, lead: &str, text: impl Into<String>) -> Note {
    Note {
        tone,
        lead: lead.to_string(),
        text: text.into(),
    }
}

/// The model with the lowest of `get`, when it is alone at the top.
fn lowest(f: &CompareFacts, get: fn(&ModelRow) -> Option<f64>) -> Option<usize> {
    let v: Vec<Option<f64>> = f.models.iter().map(get).collect();
    best_of(&v, true)
}

/// The verdict in plain words, from fixed rules over R's numbers.
pub fn verdict(f: &CompareFacts) -> Vec<Note> {
    let mut out = Vec::new();
    let kind = kind_of(f);
    // logistic and Poisson models are worked by the likelihood-ratio test
    let logistic = kind != ModelKind::Linear;
    // these two have a log likelihood and no deviance to compare
    let zero_inflated = matches!(kind, ModelKind::ZeroInfl | ModelKind::NegBin);
    let (test, test_lead, r2) = if zero_inflated {
        (
            "likelihood-ratio test",
            "Likelihood-ratio test.",
            "the log likelihood",
        )
    } else if kind == ModelKind::Poisson {
        (
            "likelihood-ratio test",
            "Likelihood-ratio test.",
            "the deviance",
        )
    } else if logistic {
        (
            "likelihood-ratio test",
            "Likelihood-ratio test.",
            "McFadden R²",
        )
    } else {
        ("F test", "F test.", "R²")
    };
    let counts: Vec<String> = f
        .models
        .iter()
        .map(|m| m.n.map_or("NA".to_string(), whole))
        .collect();
    if f.refit {
        let rows = f
            .rows_common
            .map_or(String::new(), |n| format!(" {}", whole(n)));
        out.push(note(
            Tone::Plain,
            "Fitted again on the same rows.",
            format!(
                "Each model was fitted again on the{rows} rows that have a value for every variable any of the models uses. The numbers above are from these refits, not from the models as you fitted them."
            ),
        ));
    }
    if !f.kind_same() {
        out.push(note(
            Tone::Warn,
            "Not the same kind of model.",
            "Linear, logistic, Poisson, negative binomial and zero-inflated models are not compared with each other (nor a zero-inflated Poisson model with a zero-inflated negative binomial one): their fit measures and tests are worked on different scales. Pin models of one kind.",
        ));
        return out;
    }
    if !f.response_same {
        let outcomes: Vec<String> = f
            .models
            .iter()
            .map(|m| format!("{} explains {}", m.label, m.response))
            .collect();
        out.push(note(
            Tone::Warn,
            "Not the same outcome.",
            format!(
                "{}. {r2}, AIC, BIC and the {test} only compare models of the same outcome, so no model is called better.",
                and_list(&outcomes)
            ),
        ));
        return out;
    }
    if !f.rows_same {
        let mut text = format!(
            "The models used {} rows. AIC, BIC and the {test} compare models fitted to the same rows: a model that left rows out (a value missing for one of its predictors) is judged on different cases, so this comparison is not valid and no model is called better.",
            and_list(&counts)
        );
        if let Some(n) = f.rows_common.filter(|n| *n > 0.0) {
            text.push_str(&format!(
                " {} rows have a value for every variable any model uses.",
                whole(n)
            ));
        }
        out.push(note(Tone::Warn, "Not the same rows.", text));
        return out;
    }
    let n = f
        .models
        .first()
        .and_then(|m| m.n)
        .map_or(String::new(), |n| format!(" {}", whole(n)));
    out.push(note(
        Tone::Good,
        "Same rows.",
        format!("Every model used the same{n} rows, so the comparison is fair."),
    ));

    if f.nested.is_empty() {
        out.push(note(
            Tone::Plain,
            "Not nested.",
            format!("Neither model is a special case of the other (one has a term the other lacks, and the reverse), so the {test} does not apply. AIC and BIC do not need nesting: they compare any models fitted to the same rows and the same outcome."),
        ));
    } else {
        // read up the chain, stopping at the first test that is not significant
        let mut chosen = f.nested.first().copied().unwrap_or(1);
        let mut stopped = false;
        for s in &f.steps {
            let (Some(small), Some(big)) = (f.model(s.from), f.model(s.to)) else {
                continue;
            };
            let better = s.p < 0.05;
            let terms = added(small, big);
            let what = if terms.is_empty() {
                "more terms".to_string()
            } else {
                and_list(&terms)
            };
            let reading = match (better, logistic) {
                (true, false) => "The extra terms improve the fit by more than chance would (p below .05), so the larger model fits better.",
                (false, false) => "The extra terms do not improve the fit by more than chance would (p of .05 or more), so the smaller model is enough.",
                (true, true) if zero_inflated => "The extra terms raise the log likelihood (the fit) by more than chance would (p below .05), so the larger model fits better.",
                (false, true) if zero_inflated => "The extra terms do not raise the log likelihood (the fit) by more than chance would (p of .05 or more), so the smaller model is enough.",
                (true, true) => "The extra terms lower the deviance (the misfit) by more than chance would (p below .05), so the larger model fits better.",
                (false, true) => "The extra terms do not lower the deviance (the misfit) by more than chance would (p of .05 or more), so the smaller model is enough.",
            };
            // for logistic models `f` holds the drop in deviance, the chi-square
            let stat = if logistic {
                format!("χ²({}) = {}", num(s.df, 0), num(s.f, 2))
            } else {
                format!(
                    "F({}, {}) = {}",
                    num(s.df, 0),
                    num(s.df_resid, 0),
                    num(s.f, 2)
                )
            };
            out.push(note(
                if better { Tone::Good } else { Tone::Plain },
                test_lead,
                format!(
                    "{} adds {what} to {}. {stat}, {}. {reading}",
                    big.label,
                    small.label,
                    p_label(s.p),
                ),
            ));
            if !stopped {
                if better {
                    chosen = s.to;
                } else {
                    stopped = true;
                }
            }
        }
        if let Some(m) = f.model(chosen) {
            let word = if f.steps.len() > 1 {
                "reading the tests up from the smallest model and stopping at the first that is not significant"
            } else {
                "at the .05 level"
            };
            out.push(note(
                Tone::Good,
                &format!("The {test} prefers {}.", m.label),
                format!("The model {} is the one to keep, {word}.", m.formula),
            ));
        }
    }

    let aic = criterion("AIC", f, |m| m.aic);
    let bic = criterion("BIC", f, |m| m.bic);
    if aic.is_some() || bic.is_some() {
        let mut text = [aic, bic]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        if let (Some(a), Some(b)) = (lowest(f, |m| m.aic), lowest(f, |m| m.bic)) {
            if a == b {
                if let Some(m) = f.models.get(a) {
                    text.push_str(&format!(" AIC and BIC agree on {}.", m.label));
                }
            } else {
                text.push_str(
                    " AIC and BIC disagree: BIC charges more for each term (the log of the number of rows against 2), so it leans to the smaller model.",
                );
            }
        }
        out.push(note(Tone::Plain, "AIC and BIC.", text));
    }
    let spread: Vec<String> = f
        .models
        .iter()
        .filter_map(|m| {
            let d = m.dispersion.filter(|d| *d > 1.5)?;
            Some(format!("{} ({})", m.label, fixed(d, 2)))
        })
        .collect();
    if kind == ModelKind::Poisson && !spread.is_empty() {
        out.push(note(
            Tone::Warn,
            "The counts vary more than Poisson expects.",
            format!(
                "Pearson χ² / df is over 1.5 for {}. The likelihood-ratio test and AIC take the Poisson spread as given, so with more spread than that their p-values are too small and they lean to the larger model. Look at each model's Model checks before you rely on them.",
                and_list(&spread)
            ),
        ));
    }
    if zero_inflated && !spread.is_empty() {
        out.push(note(
            Tone::Warn,
            "The counts vary more than the model expects.",
            format!(
                "Pearson χ² / df is over 1.5 for {}. The likelihood-ratio test and AIC take the model's spread as given, so with more spread than that their p-values are too small and they lean to the larger model. Look at each model's Model checks before you rely on them.",
                and_list(&spread)
            ),
        ));
    }
    out.push(note(
        Tone::Plain,
        "Read with care.",
        if logistic {
            "Lower AIC and BIC are better. A better fit is not a correct model: look at each model's Model checks, and choose by what the model is for."
        } else {
            "Lower AIC and BIC are better; R² never falls when a term is added, so it cannot choose, and adjusted R² charges for each term. A better fit is not a correct model: look at each model's Model checks, and choose by what the model is for."
        },
    ));
    out
}

// ---- the words round the window ----

pub const AKAIKE: &str = "Akaike, H. (1974). A new look at the statistical model identification. IEEE Transactions on Automatic Control, 19(6), 716–723.";
pub const SCHWARZ: &str =
    "Schwarz, G. (1978). Estimating the dimension of a model. The Annals of Statistics, 6(2), 461–464.";
pub const BURNHAM_ANDERSON: &str = "Burnham, K. P., & Anderson, D. R. (2002). Model Selection and Multimodel Inference: A Practical Information-Theoretic Approach (2nd ed.). Springer.";

/// Why the comparison is worked as it is, with the references; logistic
/// models add the likelihood-ratio test's and McFadden's R²'s, Poisson
/// models Cameron and Trivedi's and Hilbe's.
pub fn sources(kind: ModelKind) -> Vec<&'static str> {
    let mut out = vec![crate::explain::FOX, BURNHAM_ANDERSON, AKAIKE, SCHWARZ];
    match kind {
        ModelKind::Linear => {}
        ModelKind::Logistic => out.extend([crate::logit::HOSMER, crate::logit::MCFADDEN]),
        ModelKind::Poisson | ModelKind::NegBin | ModelKind::ZeroPart => {
            out.extend([crate::poisson::CAMERON, crate::poisson::HILBE])
        }
        ModelKind::ZeroInfl => out.extend([
            crate::poisson::CAMERON,
            crate::poisson::HILBE,
            crate::zeroinfl::ZEILEIS,
        ]),
    }
    out
}

/// Where the manual says more.
pub fn read_more() -> ManualLink {
    manual("Compare models")
}

/// Where the manual says more for this kind of model: a zero-inflated model has
/// its own page.
pub fn read_more_for(kind: ModelKind) -> ManualLink {
    if kind == ModelKind::ZeroInfl {
        crate::zeroinfl::manual("Compare models")
    } else if kind == ModelKind::NegBin {
        ManualLink {
            slug: crate::poisson::NEGBIN_MANUAL_PAGE,
            label: "Reading a negative binomial model › Compare models".to_string(),
        }
    } else {
        read_more()
    }
}

pub const ELSEWHERE: Elsewhere = Elsewhere {
    url: UCLA_REGRESSION_OUTPUT,
    label: "UCLA statistics pages › regression output, annotated",
};

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::compare::Coef;

    fn coef(name: &str, estimate: f64, p: f64) -> Coef {
        Coef {
            name: name.into(),
            estimate,
            se: 0.5,
            p,
        }
    }

    fn model(i: usize, formula: &str, coefs: Vec<Coef>, aic: f64, bic: f64) -> ModelRow {
        ModelRow {
            label: label(i),
            formula: formula.into(),
            response: "mpg".into(),
            n: Some(32.0),
            r2: Some(0.8),
            adj_r2: Some(0.78),
            aic: Some(aic),
            bic: Some(bic),
            coefs,
            ..ModelRow::default()
        }
    }

    fn two() -> CompareFacts {
        let small = model(
            1,
            "mpg ~ wt + hp",
            vec![
                coef("(Intercept)", 37.2, 1e-20),
                coef("wt", -3.88, 1e-6),
                coef("hp", -0.03, 0.002),
            ],
            156.65,
            162.51,
        );
        let big = model(
            2,
            "mpg ~ wt + hp + drat",
            vec![
                coef("wt", -3.23, 0.0004),
                coef("(Intercept)", 29.4, 0.0001),
                coef("hp", -0.032, 0.0012),
                coef("drat", 1.6, 0.1988),
            ],
            156.9,
            164.2,
        );
        CompareFacts {
            models: vec![small, big],
            rows_same: true,
            rows_common: Some(32.0),
            response_same: true,
            kind: "lm".into(),
            refit: false,
            nested: vec![1, 2],
            steps: vec![rcraft_rproto::compare::Step {
                from: 1,
                to: 2,
                df: 1.0,
                df_resid: 28.0,
                sum_sq: Some(11.3),
                f: 1.7324,
                p: 0.19876,
            }],
        }
    }

    fn words(notes: &[Note]) -> String {
        notes
            .iter()
            .map(|n| format!("{} {}", n.lead, n.text))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// am ~ wt against am ~ wt + hp in mtcars, R's numbers.
    fn logit_pair() -> CompareFacts {
        let mut f = two();
        f.kind = "binomial logit".into();
        for m in &mut f.models {
            m.response = "am".into();
            m.adj_r2 = None;
        }
        f.models[0].formula = "am ~ wt".into();
        f.models[0].r2 = Some(0.556414454731077);
        f.models[0].deviance = Some(19.1760848074451);
        f.models[1].formula = "am ~ wt + hp".into();
        f.models[1].r2 = Some(0.767310373907582);
        f.models[1].deviance = Some(10.059110472267);
        f.steps[0] = rcraft_rproto::compare::Step {
            from: 1,
            to: 2,
            df: 1.0,
            df_resid: 29.0,
            sum_sq: None,
            f: 9.11697433517809,
            p: 0.00253248481199101,
        };
        f
    }

    #[test]
    fn logistic_models_get_the_likelihood_ratio_test_and_mcfadden() {
        let f = logit_pair();
        let text = words(&verdict(&f));
        assert!(
            text.contains("Likelihood-ratio test. Model 2 adds drat to Model 1. χ²(1) = 9.12, p-value: 0.00253."),
            "{text}"
        );
        assert!(text.contains("lower the deviance (the misfit)"));
        assert!(text.contains("The likelihood-ratio test prefers Model 2."));
        assert!(!text.contains("F test") && !text.contains("F("), "{text}");
        let t = table(&f, 2);
        let names: Vec<&str> = t.fit.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            ["McFadden R²", "Deviance", "AIC", "BIC", "Rows used"]
        );
        assert_eq!(t.fit[0].cells, ["0.556", "0.767"]);
        assert_eq!(t.fit[1].cells, ["19.18", "10.06"]);
        assert!(t.text().contains("Estimates are log odds"));
        assert_eq!(
            sources(ModelKind::Logistic).len(),
            sources(ModelKind::Linear).len() + 2
        );
        // a mix of kinds is not compared
        let mut mixed = logit_pair();
        mixed.kind = "lm + binomial logit".into();
        let text = words(&verdict(&mixed));
        assert!(text.contains("Not the same kind of model."), "{text}");
        assert!(!text.contains("prefers"));
        assert!(table(&mixed, 2).fit.iter().all(|r| r.best.is_none()));
    }

    /// carb ~ wt against carb ~ wt + hp in mtcars, Poisson.
    fn poisson_pair() -> CompareFacts {
        let mut f = logit_pair();
        f.kind = "poisson log".into();
        for m in &mut f.models {
            m.response = "carb".into();
            m.r2 = None;
        }
        f.models[0].formula = "carb ~ wt".into();
        f.models[0].deviance = Some(40.5);
        f.models[0].dispersion = Some(1.31);
        f.models[1].formula = "carb ~ wt + hp".into();
        f.models[1].deviance = Some(30.2);
        f.models[1].dispersion = Some(0.98);
        f.steps[0].f = 10.3;
        f.steps[0].p = 0.00133;
        f
    }

    #[test]
    fn poisson_models_get_the_likelihood_ratio_test_the_deviance_and_the_dispersion() {
        let f = poisson_pair();
        let text = words(&verdict(&f));
        assert!(
            text.contains("Likelihood-ratio test. Model 2 adds drat to Model 1. χ²(1) = 10.30, p-value: 0.00133."),
            "{text}"
        );
        assert!(text.contains("The likelihood-ratio test prefers Model 2."));
        assert!(
            !text.contains("F test") && !text.contains("McFadden"),
            "{text}"
        );
        assert!(
            !text.contains("vary more than Poisson expects"),
            "no note while every Pearson χ² / df is 1.5 or less: {text}"
        );
        let t = table(&f, 2);
        let names: Vec<&str> = t.fit.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            ["Deviance", "Pearson χ² / df", "AIC", "BIC", "Rows used"]
        );
        assert_eq!(t.fit[0].cells, ["40.50", "30.20"]);
        assert_eq!(t.fit[1].cells, ["1.31", "0.98"]);
        assert!(t.fit[..2].iter().all(|r| r.best.is_none()));
        assert!(t.text().contains("Estimates are log expected counts"));
        assert_eq!(
            sources(ModelKind::Poisson).len(),
            sources(ModelKind::Linear).len() + 2
        );
        // too much spread is said, with the models it holds for
        let mut wide = poisson_pair();
        wide.models[0].dispersion = Some(2.346);
        let text = words(&verdict(&wide));
        assert!(
            text.contains("The counts vary more than Poisson expects. Pearson χ² / df is over 1.5 for Model 1 (2.35)."),
            "{text}"
        );
        // a Poisson and a linear model are not compared
        let mut mixed = poisson_pair();
        mixed.kind = "lm + poisson log".into();
        assert!(words(&verdict(&mixed)).contains("Not the same kind of model."));
    }

    #[test]
    fn the_table_puts_the_intercept_first_and_stars_after_each_estimate() {
        let t = table(&two(), 2);
        let names: Vec<&str> = t.terms.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["(Intercept)", "wt", "hp", "drat"]);
        let wt = &t.terms[1];
        assert_eq!(wt.cells, ["−3.880***", "−3.230***"]);
        assert_eq!(t.terms[3].cells, ["", "1.600"], "no drat in Model 1");
        assert_eq!(t.terms[3].ses, ["", "(0.500)"]);
        let aic = &t.fit[2];
        assert_eq!((aic.name, aic.best), ("AIC", Some(0)));
        assert_eq!(aic.cells, ["156.65", "156.90"]);
        assert_eq!(t.fit[1].best, Some(0), "adjusted R² is highest for Model 1");
        let text = t.text();
        assert!(text.starts_with("Table 1\nTerm\tModel 1\tModel 2\n(Intercept)\t"));
        assert!(text.contains("\nRows used\t32\t32\n"));
        assert!(text.ends_with("* p < .05. . p < .1.\n"));
    }

    #[test]
    fn nothing_is_called_best_when_the_rows_differ() {
        let mut f = two();
        f.rows_same = false;
        let t = table(&f, 2);
        assert!(t.fit.iter().all(|r| r.best.is_none()));
    }

    #[test]
    fn a_nested_pair_gets_the_f_test_and_the_criteria() {
        let text = words(&verdict(&two()));
        assert!(
            text.contains("Same rows. Every model used the same 32 rows"),
            "{text}"
        );
        assert!(
            text.contains("Model 2 adds drat to Model 1. F(1, 28) = 1.73, p-value: 0.19876."),
            "{text}"
        );
        assert!(text.contains("the smaller model is enough"));
        assert!(text.contains("The F test prefers Model 1."));
        assert!(text.contains("AIC is lowest for Model 1 (156.65). Model 2 is 0.25 higher (about equally well supported)."));
        assert!(text.contains("AIC and BIC agree on Model 1."));
        assert!(!text.contains("e-"), "no scientific notation: {text}");
    }

    #[test]
    fn a_significant_step_prefers_the_larger_model_and_a_tiny_p_reads_below() {
        let mut f = two();
        f.steps[0].p = 0.0000012;
        let text = words(&verdict(&f));
        assert!(text.contains("p-value: < .00001"), "{text}");
        assert!(text.contains("so the larger model fits better"));
        assert!(text.contains("The F test prefers Model 2."));
    }

    #[test]
    fn a_chain_is_read_up_and_stops_at_the_first_test_that_is_not_significant() {
        let mut f = two();
        let third = model(
            3,
            "mpg ~ wt + hp + drat + qsec",
            vec![coef("qsec", 1.0, 0.01)],
            150.0,
            160.0,
        );
        f.models.push(third);
        f.nested = vec![1, 2, 3];
        f.steps = vec![
            rcraft_rproto::compare::Step {
                from: 1,
                to: 2,
                df: 1.0,
                df_resid: 28.0,
                sum_sq: None,
                f: 1.7,
                p: 0.2,
            },
            rcraft_rproto::compare::Step {
                from: 2,
                to: 3,
                df: 1.0,
                df_resid: 27.0,
                sum_sq: None,
                f: 9.0,
                p: 0.006,
            },
        ];
        let text = words(&verdict(&f));
        assert!(text.contains("The F test prefers Model 1."), "{text}");
        assert!(text.contains("stopping at the first that is not significant"));
        assert!(text.contains("Model 3 adds qsec to Model 2."));
    }

    #[test]
    fn models_that_are_not_nested_are_judged_by_aic_and_bic() {
        let mut f = two();
        f.nested.clear();
        f.steps.clear();
        f.models[1].aic = Some(170.0);
        f.models[1].bic = Some(160.0);
        let text = words(&verdict(&f));
        assert!(text.contains("Not nested."), "{text}");
        assert!(!text.contains("F test prefers"));
        assert!(text.contains("Model 2 is 13.35 higher (essentially unsupported)"));
        assert!(text.contains("AIC and BIC disagree"));
    }

    #[test]
    fn different_rows_make_the_comparison_not_valid() {
        let mut f = two();
        f.rows_same = false;
        f.rows_common = Some(30.0);
        f.models[1].n = Some(30.0);
        f.nested.clear();
        f.steps.clear();
        let notes = verdict(&f);
        let text = words(&notes);
        assert!(text.contains("Not the same rows."), "{text}");
        assert!(text.contains("The models used 32 and 30 rows."));
        assert!(text.contains("not valid"));
        assert!(text.contains("30 rows have a value for every variable"));
        assert!(
            !text.contains("AIC is lowest"),
            "no winner on different rows"
        );
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn different_outcomes_are_not_compared_and_a_refit_says_so() {
        let mut f = two();
        f.response_same = false;
        f.models[1].response = "log(mpg)".into();
        let text = words(&verdict(&f));
        assert!(
            text.contains("Model 1 explains mpg and Model 2 explains log(mpg)"),
            "{text}"
        );
        assert!(!text.contains("AIC is lowest"));
        let mut g = two();
        g.refit = true;
        g.rows_common = Some(30.0);
        let text = words(&verdict(&g));
        assert!(
            text.starts_with(
                "Fitted again on the same rows. Each model was fitted again on the 30 rows"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_pin_needs_a_call_or_an_object() {
        assert_eq!(MAX_MODELS, rcraft_catalog::model_compare::MAX_MODELS);
        let mut f = LmFacts::default();
        assert_eq!(Pin::from_facts(&f), None);
        f.call = "lm(formula = y ~ x, data = d)".into();
        f.data = "d".into();
        let a = Pin::from_facts(&f).unwrap_or_default();
        f.call = "lm(formula = y ~ x + z, data = d)".into();
        let b = Pin::from_facts(&f).unwrap_or_default();
        assert!(code(&[a.clone(), b.clone()], false, true).is_some());
        assert!(can_refit(&[a.clone(), b]));
        assert!(
            code(&[a], false, true).is_none(),
            "one model is no comparison"
        );
    }
}
