//! Draws any catalog dialog from its [`Spec`]: one row per widget, the R it
//! will run, and Run. The dialog never writes R itself; the spec does.

use eframe::egui::{self, RichText};
use rcraft_engine::Engine;
use std::sync::Arc;

use rcraft_catalog::plugin::PluginSpec;
use rcraft_catalog::{no_browser_build, no_browser_choice};
use rcraft_rcodegen::dialog::{Context, Dialog, Frame, Spec, Style, TextRule, Values, Widget};
use rcraft_rdata::Table;

use crate::look::Palette;
use crate::packages::PackageCheck;

/// What Run asks for.
pub struct RunRequest {
    /// The menu path, for the history and log (`"Data > Sort rows"`).
    pub menu: String,
    pub code: String,
    /// The data frame the code writes.
    pub result: String,
    /// Whether that is the data frame the dialog worked on.
    pub replaces: bool,
    /// The data frame (or object) the dialog worked on.
    pub dataset: String,
    /// The file the code writes (a Save as dialog's path, as typed): the
    /// browser edition hands it to the user as a download once R is done.
    pub writes: Option<String>,
}

/// What the dialog asks the window to do.
pub enum SpecAction {
    Run(RunRequest),
    /// Run this R code to install the packages the code style needs, as a menu
    /// command; the dialog stays open and checks again when R is free.
    Install {
        code: String,
    },
    /// Show the help page of this dialog.
    Help(Arc<dyn Dialog>),
}

struct Open {
    spec: Arc<dyn Dialog>,
    ctx: Context,
    values: Values,
    style: Style,
    /// The folder R works in: where a Browse chooser opens when the box is empty.
    folder: Option<std::path::PathBuf>,
}

#[derive(Default)]
pub struct SpecDialog {
    open: Option<Open>,
    packages: PackageCheck,
    folder: Option<std::path::PathBuf>,
    /// The code style a dialog opens in when it offers it (Edit > Preferences).
    preferred: Style,
}

/// The columns of `table` as a dialog sees them.
pub fn context(dataset: &str, table: &Table, frames: Vec<Frame>) -> Context {
    Context {
        dataset: dataset.to_string(),
        frames,
        columns: columns_of(table),
    }
}

/// The columns of `table` as a dialog sees them.
pub fn columns_of(table: &Table) -> Vec<rcraft_rcodegen::dialog::ColumnInfo> {
    table
        .columns
        .iter()
        .map(|c| rcraft_rcodegen::dialog::ColumnInfo {
            name: c.name.clone(),
            kind: rcraft_rcodegen::dialog::VarKind::of(&c.data),
        })
        .collect()
}

impl SpecDialog {
    /// A dialog holder whose dialogs open in `preferred` where they offer it.
    pub fn with_preferred(preferred: Style) -> SpecDialog {
        SpecDialog {
            preferred,
            ..SpecDialog::default()
        }
    }

    pub fn set_preferred(&mut self, preferred: Style) {
        self.preferred = preferred;
    }

    pub fn open(&mut self, spec: &'static Spec, ctx: Context) {
        self.open_dialog(Arc::new(*spec), ctx);
    }

    /// Opens a dialog read from a plugin file; it is drawn by the same code.
    pub fn open_plugin(&mut self, spec: Arc<PluginSpec>, ctx: Context) {
        self.open_dialog(spec, ctx);
    }

    fn open_dialog(&mut self, spec: Arc<dyn Dialog>, ctx: Context) {
        let values = spec.defaults(&ctx);
        let style = spec.start_style(self.preferred);
        self.packages.reset();
        self.open = Some(Open {
            spec,
            ctx,
            values,
            style,
            folder: self.folder.clone(),
        });
    }

