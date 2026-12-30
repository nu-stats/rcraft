//! Run my do-file (Phase 2C): File > Run do-file…, or a `.do` file dropped on
//! the window. The do-file is read, never changed, and gone through first
//! without R (the scan: what translates, what does not and why, the files it
//! names, what a run on R cannot do as Stata does). Run sends it to R a line
//! at a time, each Stata line beside its R, works out with R the values only
//! R knows (`local m = r(mean)`), and at the first problem asks whether to
//! stop or go on. Afterwards it can be saved as an R script, a Quarto
//! document or the run's log.
//!
//! The window only drives the translator (`statatr::dofile`) and the engine;
//! what each line means is decided there.

use crate::platform::PickLater;
use rcraft_core::platform::Instant;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{self, RichText};
use rcraft_engine::{CommandId, Engine, Item, Outcome, QueryId, Source};
use rcraft_statatr::dofile::{
    self, dry_run, status, DoFile, Event, FileRole, FileStatus, Files, Options, Ran, Run, Scan,
    Status,
};

use crate::look::Palette;
use crate::packages::PackageCheck;

/// Do-files read from disk (`do`, `run`, `include`); in a browser, from the
/// files the user gave.
struct Disk;

impl Files for Disk {
    fn read(&self, path: &str) -> Option<String> {
        crate::platform::read_file(Path::new(path))
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
    }
    fn exists(&self, path: &str) -> bool {
        crate::platform::exists(Path::new(path))
    }
}

static DISK: Disk = Disk;

/// Most lines with nothing for R (macros, loops) gone through in one frame.
const LINES_PER_FRAME: usize = 400;
/// How long a frame may spend moving a run on.
const FRAME_BUDGET: Duration = Duration::from_millis(12);

/// What the window asks of the app.
pub enum DoFileOut {
    /// Open the differences guide on this Stata line.
    Guide(String),
    /// The run left this data frame in memory: show it.
    Follow(String),
    /// A click on the file named in an asdoc `Click to Open File:` line.
    OpenDocument(String),
    /// Install the R packages the do-file needs (an ordinary command, so it
    /// shows in Results and in the log).
    Install(String),
}

/// What the run waits for.
enum Waiting {
    Nothing,
    /// `setwd()` to the folder the do-file runs in.
    Setup(CommandId),
    /// A line's R, with the helpers sent along with it: if R stops there
    /// (a line R cannot read runs nothing), they are sent again.
    Line {
        index: usize,
        id: CommandId,
        helpers: Vec<&'static str>,
    },
    Value(QueryId, Vec<&'static str>),
}

/// A problem the user is asked about: the line, and what went wrong.
struct Problem {
    index: usize,
    what: String,
}

struct Running {
    /// The session it runs in (a run waits while another one is shown).
    session: String,
    run: Option<Run<'static>>,
    /// The run, once it is done.
    done: Option<DoFile>,
    sent: BTreeSet<&'static str>,
    ran: Vec<Ran>,
    printed: Vec<String>,
    waiting: Waiting,
    problem: Option<Problem>,
    /// Go on past every problem without asking.
    go_on: bool,
    stopped: bool,
}

impl Running {
    fn lines(&self) -> (&[rcraft_statatr::data_r::Line], &[dofile::Origin]) {
        match (&self.done, &self.run) {
            (Some(d), _) => (&d.translation.lines, &d.origins),
            (None, Some(r)) => (r.lines(), r.origins()),
            _ => (&[], &[]),
        }
    }
}

#[derive(Default)]
pub struct DoFileWindow {
    open: bool,
    path: PathBuf,
    name: String,
    text: String,
    /// The folder it runs in (its own unless changed), with `/`.
    folder: String,
    /// Folders it names that are elsewhere here: from, to.
    map: Vec<(String, String)>,
    dry: DoFile,
    scan: Scan,
    running: Option<Running>,
    selected: Option<usize>,
    message: Option<String>,
    /// Whether R has the packages the translation calls, and the card that
    /// offers to install the missing ones.
    packages: PackageCheck,
}

fn slashes(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

impl DoFileWindow {
    /// Whether a run is going on (or waits for an answer).
    pub fn is_running(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|r| r.done.is_none() && !r.stopped)
    }

    /// Running and not waiting for the user at a problem.
    pub fn is_moving(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|r| r.done.is_none() && !r.stopped && r.problem.is_none())
    }

