//! Statistics > Plan my analysis (P8.6a): a few questions about what the
//! user wants to find out and the data they have, then a written plan made
//! of the catalog's own dialogs: the model to fit, a simpler one, what to
//! check first, and cautions. It all runs on this computer from the rules
//! below; nothing is sent anywhere and no AI is involved.
//!
//! The plan's R is the dialogs' own code ([`Step::code`]), so the plan shows
//! exactly what Run will do, and "Open dialog" hands the same values to the
//! dialog. The Stata line (for Stata mode) is written here and checked
//! against the translator by `crates/engine/tests/plan.rs`.

use rcraft_rcodegen::dialog::{Context, Problem, Spec, Style, VarKind};

use crate::{
    generalised, graphs, inference, iv, models, multilevel, panel, stats, survey, survival,
    timeseries,
};

/// What the user wants to find out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aim {
    #[default]
    Describe,
    Compare,
    Relate,
    Cause,
    Time,
}

impl Aim {
    pub const ALL: [Aim; 5] = [
        Aim::Describe,
        Aim::Compare,
        Aim::Relate,
        Aim::Cause,
        Aim::Time,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Aim::Describe => "Describe what is there",
            Aim::Compare => "Compare groups",
            Aim::Relate => "Relate or predict an outcome",
            Aim::Cause => "Explain a cause (a treatment, a policy)",
            Aim::Time => "See change over time",
        }
    }
}

/// What kind of thing the outcome is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Number,
    YesNo,
    Categories,
    Ordered,
    Count,
    Event,
}

impl Outcome {
    pub const ALL: [Outcome; 6] = [
        Outcome::Number,
        Outcome::YesNo,
        Outcome::Categories,
        Outcome::Ordered,
        Outcome::Count,
        Outcome::Event,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Outcome::Number => "A number",
            Outcome::YesNo => "Yes or no",
            Outcome::Categories => "Categories",
            Outcome::Ordered => "Ordered categories",
            Outcome::Count => "A count",
            Outcome::Event => "Time until an event",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Outcome::Number => "a score, an income, a weight",
            Outcome::YesNo => "passed or not, voted or not",
            Outcome::Categories => "a party, a type of job; no order",
            Outcome::Ordered => "a rating from poor to excellent",
            Outcome::Count => "visits, arrests, children: 0, 1, 2, ...",
            Outcome::Event => "how long until a relapse, a job, a death",
        }
    }

    /// A guess from the column's type, for when the user picks the outcome.
    pub fn guess(kind: VarKind) -> Option<Outcome> {
        match kind {
            VarKind::Number => Some(Outcome::Number),
            VarKind::Logical => Some(Outcome::YesNo),
            VarKind::Factor | VarKind::Text => Some(Outcome::Categories),
            VarKind::Date | VarKind::Other => None,
        }
    }
}

/// How the data was collected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Design {
    #[default]
    Once,
    Repeated,
    Grouped,
    Survey,
    Series,
}

impl Design {
    pub const ALL: [Design; 5] = [
        Design::Once,
        Design::Repeated,
        Design::Grouped,
        Design::Survey,
        Design::Series,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Design::Once => "Once per person or case",
            Design::Repeated => "Repeated on the same people",
            Design::Grouped => "Grouped (pupils in schools)",
            Design::Survey => "A survey with weights",
            Design::Series => "One series over time",
        }
    }
}

/// How many groups are compared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Groups {
    #[default]
    Two,
    More,
}

/// The user's answers. Column names may be empty (no data yet).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answers {
    pub aim: Aim,
    pub outcome: Outcome,
    pub design: Design,
    pub groups: Groups,
    /// The outcome; for a time until an event, the follow-up time.
    pub y: String,
    /// Time until an event: the column that says whether it happened (1 or TRUE).
    pub event: String,
    /// Two measures on the same people, side by side: the second.
    pub second: String,
    /// The groups compared, the treatment, or the main predictor.
    pub group: String,
    /// Other columns to take into account.
    pub others: Vec<String>,
    /// The person (repeated) or the group (grouped) each row belongs to.
    pub cluster: String,
    /// The time column (a series, or change over time).
    pub time: String,
    /// The sampling weights (a survey).
    pub weights: String,
    /// About how many rows.
    pub size: Option<u64>,
    /// About how many groups or people (repeated or grouped).
    pub clusters: Option<u64>,
    /// Plain words for columns, for the question and the report: ("len",
    /// "tooth length"). A column without words is said by its name.
    pub words: Vec<(String, String)>,
}

/// A column the questions ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Y,
    Event,
    Second,
    Group,
    Others,
    Cluster,
    Time,
    Weights,
}

impl Answers {
    /// The columns to ask for, in order, given the answers so far.
    pub fn fields(&self) -> Vec<Field> {
        let mut out = vec![Field::Y];
        if self.outcome == Outcome::Event {
            out.push(Field::Event);
        }
        if self.paired() {
            out.push(Field::Second);
        } else if self.aim != Aim::Time {
            out.push(Field::Group);
        }
        if matches!(self.aim, Aim::Relate | Aim::Cause | Aim::Time) {
            out.push(Field::Others);
        }
        if matches!(self.design, Design::Repeated | Design::Grouped) && !self.paired() {
            out.push(Field::Cluster);
        }
        if self.design == Design::Series || self.aim == Aim::Time {
            out.push(Field::Time);
        }
        if self.design == Design::Survey {
            out.push(Field::Weights);
        }
        out
    }

    /// The words for a field, given the answers.
    pub fn field_label(&self, f: Field) -> &'static str {
        match f {
            Field::Y if self.outcome == Outcome::Event => "Follow-up time",
            Field::Y if self.paired() => "First measure",
            Field::Y => "Outcome",
            Field::Event => "Did the event happen (1 or yes)",
            Field::Second => "Second measure",
            Field::Group => match self.aim {
                Aim::Describe => "Split by (optional)",
                Aim::Compare => "Groups to compare",
                Aim::Relate => "Main predictor",
                Aim::Cause => "Treatment or exposure (0 or 1)",
                Aim::Time => "Groups (optional)",
            },
            Field::Others => "Also take into account",
            Field::Cluster if self.design == Design::Repeated => "Person or unit",
            Field::Cluster => "Group (school, clinic, ...)",
            Field::Time => "Time",
            Field::Weights => "Sampling weights",
        }
    }

    /// Two measures of one number on the same people, two of them: the
    /// paired test, the measures side by side.
    fn paired(&self) -> bool {
        self.aim == Aim::Compare
            && self.design == Design::Repeated
            && self.groups == Groups::Two
            && self.outcome == Outcome::Number
    }

    /// The group, then the others, each once, empty names left out.
    fn predictors(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for n in std::iter::once(&self.group).chain(self.others.iter()) {
            if !n.is_empty() && !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }

    /// Every column the plan uses, each once.
    /// A column in plain words: its words when it has them, else its name.
    pub fn say<'a>(&'a self, name: &'a str) -> &'a str {
        self.words
            .iter()
            .find(|(n, w)| n == name && !w.trim().is_empty())
            .map_or(name, |(_, w)| w.trim())
    }

    /// Gives each chosen column that has no words yet the words in
    /// `labels` (a column's label in the data), and drops words for columns
    /// no longer chosen.
    pub fn words_from(&mut self, labels: &[(String, String)]) {
        let used = self.used();
        self.words.retain(|(n, _)| used.contains(n));
        for n in &used {
            if self.words.iter().any(|(c, _)| c == n) {
                continue;
            }
            if let Some((_, l)) = labels.iter().find(|(c, l)| c == n && !l.trim().is_empty()) {
                self.words.push((n.clone(), l.trim().to_string()));
            }
        }
    }

    /// The columns chosen, each once, in the order the questions ask them.
    pub fn used(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let named = [
            &self.y,
            &self.event,
            &self.second,
            &self.group,
            &self.cluster,
            &self.time,
            &self.weights,
        ];
        for n in named.into_iter().chain(self.others.iter()) {
            if !n.is_empty() && !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }
}

/// A value handed to a dialog's widget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Val {
    Text(String),
    List(Vec<String>),
    Flag(bool),
}

