//! What each coefficient stands for (sweep 2026-12-15, N1 and N6), so the
//! cards say "south compared with east" for a category, "female 1 compared
//! with 0" for a 0/1 variable and "z squared" for `I(z^2)`, and never "each 1
//! more gsouth". R sends the predictors that are categories (`fvar`) and the
//! numeric ones that are 0/1 or look like codes for groups (`nvar`); the
//! coefficient names are matched against them here.

use super::{number, words, LmFacts, Part, TermFacts};

/// Most levels of one category read.
const MAX_LEVELS: usize = 50;

/// How a category's levels are kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FactorKind {
    #[default]
    Factor,
    /// Ordered: R fits trends (`.L`, `.Q`), not groups.
    Ordered,
    /// `TRUE`/`FALSE`: said "yes"/"no".
    Logical,
}

/// A predictor that is a category: its name as the formula writes it
/// (`g`, `factor(cyl)`), its variable label, and its levels, the base first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactorVar {
    pub name: String,
    pub kind: FactorKind,
    pub label: String,
    pub levels: Vec<String>,
}

impl FactorVar {
    /// `fvar<TAB>name<TAB>factor|ordered|logical<TAB>label<TAB>level...`
    pub(super) fn read<'a>(next: &mut impl FnMut() -> Option<&'a str>) -> Option<Self> {
        let name = words(next());
        let kind = match next() {
            Some("factor") => FactorKind::Factor,
            Some("ordered") => FactorKind::Ordered,
            Some("logical") => FactorKind::Logical,
            _ => return None,
        };
        let label = words(next());
        let levels: Vec<String> = std::iter::from_fn(next)
            .take(MAX_LEVELS)
            .map(|l| words(Some(l)))
            .collect();
        (!name.is_empty() && levels.len() >= 2).then_some(Self {
            name,
            kind,
            label,
            levels,
        })
    }
}

/// A numeric predictor that is 0/1 (two values a step of 1 apart) or looks
/// like codes for groups.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NumberVar {
    pub name: String,
    /// Its two values, low first, when it has only two a step of 1 apart.
    pub binary: Option<(f64, f64)>,
    /// Value labels, or 3 to 5 whole numbers.
    pub codes: bool,
}

impl NumberVar {
    /// `nvar<TAB>name<TAB>binary<TAB>low<TAB>high` or
    /// `nvar<TAB>name<TAB>labelled|few<TAB>values`
    pub(super) fn read<'a>(next: &mut impl FnMut() -> Option<&'a str>) -> Option<Self> {
        let name = words(next());
        if name.is_empty() {
            return None;
        }
        match next() {
            Some("binary") => {
                let (lo, hi) = (number(next())?, number(next())?);
                ((hi - lo - 1.0).abs() < 1e-9).then_some(Self {
                    name,
                    binary: Some((lo, hi)),
                    codes: false,
                })
            }
            Some("labelled" | "few") => Some(Self {
                name,
                binary: None,
                codes: true,
            }),
            _ => None,
        }
    }
}

/// Fills each term's [`Part`], and its label in plain words where R's name
/// would show (a category's level, an interaction, a square).
impl LmFacts {
    /// A coefficient's name in plain words, as its card would say it: "region
    /// 4 vs 1" for `factor(region)4`, or the name itself when there are no
    /// better words (for a term R dropped, which has no [`TermFacts`]).
    pub fn plain_name(&self, name: &str) -> String {
        let mut t = TermFacts {
            name: name.to_string(),
            ..TermFacts::default()
        };
        name_term(&mut t, &self.factors, &self.numbers);
        if t.label.is_empty() {
            t.name
        } else {
            t.label
        }
    }
}

pub(super) fn name_terms(facts: &mut LmFacts) {
    let (factors, numbers) = (facts.factors.clone(), facts.numbers.clone());
    for t in facts.terms.iter_mut().chain(facts.zero_terms.iter_mut()) {
        if t.is_intercept() {
            continue;
        }
        name_term(t, &factors, &numbers);
    }
}

fn name_term(t: &mut TermFacts, factors: &[FactorVar], numbers: &[NumberVar]) {
    if let Some(n) = numbers.iter().find(|n| n.name == t.name) {
        t.codes = n.codes;
        if let Some((lo, hi)) = n.binary {
            let var = if t.label.is_empty() {
                t.name.clone()
            } else {
                lower_first(without_unit(&t.label))
            };
            t.part = Part::Group {
                this: format!("{var} {}", short(hi)),
                base: short(lo),
            };
        }
        return;
    }
    let pieces: Vec<Piece> = t.name.split(':').map(|p| piece(p, factors)).collect();
    match pieces.as_slice() {
        [] => {}
        [one] => match one {
            Piece::Number(_) => {}
            Piece::Group { this, base } => {
                t.label = format!("{this} vs {base}");
                t.part = Part::Group {
                    this: this.clone(),
                    base: base.clone(),
                };
            }
            Piece::Named(words) => {
                t.label = words.clone();
                t.part = Part::Other;
            }
        },
        many => {
            t.label = together(many);
            t.part = Part::Other;
        }
    }
}

