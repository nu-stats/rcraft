//! The plan kept in the project (P8.6c): the plan from Plan my analysis saved
//! as `plan.md` beside the script, with a checklist that ticks as its dialogs
//! run, a log of changes from the plan, the text Add to report puts in the
//! session's report, and an export as a pre-registration under RCraft's own
//! headings.
//!
//! `plan.md` is plain Markdown anyone can read; a comment block at its end
//! holds the answers and the checklist so RCraft can read it back. Only that
//! block is read, strictly and bounded; the Markdown above it is written
//! fresh each time. Dates come from the caller (the UI knows the clock).

use crate::plan::{and_list, plan, Aim, Answers, Design, Groups, Outcome, Plan, Step, Val};

/// The file's name in the project folder.
pub const FILE: &str = "plan.md";

/// Largest plan file read.
pub const MAX_BYTES: u64 = 256 * 1024;

const MAX_ITEMS: usize = 100;
const MAX_CHANGES: usize = 500;
/// Longest note or text kept, in characters.
const MAX_TEXT: usize = 2_000;

const BLOCK_START: &str = "<!-- RCraft plan (version 1)";
const BLOCK_END: &str = "-->";

/// Where a checklist item comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Main,
    Simpler,
    Check,
}

impl Role {
    fn key(self) -> &'static str {
        match self {
            Role::Main => "main",
            Role::Simpler => "simpler",
            Role::Check => "check",
        }
    }

    fn from_key(k: &str) -> Option<Role> {
        [Role::Main, Role::Simpler, Role::Check]
            .into_iter()
            .find(|r| r.key() == k)
    }
}

/// One line of the checklist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub role: Role,
    /// The dialog's name, or what to check.
    pub text: String,
    /// The dialog's menu, as the history names a run (`"Statistics > ..."`);
    /// empty for a check with no dialog.
    pub menu: String,
    pub why: String,
    /// The date it was done, ticked by a run or by hand.
    pub done: Option<String>,
}

/// A change from the plan: a dialog run that is not in it, or a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub date: String,
    pub text: String,
}

/// The plan as kept in the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub answers: Answers,
    /// The data frame the plan was made on, if any.
    pub dataset: String,
    /// The date the plan was made.
    pub made: String,
    pub items: Vec<Item>,
    pub changes: Vec<Change>,
}

/// One line of text: no tabs, line breaks or comment ends, and bounded.
fn clean(s: &str) -> String {
    let one: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_TEXT)
        .collect();
    one.replace("-->", "->").trim().to_string()
}

impl Kept {
    /// Keeps `p`, made from `answers` on `dataset` (empty: none) on `date`.
    pub fn new(answers: &Answers, p: &Plan, dataset: &str, date: &str) -> Kept {
        let mut items = vec![step_item(Role::Main, &p.main)];
        if let Some(s) = &p.simpler {
            items.push(step_item(Role::Simpler, s));
        }
        for c in &p.checks {
            items.push(Item {
                role: Role::Check,
                text: clean(&c.text),
                menu: c
                    .step
                    .as_ref()
                    .map(|s| clean(s.spec.menu))
                    .unwrap_or_default(),
                why: String::new(),
                done: None,
            });
        }
        Kept {
            answers: answers.clone(),
            dataset: clean(dataset),
            made: clean(date),
            items,
            changes: Vec::new(),
        }
    }

    /// The plan the answers give now (for the question and the cautions).
    pub fn plan(&self) -> Plan {
        plan(&self.answers, None)
    }

    /// A dialog run without an error, from the history's menu name: ticks
    /// every item it does; a Statistics dialog in none of them is logged as
    /// a change, once. Whether anything changed comes back.
    pub fn ran(&mut self, menu: &str, date: &str) -> bool {
        let menu = clean(menu);
        if menu.is_empty() {
            return false;
        }
        let mut changed = false;
        let mut planned = false;
        for it in self.items.iter_mut().filter(|it| it.menu == menu) {
            planned = true;
            if it.done.is_none() {
                it.done = Some(clean(date));
                changed = true;
            }
        }
        if !planned && menu.starts_with("Statistics >") {
            let text = format!("Ran {menu}, which is not in the plan.");
            if !self.changes.iter().any(|c| c.text == text) {
                self.add_change(&text, date);
                changed = true;
            }
        }
        changed
    }

    /// Ticks or unticks item `i` by hand.
    pub fn set_done(&mut self, i: usize, done: bool, date: &str) {
        if let Some(it) = self.items.get_mut(i) {
            it.done = if done { Some(clean(date)) } else { None };
        }
    }

    /// Adds a note to the changes; an empty one is left out.
    pub fn add_change(&mut self, text: &str, date: &str) {
        let text = clean(text);
        if !text.is_empty() && self.changes.len() < MAX_CHANGES {
            self.changes.push(Change {
                date: clean(date),
                text,
            });
        }
    }

