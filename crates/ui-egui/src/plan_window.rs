//! Statistics > Plan my analysis (P8.6a): the questions, then the written
//! plan from `catalog::plan`. The window only draws; the rules, the R and the
//! Stata lines come from the catalog. "Open dialog" hands a step back to the
//! app, which opens that dialog with the plan's values filled in.
//!
//! The plan kept in the project (P8.6c): "Keep this plan" hands a
//! `plan_file::Kept` to the app, which writes `plan.md`; once kept, the plan
//! page shows the checklist (ticked by runs or by hand), the changes from the
//! plan with a box for a note, Add to report and the pre-registration export.

use eframe::egui::{self, RichText};
use rcraft_catalog::plan::{self, Aim, Answers, Design, Field, Groups, Outcome, Plan, Step};
use rcraft_catalog::plan_file::{Kept, Role};
use rcraft_catalog::practice::{self, Practice};
use rcraft_rcodegen::dialog::{Context, Style};

/// The data the plan may use: the data frame's columns and its row count.
pub struct PlanData<'a> {
    pub ctx: &'a Context,
    pub rows: usize,
    /// The columns' labels in the data (column, label), for their plain words.
    pub labels: Vec<(String, String)>,
    /// The data itself, when it has come over: what a column holds (a
    /// treatment of 0 and 1, a number with many values) shapes the plan.
    pub table: Option<&'a rcraft_rdata::Table>,
}

/// What the data holds in these columns: how many different values (up to a
/// cap), and whether only 0 and 1. Numbers and TRUE/FALSE only.
fn seen_in(table: &rcraft_rdata::Table, names: &[&str]) -> Vec<plan::Seen> {
    use rcraft_rdata::Data;
    const CAP: usize = 1000;
    let mut out = Vec::new();
    for name in names.iter().filter(|n| !n.is_empty()) {
        let Some(c) = table.columns.iter().find(|c| c.name == *name) else {
            continue;
        };
        let mut vals: Vec<f64> = match &c.data {
            Data::Int(v) => v
                .iter()
                .filter(|&&x| x != rcraft_rdata::INT_NA)
                .map(|&x| f64::from(x))
                .collect(),
            Data::Double(v) => v
                .iter()
                .copied()
                .filter(|x| !rcraft_rdata::is_na(*x) && !x.is_nan())
                .collect(),
            Data::Logical(_) => vec![0.0, 1.0],
            _ => continue,
        };
        vals.sort_by(f64::total_cmp);
        vals.dedup();
        out.push(plan::Seen {
            name: (*name).to_string(),
            distinct: vals.len().min(CAP),
            zero_one: vals
                .iter()
                .all(|x| x.abs() < 1e-12 || (x - 1.0).abs() < 1e-12),
        });
    }
    out
}

/// What the window asks the app to do.
#[derive(Debug)]
pub enum PlanOut {
    /// Open this step's dialog with its values.
    Open(Step),
    /// No data yet? Find data.
    FindData,
    /// Keep this plan: write it as `plan.md`.
    Keep(Box<Kept>),
    /// The kept plan changed (a tick or a note): write it again.
    Changed,
    /// Export the kept plan as a pre-registration.
    Export,
    /// Open the practice data dialog with this example chosen.
    Practice(&'static Practice),
}

#[derive(Default)]
pub struct PlanWindow {
    open: bool,
    answers: Answers,
    size: String,
    clusters: String,
    /// The plan made, shown instead of the questions.
    plan: Option<Plan>,
    /// The answers the shown plan was made from.
    made: Option<Answers>,
    /// The data frame the row count was last filled in from.
    filled_from: Option<String>,
    /// The plan kept in the project, and where.
    kept: Option<Kept>,
    kept_where: String,
    /// The note being typed for the changes from the plan.
    note: String,
    /// Practice data opened from the plan: once its data frame is shown,
    /// the plan is made again on it.
    practice: Option<&'static Practice>,
    /// The plan on screen was made on practice data.
    on_practice: bool,
    out: Vec<PlanOut>,
}

impl PlanWindow {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// What the window asked for since the last call.
    pub fn take(&mut self) -> Vec<PlanOut> {
        std::mem::take(&mut self.out)
    }