/// One part of a coefficient's name (an interaction has several).
enum Piece {
    /// A plain numeric predictor, as R names it.
    Number(String),
    Group {
        this: String,
        base: String,
    },
    /// Something else, in words: "z squared", "rank, straight-line trend".
    Named(String),
}

impl Piece {
    fn words(&self) -> String {
        match self {
            Piece::Number(n) | Piece::Named(n) => n.clone(),
            Piece::Group { this, base } => format!("{this} vs {base}"),
        }
    }
}

fn piece(name: &str, factors: &[FactorVar]) -> Piece {
    // the longest category name that starts the coefficient's name
    let mut by_length: Vec<&FactorVar> = factors
        .iter()
        .filter(|f| name.starts_with(f.name.as_str()))
        .collect();
    by_length.sort_by_key(|f| std::cmp::Reverse(f.name.len()));
    for f in by_length {
        let rest = name.get(f.name.len()..).unwrap_or_default();
        let var = var_words(f);
        if f.kind == FactorKind::Ordered {
            let trend = match rest {
                ".L" => Some("straight-line trend"),
                ".Q" => Some("curve"),
                r if r == ".C" || r.starts_with('^') => Some("higher curve"),
                _ => None,
            };
            if let Some(trend) = trend {
                return Piece::Named(format!("{var}, {trend}"));
            }
            continue;
        }
        let Some((base, others)) = f.levels.split_first() else {
            continue;
        };
        if others.iter().any(|l| l == rest) {
            let (this, base) = if f.kind == FactorKind::Logical {
                (format!("{var} {}", yes_no(rest)), yes_no(base).to_string())
            } else {
                level_words(&var, rest, base)
            };
            return Piece::Group { this, base };
        }
    }
    if let Some(inner) = name.strip_prefix("I(").and_then(|r| r.strip_suffix(')')) {
        let inner = inner.trim();
        let said = match inner.rsplit_once('^') {
            Some((v, "2")) => format!("{} squared", v.trim()),
            Some((v, "3")) => format!("{} cubed", v.trim()),
            _ => inner.to_string(),
        };
        return Piece::Named(said);
    }
    Piece::Number(name.to_string())
}

/// An interaction in words: "how x differs for north vs east" when it is
/// numbers by one category, else the parts joined by "with".
fn together(pieces: &[Piece]) -> String {
    let groups: Vec<&Piece> = pieces
        .iter()
        .filter(|p| matches!(p, Piece::Group { .. }))
        .collect();
    let rest: Vec<String> = pieces
        .iter()
        .filter(|p| !matches!(p, Piece::Group { .. }))
        .map(Piece::words)
        .collect();
    match (groups.as_slice(), rest.is_empty()) {
        ([g], false) => format!("how {} differs for {}", rest.join(" with "), g.words()),
        _ => pieces
            .iter()
            .map(Piece::words)
            .collect::<Vec<_>>()
            .join(" with "),
    }
}

/// A category's level and its base in words: the level alone when it is a
/// word ("south", "east"), else after the variable ("cyl 6", "4").
fn level_words(var: &str, this: &str, base: &str) -> (String, String) {
    let this_said = if wordlike(this) {
        one_word_lower(this)
    } else {
        format!("{var} {this}")
    };
    let base_said = if wordlike(base) {
        one_word_lower(base)
    } else if wordlike(this) {
        format!("{var} {base}")
    } else {
        base.to_string()
    };
    (this_said, base_said)
}

/// Whether a level says what it is on its own: three letters or more, and
/// not yes, no, true or false.
fn wordlike(level: &str) -> bool {
    let letters = level.chars().filter(|c| c.is_alphabetic()).count();
    let plain = level.to_lowercase();
    letters >= 3 && !matches!(plain.as_str(), "yes" | "no" | "true" | "false")
}

/// A one-word level in a sentence: "Women" is "women"; several words, or a
/// name in capitals, stay as they are.
fn one_word_lower(level: &str) -> String {
    if level.contains(' ') {
        level.to_string()
    } else {
        lower_first(level)
    }
}

fn yes_no(level: &str) -> &'static str {
    if level == "TRUE" {
        "yes"
    } else {
        "no"
    }
}