    pub fn done_count(&self) -> usize {
        self.items.iter().filter(|i| i.done.is_some()).count()
    }

    /// `plan.md`: the plan in Markdown, then the block RCraft reads back.
    pub fn to_markdown(&self) -> String {
        let p = self.plan();
        let mut s = String::from("# Analysis plan\n\n");
        s += &format!("**Question:** {}\n\n", p.question);
        s += &format!("Made with RCraft's Plan my analysis on {}", self.made);
        if !self.dataset.is_empty() {
            s += &format!(", on the data frame `{}`", self.dataset);
        }
        s += ". The boxes tick as the dialogs run.\n\n";
        s += "## Planned steps\n\n";
        for it in self.items.iter().filter(|i| i.role != Role::Check) {
            s += &checkbox(it);
        }
        s += "\n## Check first\n\n";
        for it in self.items.iter().filter(|i| i.role == Role::Check) {
            s += &checkbox(it);
        }
        if !p.cautions.is_empty() {
            s += "\n## Keep in mind\n\n";
            for c in &p.cautions {
                s += &format!("- {c}\n");
            }
        }
        s += "\n## Changes from the plan\n\n";
        if self.changes.is_empty() {
            s += "None so far.\n";
        }
        for c in &self.changes {
            s += &format!("- {}: {}\n", c.date, c.text);
        }
        s += &format!("\n{BLOCK_START}\n");
        s += &self.block();
        s += &format!("{BLOCK_END}\n");
        s
    }

    fn block(&self) -> String {
        let a = &self.answers;
        let mut s = String::new();
        let mut put = |k: &str, v: &str| s += &format!("{k}\t{}\n", clean(v));
        put("aim", aim_key(a.aim));
        put("outcome", outcome_key(a.outcome));
        put("design", design_key(a.design));
        put("groups", groups_key(a.groups));
        put("y", &a.y);
        put("event", &a.event);
        put("second", &a.second);
        put("group", &a.group);
        put("cluster", &a.cluster);
        put("time", &a.time);
        put("weights", &a.weights);
        put("size", &a.size.map(|n| n.to_string()).unwrap_or_default());
        put(
            "clusters",
            &a.clusters.map(|n| n.to_string()).unwrap_or_default(),
        );
        put("dataset", &self.dataset);
        put("made", &self.made);
        let others: Vec<String> = a.others.iter().map(|o| clean(o)).collect();
        s += &format!("others\t{}\n", others.join("\t"));
        for (col, words) in &a.words {
            s += &format!("word\t{}\t{}\n", clean(col), clean(words));
        }
        for it in &self.items {
            s += &format!(
                "item\t{}\t{}\t{}\t{}\t{}\n",
                it.role.key(),
                it.done.as_deref().unwrap_or("-"),
                if it.menu.is_empty() { "-" } else { &it.menu },
                clean(&it.text),
                clean(&it.why)
            );
        }
        for c in &self.changes {
            s += &format!("change\t{}\t{}\n", c.date, c.text);
        }
        s
    }

    /// Reads `plan.md` back from its block.
    pub fn parse(text: &str) -> Result<Kept, String> {
        if text.len() as u64 > MAX_BYTES {
            return Err("the plan file is too large to be an RCraft plan".into());
        }
        let start = text
            .find(BLOCK_START)
            .ok_or("this plan file has no RCraft plan block at its end")?;
        let rest = text.get(start + BLOCK_START.len()..).unwrap_or_default();
        let end = rest
            .find(BLOCK_END)
            .ok_or("the RCraft plan block is not closed")?;
        let block = rest.get(..end).unwrap_or_default();
        let mut a = Answers::default();
        let mut kept = Kept {
            answers: Answers::default(),
            dataset: String::new(),
            made: String::new(),
            items: Vec::new(),
            changes: Vec::new(),
        };
        let bad = |k: &str| format!("the plan block has an unknown {k}");
        for line in block.lines().filter(|l| !l.trim().is_empty()) {
            let mut f = line.split('\t');
            let key = f.next().unwrap_or_default().trim();
            let v = || {
                line.split_once('\t')
                    .map(|(_, v)| clean(v))
                    .unwrap_or_default()
            };
            match key {
                "aim" => a.aim = aim_from(&v()).ok_or_else(|| bad("aim"))?,
                "outcome" => a.outcome = outcome_from(&v()).ok_or_else(|| bad("outcome"))?,
                "design" => a.design = design_from(&v()).ok_or_else(|| bad("design"))?,
                "groups" => a.groups = groups_from(&v()).ok_or_else(|| bad("group count"))?,
                "y" => a.y = v(),
                "event" => a.event = v(),
                "second" => a.second = v(),
                "group" => a.group = v(),
                "cluster" => a.cluster = v(),
                "time" => a.time = v(),
                "weights" => a.weights = v(),
                "size" => a.size = v().parse().ok(),
                "clusters" => a.clusters = v().parse().ok(),
                "dataset" => kept.dataset = v(),
                "made" => kept.made = v(),
                "others" => {
                    a.others = f
                        .map(clean)
                        .filter(|o| !o.is_empty())
                        .take(MAX_ITEMS)
                        .collect()
                }
                "item" if kept.items.len() < MAX_ITEMS => {
                    let role = f
                        .next()
                        .and_then(Role::from_key)
                        .ok_or_else(|| bad("step"))?;
                    let done = f.next().map(clean).filter(|d| d != "-" && !d.is_empty());
                    let menu = f.next().map(clean).filter(|m| m != "-").unwrap_or_default();
                    let text = f.next().map(clean).unwrap_or_default();
                    let why = f.next().map(clean).unwrap_or_default();
                    kept.items.push(Item {
                        role,
                        text,
                        menu,
                        why,
                        done,
                    });
                }
                "word" if a.words.len() < MAX_ITEMS => {
                    let col = f.next().map(clean).unwrap_or_default();
                    let words = f.next().map(clean).unwrap_or_default();
                    if !col.is_empty() && !words.is_empty() {
                        a.words.push((col, words));
                    }
                }
                "change" if kept.changes.len() < MAX_CHANGES => {
                    let date = f.next().map(clean).unwrap_or_default();
                    let text = f.next().map(clean).unwrap_or_default();
                    if !text.is_empty() {
                        kept.changes.push(Change { date, text });
                    }
                }
                // a line from a later version, or past the bounds: left out
                _ => {}
            }
        }
        if kept.items.is_empty() {
            return Err("the plan block has no steps".into());
        }
        kept.answers = a;
        Ok(kept)
    }

