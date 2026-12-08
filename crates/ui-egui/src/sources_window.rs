//! Help > Find data, and "No data yet?" in Plan my analysis (P8.6b): the
//! catalog's list of real data sources, filtered by topic, by how a source is
//! reached and by a word, public ones first. The list is built in; a link
//! opens in the browser only when it is clicked, and RCraft sends nothing.

use eframe::egui::{self, RichText};
use rcraft_catalog::practice::{Practice, PRACTICE};
use rcraft_catalog::sources::{self, Access, Source, Topic};

/// What the window asks the app to do.
#[derive(Debug)]
pub enum SourcesOut {
    /// Open the practice data dialog with this example chosen.
    Practice(&'static Practice),
    /// Open the manual page listing every source by subject.
    AllSources,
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
        ui.add_space(4.0);
        egui::CollapsingHeader::new("Practice data, by kind of question")
            .id_salt("sources-practice")
            .default_open(true)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(
                        "Data that comes with R, one for each kind of question Plan my \
                         analysis answers. Open loads it; nothing runs until you press Run.",
                    )
                    .weak(),
                );
                egui::Grid::new("sources-practice-grid")
                    .num_columns(3)
                    .spacing([12.0, 4.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for p in PRACTICE {
                            ui.label(RichText::new(p.kind).strong());
                            ui.label(p.label());
                            if ui.small_button("Open").clicked() {
                                self.out.push(SourcesOut::Practice(p));
                            }
                            ui.end_row();
                        }
                    });
            });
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
