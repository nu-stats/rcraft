//! Edit > Preferences (P9.3): the settings kept between runs, and the window
//! that changes them.
//!
//! The file lives in RCraft's own folder (`preferences.txt`, one `key=value`
//! line each), the way the recent-files list does. Keeping preferences is a
//! convenience, so nothing here fails loudly: a missing, unreadable or damaged
//! file means the defaults (a bad line costs only that setting), and a file
//! that cannot be saved leaves the preference in force for this run.

use std::path::PathBuf;

use crate::look::{self, Accent, Palette};
use eframe::egui::{self, RichText};
use rcraft_engine::package_index::snapshot_mirror;
use rcraft_rcodegen::dialog::Style;
use rcraft_rhost::library::app_data_dir;
use rcraft_rhost::Env;

/// The body text size the window starts with, in points.
pub const DEFAULT_FONT_SIZE: f32 = 14.0;
pub const MIN_FONT_SIZE: f32 = 10.0;
pub const MAX_FONT_SIZE: f32 = 24.0;

/// How many decimals the numbers in Results show unless chosen, and the
/// range offered (the owner, 2026-12-05).
pub const DEFAULT_DECIMALS: u8 = 2;
pub const MIN_DECIMALS: u8 = 2;
pub const MAX_DECIMALS: u8 = 5;

/// Light, dark, or whichever the computer is using.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Theme::System => "Match the system",
            Theme::Light => "Light",
            Theme::Dark => "Dark",
        }
    }

    pub fn egui(self) -> egui::ThemePreference {
        match self {
            Theme::System => egui::ThemePreference::System,
            Theme::Light => egui::ThemePreference::Light,
            Theme::Dark => egui::ThemePreference::Dark,
        }
    }

    pub fn of(pref: egui::ThemePreference) -> Theme {
        match pref {
            egui::ThemePreference::System => Theme::System,
            egui::ThemePreference::Light => Theme::Light,
            egui::ThemePreference::Dark => Theme::Dark,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    fn from_key(text: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.key() == text)
    }
}

fn style_key(style: Style) -> &'static str {
    match style {
        Style::Base => "base",
        Style::Tidyverse => "tidyverse",
    }
}

fn style_from_key(text: &str) -> Option<Style> {
    [Style::Base, Style::Tidyverse]
        .into_iter()
        .find(|s| style_key(*s) == text)
}

/// The settings, and where they are kept (nowhere, for a run that keeps none).
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    /// The code style every dialog opens in, when it offers it.
    pub style: Style,
    /// A dated CRAN snapshot (`YYYY-MM-DD`) packages are installed from; `None`
    /// uses the mirror chosen in the Packages window.
    pub snapshot: Option<String>,
    pub theme: Theme,
    /// The colour added to the window (Orange unless chosen).
    pub accent: Accent,
    /// The body text size in points.
    pub font_size: f32,
    /// How many decimals the numbers in Results show; `None` until the
    /// question on the first run is answered (shown as the default).
    pub decimals: Option<u8>,
    file: Option<PathBuf>,
    /// Kept in the browser's own storage (the browser edition) instead of a file.
    browser: bool,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            style: Style::default(),
            snapshot: None,
            theme: Theme::default(),
            accent: Accent::default(),
            font_size: DEFAULT_FONT_SIZE,
            decimals: None,
            file: None,
            browser: false,
        }
    }
}

/// The storage key of the browser edition's preferences.
const KEY: &str = "preferences";

/// Where the preferences are kept on this machine.
pub fn prefs_file(env: &Env) -> Option<PathBuf> {
    app_data_dir(env).map(|d| d.join("preferences.txt"))
}

impl Prefs {
    /// The preferences kept in `file` (the defaults when there is none, or it
    /// cannot be read). With `None` they live in memory only.
    pub fn at(file: Option<PathBuf>) -> Prefs {
        let mut prefs = Prefs {
            file,
            ..Prefs::default()
        };
        if let Some(bytes) = prefs.file.as_ref().and_then(|f| std::fs::read(f).ok()) {
            // a file that is not text is a damaged one
            if let Ok(text) = String::from_utf8(bytes) {
                prefs.read(&text);
            }
        }
        prefs
    }