    /// The text Add to report puts in the session's report: short paragraphs
    /// in the order the work goes, in plain sentences and the columns' plain
    /// words (the question and the data; the analysis; the checks and the
    /// fallback; what to keep in mind; the date).
    pub fn report_text(&self) -> String {
        let p = self.plan();
        let a = &self.answers;
        let mut paras: Vec<String> = Vec::new();

        // the question first, then how much data answers it
        let mut first = p.question.clone();
        if let Some(n) = a.size {
            first += &format!(" We will answer it with about {n} rows of data.");
        }
        paras.push(first);

        // the method in one plain line; the fine print is in the pre-registration
        let step = |r: Role| self.items.iter().find(|i| i.role == r);
        if let Some(m) = step(Role::Main) {
            let short = m.why.split(';').next().unwrap_or_default();
            paras.push(analysis_sentence(&m.text, short));
        }

        let (before, after) = self.check_words();
        let mut checks: Vec<String> = Vec::new();
        if !before.is_empty() {
            checks.push(format!("First, we will look at {}.", and_list(&before)));
        }
        if let Some(m) = step(Role::Simpler) {
            checks.push(format!(
                "If anything looks off, we will use {} instead.",
                a_name(&m.text)
            ));
        }
        if !after.is_empty() {
            checks.push(format!(
                "After the analysis, we will look at {}.",
                and_list(&after)
            ));
        }
        if !checks.is_empty() {
            paras.push(checks.join(" "));
        }

        if !p.cautions.is_empty() {
            let c: Vec<String> = p.cautions.iter().map(|c| full_stop(c)).collect();
            paras.push(c.join(" "));
        }

        let made = long_date(&self.made);
        if self.changes.is_empty() {
            paras.push(format!(
                "We wrote this plan on {made}, before the analysis, and have kept to it."
            ));
        } else {
            let changes: Vec<String> = self
                .changes
                .iter()
                .map(|c| lower_first(c.text.trim_end_matches('.')))
                .collect();
            paras.push(format!(
                "We wrote this plan on {made}, before the analysis. Since then, we {}.",
                changes.join("; ")
            ));
        }
        paras
            .iter()
            .map(|s| clean(s))
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// The checks in the report's words: those before the analysis, and
    /// those after it.
    fn check_words(&self) -> (Vec<String>, Vec<String>) {
        let mut before = Vec::new();
        let mut after = Vec::new();
        for it in self.items.iter().filter(|i| i.role == Role::Check) {
            let (is_after, words) = check_words(&it.text);
            if is_after {
                after.push(words);
            } else {
                before.push(words);
            }
        }
        (before, after)
    }

    /// Add text to report, opened with the plan in it.
    pub fn report_step(&self) -> Step {
        Step {
            spec: &crate::report::ADD_TEXT,
            why: String::new(),
            set: vec![
                ("title", Val::Text("Analysis plan".into())),
                ("text", Val::Text(self.report_text())),
            ],
            stata: None,
        }
    }

    /// The plan as a pre-registration, in Markdown: short sections in the
    /// order the work goes, written as plain sentences, the analysis as
    /// numbered steps, the parts only the user can write in italics, and the
    /// R at the end; `code` is the main step's R, when there is data to write
    /// it.
    pub fn preregistration(&self, date: &str, code: Option<&str>) -> String {
        let p = self.plan();
        let a = &self.answers;
        let mut s = format!("# Pre-registration\n\n## {}\n\n", p.question);
        let written = long_date(&clean(date));
        let made = long_date(&self.made);
        if written == made {
            s += &format!("Written with RCraft on {written}, before the analysis.");
        } else {
            s += &format!(
                "Written with RCraft on {written}, from the plan made on {made}, before the \
                 analysis."
            );
        }
        s += " The parts in italics are yours to write. Once the analysis starts, leave the \
              plan as it is and note any change at the end.\n\n";

        s += "### What we expect\n\n";
        s += "_What you expect to find, and why._\n\n";

        s += "### The data\n\n";
        let mut data = String::from("We will use ");
        if !self.dataset.is_empty() {
            data += &format!("the data frame `{}`, ", self.dataset);
        }
        data += &match a.size {
            Some(n) => format!("about {n} rows"),
            None => "_about how many_ rows".to_string(),
        };
        if let Some(c) = a.clusters {
            data += &format!(" from about {c} groups or people");
        }
        data += &format!(
            ", with each {}.",
            match a.design {
                Design::Once => "person or case measured once",
                Design::Repeated => "person measured more than once",
                Design::Grouped => "row belonging to a group, such as pupils in schools",
                Design::Survey => "row from a weighted survey sample",
                Design::Series => "row one point in time of a single series",
            }
        );
        s += &format!("{data} _Where the data comes from, and why this many rows is enough._\n\n");

        s += "### The variables\n\n";
        let mut vars: Vec<String> = Vec::new();
        if a.y.is_empty() {
            vars.push("_Name the outcome and the other variables._".into());
        } else {
            vars.push(format!(
                "The outcome is {}, {}.",
                said(a, &a.y),
                lower_first(a.outcome.label())
            ));
        }
        let mut put = |name: &str, what: &str| {
            if !name.is_empty() {
                vars.push(format!("{what} {}.", said(a, name)));
            }
        };
        put(&a.event, "Whether the event happened is in");
        put(&a.second, "The second measure is");
        put(
            &a.group,
            match a.aim {
                Aim::Compare | Aim::Describe => "The groups are set by",
                Aim::Cause => "The treatment is",
                _ => "The main predictor is",
            },
        );
        put(&a.cluster, "Each row belongs to a group or person given by");
        put(&a.time, "Time is measured by");
        put(&a.weights, "The sampling weights are in");
        if !a.others.is_empty() {
            let o: Vec<String> = a.others.iter().map(|n| said(a, n)).collect();
            vars.push(format!("We also take {} into account.", and_list(&o)));
        }
        s += &format!("{}\n\n", vars.join(" "));

        s += "### The analysis, step by step\n\n";
        let checks: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| i.role == Role::Check)
            .collect();
        let (after, before): (Vec<&&Item>, Vec<&&Item>) =
            checks.iter().partition(|i| check_words(&i.text).0);
        let mut steps: Vec<String> = Vec::new();
        for it in &before {
            steps.push(full_stop(&it.text));
        }
        let checked = steps.len();
        for it in self.items.iter().filter(|i| i.role == Role::Main) {
            let mut t = format!(
                "Run {} ({}). {}",
                a_name(&it.text),
                it.menu,
                why_sentence(&it.text, &it.why)
            );
            if code.is_some() {
                t += " Its R is at the end.";
            }
            steps.push(t.trim().to_string());
        }
        for it in self.items.iter().filter(|i| i.role == Role::Simpler) {
            let which = match checked {
                0 => "the data looks wrong".to_string(),
                1 => "step 1 shows a problem".to_string(),
                n => format!("steps 1 to {n} show a problem"),
            };
            steps.push(
                format!(
                    "If {which}, run {} instead ({}). {}",
                    a_name(&it.text),
                    it.menu,
                    why_sentence(&it.text, &it.why)
                )
                .trim()
                .to_string(),
            );
        }
        for it in &after {
            steps.push(full_stop(&it.text));
        }
        for (n, t) in steps.iter().enumerate() {
            s += &format!("{}. {t}\n", n + 1);
        }

        s += "\n### Limits\n\n";
        if p.cautions.is_empty() {
            s += "_Anything that could weaken the answer._\n";
        } else {
            let c: Vec<String> = p.cautions.iter().map(|c| full_stop(c)).collect();
            s += &format!("{}\n", c.join(" "));
        }

        s += "\n### Changes from the plan\n\n";
        if self.changes.is_empty() {
            s += "None so far.\n";
        }
        for c in &self.changes {
            s += &format!("- {}: {}\n", long_date(&c.date), full_stop(&c.text));
        }

        if let Some(code) = code {
            s += "\n### The R code\n\n";
            s += "The main analysis, as RCraft runs it:\n\n";
            s += &format!("```r\n{}\n```\n", code.trim_end());
        }
        s
    }
}