    pub fn kept(&self) -> Option<&Kept> {
        self.kept.as_ref()
    }

    pub fn kept_mut(&mut self) -> Option<&mut Kept> {
        self.kept.as_mut()
    }

    /// The plan kept at `place` (shown to the user): its answers come back
    /// into the questions and its plan is shown.
    pub fn set_kept(&mut self, kept: Kept, place: &str) {
        self.answers = kept.answers.clone();
        self.size = kept.answers.size.map(|n| n.to_string()).unwrap_or_default();
        self.clusters = kept
            .answers
            .clusters
            .map(|n| n.to_string())
            .unwrap_or_default();
        if !kept.dataset.is_empty() {
            self.filled_from = Some(kept.dataset.clone());
        }
        self.plan = Some(plan::plan(&kept.answers, None));
        self.made = Some(kept.answers.clone());
        self.kept = Some(kept);
        self.kept_where = place.to_string();
    }

    /// Forgets the kept plan (another project was opened).
    pub fn clear_kept(&mut self) {
        self.kept = None;
        self.kept_where.clear();
    }

    #[cfg(test)]
    pub fn answers_mut(&mut self) -> &mut Answers {
        &mut self.answers
    }

    #[cfg(test)]
    pub fn push(&mut self, o: PlanOut) {
        self.out.push(o);
    }

    #[cfg(test)]
    pub fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    #[cfg(test)]
    pub fn made(&self) -> Option<&Answers> {
        self.made.as_ref()
    }

    #[cfg(test)]
    pub fn is_on_practice(&self) -> bool {
        self.on_practice
    }

    /// Try it under Practice first: asks the app for the practice data dialog, and waits
    /// for its data frame to make the plan on it.
    pub fn ask_practice(&mut self, ex: &'static Practice) {
        self.practice = Some(ex);
        self.out.push(PlanOut::Practice(ex));
    }

    /// The plan shown, kept as it is now (Keep this plan).
    pub fn keep_now(&self, dataset: &str, today: &str) -> Option<Kept> {
        match (&self.plan, &self.made) {
            (Some(p), Some(a)) => Some(Kept::new(a, p, dataset, today)),
            _ => None,
        }
    }

    /// Practice data asked for from the plan has come in as the data shown:
    /// its answers go into the questions and the plan is made on it.
    pub fn practice_arrived(&mut self, d: &PlanData) {
        let Some(p) = self.practice else {
            return;
        };
        if d.ctx.dataset != p.frame {
            return;
        }
        self.practice = None;
        let a = p.plan_answers();
        self.size = d.rows.to_string();
        self.clusters = a.clusters.map(|n| n.to_string()).unwrap_or_default();
        self.answers = a;
        self.make(Some(d));
        self.on_practice = true;
    }

    /// Makes the plan from the answers (also the Make my plan button).
    pub fn make(&mut self, data: Option<&PlanData>) {
        self.on_practice = false;
        let mut a = self.answers.clone();
        a.size = self.size.trim().parse().ok();
        a.clusters = self.clusters.trim().parse().ok();
        // a column asked for no longer is (the aim changed): leave it out
        let fields = a.fields();
        let keep = |f: Field, s: &mut String| {
            if !fields.contains(&f) {
                s.clear();
            }
        };
        keep(Field::Event, &mut a.event);
        keep(Field::Second, &mut a.second);
        keep(Field::Group, &mut a.group);
        keep(Field::Cluster, &mut a.cluster);
        keep(Field::Time, &mut a.time);
        keep(Field::Weights, &mut a.weights);
        if !fields.contains(&Field::Others) {
            a.others.clear();
        }
        a.words_from(data.map_or(&[][..], |d| d.labels.as_slice()));
        let seen = data
            .and_then(|d| d.table)
            .map(|t| seen_in(t, &[&a.group]))
            .unwrap_or_default();
        self.plan = Some(plan::plan_seen(&a, data.map(|d| d.ctx), &seen));
        self.made = Some(a);
    }