    /// Reads a do-file and scans it.
    pub fn open_file(&mut self, path: &Path) {
        match crate::platform::read_file(path) {
            Ok(bytes) => {
                self.text = String::from_utf8_lossy(&bytes).into_owned();
                self.path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
                self.name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.folder = self.path.parent().map(slashes).unwrap_or_default();
                self.map.clear();
                self.packages = PackageCheck::for_asker("do-file");
                self.running = None;
                self.selected = None;
                self.message = None;
                self.rescan();
                self.open = true;
            }
            Err(e) => {
                self.message = Some(format!("{}: {e}", path.display()));
                self.open = true;
            }
        }
    }

    fn options(&self) -> Options {
        Options {
            name: self.name.clone(),
            folder: self.folder.clone(),
            map: self.map.clone(),
            temp_folder: slashes(&rcraft_core::platform::scratch_dir().join("RCraft-Stata")),
        }
    }

    fn rescan(&mut self) {
        self.dry = dry_run(&self.text, &DISK, self.options());
        self.scan = dofile::scan(&self.dry);
    }

    /// The scan, in words (the headless picture and tests read it).
    pub fn scan_text(&self) -> String {
        self.scan.text(&self.name)
    }

    fn start(&mut self, session: &str) {
        self.rescan();
        self.running = Some(Running {
            session: session.to_string(),
            run: Some(Run::new(&self.text, &DISK, self.options())),
            done: None,
            sent: BTreeSet::new(),
            ran: Vec::new(),
            printed: Vec::new(),
            waiting: Waiting::Nothing,
            problem: None,
            go_on: false,
            stopped: false,
        });
        self.selected = None;
    }

    /// Moves the run on as far as R lets it for a few milliseconds; called
    /// every frame. Each line R runs is a short trip, so waiting a frame for
    /// each made a long do-file take minutes where R needed seconds.
    pub fn poll(&mut self, engine: &mut Engine, session: &str) -> Option<DoFileOut> {
        // R is asked about the packages while the window is open and no run
        // is going (an install from the card is a run of its own)
        if self.open && !self.is_running() {
            let needed = self.scan.packages.clone();
            self.packages.service(engine, &needed);
        }
        let until = Instant::now() + FRAME_BUDGET;
        loop {
            let out = self.step(engine, session);
            let going = self.running.as_ref().is_some_and(|r| {
                r.session == session && r.done.is_none() && !r.stopped && r.problem.is_none()
            });
            let now = Instant::now();
            if out.is_some() || !going || now >= until {
                return out;
            }
            engine.poll((until - now).min(Duration::from_millis(4)));
        }
    }