    /// Tells the dialog which folder R is working in.
    pub fn set_folder(&mut self, folder: Option<std::path::PathBuf>) {
        if let Some(open) = &mut self.open {
            open.folder = folder.clone();
        }
        self.folder = folder;
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The open dialog's place on the menus (`Statistics > Linear regression`).
    pub fn menu_path(&self) -> Option<String> {
        self.open
            .as_ref()
            .map(|o| format!("{} > {}", o.spec.menu(), o.spec.entry()))
    }

    /// The data frame the open dialog works on.
    pub fn dataset(&self) -> Option<&str> {
        self.open.as_ref().map(|o| o.ctx.dataset.as_str())
    }

    /// The other data frames the open dialog has chosen, so the window can bring
    /// their columns over.
    pub fn chosen_frames(&self) -> Vec<String> {
        let Some(open) = &self.open else {
            return Vec::new();
        };
        open.spec
            .widgets()
            .iter()
            .filter(|w| matches!(w, Widget::Frame { .. }))
            .map(|w| open.values.text(w.id()).to_string())
            .filter(|n| !n.is_empty())
            .collect()
    }

    /// Takes in the data frame's columns again (a command may have changed
    /// them while the dialog was open); choices stay as they are.
    pub fn refresh(&mut self, ctx: Context) {
        if let Some(open) = &mut self.open {
            if open.ctx.dataset == ctx.dataset {
                open.ctx = ctx;
            }
        }
    }

    /// Sets one widget's text, as if typed or chosen. For a multi-variable
    /// widget the text is the column names separated by commas.
    pub fn set_text(&mut self, id: &str, value: &str) {
        if let Some(open) = &mut self.open {
            let many = open.spec.widgets().iter().any(|w| {
                matches!(w, Widget::Variables { id: wid, .. }
                        | Widget::FrameVariables { id: wid, .. } if *wid == id)
            });
            if many {
                let names = value
                    .split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string)
                    .collect();
                open.values.set_list(id, names);
            } else {
                open.values.set_text(id, value);
            }
        }
    }

    /// Sets a widget from Plan my analysis: a name, a list of names or a
    /// check box.
    pub fn set_value(&mut self, id: &str, value: &rcraft_catalog::plan::Val) {
        use rcraft_catalog::plan::Val;
        if let Some(open) = &mut self.open {
            match value {
                Val::Text(t) => open.values.set_text(id, t.clone()),
                Val::List(l) => open.values.set_list(id, l.clone()),
                Val::Flag(f) => open.values.set_flag(id, *f),
            }
        }
    }

    /// The code Run would hand over now, or why there is none yet.
    #[cfg(test)]
    pub(crate) fn code(&self) -> Option<Result<String, Vec<rcraft_rcodegen::dialog::Problem>>> {
        self.open
            .as_ref()
            .map(|o| o.spec.generate(&o.ctx, &o.values, o.style))
    }

    #[cfg(test)]
    fn values_mut(&mut self) -> Option<&mut Values> {
        self.open.as_mut().map(|o| &mut o.values)
    }

