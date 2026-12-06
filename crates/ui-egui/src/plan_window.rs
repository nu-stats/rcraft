//! Statistics > Plan my analysis (P8.6a): the questions, then the written
//! plan from `catalog::plan`. The window only draws; the rules, the R and the
//! Stata lines come from the catalog. "Open dialog" hands a step back to the
//! app, which opens that dialog with the plan's values filled in.

use eframe::egui::{self, RichText};
use rcraft_catalog::plan::{self, Aim, Answers, Design, Field, Groups, Outcome, Plan, Step};
use rcraft_rcodegen::dialog::{Context, Style};

/// The data the plan may use: the data frame's columns and its row count.
pub struct PlanData<'a> {
    pub ctx: &'a Context,
    pub rows: usize,
}

#[derive(Default)]
pub struct PlanWindow {
    open: bool,
    answers: Answers,
    size: String,
    clusters: String,
    /// The plan made, shown instead of the questions.
    plan: Option<Plan>,
    /// The data frame the row count was last filled in from.
    filled_from: Option<String>,
    /// No data yet? was pressed: the app opens Find data.
    find_data: bool,
}

impl PlanWindow {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether No data yet? was pressed since the last call.
    pub fn take_find_data(&mut self) -> bool {
        std::mem::take(&mut self.find_data)
    }

    #[cfg(test)]
    pub fn answers_mut(&mut self) -> &mut Answers {
        &mut self.answers
    }

    #[cfg(test)]
    pub fn press_find_data(&mut self) {
        self.find_data = true;
    }

    #[cfg(test)]
    pub fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    /// Makes the plan from the answers (also the Make my plan button).
    pub fn make(&mut self, data: Option<&PlanData>) {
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
        self.plan = Some(plan::plan(&a, data.map(|d| d.ctx)));
    }

    /// Draws the window; a step to open in its dialog comes back.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        data: Option<PlanData>,
        style: Style,
        stata: bool,
    ) -> Option<Step> {
        if !self.open {
            return None;
        }
        if let Some(d) = &data {
            if self.filled_from.as_deref() != Some(d.ctx.dataset.as_str()) {
                self.filled_from = Some(d.ctx.dataset.clone());
                self.size = d.rows.to_string();
            }
        }
        let mut open = true;
        let mut out = None;
        egui::Window::new("Plan my analysis")
            .open(&mut open)
            .default_width(640.0)
            .default_height(820.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.plan.is_some() {
                        out = self.plan_page(ui, data.as_ref(), style, stata);
                    } else {
                        self.questions(ui, data.as_ref());
                    }
                });
            });
        if !open {
            self.open = false;
        }
        out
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
                self.columns(ui, d.ctx);
            }
            None => {
                ui.label(
                    "No data frame is open. You can still make a plan; choose the columns \
                     once your data is in (File > Use my file).",
                );
                ui.label(RichText::new("To practise first: File > Example data.").weak());
            }
        }
        if ui
            .button("No data yet? Find data…")
            .on_hover_text("Real places to get data, public or restricted, by topic")
            .clicked()
        {
            self.find_data = true;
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
    fn columns(&mut self, ui: &mut egui::Ui, ctx: &Context) {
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
    }

    fn plan_page(
        &mut self,
        ui: &mut egui::Ui,
        data: Option<&PlanData>,
        style: Style,
        stata: bool,
    ) -> Option<Step> {
        let mut out = None;
        let Some(p) = &self.plan else {
            return None;
        };
        ui.label(RichText::new(p.question.as_str()).heading());
        ui.add_space(6.0);
        heading(ui, "Suggested");
        step_card(ui, &p.main, data, style, stata, true, &mut out);
        if let Some(s) = &p.simpler {
            heading(ui, "Simpler, or if the checks fail");
            step_card(ui, s, data, style, stata, false, &mut out);
        }
        heading(ui, "Check first");
        for c in &p.checks {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("• {}", c.text));
                if let Some(s) = &c.step {
                    if ui
                        .add_enabled(data.is_some(), egui::Button::new("Open").small())
                        .on_hover_text(format!("{} > {}", s.spec.menu, s.spec.entry))
                        .on_disabled_hover_text("Open a data frame first")
                        .clicked()
                    {
                        out = Some(s.clone());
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
        ui.add_space(8.0);
        if ui.button("Back to the questions").clicked() {
            self.plan = None;
        }
        out
    }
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