    /// One move of the run: what R finished, then the next lines.
    fn step(&mut self, engine: &mut Engine, session: &str) -> Option<DoFileOut> {
        let folder = self.folder.clone();
        let r = self.running.as_mut()?;
        if r.session != session || r.done.is_some() || r.stopped || r.problem.is_some() {
            return None;
        }
        // what it waits for
        match std::mem::replace(&mut r.waiting, Waiting::Nothing) {
            Waiting::Nothing => {}
            Waiting::Setup(id) => match outcome(engine, id) {
                None => {
                    r.waiting = Waiting::Setup(id);
                    return None;
                }
                Some(Outcome::Ok) => r.waiting = Waiting::Nothing,
                Some(_) => {
                    r.stopped = true;
                    let (_, error) = printed(engine, id);
                    self.message = Some(format!("R could not go to {folder}: {error}"));
                    return None;
                }
            },
            Waiting::Line { index, id, helpers } => {
                let Some(o) = outcome(engine, id) else {
                    r.waiting = Waiting::Line { index, id, helpers };
                    return None;
                };
                if o != Outcome::Ok {
                    for h in &helpers {
                        r.sent.remove(h);
                    }
                }
                let (text, error) = printed(engine, id);
                if let Some(p) = r.printed.get_mut(index) {
                    *p = text;
                }
                r.waiting = Waiting::Nothing;
                if o != Outcome::Ok {
                    let why = if error.is_empty() {
                        format!("{o:?}")
                    } else {
                        error
                    };
                    if let Some(x) = r.ran.get_mut(index) {
                        *x = Ran::Error(why.clone());
                    }
                    if !r.go_on {
                        r.problem = Some(Problem {
                            index,
                            what: format!("R stopped with an error: {why}"),
                        });
                        return None;
                    }
                }
            }
            Waiting::Value(q, helpers) => {
                let Some(answer) = engine.query_result(q) else {
                    r.waiting = Waiting::Value(q, helpers);
                    return None;
                };
                if !answer.ok {
                    for h in &helpers {
                        r.sent.remove(h);
                    }
                }
                let given = if answer.ok {
                    Ok(answer.text.clone())
                } else {
                    Err(format!(
                        "R could not work the value out: {}",
                        answer.text.trim()
                    ))
                };
                if let Some(run) = r.run.as_mut() {
                    run.give(given);
                }
                r.waiting = Waiting::Nothing;
            }
        }
        if engine.is_working() {
            return None;
        }
        if r.ran.is_empty() && matches!(r.waiting, Waiting::Nothing) && r.printed.is_empty() {
            // first, R goes to the folder the do-file runs in (once)
            if !folder.is_empty() && r.sent.insert("setwd") {
                let code = format!("setwd({})", r_string(&folder));
                match engine.submit(Source::Script, &code) {
                    Ok(id) => r.waiting = Waiting::Setup(id),
                    Err(e) => {
                        r.stopped = true;
                        self.message = Some(e.to_string());
                    }
                }
                return None;
            }
        }
        for _ in 0..LINES_PER_FRAME {
            let run = r.run.as_mut()?;
            // each line made so far, in order, before the run goes on
            let index = r.ran.len();
            if let Some(line) = run.lines().get(index).cloned() {
                let (code, helpers) = helpers_code(run, &r.sent);
                r.printed.push(String::new());
                match &line.result {
                    Err(e) => {
                        r.ran.push(Ran::Skipped);
                        if !r.go_on {
                            r.problem = Some(Problem {
                                index,
                                what: format!("not translated: {}", e.reason),
                            });
                            return None;
                        }
                    }
                    Ok(rc) if rc.code.is_empty() && helpers.is_empty() => r.ran.push(Ran::Ok),
                    Ok(_) => {
                        let code = code + &line.script();
                        r.ran.push(Ran::Ok);
                        r.sent.extend(helpers.iter().copied());
                        match engine.submit(Source::Script, &code) {
                            Ok(id) => r.waiting = Waiting::Line { index, id, helpers },
                            Err(e) => {
                                r.stopped = true;
                                self.message = Some(e.to_string());
                            }
                        }
                        return None;
                    }
                }
                continue;
            }
            match run.next_event() {
                Event::Line => {}
                Event::Ask(v) => {
                    let (code, helpers) = helpers_code(run, &r.sent);
                    let code = code + &v.code;
                    r.sent.extend(helpers.iter().copied());
                    r.waiting = Waiting::Value(engine.query(&code), helpers);
                    return None;
                }
                Event::Done => {
                    let done = r.run.take().map(Run::finish).unwrap_or_default();
                    let data = done.translation.data.clone();
                    r.done = Some(done);
                    return data.map(DoFileOut::Follow);
                }
            }
        }
        None
    }

    /// The user's answer at a problem.
    fn answer(&mut self, choice: Choice) {
        let Some(r) = self.running.as_mut() else {
            return;
        };
        r.problem = None;
        match choice {
            Choice::Stop => r.stopped = true,
            Choice::GoOn => {}
            Choice::GoOnAlways => r.go_on = true,
        }
    }

    fn ran_and_printed(&self) -> (Vec<Ran>, Vec<String>) {
        match &self.running {
            Some(r) => (r.ran.clone(), r.printed.clone()),
            None => (Vec::new(), Vec::new()),
        }
    }

    /// What the files written afterwards are made from: the run if there was
    /// one (with the values R worked out), else the scan.
    fn document(&self) -> DoFile {
        match &self.running {
            Some(Running { done: Some(d), .. }) => d.clone(),
            Some(Running { run: Some(r), .. }) => r.snapshot(),
            _ => self.dry.clone(),
        }
    }

    fn stem(&self) -> String {
        Path::new(&self.name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "dofile".into())
    }