    /// Draws the dialog if it is open. With an `engine`, R is asked whether the
    /// packages the chosen code style needs are installed, and Run waits for it.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        pal: &Palette,
        engine: Option<&mut Engine>,
        cran: &dyn Fn(&str) -> Option<String>,
    ) -> Option<SpecAction> {
        let SpecDialog { open, packages, .. } = self;
        let open = open.as_mut()?;
        let checked = engine.is_some();
        if let Some(engine) = engine {
            packages.service(engine, &open.spec.packages(open.style));
        }
        if packages.is_waiting() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        let mut keep = true;
        let mut run = None;
        let mut install = None;
        let mut cancel = false;
        let mut help = false;
        let title = open.spec.entry().to_string();
        let spec = open.spec.clone();
        egui::Window::new(crate::look::window_title(ctx, &title))
            .open(&mut keep)
            .collapsible(false)
            .resizable(true)
            .vscroll(true)
            // as tall as the window allows: the longer dialogs scroll, and Run
            // stays reachable (SW19)
            .default_height((ctx.screen_rect().height() - 110.0).max(240.0))
            .max_height((ctx.screen_rect().height() - 90.0).max(240.0))
            .default_width(600.0)
            .default_pos(egui::pos2(280.0, 60.0))
            .show(ctx, |ui| {
                ui.label(RichText::new(open.spec.about()).color(pal.dim));
                let subject = if rcraft_catalog::data::is_object_menu(open.spec.menu()) {
                    "Object"
                } else {
                    "Data frame"
                };
                ui.label(
                    RichText::new(format!("{subject}: {}", open.ctx.dataset))
                        .small()
                        .color(pal.dim),
                );
                ui.add_space(6.0);
                let problems = open.spec.problems(&open.ctx, &open.values);
                egui::Grid::new("spec-widgets")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        for w in spec.widgets() {
                            widget_row(ui, pal, open, w, &problems);
                        }
                    });
                if open.spec.styles().len() > 1 {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Code style");
                        let saved_look = crate::look::dropdown_begin(ui, pal);
                        egui::ComboBox::from_id_salt("spec-style")
                            .selected_text(open.style.label())
                            .show_ui(ui, |ui| {
                                for s in open.spec.styles() {
                                    ui.selectable_value(&mut open.style, *s, s.label());
                                }
                            });
                        crate::look::dropdown_end(ui, saved_look);
                        let packages = open.spec.packages(open.style);
                        if !packages.is_empty() {
                            ui.label(
                                RichText::new(format!("needs {}", packages.join(", ")))
                                    .small()
                                    .color(pal.dim),
                            );
                        }
                    });
                }
                let needed = open.spec.packages(open.style);
                if open.spec.styles().len() <= 1 && !needed.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("needs the R package {}", needed.join(", ")))
                            .small()
                            .color(pal.dim),
                    );
                }
                // a package webR has no build of cannot be installed in a browser: say so
                let desktop_only = if rcraft_core::platform::IN_BROWSER {
                    no_browser_build(&needed)
                } else {
                    Vec::new()
                };
                for (package, why) in &desktop_only {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Desktop only").strong().color(pal.warning));
                    ui.label(RichText::new(format!("{package}: {why}")).color(pal.dim));
                }
                // a choice in the dialog that the browser's R cannot run (ranger's forest)
                let choice_blocked = if rcraft_core::platform::IN_BROWSER {
                    open.spec.widgets().iter().find_map(|w| match w {
                        Widget::Choice { id, .. } => {
                            no_browser_choice(open.spec.entry(), id, open.values.text(id))
                        }
                        _ => None,
                    })
                } else {
                    None
                };
                if let Some(why) = choice_blocked {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Desktop only").strong().color(pal.warning));
                    ui.label(RichText::new(why).color(pal.dim));
                }
                if checked && desktop_only.is_empty() {
                    if let Some(code) = packages.panel(ui, pal, &needed, cran) {
                        install = Some(code);
                    }
                }
                let can_run = desktop_only.is_empty()
                    && choice_blocked.is_none()
                    && (!checked || packages.ready(&needed));
                ui.add_space(6.0);
                ui.label(RichText::new("R that will run").strong().color(pal.dim));
                let code = open.spec.generate(&open.ctx, &open.values, open.style);
                match &code {
                    Ok(code) => crate::model_shelf::code_block(ui, pal, "dialog", code),
                    Err(_) => {
                        crate::look::code_frame(ui).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("Shown here once every choice is made.")
                                    .color(pal.dim),
                            );
                        });
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Help").clicked() {
                        help = true;
                    }
                    // Run on the right, in the accent; Cancel beside it
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                code.is_ok() && can_run,
                                crate::look::primary_button(pal, "Run")
                                    .min_size(egui::vec2(72.0, 0.0)),
                            )
                            .clicked()
                        {
                            if let Ok(code) = &code {
                                let result = open.values.text("result").trim().to_string();
                                let result = if result.is_empty() {
                                    open.ctx.dataset.clone()
                                } else {
                                    result
                                };
                                run = Some(RunRequest {
                                    menu: open.spec.menu().to_string(),
                                    code: code.clone(),
                                    replaces: result == open.ctx.dataset,
                                    result,
                                    dataset: open.ctx.dataset.clone(),
                                    writes: save_path(open),
                                });
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        if !keep || cancel || run.is_some() {
            self.open = None;
        }
        if help {
            return Some(SpecAction::Help(spec));
        }
        run.map(SpecAction::Run)
            .or_else(|| install.map(|code| SpecAction::Install { code }))
    }
}