/// One dialog in the plan, with the values it opens with.
#[derive(Clone, Debug)]
pub struct Step {
    pub spec: &'static Spec,
    /// Why this one, in a line.
    pub why: String,
    pub set: Vec<(&'static str, Val)>,
    /// The same in Stata mode, when every name is a Stata name.
    pub stata: Option<String>,
}

impl Step {
    fn new(spec: &'static Spec, why: impl Into<String>) -> Step {
        Step {
            spec,
            why: why.into(),
            set: Vec::new(),
            stata: None,
        }
    }

    /// Sets a widget to a column name; an empty name is left unset.
    fn text(mut self, id: &'static str, value: &str) -> Step {
        if !value.is_empty() {
            self.set.push((id, Val::Text(value.to_string())));
        }
        self
    }

    fn list(mut self, id: &'static str, names: Vec<String>) -> Step {
        if !names.is_empty() {
            self.set.push((id, Val::List(names)));
        }
        self
    }

    fn flag(mut self, id: &'static str, on: bool) -> Step {
        self.set.push((id, Val::Flag(on)));
        self
    }

    fn stata(mut self, line: Option<String>) -> Step {
        self.stata = line;
        self
    }

    /// The dialog's values: its defaults, then the plan's.
    pub fn values(&self, ctx: &Context) -> rcraft_rcodegen::dialog::Values {
        let mut v = self.spec.defaults(ctx);
        for (id, val) in &self.set {
            match val {
                Val::Text(t) => v.set_text(id, t.clone()),
                Val::List(l) => v.set_list(id, l.clone()),
                Val::Flag(f) => v.set_flag(id, *f),
            }
        }
        v
    }

    /// The R the dialog would run with the plan's values, or what is missing.
    pub fn code(&self, ctx: &Context, style: Style) -> Result<String, Vec<Problem>> {
        let style = if self.spec.styles.contains(&style) {
            style
        } else {
            self.spec.styles.first().copied().unwrap_or_default()
        };
        self.spec.generate(ctx, &self.values(ctx), style)
    }
}

/// Something to look at before or after the model.
#[derive(Clone, Debug)]
pub struct Check {
    pub text: String,
    /// A dialog on the data that does it, if there is one.
    pub step: Option<Step>,
}

impl Check {
    fn open(text: impl Into<String>, step: Step) -> Check {
        Check {
            text: text.into(),
            step: Some(step),
        }
    }

    fn note(text: impl Into<String>) -> Check {
        Check {
            text: text.into(),
            step: None,
        }
    }
}

/// The written plan.
#[derive(Clone, Debug)]
pub struct Plan {
    pub question: String,
    pub main: Step,
    pub simpler: Option<Step>,
    pub checks: Vec<Check>,
    pub cautions: Vec<String>,
}

/// About this many rows per predictor before a model is stretched (a common
/// rule of thumb, not a law).
const PER_PREDICTOR: u64 = 10;
/// Fewer groups than this and random effects or clustered errors get shaky.
const FEW_GROUPS: u64 = 20;
/// Below this many rows, two-group tests lean on the shape of the data.
const SMALL: u64 = 30;

/// More different values than this and a number is not split into groups
/// for a table of shares or means (a row per value).
const MANY_VALUES: usize = 10;

/// What the data holds in one column: how many different values (counted up
/// to a cap), and whether they are only 0 and 1. The window fills it from the
/// data shown; it is never saved with a plan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub name: String,
    pub distinct: usize,
    pub zero_one: bool,
}

/// The plan for these answers. `ctx` (the current data frame, if any) lets
/// the checks pick only number columns where a dialog needs numbers.
pub fn plan(a: &Answers, ctx: Option<&Context>) -> Plan {
    plan_seen(a, ctx, &[])
}