    fn save(&mut self, what: Save) {
        let (ext, title) = match what {
            Save::R => ("R", "Save as R script"),
            Save::Quarto => ("qmd", "Save as Quarto"),
            Save::Log => ("log", "Save the run's log"),
        };
        let suggested = match what {
            Save::Log => format!("{}-rcraft.log", self.stem()),
            _ => format!("{}.{ext}", self.stem()),
        };
        let mut chooser = crate::platform::FileDialog::new()
            .set_title(title)
            .set_file_name(&suggested)
            .add_filter(ext, &[ext]);
        if let Some(dir) = self.path.parent() {
            chooser = chooser.set_directory(dir);
        }
        let Some(to) = chooser.save_file_or_name() else {
            return;
        };
        let text = self.saved_text(what);
        self.message = Some(match crate::platform::write_file(&to, text.as_bytes()) {
            Ok(()) => format!("Saved {}.", to.display()),
            Err(e) => format!("{}: {e}", to.display()),
        });
    }

    fn saved_text(&self, what: Save) -> String {
        let d = self.document();
        match what {
            Save::R => dofile::r_script(&d, &self.name, &self.folder),
            Save::Quarto => dofile::quarto(&d, &self.name),
            Save::Log => {
                let (ran, printed) = self.ran_and_printed();
                dofile::report(&d, &self.name, &ran, &printed)
            }
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, pal: &Palette, session: &str) -> Option<DoFileOut> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut out = None;
        let title = if self.name.is_empty() {
            "Run do-file".to_string()
        } else {
            format!("Run do-file: {}", self.name)
        };
        egui::Window::new(title)
            .id(egui::Id::new("rcraft-dofile-window"))
            .open(&mut open)
            // never wider or taller than the window (SW22)
            .default_size([
                960.0_f32.min(crate::look::window_room(ctx).x),
                600.0_f32.min(crate::look::window_room(ctx).y),
            ])
            .max_size(crate::look::window_room(ctx))
            .resizable(true)
            .show(ctx, |ui| {
                out = self.body(ui, pal, session);
            });
        if !open {
            self.open = false;
        }
        out
    }