    /// Draws the window; what it asks for waits in `take`.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        data: Option<PlanData>,
        style: Style,
        stata: bool,
        today: &str,
    ) {
        if !self.open {
            return;
        }
        if let Some(d) = &data {
            if self.filled_from.as_deref() != Some(d.ctx.dataset.as_str()) {
                self.filled_from = Some(d.ctx.dataset.clone());
                self.size = d.rows.to_string();
            }
            self.practice_arrived(d);
        }
        let mut open = true;
        egui::Window::new("Plan my analysis")
            .open(&mut open)
            .default_width(640.0)
            .default_height(820.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.plan.is_some() {
                        self.plan_page(ui, data.as_ref(), style, stata, today);
                    } else {
                        self.questions(ui, data.as_ref());
                    }
                });
            });
        if !open {
            self.open = false;
        }
    }

    fn questions(&mut self, ui: &mut egui::Ui, data: Option<&PlanData>) {
        ui.label(
            RichText::new(
                "A few questions, then a written plan: the model to fit, what to check first, \
                 and the R. It is worked out on this computer; nothing is sent.",
            )
            .weak(),
        );
        ui.add_space(6.0);
        heading(ui, "What do you want to find out?");
        ui.horizontal_wrapped(|ui| {
            for aim in Aim::ALL {
                ui.radio_value(&mut self.answers.aim, aim, aim.label());
            }
        });
        heading(ui, "What is your outcome?");
        ui.horizontal_wrapped(|ui| {
            for o in Outcome::ALL {
                ui.selectable_value(&mut self.answers.outcome, o, o.label())
                    .on_hover_text(o.hint());
            }
        });
        if self.answers.aim == Aim::Compare
            && matches!(self.answers.outcome, Outcome::Number | Outcome::Ordered)
        {
            heading(ui, "How many groups?");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.answers.groups, Groups::Two, "Two");
                ui.radio_value(&mut self.answers.groups, Groups::More, "Three or more");
            });
        }
        heading(ui, "How was the data collected?");
        ui.horizontal_wrapped(|ui| {
            for d in Design::ALL {
                ui.selectable_value(&mut self.answers.design, d, d.label());
            }
        });
        heading(ui, "Your data");
        match data {
            Some(d) => {
                ui.label(format!(
                    "Current data: {} ({} rows, {} columns)",
                    d.ctx.dataset,
                    d.rows,
                    d.ctx.columns.len()
                ));
                self.columns(ui, d.ctx, &d.labels);
            }
            None => {
                ui.label(
                    "No data frame is open. You can still make a plan; choose the columns \
                     once your data is in (File > Use my file).",
                );
                ui.label(
                    RichText::new(
                        "To practice first, make the plan: it suggests practice data that \
                         comes with R and fits your answers.",
                    )
                    .weak(),
                );
            }
        }
        if ui
            .button("No data yet? Find data…")
            .on_hover_text("Real places to get data, public or restricted, by topic")
            .clicked()
        {
            self.out.push(PlanOut::FindData);
        }
        ui.horizontal(|ui| {
            ui.label("About how many rows (people or cases)?");
            ui.add(egui::TextEdit::singleline(&mut self.size).desired_width(80.0));
        });
        if matches!(self.answers.design, Design::Repeated | Design::Grouped) {
            ui.horizontal(|ui| {
                ui.label(if self.answers.design == Design::Repeated {
                    "About how many people?"
                } else {
                    "About how many groups?"
                });
                ui.add(egui::TextEdit::singleline(&mut self.clusters).desired_width(80.0));
            });
        }
        ui.add_space(8.0);
        if ui.button("Make my plan").clicked() {
            self.make(data);
        }
    }

    /// One picker for each column the answers ask for.
    fn columns(&mut self, ui: &mut egui::Ui, ctx: &Context, labels: &[(String, String)]) {
        let names: Vec<&str> = ctx.columns.iter().map(|c| c.name.as_str()).collect();
        egui::Grid::new("plan-columns")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                for f in self.answers.fields() {
                    ui.label(self.answers.field_label(f));
                    if f == Field::Others {
                        others(ui, &names, &mut self.answers.others);
                    } else {
                        let slot = match f {
                            Field::Y => &mut self.answers.y,
                            Field::Event => &mut self.answers.event,
                            Field::Second => &mut self.answers.second,
                            Field::Group => &mut self.answers.group,
                            Field::Cluster => &mut self.answers.cluster,
                            Field::Time => &mut self.answers.time,
                            Field::Weights | Field::Others => &mut self.answers.weights,
                        };
                        pick(ui, f, &names, slot);
                    }
                    ui.end_row();
                }
            });
        // each chosen column in plain words, for the plan and the report
        self.answers.words_from(labels);
        let used = self.answers.used();
        if used.is_empty() {
            return;
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "In the plan and the report, call them (taken from the column's label when \
                 it has one):",
            )
            .weak(),
        );
        egui::Grid::new("plan-words")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for n in used {
                    ui.label(RichText::new(&n).monospace());
                    let i = match self.answers.words.iter().position(|(c, _)| *c == n) {
                        Some(i) => i,
                        None => {
                            self.answers.words.push((n.clone(), String::new()));
                            self.answers.words.len() - 1
                        }
                    };
                    if let Some((_, w)) = self.answers.words.get_mut(i) {
                        ui.add(
                            egui::TextEdit::singleline(w)
                                .hint_text("plain words, e.g. tooth length")
                                .desired_width(240.0),
                        );
                    }
                    ui.end_row();
                }
            });
    }

    fn plan_page(
        &mut self,
        ui: &mut egui::Ui,
        data: Option<&PlanData>,
        style: Style,
        stata: bool,
        today: &str,
    ) {
        let Some(p) = &self.plan else {
            return;
        };
        // the kept plan's checklist shows when it is the plan on screen
        let mut kept = self
            .kept
            .as_mut()
            .filter(|k| Some(&k.answers) == self.made.as_ref());
        let mut changed = false;
        let mut open = None;
        ui.label(RichText::new(p.question.as_str()).heading());
        ui.add_space(6.0);
        heading(ui, "Suggested");
        step_card(ui, &p.main, data, style, stata, true, &mut open);
        tick_row(
            ui,
            kept.as_deref_mut(),
            Role::Main,
            p.main.spec.menu,
            today,
            &mut changed,
        );
        if let Some(s) = &p.simpler {
            heading(ui, "Simpler, or if the checks fail");
            step_card(ui, s, data, style, stata, false, &mut open);
            tick_row(
                ui,
                kept.as_deref_mut(),
                Role::Simpler,
                s.spec.menu,
                today,
                &mut changed,
            );
        }
        let mut practice_asked = None;
        if let Some(ex) = self.made.as_ref().and_then(practice::for_answers) {
            heading(ui, "Practice first");
            let shown = data.is_some_and(|d| d.ctx.dataset == ex.frame);
            if self.on_practice || shown {
                ui.label(
                    RichText::new(format!(
                        "This plan is on the practice data ({}). Its question: {}",
                        ex.what,
                        lower_first(ex.question)
                    ))
                    .weak(),
                );
            } else {
                ui.horizontal(|ui| {
                    let button = egui::vec2(70.0, 0.0);
                    ui.add_sized(
                        egui::vec2((ui.available_width() - button.x - 8.0).max(120.0), 0.0),
                        egui::Label::new(format!(
                            "Try your plan on this question: {} ({})",
                            lower_first(ex.question),
                            ex.what
                        ))
                        .wrap(),
                    );
                    let from = if ex.needs_survey() {
                        "Opens File > Practice data with this data chosen. It comes with the R \
                         package survey; nothing runs until you press Run."
                    } else {
                        "Opens File > Practice data with this data chosen. It comes with R; \
                         nothing runs until you press Run."
                    };
                    if ui.button("Try it").on_hover_text(from).clicked() {
                        practice_asked = Some(ex);
                    }
                });
            }
        }
        heading(ui, "Check first");
        for c in &p.checks {
            ui.horizontal_wrapped(|ui| {
                let item = kept.as_deref_mut().and_then(|k| {
                    let i = k
                        .items
                        .iter()
                        .position(|it| it.role == Role::Check && it.text == c.text)?;
                    Some((k, i))
                });
                match item {
                    Some((k, i)) => {
                        let mut done = k.items.get(i).is_some_and(|it| it.done.is_some());
                        if ui.checkbox(&mut done, c.text.as_str()).changed() {
                            k.set_done(i, done, today);
                            changed = true;
                        }
                    }
                    None => {
                        ui.label(format!("• {}", c.text));
                    }
                }
                if let Some(s) = &c.step {
                    if ui
                        .add_enabled(data.is_some(), egui::Button::new("Open").small())
                        .on_hover_text(format!("{} > {}", s.spec.menu, s.spec.entry))
                        .on_disabled_hover_text("Open a data frame first")
                        .clicked()
                    {
                        open = Some(s.clone());
                    }
                }
            });
        }
        if !p.cautions.is_empty() {
            heading(ui, "Keep in mind");
            for c in &p.cautions {
                ui.label(format!("• {c}"));
            }
        }
        let mut keep = false;
        let mut export = false;
        heading(ui, "Keep the plan in the project");
        match kept {
            Some(k) => {
                ui.label(format!(
                    "Kept as {}: {} of {} done. The boxes tick as the dialogs run; tick one \
                     by hand for work done another way.",
                    self.kept_where,
                    k.done_count(),
                    k.items.len()
                ));
                heading(ui, "Changes from the plan");
                if k.changes.is_empty() {
                    ui.label(
                        RichText::new(
                            "None so far. A Statistics dialog run that is not in the plan is \
                             listed here; add a line on why.",
                        )
                        .weak(),
                    );
                }
                for c in &k.changes {
                    ui.label(format!("• {}: {}", c.date, c.text));
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.note)
                            .hint_text("A change and why, e.g. used the log of income: skewed")
                            .desired_width(380.0),
                    );
                    if ui
                        .add_enabled(!self.note.trim().is_empty(), egui::Button::new("Add note"))
                        .clicked()
                    {
                        k.add_change(&self.note, today);
                        self.note.clear();
                        changed = true;
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Add to report…")
                        .on_hover_text("Opens Add text to report with the plan in a paragraph")
                        .clicked()
                    {
                        open = Some(k.report_step());
                    }
                    if ui
                        .button("Export as a pre-registration…")
                        .on_hover_text(
                            "A Markdown file in plain sentences: the question, what you expect, the \
                             data, how you'll answer it, what it can't tell you and the \
                             changes, with the column names and the R at the end",
                        )
                        .clicked()
                    {
                        export = true;
                    }
                });
            }
            None => {
                let replaces = self.kept.is_some();
                ui.label(
                    RichText::new(
                        "Save it as plan.md beside your script: a checklist that ticks as the \
                         dialogs run, a list of changes from the plan, a paragraph for the \
                         report and a pre-registration to export.",
                    )
                    .weak(),
                );
                let label = if replaces {
                    "Keep this plan instead of the kept one"
                } else {
                    "Keep this plan"
                };
                keep = ui.button(label).clicked();
            }
        }
        ui.add_space(8.0);
        let back = ui.button("Back to the questions").clicked();
        if let Some(s) = open {
            self.out.push(PlanOut::Open(s));
        }
        if let Some(ex) = practice_asked {
            self.ask_practice(ex);
        }
        if changed {
            self.out.push(PlanOut::Changed);
        }
        if export {
            self.out.push(PlanOut::Export);
        }
        if keep {
            let dataset = data.map(|d| d.ctx.dataset.as_str()).unwrap_or_default();
            if let Some(k) = self.keep_now(dataset, today) {
                self.out.push(PlanOut::Keep(Box::new(k)));
            }
        }
        if back {
            self.plan = None;
        }
    }
}