    /// The preferences for this machine. Tests never read the user's own.
    pub fn load(env: &Env) -> Prefs {
        if cfg!(test) {
            return Prefs::default();
        }
        if crate::platform::store_kept() {
            return Prefs::in_browser();
        }
        Prefs::at(prefs_file(env))
    }

    /// The preferences kept in the browser's storage (the defaults when
    /// there are none).
    fn in_browser() -> Prefs {
        let mut prefs = Prefs {
            browser: true,
            ..Prefs::default()
        };
        if let Some(text) = crate::platform::store_get(KEY) {
            prefs.read(&text);
        }
        prefs
    }

    /// Takes each good `key=value` line; a bad line or a key not known leaves
    /// that setting as it was.
    fn read(&mut self, text: &str) {
        let mut linen = false;
        for line in text.lines().take(100) {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "style" => {
                    if let Some(s) = style_from_key(value) {
                        self.style = s;
                    }
                }
                "snapshot" => {
                    if snapshot_mirror(value).is_ok() {
                        self.snapshot = Some(value.to_string());
                    }
                }
                "theme" => {
                    if let Some(t) = Theme::from_key(value) {
                        self.theme = t;
                    }
                }
                "accent" => {
                    if let Some(a) = Accent::from_key(value) {
                        self.accent = a;
                    }
                }
                "font_size" => {
                    if let Some(size) = value.parse::<f32>().ok().and_then(valid_size) {
                        self.font_size = size;
                    }
                }
                "decimals" => {
                    if let Some(n) = value
                        .parse::<u8>()
                        .ok()
                        .filter(|n| (MIN_DECIMALS..=MAX_DECIMALS).contains(n))
                    {
                        self.decimals = Some(n);
                    }
                }
                "look" => linen = value == "linen",
                _ => {}
            }
        }
        // a file kept before the linen look has Teal, the old default, which
        // cannot be told from a choice: it takes the new default
        if !linen && self.accent == Accent::Teal {
            self.accent = Accent::default();
        }
    }

    fn text(&self) -> String {
        let mut text = format!(
            "look=linen\nstyle={}\ntheme={}\naccent={}\nfont_size={}\n",
            style_key(self.style),
            self.theme.key(),
            self.accent.key(),
            self.font_size
        );
        if let Some(date) = &self.snapshot {
            text.push_str(&format!("snapshot={date}\n"));
        }
        if let Some(n) = self.decimals {
            text.push_str(&format!("decimals={n}\n"));
        }
        text
    }

    /// Writes the file; false when it could not be (the preference stays in
    /// force for this run).
    pub fn save(&self) -> bool {
        if self.browser {
            return crate::platform::store_put(KEY, &self.text());
        }
        let Some(file) = &self.file else { return true };
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // write beside it and rename, so a crash cannot leave half a file
        let temp = file.with_extension("tmp");
        if std::fs::write(&temp, self.text()).is_ok() && std::fs::rename(&temp, file).is_ok() {
            true
        } else {
            let _ = std::fs::remove_file(&temp);
            false
        }
    }

    /// Back to the defaults (and saved so).
    pub fn reset(&mut self) {
        *self = Prefs {
            file: self.file.take(),
            browser: self.browser,
            ..Prefs::default()
        };
        self.save();
    }

    /// How many decimals the numbers in Results show.
    pub fn decimals_shown(&self) -> u8 {
        self.decimals.unwrap_or(DEFAULT_DECIMALS)
    }

    /// Whether these preferences are kept in a file (not a test's or a
    /// picture's, which live in memory only).
    pub fn is_kept(&self) -> bool {
        self.file.is_some() || self.browser
    }

    /// The dated repository packages install from, when a snapshot is set.
    pub fn snapshot_repository(&self) -> Option<String> {
        self.snapshot
            .as_deref()
            .and_then(|d| snapshot_mirror(d).ok())
    }
}

/// A size in points the window can use: finite and between the limits.
fn valid_size(size: f32) -> Option<f32> {
    (size.is_finite() && (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&size)).then_some(size)
}

/// The slider for how many decimals Results shows; true when it moved.
pub fn decimals_slider(ui: &mut egui::Ui, prefs: &mut Prefs) -> bool {
    let mut n = prefs.decimals_shown();
    let moved = ui
        .add(egui::Slider::new(&mut n, MIN_DECIMALS..=MAX_DECIMALS).suffix(" decimals"))
        .on_hover_text("How many decimals the numbers in Results show; R keeps every digit")
        .changed();
    if moved {
        prefs.decimals = Some(n);
    }
    moved
}