    fn body(&mut self, ui: &mut egui::Ui, pal: &Palette, session: &str) -> Option<DoFileOut> {
        let mut out = None;
        if self.name.is_empty() {
            if let Some(m) = &self.message {
                ui.colored_label(pal.error, m);
            }
            return None;
        }
        ui.label(RichText::new(self.path.display().to_string()).color(pal.dim));
        let running = self.is_running();
        // wraps, so a long folder never makes the window wider than the screen (SW22)
        ui.horizontal_wrapped(|ui| {
            ui.label("Runs in:");
            ui.monospace(&self.folder);
            if ui
                .add_enabled(!running, egui::Button::new("Change…"))
                .clicked()
            {
                if let Some(dir) = crate::platform::FileDialog::new()
                    .set_title("The folder the do-file runs in")
                    .set_directory(&self.folder)
                    .pick_folder()
                {
                    self.folder = slashes(&dir);
                    self.rescan();
                }
            }
        });
        self.missing_files(ui, pal, running);
        if !running {
            let needed = self.scan.packages.clone();
            if let Some(code) = self.packages.panel(ui, pal, &needed, &|_| None) {
                out = Some(DoFileOut::Install(code));
            }
        }
        egui::CollapsingHeader::new("What it holds")
            .default_open(self.running.is_none())
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("dofile-scan")
                    .max_height(160.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(self.scan_text()).monospace().size(12.0));
                    });
            });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if running {
                if ui.button("Stop").clicked() {
                    self.answer(Choice::Stop);
                }
            } else if ui.button("Run on R").clicked() {
                self.start(session);
            }
            if ui.button("Save as R script…").clicked() {
                self.save(Save::R);
            }
            if ui.button("Save as Quarto…").clicked() {
                self.save(Save::Quarto);
            }
            let ran = self.running.is_some();
            if ui
                .add_enabled(ran, egui::Button::new("Save log…"))
                .clicked()
            {
                self.save(Save::Log);
            }
            if ui.button("Copy summary").clicked() {
                ui.ctx().copy_text(self.scan_text());
            }
        });
        if let Some(m) = &self.message {
            ui.label(RichText::new(m).color(pal.dim));
        }
        self.progress(ui, pal);
        if let Some(choice) = self.problem_choice(ui, pal) {
            self.answer(choice);
        }
        ui.separator();
        if let Some(g) = self.lines_list(ui, pal) {
            out = Some(g);
        }
        out
    }

    fn missing_files(&mut self, ui: &mut egui::Ui, pal: &Palette, running: bool) {
        let missing: Vec<dofile::FileRef> = self
            .scan
            .files
            .iter()
            .filter(|f| f.status == FileStatus::Missing && f.role != FileRole::Write)
            .cloned()
            .collect();
        if missing.is_empty() {
            return;
        }
        ui.label(RichText::new("Not found on this machine:").color(pal.warning));
        let mut mapped: Option<(String, String)> = None;
        for f in missing.iter().take(12) {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(&f.path);
                let absolute = is_absolute(&f.written);
                if absolute
                    && ui
                        .add_enabled(!running, egui::Button::new("Find its folder…"))
                        .on_hover_text("Choose where that folder is on this machine; the do-file is not changed")
                        .clicked()
                {
                    let from = parent(&f.path);
                    if let Some(dir) = crate::platform::FileDialog::new()
                        .set_title(format!("Where is {from}?"))
                        .pick_folder()
                    {
                        mapped = Some((from, slashes(&dir)));
                    }
                } else if !absolute {
                    ui.label(
                        RichText::new("(looked for in the folder the do-file is in at that line)")
                            .color(pal.dim),
                    );
                }
            });
        }
        if missing.len() > 12 {
            ui.label(RichText::new(format!("and {} more", missing.len() - 12)).color(pal.dim));
        }
        if let Some(m) = mapped {
            self.map.push(m);
            self.rescan();
        }
    }

    fn progress(&self, ui: &mut egui::Ui, pal: &Palette) {
        let Some(r) = &self.running else {
            return;
        };
        let (lines, origins) = r.lines();
        let errors = r.ran.iter().filter(|x| matches!(x, Ran::Error(_))).count();
        let skipped = r.ran.iter().filter(|x| matches!(x, Ran::Skipped)).count();
        let notes = lines
            .iter()
            .zip(origins)
            .zip(&r.ran)
            .filter(|((l, o), x)| **x == Ran::Ok && status(l, o) == Status::Notes)
            .count();
        let ok = r.ran.iter().filter(|x| **x == Ran::Ok).count();
        let state = if r.done.is_some() {
            "Done"
        } else if r.stopped {
            "Stopped"
        } else if r.problem.is_some() {
            "Waiting for you"
        } else {
            "Running"
        };
        ui.label(
            RichText::new(format!(
                "{state}: {} lines{}; {ok} ran ({notes} with a note), {errors} stopped with an error in R, {skipped} not run.",
                lines.len(),
                if r.done.is_some() { "" } else { " so far" }
            ))
            .color(if errors > 0 { pal.warning } else { pal.text }),
        );
    }

    fn problem_choice(&self, ui: &mut egui::Ui, pal: &Palette) -> Option<Choice> {
        let r = self.running.as_ref()?;
        let p = r.problem.as_ref()?;
        let (lines, _) = r.lines();
        let stata = lines
            .get(p.index)
            .map(|l| l.stata.clone())
            .unwrap_or_default();
        let mut choice = None;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(RichText::new(format!(". {stata}")).monospace());
            ui.colored_label(pal.warning, &p.what);
            ui.label(
                RichText::new(
                    "Stata would have run this line, so what comes after it may differ from Stata's results.",
                )
                .color(pal.dim),
            );
            ui.horizontal(|ui| {
                if ui.button("Stop here").clicked() {
                    choice = Some(Choice::Stop);
                }
                if ui.button("Go on").clicked() {
                    choice = Some(Choice::GoOn);
                }
                if ui.button("Go on without asking").clicked() {
                    choice = Some(Choice::GoOnAlways);
                }
            });
        });
        choice
    }

    fn lines_list(&mut self, ui: &mut egui::Ui, pal: &Palette) -> Option<DoFileOut> {
        let mut out = None;
        let (lines, origins, ran): (Vec<_>, Vec<_>, Vec<Option<Ran>>) = match &self.running {
            Some(r) => {
                let (l, o) = r.lines();
                (
                    l.to_vec(),
                    o.to_vec(),
                    (0..l.len()).map(|i| r.ran.get(i).cloned()).collect(),
                )
            }
            None => (
                self.dry.translation.lines.clone(),
                self.dry.origins.clone(),
                vec![None; self.dry.translation.lines.len()],
            ),
        };
        let row_h = ui.text_style_height(&egui::TextStyle::Monospace) + 4.0;
        let detail_h = if self.selected.is_some() { 150.0 } else { 0.0 };
        let list_h = (ui.available_height() - detail_h - 8.0).max(row_h * 4.0);
        egui::ScrollArea::vertical()
            .id_salt("dofile-lines")
            .max_height(list_h)
            .auto_shrink([false, false])
            .show_rows(ui, row_h, lines.len(), |ui, rows| {
                for i in rows {
                    let (Some(line), Some(origin)) = (lines.get(i), origins.get(i)) else {
                        continue;
                    };
                    let (glyph, colour) = match ran.get(i).cloned().flatten() {
                        Some(Ran::Ok) => match status(line, origin) {
                            Status::Notes => ("note ", pal.warning),
                            _ => ("ran  ", pal.accent),
                        },
                        Some(Ran::Error(_)) => ("error", pal.error),
                        Some(Ran::Skipped) => ("skip ", pal.warning),
                        Some(Ran::NotReached) => ("     ", pal.dim),
                        None => match status(line, origin) {
                            Status::Clean | Status::ByRcraft => ("     ", pal.dim),
                            Status::Notes => ("note ", pal.warning),
                            Status::Not => ("not  ", pal.error),
                            Status::Later => ("later", pal.dim),
                        },
                    };
                    let right = match &line.result {
                        Ok(r) if !r.code.is_empty() => {
                            r.code.lines().next().unwrap_or("").to_string()
                        }
                        Ok(_) => origin.info.clone().unwrap_or_default(),
                        Err(e) => e.reason.clone(),
                    };
                    let selected = self.selected == Some(i);
                    let row = ui.horizontal(|ui| {
                        ui.label(RichText::new(glyph).monospace().color(colour));
                        ui.label(
                            RichText::new(if origin.file == 0 {
                                format!("{:>5}", origin.span.line)
                            } else {
                                format!("{:>4}+", origin.span.line)
                            })
                            .monospace()
                            .color(pal.dim),
                        );
                        let stata: String = line.stata.chars().take(52).collect();
                        let l = ui.add(
                            egui::Label::new(RichText::new(format!("{stata:<52}")).monospace())
                                .selectable(false)
                                .sense(egui::Sense::click()),
                        );
                        let right: String = right.chars().take(90).collect();
                        let r = ui.add(
                            egui::Label::new(RichText::new(right).monospace().color(pal.dim))
                                .truncate()
                                .selectable(false)
                                .sense(egui::Sense::click()),
                        );
                        l.clicked() || r.clicked()
                    });
                    if selected {
                        ui.painter().rect_stroke(
                            row.response.rect,
                            2.0,
                            egui::Stroke::new(1.0_f32, pal.accent),
                        );
                    }
                    if row.inner {
                        self.selected = if selected { None } else { Some(i) };
                    }
                }
            });
        if let Some(i) = self.selected {
            if let (Some(line), Some(origin)) = (lines.get(i), origins.get(i)) {
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("dofile-detail")
                    .max_height(detail_h)
                    .show(ui, |ui| {
                        if origin.written.trim() != line.stata.trim() && !origin.written.is_empty()
                        {
                            ui.label(
                                RichText::new(format!("as written: {}", origin.written))
                                    .monospace()
                                    .color(pal.dim),
                            );
                        }
                        if !origin.loops.is_empty() {
                            ui.label(
                                RichText::new(format!("in: {}", origin.loops.join("; ")))
                                    .color(pal.dim),
                            );
                        }
                        let printed = self
                            .running
                            .as_ref()
                            .and_then(|r| r.printed.get(i).cloned())
                            .unwrap_or_default();
                        match &line.result {
                            Ok(r) => {
                                if !r.code.is_empty() {
                                    ui.label(RichText::new(&r.code).monospace().size(12.0));
                                }
                                for c in &r.caveats {
                                    ui.label(
                                        RichText::new(format!("note: {c}")).color(pal.warning),
                                    );
                                }
                            }
                            Err(e) => {
                                ui.colored_label(
                                    pal.error,
                                    format!("not translated: {}", e.reason),
                                );
                            }
                        }
                        if let Some(Some(Ran::Error(e))) = ran.get(i) {
                            ui.colored_label(pal.error, format!("R stopped with an error: {e}"));
                        }
                        if !printed.trim().is_empty() {
                            if let Some(name) = printed_lines(ui, pal, printed.trim_end()) {
                                out = Some(DoFileOut::OpenDocument(name));
                            }
                        }
                        if rcraft_statatr::differences::for_line(&line.stata).is_some()
                            && crate::look::link(ui, "Where Stata and R differ for this command")
                                .clicked()
                        {
                            out = Some(DoFileOut::Guide(line.stata.clone()));
                        }
                    });
            }
        }
        out
    }

    /// The run's log so far (tests).
    #[cfg(test)]
    pub fn log_text(&self) -> String {
        self.saved_text(Save::Log)
    }

    /// What Save as R script (or Save as Quarto) writes (tests).
    #[cfg(test)]
    pub fn saved(&self, quarto: bool) -> String {
        self.saved_text(if quarto { Save::Quarto } else { Save::R })
    }

    /// The scan shown at the top of the window (tests).
    #[cfg(test)]
    pub fn scan(&self) -> &Scan {
        &self.scan
    }

    /// Whether R said it has every package the do-file needs (tests).
    #[cfg(test)]
    pub fn packages_ready(&self) -> bool {
        self.packages.ready(&self.scan.packages)
    }

    /// The run's state, for tests: whether it is done and how each line went.
    #[cfg(test)]
    pub fn outcome(&self) -> Option<(bool, Vec<Ran>, bool)> {
        self.running
            .as_ref()
            .map(|r| (r.done.is_some(), r.ran.clone(), r.problem.is_some()))
    }

    /// Answers the question at a problem (tests).
    #[cfg(test)]
    pub fn go_on(&mut self, always: bool) {
        self.answer(if always {
            Choice::GoOnAlways
        } else {
            Choice::GoOn
        });
    }

    /// Starts the run, as the Run button does (tests and pictures).
    pub fn run_now(&mut self, session: &str) {
        if !self.name.is_empty() && !self.is_running() {
            self.start(session);
        }
    }
}

