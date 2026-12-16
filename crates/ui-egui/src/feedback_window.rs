//! Help > Feedback and ideas (or `feedback` in the Command window): a note on
//! what is not working, missing or could be better, kept on this computer
//! through `engine::feedback`. Nothing is sent; Copy all puts every note on
//! the clipboard for a message.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};
use rcraft_engine::feedback::{self, Kind, Note};
use rcraft_engine::package_index::today;

pub struct FeedbackWindow {
    open: bool,
    kind: Kind,
    place: String,
    text: String,
    notes: Vec<Note>,
    /// Why the notes file could not be read, when it could not.
    problem: Option<String>,
    message: Option<String>,
    /// A note whose Remove waits for a yes.
    confirm: Option<u32>,
}

impl Default for FeedbackWindow {
    fn default() -> FeedbackWindow {
        FeedbackWindow {
            open: false,
            kind: Kind::NotWorking,
            place: String::new(),
            text: String::new(),
            notes: Vec::new(),
            problem: None,
            message: None,
            confirm: None,
        }
    }
}

impl FeedbackWindow {
    /// Opens the window, with `place` (what the user was looking at) filled
    /// in when the box is empty.
    pub fn open(&mut self, file: Option<&Path>, place: &str) {
        self.open = true;
        self.message = None;
        self.confirm = None;
        if self.text.trim().is_empty() {
            self.place = place.to_string();
        }
        self.reload(file);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Reads the notes again; a file that cannot be read is kept as it is and
    /// the window says why instead of "No notes yet".
    fn reload(&mut self, file: Option<&Path>) {
        match file.map(feedback::load_checked).transpose() {
            Ok(notes) => {
                self.notes = notes.unwrap_or_default();
                self.problem = None;
            }
            Err(e) => {
                self.notes = Vec::new();
                self.problem = Some(e);
            }
        }
    }

    /// The notes as last read.
    #[cfg(test)]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    #[cfg(test)]
    pub fn set_text(&mut self, kind: Kind, text: &str) {
        self.kind = kind;
        self.text = text.to_string();
    }

    /// Saves the note being typed (also the Save button).
    pub fn save(&mut self, file: Option<&Path>) {
        let Some(file) = file else {
            self.message = Some("RCraft cannot tell where to keep notes on this computer.".into());
            return;
        };
        match feedback::add(file, self.kind, &self.place, &self.text, &today()) {
            Ok(note) => {
                self.message = Some(format!(
                    "Saved as note {}. Thank you. It stays on this computer.",
                    note.id
                ));
                self.text.clear();
                self.reload(Some(file));
            }
            Err(e) => self.message = Some(format!("Not saved: {e}")),
        }
    }

    fn remove(&mut self, file: &Path, id: u32) {
        self.message = Some(match feedback::remove(file, id) {
            Ok(()) => format!("Note {id} removed."),
            Err(e) => format!("Not removed: {e}"),
        });
        self.reload(Some(file));
    }

    pub fn show(&mut self, ctx: &egui::Context, file: Option<PathBuf>) {
        if !self.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Feedback and ideas")
            .open(&mut open)
            .default_width(560.0)
            .show(ctx, |ui| self.body(ui, file.as_deref()));
        if !open {
            self.open = false;
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, file: Option<&Path>) {
        ui.label(
            "Tell us what is not working, what is missing, or what could be better. \
             Each note is kept on this computer; nothing is sent.",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for k in Kind::ALL {
                ui.radio_value(&mut self.kind, k, k.label());
            }
        });
        ui.horizontal(|ui| {
            ui.label("Where");
            ui.add(
                egui::TextEdit::singleline(&mut self.place)
                    .hint_text("a window, a dialog, a Stata command (may be left empty)")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add(
            egui::TextEdit::multiline(&mut self.text)
                .hint_text(self.kind.hint())
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            let can = !self.text.trim().is_empty() && self.problem.is_none();
            if ui
                .add_enabled(can, egui::Button::new("Save note"))
                .on_disabled_hover_text(if self.problem.is_some() {
                    "The notes file cannot be read, so nothing is saved over it"
                } else {
                    "Type the note first"
                })
                .clicked()
            {
                self.save(file);
            }
            if ui
                .add_enabled(!self.notes.is_empty(), egui::Button::new("Copy all"))
                .on_hover_text("Puts every note on the clipboard, to paste into a message")
                .clicked()
            {
                ui.ctx().copy_text(feedback::as_text(&self.notes));
                self.message = Some(format!("{} notes copied.", self.notes.len()));
            }
        });
        if let Some(m) = &self.message {
            ui.label(m.as_str());
        }
        if let Some(f) = file {
            ui.label(
                RichText::new(format!("Kept in {}", f.display()))
                    .weak()
                    .small(),
            );
        }
        ui.separator();
        if let Some(p) = &self.problem {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "{p} The file was left as it is; fix or move it, then open this window again."
                ),
            );
            return;
        }
        if self.notes.is_empty() {
            ui.label(RichText::new("No notes yet.").weak());
            return;
        }
        ui.label(RichText::new(format!("Your notes ({})", self.notes.len())).strong());
        let mut remove = None;
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                for n in self.notes.iter().rev() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}. {}", n.id, n.kind.label())).strong());
                        let mut about = n.date.clone();
                        if !n.place.is_empty() {
                            about.push_str(&format!(" · {}", n.place));
                        }
                        about.push_str(&format!(" · {}", n.status));
                        ui.label(RichText::new(about).weak());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.confirm == Some(n.id) {
                                if ui.button("Yes, remove").clicked() {
                                    remove = Some(n.id);
                                }
                                if ui.button("Keep").clicked() {
                                    self.confirm = None;
                                }
                            } else if ui.small_button("Remove").clicked() {
                                self.confirm = Some(n.id);
                            }
                        });
                    });
                    ui.label(n.text.as_str());
                    ui.add_space(6.0);
                }
            });
        if let (Some(id), Some(f)) = (remove, file) {
            self.confirm = None;
            self.remove(f, id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_saves_and_the_window_lists_it() {
        let dir =
            std::env::temp_dir().join(format!("rcraft-feedback-window-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(feedback::FILE);
        let mut w = FeedbackWindow::default();
        w.open(Some(&file), "Statistics > Linear regression");
        assert!(w.is_open() && w.notes().is_empty());
        assert_eq!(w.place, "Statistics > Linear regression");
        w.set_text(Kind::Missing, "A Tobit dialog");
        w.save(Some(&file));
        assert_eq!(w.notes().len(), 1);
        assert_eq!(w.notes()[0].place, "Statistics > Linear regression");
        assert!(w.text.is_empty());
        // open again elsewhere: the list is read from the file
        let mut again = FeedbackWindow::default();
        again.open(Some(&file), "Help");
        assert_eq!(again.notes(), w.notes());
        // nowhere to keep notes: said so, no crash
        let mut nowhere = FeedbackWindow::default();
        nowhere.set_text(Kind::Improvement, "x");
        nowhere.save(None);
        assert!(nowhere
            .message
            .as_deref()
            .is_some_and(|m| m.contains("cannot tell")));
        // drawn without a crash, with notes and without
        let ctx = egui::Context::default();
        for f in [Some(file.clone()), None] {
            let _ = ctx.run(egui::RawInput::default(), |ctx| w.show(ctx, f.clone()));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_notes_file_is_said_and_kept() {
        let dir = std::env::temp_dir().join(format!("rcraft-feedback-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(feedback::FILE);
        let old = b"## 1 | 2026-12-05 | Missing | new\nCaf\xe9\n";
        std::fs::write(&file, old).unwrap();
        let mut w = FeedbackWindow::default();
        w.open(Some(&file), "");
        assert!(w
            .problem
            .as_deref()
            .is_some_and(|p| p.contains("not UTF-8")));
        w.set_text(Kind::Missing, "a new note");
        w.save(Some(&file));
        assert!(w
            .message
            .as_deref()
            .is_some_and(|m| m.starts_with("Not saved")));
        assert_eq!(std::fs::read(&file).unwrap(), old);
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            w.show(ctx, Some(file.clone()))
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