/// The path a Save as dialog's code writes to, as typed (with forward
/// slashes, as the code has it); `None` for a dialog that saves no file.
fn save_path(open: &Open) -> Option<String> {
    open.spec.widgets().iter().find_map(|w| match *w {
        Widget::Text {
            id,
            rule: TextRule::SavePath,
            ..
        } => Some(open.values.text(id).trim().replace('\\', "/")),
        _ => None,
    })
}

/// The file ending a save dialog is set to write, from its format or separator
/// choice (or, for those without one, the entry itself).
fn suggested_extension(spec: &dyn Dialog, values: &Values) -> &'static str {
    match (values.text("format"), values.text("sep")) {
        ("rdata", _) => "RData",
        ("dta", _) => "dta",
        ("sav", _) => "sav",
        ("zsav", _) => "zsav",
        ("xpt", _) => "xpt",
        ("rds", _) => "rds",
        ("png", _) => "png",
        ("svg", _) => "svg",
        ("pdf", _) => "pdf",
        ("parquet", _) => "parquet",
        ("feather", _) => "feather",
        (_, "tab") => "tsv",
        (_, "comma" | "semicolon") => "csv",
        _ if spec.entry() == "Excel workbook" => "xlsx",
        _ if spec.entry() == "Parquet" => "parquet",
        _ if spec.entry() == "Feather" => "feather",
        _ if spec.entry() == "Export table" => "docx",
        _ => "RData",
    }
}

/// Asks the system's save dialog where to write, and puts the path in the box.
/// The system dialog has already asked about replacing a file that is there,
/// so the dialog's own Replace box is ticked for it.
/// The file name to suggest for saving `dataset`: its letters, digits, `_`,
/// `-` and `.` (Export plot's data frame is `(plot)`, which gives `plot.png`).
fn suggested_name(dataset: &str, ext: &str) -> String {
    let stem: String = dataset
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .collect();
    let stem = stem.trim_matches('.');
    format!("{}.{ext}", if stem.is_empty() { "data" } else { stem })
}

fn browse_save(open: &mut Open, id: &str) {
    let ext = suggested_extension(&*open.spec, &open.values);
    // a browser downloads the file: it needs only a name
    if crate::platform::saves_as_download() {
        open.values
            .set_text(id, suggested_name(&open.ctx.dataset, ext));
        return;
    }
    let mut chooser = crate::platform::FileDialog::new()
        .set_title("Save as")
        .set_file_name(suggested_name(&open.ctx.dataset, ext));
    // the kinds of table Export table writes, chosen by the file name's ending
    chooser = if open.spec.entry() == "Export table" {
        chooser
            .add_filter("Word document", &["docx"])
            .add_filter("Web page", &["html", "htm"])
            .add_filter("Rich text", &["rtf"])
            .add_filter("LaTeX", &["tex"])
            .add_filter("Excel workbook", &["xlsx"])
            .add_filter("Markdown", &["md"])
    } else {
        chooser.add_filter(format!(".{ext} file"), &[ext])
    };
    chooser = chooser.add_filter("All files", &["*"]);
    let typed = open.values.text(id).trim().to_string();
    let typed_dir = std::path::Path::new(&typed)
        .parent()
        .filter(|d| d.is_dir())
        .map(std::path::Path::to_path_buf);
    let start = typed_dir.or_else(|| open.folder.clone().filter(|d| d.is_dir()));
    if let Some(dir) = start {
        chooser = chooser.set_directory(dir);
    }
    if let Some(path) = chooser.save_file() {
        if path.exists() && open.spec.widgets().iter().any(|w| w.id() == "replace") {
            open.values.set_flag("replace", true);
        }
        open.values
            .set_text(id, path.to_string_lossy().into_owned());
    }
}

