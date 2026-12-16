//! Packages > Plugins (P9.2): the plugin files in RCraft's plugins folder, with
//! Import (a checked copy in), Export (a copy out, unchanged) and Remove (the
//! file moves to the folder's `removed` folder, it is never deleted).
//!
//! The window reads and changes files only through `catalog::plugin`; the
//! checks live there. A change is reported to the app, which reads the plugins
//! folder again so the menus follow.

use crate::platform::PickLater;
use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};
use rcraft_catalog::plugin::{self, Installed};

/// What the app does after the window.
pub enum PluginsOut {
    /// A file came in or went out of the folder: read the folder again, and
    /// say this in Results.
    Changed(String),
}

#[derive(Default)]
pub struct PluginsWindow {
    open: bool,
    rows: Vec<Installed>,
    /// What the last Import, Export or Remove said.
    message: Option<String>,
    /// A file whose Remove waits for a yes.
    confirm: Option<String>,
}

impl PluginsWindow {
    pub fn open(&mut self, dir: Option<&Path>) {
        self.open = true;
        self.message = None;
        self.confirm = None;
        self.refresh(dir);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    fn refresh(&mut self, dir: Option<&Path>) {
        self.rows = dir.map(plugin::list_dir).unwrap_or_default();
    }

    /// Draws the window. `installed` is the installed R packages when R has
    /// listed them (`None` before that).
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        dir: Option<&Path>,
        installed: Option<&[String]>,
    ) -> Option<PluginsOut> {
        if !self.open {
            return None;
        }
        let mut out = None;
        let mut open = true;
        egui::Window::new("Plugins")
            .open(&mut open)
            .default_width(620.0)
            .show(ctx, |ui| {
                self.body(ui, dir, installed, &mut out);
            });
        if !open {
            self.open = false;
        }
        out
    }

