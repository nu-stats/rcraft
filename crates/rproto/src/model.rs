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
//! ```
//!
//! Numbers are R's to 15 significant digits, `NA` when R had none. A term
//! whose own numbers are missing is left out (it gets no card), and anything
//! that does not read gives no facts at all: the table is then shown as
//! before. Nothing here trusts the text: lengths and counts are capped.

/// Most terms read.
pub const MAX_TERMS: usize = 500;
/// Longest name or label kept, in characters.
const MAX_WORDS: usize = 200;

/// What a linear model's summary says, as numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LmFacts {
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
}

impl LmFacts {
    /// The term R names `name`.
    pub fn term(&self, name: &str) -> Option<&TermFacts> {
        self.terms.iter().find(|t| t.name == name)
    }

    /// The terms other than the intercept.
    pub fn slopes(&self) -> impl Iterator<Item = &TermFacts> {
        self.terms.iter().filter(|t| !t.is_intercept())
    }
}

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

/// Reads the `MODEL` text R wrote. `None` when it is not a linear model's.
pub fn parse_lm(text: &str) -> Option<LmFacts> {
    let mut facts = LmFacts::default();
    let mut kind = false;
    for line in text.lines() {
        let mut fields = line.split('\t');
        let key = fields.next().unwrap_or_default();
        let mut next = || fields.next();
        match key {
            "kind" => kind = next() == Some("lm"),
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
            "term" if facts.terms.len() < MAX_TERMS => {
                let name = words(next());
                let mut n = || number(next());
                let (estimate, se, t, p, low, high) = (n(), n(), n(), n(), n(), n());
                let (beta, sd, mean) = (n(), n(), n());
                let label = words(next());
                if let (Some(estimate), Some(se), Some(t), Some(p), Some(low), Some(high)) =
                    (estimate, se, t, p, low, high)
                {
                    if !name.is_empty() && (0.0..=1.0).contains(&p) && low <= high {
                        facts.terms.push(TermFacts {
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
                        });
                    }
                }
            }
            _ => {}
        }
    }
    (kind && !facts.terms.is_empty()).then_some(facts)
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
        term\tdrat\t1.61504853615887\t1.22698265641299\t1.31627658118686\t0.198755387404911\t-0.898311500096409\t4.12840857241414\t0.143278505562619\t0.534678736071075\t3.5965625\t\n";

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
}
