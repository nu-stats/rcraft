//! Help > Find data, and "No data yet?" in Plan my analysis (P8.6b): the
//! catalog's list of real data sources, filtered by topic, by how a source is
//! reached and by a word, public ones first. The list is built in; a link
//! opens in the browser only when it is clicked, and RCraft sends nothing.

use eframe::egui::{self, RichText};
use rcraft_catalog::practice::{self, Practice};
use rcraft_catalog::sources::{self, Access, Source, Topic};

/// What the window asks the app to do.
#[derive(Debug)]
pub enum SourcesOut {
    /// Open the practice data dialog with this example chosen.
    Practice(&'static Practice),
    /// Open the manual page listing every source by subject.
    AllSources,
    /// Open Statistics > Plan my analysis.
    Plan,
}

#[derive(Default)]
pub struct SourcesWindow {
    open: bool,
    topic: Option<Topic>,
    access: Option<Access>,
    search: String,
    out: Vec<SourcesOut>,
}

impl SourcesWindow {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// What the window asked for since the last call.
    pub fn take(&mut self) -> Vec<SourcesOut> {
        std::mem::take(&mut self.out)
    }

    #[cfg(test)]
    pub fn push(&mut self, o: SourcesOut) {
        self.out.push(o);
    }

    /// The sources the filters show now.
    pub fn shown(&self) -> Vec<&'static Source> {
        sources::find(self.topic, self.access, &self.search)
    }

    #[cfg(test)]
    pub fn set_filters(&mut self, topic: Option<Topic>, access: Option<Access>, search: &str) {
        self.topic = topic;
        self.access = access;
        self.search = search.to_string();
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Find data")
            .open(&mut open)
            .default_width(640.0)
            .default_height(720.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.body(ui));
            });
        if !open {
            self.open = false;
        }
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        self.practice(ui);
        ui.add_space(12.0);
        ui.label(RichText::new("Real data for a project").strong().size(15.0));
        ui.label(
            "Real places to get data for a project. Public sources can be downloaded now \
             or after a free sign-up; restricted ones need an application, a data agreement \
             or a fee.",
        );
        ui.label(
            RichText::new(
                "The list is built into RCraft; a link opens in your browser only when you \
                 click it. Terms change: read each site's terms before you use its data.",
            )
            .weak(),
        );
        if crate::look::link(
            ui,
            "Every source RCraft knows of, by subject, in the manual",
        )
        .on_hover_text("Help > Manual > Data sources by subject")
        .clicked()
        {
            self.out.push(SourcesOut::AllSources);
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("sources-topic")
                .selected_text(self.topic.map_or("Any topic", Topic::label))
                .width(190.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.topic, None, "Any topic");
                    for t in Topic::ALL {
                        ui.selectable_value(&mut self.topic, Some(t), t.label());
                    }
                });
            egui::ComboBox::from_id_salt("sources-access")
                .selected_text(self.access.map_or("Any access", Access::label))
                .width(150.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.access, None, "Any access");
                    for a in Access::ALL {
                        ui.selectable_value(&mut self.access, Some(a), a.label())
                            .on_hover_text(a.meaning());
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search, e.g. census")
                    .desired_width(170.0),
            );
        });
        egui::CollapsingHeader::new("What the access marks mean")
            .id_salt("sources-marks")
            .show(ui, |ui| {
                for a in Access::ALL {
                    ui.label(format!("{}: {}.", a.label(), a.meaning()));
                }
            });
        ui.add_space(4.0);
        let shown = self.shown();
        ui.scope(|ui| {
            if shown.is_empty() {
                ui.label("No source matches. Try another topic or word.");
            }
            let (public, restricted): (Vec<_>, Vec<_>) =
                shown.into_iter().partition(|s| s.is_public());
            group(ui, "Public: download now or after a free sign-up", &public);
            group(ui, "Restricted: application or fee", &restricted);
            ui.add_space(6.0);
            ui.label(
                RichText::new("More small data sets to try every dialog on: File > Example data.")
                    .weak(),
            );
        });
    }

    /// Practice on a real question: six questions, the rest folded away,
    /// each opening data that comes with R to answer it.
    fn practice(&mut self, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Practice on a real question")
                    .strong()
                    .size(15.0),
            );
            ui.label(
                RichText::new(
                    "Pick a question. RCraft opens data for it, so you can practice on it \
                     with any menu.",
                )
                .weak(),
            );
            let (all, first) = practice::in_question_order();
            let (shown, more) = all.split_at(first.min(all.len()));
            for p in shown {
                ui.separator();
                self.question(ui, p);
            }
            ui.separator();
            egui::CollapsingHeader::new(format!("{} more questions", more.len()))
                .id_salt("sources-more-questions")
                .show(ui, |ui| {
                    for p in more {
                        self.question(ui, p);
                        ui.separator();
                    }
                });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Your own question?").weak());
                if crate::look::link(ui, "Plan my analysis")
                    .on_hover_text("Statistics > Plan my analysis")
                    .clicked()
                {
                    self.out.push(SourcesOut::Plan);
                }
                ui.label(RichText::new("finds practice data that fits it.").weak());
            });
        });
    }

    /// One question: its words, what the data is, and Try it.
    fn question(&mut self, ui: &mut egui::Ui, p: &'static Practice) {
        ui.horizontal(|ui| {
            let words = (ui.available_width() - 80.0).max(160.0);
            ui.vertical(|ui| {
                ui.set_width(words);
                ui.add(egui::Label::new(p.question).wrap());
                ui.label(RichText::new(p.what).small().weak());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let hover = if p.needs_survey() {
                    "Opens File > Practice data with this data chosen. It comes with the R \
                     package survey; nothing runs until you press Run."
                } else {
                    "Opens File > Practice data with this data chosen. It comes with R; \
                     nothing runs until you press Run."
                };
                if ui.button("Try it").on_hover_text(hover).clicked() {
                    self.out.push(SourcesOut::Practice(p));
                }
            });
        });
    }
}

fn group(ui: &mut egui::Ui, title: &str, list: &[&'static Source]) {
    if list.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(RichText::new(format!("{title} ({})", list.len())).strong());
    for s in list {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(s.name).strong());
                ui.label(RichText::new(s.access_label()).small().weak());
            });
            ui.label(s.what);
            ui.label(RichText::new(s.terms).weak());
            if ui
                .link(RichText::new("Open the site").underline())
                .on_hover_text(format!("Opens {} in your browser", s.url))
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(s.url));
            }
        });
    }
}