/// The question asked once, on the first run: how many decimals Results
/// should show. Returns the number on the slider (Results shows it at once)
/// and whether the question was answered; the answer is then in `prefs`,
/// saved.
pub fn decimals_question(ctx: &egui::Context, prefs: &mut Prefs) -> (u8, bool) {
    let id = egui::Id::new("decimals-question");
    let mut n: u8 = ctx
        .data(|d| d.get_temp(id))
        .unwrap_or(DEFAULT_DECIMALS)
        .clamp(MIN_DECIMALS, MAX_DECIMALS);
    let pal = Palette::new(prefs.accent, ctx.style().visuals.dark_mode);
    let mut answered = false;
    egui::Window::new(look::window_title(ctx, "Numbers in Results"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -40.0))
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!(
                    "RCraft shows numbers with {DEFAULT_DECIMALS} decimals."
                ))
                .color(pal.text),
            );
            ui.label(RichText::new("Want more? R keeps every digit either way.").color(pal.dim));
            ui.add_space(10.0);
            ui.add(egui::Slider::new(&mut n, MIN_DECIMALS..=MAX_DECIMALS).suffix(" decimals"));
            ui.add_space(4.0);
            ui.label(
                RichText::new("You can change this later in Edit > Preferences.")
                    .small()
                    .color(pal.dim),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add(look::primary_button(&pal, "Done")).clicked() {
                    answered = true;
                }
                if ui.button(format!("Keep {DEFAULT_DECIMALS}")).clicked() {
                    n = DEFAULT_DECIMALS;
                    answered = true;
                }
            });
        });
    ctx.data_mut(|d| d.insert_temp(id, n));
    if answered {
        prefs.decimals = Some(n);
        prefs.save();
    }
    (n, answered)
}

/// What the app does after the window.
pub enum PrefsOut {
    /// Something changed: apply it (theme, font size, snapshot, style).
    Changed,
}

#[derive(Default)]
pub struct PrefsWindow {
    open: bool,
    /// The snapshot box as typed, before it is a date.
    snapshot_text: String,
    note: Option<String>,
}