#[derive(Clone, Copy)]
enum Choice {
    Stop,
    GoOn,
    GoOnAlways,
}

#[derive(Clone, Copy)]
enum Save {
    R,
    Quarto,
    Log,
}

/// The helpers the run calls that R has not been given yet, between the
/// lines Results folds; and their names, which count as sent once the R
/// they go with has run.
fn helpers_code(run: &Run<'_>, sent: &BTreeSet<&'static str>) -> (String, Vec<&'static str>) {
    let new: Vec<(&'static str, &'static str)> = run
        .helpers()
        .into_iter()
        .filter(|(n, _)| !sent.contains(n))
        .collect();
    if new.is_empty() {
        return (String::new(), Vec::new());
    }
    let names: Vec<&str> = new.iter().map(|(n, _)| *n).collect();
    let mut code = format!(
        "{} {}\n",
        rcraft_statatr::live::HELPERS_BEGIN,
        names.join(", ")
    );
    for (_, h) in &new {
        code.push_str(h);
        code.push('\n');
    }
    code.push_str(rcraft_statatr::live::HELPERS_END);
    code.push('\n');
    (code, names)
}

fn outcome(engine: &Engine, id: CommandId) -> Option<Outcome> {
    engine.history().get(id).and_then(|h| h.outcome)
}