/// A category's name in words: its variable label without the unit, or the
/// formula's name without `factor()`.
fn var_words(f: &FactorVar) -> String {
    if !f.label.is_empty() {
        return lower_first(without_unit(&f.label));
    }
    for wrap in ["factor(", "as.factor(", "ordered(", "as.ordered("] {
        if let Some(inner) = f.name.strip_prefix(wrap).and_then(|r| r.strip_suffix(')')) {
            return inner.trim().to_string();
        }
    }
    f.name.clone()
}

/// "Weight (1,000 lb)" is "Weight".
fn without_unit(label: &str) -> &str {
    match label.rfind(" (") {
        Some(open) if label.ends_with(')') && open > 0 => label.get(..open).unwrap_or(label),
        _ => label,
    }
}

/// The first letter made small, unless the second is a capital too (an
/// abbreviation such as "BMI").
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_uppercase() && !b.is_uppercase() => a
            .to_lowercase()
            .chain(std::iter::once(b))
            .chain(chars)
            .collect(),
        (Some(a), None) => a.to_lowercase().collect(),
        _ => text.to_string(),
    }
}

/// A 0/1 variable's value: "1", "0", "2.5".
fn short(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse_lm;
    use super::*;

    fn facts(extra: &str, terms: &[&str]) -> LmFacts {
        let mut text =
            String::from("kind\tlm\nterm\t(Intercept)\t1\t1\t1\t0.5\t-1\t3\tNA\tNA\tNA\t\n");
        for t in terms {
            text.push_str(&format!("term\t{t}\t1\t1\t1\t0.5\t-1\t3\tNA\tNA\tNA\t\n"));
        }
        text.push_str(extra);
        parse_lm(&text).unwrap_or_default()
    }

    fn label_part(f: &LmFacts, name: &str) -> (String, Part) {
        let t = f.term(name).cloned().unwrap_or_default();
        (t.label, t.part)
    }

    fn group(this: &str, base: &str) -> Part {
        Part::Group {
            this: this.into(),
            base: base.into(),
        }
    }

    #[test]
    fn a_category_level_reads_against_the_base_level() {
        let f = facts(
            "fvar\tg\tfactor\t\teast\tnorth\tsouth\nfvar\tfactor(cyl)\tfactor\t\t4\t6\t8\n",
            &["x", "gsouth", "factor(cyl)6", "x:gnorth", "I(z^2)"],
        );
        assert_eq!(label_part(&f, "x"), (String::new(), Part::Number));
        assert_eq!(
            label_part(&f, "gsouth"),
            ("south vs east".into(), group("south", "east"))
        );
        assert_eq!(
            label_part(&f, "factor(cyl)6"),
            ("cyl 6 vs 4".into(), group("cyl 6", "4"))
        );
        assert_eq!(
            label_part(&f, "x:gnorth"),
            ("how x differs for north vs east".into(), Part::Other)
        );
        assert_eq!(label_part(&f, "I(z^2)"), ("z squared".into(), Part::Other));
    }

    #[test]
    fn a_label_a_logical_and_capitals_read_in_words() {
        let f = facts(
            "fvar\tfem\tfactor\t\tMen\tWomen\nfvar\tam\tlogical\tManual gears\tFALSE\tTRUE\n\
             fvar\ttension\tordered\t\tL\tM\tH\n",
            &["femWomen", "amTRUE", "tension.L", "tension.Q"],
        );
        assert_eq!(label_part(&f, "femWomen").1, group("women", "men"));
        assert_eq!(label_part(&f, "amTRUE").1, group("manual gears yes", "no"));
        assert_eq!(
            label_part(&f, "tension.L"),
            ("tension, straight-line trend".into(), Part::Other)
        );
        assert_eq!(label_part(&f, "tension.Q").0, "tension, curve");
    }

    #[test]
    fn a_zero_one_number_is_a_group_and_codes_are_flagged() {
        let f = facts(
            "nvar\tfemale\tbinary\t0\t1\nnvar\tregion\tlabelled\t4\nnvar\tscore\tbinary\t0\t10\n",
            &["female", "region", "score"],
        );
        assert_eq!(label_part(&f, "female").1, group("female 1", "0"));
        let region = f.term("region").cloned().unwrap_or_default();
        assert!(region.codes && region.part == Part::Number);
        // two values 10 apart are not read as 0/1
        assert_eq!(label_part(&f, "score").1, Part::Number);
    }

    #[test]
    fn nothing_sent_leaves_r_names_alone() {
        let f = facts("", &["gsouth", "x"]);
        assert_eq!(label_part(&f, "gsouth"), (String::new(), Part::Number));
    }
}