fn step_item(role: Role, s: &Step) -> Item {
    Item {
        role,
        text: clean(s.spec.entry),
        menu: clean(s.spec.menu),
        why: clean(&s.why),
        done: None,
    }
}

fn checkbox(it: &Item) -> String {
    let tick = if it.done.is_some() { "x" } else { " " };
    let label = match it.role {
        Role::Main => "Suggested: ",
        Role::Simpler => "Simpler, or if the checks fail: ",
        Role::Check => "",
    };
    let mut s = format!("- [{tick}] {label}{}", it.text);
    if !it.menu.is_empty() && it.role != Role::Check {
        s += &format!(" ({})", it.menu);
    }
    if let Some(d) = &it.done {
        s += &format!(", done {d}");
    }
    s += "\n";
    if !it.why.is_empty() {
        s += &format!("  {}\n", it.why);
    }
    s
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// `s` ending in a full stop (or the question mark it has).
fn full_stop(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() || t.ends_with(['.', '?', '!']) {
        t.to_string()
    } else {
        format!("{t}.")
    }
}

/// "2026-12-11" as "December 11, 2026"; anything else as it is.
fn long_date(d: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let parts: Vec<&str> = d.trim().split('-').collect();
    if let [y, m, day] = parts.as_slice() {
        let month = m
            .parse::<usize>()
            .ok()
            .and_then(|m| MONTHS.get(m.wrapping_sub(1)));
        if let (Some(month), Ok(day), true) = (month, day.parse::<u32>(), y.len() == 4) {
            return format!("{month} {day}, {y}");
        }
    }
    d.trim().to_string()
}

/// Names that keep their capital in the middle of a sentence.
const PROPER: &[&str] = &[
    "Mann",
    "Kruskal",
    "Wilcoxon",
    "Fisher",
    "Fisher's",
    "Poisson",
    "Cox",
    "Kaplan",
    "Welch",
    "Welch's",
    "Levene's",
    "McNemar's",
    "Friedman",
    "Spearman",
    "Pearson",
    "Heckman",
    "Cronbach's",
    "Bayesian",
    "ARIMA",
    "ANOVA",
    "OLS",
];

/// A method's name inside a sentence: "a two-sample t-test", "an ordinal
/// model", "a Mann-Whitney test", "treatment effects".
fn a_name(entry: &str) -> String {
    let entry = entry.trim();
    let first = entry.split([' ', '-']).next().unwrap_or("");
    let keep = PROPER.contains(&first) || first.chars().skip(1).any(char::is_uppercase);
    let words = if keep {
        entry.to_string()
    } else {
        lower_first(entry)
    };
    let last = words.rsplit(' ').next().unwrap_or("");
    if last.ends_with('s') && !last.ends_with("ss") && !last.ends_with("sis") {
        return words; // a plural: no article
    }
    let low = words.to_lowercase();
    let vowel = low.starts_with(['a', 'e', 'i', 'o', 'u']);
    let an = vowel && !low.starts_with("one") && !low.starts_with("uni");
    format!("{} {words}", if an { "an" } else { "a" })
}

/// Why a method, without its name said again at the start ("A logistic
/// model: how each ..." gives "how each ..."); `None` when it does not start
/// with the name.
fn why_after_name<'a>(entry: &str, why: &'a str) -> Option<&'a str> {
    let (head, rest) = why.split_once(": ")?;
    let head = head.trim().to_lowercase();
    let head = head
        .strip_prefix("a ")
        .or_else(|| head.strip_prefix("an "))
        .or_else(|| head.strip_prefix("the "))
        .unwrap_or(&head);
    (head == entry.trim().to_lowercase()).then_some(rest)
}