/// What a line printed, with each asdoc `Click to Open File:  name` line's
/// name as a link (P2C.17w2b, as in Results). The file's name when one was
/// clicked.
fn printed_lines(ui: &mut egui::Ui, pal: &Palette, text: &str) -> Option<String> {
    use crate::asdoc_link::{click_tip, pieces, Piece, MARK};
    let mut clicked = None;
    for piece in pieces(text) {
        match piece {
            Piece::Text(t) => {
                ui.label(
                    RichText::new(t.trim_end_matches('\n'))
                        .monospace()
                        .size(12.0),
                );
            }
            Piece::File(name) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(RichText::new(MARK).monospace().size(12.0));
                    let link = RichText::new(name)
                        .monospace()
                        .size(12.0)
                        .color(pal.accent)
                        .underline();
                    if ui.link(link).on_hover_text(click_tip()).clicked() {
                        clicked = Some(name.to_string());
                    }
                });
            }
        }
    }
    clicked
}

/// What a command printed, and its error if it stopped with one.
fn printed(engine: &Engine, id: CommandId) -> (String, String) {
    let mut text = String::new();
    let mut error = String::new();
    if let Some(b) = engine.results().blocks().iter().find(|b| b.command == id) {
        for item in &b.items {
            match item {
                Item::Text { text: t, .. } => text.push_str(t),
                Item::Warning(w) => text.push_str(&format!("Warning: {w}\n")),
                // in Stata's words and r(#), as Stata 19 prints an error that stops a line
                Item::Error { message, .. } => {
                    error.push_str(&rcraft_statatr::dofile::stata_error_text(message))
                }
                _ => {}
            }
        }
    }
    (text, error.trim().to_string())
}