fn widget_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    open: &mut Open,
    w: &Widget,
    problems: &[rcraft_rcodegen::dialog::Problem],
) {
    let (label, hint) = match *w {
        Widget::Variable { label, hint, .. }
        | Widget::Variables { label, hint, .. }
        | Widget::FrameVariables { label, hint, .. }
        | Widget::Text { label, hint, .. }
        | Widget::Choice { label, hint, .. }
        | Widget::Frame { label, hint, .. } => (label, hint),
        Widget::Check { hint, .. } => ("", hint),
    };
    ui.label(label);
    ui.vertical(|ui| {
        match *w {
            Widget::Variable { id, required, .. } => {
                let current = open.values.text(id).to_string();
                let shown = if current.is_empty() {
                    if required {
                        "(choose)".to_string()
                    } else {
                        "(none)".to_string()
                    }
                } else {
                    current.clone()
                };
                let choices: Vec<(String, &'static str)> = open
                    .spec
                    .choices(w, &open.ctx)
                    .into_iter()
                    .map(|c| (c.name.clone(), c.kind.label()))
                    .collect();
                let saved_look = crate::look::dropdown_begin(ui, pal);
                egui::ComboBox::from_id_salt(("spec-var", id))
                    .selected_text(RichText::new(shown).monospace())
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        if !required && ui.selectable_label(current.is_empty(), "(none)").clicked()
                        {
                            open.values.set_text(id, "");
                        }
                        for (name, kind) in &choices {
                            let text = RichText::new(format!("{name}   {kind}")).monospace();
                            if ui.selectable_label(&current == name, text).clicked() {
                                open.values.set_text(id, name.clone());
                            }
                        }
                    });
                crate::look::dropdown_end(ui, saved_look);
            }
            Widget::Variables { id, min, .. } => {
                let choices: Vec<(String, &'static str)> = open
                    .spec
                    .choices(w, &open.ctx)
                    .into_iter()
                    .map(|c| (c.name.clone(), c.kind.label()))
                    .collect();
                let chosen = open.values.list_mut(id);
                egui::ScrollArea::vertical()
                    .id_salt(("spec-vars", id))
                    .max_height(130.0)
                    .show(ui, |ui| {
                        for (name, kind) in &choices {
                            let mut on = chosen.contains(name);
                            let text = RichText::new(format!("{name}   {kind}")).monospace();
                            if ui.checkbox(&mut on, text).changed() {
                                if on {
                                    chosen.push(name.clone());
                                } else {
                                    chosen.retain(|n| n != name);
                                }
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.small_button("Select all").clicked() {
                        *chosen = choices.iter().map(|(n, _)| n.clone()).collect();
                    }
                    if ui.small_button("Clear").clicked() {
                        chosen.clear();
                    }
                    let note = if min == 0 {
                        format!("{} chosen (none: all of them)", chosen.len())
                    } else {
                        format!("{} chosen", chosen.len())
                    };
                    ui.label(RichText::new(note).small().color(pal.dim));
                });
            }
            Widget::FrameVariables { id, .. } => {
                let choices: Vec<(String, &'static str)> = open
                    .spec
                    .frame_choices(w, &open.ctx, &open.values)
                    .into_iter()
                    .map(|c| (c.name.clone(), c.kind.label()))
                    .collect();
                if choices.is_empty() {
                    ui.label(RichText::new("Choose the other data frame first.").color(pal.dim));
                } else {
                    let chosen = open.values.list_mut(id);
                    egui::ScrollArea::vertical()
                        .id_salt(("spec-frame-vars", id))
                        .max_height(130.0)
                        .show(ui, |ui| {
                            for (name, kind) in &choices {
                                let mut on = chosen.contains(name);
                                let text = RichText::new(format!("{name}   {kind}")).monospace();
                                if ui.checkbox(&mut on, text).changed() {
                                    if on {
                                        chosen.push(name.clone());
                                    } else {
                                        chosen.retain(|n| n != name);
                                    }
                                }
                            }
                        });
                    ui.horizontal(|ui| {
                        if ui.small_button("Clear").clicked() {
                            chosen.clear();
                        }
                        ui.label(
                            RichText::new(format!("{} chosen", chosen.len()))
                                .small()
                                .color(pal.dim),
                        );
                    });
                }
            }
            Widget::Text {
                id,
                rule: TextRule::SavePath,
                ..
            } => {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(open.values.text_mut(id)).desired_width(260.0),
                    );
                    let browse = if crate::platform::saves_as_download() {
                        "Suggest a name"
                    } else {
                        "Browse…"
                    };
                    if ui.button(browse).clicked() {
                        browse_save(open, id);
                    }
                });
                if crate::platform::saves_as_download() {
                    ui.label(
                        RichText::new("The browser downloads the file under this name.")
                            .small()
                            .color(pal.dim),
                    );
                }
            }
            Widget::Text {
                id,
                rule: TextRule::Lines,
                ..
            } => {
                ui.add(
                    egui::TextEdit::multiline(open.values.text_mut(id))
                        .desired_rows(4)
                        .desired_width(320.0),
                );
            }
            Widget::Text { id, .. } => {
                ui.add(egui::TextEdit::singleline(open.values.text_mut(id)).desired_width(320.0));
            }
            Widget::Choice { id, options, .. } => {
                let current = open.values.text(id).to_string();
                let shown = options
                    .iter()
                    .find(|o| o.value == current)
                    .map_or("", |o| o.label);
                let saved_look = crate::look::dropdown_begin(ui, pal);
                egui::ComboBox::from_id_salt(("spec-choice", id))
                    .selected_text(shown)
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        for o in options {
                            if ui.selectable_label(o.value == current, o.label).clicked() {
                                open.values.set_text(id, o.value);
                            }
                        }
                    });
                crate::look::dropdown_end(ui, saved_look);
            }
            Widget::Check { id, label, .. } => {
                ui.checkbox(open.values.flag_mut(id), label);
            }
            Widget::Frame { id, .. } => {
                let current = open.values.text(id).to_string();
                if open.ctx.frames.is_empty() {
                    ui.label(
                        RichText::new("There is no other data frame yet; open or make one first.")
                            .color(pal.warning),
                    );
                } else {
                    let shown = if current.is_empty() {
                        "(choose)"
                    } else {
                        current.as_str()
                    };
                    let saved_look = crate::look::dropdown_begin(ui, pal);
                    egui::ComboBox::from_id_salt(("spec-frame", id))
                        .selected_text(shown)
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for f in &open.ctx.frames {
                                if ui.selectable_label(f.name == current, &f.name).clicked() {
                                    open.values.set_text(id, &f.name);
                                }
                            }
                        });
                    crate::look::dropdown_end(ui, saved_look);
                }
            }
        }
        if !hint.is_empty() {
            ui.label(RichText::new(hint).small().color(pal.dim));
        }
        for p in problems.iter().filter(|p| p.widget == w.id()) {
            ui.label(RichText::new(&p.message).small().color(pal.warning));
        }
    });
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_catalog::data::SORT;
    use rcraft_catalog::{no_browser_build, NO_BROWSER_BUILD};

    #[test]
    fn a_package_webr_lacks_marks_its_dialogs_desktop_only() {
        let blocked = no_browser_build(&["MASS", "arrow", "rstanarm"]);
        assert_eq!(
            blocked.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
            ["arrow", "rstanarm"]
        );
        assert!(blocked
            .iter()
            .all(|(_, why)| why.contains("desktop") || why.contains("Desktop")));
        assert!(no_browser_build(&["MASS", "survey"]).is_empty());
        // each name is a package some dialog really needs, so the list cannot go stale
        for (package, _) in NO_BROWSER_BUILD {
            assert!(
                rcraft_catalog::all_specs().iter().any(|s| {
                    s.styles()
                        .iter()
                        .any(|st| s.packages(*st).contains(package))
                }),
                "no dialog needs {package}"
            );
        }
    }

    #[test]
    fn a_choice_webr_cannot_run_names_a_real_dialog_and_option() {
        assert!(
            rcraft_catalog::no_browser_choice("Machine learning model", "model", "forest")
                .is_some()
        );
        assert!(
            rcraft_catalog::no_browser_choice("Machine learning model", "model", "linear")
                .is_none()
        );
        // each row names a dialog, a choice widget and one of its values, so it cannot go stale
        for (entry, widget, value, _) in rcraft_catalog::NO_BROWSER_CHOICE {
            let specs = rcraft_catalog::all_specs();
            let spec = specs
                .iter()
                .find(|s| s.entry == *entry)
                .expect("a dialog of that name");
            let found = spec.widgets.iter().any(|w| match w {
                Widget::Choice { id, options, .. } => {
                    id == widget && options.iter().any(|o| o.value == *value)
                }
                _ => false,
            });
            assert!(found, "{entry} has no choice {widget} = {value}");
        }
    }

    #[test]
    fn browse_suggests_the_ending_of_the_chosen_format() {
        use rcraft_catalog::save::{
            SAVE_EXCEL, SAVE_FEATHER, SAVE_PARQUET, SAVE_R, SAVE_STATISTICS, SAVE_TEXT,
            SAVE_WORKSPACE,
        };
        let with = |spec: &Spec, set: &[(&str, &str)]| {
            let mut v = spec.defaults(&Context {
                dataset: "d".into(),
                frames: Vec::new(),
                columns: Vec::new(),
            });
            for (id, t) in set {
                v.set_text(id, *t);
            }
            suggested_extension(spec, &v)
        };
        assert_eq!(with(&SAVE_TEXT, &[]), "csv");
        assert_eq!(with(&SAVE_TEXT, &[("sep", "tab")]), "tsv");
        assert_eq!(with(&SAVE_EXCEL, &[]), "xlsx");
        assert_eq!(with(&SAVE_STATISTICS, &[("format", "zsav")]), "zsav");
        assert_eq!(with(&SAVE_R, &[("format", "rdata")]), "RData");
        assert_eq!(with(&SAVE_WORKSPACE, &[]), "RData");
        assert_eq!(with(&SAVE_PARQUET, &[]), "parquet");
        assert_eq!(with(&SAVE_FEATHER, &[]), "feather");
    }
    use rcraft_rcodegen::dialog::{ColumnInfo, VarKind};

    fn ctx() -> Context {
        Context {
            dataset: "d".into(),
            frames: Vec::new(),
            columns: vec![ColumnInfo {
                name: "x".into(),
                kind: VarKind::Number,
            }],
        }
    }

    /// Draws one frame of the dialog, pressing nothing.
    fn frame(dialog: &mut SpecDialog) -> Option<RunRequest> {
        let ctx = egui::Context::default();
        let pal = Palette::new(crate::look::Accent::default(), false);
        let mut out = None;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            out = match dialog.show(ctx, &pal, None, &|_| None) {
                Some(SpecAction::Run(run)) => Some(run),
                _ => None,
            };
        });
        out
    }

    #[test]
    fn a_suggested_name_is_a_plain_file_name() {
        assert_eq!(suggested_name("(plot)", "png"), "plot.png");
        assert_eq!(suggested_name("mtcars", "csv"), "mtcars.csv");
        assert_eq!(suggested_name("my.data", "rds"), "my.data.rds");
        assert_eq!(suggested_name("()", "csv"), "data.csv");
    }

    #[test]
    fn a_save_dialog_says_which_file_it_writes() {
        use rcraft_catalog::save::SAVE_TEXT;
        let mut d = SpecDialog::default();
        d.open(&SAVE_TEXT, ctx());
        if let Some(v) = d.values_mut() {
            v.set_text("file", " C:\\data\\people.csv ");
        }
        let open = d.open.as_ref().expect("open");
        assert_eq!(save_path(open).as_deref(), Some("C:/data/people.csv"));
        let mut d = SpecDialog::default();
        d.open(&SORT, ctx());
        let open = d.open.as_ref().expect("open");
        assert_eq!(save_path(open), None, "a dialog that saves no file");
    }

    #[test]
    fn export_table_says_which_file_it_writes_so_a_browser_can_download_it() {
        use rcraft_catalog::report::EXPORT_TABLE;
        let mut d = SpecDialog::default();
        d.open(&EXPORT_TABLE, ctx());
        let open = d.open.as_ref().expect("open");
        assert_eq!(suggested_extension(&*open.spec, &open.values), "docx");
        if let Some(v) = d.values_mut() {
            v.set_text("file", " C:\\out\\table.docx ");
        }
        let open = d.open.as_ref().expect("open");
        assert_eq!(save_path(open).as_deref(), Some("C:/out/table.docx"));
    }

    #[test]
    fn a_spec_dialog_draws_and_stays_open_until_run_or_cancel() {
        let mut d = SpecDialog::default();
        assert!(frame(&mut d).is_none());
        d.open(&SORT, ctx());
        assert!(d.is_open());
        assert_eq!(d.dataset(), Some("d"));
        assert!(frame(&mut d).is_none());
        assert!(d.is_open(), "drawing alone does not close it");
        if let Some(v) = d.values_mut() {
            v.set_text("by1", "x");
        }
        assert!(frame(&mut d).is_none());
        assert!(d.is_open());
    }

    /// A dialog read from a plugin file is drawn by the same code as a built-in
    /// one, and what Run would hand over comes from its template.
    #[test]
    fn a_plugin_dialog_draws_like_any_other_and_writes_its_template() {
        let text = "menu = \"Statistics > My tools > Spread\"\nabout = \"mad\"\n\
                    code = \"{out} <- stats::mad({x})\"\n\
                    [[widget]]\nkind = \"variable\"\nname = \"x\"\n\
                    [[widget]]\nkind = \"output\"\nname = \"out\"\ndefault = \"spread\"\n";
        let spec = std::sync::Arc::new(PluginSpec::parse("spread.toml", text).expect("valid"));
        let mut d = SpecDialog::default();
        d.open_plugin(spec.clone(), ctx());
        assert!(d.is_open());
        assert_eq!(d.dataset(), Some("d"));
        assert!(frame(&mut d).is_none());
        assert!(matches!(d.code(), Some(Err(_))), "nothing chosen yet");
        d.set_text("x", "x");
        assert!(frame(&mut d).is_none());
        assert_eq!(d.code(), Some(Ok("spread <- stats::mad(x)".to_string())));
        assert!(d.is_open(), "drawing alone does not close it");
    }

    /// A long dialog (Bayesian regression is over 1,500 points tall) kept
    /// growing past the window's bottom edge, so Run could not be reached:
    /// it is now at most as tall as the window and scrolls (SW19).
    #[test]
    fn a_long_dialog_fits_the_window_and_scrolls() {
        use rcraft_catalog::bayes::BAYESIAN_REGRESSION;
        let mut d = SpecDialog::default();
        d.open(&BAYESIAN_REGRESSION, ctx());
        let ctx = egui::Context::default();
        let pal = Palette::new(crate::look::Accent::default(), false);
        for height in [560.0, 780.0] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1240.0, height));
            for _ in 0..4 {
                let raw = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    let _ = d.show(ctx, &pal, None, &|_| None);
                });
            }
            let rect = ctx.memory(|m| m.area_rect(egui::Id::new(BAYESIAN_REGRESSION.entry)));
            let bottom = rect.map(|r| r.bottom()).unwrap_or(f32::INFINITY);
            assert!(
                bottom <= height,
                "at {height} points tall the dialog ends at {bottom}"
            );
        }
    }

    #[test]
    fn refresh_only_takes_columns_of_the_same_data_frame() {
        let mut d = SpecDialog::default();
        d.open(&SORT, ctx());
        let mut other = ctx();
        other.dataset = "e".into();
        other.columns.clear();
        d.refresh(other);
        assert_eq!(d.open.as_ref().map(|o| o.ctx.columns.len()), Some(1));
        let mut same = ctx();
        same.columns.clear();
        d.refresh(same);
        assert_eq!(d.open.as_ref().map(|o| o.ctx.columns.len()), Some(0));
    }
}