impl PrefsWindow {
    pub fn open(&mut self, prefs: &Prefs) {
        self.open = true;
        self.snapshot_text = prefs.snapshot.clone().unwrap_or_default();
        self.note = None;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn show(&mut self, ctx: &egui::Context, prefs: &mut Prefs) -> Option<PrefsOut> {
        if !self.open {
            return None;
        }
        let mut out = None;
        let mut open = true;
        egui::Window::new("Preferences")
            .open(&mut open)
            .default_width(460.0)
            .show(ctx, |ui| self.body(ui, prefs, &mut out));
        if !open {
            self.open = false;
        }
        out
    }

    fn body(&mut self, ui: &mut egui::Ui, prefs: &mut Prefs, out: &mut Option<PrefsOut>) {
        let mut changed = false;
        egui::Grid::new("preferences")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Code style");
                ui.horizontal(|ui| {
                    for style in [Style::Base, Style::Tidyverse] {
                        changed |= ui
                            .selectable_value(&mut prefs.style, style, style.label())
                            .changed();
                    }
                });
                ui.end_row();

                let pal = Palette::new(prefs.accent, ui.visuals().dark_mode);
                ui.label("Theme");
                let saved_look = look::dropdown_begin(ui, &pal);
                egui::ComboBox::from_id_salt("pref-theme")
                    .selected_text(prefs.theme.label())
                    .show_ui(ui, |ui| {
                        for t in Theme::ALL {
                            changed |= ui
                                .selectable_value(&mut prefs.theme, t, t.label())
                                .changed();
                        }
                    });
                look::dropdown_end(ui, saved_look);
                ui.end_row();

                ui.label("Accent color");
                let saved_look = look::dropdown_begin(ui, &pal);
                egui::ComboBox::from_id_salt("pref-accent")
                    .selected_text(prefs.accent.name())
                    .show_ui(ui, |ui| {
                        for a in Accent::ALL {
                            let dot = RichText::new("●").color(a.color(ui.visuals().dark_mode));
                            ui.horizontal(|ui| {
                                ui.label(dot);
                                changed |= ui
                                    .selectable_value(&mut prefs.accent, a, a.name())
                                    .changed();
                            });
                        }
                    });
                look::dropdown_end(ui, saved_look);
                ui.end_row();

                ui.label("Font size");
                changed |= ui
                    .add(
                        egui::Slider::new(&mut prefs.font_size, MIN_FONT_SIZE..=MAX_FONT_SIZE)
                            .step_by(0.5)
                            .suffix(" pt"),
                    )
                    .changed();
                ui.end_row();

                ui.label("Decimals in Results");
                changed |= decimals_slider(ui, prefs);
                ui.end_row();

                // a browser installs from webR's package site, which has no dated snapshots
                if crate::platform::installs_from_cran() {
                    ui.label("Package snapshot");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.snapshot_text)
                                .hint_text("YYYY-MM-DD")
                                .desired_width(110.0),
                        );
                        if ui.button("Use").clicked() {
                            match self.snapshot_text.trim() {
                                "" => {
                                    prefs.snapshot = None;
                                    self.note = None;
                                    changed = true;
                                }
                                date => match snapshot_mirror(date) {
                                    Ok(_) => {
                                        prefs.snapshot = Some(date.to_string());
                                        self.note = None;
                                        changed = true;
                                    }
                                    Err(why) => self.note = Some(why),
                                },
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        let mut about = String::from(
            "The code style is where each dialog starts; a dialog that has only one style \
             keeps it, and the Code style box in a dialog still changes it for that run.",
        );
        if crate::platform::installs_from_cran() {
            about.push_str(
                " A package snapshot makes installs come from CRAN as it was on that date \
                 (Posit Package Manager); leave it empty to use the mirror chosen in Packages.",
            );
        }
        ui.label(RichText::new(about).small().weak());
        if let Some(date) = prefs.snapshot_repository() {
            ui.label(RichText::new(format!("Installing from {date}")).small());
        }
        if let Some(note) = &self.note {
            ui.colored_label(ui.visuals().error_fg_color, note);
        }
        ui.separator();
        if ui.button("Reset to defaults").clicked() {
            prefs.reset();
            self.snapshot_text.clear();
            self.note = None;
            *out = Some(PrefsOut::Changed);
            return;
        }
        if changed {
            if !prefs.save() {
                self.note = Some(
                    "The preferences could not be saved; they apply for this run only.".into(),
                );
            }
            *out = Some(PrefsOut::Changed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rcraft-prefs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("preferences.txt")
    }

    #[test]
    fn preferences_survive_a_restart() {
        let file = temp_file("restart");
        let mut p = Prefs::at(Some(file.clone()));
        assert_eq!(p, Prefs::at(Some(file.clone())), "no file is the defaults");
        assert_eq!(p.style, Style::Base);
        assert_eq!(p.theme, Theme::System);
        assert_eq!(p.font_size, DEFAULT_FONT_SIZE);
        assert_eq!(p.snapshot, None);

        p.style = Style::Tidyverse;
        p.theme = Theme::Dark;
        p.accent = Accent::Plum;
        p.font_size = 17.5;
        p.snapshot = Some("2025-03-15".into());
        assert!(p.save());
        // a new run reads what the last one wrote
        let again = Prefs::at(Some(file.clone()));
        assert_eq!(again, p);
        assert_eq!(
            again.snapshot_repository().as_deref(),
            Some("https://packagemanager.posit.co/cran/2025-03-15")
        );

        assert_eq!(again.accent, Accent::Plum);
        // reset goes back to the defaults (Orange), and stays there
        let mut reset = again.clone();
        reset.reset();
        assert_eq!(reset.accent, Accent::Orange);
        assert_eq!(
            Prefs::at(Some(file.clone())),
            Prefs {
                file: Some(file.clone()),
                ..Prefs::default()
            }
        );

        // a bad line costs only that setting; a bad file is the defaults
        std::fs::write(
            &file,
            "style=tidyverse\ntheme=purple\naccent=mauve\nfont_size=400\nsnapshot=yesterday\nfont_size\nx=1\n",
        )
        .expect("write");
        let partly = Prefs::at(Some(file.clone()));
        assert_eq!(partly.accent, Accent::Orange);
        assert_eq!(partly.style, Style::Tidyverse);
        assert_eq!(partly.theme, Theme::System);
        assert_eq!(partly.font_size, DEFAULT_FONT_SIZE);
        assert_eq!(partly.snapshot, None);
        std::fs::write(&file, [0xff, 0xfe, 0x00, 0x9f]).expect("write");
        let bad = Prefs::at(Some(file.clone()));
        assert_eq!(bad.style, Style::Base);
        assert_eq!(bad.theme, Theme::System);
        std::fs::write(&file, "font_size=NaN\nstyle=tidyverse\n").expect("write");
        assert_eq!(Prefs::at(Some(file.clone())).font_size, DEFAULT_FONT_SIZE);
        let _ = std::fs::remove_dir_all(file.parent().unwrap_or(&file));
    }

    #[test]
    fn snapshot_dates_are_checked() {
        assert!(snapshot_mirror("2025-03-15").is_ok());
        for bad in [
            "",
            "2025-3-15",
            "2025/03/15",
            "2025-13-01",
            "20250315",
            "2025-03-1x",
            "2099-01-01",
        ] {
            assert!(snapshot_mirror(bad).is_err(), "{bad}");
        }
        // a day to come is refused with a plain message, in the file too
        let why = snapshot_mirror("2099-01-01").unwrap_err();
        assert!(why.contains("in the future"), "{why}");
        let file = temp_file("future");
        let _ = std::fs::create_dir_all(file.parent().unwrap_or(&file));
        std::fs::write(&file, "snapshot=2099-01-01\n").expect("write");
        assert_eq!(Prefs::at(Some(file.clone())).snapshot, None);
        let _ = std::fs::remove_dir_all(file.parent().unwrap_or(&file));
    }

    #[test]
    fn an_unwritable_place_keeps_the_preference_for_the_run() {
        // a folder where the file should be: the save fails, the value stays
        let dir = temp_file("blocked");
        let _ = std::fs::create_dir_all(&dir);
        let mut p = Prefs::at(Some(dir.clone()));
        p.theme = Theme::Light;
        assert!(!p.save());
        assert_eq!(p.theme, Theme::Light);
        let _ = std::fs::remove_dir_all(dir.parent().unwrap_or(&dir));
    }

    #[test]
    fn the_old_teal_default_becomes_orange_once() {
        let file = temp_file("linen");
        let _ = std::fs::create_dir_all(file.parent().unwrap_or(&file));
        // kept before the linen look: Teal was only the old default
        std::fs::write(&file, "accent=teal\n").expect("write");
        assert_eq!(Prefs::at(Some(file.clone())).accent, Accent::Orange);
        // chosen after it: Teal stays
        std::fs::write(&file, "look=linen\naccent=teal\n").expect("write");
        assert_eq!(Prefs::at(Some(file.clone())).accent, Accent::Teal);
        // any other colour stays either way
        std::fs::write(&file, "accent=plum\n").expect("write");
        assert_eq!(Prefs::at(Some(file.clone())).accent, Accent::Plum);
        // a save marks the file, so Teal chosen now survives a restart
        let mut p = Prefs::at(Some(file.clone()));
        p.accent = Accent::Teal;
        assert!(p.save());
        assert_eq!(Prefs::at(Some(file.clone())).accent, Accent::Teal);
        let _ = std::fs::remove_dir_all(file.parent().unwrap_or(&file));
    }

    #[test]
    fn decimals_are_two_to_five() {
        let file = temp_file("decimals");
        let mut p = Prefs::at(Some(file.clone()));
        assert_eq!(p.decimals, None, "not asked yet");
        assert_eq!(p.decimals_shown(), 2);
        p.decimals = Some(4);
        assert!(p.save());
        let again = Prefs::at(Some(file.clone()));
        assert_eq!(again.decimals, Some(4));
        assert_eq!(again.decimals_shown(), 4);
        for bad in ["decimals=1", "decimals=6", "decimals=x", "decimals="] {
            std::fs::write(&file, format!("{bad}\n")).expect("write");
            assert_eq!(Prefs::at(Some(file.clone())).decimals, None, "{bad}");
        }
        assert!(!Prefs::at(None).is_kept());
        assert!(Prefs::at(Some(file.clone())).is_kept());
        let _ = std::fs::remove_dir_all(file.parent().unwrap_or(&file));
    }
}