/// The Done box under a step card, when the plan is kept.
fn tick_row(
    ui: &mut egui::Ui,
    kept: Option<&mut Kept>,
    role: Role,
    menu: &str,
    today: &str,
    changed: &mut bool,
) {
    let Some(k) = kept else {
        return;
    };
    let Some(i) = k
        .items
        .iter()
        .position(|it| it.role == role && it.menu == menu)
    else {
        return;
    };
    let when = k.items.get(i).and_then(|it| it.done.clone());
    let mut done = when.is_some();
    let label = match &when {
        Some(d) => format!("Done {d}"),
        None => "Done".to_string(),
    };
    if ui.checkbox(&mut done, label).changed() {
        k.set_done(i, done, today);
        *changed = true;
    }
}

/// A question to follow a colon: "Do teeth grow ...?" as "do teeth grow ...?".
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(text).strong());
}

const NONE: &str = "(none)";

fn pick(ui: &mut egui::Ui, f: Field, names: &[&str], slot: &mut String) {
    let shown = if slot.is_empty() { NONE } else { slot.as_str() };
    egui::ComboBox::from_id_salt(("plan-pick", f as u8))
        .selected_text(shown)
        .width(220.0)
        .show_ui(ui, |ui| {
            if ui.selectable_label(slot.is_empty(), NONE).clicked() {
                slot.clear();
            }
            for n in names {
                if ui.selectable_label(slot == n, *n).clicked() {
                    *slot = (*n).to_string();
                }
            }
        });
}