/// "We plan to use a two-sample t-test. The t-test compares two means ..."
fn analysis_sentence(entry: &str, why: &str) -> String {
    let name = a_name(entry);
    let why = why.trim();
    match why_after_name(entry, why) {
        Some(rest) => {
            let rest = rest.trim();
            let lead = ["how ", "what ", "whether ", "which "];
            if lead.iter().any(|w| rest.starts_with(w)) {
                full_stop(&format!("We plan to use {name}, which shows {rest}"))
            } else {
                format!("We plan to use {name}. {}", upper_first(&full_stop(rest)))
            }
        }
        None if why.is_empty() => format!("We plan to use {name}."),
        None => format!("We plan to use {name}. {}", full_stop(why)),
    }
}

/// A column for the variables list: its plain words with the column after
/// them ("tooth length (`len`)"), or the column alone.
fn said(a: &Answers, name: &str) -> String {
    let words = a.say(name);
    if words == name {
        format!("`{}`", clean(name))
    } else {
        format!("{} (`{}`)", clean(words), clean(name))
    }
}

/// Why a method, as a sentence of its own: "It shows how each predictor
/// changes the odds of a yes." when the why starts with the method's name.
fn why_sentence(entry: &str, why: &str) -> String {
    let why = why.trim();
    match why_after_name(entry, why) {
        Some(rest) => {
            let rest = rest.trim();
            let lead = ["how ", "what ", "whether ", "which "];
            if lead.iter().any(|w| rest.starts_with(w)) {
                full_stop(&format!("It shows {rest}"))
            } else {
                upper_first(&full_stop(rest))
            }
        }
        None => upper_first(&full_stop(why)),
    }
}

