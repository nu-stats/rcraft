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

use crate::plan::{plan, Aim, Answers, Design, Groups, Outcome, Plan, Step, Val};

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

    /// The paragraph Add to report puts in the session's report.
    pub fn report_text(&self) -> String {
        let p = self.plan();
        let mut s = format!("Question: {}", p.question);
        let step = |r: Role| self.items.iter().find(|i| i.role == r);
        if let Some(m) = step(Role::Main) {
            s += &format!(" Planned analysis: {}", m.text);
            if !m.why.is_empty() {
                s += &format!(" ({})", lower_first(m.why.trim_end_matches('.')));
            }
            s += ".";
        }
        if let Some(m) = step(Role::Simpler) {
            s += &format!(" If its checks fail: {}.", m.text);
        }
        let checks: Vec<&str> = self
            .items
            .iter()
            .filter(|i| i.role == Role::Check)
            .map(|i| i.text.trim_end_matches(['.', '?']))
            .collect();
        if !checks.is_empty() {
            s += &format!(" Checked first: {}.", checks.join("; "));
        }
        s += &format!(" The plan was made on {}", self.made);
        if self.changes.is_empty() {
            s += ", and the analysis has not changed from it.";
        } else {
            s += &format!(
                "; changes since: {}.",
                self.changes
                    .iter()
                    .map(|c| c.text.trim_end_matches('.'))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
        clean(&s)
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

    /// The plan as a pre-registration, in Markdown, under RCraft's own
    /// headings; `code` is the main step's R, when there is data to write it.
    pub fn preregistration(&self, date: &str, code: Option<&str>) -> String {
        let p = self.plan();
        let a = &self.answers;
        let mut s = format!("# Pre-registration: {}\n\n", p.question);
        s += &format!(
            "Written on {} with RCraft, from the plan made on {}, before the analysis. \
             Leave the sections below as they are once the data is analysed; record any \
             change under section 8.\n\n",
            clean(date),
            self.made
        );
        s += "## 1. The question and what you expect\n\n";
        s += &format!("{}\n\n", p.question);
        s += "Expected result: _write what you expect to find, and why._\n\n";
        s += "## 2. The data\n\n";
        s += &format!("How it was collected: {}.", lower_first(a.design.label()));
        if !self.dataset.is_empty() {
            s += &format!(" Data frame: `{}`.", self.dataset);
        }
        s += "\n\nWhere it comes from: _the source, and for data still to be collected, how and when._\n\n";
        s += "## 3. The variables\n\n";
        let roles = [
            ("Outcome", a.y.as_str(), a.outcome.label()),
            ("Event (1 when it happened)", a.event.as_str(), ""),
            ("Second measure", a.second.as_str(), ""),
            ("Group, treatment or main predictor", a.group.as_str(), ""),
            (
                "Person or group each row belongs to",
                a.cluster.as_str(),
                "",
            ),
            ("Time", a.time.as_str(), ""),
            ("Sampling weights", a.weights.as_str(), ""),
        ];
        for (role, name, kind) in roles {
            if !name.is_empty() {
                let kind = if kind.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", lower_first(kind))
                };
                s += &format!("- {role}: `{}`{kind}\n", clean(name));
            }
        }
        if !a.others.is_empty() {
            let o: Vec<String> = a.others.iter().map(|n| format!("`{}`", clean(n))).collect();
            s += &format!("- Also taken into account: {}\n", o.join(", "));
        }
        if a.y.is_empty() {
            s += "- _Name the outcome and the other variables._\n";
        }
        s += "\n## 4. The planned analysis\n\n";
        for it in self.items.iter().filter(|i| i.role == Role::Main) {
            s += &format!("{} ({}). {}\n\n", it.text, it.menu, it.why);
        }
        if let Some(code) = code {
            s += &format!("The R it runs:\n\n```r\n{}\n```\n\n", code.trim_end());
        }
        s += "## 5. Checks, and what happens if they fail\n\n";
        for it in self.items.iter().filter(|i| i.role == Role::Check) {
            s += &format!("- {}\n", it.text);
        }
        for it in self.items.iter().filter(|i| i.role == Role::Simpler) {
            s += &format!(
                "\nIf the checks fail: {} ({}). {}\n",
                it.text, it.menu, it.why
            );
        }
        s += "\n## 6. How many\n\n";
        match a.size {
            Some(n) => s += &format!("About {n} rows"),
            None => s += "_About how many rows_",
        }
        if let Some(c) = a.clusters {
            s += &format!(", in about {c} groups or people");
        }
        s += ". _Say why this is enough, or how the number was chosen._\n\n";
        s += "## 7. Limits to keep in mind\n\n";
        if p.cautions.is_empty() {
            s += "_None from the plan; add your own._\n";
        }
        for c in &p.cautions {
            s += &format!("- {c}\n");
        }
        s += "\n## 8. Changes from the plan\n\n";
        if self.changes.is_empty() {
            s += "None so far.\n";
        }
        for c in &self.changes {
            s += &format!("- {}: {}\n", c.date, c.text);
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
        assert!(r.starts_with("Question: Does score differ"), "{r}");
        assert!(r.contains("Planned analysis: "));
        assert!(r.contains("has not changed"));
        assert!(!r.contains('\n'));
        k.add_change("Used the log of score", "2026-12-07");
        assert!(k
            .report_text()
            .contains("changes since: Used the log of score"));
        let step = k.report_step();
        assert_eq!(step.spec.entry, "Add text to report");
        assert!(step
            .set
            .iter()
            .any(|(id, v)| *id == "text" && *v == Val::Text(k.report_text())));
        let pre = k.preregistration("2026-12-08", Some("t.test(score ~ tutoring, data = d)"));
        for h in [
            "# Pre-registration: ",
            "## 1. The question and what you expect",
            "## 2. The data",
            "## 3. The variables",
            "## 4. The planned analysis",
            "## 5. Checks, and what happens if they fail",
            "## 6. How many",
            "## 7. Limits to keep in mind",
            "## 8. Changes from the plan",
        ] {
            assert!(pre.contains(h), "{h}");
        }
        assert!(pre.contains("```r\nt.test(score ~ tutoring, data = d)\n```"));
        assert!(pre.contains("`age group`"));
        assert!(pre.contains("About 180 rows"));
        assert!(pre.contains("Used the log of score"));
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
