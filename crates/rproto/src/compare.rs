//! P8.7.4: what R says when linear models are put side by side. A hidden
//! query (the R is `rcraft_catalog::model_compare`) prints lines of
//! tab-separated fields, numbers to 15 significant digits, `NA` when R had
//! none:
//!
//! ```text
//! compare   <models> <1 when refit on the rows every model can use>
//! rows      same|differ <rows every model used>
//! response  same|differ
//! kind      <each kind once, joined by " + ": "lm", "binomial logit" for a
//!           logistic model, "poisson log" for a Poisson model>
//! model     <i> <label> <formula> <outcome> <n> <rank> <df resid> <deviance>
//!           <R²> <adjusted R²> <sigma> <logLik> <AIC> <BIC> <Pearson χ² over df>
//!           (a zero-inflated model: kind "zeroinfl poisson" or "zeroinfl negbin",
//!           rank = its parameters, both parts' terms in `coef` as "count: x" and
//!           "zero: x", its test the likelihood-ratio test of both parts together)
//! coef      <i> <term> <estimate> <se> <p>
//! nested    none | <model numbers, smallest model first>
//! step      <from> <to> <df> <res df> <sum of squares> <F> <p>
//!           (for logistic and Poisson models: the drop in deviance, the likelihood-ratio
//!           chi-square, in the F place, and NA for the sum of squares)
//! ```
//!
//! Nothing here trusts the text: counts and lengths are capped, and anything
//! that does not read gives no facts at all.

/// Most models compared.
pub const MAX_MODELS: usize = 5;
/// Most coefficients read for one model.
const MAX_COEFS: usize = 100;
/// Longest name or formula kept, in characters.
const MAX_WORDS: usize = 200;

/// One model's numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelRow {
    /// "Model 1": its place among the pinned models.
    pub label: String,
    pub formula: String,
    /// The outcome as the formula writes it.
    pub response: String,
    pub n: Option<f64>,
    /// Columns in its design (the intercept counts).
    pub rank: Option<f64>,
    pub df_resid: Option<f64>,
    pub deviance: Option<f64>,
    pub r2: Option<f64>,
    pub adj_r2: Option<f64>,
    pub sigma: Option<f64>,
    pub log_lik: Option<f64>,
    pub aic: Option<f64>,
    pub bic: Option<f64>,
    /// Pearson's chi-square over the residual degrees of freedom (Poisson
    /// models; `NA` for the others).
    pub dispersion: Option<f64>,
    pub coefs: Vec<Coef>,
}

/// One coefficient: R's estimate, standard error and p.
#[derive(Clone, Debug, PartialEq)]
pub struct Coef {
    pub name: String,
    pub estimate: f64,
    pub se: f64,
    pub p: f64,
}

/// R's F test of a larger model against the next smaller one; for logistic
/// models the likelihood-ratio test, with its chi-square in `f`.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The smaller and the larger model, by number from 1.
    pub from: usize,
    pub to: usize,
    pub df: f64,
    pub df_resid: f64,
    pub sum_sq: Option<f64>,
    pub f: f64,
    pub p: f64,
}

/// The comparison as R worked it out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompareFacts {
    pub models: Vec<ModelRow>,
    /// Whether every model used the same rows.
    pub rows_same: bool,
    /// How many rows every model used.
    pub rows_common: Option<f64>,
    /// Whether every model has the same outcome.
    pub response_same: bool,
    /// The kinds of model, each once, as R names them: "lm", "binomial logit",
    /// "poisson log" (empty when R did not say, which reads as linear).
    pub kind: String,
    /// Whether the numbers are from models refit on the rows they share.
    pub refit: bool,
    /// The models by number, smallest first, when each is nested in the next
    /// (empty when they are not a chain, or the rows or outcomes differ).
    pub nested: Vec<usize>,
    pub steps: Vec<Step>,
}

impl Eq for CompareFacts {}