/// How a check reads in the report: whether it comes after the analysis,
/// and its words ("missing values", "a box plot for each group").
fn check_words(text: &str) -> (bool, String) {
    const WORDS: &[(&str, bool, &str)] = &[
        ("Look for missing values", false, "missing values"),
        ("Summary statistics", false, "the summary statistics"),
        (
            "Read the summary statistics",
            false,
            "the summary statistics",
        ),
        ("Draw a histogram", false, "a histogram of the outcome"),
        ("Draw a box plot", false, "a box plot for each group"),
        (
            "Check that the groups spread",
            false,
            "whether the groups spread out about the same",
        ),
        (
            "Check that treated and untreated",
            false,
            "whether treated and untreated rows are alike on the other columns",
        ),
        ("Run a unit-root test", false, "a unit-root test"),
        (
            "Look at the autocorrelations",
            false,
            "the autocorrelations",
        ),
        (
            "After the model, check how alike",
            true,
            "how alike the rows of one group are",
        ),
        (
            "After the model, look at the diagnostic",
            true,
            "the diagnostic plots",
        ),
        ("Draw it: a histogram", false, "a histogram of the outcome"),
        ("A box plot by group", false, "a box plot for each group"),
        (
            "Draw a box plot by group",
            false,
            "a box plot for each group",
        ),
        ("Draw the survival curves", false, "the survival curves"),
        (
            "Are the groups' spreads alike",
            false,
            "whether the groups spread alike (Levene's test)",
        ),
        (
            "Do treated and untreated rows overlap",
            false,
            "whether treated and untreated rows overlap on the other columns",
        ),
        ("Plot the series", false, "a plot of the series"),
        ("Unit-root test", false, "a unit-root test"),
        ("Autocorrelations", false, "the autocorrelations"),
        (
            "After the model: Objects > Model > Intraclass correlation",
            true,
            "how alike the rows of one group are",
        ),
        (
            "After the model: Objects > Model > Diagnostic plots",
            true,
            "the diagnostic plots",
        ),
    ];
    let t = text.trim();
    if let Some((_, after, words)) = WORDS.iter().find(|(start, ..)| t.starts_with(start)) {
        return (*after, (*words).to_string());
    }
    let after = t.starts_with("After the model");
    let t = t.trim_start_matches("After the model:").trim();
    let head = t
        .split(':')
        .next()
        .unwrap_or(t)
        .trim_end_matches(['.', '?']);
    (after, lower_first(head.trim()))
}

fn aim_key(a: Aim) -> &'static str {
    match a {
        Aim::Describe => "describe",
        Aim::Compare => "compare",
        Aim::Relate => "relate",
        Aim::Cause => "cause",
        Aim::Time => "time",
    }
}

fn aim_from(k: &str) -> Option<Aim> {
    Aim::ALL.into_iter().find(|a| aim_key(*a) == k)
}

fn outcome_key(o: Outcome) -> &'static str {
    match o {
        Outcome::Number => "number",
        Outcome::YesNo => "yesno",
        Outcome::Categories => "categories",
        Outcome::Ordered => "ordered",
        Outcome::Count => "count",
        Outcome::Event => "event",
    }
}

fn outcome_from(k: &str) -> Option<Outcome> {
    Outcome::ALL.into_iter().find(|o| outcome_key(*o) == k)
}

fn design_key(d: Design) -> &'static str {
    match d {
        Design::Once => "once",
        Design::Repeated => "repeated",
        Design::Grouped => "grouped",
        Design::Survey => "survey",
        Design::Series => "series",
    }
}

fn design_from(k: &str) -> Option<Design> {
    Design::ALL.into_iter().find(|d| design_key(*d) == k)
}

fn groups_key(g: Groups) -> &'static str {
    match g {
        Groups::Two => "two",
        Groups::More => "more",
    }
}