    fn body(
        &mut self,
        ui: &mut egui::Ui,
        dir: Option<&Path>,
        installed: Option<&[String]>,
        out: &mut Option<PluginsOut>,
    ) {
        let Some(dir) = dir else {
            ui.label("RCraft cannot tell where plugins are kept on this computer.");
            return;
        };
        ui.label(
            RichText::new(format!(
                "Each .toml file in {} is one menu entry.",
                dir.display()
            ))
            .weak(),
        );
        ui.horizontal(|ui| {
            if ui
                .button("Import…")
                .on_hover_text("Copy a plugin file in, after checking it")
                .clicked()
            {
                if let Some(from) = crate::platform::FileDialog::new()
                    .set_title("Import a plugin")
                    .add_filter("Plugin file", &["toml"])
                    .pick_file()
                {
                    self.import(dir, &from, out);
                }
            }
            if ui
                .button("Refresh")
                .on_hover_text("Read the folder again")
                .clicked()
            {
                self.refresh(Some(dir));
            }
        });
        if let Some(message) = &self.message {
            ui.label(message.as_str());
        }
        ui.separator();
        if self.rows.is_empty() {
            ui.label("No plugins yet. Import one, or put a .toml file in the folder.");
            return;
        }
        let mut export: Option<String> = None;
        let mut remove: Option<String> = None;
        let mut confirmed: Option<String> = None;
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                for row in &self.rows {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&row.file);
                            if !row.menu.is_empty() {
                                ui.label(&row.menu);
                            }
                        });
                        if let Some(problem) = &row.problem {
                            ui.colored_label(ui.visuals().error_fg_color, problem);
                        } else if row.needs.is_empty() {
                            ui.label(RichText::new("Needs no packages.").weak());
                        } else {
                            let parts: Vec<String> = row
                                .needs
                                .iter()
                                .map(|n| format!("{n} ({})", package_state(n, installed)))
                                .collect();
                            ui.label(format!("Needs {}", parts.join(", ")));
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .button("Export…")
                                .on_hover_text("Write a copy of this file where you choose")
                                .clicked()
                            {
                                export = Some(row.file.clone());
                            }
                            if self.confirm.as_deref() == Some(row.file.as_str()) {
                                ui.label(format!(
                                    "Move it to {}?",
                                    Path::new(plugin::REMOVED_FOLDER).display()
                                ));
                                if ui.button("Remove").clicked() {
                                    confirmed = Some(row.file.clone());
                                }
                                if ui.button("Keep").clicked() {
                                    remove = Some(String::new());
                                }
                            } else if ui
                                .button("Remove…")
                                .on_hover_text(
                                    "Moves the file to the removed folder; it is not deleted",
                                )
                                .clicked()
                            {
                                remove = Some(row.file.clone());
                            }
                        });
                    });
                }
            });
        if let Some(file) = export {
            self.export(dir, &file);
        }
        match remove {
            Some(file) if file.is_empty() => self.confirm = None,
            Some(file) => self.confirm = Some(file),
            None => {}
        }
        if let Some(file) = confirmed {
            self.confirm = None;
            match plugin::remove(dir, &file) {
                Ok(to) => {
                    let say = format!(
                        "{file} moved to {}. It is not deleted: move it back to use it again.",
                        to.display()
                    );
                    self.message = Some(say.clone());
                    *out = Some(PluginsOut::Changed(say));
                }
                Err(why) => self.message = Some(why),
            }
            self.refresh(Some(dir));
        }
    }

    fn import(&mut self, dir: &Path, from: &Path, out: &mut Option<PluginsOut>) {
        match plugin::import(dir, from) {
            Ok(name) => {
                let say = format!("{name} imported into {}.", dir.display());
                self.message = Some(say.clone());
                *out = Some(PluginsOut::Changed(say));
            }
            Err(why) => self.message = Some(format!("Not imported: {why}")),
        }
        self.refresh(Some(dir));
    }

    fn export(&mut self, dir: &Path, file: &str) {
        let Some(to) = crate::platform::FileDialog::new()
            .set_title("Export a plugin")
            .add_filter("Plugin file", &["toml"])
            .set_file_name(file)
            .save_file_or_name()
        else {
            return;
        };
        // a browser downloads the file (the plugin file is read from where R can see it)
        if crate::platform::saves_as_download() {
            let from = dir.join(file);
            self.message = Some(match crate::platform::read_file(&from) {
                Ok(bytes) => match crate::platform::write_file(&to, &bytes) {
                    Ok(()) => format!("{file} downloaded, unchanged."),
                    Err(why) => format!("Not exported: {why}"),
                },
                Err(why) => format!("Not exported: {file} cannot be read ({why})."),
            });
            return;
        }
        let to: PathBuf = if to.extension().is_some() {
            to
        } else {
            to.with_extension("toml")
        };
        self.message = Some(match plugin::export(dir, file, &to) {
            Ok(()) => format!("{file} written to {}, unchanged.", to.display()),
            Err(why) => format!("Not exported: {why}"),
        });
    }
}

fn package_state(name: &str, installed: Option<&[String]>) -> &'static str {
    match installed {
        None => "not checked yet",
        Some(list) if list.iter().any(|n| n == name) => "installed",
        Some(_) => "not installed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_is_installed_when_r_listed_it() {
        let list = vec!["MASS".to_string()];
        assert_eq!(package_state("MASS", Some(&list)), "installed");
        assert_eq!(package_state("lme4", Some(&list)), "not installed");
        assert_eq!(package_state("MASS", None), "not checked yet");
    }

    #[test]
    fn the_window_lists_what_the_folder_holds() {
        let dir = std::env::temp_dir().join(format!("rcraft-plugwin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        assert!(std::fs::write(
            dir.join("a.toml"),
            "menu = \"Packages > Tools > Info\"\nneeds = [\"MASS\"]\ncode = \"sessionInfo()\"\n"
        )
        .is_ok());
        let mut w = PluginsWindow::default();
        w.open(Some(&dir));
        let rows = w.rows.clone();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(w.is_open());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].menu, "Packages > Tools > Info");
        assert_eq!(rows[0].needs, ["MASS"]);
    }
}