fn number(field: Option<&str>) -> Option<f64> {
    field?.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn words(field: Option<&str>) -> String {
    field
        .unwrap_or_default()
        .trim()
        .chars()
        .take(MAX_WORDS)
        .collect()
}

/// A model number from 1 to [`MAX_MODELS`].
fn index(field: Option<&str>) -> Option<usize> {
    number(field)
        .filter(|i| *i >= 1.0 && *i <= MAX_MODELS as f64 && i.fract() == 0.0)
        .map(|i| i as usize)
}

impl CompareFacts {
    /// The model numbered `i` from 1.
    pub fn model(&self, i: usize) -> Option<&ModelRow> {
        self.models.get(i.checked_sub(1)?)
    }

    /// Whether every model is a logistic regression: `glm(..., family =
    /// binomial)` with the logit link.
    pub fn is_logistic(&self) -> bool {
        self.kind == "binomial logit"
    }

    /// Whether every model is a Poisson regression: `glm(..., family =
    /// poisson)` with the log link.
    pub fn is_poisson(&self) -> bool {
        self.kind == "poisson log"
    }

    /// Whether the models are of one kind (all linear, all logistic or all
    /// Poisson).
    pub fn kind_same(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "" | "lm"
                | "binomial logit"
                | "poisson log"
                | "negbin log"
                | "zeroinfl poisson"
                | "zeroinfl negbin"
        )
    }

    /// Whether every model is a negative binomial regression (`MASS::glm.nb`,
    /// log link).
    pub fn is_negbin(&self) -> bool {
        self.kind == "negbin log"
    }

    /// Whether every model is a zero-inflated regression (`pscl::zeroinfl`),
    /// all Poisson or all negative binomial.
    pub fn is_zeroinfl(&self) -> bool {
        self.kind == "zeroinfl poisson" || self.kind == "zeroinfl negbin"
    }
}