fn groups_from(k: &str) -> Option<Groups> {
    [Groups::Two, Groups::More]
        .into_iter()
        .find(|g| groups_key(*g) == k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answers() -> Answers {
        Answers {
            aim: Aim::Compare,
            outcome: Outcome::Number,
            design: Design::Once,
            groups: Groups::Two,
            y: "score".into(),
            group: "tutoring".into(),
            others: vec!["gpa".into(), "age group".into()],
            size: Some(180),
            words: vec![
                ("score".into(), "test score".into()),
                ("gpa".into(), "grade point average".into()),
            ],
            ..Answers::default()
        }
    }

    fn kept() -> Kept {
        let a = answers();
        Kept::new(&a, &plan(&a, None), "students", "2026-12-06")
    }

    #[test]
    fn a_kept_plan_reads_back_as_it_was() {
        let mut k = kept();
        k.set_done(0, true, "2026-12-07");
        k.add_change("Dropped two rows typed in error", "2026-12-07");
        let text = k.to_markdown();
        assert!(text.starts_with("# Analysis plan"));
        assert!(text.contains("- [x] Suggested: "));
        assert!(text.contains("## Changes from the plan"));
        let back = Kept::parse(&text);
        assert_eq!(back.as_ref(), Ok(&k));
        // every answer kind survives
        for aim in Aim::ALL {
            for outcome in Outcome::ALL {
                for design in Design::ALL {
                    for groups in [Groups::Two, Groups::More] {
                        let a = Answers {
                            aim,
                            outcome,
                            design,
                            groups,
                            ..answers()
                        };
                        let k = Kept::new(&a, &plan(&a, None), "", "2026-12-06");
                        assert_eq!(Kept::parse(&k.to_markdown()), Ok(k));
                    }
                }
            }
        }
    }

    #[test]
    fn runs_tick_the_checklist_and_others_are_logged_once() {
        let mut k = kept();
        let main = k.items[0].menu.clone();
        assert!(k.ran(&main, "2026-12-07"));
        assert_eq!(k.items[0].done.as_deref(), Some("2026-12-07"));
        // done once: a second run changes nothing
        assert!(!k.ran(&main, "2026-12-08"));
        assert_eq!(k.items[0].done.as_deref(), Some("2026-12-07"));
        // a Statistics dialog not in the plan is a change, logged once
        assert!(k.ran(
            "Statistics > Generalized models > Poisson model",
            "2026-12-08"
        ));
        assert!(!k.ran(
            "Statistics > Generalized models > Poisson model",
            "2026-12-09"
        ));
        assert_eq!(k.changes.len(), 1);
        assert!(k.changes[0].text.contains("not in the plan"));
        // data steps and graphs are not changes from the plan
        assert!(!k.ran("Data > Sort rows", "2026-12-08"));
        assert!(!k.ran("", "2026-12-08"));
        assert_eq!(k.changes.len(), 1);
        k.set_done(0, false, "");
        assert_eq!(k.items[0].done, None);
        k.set_done(999, true, "2026-12-08");
    }

    #[test]
    fn the_report_text_and_the_preregistration_say_the_plan() {
        let mut k = kept();
        let r = k.report_text();
        let paras: Vec<&str> = r.split("\n\n").collect();
        // the question and the data; the method; the checks; the date
        assert_eq!(paras.len(), 4, "{r}");
        assert_eq!(
            paras[0],
            "Does test score differ by tutoring? We will answer it with about 180 rows of data."
        );
        assert_eq!(
            paras[1],
            "We plan to use a two-sample t-test. The t-test compares two means."
        );
        assert!(
            paras[2].starts_with("First, we will look at missing values"),
            "{r}"
        );
        assert!(
            paras[2].contains("we will use a Mann-Whitney test instead"),
            "{r}"
        );
        assert!(
            paras[3].contains("on December 6, 2026, before the analysis"),
            "{r}"
        );
        // no labels, menu paths or R names in the report
        for bad in [" > ", "Question:", "students", "score`"] {
            assert!(!r.contains(bad), "{bad}: {r}");
        }
        k.add_change("Used the log of score", "2026-12-07");
        assert!(k
            .report_text()
            .contains("Since then, we used the log of score."));
        let step = k.report_step();
        assert_eq!(step.spec.entry, "Add text to report");
        assert!(step
            .set
            .iter()
            .any(|(id, v)| *id == "text" && *v == Val::Text(k.report_text())));
        let pre = k.preregistration("2026-12-08", Some("t.test(score ~ tutoring, data = d)"));
        let heads = [
            "# Pre-registration\n\n## Does test score differ by tutoring?",
            "### What we expect",
            "### The data",
            "### The variables",
            "### The analysis, step by step",
            "### Limits",
            "### Changes from the plan",
            "### The R code",
        ];
        // in this order, the R last
        let mut at = 0;
        for h in heads {
            let i = pre[at..].find(h).map(|i| i + at);
            assert!(i.is_some(), "{h}\n{pre}");
            at = i.unwrap_or(at);
        }
        assert!(pre.ends_with("```r\nt.test(score ~ tutoring, data = d)\n```\n"));
        // the steps in the order the work goes: checks, main, fallback
        let check = pre.find("1. Look for missing values");
        let main = pre.find(". Run a two-sample t-test (Statistics > ");
        let fallback =
            pre.find(". If steps 1 to 3 show a problem, run a Mann-Whitney test instead (");
        assert!(
            check.is_some() && main.is_some() && fallback.is_some(),
            "{pre}"
        );
        assert!(check < main && main < fallback);
        assert!(
            pre.contains("The outcome is test score (`score`), a number."),
            "{pre}"
        );
        assert!(pre.contains("The groups are set by `tutoring`."), "{pre}");
        assert!(
            pre.contains("We also take grade point average (`gpa`) and `age group` into account.")
        );
        assert!(pre.contains("We will use the data frame `students`, about 180 rows"));
        assert!(pre.contains("- December 7, 2026: Used the log of score."));
        assert!(pre.contains("from the plan made on December 6, 2026"));
        // no "Label:" lines in bold, and American spelling
        assert!(!pre.contains("**"), "{pre}");
        assert!(!pre.contains("analysed") && !pre.contains("modelled"));
        // no R when there is no data to write it
        assert!(!k
            .preregistration("2026-12-08", None)
            .contains("### The R code"));
    }

    #[test]
    fn words_come_from_labels_and_leave_with_their_column() {
        let mut a = answers();
        a.words.clear();
        let labels = vec![
            ("score".to_string(), "Test score".to_string()),
            ("unused".to_string(), "Not chosen".to_string()),
        ];
        a.words_from(&labels);
        assert_eq!(
            a.words,
            vec![("score".to_string(), "Test score".to_string())]
        );
        assert_eq!(a.say("score"), "Test score");
        assert_eq!(a.say("tutoring"), "tutoring");
        // typed words win over the label, and an empty box says the name
        a.words = vec![("score".into(), "  ".into())];
        a.words_from(&labels);
        assert_eq!(a.say("score"), "score");
        a.y = "other".into();
        a.words_from(&[]);
        assert!(a.words.is_empty());
    }

    #[test]
    fn method_names_read_well_in_a_sentence() {
        assert_eq!(a_name("Two-sample t-test"), "a two-sample t-test");
        assert_eq!(a_name("Mann-Whitney test"), "a Mann-Whitney test");
        assert_eq!(a_name("Ordinal model"), "an ordinal model");
        assert_eq!(a_name("One-way ANOVA"), "a one-way ANOVA");
        assert_eq!(a_name("Treatment effects"), "treatment effects");
        assert_eq!(a_name("Kruskal-Wallis test"), "a Kruskal-Wallis test");
        assert_eq!(
            analysis_sentence(
                "Logistic model",
                "A logistic model: how each predictor changes the odds of a yes."
            ),
            "We plan to use a logistic model, which shows how each predictor changes the odds \
             of a yes."
        );
        assert_eq!(
            why_sentence(
                "Logistic model",
                "A logistic model: how each predictor changes the odds of a yes."
            ),
            "It shows how each predictor changes the odds of a yes."
        );
        assert_eq!(long_date("2026-12-11"), "December 11, 2026");
        assert_eq!(long_date("someday"), "someday");
        assert_eq!(long_date("2026-13-01"), "2026-13-01");
        assert_eq!(
            check_words("After the model, look at the diagnostic plots (Objects > Model)"),
            (true, "the diagnostic plots".to_string())
        );
        // a plan kept before the checks were reworded still reads
        assert_eq!(
            check_words("After the model: Objects > Model > Diagnostic plots, residuals"),
            (true, "the diagnostic plots".to_string())
        );
        assert_eq!(
            check_words("Something new: more"),
            (false, "something new".to_string())
        );
    }

    #[test]
    fn a_damaged_or_hostile_file_is_refused_or_bounded() {
        assert!(Kept::parse("").is_err());
        assert!(Kept::parse("# Analysis plan\n").is_err());
        assert!(Kept::parse(&format!("{BLOCK_START}\naim\tcompare\n")).is_err());
        assert!(Kept::parse(&format!("{BLOCK_START}\naim\tcompare\n-->")).is_err());
        assert!(Kept::parse(&format!(
            "{BLOCK_START}\naim\tnope\nitem\tmain\t-\t-\tx\t\n-->"
        ))
        .is_err());
        assert!(Kept::parse(&"x".repeat(MAX_BYTES as usize + 1)).is_err());
        let many: String = (0..1000)
            .map(|i| format!("item\tcheck\t-\t-\tlook {i}\t\nchange\td\tnote {i}\n"))
            .collect();
        let k = Kept::parse(&format!("{BLOCK_START}\n{many}-->"));
        assert!(k.as_ref().is_ok_and(|k| k.items.len() == MAX_ITEMS));
        // notes with tabs, line breaks and comment ends stay one line
        let mut k = kept();
        k.add_change("a\tb\nc --> d 💥", "2026-12-06");
        k.add_change("   ", "2026-12-06");
        assert_eq!(k.changes.len(), 1);
        let back = Kept::parse(&k.to_markdown());
        assert_eq!(back.map(|b| b.changes), Ok(k.changes.clone()));
        let long = "y".repeat(10_000);
        k.add_change(&long, "2026-12-06");
        assert!(k.changes.last().is_some_and(|c| c.text.len() == MAX_TEXT));
    }
}