/// The plan, also knowing what the data holds in some columns (`seen`): a
/// treatment that is not 0 or 1 gets a regression rather than the treatment-
/// effects dialog, and a number with many values is not split into a table.
pub fn plan_seen(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> Plan {
    if a.design == Design::Series && !matches!(a.outcome, Outcome::Number | Outcome::Count) {
        // ARIMA and the other series dialogs take a number
        let mut p = plan_seen(
            &Answers {
                design: Design::Once,
                ..a.clone()
            },
            ctx,
            seen,
        );
        p.cautions.push(
            "Rows of one series follow each other in time, so neighbors are alike and the \
             standard errors here are too small; RCraft's series dialogs take a number. Put \
             the time in as a predictor and say so when you report."
                .into(),
        );
        return p;
    }
    let mut p = match a.aim {
        Aim::Describe => describe(a, ctx, seen),
        Aim::Compare => compare(a, ctx, seen),
        Aim::Relate | Aim::Cause => relate(a, ctx, seen),
        Aim::Time => over_time(a, ctx, seen),
    };
    if a.aim == Aim::Cause {
        p.cautions.push(
            "A model shows how things go together. Reading it as cause and effect needs \
             either random assignment or every common cause measured and included; name \
             the ones you could not measure."
                .into(),
        );
    }
    if matches!(a.design, Design::Repeated | Design::Grouped) && !a.paired() {
        if let Some(n) = a.clusters.filter(|n| *n < FEW_GROUPS) {
            p.cautions.push(format!(
                "With {n} groups (fewer than about {FEW_GROUPS}), a random effect and \
                 clustered standard errors are both less trustworthy; say so when you \
                 report, or put the group in as an ordinary predictor."
            ));
        }
    }
    let mut first = vec![Check::open(
        "Look for missing values, and how many there are in each column",
        Step::new(&stats::MISSING, "").list("vars", a.used()),
    )];
    let numbers: Vec<String> = a
        .used()
        .into_iter()
        .filter(|n| match ctx.and_then(|c| c.column(n)) {
            Some(c) => c.kind == VarKind::Number,
            None => n == &a.y && a.outcome == Outcome::Number,
        })
        .filter(|n| n != &a.weights && n != &a.cluster)
        .collect();
    if !numbers.is_empty() && p.main.spec.entry != stats::SUMMARY.entry {
        first.push(Check::open(
            "Read the summary statistics for anything odd, such as impossible values or typos",
            Step::new(&stats::SUMMARY, "").list("vars", numbers),
        ));
    }
    first.append(&mut p.checks);
    p.checks = first;
    p.question = question(a);
    p
}

fn name_or<'a>(name: &'a str, instead: &'a str) -> &'a str {
    if name.is_empty() {
        instead
    } else {
        name
    }
}

/// Words as a list read aloud: "a", "a and b", "a, b and c".
pub fn and_list<S: AsRef<str>>(items: &[S]) -> String {
    match items {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [rest @ .., last] => {
            let rest: Vec<&str> = rest.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", rest.join(", "), last.as_ref())
        }
    }
}

/// The question, in words: each column in its plain words when it has them
/// ("Does tooth length differ by supplement type?").
pub fn question(a: &Answers) -> String {
    let y = name_or(a.say(&a.y), "the outcome");
    let g = a.say(&a.group);
    let others = if a.others.is_empty() {
        String::new()
    } else {
        let o: Vec<&str> = a.others.iter().map(|n| a.say(n)).collect();
        format!(", taking {} into account", and_list(&o))
    };
    match a.aim {
        Aim::Describe if a.group.is_empty() => format!("What does {y} look like?"),
        Aim::Describe => format!("What does {y} look like for each {g}?"),
        Aim::Compare if a.paired() => {
            format!(
                "Do {y} and {} differ on the same people?",
                name_or(a.say(&a.second), "the second measure")
            )
        }
        Aim::Compare if a.group.is_empty() => format!("Does {y} differ between the groups?"),
        Aim::Compare => format!("Does {y} differ by {g}?"),
        Aim::Relate => format!(
            "How is {y} related to {}{others}?",
            name_or(g, "the predictors")
        ),
        Aim::Cause => format!(
            "What is the effect of {} on {y}{others}?",
            name_or(g, "the treatment")
        ),
        Aim::Time => format!(
            "How does {y} change over {}{others}?",
            name_or(a.say(&a.time), "time")
        ),
    }
}

fn plan_of(main: Step) -> Plan {
    Plan {
        question: String::new(),
        main,
        simpler: None,
        checks: Vec::new(),
        cautions: Vec::new(),
    }
}

// ---- Describe ----

fn describe(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> Plan {
    if a.design == Design::Series {
        return series(a, "A series is best seen first as a line over time.", ctx);
    }
    if a.outcome == Outcome::Event {
        let mut p = plan_of(km(
            a,
            "Survival curves show the share still without the event as time goes on.",
        ));
        p.cautions.push(event_note());
        return p;
    }
    if a.design == Design::Survey {
        return survey_describe(a, ctx, seen);
    }
    match a.outcome {
        Outcome::Number | Outcome::Count => {
            let main = Step::new(
                &stats::SUMMARY,
                "Means, spreads and ranges, in each group if you split by one.",
            )
            .list("vars", one(&a.y))
            .text("by", &a.group)
            .stata(stata_summary(a));
            let mut p = plan_of(main);
            p.checks.push(Check::open(
                "Draw a histogram to see the shape of the outcome",
                Step::new(&graphs::HISTOGRAM, "").text("x", &a.y),
            ));
            if !a.group.is_empty() {
                p.checks.push(Check::open(
                    "Draw a box plot to see the groups side by side",
                    Step::new(&graphs::BOX_PLOT, "")
                        .text("x", &a.y)
                        .text("g", &a.group),
                ));
            }
            p
        }
        Outcome::YesNo | Outcome::Categories | Outcome::Ordered => {
            if a.group.is_empty() {
                plan_of(
                    Step::new(
                        &stats::FREQUENCY,
                        "How many fall in each category, and what share.",
                    )
                    .list("vars", one(&a.y))
                    .flag("percent", true)
                    .stata(stata_line(&[&a.y], || format!("tabulate {}", a.y))),
                )
            } else {
                plan_of(crosstab(
                    a,
                    "The categories in each group, with row shares.",
                    false,
                ))
            }
        }
        Outcome::Event => plan_of(km(
            a,
            "Survival curves show the share still without the event as time goes on.",
        )),
    }
}

fn survey_describe(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> Plan {
    let (a, cut) = survey_split(a, ctx, seen);
    let a = &a;
    let mut p = match a.outcome {
        _ if a.outcome == Outcome::YesNo && is_number(ctx, &a.y) => plan_of(survey_means(
            a,
            "The mean of a 0 or 1 column is the share of yes, for the population the survey stands for.",
        )),
        Outcome::Number | Outcome::Count => plan_of(survey_means(
            a,
            "Means for the population the survey stands for, with design-based intervals.",
        )),
        _ => plan_of(survey_tables(
            a,
            "Shares for the population the survey stands for.",
        )),
    };
    p.cautions.extend(cut);
    p.cautions.push(survey_note());
    p
}

// ---- Compare ----

fn compare(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> Plan {
    if a.design == Design::Series {
        return over_time(a, ctx, seen);
    }
    if a.outcome == Outcome::Event {
        let mut p = plan_of(
            Step::new(
                &survival::LOG_RANK,
                "The log-rank test asks whether the groups' survival curves differ.",
            )
            .text("time", &a.y)
            .text("event", &a.event)
            .text("group", &a.group)
            .stata(stata_line(&[&a.y, &a.event, &a.group], || {
                format!("stset {}, failure({})\nsts test {}", a.y, a.event, a.group)
            })),
        );
        p.checks.push(Check::open(
            "Draw the survival curves for each group",
            km(a, ""),
        ));
        if a.design != Design::Once {
            p.simpler = Some(cox(
                a,
                "A Cox model with clustered standard errors allows for rows that belong together.",
            ));
        }
        p.cautions.push(event_note());
        return p;
    }
    if a.design == Design::Survey {
        let (a, cut) = survey_split(a, ctx, seen);
        let a = &a;
        let mut p = match a.outcome {
            _ if a.outcome == Outcome::YesNo && is_number(ctx, &a.y) => plan_of(survey_means(
                a,
                "The share of yes in each group (the mean of a 0 or 1 column), for the population.",
            )),
            Outcome::Number | Outcome::Count => plan_of(survey_means(
                a,
                "Means in each group for the population, with design-based intervals.",
            )),
            _ => plan_of(survey_tables(
                a,
                "Shares in each group for the population, with a design-based test.",
            )),
        };
        p.cautions.extend(cut);
        p.cautions.push(survey_note());
        return p;
    }
    if matches!(a.design, Design::Repeated | Design::Grouped) && !a.paired() {
        return clustered(a);
    }
    match a.outcome {
        Outcome::Number => {
            if a.paired() {
                let mut p = plan_of(
                    Step::new(
                        &inference::PAIRED_T,
                        "The paired t-test compares two measures on the same people.",
                    )
                    .text("x", &a.y)
                    .text("y", &a.second)
                    .stata(stata_line(&[&a.y, &a.second], || {
                        format!("ttest {} == {}", a.y, a.second)
                    })),
                );
                p.simpler = Some(
                    Step::new(
                        &inference::SIGNED_RANK,
                        "It uses only the ranks, so it is safer with skewed differences or a small sample.",
                    )
                    .text("x", &a.y)
                    .text("y", &a.second)
                    .stata(stata_line(&[&a.y, &a.second], || {
                        format!("signrank {} = {}", a.y, a.second)
                    })),
                );
                p.cautions.push(
                    "The two measures need to be two columns, one row per person. If each \
                     person has two rows, use Data > Reshape > Long to wide first."
                        .into(),
                );
                return p;
            }
            if a.groups == Groups::Two {
                let mut p = plan_of(
                    Step::new(
                        &inference::TWO_T,
                        "The t-test compares two means; Welch's version does not assume equal spreads.",
                    )
                    .text("y", &a.y)
                    .text("g", &a.group)
                    .stata(stata_line(&[&a.y, &a.group], || {
                        format!("ttest {}, by({}) unequal", a.y, a.group)
                    })),
                );
                p.simpler = Some(
                    Step::new(
                        &inference::MANN_WHITNEY,
                        "It uses only the ranks, so it is safer with skewed data, outliers or a small sample.",
                    )
                    .text("y", &a.y)
                    .text("g", &a.group)
                    .stata(stata_line(&[&a.y, &a.group], || {
                        format!("ranksum {}, by({})", a.y, a.group)
                    })),
                );
                p.checks.push(box_plot(a));
                if a.size.is_some_and(|n| n < SMALL) {
                    p.cautions.push(format!(
                        "With fewer than about {SMALL} rows, look at the box plot: if a group \
                         is skewed or has outliers, report the rank test instead."
                    ));
                }
                p
            } else {
                let mut p = plan_of(
                    Step::new(
                        &models::ONE_WAY,
                        "One-way ANOVA compares three or more means; Tukey's test says which pairs differ.",
                    )
                    .text("y", &a.y)
                    .text("g", &a.group)
                    .flag("tukey", true)
                    .stata(stata_line(&[&a.y, &a.group], || {
                        format!("oneway {} {}, tabulate", a.y, a.group)
                    })),
                );
                p.simpler = Some(
                    Step::new(
                        &inference::KRUSKAL,
                        "It uses only the ranks, so it is safer with skewed data or outliers.",
                    )
                    .text("y", &a.y)
                    .text("g", &a.group)
                    .stata(stata_line(&[&a.y, &a.group], || {
                        format!("kwallis {}, by({})", a.y, a.group)
                    })),
                );
                p.checks.push(box_plot(a));
                p.checks.push(Check::open(
                    "Check that the groups spread out about the same (Levene's test)",
                    Step::new(&inference::VARIANCE, "")
                        .text("y", &a.y)
                        .text("g", &a.group),
                ));
                p
            }
        }
        Outcome::YesNo | Outcome::Categories => {
            let mut p = plan_of(crosstab(
                a,
                "A table of the groups against the outcome, with the chi-squared test.",
                true,
            ));
            p.simpler = Some(
                Step::new(
                    &inference::FISHER,
                    "Fisher's exact test: use it when some cells of the table are small.",
                )
                .text("row", &a.group)
                .text("col", &a.y),
            );
            p.cautions.push(
                "If the table has cells expected to hold fewer than 5 rows, R warns that the \
                 chi-squared test may be off: then report Fisher's exact test."
                    .into(),
            );
            p
        }
        Outcome::Ordered => {
            let mut p = plan_of(ordinal(
                a,
                "An ordinal model keeps the order of the categories.",
            ));
            p.simpler = Some(crosstab(
                a,
                "A table of the groups against the outcome.",
                true,
            ));
            p.cautions.push(
                "If the categories are stored as numbers (1 to 5), a rank test also works: \
                 Mann-Whitney for two groups, Kruskal-Wallis for more."
                    .into(),
            );
            p
        }
        Outcome::Count => count(a),
        Outcome::Event => plan_of(km(
            a,
            "Survival curves show the share still without the event as time goes on.",
        )),
    }
}

// ---- Relate, predict, cause ----

fn relate(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> Plan {
    if a.design == Design::Series {
        return over_time(a, ctx, seen);
    }
    if a.design == Design::Survey {
        return survey_model(a, ctx, seen);
    }
    if matches!(a.design, Design::Repeated | Design::Grouped) {
        return clustered(a);
    }
    let mut p = match a.outcome {
        Outcome::Number => {
            let mut p = plan_of(linear(
                a,
                "A linear model: how the mean of the outcome moves with each predictor.",
            ));
            p.checks.push(diagnostics());
            p
        }
        Outcome::YesNo => logistic(a),
        Outcome::Categories => {
            let mut p = plan_of(
                Step::new(
                    &generalised::MULTINOMIAL,
                    "A multinomial model: the chance of each category against a reference one.",
                )
                .text("y", &a.y)
                .list("x", a.predictors())
                .stata(stata_preds(a, "mlogit", "")),
            );
            p.cautions.push(events_note(a));
            p
        }
        Outcome::Ordered => plan_of(ordinal(
            a,
            "An ordinal model keeps the order of the categories.",
        )),
        Outcome::Count => count(a),
        Outcome::Event => {
            let mut p = plan_of(cox(
                a,
                "A Cox model: how each predictor changes the rate of the event.",
            ));
            p.checks
                .push(Check::open("Draw the survival curves first", km(a, "")));
            p.cautions.push(event_note());
            p
        }
    };
    let cause = a.aim == Aim::Cause && a.outcome == Outcome::Number && !a.group.is_empty();
    let zero_one = treatment_zero_one(a, ctx, seen);
    if cause && !zero_one {
        p.cautions.push(format!(
            "The treatment-effects dialog needs a treatment stored as 0 or 1 (or FALSE and \
             TRUE), and {} holds other values, so the plan uses a regression with it as a \
             predictor. For treatment effects, make a 0 or 1 column first (Data > Recode \
             variable).",
            a.group
        ));
    }
    if cause && zero_one {
        // the treatment-effects dialog gives the average effect directly
        let simpler = p.main.clone();
        let method = if a.others.is_empty() { "ra" } else { "aipw" };
        p.main = Step::new(
            &iv::TREATMENT_EFFECTS,
            "Treatment effects: the average effect of the treatment, with the outcome and the \
             treatment each modeled on the other columns (doubly robust).",
        )
        .text("method", method)
        .text("y", &a.y)
        .text("treat", &a.group)
        .list("x", a.others.clone())
        .list(
            "tx",
            if method == "aipw" {
                a.others.clone()
            } else {
                Vec::new()
            },
        );
        p.simpler = Some(Step {
            why: "The same question as a regression: the treatment's coefficient, the others held fixed."
                .into(),
            ..simpler
        });
        p.checks.push(Check::note(
            "Check that treated and untreated rows are alike on the other columns, by comparing their summary statistics",
        ));
    }
    if let Some(n) = a.size {
        let k = u64::try_from(a.predictors().len()).unwrap_or(u64::MAX);
        if k > 0
            && matches!(a.outcome, Outcome::Number | Outcome::Count)
            && n < k.saturating_mul(PER_PREDICTOR)
        {
            p.cautions.push(format!(
                "{n} rows for {k} predictors is fewer than about {PER_PREDICTOR} per predictor: \
                 keep the model small, or the estimates will not hold up in new data."
            ));
        }
    }
    p
}

// ---- Change over time ----

fn over_time(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> Plan {
    match a.design {
        Design::Series => series(
            a,
            "An ARIMA model follows the series from its own past.",
            ctx,
        ),
        Design::Repeated | Design::Grouped => clustered(a),
        Design::Survey => survey_model(a, ctx, seen),
        Design::Once => {
            let mut p = relate(
                &Answers {
                    aim: Aim::Relate,
                    others: with_first(&a.time, &a.others),
                    group: String::new(),
                    ..a.clone()
                },
                ctx,
                seen,
            );
            p.cautions.push(
                "With one measurement per person, the model compares people measured at \
                 different times; it cannot show how each person changed."
                    .into(),
            );
            p
        }
    }
}

fn series(a: &Answers, why: &str, ctx: Option<&Context>) -> Plan {
    // the main predictor counts only when the aim is to relate; ARIMA takes numbers only
    let pool = if matches!(a.aim, Aim::Relate | Aim::Cause) {
        a.predictors()
    } else {
        a.others.clone()
    };
    let xreg: Vec<String> = pool
        .into_iter()
        .filter(|n| n != &a.time && (ctx.is_none() || is_number(ctx, n)))
        .collect();
    let mut p = plan_of(
        Step::new(&timeseries::ARIMA, why)
            .text("y", &a.y)
            .text("time", &a.time)
            .list("xreg", xreg.clone())
            .stata(stata_line(&names(&[&a.y, &a.time], &xreg), || {
                format!(
                    "tsset {}\narima {}{}, ar(1)",
                    a.time,
                    a.y,
                    xreg.iter().map(|x| format!(" {x}")).collect::<String>()
                )
            })),
    );
    p.checks.push(Check::open(
        "Plot the series to look for a trend, a season or a break",
        Step::new(&timeseries::TS_PLOT, "")
            .list("ys", one(&a.y))
            .text("time", &a.time),
    ));
    p.checks.push(Check::open(
        "Run a unit-root test to see whether the series wanders (if it does, model its changes, d = 1)",
        Step::new(&timeseries::UNIT_ROOT, "")
            .text("y", &a.y)
            .text("time", &a.time),
    ));
    p.checks.push(Check::open(
        "Look at the autocorrelations to see how far back the past still matters (to choose p and q)",
        Step::new(&timeseries::AUTOCORRELATIONS, "")
            .text("y", &a.y)
            .text("time", &a.time),
    ));
    p
}

// ---- Rows that belong together ----

/// Repeated or grouped rows: a mixed model with the person or group as a
/// random effect, and a simpler fixed-effects or clustered alternative.
fn clustered(a: &Answers) -> Plan {
    let mut preds = a.predictors();
    if a.aim == Aim::Time && !a.time.is_empty() && !preds.contains(&a.time) {
        preds.insert(0, a.time.clone());
    }
    let who = if a.design == Design::Repeated {
        "rows of the same person are alike"
    } else {
        "rows of the same group are alike"
    };
    let mut p = match a.outcome {
        Outcome::Number => {
            let slopes = if a.aim == Aim::Time {
                one(&a.time)
            } else {
                Vec::new()
            };
            let mut p = plan_of(
                Step::new(
                    &multilevel::LINEAR_MIXED,
                    format!("A linear mixed model, {} as a random effect: {who}, so plain standard errors would be too small.", name_or(&a.cluster, "the group")),
                )
                .text("y", &a.y)
                .list("x", preds.clone())
                .text("group", &a.cluster)
                // Stata mode does not translate mixed yet: no Stata line
                .list("slopes", slopes),
            );
            if !preds.is_empty() {
                p.simpler = Some(
                    Step::new(
                        &panel::FIXED_EFFECTS_REGRESSION,
                        format!("Fixed effects: compares rows within each {}, with clustered standard errors.", name_or(&a.cluster, "group")),
                    )
                    .text("y", &a.y)
                    .list("x", preds.clone())
                    .list("fe", one(&a.cluster))
                    .text("cluster", &a.cluster)
                    .stata(stata_line(&names(&[&a.y, &a.cluster], &preds), || {
                        format!(
                            "xtset {}\nxtreg {}{}, fe vce(cluster {})",
                            a.cluster,
                            a.y,
                            preds.iter().map(|x| format!(" {x}")).collect::<String>(),
                            a.cluster
                        )
                    })),
                );
            }
            p.checks.push(Check::note(
                "After the model, check how alike the rows of one group are (Objects > Model > Intraclass correlation)",
            ));
            p.checks.push(diagnostics());
            p
        }
        Outcome::YesNo | Outcome::Count => {
            // Stata mode does not translate melogit or mepoisson yet: no Stata line
            let family = if a.outcome == Outcome::YesNo {
                "binomial"
            } else {
                "poisson"
            };
            let mut p = plan_of(
                Step::new(
                    &multilevel::GENERALIZED_MIXED,
                    format!(
                        "A mixed model for a {}, {} as a random effect: {who}.",
                        if family == "binomial" {
                            "yes-or-no outcome"
                        } else {
                            "count"
                        },
                        name_or(&a.cluster, "the group")
                    ),
                )
                .text("y", &a.y)
                .text("family", family)
                .list("x", preds.clone())
                .text("group", &a.cluster)
                .flag("ratios", true),
            );
            p.cautions.push(
                "The outcome must be stored as a number: 0 and 1 for yes or no, or the count."
                    .into(),
            );
            if a.outcome == Outcome::YesNo {
                p.cautions.push(events_note(a));
            }
            p
        }
        Outcome::Event => {
            let mut p = plan_of(cox(
                a,
                format!(
                    "A Cox model with standard errors clustered on {}: {who}.",
                    name_or(&a.cluster, "the group")
                ),
            ));
            p.cautions.push(event_note());
            p
        }
        Outcome::Categories | Outcome::Ordered => {
            let main = if a.outcome == Outcome::Ordered {
                ordinal(a, "An ordinal model keeps the order of the categories.")
            } else {
                Step::new(
                    &generalised::MULTINOMIAL,
                    "A multinomial model: the chance of each category against a reference one.",
                )
                .text("y", &a.y)
                .list("x", preds.clone())
                .stata(stata_preds(a, "mlogit", ""))
            };
            let mut p = plan_of(main);
            p.cautions.push(format!(
                "RCraft has no dialog yet for {} outcomes with rows that belong together; this \
                 model treats every row as separate, so its standard errors are too small. \
                 Say so when you report, or ask a statistician about a mixed or GEE model.",
                if a.outcome == Outcome::Ordered {
                    "ordered"
                } else {
                    "category"
                }
            ));
            p
        }
    };
    if a.aim == Aim::Time && a.design == Design::Repeated {
        p.cautions.push(format!(
            "Each person should have one row per time point (long form). If times are side by \
             side in columns, use Data > Reshape > Wide to long first{}.",
            if a.outcome == Outcome::Number {
                "; the model gives each person their own line over time (a random slope)"
            } else {
                ""
            }
        ));
    }
    p
}

// ---- Surveys ----

fn survey_model(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> Plan {
    let categories = matches!(a.outcome, Outcome::Categories | Outcome::Ordered)
        || (a.outcome == Outcome::YesNo && ctx.is_some() && !is_number(ctx, &a.y));
    if categories {
        let (a, cut) = survey_split(a, ctx, seen);
        let mut p = plan_of(survey_tables(
            &a,
            "Shares in each group for the population, with a design-based test.",
        ));
        p.cautions.extend(cut);
        p.cautions.push(
            "RCraft's survey regression models a number, a 0 or 1, or a count; for categories \
             the table of shares and its test is the place to start."
                .into(),
        );
        p.cautions.push(survey_note());
        return p;
    }
    if a.outcome == Outcome::Event {
        let mut p = plan_of(cox(
            a,
            "A Cox model: how each predictor changes the rate of the event.",
        ));
        p.cautions.push(
            "RCraft has no survey dialog for time until an event yet: this model leaves the \
             weights out, so it describes the sample, not the population."
                .into(),
        );
        p.cautions.push(event_note());
        return p;
    }
    let family = match a.outcome {
        Outcome::YesNo => "quasibinomial",
        Outcome::Count => "quasipoisson",
        _ => "gaussian",
    };
    let mut preds = a.predictors();
    if a.aim == Aim::Time && !a.time.is_empty() && !preds.contains(&a.time) {
        preds.insert(0, a.time.clone());
    }
    let mut p = plan_of(
        Step::new(
            &survey::SURVEY_REGRESSION,
            "A regression with the survey's weights, its standard errors from the design.",
        )
        .text("y", &a.y)
        .list("x", preds.clone())
        .text("family", family)
        .text("weights", &a.weights),
    );
    if matches!(a.outcome, Outcome::YesNo | Outcome::Count) {
        p.cautions.push(
            "The outcome must be stored as a number: 0 and 1 for yes or no, or the count.".into(),
        );
    }
    p.cautions.push(survey_note());
    p
}

fn survey_means(a: &Answers, why: &str) -> Step {
    Step::new(&survey::SURVEY_MEANS, why)
        .list("x", one(&a.y))
        .text("by", &a.group)
        .text("weights", &a.weights)
        .stata(stata_line(&[&a.y, &a.weights], || {
            let over = if a.group.is_empty() || !is_stata_name(&a.group) {
                String::new()
            } else {
                format!(", over({})", a.group)
            };
            format!("svyset [pweight = {}]\nsvy: mean {}{over}", a.weights, a.y)
        }))
}

fn survey_tables(a: &Answers, why: &str) -> Step {
    let (row, col) = if a.group.is_empty() {
        (a.y.as_str(), "")
    } else {
        (a.group.as_str(), a.y.as_str())
    };
    Step::new(&survey::SURVEY_TABLES, why)
        .text("row", row)
        .text("col", col)
        .text("weights", &a.weights)
}

fn survey_note() -> String {
    "If your survey has clusters (PSUs) and strata, fill them in the dialog too: with \
     weights alone the standard errors are usually too small."
        .into()
}

// ---- Building blocks ----

fn linear(a: &Answers, why: &str) -> Step {
    Step::new(&models::LINEAR, why)
        .text("y", &a.y)
        .list("x", a.predictors())
        .stata(stata_preds(a, "regress", ""))
}

fn logistic(a: &Answers) -> Plan {
    let mut p = plan_of(
        Step::new(
            &generalised::LOGISTIC,
            "A logistic model: how each predictor changes the odds of a yes.",
        )
        .text("y", &a.y)
        .list("x", a.predictors())
        .flag("ratios", true)
        .stata(stata_preds(a, "logit", ", or")),
    );
    p.cautions.push(events_note(a));
    p
}

fn ordinal(a: &Answers, why: &str) -> Step {
    Step::new(&generalised::ORDINAL, why)
        .text("y", &a.y)
        .list("x", a.predictors())
        .stata(stata_preds(a, "ologit", ""))
}

fn count(a: &Answers) -> Plan {
    let mut p = plan_of(
        Step::new(
            &generalised::POISSON,
            "A Poisson model: how each predictor changes the rate of the count.",
        )
        .text("y", &a.y)
        .list("x", a.predictors())
        .flag("ratios", true)
        .stata(stata_preds(a, "poisson", ", irr")),
    );
    p.simpler = Some(
        Step::new(
            &generalised::NEGATIVE_BINOMIAL,
            "Negative binomial: the same, for counts that vary more than Poisson allows (usual in practice).",
        )
        .text("y", &a.y)
        .list("x", a.predictors())
        .flag("ratios", true)
        .stata(stata_preds(a, "nbreg", ", irr")),
    );
    p.cautions.push(
        "If the counts' variance is much larger than their mean, Poisson's standard errors \
         are too small: use the negative binomial model."
            .into(),
    );
    p
}

fn crosstab(a: &Answers, why: &str, test: bool) -> Step {
    Step::new(&stats::CROSSTAB, why)
        .text("row", &a.group)
        .text("col", &a.y)
        .text("share", "row")
        .flag("test", test)
        .stata(stata_line(&[&a.group, &a.y], || {
            format!(
                "tabulate {} {}, row{}",
                a.group,
                a.y,
                if test { " chi2" } else { "" }
            )
        }))
}

fn km(a: &Answers, why: &str) -> Step {
    Step::new(&survival::KAPLAN_MEIER, why)
        .text("time", &a.y)
        .text("event", &a.event)
        .text("group", &a.group)
        .stata(stata_line(&[&a.y, &a.event], || {
            let by = if a.group.is_empty() || !is_stata_name(&a.group) {
                String::new()
            } else {
                format!(", by({})", a.group)
            };
            format!("stset {}, failure({})\nsts graph{by}", a.y, a.event)
        }))
}

fn cox(a: &Answers, why: impl Into<String>) -> Step {
    let preds = a.predictors();
    let cluster = a.design != Design::Once && !a.cluster.is_empty();
    Step::new(&survival::COX, why)
        .text("time", &a.y)
        .text("event", &a.event)
        .list("x", preds.clone())
        .text("cluster", if cluster { &a.cluster } else { "" })
        .flag("zph", true)
        .stata(stata_line(&names(&[&a.y, &a.event], &preds), || {
            format!(
                "stset {}, failure({})\nstcox{}{}",
                a.y,
                a.event,
                preds.iter().map(|x| format!(" {x}")).collect::<String>(),
                if cluster {
                    format!(", vce(cluster {})", a.cluster)
                } else {
                    String::new()
                }
            )
        }))
}

fn box_plot(a: &Answers) -> Check {
    Check::open(
        "Draw a box plot for each group to look for skew, outliers or very different spreads",
        Step::new(&graphs::BOX_PLOT, "")
            .text("x", &a.y)
            .text("g", &a.group),
    )
}

fn diagnostics() -> Check {
    Check::note(
        "After the model, look at the diagnostic plots (Objects > Model > Diagnostic plots)",
    )
}

fn event_note() -> String {
    "The event column should be 1 (or TRUE) when the event happened and 0 when the row was \
     followed without it (censored). The Cox dialog's proportional-hazards test checks the \
     model's main assumption."
        .into()
}

fn events_note(a: &Answers) -> String {
    let k = u64::try_from(a.predictors().len()).unwrap_or(1).max(1);
    let least = k.saturating_mul(PER_PREDICTOR);
    format!(
        "The model needs enough rows of the rarer outcome: about {PER_PREDICTOR} for each \
         predictor, so at least {least} here."
    )
}

/// Whether the treatment is 0 or 1 (or TRUE/FALSE), as the treatment-effects
/// dialog needs. Without the data, or a number not looked at, it may be.
fn treatment_zero_one(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> bool {
    match ctx.and_then(|c| c.column(&a.group)).map(|c| c.kind) {
        None | Some(VarKind::Logical) => true,
        Some(VarKind::Number) => seen
            .iter()
            .find(|s| s.name == a.group)
            .is_none_or(|s| s.zero_one),
        Some(_) => false,
    }
}

/// The answers for a survey table or means split by the group, and a caution:
/// a number with many values is left out of the split (a row per value).
fn survey_split(a: &Answers, ctx: Option<&Context>, seen: &[Seen]) -> (Answers, Option<String>) {
    let many = is_number(ctx, &a.group)
        && seen
            .iter()
            .any(|s| s.name == a.group && s.distinct > MANY_VALUES);
    if !many {
        return (a.clone(), None);
    }
    let note = format!(
        "{} is a number with many different values, so a table split by it would have a \
         row for each value; the plan leaves the split out. To see shares by it, cut it into \
         a few groups first (Data > Recode variable).",
        a.group
    );
    (
        Answers {
            group: String::new(),
            ..a.clone()
        },
        Some(note),
    )
}

/// Whether the column is a number (or TRUE/FALSE) in the data.
fn is_number(ctx: Option<&Context>, name: &str) -> bool {
    ctx.and_then(|c| c.column(name))
        .is_some_and(|c| matches!(c.kind, VarKind::Number | VarKind::Logical))
}

fn one(name: &str) -> Vec<String> {
    if name.is_empty() {
        Vec::new()
    } else {
        vec![name.to_string()]
    }
}

fn with_first(first: &str, rest: &[String]) -> Vec<String> {
    let mut out = one(first);
    for r in rest {
        if !out.contains(r) {
            out.push(r.clone());
        }
    }
    out
}

fn names<'a>(fixed: &[&'a str], more: &'a [String]) -> Vec<&'a str> {
    fixed
        .iter()
        .copied()
        .chain(more.iter().map(String::as_str))
        .collect()
}

// ---- Stata mode ----

/// A Stata name: a letter or underscore, then letters, digits or
/// underscores, at most 32 in all.
pub fn is_stata_name(name: &str) -> bool {
    let mut chars = name.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    first_ok && name.len() <= 32 && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The Stata line when every name is filled in and a Stata name.
fn stata_line(names: &[&str], line: impl FnOnce() -> String) -> Option<String> {
    names.iter().all(|n| is_stata_name(n)).then(line)
}

/// `cmd y x1 x2, opts`, predictors included.
fn stata_preds(a: &Answers, cmd: &str, opts: &str) -> Option<String> {
    let preds = a.predictors();
    stata_line(&names(&[&a.y], &preds), || {
        format!(
            "{cmd} {}{}{opts}",
            a.y,
            preds.iter().map(|x| format!(" {x}")).collect::<String>()
        )
    })
}

fn stata_summary(a: &Answers) -> Option<String> {
    if a.group.is_empty() {
        stata_line(&[&a.y], || format!("summarize {}, detail", a.y))
    } else {
        stata_line(&[&a.y, &a.group], || {
            format!(
                "tabstat {}, by({}) statistics(n mean sd min median max)",
                a.y, a.group
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rcodegen::dialog::{ColumnInfo, Widget};

    fn col(name: &str, kind: VarKind) -> ColumnInfo {
        ColumnInfo {
            name: name.into(),
            kind,
        }
    }

    fn ctx() -> Context {
        Context {
            dataset: "d".into(),
            columns: vec![
                col("score", VarKind::Number),
                col("score2", VarKind::Number),
                col("pass", VarKind::Number),
                col("visits", VarKind::Number),
                col("rating", VarKind::Factor),
                col("party", VarKind::Factor),
                col("tutored", VarKind::Number),
                col("group", VarKind::Factor),
                col("three", VarKind::Factor),
                col("gpa", VarKind::Number),
                col("school", VarKind::Factor),
                col("year", VarKind::Number),
                col("months", VarKind::Number),
                col("died", VarKind::Number),
                col("w", VarKind::Number),
            ],
            frames: Vec::new(),
        }
    }

    /// Answers with columns filled in for every field asked.
    fn filled(aim: Aim, outcome: Outcome, design: Design, groups: Groups) -> Answers {
        let mut a = Answers {
            aim,
            outcome,
            design,
            groups,
            size: Some(180),
            clusters: Some(12),
            ..Answers::default()
        };
        for f in a.fields() {
            match f {
                Field::Y => {
                    a.y = match outcome {
                        Outcome::Number => "score",
                        Outcome::YesNo => "pass",
                        Outcome::Categories => "party",
                        Outcome::Ordered => "rating",
                        Outcome::Count => "visits",
                        Outcome::Event => "months",
                    }
                    .into()
                }
                Field::Event => a.event = "died".into(),
                Field::Second => a.second = "score2".into(),
                Field::Group => {
                    a.group = match (aim, groups) {
                        (Aim::Cause, _) => "tutored",
                        (_, Groups::More) => "three",
                        _ => "group",
                    }
                    .into()
                }
                Field::Others => a.others = vec!["gpa".into()],
                Field::Cluster => a.cluster = "school".into(),
                Field::Time => a.time = "year".into(),
                Field::Weights => a.weights = "w".into(),
            }
        }
        a
    }

    fn every_answer() -> Vec<Answers> {
        let mut out = Vec::new();
        for aim in Aim::ALL {
            for outcome in Outcome::ALL {
                for design in Design::ALL {
                    for groups in [Groups::Two, Groups::More] {
                        out.push(filled(aim, outcome, design, groups));
                    }
                }
            }
        }
        out
    }

    fn steps(p: &Plan) -> Vec<&Step> {
        std::iter::once(&p.main)
            .chain(p.simpler.iter())
            .chain(p.checks.iter().filter_map(|c| c.step.as_ref()))
            .collect()
    }

    #[test]
    fn every_step_names_widgets_its_dialog_has() {
        let specs = crate::all_specs();
        for a in every_answer() {
            let p = plan(&a, Some(&ctx()));
            for s in steps(&p) {
                assert!(
                    specs.iter().any(|x| x.entry == s.spec.entry),
                    "{} is not a catalog dialog",
                    s.spec.entry
                );
                for (id, val) in &s.set {
                    let w = s.spec.widgets.iter().find(|w| w.id() == *id);
                    let w = w.unwrap_or_else(|| panic!("{}: no widget {id} ({a:?})", s.spec.entry));
                    let fits = matches!(
                        (w, val),
                        (
                            Widget::Variables { .. } | Widget::FrameVariables { .. },
                            Val::List(_)
                        ) | (Widget::Check { .. }, Val::Flag(_))
                            | (
                                Widget::Variable { .. }
                                    | Widget::Text { .. }
                                    | Widget::Frame { .. },
                                Val::Text(_)
                            )
                    ) || matches!((w, val), (Widget::Choice { options, .. }, Val::Text(t)) if options.iter().any(|o| o.value == t));
                    assert!(fits, "{}: {id} = {val:?} does not fit", s.spec.entry);
                }
            }
        }
    }

    #[test]
    fn with_the_columns_filled_in_every_main_step_writes_its_r() {
        let ctx = ctx();
        for a in every_answer() {
            let p = plan(&a, Some(&ctx));
            for s in std::iter::once(&p.main).chain(p.simpler.iter()) {
                let code = s.code(&ctx, Style::Base);
                assert!(code.is_ok(), "{}: {code:?}\n{a:?}", s.spec.entry);
            }
            assert!(!p.question.is_empty());
            assert!(!p.main.why.is_empty(), "{}", p.main.spec.entry);
        }
    }

    #[test]
    fn the_usual_choices() {
        let ctx = ctx();
        let pick = |aim, outcome, design, groups| {
            let p = plan(&filled(aim, outcome, design, groups), Some(&ctx));
            (p.main.spec.entry, p.simpler.map(|s| s.spec.entry))
        };
        use Aim::*;
        use Design::*;
        use Groups::*;
        use Outcome::*;
        assert_eq!(
            pick(Compare, Number, Once, Two),
            ("Two-sample t-test", Some("Mann-Whitney test"))
        );
        assert_eq!(
            pick(Compare, Number, Once, More),
            ("One-way ANOVA", Some("Kruskal-Wallis test"))
        );
        assert_eq!(
            pick(Compare, Number, Repeated, Two),
            ("Paired t-test", Some("Wilcoxon signed-rank test"))
        );
        assert_eq!(
            pick(Compare, YesNo, Once, Two),
            ("Cross-tabulation", Some("Fisher's exact test"))
        );
        assert_eq!(pick(Compare, Event, Once, Two).0, "Log-rank test");
        assert_eq!(pick(Relate, Number, Once, Two).0, "Linear model");
        assert_eq!(pick(Relate, YesNo, Once, Two).0, "Logistic model");
        assert_eq!(
            pick(Relate, Count, Once, Two),
            ("Poisson model", Some("Negative binomial model"))
        );
        assert_eq!(
            pick(Relate, Event, Once, Two).0,
            "Cox proportional hazards model"
        );
        assert_eq!(
            pick(Relate, Number, Grouped, Two),
            ("Linear mixed model", Some("Fixed-effects regression"))
        );
        assert_eq!(
            pick(Relate, YesNo, Grouped, Two).0,
            "Logistic or Poisson mixed model"
        );
        assert_eq!(pick(Relate, Number, Survey, Two).0, "Survey regression");
        assert_eq!(
            pick(Cause, Number, Once, Two),
            ("Treatment effects", Some("Linear model"))
        );
        assert_eq!(pick(Time, Number, Series, Two).0, "ARIMA model");
        assert_eq!(pick(Describe, Number, Once, Two).0, "Summary statistics");
        assert_eq!(
            pick(Describe, Categories, Survey, Two).0,
            "Survey proportions and tables"
        );
    }

    #[test]
    fn cautions_follow_the_numbers() {
        let mut a = filled(Aim::Relate, Outcome::Number, Design::Grouped, Groups::Two);
        a.clusters = Some(6);
        let p = plan(&a, None);
        assert!(
            p.cautions.iter().any(|c| c.contains("With 6 groups")),
            "{:?}",
            p.cautions
        );
        a.clusters = Some(40);
        assert!(!plan(&a, None)
            .cautions
            .iter()
            .any(|c| c.contains("groups (fewer")));
        let mut b = filled(Aim::Relate, Outcome::Number, Design::Once, Groups::Two);
        b.others = (0..5).map(|i| format!("x{i}")).collect();
        b.size = Some(30);
        assert!(plan(&b, None)
            .cautions
            .iter()
            .any(|c| c.contains("per predictor")));
        let c = filled(Aim::Cause, Outcome::YesNo, Design::Once, Groups::Two);
        assert!(plan(&c, None)
            .cautions
            .iter()
            .any(|c| c.contains("cause and effect")));
    }

    #[test]
    fn with_no_data_the_plan_is_still_written() {
        for aim in Aim::ALL {
            for outcome in Outcome::ALL {
                for design in Design::ALL {
                    let a = Answers {
                        aim,
                        outcome,
                        design,
                        ..Answers::default()
                    };
                    let p = plan(&a, None);
                    assert!(!p.question.is_empty());
                    assert!(p.main.stata.is_none(), "{a:?}");
                }
            }
        }
    }

    #[test]
    fn checks_ask_numbers_only_of_number_columns() {
        let a = filled(Aim::Relate, Outcome::Number, Design::Grouped, Groups::Two);
        let p = plan(&a, Some(&ctx()));
        let summary = p
            .checks
            .iter()
            .filter_map(|c| c.step.as_ref())
            .find(|s| s.spec.entry == "Summary statistics");
        let summary = summary.unwrap_or_else(|| panic!("no summary check"));
        assert!(summary.code(&ctx(), Style::Base).is_ok());
        assert!(summary.set.iter().all(
            |(_, v)| !matches!(v, Val::List(l) if l.iter().any(|n| n == "school" || n == "group"))
        ));
    }

    #[test]
    fn stata_names_are_checked() {
        assert!(is_stata_name("score_2"));
        assert!(is_stata_name("_x"));
        assert!(!is_stata_name("2x"));
        assert!(!is_stata_name("my score"));
        assert!(!is_stata_name(""));
        assert!(!is_stata_name(&"a".repeat(33)));
        let mut a = filled(Aim::Relate, Outcome::Number, Design::Once, Groups::Two);
        assert_eq!(a.fields(), vec![Field::Y, Field::Group, Field::Others]);
        assert_eq!(
            plan(&a, None).main.stata.as_deref(),
            Some("regress score group gpa")
        );
        a.others = vec!["prior gpa".into()];
        assert_eq!(plan(&a, None).main.stata, None);
    }

    #[test]
    fn hostile_names_do_not_crash() {
        let mut a = filled(Aim::Cause, Outcome::Number, Design::Once, Groups::Two);
        a.y = "`; system('x')".into();
        a.group = "\n".repeat(3);
        a.others = vec![String::new(), "é".repeat(5000)];
        a.size = Some(u64::MAX);
        a.clusters = Some(0);
        let p = plan(&a, Some(&ctx()));
        assert!(p.main.stata.is_none());
        // the dialog's own checks refuse names not in the data
        assert!(p.main.code(&ctx(), Style::Base).is_err());
    }

    fn seen(name: &str, distinct: usize, zero_one: bool) -> Seen {
        Seen {
            name: name.into(),
            distinct,
            zero_one,
        }
    }

    #[test]
    fn treatment_effects_only_for_a_zero_one_treatment() {
        let a = filled(Aim::Cause, Outcome::Number, Design::Once, Groups::Two);
        let c = ctx();
        // 0/1 in the data, or not looked at: the treatment-effects dialog
        for s in [vec![seen("tutored", 2, true)], Vec::new()] {
            let p = plan_seen(&a, Some(&c), &s);
            assert_eq!(p.main.spec.entry, "Treatment effects");
        }
        // a number with other values: the regression, and why
        let p = plan_seen(&a, Some(&c), &[seen("tutored", 40, false)]);
        assert_eq!(p.main.spec.entry, "Linear model");
        assert!(p.simpler.is_none());
        assert!(p
            .cautions
            .iter()
            .any(|c| c.contains("needs a treatment stored as 0 or 1")));
        assert!(p.main.code(&c, Style::Base).is_ok());
        // a factor never passes the dialog's 0/1 check
        let f = Answers {
            group: "group".into(),
            ..a.clone()
        };
        assert_eq!(plan_seen(&f, Some(&c), &[]).main.spec.entry, "Linear model");
    }

    #[test]
    fn a_survey_table_is_not_split_by_a_number_with_many_values() {
        let c = ctx();
        for aim in [Aim::Relate, Aim::Describe, Aim::Compare] {
            let a = Answers {
                group: "gpa".into(),
                ..filled(aim, Outcome::Categories, Design::Survey, Groups::Two)
            };
            let many = plan_seen(&a, Some(&c), &[seen("gpa", 198, false)]);
            assert_eq!(
                many.main.spec.entry, "Survey proportions and tables",
                "{aim:?}"
            );
            assert!(
                many.cautions
                    .iter()
                    .any(|c| c.contains("gpa is a number with many")),
                "{aim:?}"
            );
            assert!(many.main.code(&c, Style::Base).is_ok(), "{aim:?}");
            let code = many.main.code(&c, Style::Base).unwrap_or_default();
            assert!(!code.contains("gpa"), "{aim:?}: {code}");
            // a few values: the split stays
            let few = plan_seen(&a, Some(&c), &[seen("gpa", 4, false)]);
            assert!(!few
                .cautions
                .iter()
                .any(|c| c.contains("many different values")));
        }
    }
}