/// Reads the text R printed. `None` when it is not a comparison of at least
/// two models.
pub fn parse_compare(text: &str) -> Option<CompareFacts> {
    let mut facts = CompareFacts::default();
    let mut expected = 0usize;
    let mut named = false;
    for line in text.lines() {
        let mut fields = line.split('\t');
        let key = fields.next().unwrap_or_default();
        let mut next = || fields.next();
        match key {
            "compare" => {
                expected = index(next()).unwrap_or(0);
                facts.refit = next().map(str::trim) == Some("1");
                named = true;
            }
            "rows" => {
                facts.rows_same = next() == Some("same");
                facts.rows_common = number(next()).filter(|n| *n >= 0.0);
            }
            "response" => facts.response_same = next() == Some("same"),
            "kind" => facts.kind = words(next()),
            "model" if facts.models.len() < MAX_MODELS => {
                // the models come in order, 1, 2, 3, ...
                if index(next()) != Some(facts.models.len() + 1) {
                    return None;
                }
                let label = words(next());
                let formula = words(next());
                let response = words(next());
                let mut n = || number(next());
                let (nobs, rank, df_resid, deviance) = (n(), n(), n(), n());
                let (r2, adj_r2, sigma, log_lik, aic, bic, dispersion) =
                    (n(), n(), n(), n(), n(), n(), n());
                facts.models.push(ModelRow {
                    label,
                    formula,
                    response,
                    n: nobs,
                    rank,
                    df_resid,
                    deviance,
                    r2,
                    adj_r2,
                    sigma,
                    log_lik,
                    aic,
                    bic,
                    dispersion,
                    coefs: Vec::new(),
                });
            }
            "coef" => {
                let Some(i) = index(next()) else { continue };
                let name = words(next());
                let mut n = || number(next());
                let (estimate, se, p) = (n(), n(), n());
                if let (Some(model), false, Some(estimate), Some(se), Some(p)) = (
                    facts.models.get_mut(i - 1),
                    name.is_empty(),
                    estimate,
                    se,
                    p,
                ) {
                    if model.coefs.len() < MAX_COEFS && (0.0..=1.0).contains(&p) {
                        model.coefs.push(Coef {
                            name,
                            estimate,
                            se,
                            p,
                        });
                    }
                }
            }
            "nested" => {
                let order: Vec<usize> = next()
                    .unwrap_or_default()
                    .split_whitespace()
                    .map_while(|w| index(Some(w)))
                    .collect();
                facts.nested = order;
            }
            "step" if facts.steps.len() < MAX_MODELS => {
                let (from, to) = (index(next()), index(next()));
                let mut n = || number(next());
                let (df, df_resid, sum_sq, f, p) = (n(), n(), n(), n(), n());
                if let (Some(from), Some(to), Some(df), Some(df_resid), Some(f), Some(p)) =
                    (from, to, df, df_resid, f, p)
                {
                    if (0.0..=1.0).contains(&p) {
                        facts.steps.push(Step {
                            from,
                            to,
                            df,
                            df_resid,
                            sum_sq,
                            f,
                            p,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    // a chain names every model once, and has a step between neighbors
    let k = facts.models.len();
    let chain_ok = facts.nested.is_empty()
        || (facts.nested.len() == k
            && (1..=k).all(|i| facts.nested.contains(&i))
            && facts.steps.len() + 1 == k
            && facts
                .steps
                .iter()
                .zip(facts.nested.windows(2))
                .all(|(s, w)| matches!(w, [a, b] if (s.from, s.to) == (*a, *b))));
    if !chain_ok {
        facts.nested.clear();
        facts.steps.clear();
    }
    (named && k >= 2 && k == expected).then_some(facts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = "compare\t2\t0\n\
        rows\tsame\t32\n\
        response\tsame\n\
        model\t1\tModel 1\tmpg ~ wt + hp\tmpg\t32\t3\t29\t195.047747810396\t0.826842\t0.8148\t2.593412\t-74.32617\t156.6523\t162.5153\n\
        coef\t1\t(Intercept)\t37.2272\t1.5988\t2.5651e-20\n\
        coef\t1\twt\t-3.87783\t0.63273\t1.1196e-06\n\
        model\t2\tModel 2\tmpg ~ wt + hp + drat\tmpg\t32\t4\t28\t183.7\t0.836879\t0.8194\t2.5613\t-73.3\t156.9\t164.2\n\
        coef\t2\twt\t-3.22795\t0.7964\t0.000364\n\
        nested\t1 2\n\
        step\t1\t2\t1\t28\t11.3\t1.7324\t0.1988\n";

    #[test]
    fn two_models_read_back() {
        let f = parse_compare(TWO).unwrap_or_default();
        assert_eq!(f.models.len(), 2);
        assert!(f.rows_same && f.response_same && !f.refit);
        assert_eq!(f.rows_common, Some(32.0));
        assert_eq!(f.nested, [1, 2]);
        let s = f
            .steps
            .first()
            .cloned()
            .unwrap_or_else(|| panic!("no step"));
        assert_eq!((s.from, s.to, s.df, s.df_resid), (1, 2, 1.0, 28.0));
        assert_eq!(f.model(1).map(|m| m.coefs.len()), Some(2));
        assert_eq!(f.model(2).and_then(|m| m.aic), Some(156.9));
        assert!(f.model(0).is_none() && f.model(3).is_none());
    }

    #[test]
    fn odd_text_gives_no_facts_and_no_panic() {
        assert!(parse_compare("").is_none());
        // one model, or a count that does not match the models read
        assert!(
            parse_compare("compare\t1\t0\nmodel\t1\tM\tf\ty\t3\t2\t1\t1\t1\t1\t1\t1\t1\t1\n")
                .is_none()
        );
        assert!(parse_compare(&TWO.replace("compare\t2", "compare\t3")).is_none());
        // models out of order
        assert!(parse_compare(&TWO.replace("model\t2", "model\t3")).is_none());
        // a chain that does not name every model, or skips a step
        let f = parse_compare(&TWO.replace("nested\t1 2", "nested\t1")).unwrap_or_default();
        assert!(f.nested.is_empty() && f.steps.is_empty());
        let f = parse_compare(&TWO.replace("step\t1\t2", "step\t2\t1")).unwrap_or_default();
        assert!(f.nested.is_empty() && f.steps.is_empty());
        // a p above 1 and a coefficient of no model are left out
        let f = parse_compare(&format!(
            "{TWO}coef\t2\tx\t1\t1\t2\ncoef\t9\ty\t1\t1\t0.5\n"
        ))
        .unwrap_or_default();
        assert_eq!(f.model(2).map(|m| m.coefs.len()), Some(1));
        // no more than MAX_MODELS models, and long words are cut
        let long = TWO.replace("mpg ~ wt + hp\t", &format!("{}\t", "a".repeat(500)));
        let f = parse_compare(&long).unwrap_or_default();
        assert_eq!(f.model(1).map(|m| m.formula.len()), Some(MAX_WORDS));
        let many: String = std::iter::once("compare\t5\t0\n".to_string())
            .chain((1..=9).map(|i| format!("model\t{i}\tM\tf\ty\t3\t2\t1\t1\t1\t1\t1\t1\t1\t1\n")))
            .collect();
        assert!(parse_compare(&many).is_some_and(|f| f.models.len() == MAX_MODELS));
    }

    const LOGIT: &str = "compare\t2\t0\n\
        rows\tsame\t32\n\
        response\tsame\n\
        kind\tbinomial logit\n\
        model\t1\tModel 1\tam ~ wt\tam\t32\t2\t30\t19.1760848074451\t0.556414454731077\tNA\tNA\t-9.58804240372254\t23.1760848074451\t26.1075566130445\n\
        coef\t1\t(Intercept)\t12.0403696589627\t4.50970610474971\t0.00758785837601803\n\
        coef\t1\twt\t-4.02396994032789\t1.43641578432092\t0.00508819828847659\n\
        model\t2\tModel 2\tam ~ wt + hp\tam\t32\t3\t29\t10.059110472267\t0.767310373907582\tNA\tNA\t-5.02955523613349\t16.059110472267\t20.4563181806662\n\
        coef\t2\thp\t0.0362555960822165\t0.0177341536507693\t0.0409146464590299\n\
        nested\t1 2\n\
        step\t1\t2\t1\t29\tNA\t9.11697433517809\t0.00253248481199101\n";

    #[test]
    fn logistic_models_read_back_with_the_likelihood_ratio_test() {
        let f = parse_compare(LOGIT).unwrap_or_default();
        assert!(f.is_logistic() && f.kind_same());
        assert_eq!(f.models.len(), 2);
        assert_eq!(f.models[1].adj_r2, None);
        assert_eq!(f.models[1].r2, Some(0.767310373907582));
        let s = &f.steps[0];
        assert_eq!((s.from, s.to, s.df, s.sum_sq), (1, 2, 1.0, None));
        assert!((s.f - 9.11697433517809).abs() < 1e-12 && s.p < 0.003);
        // no kind line reads as linear; a mix is not one kind
        let old = parse_compare(TWO).unwrap_or_default();
        assert!(!old.is_logistic() && old.kind_same());
        let mixed = parse_compare(&LOGIT.replace("binomial logit\n", "lm + binomial logit\n"))
            .unwrap_or_default();
        assert!(!mixed.is_logistic() && !mixed.kind_same());
    }
    #[test]
    fn poisson_models_read_back_with_their_dispersion() {
        let text = LOGIT
            .replace("binomial logit\n", "poisson log\n")
            .replace("20.4563181806662\n", "20.4563181806662\t1.2345\n");
        let f = parse_compare(&text).unwrap_or_default();
        assert!(f.is_poisson() && !f.is_logistic() && f.kind_same());
        assert_eq!(f.models[1].dispersion, Some(1.2345));
        assert_eq!(f.models[0].dispersion, None);
    }

    #[test]
    fn zero_inflated_models_are_one_kind_only_when_their_counts_are_too() {
        let zi = LOGIT.replace("binomial logit\n", "zeroinfl negbin\n");
        let f = parse_compare(&zi).unwrap_or_default();
        assert!(f.is_zeroinfl() && f.kind_same() && !f.is_poisson() && !f.is_logistic());
        let zp = LOGIT.replace("binomial logit\n", "zeroinfl poisson\n");
        assert!(parse_compare(&zp).is_some_and(|f| f.is_zeroinfl() && f.kind_same()));
        let mixed = LOGIT.replace("binomial logit\n", "zeroinfl poisson + zeroinfl negbin\n");
        let f = parse_compare(&mixed).unwrap_or_default();
        assert!(!f.is_zeroinfl() && !f.kind_same());
    }

    #[test]
    fn negative_binomial_models_read_back_as_their_own_kind() {
        let nb = LOGIT.replace("binomial logit\n", "negbin log\n");
        let f = parse_compare(&nb).unwrap_or_default();
        assert!(f.is_negbin() && f.kind_same() && !f.is_poisson() && !f.is_zeroinfl());
        let mixed = LOGIT.replace("binomial logit\n", "negbin log + poisson log\n");
        let f = parse_compare(&mixed).unwrap_or_default();
        assert!(!f.is_negbin() && !f.kind_same());
    }
}