fn r_string(s: &str) -> String {
    rcraft_statatr::expr_r::r_text(s)
}

fn is_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    path.starts_with('/')
        || path.starts_with('\\')
        || (b.len() >= 2
            && b.first().is_some_and(u8::is_ascii_alphabetic)
            && b.get(1) == Some(&b':'))
}

fn parent(path: &str) -> String {
    match path.rfind('/') {
        Some(i) => path.get(..i).unwrap_or("").to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file line asdoc prints, in what a do-file line printed, is a link
    /// (P2C.17w2b): a click gives the file's name; plain text stays text.
    #[test]
    fn a_file_line_in_what_a_line_printed_is_a_link() {
        fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, egui::Pos2)> {
            fn walk(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Pos2)>) {
                match shape {
                    egui::epaint::Shape::Text(t) => out.push((
                        t.galley.text().to_string(),
                        t.galley.rect.translate(t.pos.to_vec2()).center(),
                    )),
                    egui::epaint::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            let mut out = Vec::new();
            shapes.iter().for_each(|s| walk(&s.shape, &mut out));
            out
        }
        let pal = Palette::new(crate::look::Accent::default(), false);
        let text = "stata_ad_text_line(FALSE)\nClick to Open File:  t.docx\nafter";
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 300.0));
        let frame = |events: Vec<egui::Event>| {
            let mut clicked = None;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        clicked = printed_lines(ui, &pal, text);
                    });
                },
            );
            (texts(&out.shapes), clicked)
        };
        let _ = frame(vec![]);
        let (drawn, clicked) = frame(vec![]);
        assert!(clicked.is_none());
        // the plain lines are text, the name alone is the link
        assert!(drawn.iter().any(|(t, _)| t == "stata_ad_text_line(FALSE)"));
        assert!(drawn.iter().any(|(t, _)| t == "after"));
        let Some((_, at)) = drawn.iter().find(|(t, _)| t == "t.docx") else {
            panic!("no link in {drawn:?}");
        };
        let button = |pressed| egui::Event::PointerButton {
            pos: *at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = frame(vec![egui::Event::PointerMoved(*at)]);
        let _ = frame(vec![button(true)]);
        let (_, first) = frame(vec![button(false)]);
        let (_, second) = frame(vec![]);
        assert_eq!(first.or(second).as_deref(), Some("t.docx"));
    }

    /// At 820 points wide the window came out wider than the screen (a long "Runs in" folder
    /// and a row of buttons did not wrap), so its close and Change buttons fell off the right
    /// edge: it is now at most as wide and as tall as the window (SW22).
    #[test]
    fn the_window_fits_a_narrow_screen_even_with_a_long_folder() {
        let dir = std::env::temp_dir()
            .join(format!("rcraft-dofile-fit-{}", std::process::id()))
            .join("a_folder_with_a_rather_long_name_to_push_the_window_wide")
            .join("and_another_folder_with_an_even_longer_name_than_the_first_one");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("d.do");
        let _ = std::fs::write(&file, "set obs 5\ngenerate x = _n\nsummarize x\n");
        let pal = Palette::new(crate::look::Accent::default(), false);
        for (width, height) in [(820.0, 560.0), (1024.0, 640.0)] {
            let mut window = DoFileWindow::default();
            window.open_file(&file);
            let ctx = egui::Context::default();
            for _ in 0..4 {
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| {
                        let _ = window.show(ctx, &pal, "s");
                    },
                );
            }
            let rect = ctx
                .memory(|m| m.area_rect(egui::Id::new("rcraft-dofile-window")))
                .unwrap_or(egui::Rect::EVERYTHING);
            assert!(
                rect.left() >= -1.0 && rect.right() <= width + 1.0,
                "at {width} wide the do-file window spans {} to {}",
                rect.left(),
                rect.right()
            );
            assert!(
                rect.bottom() <= height + 1.0,
                "at {height} tall it ends at {}",
                rect.bottom()
            );
        }
        let _ = std::fs::remove_dir_all(
            std::env::temp_dir().join(format!("rcraft-dofile-fit-{}", std::process::id())),
        );
    }
}