fn others(ui: &mut egui::Ui, names: &[&str], chosen: &mut Vec<String>) {
    let shown = if chosen.is_empty() {
        NONE.to_string()
    } else {
        chosen.join(", ")
    };
    ui.menu_button(shown, |ui| {
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for n in names {
                    let mut on = chosen.iter().any(|c| c == n);
                    if ui.checkbox(&mut on, *n).changed() {
                        if on {
                            chosen.push((*n).to_string());
                        } else {
                            chosen.retain(|c| c != n);
                        }
                    }
                }
            });
    });
}

fn step_card(
    ui: &mut egui::Ui,
    s: &Step,
    data: Option<&PlanData>,
    style: Style,
    stata: bool,
    main: bool,
    out: &mut Option<Step>,
) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let name = RichText::new(s.spec.entry).strong();
            ui.label(if main { name.size(16.0) } else { name });
            ui.label(RichText::new(s.spec.menu).weak().small());
        });
        ui.label(s.why.as_str());
        match data {
            Some(d) => match s.code(d.ctx, style) {
                Ok(code) => {
                    ui.label(RichText::new(code).monospace());
                }
                Err(problems) => {
                    for pr in problems {
                        ui.label(RichText::new(format!("To see the R: {}", pr.message)).weak());
                    }
                }
            },
            None => {
                ui.label(
                    RichText::new("Open a data frame and choose its columns to see the R.").weak(),
                );
            }
        }
        if stata {
            if let Some(line) = &s.stata {
                ui.label(RichText::new("In Stata mode:").weak().small());
                ui.label(RichText::new(line.as_str()).monospace());
            }
        }
        if ui
            .add_enabled(data.is_some(), egui::Button::new("Open dialog"))
            .on_disabled_hover_text("Open a data frame first")
            .clicked()
        {
            *out = Some(s.clone());
        }
    });
}

#[cfg(test)]
mod tests {
    use rcraft_rdata::{Column, Data, Table, INT_NA};

    fn column(name: &str, data: Data) -> Column {
        Column {
            name: name.into(),
            class: String::new(),
            attrs: Vec::new(),
            dropped_attrs: 0,
            data,
        }
    }

    #[test]
    fn seen_counts_values_and_spots_zero_one() {
        let t = Table {
            nrow: 4,
            columns: vec![
                column("tr", Data::Int(vec![0, 1, INT_NA, 1])),
                column("dose", Data::Double(vec![0.5, 1.0, 2.5, 0.5])),
                column("ok", Data::Logical(vec![1, 0, -1, 1])),
                column("name", Data::Text(vec![None; 4])),
            ],
        };
        let s = super::seen_in(&t, &["tr", "dose", "ok", "name", "", "gone"]);
        let got: Vec<(&str, usize, bool)> = s
            .iter()
            .map(|s| (s.name.as_str(), s.distinct, s.zero_one))
            .collect();
        assert_eq!(got, [("tr", 2, true), ("dose", 3, false), ("ok", 2, true)]);
    }
}
