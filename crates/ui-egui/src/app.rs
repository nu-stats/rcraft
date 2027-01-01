//! The window: panes, menus and keys.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Align, Key, Layout, Modifiers, RichText, TextStyle};
use rcraft_catalog::plugin::{self, PluginSpec};
use rcraft_engine::{
    CommandId, DocKind, Engine, History, Item, Outcome, PackageIndexService, QueryId, Recall,
    Source,
};
use rcraft_rcodegen::dialog::{Dialog, Spec};
use rcraft_rcodegen::dialog_help;
use rcraft_rcodegen::help::{self, HelpCommand};
use rcraft_rcodegen::packages::{package_to_install, Need};
use rcraft_rcodegen::rc::{self, Rc};
use rcraft_rcodegen::tab;
use rcraft_rdata::display::LabelView;
use rcraft_rhost::recent::Recent;
use rcraft_rhost::{Env, InterruptOutcome, Stream, MIN_VERSION};
use rcraft_rpkg::describe::{describe, summary_line};
use rcraft_rpkg::search::Filters;

use crate::data_view::{self, ObjectClick, TypeFilter, VariableClick};
use crate::dofile_window::{DoFileOut, DoFileWindow};
use crate::error_card::{Click as FixClick, ErrorFixes};
use crate::feedback_window::FeedbackWindow;
use crate::graph_view::GraphView;
use crate::help_window::{HelpOut, HelpWindow};
use crate::import_dialog::{DialogAction, ImportDialog};
use crate::look::{self, Accent, Palette, Panel};
use crate::package_window::{PackagesWindow, Tab as PackagesTab};
use crate::plan_window::{PlanData, PlanOut, PlanWindow};
use crate::platform::PickLater;
use crate::plugins_window::{PluginsOut, PluginsWindow};
use crate::portable_offer::PortableOffer;
use crate::prefs::{Prefs, PrefsOut, PrefsWindow, Theme};
use crate::project;
use crate::script_file::ScriptFile;
use crate::script_tools;
use crate::sources_window::{SourcesOut, SourcesWindow};
use crate::spec_dialog::{self, SpecAction, SpecDialog};
use crate::stata_mode::{self, After, StataMode};

/// What the middle pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Results,
    Data,
    Graph,
}

/// What the left pane's top half lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideTab {
    Variables,
    Objects,
}

/// P8.5.3l: the biggest file the browser edition downloads from R (R itself
/// has about 2 GB in a browser).
const DOWNLOAD_MAX_BYTES: u64 = 1_000_000_000;

const COMMAND_ID: &str = "command-line";
/// The Command panel's starting and smallest heights (the smallest still shows both
/// the Run and Stop buttons, one over the other, whole).
const COMMAND_PANE_HEIGHT: f32 = 100.0;
const COMMAND_PANE_MIN_HEIGHT: f32 = 100.0;
/// The Script panel's smallest height, and the least the Results area keeps (its tabs and
/// a few lines) when the panels above and below it are dragged tall or the window is short.
const SCRIPT_PANE_MIN_HEIGHT: f32 = 80.0;
const RESULTS_MIN_HEIGHT: f32 = 120.0;
/// The room the left panel keeps for History (its title and about five lines), in points.
const HISTORY_ROOM: f32 = 150.0;
/// Where the left panel remembers how tall the Current data card was last frame.
const PROPERTIES_HEIGHT_ID: &str = "side-properties-height";
const SCRIPT_ID: &str = "script-editor";
/// The find bar's text box.
const FIND_ID: &str = "script-find";

/// A file name made from a session's name: letters, digits, `-` and `_`
/// kept, the rest made `_`; `session` if nothing is left.
fn file_stem_of(name: &str) -> String {
    let stem: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = stem.trim_matches('_').to_string();
    if stem.is_empty() {
        "session".to_string()
    } else {
        stem
    }
}

/// What is selected in the Script Editor, as character positions, in order.
fn editor_selection(ctx: &egui::Context) -> Option<(usize, usize)> {
    egui::TextEdit::load_state(ctx, egui::Id::new(SCRIPT_ID))
        .and_then(|s| s.cursor.char_range())
        .map(|r| {
            let (a, b) = (r.primary.index, r.secondary.index);
            (a.min(b), a.max(b))
        })
}

/// Selects characters `a` to `b` in the Script Editor and gives it the focus.
fn select_in_editor(ctx: &egui::Context, a: usize, b: usize) {
    let id = egui::Id::new(SCRIPT_ID);
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(a),
            egui::text::CCursor::new(b),
        )));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}
/// History lines drawn (the newest); the rest stay in the engine.
const HISTORY_SHOWN: usize = 1000;

const SCRIPT_START: &str =
    "# Type R code here.\n# Ctrl+Enter runs the selection, or the line the cursor is on.\n";

enum EngineState {
    Starting(Receiver<Result<Engine, String>>),
    Ready(Box<Engine>),
    Failed(String),
}

/// One R session as the window keeps it: the engine and everything the window
/// shows about it (the Command line and its recall, the Script, which tab, the
/// data frame shown and the tabs open, the plots). The live session's are
/// fields of [`App`]; the others wait in `App::sessions` and are swapped in.
struct SessionUi {
    name: String,
    /// The folder this session's R was started in (or last moved to by the window).
    start_folder: Option<std::path::PathBuf>,
    engine: EngineState,
    command: String,
    recall: Recall,
    script: String,
    needs_restart: bool,
    message: Option<String>,
    view: View,
    graph: GraphView,
    dataset: Option<String>,
    open_frames: Vec<String>,
    dialog_watch: Vec<String>,
    grid_x: f32,
    label_view: LabelView,
    side_tab: SideTab,
    type_filter: TypeFilter,
    show_when_listed: Option<String>,
    completions: Vec<String>,
    tab_pending: Option<TabAsk>,
    stata: StataMode,
    script_file: ScriptFile,
    fixes: ErrorFixes,
}

impl SessionUi {
    /// A new session called `name`, starting R in `folder` (or where the
    /// program is, with none).
    fn fresh(name: String, folder: Option<std::path::PathBuf>) -> SessionUi {
        SessionUi {
            name,
            start_folder: folder.clone(),
            engine: EngineState::Starting(crate::platform::start_engine(folder)),
            ..SessionUi::hollow()
        }
    }

    /// What a slot holds while its session is the live one: nothing that is read.
    fn hollow() -> SessionUi {
        SessionUi {
            name: String::new(),
            start_folder: None,
            engine: EngineState::Failed(String::new()),
            command: String::new(),
            recall: Recall::new(),
            script: SCRIPT_START.to_string(),
            needs_restart: false,
            message: None,
            view: View::Results,
            graph: GraphView::default(),
            dataset: None,
            open_frames: Vec::new(),
            dialog_watch: Vec::new(),
            grid_x: 0.0,
            label_view: LabelView::default(),
            side_tab: SideTab::Variables,
            type_filter: TypeFilter::default(),
            show_when_listed: None,
            completions: Vec::new(),
            tab_pending: None,
            stata: StataMode::default(),
            script_file: ScriptFile::unnamed(SCRIPT_START),
            fixes: ErrorFixes::default(),
        }
    }
}

/// P8.5.3m: runs code that writes the file at `path` (a Save as dialog, the
/// shelf's picture or table). In a browser the file is then downloaded.
fn writing(source: Source, code: String, path: PathBuf) -> Action {
    if crate::platform::saves_as_download() {
        Action::SubmitThenDownload(source, code, path)
    } else {
        Action::Submit(source, code)
    }
}

/// What an offer's install runs again once it has worked.
#[derive(Clone)]
enum Rerun {
    /// An R command, as it was run.
    R(Source, String),
    /// A Stata-mode line, translated again in turn (the translator went back
    /// to before it when R stopped there).
    Stata(Source, String),
}

/// What a click or key asks for; collected while drawing, done afterwards,
/// so drawing never needs the engine mutably.
enum Action {
    Submit(Source, String),
    /// P8.5.3l: run a Save as dialog's code; in the browser the file it
    /// writes is then handed to the user as a download.
    SubmitThenDownload(Source, String, PathBuf),
    /// P1A.10: install a package a command said it needs, from an offer in
    /// Results; then, if given, run that command again.
    InstallNeeded {
        package: String,
        rerun: Option<Rerun>,
    },
    /// A click on the card under an error that names something R could not
    /// find (P8.7e).
    ErrorFix(FixClick),
    /// Stata, typed or from the Script, translated after the lines before it
    /// and run (P2B.7).
    SubmitStata(Source, String),
    /// P2C.17w: a click on a `Click to Open File:` line of asdoc: open the
    /// document (desktop) or download its newest copy (browser).
    OpenDocument(String),
    /// Turns Stata mode on or off for the session shown.
    SetStataMode(bool),
    /// Open the differences guide on the command this Stata line runs (P2B.8).
    OpenStataGuide(String),
    SetCommand(String),
    /// Add text (a variable name) to the Command line.
    Insert(String),
    SelectDataset(Option<String>),
    /// Show this data frame as soon as R lists it (after an import).
    ShowWhenListed(String),
    OpenImport,
    /// Ask for a do-file and open the do-file window on it (P2C).
    OpenDoFile,
    /// Give R a whole folder, in a browser (P8.5.3, step 7).
    OpenFolder,
    /// A typed `rc` command, with the line as typed.
    Rc(Rc, String),
    /// A typed `rc` line that is wrong, with what is wrong.
    RcError(String, String),
    /// A typed help request (`?mean`, `help mean`), with the line as typed.
    Help(HelpCommand, String),
    /// Open the Help window at its search box.
    OpenHelp,
    /// Open the Help window on the contents of RCraft's manual.
    OpenManual,
    /// Open the Help window on this page of RCraft's manual (an explanation
    /// card's Read more, P8.7.1).
    OpenManualPage(&'static str),
    /// Open the Help window on a package, vignettes or NEWS request (from a menu).
    HelpRequest(HelpCommand),
    /// Look for a package for this topic, in the Packages window.
    FindPackagesFor(String),
    /// Open the Packages window on this tab.
    OpenPackages(PackagesTab),
    /// Open a catalog dialog on the data frame shown in Variables.
    OpenSpec(&'static Spec),
    /// Open a dialog read from a plugin file (P9.1).
    OpenPlugin(Arc<PluginSpec>),
    /// Open the Plugins window (Packages > Plugins, P9.2).
    OpenPlugins,
    /// Help > Feedback and ideas, or `feedback` typed.
    OpenFeedback,
    /// Statistics > Plan my analysis (P8.6a).
    OpenPlan,
    /// Help > Find data, or No data yet? in the plan (P8.6b).
    OpenFindData,
    /// Write the kept plan as a pre-registration to this file (P8.6c).
    ExportPlanTo(std::path::PathBuf),
    /// A step of the plan, opened in its dialog with the plan's values.
    OpenPlanStep(Box<rcraft_catalog::plan::Step>),
    /// Edit > Preferences...
    OpenPrefs,
    /// Read the plugins folder again (Packages > Reload plugins).
    ReloadPlugins,
    /// Open one of the Objects pane's dialogs on this object.
    OpenObjectSpec(&'static Spec, String),
    /// Open Export plot on this plot (its file name; empty: the newest).
    OpenPlotExport(String),
    /// A Reports menu dialog, which needs no data frame (P7.2).
    OpenFreeSpec(&'static Spec),
    /// Close this data frame's tab (the data frame stays in R).
    CloseFrame(String),
    SetView(View),
    SetSideTab(SideTab),
    SetTypeFilter(TypeFilter),
    /// Start another R session and switch to it.
    NewSession,
    /// Make this session (its place in the list) the one shown.
    SwitchSession(usize),
    /// Ask whether to end this session.
    AskCloseSession(usize),
    /// Ask for a new name for the session shown.
    AskRenameSession,
    /// Ask for a folder and make it the one R works in.
    ChooseFolder,
    /// Make this the folder R works in (and the one it starts in from now on).
    SetFolder(std::path::PathBuf),
    Interrupt,
    Restart,
    ClearResults,
    CopyLog,
    CopyScript,
    SetAccent(Accent),
    SetTheme(egui::ThemePreference),
    /// File > Open script... (asks first when the script has changes not saved).
    OpenScript,
    /// Open this script file (after any question).
    OpenScriptPath(std::path::PathBuf),
    /// File > Save script: to its file, or as a new one.
    SaveScript,
    /// File > Save script as...
    SaveScriptAs,
    /// Write the script to this file.
    SaveScriptTo(std::path::PathBuf),
    /// The answer to "save the changes first?": save, don't, or cancel.
    ScriptAnswer(Option<bool>),
    /// Show the find bar, with the Replace row or not.
    OpenFind(bool),
    CloseFind,
    /// Select the next (or previous) match after the cursor.
    FindStep(bool),
    /// Replace the selected match and select the next one.
    ReplaceOne,
    ReplaceAll,
    /// Put the cursor at the start of this line of the script (the outline).
    GoToLine(usize),
    /// Show this variable in Properties, or the data frame with none (P8.1).
    PickVariable(Option<String>),
    /// File > Save session as... (P7.4): an R script, Quarto or R Markdown.
    SaveSessionAs,
    /// Write the session to this file, the kind by its ending.
    SaveSessionTo(std::path::PathBuf),
    /// File > Save session as Quarto project...
    SaveSessionProjectAs,
    /// Write the session as a Quarto project in this folder.
    SaveSessionProject(std::path::PathBuf),
    /// File > Save project... (P7.5): choose its folder.
    SaveProjectAs,
    SaveProjectZip,
    /// Save the script, R's objects, the log and the package list in this folder.
    SaveProjectTo(std::path::PathBuf),
    /// File > Open project...
    OpenProject,
    /// Open the project whose file this is.
    OpenProjectPath(std::path::PathBuf),
    Quit,
}

pub struct App {
    /// The name of the session shown (`R 1`); the others are in `sessions`.
    session_name: String,
    /// Where the session shown was started (or last moved to by the window).
    start_folder: Option<std::path::PathBuf>,
    /// Every session, in the order made. The live one's state is in this struct
    /// (its slot here is empty); the others' is in their slots.
    sessions: Vec<SessionUi>,
    /// Which slot of `sessions` is the live one.
    active: usize,
    /// Numbers the next session made.
    next_session: usize,
    /// A session asked to close, waiting for a yes.
    confirm_close: Option<usize>,
    /// The name being typed in the Rename session window (open when set).
    renaming: Option<String>,
    engine: EngineState,
    command: String,
    recall: Recall,
    script: String,
    accent: Accent,
    theme: egui::ThemePreference,
    focus_command: bool,
    needs_restart: bool,
    /// When (egui time, seconds) RCraft last started R by itself after it
    /// stopped: three in a minute is the most, so an R that cannot start
    /// does not loop.
    auto_restarts: Vec<f64>,
    message: Option<String>,
    view: View,
    /// The Graph tab: plots R has drawn, and which one is shown.
    graph: GraphView,
    /// The data frame shown in Variables and Data.
    dataset: Option<String>,
    /// The data frames open as tabs above the Data grid, in the order opened.
    open_frames: Vec<String>,
    /// Other data frames brought over only because a dialog chose them.
    dialog_watch: Vec<String>,
    /// Sideways scroll of the Data grid, handed to its header.
    grid_x: f32,
    /// Whether the Data grid shows value labels, codes or both.
    label_view: LabelView,
    side_tab: SideTab,
    type_filter: TypeFilter,
    import: ImportDialog,
    /// Dialogs read from the plugins folder, shown in the menus (P9.1).
    plugins: Vec<Arc<PluginSpec>>,
    /// What loading the plugins has to say, for Results once R is up.
    plugin_notes: Vec<String>,
    /// The open catalog dialog (Data menu), if any.
    spec_dialog: SpecDialog,
    /// A data frame to switch to once R lists it.
    show_when_listed: Option<String>,
    /// Files imported lately, kept between runs.
    recent: Recent,
    /// Projects opened or saved lately (File > Open recent project).
    recent_projects: Recent,
    /// The CRAN package list, cached on this computer.
    package_index: PackageIndexService,
    packages_window: PackagesWindow,
    /// The Plugins window: list, import, export, remove (P9.2).
    plugins_window: PluginsWindow,
    /// Edit > Preferences: what is kept between runs, and the window for it.
    prefs: Prefs,
    prefs_window: PrefsWindow,
    feedback_window: FeedbackWindow,
    /// The browser edition's autosave (P8.5.5), and the last one found, offered back.
    autosave: crate::autosave::Autosave,
    restore_offer: Option<crate::autosave::Saved>,
    /// R's kept workspace (P8.5.5b): the keeper, whether one is in the database,
    /// the bytes found for the offer, and the bytes on their way back into R.
    ws_keep: crate::workspace_keep::WorkspaceKeep,
    /// P8.5.12d: the packages installed from webR's site, kept for the next visit.
    pkg_keep: crate::package_keep::PackageKeep,
    /// P2C.17g, the browser only: asdocx's saved defaults kept in its storage.
    asdocx_keep: crate::asdocx_keep::DefaultsKeep,
    data_kept: bool,
    restore_bytes: crate::workspace_keep::Fetch,
    restore_results: crate::workspace_keep::Fetch,
    restore_load: Option<Vec<u8>>,
    restore_shown: Option<Vec<u8>>,
    /// The command label the next load of kept objects shows in History.
    restore_label: &'static str,
    /// A project zip being saved, and whether the next file the user gives
    /// is a project to open (the browser edition, P8.5.5c).
    project_save: Option<crate::project_zip::SaveJob>,
    project_pending: bool,
    restore_path: Option<String>,
    plan_window: PlanWindow,
    sources_window: SourcesWindow,
    /// Where the kept plan is written (P8.6c), and the last command its
    /// checklist has seen.
    plan_path: Option<std::path::PathBuf>,
    plan_seen: rcraft_engine::history::CommandId,
    help_window: HelpWindow,
    /// The first-run offer of a portable R, shown when no R is found (P1.2).
    portable: PortableOffer,
    /// What Tab could complete the `rc` line to, when it was more than one word.
    completions: Vec<String>,
    /// A completion asked of R and not yet answered (an answer is used only
    /// if the line is unchanged).
    tab_pending: Option<TabAsk>,
    /// Installs offered in Results for commands that needed a package.
    offers: InstallOffers,
    /// P8.5.3l: files a Save as command writes, by the command, to hand to
    /// the user as downloads once R is done (the browser edition only).
    downloads: Vec<(CommandId, PathBuf)>,
    /// P2C.17w: a click on an asdoc file line that has not ended.
    document_open: Option<crate::asdoc_link::Open>,
    /// P2C.17w: R is to write the documents kept in a loaded workspace again
    /// where their files are missing, once the load has ended (browser only).
    rewrite_documents: bool,
    /// The cards under errors that name something R could not find (P8.7e).
    fixes: ErrorFixes,
    /// Whether choices (the working folder) are kept between runs. Pictures and
    /// tests turn it off, so they never touch the user's own settings.
    keep_settings: bool,
    /// Stata mode for the session shown (P2B.7).
    stata: StataMode,
    /// Run my do-file (P2C).
    dofile: DoFileWindow,
    /// The Script Editor's file (P7.3), for the session shown.
    script_file: ScriptFile,
    /// The script has changes not saved and another is about to replace it.
    script_ask: Option<ScriptAsk>,
    /// The Script Editor's find and replace bar (P7.3).
    find: FindBar,
    /// The variable Properties shows (P8.1); the data frame with none.
    picked_variable: Option<String>,
}

/// The Script Editor's find and replace bar.
#[derive(Debug, Clone, Default)]
struct FindBar {
    open: bool,
    /// The Replace row is shown too.
    replace: bool,
    search: script_tools::Search,
    with: String,
    /// What the last step found or did, in words.
    note: Option<String>,
}

/// What waits for the answer to "save the script's changes first?".
#[derive(Debug, Clone, PartialEq, Eq)]
enum ScriptAsk {
    /// Choose a script to open.
    Choose,
    /// Open this file.
    Open(std::path::PathBuf),
    /// Open this project (its script replaces this one).
    Project(std::path::PathBuf),
    /// Close RCraft (asked for each session whose script is not saved).
    Quit,
}

impl App {
    pub fn new(ctx: &egui::Context) -> App {
        let prefs = Prefs::load(&Env::from_process());
        look::apply_static(ctx, prefs.font_size);
        let accent = prefs.accent;
        look::apply_colors(ctx, accent);
        crate::result_table::set_decimals(ctx, prefs.decimals_shown());
        let theme = prefs.theme.egui();
        ctx.set_theme(theme);
        // the browser edition offers back the work an earlier visit kept
        let restore_offer = if cfg!(test) {
            None
        } else {
            crate::platform::store_get(crate::autosave::KEY)
                .and_then(|t| crate::autosave::Saved::parse(&t))
                .filter(|s| s.is_worth_restoring(SCRIPT_START))
        };
        let recent = Recent::load(&Env::from_process());
        let start_folder = rcraft_rhost::folder::load(&Env::from_process());
        let mut import = ImportDialog::default();
        import.set_recent(recent.paths());
        // tests never read the user's own plugins
        let loaded = if cfg!(test) {
            plugin::Loaded::default()
        } else {
            load_plugins()
        };
        App {
            plugin_notes: loaded.problems,
            plugins: loaded.plugins,
            session_name: "R 1".to_string(),
            start_folder: start_folder.clone(),
            sessions: vec![SessionUi::hollow()],
            active: 0,
            next_session: 2,
            confirm_close: None,
            renaming: None,
            engine: EngineState::Starting(crate::platform::start_engine(
                rcraft_rhost::folder::load(&Env::from_process()),
            )),
            command: String::new(),
            recall: Recall::new(),
            script: SCRIPT_START.to_string(),
            accent,
            theme,
            focus_command: true,
            needs_restart: false,
            auto_restarts: Vec::new(),
            message: None,
            view: View::Results,
            graph: GraphView::default(),
            dataset: None,
            open_frames: Vec::new(),
            dialog_watch: Vec::new(),
            grid_x: 0.0,
            label_view: LabelView::default(),
            side_tab: SideTab::Variables,
            type_filter: TypeFilter::default(),
            import,
            spec_dialog: SpecDialog::with_preferred(prefs.style),
            show_when_listed: None,
            recent,
            // tests keep theirs in memory, so they never touch the user's list
            recent_projects: if cfg!(test) {
                Recent::at(None)
            } else {
                Recent::at(rcraft_rhost::recent::recent_projects_file(
                    &Env::from_process(),
                ))
            },
            package_index: {
                let mut index = PackageIndexService::for_machine(&Env::from_process());
                // a snapshot that is no date is dropped on reading, so this cannot fail
                let _ = index.set_snapshot(prefs.snapshot.as_deref());
                // the browser edition finds packages on webR's own site
                if let Some((fetch, url)) = crate::platform::package_list_fetch() {
                    index.use_page_fetch(fetch, &url);
                }
                index
            },
            packages_window: {
                let mut w = PackagesWindow::default();
                if let Some((fetch, _)) = crate::platform::package_list_fetch() {
                    w.use_page_fetch(std::rc::Rc::from(fetch));
                }
                w
            },
            plugins_window: PluginsWindow::default(),
            prefs_window: PrefsWindow::default(),
            feedback_window: FeedbackWindow::default(),
            plan_window: PlanWindow::default(),
            sources_window: SourcesWindow::default(),
            autosave: crate::autosave::Autosave::default(),
            data_kept: restore_offer.as_ref().is_some_and(|s| s.data),
            restore_offer,
            ws_keep: crate::workspace_keep::WorkspaceKeep::default(),
            pkg_keep: crate::package_keep::PackageKeep::default(),
            asdocx_keep: crate::asdocx_keep::DefaultsKeep::default(),
            restore_bytes: crate::workspace_keep::Fetch::default(),
            restore_results: crate::workspace_keep::Fetch::default(),
            restore_shown: None,
            restore_label: "Restore your last session",
            project_save: None,
            project_pending: false,
            restore_load: None,
            restore_path: None,
            plan_path: None,
            plan_seen: 0,
            prefs: prefs.clone(),
            help_window: HelpWindow::default(),
            portable: PortableOffer::default(),
            completions: Vec::new(),
            tab_pending: None,
            offers: InstallOffers::default(),
            downloads: Vec::new(),
            document_open: None,
            rewrite_documents: false,
            fixes: ErrorFixes::default(),
            keep_settings: true,
            stata: StataMode::default(),
            dofile: DoFileWindow::default(),
            script_file: ScriptFile::unnamed(SCRIPT_START),
            script_ask: None,
            find: FindBar::default(),
            picked_variable: None,
        }
    }

    /// Turns off keeping choices between runs (for pictures and tests).
    pub fn keep_settings(&mut self, keep: bool) {
        self.keep_settings = keep;
    }

    /// Uses another list of recent files (pictures and tests keep their own,
    /// so they neither read nor change the user's).
    pub fn use_recent(&mut self, recent: Recent) {
        self.import.set_recent(recent.paths());
        self.recent = recent;
    }

    /// Swaps the live session with the one in slot `i`: the live one goes into
    /// the slot and the slot's comes alive (a slot then holds what was live).
    fn exchange(&mut self, i: usize) {
        use std::mem::swap;
        let Some(mut other) = self
            .sessions
            .get_mut(i)
            .map(|s| std::mem::replace(s, SessionUi::hollow()))
        else {
            return;
        };
        swap(&mut self.session_name, &mut other.name);
        swap(&mut self.start_folder, &mut other.start_folder);
        swap(&mut self.engine, &mut other.engine);
        swap(&mut self.command, &mut other.command);
        swap(&mut self.recall, &mut other.recall);
        swap(&mut self.script, &mut other.script);
        swap(&mut self.needs_restart, &mut other.needs_restart);
        swap(&mut self.message, &mut other.message);
        swap(&mut self.view, &mut other.view);
        swap(&mut self.graph, &mut other.graph);
        swap(&mut self.dataset, &mut other.dataset);
        swap(&mut self.open_frames, &mut other.open_frames);
        swap(&mut self.dialog_watch, &mut other.dialog_watch);
        swap(&mut self.grid_x, &mut other.grid_x);
        swap(&mut self.label_view, &mut other.label_view);
        swap(&mut self.side_tab, &mut other.side_tab);
        swap(&mut self.type_filter, &mut other.type_filter);
        swap(&mut self.show_when_listed, &mut other.show_when_listed);
        swap(&mut self.completions, &mut other.completions);
        swap(&mut self.tab_pending, &mut other.tab_pending);
        swap(&mut self.stata, &mut other.stata);
        swap(&mut self.script_file, &mut other.script_file);
        swap(&mut self.fixes, &mut other.fixes);
        if let Some(slot) = self.sessions.get_mut(i) {
            *slot = other;
        }
    }

    /// Makes session `to` the live one. A dialog open on the old session is
    /// closed: it was working on that session's data frames.
    /// The first session, the live one first, whose script has changes that
    /// are not saved.
    fn unsaved_session(&self) -> Option<usize> {
        if self.script_file.is_changed(&self.script) {
            return Some(self.active);
        }
        self.sessions
            .iter()
            .enumerate()
            .find(|(i, s)| *i != self.active && s.script_file.is_changed(&s.script))
            .map(|(i, _)| i)
    }

    /// The window was asked to close: true when it must stay open, because a
    /// script is not saved. That session is shown and asked about.
    fn hold_close(&mut self) -> bool {
        let Some(i) = self.unsaved_session() else {
            return false;
        };
        self.switch_session(i);
        self.script_ask = Some(ScriptAsk::Quit);
        true
    }

    fn switch_session(&mut self, to: usize) {
        if to == self.active || to >= self.sessions.len() {
            return;
        }
        self.exchange(self.active);
        self.exchange(to);
        self.active = to;
        self.spec_dialog = SpecDialog::with_preferred(self.prefs.style);
        self.import.open = false;
        self.focus_command = true;
    }

    /// Starts another R session, in the folder the live one works in, and
    /// switches to it.
    fn new_session(&mut self) {
        let folder = self
            .engine()
            .and_then(|e| e.working_dir())
            .map(std::path::PathBuf::from)
            .filter(|d| d.is_dir())
            .or_else(|| self.start_folder.clone());
        let name = format!("R {}", self.next_session);
        self.next_session += 1;
        self.sessions.push(SessionUi::fresh(name, folder));
        let last = self.sessions.len() - 1;
        self.switch_session(last);
    }

    /// Ends session `i`: its R stops and its objects are gone. The last
    /// session cannot be closed. Closing the live one switches to its neighbour.
    fn close_session(&mut self, i: usize) {
        if self.sessions.len() < 2 || i >= self.sessions.len() {
            return;
        }
        if i == self.active {
            let neighbour = if i > 0 { i - 1 } else { 1 };
            self.switch_session(neighbour);
        }
        // the slot of a session that is not live holds its real state
        if i < self.sessions.len() {
            self.sessions.remove(i);
            if i < self.active {
                self.active -= 1;
            }
        }
    }

    /// Renames the session shown. A blank name keeps the old one; a name is
    /// cut to 30 characters and line breaks become spaces.
    fn rename_session(&mut self, name: &str) {
        let clean: String = name
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(30)
            .collect();
        let clean = clean.trim();
        if !clean.is_empty() {
            self.session_name = clean.to_string();
        }
    }

    /// The sessions' names for the menu: the name and the folder R is in.
    fn session_labels(&self) -> Vec<String> {
        (0..self.sessions.len())
            .map(|j| {
                let (name, engine) = if j == self.active {
                    (self.session_name.as_str(), &self.engine)
                } else {
                    match self.sessions.get(j) {
                        Some(s) => (s.name.as_str(), &s.engine),
                        None => ("", &self.engine),
                    }
                };
                let folder = match engine {
                    EngineState::Ready(e) => e
                        .working_dir()
                        .and_then(|w| std::path::Path::new(w).file_name())
                        .map(|f| f.to_string_lossy().into_owned()),
                    _ => None,
                };
                match folder {
                    Some(f) => format!("{name}  ({f})"),
                    None => name.to_string(),
                }
            })
            .collect()
    }

    /// Serves the sessions that are not live: they finish starting, and what
    /// R prints is taken in, so a long command in one goes on while another is
    /// shown.
    fn poll_parked(&mut self, ctx: &egui::Context) {
        for (j, session) in self.sessions.iter_mut().enumerate() {
            if j == self.active {
                continue;
            }
            if let EngineState::Starting(rx) = &session.engine {
                match rx.try_recv() {
                    Ok(Ok(engine)) => session.engine = EngineState::Ready(Box::new(engine)),
                    Ok(Err(why)) => session.engine = EngineState::Failed(why),
                    Err(TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                    Err(TryRecvError::Disconnected) => {
                        session.engine = EngineState::Failed("R did not start".into());
                    }
                }
            }
            if let EngineState::Ready(engine) = &mut session.engine {
                if engine.poll(Duration::ZERO).changed || !engine.is_quiet() {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
        }
    }

    /// Keeps the tabs above the Data grid: the data frame shown has one, and a
    /// tab whose data frame has gone from R is dropped.
    fn track_open_frames(&mut self) {
        if let Some(name) = &self.dataset {
            if !self.open_frames.contains(name) {
                self.open_frames.push(name.clone());
            }
        }
        if let EngineState::Ready(engine) = &self.engine {
            let listed = engine.workspace();
            let shown = self.dataset.clone();
            self.open_frames.retain(|f| {
                shown.as_deref() == Some(f.as_str())
                    || listed.iter().any(|w| &w.name == f && w.is_data_frame())
            });
        }
    }

    /// Why nothing can run now, when R is still starting or was not found.
    fn not_ready_note(&self) -> Option<&'static str> {
        match &self.engine {
            EngineState::Ready(_) => None,
            EngineState::Starting(_) => Some("R is still starting, so this was not run. Try it again in a moment."),
            EngineState::Failed(_) => Some("R was not found, so this was not run. Set R up first (see the offer in the Results pane, or Session > Restart R)."),
        }
    }

    /// Says so and returns true when R is not ready to take a line.
    fn refuse_while_not_ready(&mut self) -> bool {
        match self.not_ready_note() {
            Some(note) => {
                self.message = Some(note.to_string());
                true
            }
            None => false,
        }
    }

    fn engine(&self) -> Option<&Engine> {
        match &self.engine {
            EngineState::Ready(e) => Some(&**e),
            _ => None,
        }
    }

    /// What a dialog working on the data frame `name` sees: its columns as last
    /// brought over, and the workspace's other data frames (with columns once
    /// a dialog has chosen one and it has arrived).
    fn dialog_context(&self, name: &str) -> Option<rcraft_rcodegen::dialog::Context> {
        let engine = self.engine()?;
        let table = engine.table(name)?;
        let frames = engine
            .workspace()
            .iter()
            .filter(|w| w.is_data_frame() && w.name != name)
            .map(|w| rcraft_rcodegen::dialog::Frame {
                name: w.name.clone(),
                columns: engine
                    .table(&w.name)
                    .map(spec_dialog::columns_of)
                    .unwrap_or_default(),
            })
            .collect();
        Some(spec_dialog::context(name, table, frames))
    }

    /// Brings over the other data frames an open dialog has chosen (to know
    /// their variables), and lets go of those it no longer needs.
    fn watch_chosen_frames(&mut self) {
        let chosen = self.spec_dialog.chosen_frames();
        let shown = self.dataset.clone();
        let EngineState::Ready(engine) = &mut self.engine else {
            return;
        };
        for name in &chosen {
            if Some(name) != shown.as_ref() && !self.dialog_watch.contains(name) {
                engine.watch(name);
                self.dialog_watch.push(name.clone());
            }
        }
        self.dialog_watch.retain(|name| {
            let keep = chosen.contains(name);
            if !keep && Some(name) != shown.as_ref() {
                engine.unwatch(name);
            }
            keep
        });
    }

    /// Takes in what R has produced and finishes starting up.
    fn poll(&mut self, ctx: &egui::Context) {
        if let EngineState::Starting(rx) = &self.engine {
            match rx.try_recv() {
                Ok(Ok(engine)) => {
                    crate::platform::engine_ready(&engine);
                    self.packages_window.offer_other_r(&engine);
                    self.engine = EngineState::Ready(Box::new(engine));
                }
                Ok(Err(why)) => self.engine = EngineState::Failed(why),
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
                Err(TryRecvError::Disconnected) => {
                    self.engine = EngineState::Failed("R did not start".into());
                }
            }
        }
        if let EngineState::Ready(engine) = &mut self.engine {
            let polled = engine.poll(Duration::ZERO);
            if polled.changed {
                ctx.request_repaint();
            }
            crate::platform::each_frame(engine);
            if engine.is_working() || engine.refresh_waiting() {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        }
        self.restart_stopped_r(ctx);
        if self.portable.poll(ctx) {
            // the portable R is in place: find it and start it
            self.engine =
                EngineState::Starting(crate::platform::start_engine(self.start_folder.clone()));
        }
        self.poll_parked(ctx);
        self.follow_datasets();
    }

    /// R stopped (a `q()`, a crash, a worker the browser ended): starts a new
    /// one at once, with a note in Results, so nothing waits for a click on
    /// Restart R. Three times a minute at most; an R that keeps stopping is
    /// left stopped, with the usual message.
    fn restart_stopped_r(&mut self, ctx: &egui::Context) {
        let EngineState::Ready(engine) = &mut self.engine else {
            return;
        };
        if engine.is_running() && !self.needs_restart {
            return;
        }
        let now = ctx.input(|i| i.time);
        self.auto_restarts.retain(|t| now - *t < 60.0);
        if self.auto_restarts.len() >= 3 {
            self.message = Some("R keeps stopping. Session > Restart R tries again.".into());
            return;
        }
        self.auto_restarts.push(now);
        // the translator followed an R that is gone
        self.stata.forget_r();
        match engine.restart_after_stop() {
            Ok(()) => {
                self.needs_restart = false;
                self.message = None;
                ctx.request_repaint();
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    /// Keeps the chosen data frame valid: picks the first one when none is
    /// chosen, and lets go of one that has gone from R.
    fn follow_datasets(&mut self) {
        let EngineState::Ready(engine) = &mut self.engine else {
            return;
        };
        if let Some(name) = &self.dataset {
            let gone = engine.is_quiet()
                && !engine
                    .workspace()
                    .iter()
                    .any(|w| &w.name == name && w.is_data_frame());
            if gone {
                engine.unwatch(name);
                self.dataset = None;
            }
        }
        if let Some(wanted) = self.show_when_listed.clone() {
            let listed = engine
                .workspace()
                .iter()
                .any(|w| w.name == wanted && w.is_data_frame());
            if listed {
                if let Some(old) = self.dataset.take() {
                    engine.unwatch(&old);
                }
                engine.watch(&wanted);
                self.dataset = Some(wanted);
                self.view = View::Data;
                self.show_when_listed = None;
            } else if engine.is_quiet() {
                // the import failed: the error is in Results
                self.show_when_listed = None;
                self.view = View::Results;
            }
        }
        // the data Stata mode works on, once R lists it, without leaving Results
        if let Some(wanted) = self.stata.follow.clone() {
            let listed = engine
                .workspace()
                .iter()
                .any(|w| w.name == wanted && w.is_data_frame());
            if listed {
                if self.dataset.as_deref() != Some(wanted.as_str()) {
                    if let Some(old) = self.dataset.take() {
                        engine.unwatch(&old);
                    }
                    engine.watch(&wanted);
                    self.stata.seen = Some(wanted.clone());
                    self.dataset = Some(wanted);
                }
                self.stata.follow = None;
            } else if engine.is_quiet() {
                self.stata.follow = None;
            }
        }
        if self.dataset.is_none() {
            if let Some(first) = engine.workspace().iter().find(|w| w.is_data_frame()) {
                let name = first.name.clone();
                engine.watch(&name);
                self.dataset = Some(name);
            }
        }
    }

    fn perform(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Submit(source, code) => {
                if self.refuse_while_not_ready() {
                    return;
                }
                if let EngineState::Ready(engine) = &mut self.engine {
                    match engine.submit(source, &code) {
                        Ok(_) => self.message = None,
                        Err(e) => self.message = Some(e.to_string()),
                    }
                }
            }
            Action::SubmitThenDownload(source, code, path) => {
                if self.refuse_while_not_ready() {
                    return;
                }
                if let EngineState::Ready(engine) = &mut self.engine {
                    match engine.submit(source, &code) {
                        Ok(id) => {
                            self.message = None;
                            self.downloads.push((id, path));
                        }
                        Err(e) => self.message = Some(e.to_string()),
                    }
                }
            }
            Action::OpenDocument(name) => {
                if self.document_open.is_some() {
                    return;
                }
                if let EngineState::Ready(engine) = &mut self.engine {
                    self.message = None;
                    self.document_open = Some(crate::asdoc_link::Open::start(engine, &name));
                } else {
                    self.message = Some("R is not running, so no document can be opened.".into());
                }
            }
            Action::ErrorFix(click) => self.error_click(ctx, click),
            Action::InstallNeeded { package, rerun } => {
                if let EngineState::Ready(engine) = &mut self.engine {
                    let code = offer_install_code(&package, engine.library().as_deref());
                    match engine.submit(Source::Menu("Packages > Install".into()), &code) {
                        Ok(id) => {
                            self.message = None;
                            self.offers.running = Some((id, package, rerun));
                        }
                        Err(e) => self.message = Some(e.to_string()),
                    }
                }
            }
            Action::SubmitStata(source, text) => {
                // a value the line before left is still being worked out: in turn
                if self.stata.after.is_some() {
                    self.stata.held.push((source, text));
                    return;
                }
                // `feedback`: the feedback window, as in R mode
                if source == Source::Typed && rcraft_engine::feedback::is_command(&text) {
                    self.perform(ctx, Action::OpenFeedback);
                    return;
                }
                // help <command>: RCraft's own guide, nothing for R to run
                if let Some(target) = stata_mode::help_target(&text) {
                    if source == Source::Typed {
                        self.stata.typed(text.trim());
                    }
                    self.help_window.show_stata(&target);
                    return;
                }
                if self.refuse_while_not_ready() {
                    return;
                }
                let mut offer = Vec::new();
                if let EngineState::Ready(engine) = &mut self.engine {
                    // the translator moves on only if R takes the line
                    // the helpers sent with the step before, again if R stopped there
                    if let Some((id, helpers, rollback)) = self.stata.sent_with.take() {
                        let o = engine.history().get(id).and_then(|h| h.outcome);
                        if o.is_some_and(|o| o != Outcome::Ok) {
                            // a line R stopped in did not happen, as in Stata: the translator
                            // goes back to before it (its variable, its model)
                            if let Some(before_it) = rollback {
                                self.stata.live = before_it;
                            }
                            self.stata.live.unsend(&helpers);
                        }
                    }
                    // data opened or picked outside Stata is the data in memory
                    if self.dataset != self.stata.seen {
                        self.stata.seen = self.dataset.clone();
                        if let Some(name) = &self.dataset {
                            self.stata.live.adopt(name);
                        }
                    }
                    let before = self.stata.live.clone();
                    let step = self.stata.live.step(&text);
                    // a value only R knows first (local m = r(mean)): asked out of
                    // sight, and the line stepped again with the answer
                    if let Some(code) = step.ask {
                        let q = engine.query(&code);
                        self.stata.asking = Some((q, source, text, step.helpers));
                        return;
                    }
                    match engine.submit(source.clone(), &step.code) {
                        Ok(id) => {
                            // one translated line that is not a command whose failure leaves results
                            // (lasso and nlsur post theirs before they stop, as Stata does)
                            let rollback = match step.lines.as_slice() {
                                [one]
                                    if one.result.is_ok() && !posts_before_failing(&one.stata) =>
                                {
                                    Some(before.clone())
                                }
                                _ => None,
                            };
                            self.stata.sent_with = Some((id, step.helpers.clone(), rollback));
                            // the value its last line leaves, once it has run
                            if let Some(code) = step.then_ask.clone() {
                                self.stata.after = Some(After::Line(id, code));
                            }
                            self.message = None;
                            if source == Source::Typed {
                                self.stata.typed(text.trim());
                            }
                            // show the data the Stata is working on
                            let data = self.stata.live.data().map(str::to_string);
                            if data.is_some() && data != before.data().map(str::to_string) {
                                self.stata.follow = data;
                            }
                            offer = step.ssc.clone();
                        }
                        Err(e) => {
                            self.stata.live = before;
                            self.message = Some(e.to_string());
                        }
                    }
                }
                // ssc install: the R package of the same name, if CRAN has one
                for name in offer {
                    self.offer_for_ssc(&name);
                }
            }
            Action::OpenStataGuide(line) => self.help_window.show_stata(&line),
            Action::SetStataMode(on) => {
                self.stata.on = on;
                // an untouched script starts over in the other language
                if on && self.script == SCRIPT_START {
                    self.script = stata_mode::SCRIPT_START.to_string();
                } else if !on && self.script == stata_mode::SCRIPT_START {
                    self.script = SCRIPT_START.to_string();
                }
                self.completions.clear();
                self.focus_command = true;
            }
            Action::SetCommand(text) => {
                self.command = text;
                self.recall.reset();
                self.focus_command = true;
                cursor_to_end(ctx, egui::Id::new(COMMAND_ID), &self.command);
            }
            Action::Insert(text) => {
                let mut command = std::mem::take(&mut self.command);
                if !command.is_empty() && !command.ends_with([' ', '(', ',']) {
                    command.push(' ');
                }
                command.push_str(&text);
                self.perform(ctx, Action::SetCommand(command));
            }
            Action::SelectDataset(choice) => {
                self.picked_variable = None;
                if let EngineState::Ready(engine) = &mut self.engine {
                    if let Some(old) = &self.dataset {
                        engine.unwatch(old);
                    }
                    if let Some(new) = &choice {
                        engine.watch(new);
                    }
                }
                self.dataset = choice;
            }
            Action::CloseFrame(name) => {
                let at = self.open_frames.iter().position(|f| *f == name);
                self.open_frames.retain(|f| *f != name);
                if self.dataset.as_deref() == Some(name.as_str()) {
                    // the neighbour on the left, else the first one left, else none
                    let next = at
                        .and_then(|i| i.checked_sub(1))
                        .and_then(|i| self.open_frames.get(i))
                        .or_else(|| self.open_frames.first())
                        .cloned();
                    self.perform(ctx, Action::SelectDataset(next));
                }
            }
            Action::SetView(view) => self.view = view,
            Action::SetSideTab(tab) => self.side_tab = tab,
            Action::SetTypeFilter(filter) => self.type_filter = filter,
            Action::OpenPackages(tab) => self.packages_window.open_on(tab),
            Action::Rc(command, line) => self.run_rc(command, &line),
            Action::Help(command, line) => {
                if let EngineState::Ready(engine) = &mut self.engine {
                    engine.echo(&line, "Opening the Help window.", Outcome::Ok);
                }
                self.help_window.request(command);
            }
            Action::OpenHelp => self.help_window.open_search(),
            Action::OpenManual => self.help_window.show_manual(None),
            Action::OpenManualPage(slug) => self.help_window.show_manual(Some(slug)),
            Action::HelpRequest(command) => self.help_window.request(command),
            Action::FindPackagesFor(topic) => {
                self.packages_window.start_rc(Rc::Search { words: topic });
            }
            Action::RcError(why, line) => {
                if let EngineState::Ready(engine) = &mut self.engine {
                    engine.echo(&line, &why, Outcome::Error);
                }
            }
            Action::OpenDoFile => {
                let mut chooser = crate::platform::FileDialog::new()
                    .set_title("Run do-file")
                    .add_filter("Stata do-file", &["do", "doh", "ado"]);
                if let Some(dir) = self.engine().and_then(|e| e.working_dir()) {
                    chooser = chooser.set_directory(dir);
                }
                // in a browser the chooser takes the data files with the
                // do-file, and they arrive through take_received
                if let Some(path) = chooser.pick_files_or_later() {
                    self.dofile.open_file(&path);
                }
            }
            Action::OpenFolder => crate::platform::open_folder_later(),
            Action::OpenImport => {
                self.import.set_recent(self.recent.paths());
                self.import.open_empty();
            }
            Action::OpenSpec(spec) => {
                let table = self
                    .dataset
                    .as_deref()
                    .and_then(|name| self.dialog_context(name));
                match table {
                    Some(dialog_ctx) => self.spec_dialog.open(spec, dialog_ctx),
                    None => {
                        self.message = Some(format!("{}: open a data frame first.", spec.entry));
                    }
                }
            }
            Action::OpenPlugin(spec) => {
                let dialog_ctx = if spec.needs_data() {
                    self.dataset
                        .as_deref()
                        .and_then(|name| self.dialog_context(name))
                } else {
                    // nothing to choose from a data frame: the dialog has no columns
                    Some(rcraft_rcodegen::dialog::Context {
                        dataset: "(plugin)".into(),
                        frames: Vec::new(),
                        columns: Vec::new(),
                    })
                };
                match dialog_ctx {
                    Some(dialog_ctx) => self.spec_dialog.open_plugin(spec, dialog_ctx),
                    None => {
                        self.message = Some(format!("{}: open a data frame first.", spec.entry()));
                    }
                }
            }
            Action::OpenPlugins => self.plugins_window.open(plugins_folder().as_deref()),
            Action::OpenPrefs => self.prefs_window.open(&self.prefs),
            Action::OpenPlan => {
                // a plan kept beside the script comes back with its checklist
                if self.plan_window.kept().is_none() {
                    if let Some(folder) = self.script_folder() {
                        self.load_plan(&folder);
                    }
                }
                self.plan_window.open();
            }
            Action::ExportPlanTo(path) => self.export_plan(&path),
            Action::OpenFindData => self.sources_window.open(),
            Action::OpenPlanStep(step) => {
                // Add to report (P8.6c) and practice data (P8.6e) need no data frame
                let free = rcraft_catalog::report::REPORT_SPECS
                    .iter()
                    .chain(rcraft_catalog::practice::SPECS)
                    .any(|s| s.entry == step.spec.entry && s.menu == step.spec.menu);
                if free {
                    self.perform(ctx, Action::OpenFreeSpec(step.spec));
                } else {
                    self.perform(ctx, Action::OpenSpec(step.spec));
                }
                if self
                    .spec_dialog
                    .menu_path()
                    .is_some_and(|p| p.ends_with(step.spec.entry))
                {
                    for (id, value) in &step.set {
                        self.spec_dialog.set_value(id, value);
                    }
                }
            }
            Action::OpenFeedback => {
                let place = self.feedback_place();
                self.feedback_window.open(feedback_file().as_ref(), &place);
            }
            Action::ReloadPlugins => {
                let loaded = load_plugins();
                let folder = plugins_folder().map_or_else(
                    || "RCraft cannot tell where plugins are kept on this computer".to_string(),
                    |d| d.display().to_string(),
                );
                let n = loaded.plugins.len();
                self.plugins = loaded.plugins;
                self.plugin_notes.push(format!(
                    "{n} plugin{} loaded from {folder}. A plugin is one .toml file there.",
                    if n == 1 { "" } else { "s" }
                ));
                self.plugin_notes.extend(loaded.problems);
            }
            Action::OpenObjectSpec(spec, name) => {
                // an object has no columns to choose from
                self.spec_dialog.open(
                    spec,
                    rcraft_rcodegen::dialog::Context {
                        dataset: name,
                        frames: Vec::new(),
                        columns: Vec::new(),
                    },
                );
            }
            Action::OpenFreeSpec(spec) => {
                // the Reports menu's dialogs need no data frame
                self.spec_dialog.open(
                    spec,
                    rcraft_rcodegen::dialog::Context {
                        dataset: "(report)".into(),
                        frames: Vec::new(),
                        columns: Vec::new(),
                    },
                );
            }
            Action::OpenPlotExport(plot) => {
                // a plot needs no data frame, so the dialog has no columns
                self.spec_dialog.open(
                    &rcraft_catalog::plot_export::EXPORT_PLOT,
                    rcraft_rcodegen::dialog::Context {
                        dataset: "(plot)".into(),
                        frames: Vec::new(),
                        columns: Vec::new(),
                    },
                );
                self.spec_dialog.set_text("plot", &plot);
            }
            Action::ShowWhenListed(name) => self.show_when_listed = Some(name),
            Action::Interrupt => {
                if let EngineState::Ready(engine) = &mut self.engine {
                    if engine.interrupt() == InterruptOutcome::SessionStopped {
                        self.needs_restart = true;
                    }
                }
            }
            Action::Restart => {
                if let EngineState::Ready(engine) = &mut self.engine {
                    // the translator followed an R that is gone
                    self.stata.forget_r();
                    match engine.restart() {
                        Ok(()) => {
                            self.needs_restart = false;
                            self.message = None;
                        }
                        Err(e) => self.message = Some(e.to_string()),
                    }
                }
            }
            Action::ClearResults => {
                if let EngineState::Ready(engine) = &mut self.engine {
                    engine.clear_results();
                }
            }
            Action::CopyLog => {
                if let Some(engine) = self.engine() {
                    ctx.copy_text(engine.log_text().to_string());
                }
            }
            Action::CopyScript => {
                if let Some(engine) = self.engine() {
                    ctx.copy_text(engine.script_text());
                }
            }
            Action::SetAccent(accent) => {
                self.accent = accent;
                look::apply_colors(ctx, accent);
                self.prefs.accent = accent;
                if self.keep_settings {
                    self.prefs.save();
                }
            }
            Action::SetTheme(theme) => {
                self.theme = theme;
                ctx.set_theme(theme);
                self.prefs.theme = Theme::of(theme);
                if self.keep_settings {
                    self.prefs.save();
                }
            }
            Action::NewSession => self.new_session(),
            Action::SwitchSession(i) => self.switch_session(i),
            Action::AskCloseSession(i) => self.confirm_close = Some(i),
            Action::AskRenameSession => self.renaming = Some(self.session_name.clone()),
            Action::ChooseFolder => {
                let here = self
                    .engine()
                    .and_then(|e| e.working_dir())
                    .map(std::path::PathBuf::from)
                    .filter(|d| d.is_dir());
                let mut chooser =
                    crate::platform::FileDialog::new().set_title("Choose the working folder");
                if let Some(dir) = here {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(dir) = chooser.pick_folder() {
                    self.perform(ctx, Action::SetFolder(dir));
                }
            }
            Action::SetFolder(dir) => {
                if let EngineState::Ready(engine) = &mut self.engine {
                    // R moves with an ordinary command, so it is in Results and the log
                    let path = dir.to_string_lossy().replace('\\', "/");
                    let code = format!("setwd({})", rcraft_rcodegen::r_string(&path));
                    match engine.submit(Source::Menu("Session > Working folder".into()), &code) {
                        Ok(_) => {
                            self.message = None;
                            engine.set_start_folder(Some(dir.clone()));
                            self.start_folder = Some(dir.clone());
                            if self.keep_settings {
                                rcraft_rhost::folder::save(&Env::from_process(), &dir);
                            }
                        }
                        Err(e) => self.message = Some(e.to_string()),
                    }
                }
            }
            Action::OpenScript => {
                if self.script_file.is_changed(&self.script) {
                    self.script_ask = Some(ScriptAsk::Choose);
                } else if let Some(path) = self.choose_script() {
                    self.perform(ctx, Action::OpenScriptPath(path));
                }
            }
            Action::OpenScriptPath(path) => {
                if self.script_file.is_changed(&self.script) {
                    self.script_ask = Some(ScriptAsk::Open(path));
                    return;
                }
                match ScriptFile::open(&path) {
                    Ok(opened) => {
                        let stata = opened.file.is_stata();
                        self.script = opened.text;
                        self.script_file = opened.file;
                        if stata != self.stata.on {
                            self.stata.on = stata;
                            self.completions.clear();
                        }
                        self.message = None;
                    }
                    Err(e) => self.message = Some(e),
                }
            }
            Action::SaveScript => match self.script_file.path().map(|p| p.to_path_buf()) {
                Some(path) => self.perform(ctx, Action::SaveScriptTo(path)),
                None => self.perform(ctx, Action::SaveScriptAs),
            },
            Action::SaveScriptAs => {
                let (kind, ext) = if self.stata.on {
                    ("Stata do-file", "do")
                } else {
                    ("R script", "R")
                };
                let name = self
                    .script_file
                    .path()
                    .and_then(|p| p.file_name())
                    .map_or_else(
                        || format!("script.{ext}"),
                        |n| n.to_string_lossy().into_owned(),
                    );
                let mut chooser = crate::platform::FileDialog::new()
                    .set_title("Save script")
                    .set_file_name(&name)
                    .add_filter(kind, &[ext]);
                if let Some(dir) = self.script_folder() {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(path) = chooser.save_file_or_name() {
                    self.perform(ctx, Action::SaveScriptTo(path));
                }
            }
            Action::SaveScriptTo(path) => {
                let text = self.script.clone();
                self.message = self.script_file.save(&path, &text).err();
            }
            Action::ScriptAnswer(answer) => {
                let Some(waiting) = self.script_ask.take() else {
                    return;
                };
                let Some(save_first) = answer else {
                    return;
                };
                if save_first {
                    self.perform(ctx, Action::SaveScript);
                    // not saved (cancelled or failed): nothing is replaced
                    if self.script_file.is_changed(&self.script) {
                        return;
                    }
                } else {
                    // the changes are let go
                    self.script_file = ScriptFile::unnamed(&self.script);
                }
                match waiting {
                    ScriptAsk::Open(path) => self.perform(ctx, Action::OpenScriptPath(path)),
                    ScriptAsk::Project(path) if crate::platform::saves_as_download() => {
                        self.open_project_zip(ctx, &path);
                    }
                    ScriptAsk::Project(path) => self.perform(ctx, Action::OpenProjectPath(path)),
                    // closing again asks about the next unsaved script, if any
                    ScriptAsk::Quit => self.perform(ctx, Action::Quit),
                    ScriptAsk::Choose => {
                        if let Some(path) = self.choose_script() {
                            self.perform(ctx, Action::OpenScriptPath(path));
                        }
                    }
                }
            }
            Action::OpenFind(replace) => {
                self.find.open = true;
                self.find.replace = replace;
                self.find.note = None;
                // what is selected is what to look for
                if let Some((a, b)) = editor_selection(ctx) {
                    if a != b {
                        let picked: String = self.script.chars().skip(a).take(b - a).collect();
                        if !picked.contains('\n') {
                            self.find.search.needle = picked;
                        }
                    }
                }
                ctx.memory_mut(|m| m.request_focus(egui::Id::new(FIND_ID)));
            }
            Action::CloseFind => {
                self.find.open = false;
                self.find.note = None;
                ctx.memory_mut(|m| m.request_focus(egui::Id::new(SCRIPT_ID)));
            }
            Action::FindStep(forward) => {
                let from = editor_selection(ctx).map_or(0, |(a, b)| if forward { b } else { a });
                match self.find.search.next(&self.script, from, forward) {
                    Some((a, b)) => {
                        select_in_editor(ctx, a, b);
                        let n = self.find.search.matches(&self.script).len();
                        self.find.note = Some(if n == 1 {
                            "1 found".into()
                        } else {
                            format!("{n} found")
                        });
                    }
                    None => self.find.note = Some("Not found".into()),
                }
            }
            Action::ReplaceOne => {
                let selected = editor_selection(ctx);
                let all = self.find.search.matches(&self.script);
                match selected.filter(|r| all.contains(r)) {
                    Some(range) => {
                        let (text, end) =
                            script_tools::replace_range(&self.script, range, &self.find.with);
                        self.script = text;
                        select_in_editor(ctx, end, end);
                        self.perform(ctx, Action::FindStep(true));
                    }
                    // nothing found is selected yet: find it first
                    None => self.perform(ctx, Action::FindStep(true)),
                }
            }
            Action::ReplaceAll => {
                let (text, n) =
                    script_tools::replace_all(&self.script, &self.find.search, &self.find.with);
                if n > 0 {
                    self.script = text;
                    select_in_editor(ctx, 0, 0);
                }
                self.find.note = Some(match n {
                    0 => "Not found".into(),
                    1 => "1 replaced".into(),
                    n => format!("{n} replaced"),
                });
            }
            Action::SaveSessionAs => {
                let stem = file_stem_of(&self.session_name);
                let mut chooser = crate::platform::FileDialog::new()
                    .set_title("Save session as")
                    .set_file_name(format!("{stem}.R"))
                    .add_filter("R script", &["R"])
                    .add_filter("Quarto document", &["qmd"])
                    .add_filter("R Markdown document", &["Rmd"]);
                if let Some(dir) = self.script_folder() {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(path) = chooser.save_file_or_name() {
                    self.perform(ctx, Action::SaveSessionTo(path));
                }
            }
            Action::SaveSessionTo(path) => {
                let Some(engine) = self.engine() else {
                    self.message = Some("R is not running, so there is no session to save.".into());
                    return;
                };
                let title = format!("RCraft session: {}", self.session_name);
                let ending = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase());
                let text = match ending.as_deref() {
                    Some("qmd") => engine.document_text(DocKind::Quarto, &title),
                    Some("rmd") => engine.document_text(DocKind::RMarkdown, &title),
                    _ => engine.script_text(),
                };
                self.message = crate::platform::write_file(&path, text.as_bytes())
                    .err()
                    .map(|e| format!("{}: {e}", path.display()));
            }
            Action::SaveSessionProjectAs => {
                // a browser has no folder to fill: the project is one .zip download
                if crate::platform::saves_as_download() {
                    self.download_session_project();
                    return;
                }
                let mut chooser =
                    crate::platform::FileDialog::new().set_title("Folder for the Quarto project");
                if let Some(dir) = self.script_folder() {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(dir) = chooser.pick_folder() {
                    self.perform(ctx, Action::SaveSessionProject(dir));
                }
            }
            Action::SaveSessionProject(dir) => {
                let Some(engine) = self.engine() else {
                    self.message = Some("R is not running, so there is no session to save.".into());
                    return;
                };
                let title = format!("RCraft session: {}", self.session_name);
                let doc = dir.join(format!("{}.qmd", file_stem_of(&self.session_name)));
                let config = dir.join("_quarto.yml");
                // nothing already there is written over
                if let Some(there) = [&config, &doc].into_iter().find(|p| p.exists()) {
                    self.message = Some(format!(
                        "{} is already there; choose an empty folder for the project.",
                        there.display()
                    ));
                    return;
                }
                let text = engine.document_text(DocKind::Quarto, &title);
                let written = std::fs::create_dir_all(&dir)
                    .and_then(|()| std::fs::write(&config, "project:\n  type: default\n"))
                    .and_then(|()| std::fs::write(&doc, text));
                self.message = written.err().map(|e| format!("{}: {e}", dir.display()));
            }
            Action::SaveProjectAs => {
                if crate::platform::saves_as_download() {
                    self.perform(ctx, Action::SaveProjectZip);
                    return;
                }
                let mut chooser =
                    crate::platform::FileDialog::new().set_title("Folder for the project");
                if let Some(dir) = self.script_folder() {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(dir) = chooser.pick_folder() {
                    self.perform(ctx, Action::SaveProjectTo(dir));
                }
            }
            Action::SaveProjectZip => {
                let Some(engine) = self.engine() else {
                    self.message = Some("R is not running, so there is no session to save.".into());
                    return;
                };
                let log = engine.log_text().to_string();
                let name = crate::project_zip::file_stem(&self.session_name);
                let proj = project::Project::new(&name, self.stata.on);
                let folder = std::path::Path::new(crate::project_zip::FOLDER);
                let code = format!(
                    "dir.create({}, showWarnings = FALSE, recursive = TRUE)\n{}",
                    rcraft_rcodegen::r_string(crate::project_zip::FOLDER),
                    project::save_code(folder, &proj, self.package_index.mirror())
                );
                let plan = self.plan_window.kept().map(|k| k.to_markdown());
                let source = Source::Menu("File > Save project".into());
                if let EngineState::Ready(engine) = &mut self.engine {
                    match engine.submit(source, &code) {
                        Ok(id) => {
                            self.message = None;
                            self.project_save = Some(crate::project_zip::SaveJob::new(
                                id,
                                proj,
                                self.script.clone(),
                                log,
                                plan,
                            ));
                        }
                        Err(e) => self.message = Some(e.to_string()),
                    }
                }
            }
            Action::SaveProjectTo(folder) => {
                let Some(engine) = self.engine() else {
                    self.message = Some("R is not running, so there is no session to save.".into());
                    return;
                };
                let log = engine.log_text().to_string();
                // a project already in the folder keeps its own file names
                let file = project::project_file(&folder);
                let proj = project::Project::read(&file).unwrap_or_else(|_| {
                    project::Project::new(&project::name_of(&folder), self.stata.on)
                });
                let text = self.script.clone();
                let written = std::fs::create_dir_all(&folder)
                    .map_err(|e| format!("{}: {e}", folder.display()))
                    .and_then(|()| self.script_file.save(&folder.join(&proj.script), &text))
                    .and_then(|()| {
                        std::fs::write(folder.join(&proj.log), log)
                            .and_then(|()| std::fs::write(&file, proj.to_text()))
                            .map_err(|e| format!("{}: {e}", folder.display()))
                    });
                if let Err(e) = written {
                    self.message = Some(e);
                    return;
                }
                self.recent_projects.add(&file.display().to_string());
                // the kept plan goes with the project (P8.6c), but never over a
                // plan.md that is not an RCraft plan
                if let Some(kept) = self.plan_window.kept() {
                    let path = folder.join(rcraft_catalog::plan_file::FILE);
                    let ours = !path.exists()
                        || self.plan_path.as_ref() == Some(&path)
                        || std::fs::read_to_string(&path)
                            .is_ok_and(|t| rcraft_catalog::plan_file::Kept::parse(&t).is_ok());
                    if ours && std::fs::write(&path, kept.to_markdown()).is_ok() {
                        self.plan_path = Some(path);
                    }
                }
                let code = project::save_code(&folder, &proj, self.package_index.mirror());
                self.perform(
                    ctx,
                    Action::Submit(Source::Menu("File > Save project".into()), code),
                );
            }
            Action::OpenProject => {
                if crate::platform::saves_as_download() {
                    // the file comes after this frame: it is handled when it arrives
                    self.project_pending = true;
                    crate::platform::FileDialog::new()
                        .set_title("Open project")
                        .add_filter("RCraft project (zip)", &["zip"])
                        .pick_archive_or_later();
                    return;
                }
                let mut chooser = crate::platform::FileDialog::new()
                    .set_title("Open project")
                    .add_filter("RCraft project", &[project::ENDING]);
                if let Some(dir) = self.script_folder() {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(path) = chooser.pick_file() {
                    self.perform(ctx, Action::OpenProjectPath(path));
                }
            }
            Action::OpenProjectPath(path) => {
                if self.script_file.is_changed(&self.script) {
                    self.script_ask = Some(ScriptAsk::Project(path));
                    return;
                }
                let proj = match project::Project::read(&path) {
                    Ok(p) => p,
                    Err(e) => {
                        // gone or damaged: off the recent list
                        self.recent_projects.forget(&path.display().to_string());
                        self.message = Some(e);
                        return;
                    }
                };
                self.recent_projects.add(&path.display().to_string());
                let folder = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                let script = folder.join(&proj.script);
                if script.exists() {
                    self.perform(ctx, Action::OpenScriptPath(script));
                }
                let code = project::open_code(&folder, &proj);
                self.perform(
                    ctx,
                    Action::Submit(Source::Menu("File > Open project".into()), code),
                );
                // the package list waits in the Packages window, to install what is missing
                if let Ok(list) = std::fs::read_to_string(folder.join(&proj.packages)) {
                    self.packages_window.load_lock_text(&list);
                }
                // the project's own plan, if it has one (P8.6c)
                self.plan_path = None;
                self.plan_window.clear_kept();
                self.load_plan(&folder);
                self.start_folder = Some(folder);
            }
            Action::PickVariable(name) => self.picked_variable = name,
            Action::GoToLine(line) => {
                let at = script_tools::line_start(&self.script, line);
                select_in_editor(ctx, at, at);
            }
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Properties (P8.1): the variable picked in Variables, or the data frame
    /// shown, as name and value pairs.
    fn properties_pane(&self, ui: &mut egui::Ui, pal: &Palette, out: &mut Vec<Action>) {
        let Some(name) = self.dataset.as_deref() else {
            return;
        };
        let Some(table) = self.engine().and_then(|e| e.table(name)) else {
            return;
        };
        let column = self
            .picked_variable
            .as_deref()
            .and_then(|v| table.columns.iter().find(|c| c.name == v));
        let rows = match column {
            Some(col) => crate::properties::of_column(col),
            None => crate::properties::of_table(name, table),
        };
        ui.separator();
        ui.horizontal(|ui| {
            look::section_title(
                ui,
                pal,
                if column.is_some() {
                    "Selected variable"
                } else {
                    "Current data"
                },
            );
            if column.is_some()
                && ui
                    .small_button("whole data")
                    .on_hover_text("Back to the whole data")
                    .clicked()
            {
                out.push(Action::PickVariable(None));
            }
        });
        egui::Grid::new("properties")
            .num_columns(2)
            .spacing([8.0, 2.0])
            // rows as tall as their small text, not as tall as a button
            .min_row_height(ui.text_style_height(&TextStyle::Small))
            .show(ui, |ui| {
                for (key, value) in rows {
                    ui.label(RichText::new(key).small().color(pal.dim));
                    ui.add(egui::Label::new(RichText::new(value).small()).wrap());
                    ui.end_row();
                }
            });
    }

    /// The find bar above the Script Editor.
    fn find_bar(&mut self, ui: &mut egui::Ui, pal: &Palette, out: &mut Vec<Action>) {
        if !self.find.open {
            return;
        }
        ui.horizontal(|ui| {
            ui.label("Find");
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.find.search.needle)
                    .id(egui::Id::new(FIND_ID))
                    .desired_width(160.0),
            );
            if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let back = ui.input(|i| i.modifiers.shift);
                out.push(Action::FindStep(!back));
                field.request_focus();
            }
            if field.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                out.push(Action::CloseFind);
            }
            ui.checkbox(&mut self.find.search.match_case, "Match case");
            ui.checkbox(&mut self.find.search.whole_word, "Whole word");
            if ui.button("Next").clicked() {
                out.push(Action::FindStep(true));
            }
            if ui.button("Previous").clicked() {
                out.push(Action::FindStep(false));
            }
            if let Some(note) = &self.find.note {
                ui.label(RichText::new(note).small().color(pal.dim));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("✕").on_hover_text("Close (Esc)").clicked() {
                    out.push(Action::CloseFind);
                }
                if !self.find.replace && ui.small_button("Replace…").clicked() {
                    self.find.replace = true;
                }
            });
        });
        if self.find.replace {
            ui.horizontal(|ui| {
                ui.label("Replace with");
                ui.add(egui::TextEdit::singleline(&mut self.find.with).desired_width(160.0));
                if ui.button("Replace").clicked() {
                    out.push(Action::ReplaceOne);
                }
                if ui.button("Replace all").clicked() {
                    out.push(Action::ReplaceAll);
                }
            });
        }
    }

    /// Where the script's file choosers start: its own folder, or R's.
    fn script_folder(&self) -> Option<std::path::PathBuf> {
        self.script_file
            .path()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .or_else(|| {
                self.engine()
                    .and_then(|e| e.working_dir())
                    .map(std::path::PathBuf::from)
            })
    }

    /// What the plan window asked for (P8.6a-c).
    fn plan_asked(&mut self, ctx: &egui::Context, asked: PlanOut) {
        match asked {
            PlanOut::Open(step) => self.perform(ctx, Action::OpenPlanStep(Box::new(step))),
            PlanOut::FindData => self.perform(ctx, Action::OpenFindData),
            PlanOut::Practice(ex) => self.perform(ctx, Action::OpenPlanStep(Box::new(ex.step()))),
            PlanOut::Keep(kept) => self.keep_plan(*kept),
            PlanOut::Changed => self.write_plan(),
            PlanOut::Export => {
                let mut chooser = crate::platform::FileDialog::new()
                    .set_title("Export the plan as a pre-registration")
                    .set_file_name("preregistration.md")
                    .add_filter("Markdown", &["md"]);
                if let Some(dir) = self.plan_path.as_ref().and_then(|p| p.parent()) {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(path) = chooser.save_file_or_name() {
                    self.perform(ctx, Action::ExportPlanTo(path));
                }
            }
        }
    }

    /// Keep this plan: `plan.md` beside the script (or in R's working
    /// folder). A plan.md there that is not the kept plan is not written over.
    fn keep_plan(&mut self, kept: rcraft_catalog::plan_file::Kept) {
        let Some(folder) = self.script_folder() else {
            self.message = Some(
                "Save the script, or start R, first: the plan is kept beside the script.".into(),
            );
            return;
        };
        let path = folder.join(rcraft_catalog::plan_file::FILE);
        if path.exists() && self.plan_path.as_ref() != Some(&path) {
            self.message = Some(format!(
                "{} already exists; it was left as it is. Open Plan my analysis again to see \
                 the plan kept there, or move that file first.",
                path.display()
            ));
            return;
        }
        if let Err(e) = std::fs::write(&path, kept.to_markdown()) {
            self.message = Some(format!("{}: {e}", path.display()));
            return;
        }
        self.plan_seen = self.newest_command();
        self.plan_window.set_kept(kept, &path.display().to_string());
        self.plan_path = Some(path);
    }

    /// Writes the kept plan again (a tick or a note).
    fn write_plan(&mut self) {
        let (Some(path), Some(kept)) = (&self.plan_path, self.plan_window.kept()) else {
            return;
        };
        if let Err(e) = std::fs::write(path, kept.to_markdown()) {
            self.message = Some(format!("{}: {e}", path.display()));
        }
    }

    /// Reads the plan kept in `folder`, if there is one RCraft can read.
    fn load_plan(&mut self, folder: &std::path::Path) {
        use rcraft_catalog::plan_file::{Kept, FILE, MAX_BYTES};
        let path = folder.join(FILE);
        let small = std::fs::metadata(&path).is_ok_and(|m| m.len() <= MAX_BYTES);
        let Some(kept) = small
            .then(|| std::fs::read_to_string(&path).ok())
            .flatten()
            .and_then(|t| Kept::parse(&t).ok())
        else {
            return;
        };
        self.plan_seen = self.newest_command();
        self.plan_window.set_kept(kept, &path.display().to_string());
        self.plan_path = Some(path);
    }

    /// The id of the newest command in the history (0 if none).
    fn newest_command(&self) -> rcraft_engine::history::CommandId {
        self.engine()
            .and_then(|e| e.history().entries().last().map(|h| h.id))
            .unwrap_or(0)
    }

    /// Ticks the kept plan's checklist from the dialogs run since last time,
    /// and logs a Statistics dialog that is not in the plan.
    fn tick_plan(&mut self) {
        if self.plan_window.kept().is_none() {
            return;
        }
        let mut runs = Vec::new();
        let mut seen = self.plan_seen;
        if let Some(engine) = self.engine() {
            for h in engine
                .history()
                .entries()
                .iter()
                .filter(|h| h.id > self.plan_seen)
            {
                // commands finish in order: wait for the first still running
                let Some(outcome) = h.outcome else {
                    break;
                };
                seen = h.id;
                if let (Outcome::Ok, Source::Menu(menu)) = (outcome, &h.source) {
                    runs.push(menu.clone());
                }
            }
        }
        self.plan_seen = seen;
        if runs.is_empty() {
            return;
        }
        let today = rcraft_engine::package_index::today();
        let mut changed = false;
        if let Some(kept) = self.plan_window.kept_mut() {
            for menu in &runs {
                changed |= kept.ran(menu, &today);
            }
        }
        if changed {
            self.write_plan();
        }
    }

    /// Writes the kept plan as a pre-registration to `path`.
    fn export_plan(&mut self, path: &std::path::Path) {
        let Some(kept) = self.plan_window.kept() else {
            return;
        };
        let today = rcraft_engine::package_index::today();
        // the main step's R, when the data frame it was made on is open
        let code = self
            .dataset
            .as_deref()
            .filter(|d| *d == kept.dataset)
            .and_then(|d| self.dialog_context(d))
            .and_then(|c| kept.plan().main.code(&c, self.prefs.style).ok());
        let text = kept.preregistration(&today, code.as_deref());
        self.message = Some(match crate::platform::write_file(path, text.as_bytes()) {
            Ok(()) => format!("The pre-registration is in {}.", path.display()),
            Err(e) => format!("{}: {e}", path.display()),
        });
    }

    /// A browser's "Save session as Quarto project": `_quarto.yml` and the
    /// session's `.qmd` in one `.zip` the page downloads.
    fn download_session_project(&mut self) {
        let Some(engine) = self.engine() else {
            self.message = Some("R is not running, so there is no session to save.".into());
            return;
        };
        let title = format!("RCraft session: {}", self.session_name);
        let stem = file_stem_of(&self.session_name);
        let text = engine.document_text(DocKind::Quarto, &title);
        let doc = format!("{stem}.qmd");
        let made = rcraft_rdata::pack::zip(&[
            ("_quarto.yml", "project:\n  type: default\n".as_bytes()),
            (doc.as_str(), text.as_bytes()),
        ]);
        let zip_name = std::path::PathBuf::from(format!("{stem}-quarto.zip"));
        self.message = match made {
            Ok(bytes) => match crate::platform::write_file(&zip_name, &bytes) {
                Ok(()) => Some(format!("Downloaded {}.", zip_name.display())),
                Err(e) => Some(format!("{}: {e}", zip_name.display())),
            },
            Err(why) => Some(format!("Could not make the Quarto project: {why}")),
        };
    }

    /// File > Open script...: an R script or a Stata do-file.
    fn choose_script(&self) -> Option<std::path::PathBuf> {
        let mut chooser = crate::platform::FileDialog::new()
            .set_title("Open script")
            .add_filter("R script or Stata do-file", &["R", "r", "do", "doh"])
            .add_filter("All files", &["*"]);
        if let Some(dir) = self.script_folder() {
            chooser = chooser.set_directory(dir);
        }
        chooser.pick_file()
    }

    /// P8.5.12d, the browser only: puts back the packages the last visit
    /// installed from webR's site, and keeps the ones installed now.
    fn package_step(&mut self) {
        use crate::package_keep::Step;
        if cfg!(test) || !crate::platform::blob_kept() {
            return;
        }
        let EngineState::Ready(engine) = &mut self.engine else {
            return;
        };
        match self.pkg_keep.tick(engine) {
            Step::Nothing | Step::Kept => {}
            Step::Restored(names) => {
                engine.echo(
                    "# packages from your last visit",
                    &format!(
                        "Packages from your last visit are back: {}.",
                        names.join(", ")
                    ),
                    Outcome::Ok,
                );
            }
            Step::Problem(why) => self.message = Some(why),
        }
    }

    /// P2C.17g, the browser only: gives R the asdocx defaults kept last
    /// visit, and keeps them again after `asdocx setdefaults`.
    fn asdocx_defaults_step(&mut self) {
        if cfg!(test) || !crate::platform::store_kept() {
            return;
        }
        if let EngineState::Ready(engine) = &mut self.engine {
            self.asdocx_keep.tick(engine);
        }
    }

    /// R's workspace in the browser's database (P8.5.5b): kept after commands
    /// have run, found for the restore card, and loaded again on Restore.
    fn workspace_step(&mut self, ctx: &egui::Context) {
        use crate::workspace_keep::{self as keep, Step};
        if cfg!(test) || !(crate::platform::blob_kept() || crate::platform::saves_as_download()) {
            return;
        }
        if let Some(why) = crate::platform::take_blob_problem() {
            self.message = Some(why);
        }
        // the offer waits for the bytes the last visit kept
        if let Some(offer) = &self.restore_offer {
            if offer.data {
                self.restore_bytes.look(keep::KEY);
                self.restore_results.look(keep::RESULTS_KEY);
            }
            return;
        }
        // Restore was chosen: give R the file, then load it
        if self.restore_load.is_some()
            || self.restore_path.is_some()
            || self.restore_shown.is_some()
        {
            let quiet = matches!(&self.engine, EngineState::Ready(e) if e.is_quiet());
            if !quiet || crate::platform::sending() {
                return;
            }
            // the Results shown last time, with their plots, go back first
            if let Some(bytes) = self.restore_shown.take() {
                if let EngineState::Ready(engine) = &mut self.engine {
                    let mut n = 0;
                    let put = &mut |name: &str, png: &[u8]| {
                        n += 1;
                        crate::platform::give_to_r(&format!("restored-{n}-{name}"), png)
                            .map(std::path::PathBuf::from)
                    };
                    if !engine.restore_results(&bytes, put) {
                        self.message = Some("The Results kept last time could not be read.".into());
                    }
                }
                return;
            }
            if let Some(path) = self.restore_path.take() {
                self.perform(
                    ctx,
                    Action::Submit(
                        Source::Menu(self.restore_label.into()),
                        keep::load_code(&path),
                    ),
                );
                self.ws_keep = keep::WorkspaceKeep::default();
                // the documents asdoc wrote come back with the objects; their files do not
                self.rewrite_documents = crate::platform::saves_as_download();
            } else if let Some(bytes) = self.restore_load.take() {
                match crate::platform::give_to_r("rcraft-workspace.RData", &bytes) {
                    Some(path) => self.restore_path = Some(path),
                    None => self.message = Some("R could not be given your data.".into()),
                }
            }
            return;
        }
        let newest = self.newest_command();
        let now = ctx.input(|i| i.time);
        let EngineState::Ready(engine) = &mut self.engine else {
            return;
        };
        if self.ws_keep.keep_results(engine, now, newest) {
            self.data_kept = true;
        }
        match self.ws_keep.tick(engine, now, newest) {
            Step::Nothing => {}
            Step::Kept => self.data_kept = true,
            Step::Emptied => {
                crate::platform::blob_remove(keep::KEY);
            }
            Step::Problem(why) => self.message = Some(why),
        }
    }

    /// Keeps the script and the kept plan in the browser's storage a moment
    /// after they change (P8.5.5). Does nothing on the desktop, and waits
    /// while the last visit's work is still being offered back.
    fn autosave_step(&mut self, ctx: &egui::Context) {
        if cfg!(test) || !crate::platform::store_kept() || self.restore_offer.is_some() {
            return;
        }
        ctx.request_repaint_after(Duration::from_secs(2));
        if !self.autosave.due(ctx.input(|i| i.time)) {
            return;
        }
        let saved = crate::autosave::Saved {
            stamp: crate::platform::stamp(),
            name: self.session_name.clone(),
            script: self.script.clone(),
            plan: self.plan_window.kept().map(|k| k.to_markdown()),
            data: self.data_kept,
        };
        if !saved.is_worth_restoring(SCRIPT_START) {
            // back to a blank session: nothing old is offered next time
            crate::platform::store_remove(crate::autosave::KEY);
            self.autosave.forget();
            return;
        }
        let kept = self.autosave.keep(&saved, |text| {
            crate::platform::store_put(crate::autosave::KEY, text)
        });
        if let Some(why) = kept {
            self.message = Some(why);
        }
    }

    /// Offers the work an earlier visit kept: restore it, or start fresh.
    fn restore_question(&mut self, ctx: &egui::Context) {
        // the first-run question about decimals is answered first, so only one card shows
        if self.prefs.is_kept() && self.prefs.decimals.is_none() {
            return;
        }
        let Some(saved) = self.restore_offer.clone() else {
            return;
        };
        let mut answer = None;
        egui::Window::new("Restore your last session?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let plan = if saved.plan.is_some() {
                    " and a plan"
                } else {
                    ""
                };
                let when = if saved.stamp.is_empty() {
                    String::new()
                } else {
                    format!(" from {}", saved.stamp)
                };
                ui.label(format!(
                    "RCraft kept your work{when}: a script of {} lines{plan}.",
                    saved.lines()
                ));
                let waiting = saved.data
                    && (self.restore_bytes.is_asking() || self.restore_results.is_asking());
                if saved.data {
                    let size = self.restore_bytes.len() + self.restore_results.len();
                    if waiting {
                        ui.label("Your data and results are kept too; looking for them…");
                    } else if size > 0 {
                        ui.label(format!(
                            "Your data and the results shown are kept too ({}).",
                            crate::workspace_keep::size_words(size)
                        ));
                    } else {
                        ui.label(
                            "Your data could not be found; run the script again to get it back.",
                        );
                    }
                } else {
                    ui.label("Your data was not kept, so run the script again to get it back.");
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!waiting, egui::Button::new("Restore"))
                        .clicked()
                    {
                        answer = Some(true);
                    }
                    if ui.button("Start fresh").clicked() {
                        answer = Some(false);
                    }
                });
            });
        match answer {
            Some(true) => {
                self.script = saved.script;
                self.restore_load = self.restore_bytes.take();
                self.restore_shown = self.restore_results.take();
                if let Some(kept) = saved
                    .plan
                    .and_then(|p| rcraft_catalog::plan_file::Kept::parse(&p).ok())
                {
                    self.plan_seen = self.newest_command();
                    self.plan_window.set_kept(kept, "this browser's autosave");
                }
                self.restore_offer = None;
            }
            Some(false) => {
                crate::platform::store_remove(crate::autosave::KEY);
                crate::platform::blob_remove(crate::workspace_keep::KEY);
                crate::platform::blob_remove(crate::workspace_keep::RESULTS_KEY);
                self.data_kept = false;
                self.restore_offer = None;
            }
            None => {}
        }
    }

    /// Asks whether to save the script's changes before another replaces it.
    fn script_question(&mut self, ctx: &egui::Context, out: &mut Vec<Action>) {
        if self.script_ask.is_none() {
            return;
        }
        let name = self
            .script_file
            .title(&self.script)
            .trim_end_matches(" •")
            .to_string();
        // closing with several sessions: say whose script it is
        let name = if self.script_ask == Some(ScriptAsk::Quit) && self.sessions.len() > 1 {
            format!("{name} in session {}", self.session_name)
        } else {
            name
        };
        egui::Window::new("Save the script?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(format!("{name} has changes that are not saved."));
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        out.push(Action::ScriptAnswer(Some(true)));
                    }
                    if ui.button("Don't save").clicked() {
                        out.push(Action::ScriptAnswer(Some(false)));
                    }
                    if ui.button("Cancel").clicked() {
                        out.push(Action::ScriptAnswer(None));
                    }
                });
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

impl App {
    /// What Tab does on an `rc` line: the line completed as far as it can be,
    /// and, when several words fit, the choices shown above the line.
    /// Tab on a Stata line, from what the session holds: the variables of the
    /// data in memory (as R last sent them) and the files of R's folder.
    fn complete_stata(&self, line: &str) -> Option<(String, Vec<String>)> {
        let variables: Vec<String> = self
            .stata
            .live
            .data()
            .and_then(|d| self.engine().and_then(|e| e.table(d)))
            .map(|t| t.columns.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default();
        let folder = self
            .engine()
            .and_then(|e| e.working_dir())
            .map(std::path::PathBuf::from);
        self.stata.complete(line, &variables, folder.as_deref())
    }

    /// Cards under errors that name something R could not find (P8.7e): asks R
    /// what the failing line names, and turns the answers into offers.
    fn follow_errors(&mut self) {
        let EngineState::Ready(engine) = &mut self.engine else {
            return;
        };
        self.fixes.update(engine, self.dataset.as_deref(), &|code| {
            stata_mode::parts(code).is_some()
        });
    }

    /// A click on a card under an error.
    fn error_click(&mut self, ctx: &egui::Context, click: FixClick) {
        match click {
            // the corrected line is a new command: History, the log and the Script show it
            FixClick::Run(line) => self.perform(ctx, Action::Submit(Source::Typed, line)),
            FixClick::ShowVariables(command) => {
                self.side_tab = SideTab::Variables;
                // a data frame of the session the line names is the one shown
                let frame = self.fixes.frame_named(command).map(str::to_string);
                let listed = frame.filter(|name| {
                    self.engine().is_some_and(|e| {
                        e.workspace()
                            .iter()
                            .any(|w| &w.name == name && w.is_data_frame())
                    })
                });
                if let Some(name) = listed {
                    if self.dataset.as_deref() != Some(name.as_str()) {
                        self.perform(ctx, Action::SelectDataset(Some(name)));
                    }
                }
                self.fixes.toggle_columns(command);
            }
            FixClick::Explain(command) => self.fixes.toggle_explain(command),
        }
    }

    /// P8.5.3l: a Save as command has ended in the browser: the file R wrote
    /// goes to the user as a download (and out of R's own files). A command
    /// R stopped in wrote nothing; its message in Results says why.
    fn follow_downloads(&mut self) {
        if self.downloads.is_empty() {
            return;
        }
        let EngineState::Ready(engine) = &mut self.engine else {
            self.downloads.clear();
            return;
        };
        let mut left = Vec::new();
        for (id, path) in std::mem::take(&mut self.downloads) {
            match engine.history().get(id).and_then(|h| h.outcome) {
                None => left.push((id, path)),
                Some(Outcome::Ok) => {
                    // a name without a folder is in the folder R works in
                    let full = match engine.working_dir() {
                        Some(dir) if path.is_relative() => PathBuf::from(dir).join(&path),
                        _ => path.clone(),
                    };
                    let name = path
                        .file_name()
                        .map_or_else(|| "data".into(), |n| n.to_string_lossy().into_owned());
                    match engine.take_written(&full, DOWNLOAD_MAX_BYTES) {
                        rcraft_engine::FileTake::Later => left.push((id, path)),
                        rcraft_engine::FileTake::Bytes(bytes) => {
                            if let Err(why) = crate::platform::download(&name, &bytes) {
                                self.message =
                                    Some(format!("The browser did not download {name}: {why}"));
                            }
                        }
                        rcraft_engine::FileTake::TooLarge => {
                            self.message = Some(format!(
                                "{name} is over {} MB, too big for the browser to download. \
                                 Save part of the data, or use the desktop app.",
                                DOWNLOAD_MAX_BYTES / 1_000_000
                            ));
                        }
                        rcraft_engine::FileTake::Failed(why) => {
                            self.message =
                                Some(format!("The browser could not read {name} from R: {why}"));
                        }
                    }
                }
                Some(_) => {}
            }
        }
        self.downloads = left;
    }

    /// P2C.17w: a click on an asdoc file line: R says where the file is, then
    /// it is opened (desktop) or its newest bytes are downloaded (browser).
    fn follow_document_open(&mut self) {
        let Some(job) = &mut self.document_open else {
            return;
        };
        let EngineState::Ready(engine) = &mut self.engine else {
            self.document_open = None;
            return;
        };
        match job.step(engine) {
            crate::asdoc_link::Done::Waiting => {}
            crate::asdoc_link::Done::Finished(words) => {
                self.document_open = None;
                self.message = words;
            }
        }
    }

    /// P2C.17w: after a kept workspace or a project is loaded in the
    /// browser, the documents asdoc wrote are written again (R's files start
    /// empty on every visit; the documents' state came back with the objects).
    fn follow_rewrite_documents(&mut self) {
        if !self.rewrite_documents {
            return;
        }
        if let EngineState::Ready(engine) = &mut self.engine {
            self.rewrite_documents = false;
            // a hidden question, asked after the load command, which comes first
            engine.query(crate::asdoc_link::REWRITE_CODE);
        }
    }

    /// A project zip the user gave: its script, plan and package list go in
    /// their places, and its saved objects are loaded into R (P8.5.5c).
    fn open_project_zip(&mut self, _ctx: &egui::Context, path: &std::path::Path) {
        // the project's script replaces this one: ask first, as the desktop does
        if self.script_file.is_changed(&self.script) {
            self.script_ask = Some(ScriptAsk::Project(path.to_path_buf()));
            return;
        }
        let name = path.file_name().map_or_else(
            || "project.zip".into(),
            |n| n.to_string_lossy().into_owned(),
        );
        let bytes = match crate::platform::read_file(path) {
            Ok(b) => b,
            Err(e) => {
                self.message = Some(format!("{name}: {e}"));
                return;
            }
        };
        let opened = match crate::project_zip::read(&bytes, &name) {
            Ok(o) => o,
            Err(why) => {
                self.message = Some(why);
                return;
            }
        };
        self.script_file = ScriptFile::unnamed(&opened.script);
        self.script = opened.script;
        self.plan_path = None;
        self.plan_window.clear_kept();
        if let Some(kept) = opened
            .plan
            .and_then(|p| rcraft_catalog::plan_file::Kept::parse(&p).ok())
        {
            self.plan_seen = self.newest_command();
            self.plan_window.set_kept(kept, &name);
        }
        if let Some(list) = opened.packages {
            self.packages_window.load_lock_text(&list);
        }
        if opened.workspace.is_some() {
            self.restore_label = "File > Open project";
            self.restore_load = opened.workspace;
        }
        self.message = Some(format!("Opened the project {}.", opened.project.name));
    }

    /// The project zip being saved: when R has written its files, they are
    /// zipped and downloaded.
    fn follow_project_zip(&mut self) {
        let EngineState::Ready(engine) = &mut self.engine else {
            self.project_save = None;
            return;
        };
        let Some(job) = &mut self.project_save else {
            return;
        };
        let Some(done) = job.step(engine) else {
            return;
        };
        let name = format!("{}.zip", crate::project_zip::file_stem(&job.project.name));
        self.project_save = None;
        self.message = match done {
            Ok(bytes) => crate::platform::download(&name, &bytes)
                .err()
                .map(|why| format!("The browser did not download {name}: {why}")),
            Err(why) => Some(why),
        };
    }

    /// An install started from an offer in Results has ended: if it worked,
    /// note it and run the command again when that was asked for.
    fn follow_offered_install(&mut self, ctx: &egui::Context) {
        let Some((id, package, rerun)) = self.offers.running.clone() else {
            return;
        };
        let EngineState::Ready(engine) = &mut self.engine else {
            self.offers.running = None;
            return;
        };
        match engine.history().get(id).and_then(|h| h.outcome) {
            None => {}
            Some(Outcome::Ok) => {
                self.offers.running = None;
                self.offers.done.push((package, id));
                match rerun {
                    Some(Rerun::R(source, code)) => {
                        if let Err(e) = engine.submit(source, &code) {
                            self.message = Some(e.to_string());
                        }
                    }
                    // through the Stata path, so the line is translated afresh
                    Some(Rerun::Stata(source, text)) => {
                        self.perform(ctx, Action::SubmitStata(source, text));
                    }
                    None => {}
                }
            }
            // R's messages in Results say why
            Some(_) => self.offers.running = None,
        }
    }

    #[cfg(test)]
    fn complete_rc(&mut self) -> Option<String> {
        let line = self.command.clone();
        self.complete_rc_line(&line)
    }

    /// Completes an `rc` line's start (the text before the cursor).
    fn complete_rc_line(&mut self, before: &str) -> Option<String> {
        let cran = |p: &str| -> Vec<String> {
            self.package_index
                .index()
                .map(|ix| {
                    ix.with_prefix(p)
                        .iter()
                        .take(60)
                        .map(|q| q.name.clone())
                        .collect()
                })
                .unwrap_or_default()
        };
        let mine = |p: &str| -> Vec<String> {
            self.packages_window
                .installed_names()
                .into_iter()
                .filter(|n| n.starts_with(p))
                .collect()
        };
        let c = rc::complete(before, &cran, &mine)?;
        if c.options.is_empty() {
            self.completions.clear();
            return None;
        }
        let typed = before.get(c.from..).unwrap_or("").to_string();
        let common = rc::common_prefix(&c.options);
        let mut line = before.get(..c.from).unwrap_or("").to_string();
        line.push_str(if common.len() > typed.len() {
            &common
        } else {
            &typed
        });
        if let [only] = c.options.as_slice() {
            if !only.ends_with('(') {
                line.push(' ');
            }
            self.completions.clear();
        } else {
            self.completions = c.options;
        }
        Some(line)
    }

    /// Carries out a typed `rc` command. The ones that change packages open the
    /// Packages window with the list to say yes to; the others answer here, in
    /// Results, and are recorded in the log and the history like any command.
    /// `ssc install name` in Stata mode (P2B.11): the R package of the same
    /// name, through `rc install` (the list to say yes to), when CRAN has
    /// one; otherwise it says so, and nothing is installed.
    fn offer_for_ssc(&mut self, name: &str) {
        self.package_index.ensure_loaded();
        let on_cran = self.package_index.index().map(|ix| ix.get(name).is_some());
        let loading = matches!(
            self.package_index.status(),
            rcraft_engine::IndexStatus::Loading
        );
        let shown = format!("ssc install {name}");
        let text = match on_cran {
            Some(true) => {
                let install = Rc::Install {
                    packages: vec![name.to_string()],
                    version: None,
                    from: rcraft_rcodegen::packages::InstallFrom::Default,
                };
                self.run_rc(install, &format!("rc install {name}"));
                return;
            }
            Some(false) => format!(
                "No R package called {name} on CRAN, so nothing is offered: {name} is a Stata add-on, \
                 and its commands are not translated. rc search {name} looks for R packages about it."
            ),
            None if loading => format!(
                "The CRAN package list is being read; type rc install {name} in a moment if CRAN has it."
            ),
            None => format!(
                "Whether CRAN has an R package called {name} is not known yet: the package list is not \
                 on this computer (Packages > Find and install downloads it). Then rc install {name} \
                 installs it, if it is there."
            ),
        };
        if let EngineState::Ready(engine) = &mut self.engine {
            engine.echo(&shown, &text, Outcome::Error);
        }
    }

    fn run_rc(&mut self, command: Rc, line: &str) {
        let EngineState::Ready(engine) = &mut self.engine else {
            self.message = Some("Wait until R has started, then type the command again.".into());
            return;
        };
        self.package_index.ensure_loaded();
        let loading = matches!(
            self.package_index.status(),
            rcraft_engine::IndexStatus::Loading
        );
        let no_list = "The CRAN package list is not on this computer yet. Open Packages > Find \
                       and install and press \"Download the package list\" (about 15 MB); \
                       searching then works offline.";
        let reading = "The saved package list is being read. Type the command again in a second.";
        match command {
            Rc::Help => {
                engine.echo(line, rcraft_rcodegen::rc::HELP, Outcome::Ok);
            }
            Rc::Search { words } => {
                let text = match self.package_index.index() {
                    None => (if loading { reading } else { no_list }).to_string(),
                    Some(_) => {
                        let hits = self.package_index.search(&words, &Filters::default(), 15);
                        if hits.is_empty() {
                            format!("No package on CRAN matches \"{words}\".")
                        } else {
                            let mut text = format!("Best matches for \"{words}\":\n");
                            for (p, _) in &hits {
                                text.push_str(&format!("  {}\n", summary_line(p)));
                            }
                            text.push_str("rc describe NAME tells more; rc install NAME installs.");
                            text
                        }
                    }
                };
                let ok = self.package_index.index().is_some();
                engine.echo(line, &text, if ok { Outcome::Ok } else { Outcome::Error });
            }
            Rc::Describe { package } => {
                let (text, ok) = match self.package_index.index() {
                    None => ((if loading { reading } else { no_list }).to_string(), false),
                    Some(ix) => match describe(ix, &package) {
                        Some(d) => (d.to_text(), true),
                        None => match ix.get_ignoring_case(&package) {
                            Some(p) => (
                                format!(
                                    "No package \"{package}\" on CRAN. Did you mean \"{}\"?",
                                    p.name
                                ),
                                false,
                            ),
                            None => (format!("No package \"{package}\" on CRAN."), false),
                        },
                    },
                };
                engine.echo(line, &text, if ok { Outcome::Ok } else { Outcome::Error });
            }
            Rc::Installed { filter } => {
                let code = rc::installed_code(line, &filter);
                if let Err(e) = engine.submit(Source::Typed, &code) {
                    self.message = Some(e.to_string());
                }
            }
            Rc::InstallFrom { source, what } => {
                engine.echo(
                    line,
                    "Opening the Packages window: it looks the source up, then shows the list to say yes to. Nothing is installed before that.",
                    Outcome::Ok,
                );
                self.packages_window.start_source(source, what);
            }
            Rc::Install { .. } | Rc::Update { .. } | Rc::Remove { .. } => {
                engine.echo(
                    line,
                    "Opening the Packages window with the list. Nothing happens until you say yes there.",
                    Outcome::Ok,
                );
                self.packages_window.start_rc(command);
            }
        }
    }
}

impl App {
    /// Draws one frame and carries out what was asked. The window and the
    /// offscreen picture (`headless.rs`) both call this.
    pub fn ui(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.hold_close() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.poll(ctx);
        self.autosave_step(ctx);
        self.workspace_step(ctx);
        self.package_step();
        self.asdocx_defaults_step();
        self.follow_rewrite_documents();
        self.follow_offered_install(ctx);
        self.follow_downloads();
        self.follow_document_open();
        self.follow_project_zip();
        self.follow_errors();
        // the dialogs' file choosers open in the folder R is working in
        let folder = self
            .engine()
            .and_then(|e| e.working_dir())
            .map(std::path::PathBuf::from);
        self.import.set_folder(folder.clone());
        self.spec_dialog.set_folder(folder);
        let dark = ctx.style().visuals.dark_mode;
        self.track_open_frames();
        let pal = Palette::new(self.accent, dark);
        let mut actions: Vec<Action> = Vec::new();
        let busy = self.engine().is_some_and(Engine::is_busy);

        // the linen look: a light menu bar, the side panel, and the Script,
        // Results and Command panes on cards over the backdrop (look.rs)
        let accent = self.accent;
        egui::TopBottomPanel::top("menu")
            .frame(look::panel_frame(&pal, Panel::Menu))
            .show(ctx, |ui| {
                self.menu_bar(ui, &pal, &mut actions);
            });
        egui::TopBottomPanel::bottom("status")
            .frame(look::panel_frame(&pal, Panel::Status))
            .show_separator_line(false)
            .show(ctx, |ui| self.status_bar(ui, &pal, &mut actions));
        // the Command and Script panels give way so the Results area keeps its height
        let room = ctx.available_rect().height();
        egui::TopBottomPanel::bottom("command")
            .resizable(true)
            .frame(look::panel_frame(&pal, Panel::Work))
            .show_separator_line(false)
            .default_height(COMMAND_PANE_HEIGHT)
            .min_height(COMMAND_PANE_MIN_HEIGHT)
            .max_height(
                (room - SCRIPT_PANE_MIN_HEIGHT - RESULTS_MIN_HEIGHT).max(COMMAND_PANE_MIN_HEIGHT),
            )
            .show(ctx, |ui| {
                look::card(ui, &pal, |ui| {
                    self.command_pane(ui, &pal, busy, &mut actions);
                    let typing = ui.memory(|m| m.has_focus(egui::Id::new(COMMAND_ID)));
                    look::active_mark(ui, &pal, typing);
                });
            });
        egui::SidePanel::left("left")
            .resizable(true)
            .frame(look::panel_frame(&pal, Panel::Side))
            .show_separator_line(false)
            .default_width(265.0)
            .width_range(160.0..=480.0)
            .show(ctx, |ui| {
                *ui.visuals_mut() = look::sidebar_visuals(accent, dark);
                self.side_panel(ui, &pal, &mut actions);
            });
        egui::TopBottomPanel::top("script")
            .resizable(true)
            .frame(look::panel_frame(&pal, Panel::Work))
            .show_separator_line(false)
            .default_height(190.0)
            .min_height(SCRIPT_PANE_MIN_HEIGHT)
            .max_height(
                (ctx.available_rect().height() - RESULTS_MIN_HEIGHT).max(SCRIPT_PANE_MIN_HEIGHT),
            )
            .show(ctx, |ui| {
                look::card(ui, &pal, |ui| {
                    self.script_pane(ui, &pal, busy, &mut actions);
                    let typing = ui.memory(|m| m.has_focus(egui::Id::new(SCRIPT_ID)));
                    look::active_mark(ui, &pal, typing);
                });
            });
        egui::CentralPanel::default()
            .frame(look::panel_frame(&pal, Panel::Work))
            .show(ctx, |ui| {
                look::card(ui, &pal, |ui| self.results_pane(ui, &pal, &mut actions));
            });

        // a file dropped on the window opens the dialog on it (a do-file, the do-file window)
        let dropped = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()));
        // a browser gives a dropped file's bytes, not a path: they go to R
        // first and come back through take_received (several dropped
        // together go to one folder: a do-file and the data it reads)
        if dropped.is_none() {
            // taken out of the input first: handing them on may wake the
            // window, which must not happen while its input is held (in a
            // browser that is a crash, not a wait)
            let files: Vec<(String, std::sync::Arc<[u8]>)> = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.bytes.clone().map(|b| (f.name.clone(), b)))
                    .collect()
            });
            let files: Vec<(&str, &[u8])> =
                files.iter().map(|(n, b)| (n.as_str(), &b[..])).collect();
            crate::platform::receive_dropped(&files);
        }
        let received = match crate::platform::take_received() {
            Some(got) => {
                // files given together arrive one a frame: look again soon
                ctx.request_repaint();
                match got {
                    Ok(path) => Some(path),
                    Err(why) => {
                        self.import.open_failed(why);
                        None
                    }
                }
            }
            None => None,
        };
        // a SAS format catalogue picked or dropped while a SAS file is open
        // belongs to that file
        let arrived = dropped
            .or(received)
            .filter(|p| !self.import.take_catalog(p));
        if let (Some(path), true) = (&arrived, self.project_pending) {
            self.project_pending = false;
            self.open_project_zip(ctx, path);
        } else if let Some(path) = arrived {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(ext.as_str(), "do" | "doh") {
                self.dofile.open_file(&path);
            } else {
                self.import.set_recent(self.recent.paths());
                self.import.open_with(&path);
            }
        }
        let frames: Vec<String> = self
            .engine()
            .map(|e| {
                e.workspace()
                    .iter()
                    .filter(|w| w.is_data_frame())
                    .map(|w| w.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let engine = match &mut self.engine {
            EngineState::Ready(e) => Some(&mut **e),
            _ => None,
        };
        match self.import.show(ctx, &pal, &frames, engine) {
            Some(DialogAction::Import { code, name, file }) => {
                self.recent.add(&file);
                self.import.set_recent(self.recent.paths());
                actions.push(Action::Submit(
                    Source::Menu("File > Use my file".into()),
                    code,
                ));
                if let Some(name) = name {
                    actions.push(Action::ShowWhenListed(name));
                }
            }
            Some(DialogAction::Help) => self.help_window.show_dialog(dialog_help::use_my_file()),
            Some(DialogAction::Install { code }) => {
                // the install runs as an ordinary command, so its progress is
                // in Results and it is in the log; the dialog stays open and
                // checks for the package again when R is free
                actions.push(Action::Submit(
                    Source::Menu("Packages > Install".into()),
                    code,
                ));
            }
            None => {}
        }

        if std::mem::take(&mut self.packages_window.wants_help) {
            self.help_window.show_dialog(dialog_help::packages_window());
        }
        // the package list: what its worker has reported, then the window
        if self.package_index.poll() {
            ctx.request_repaint();
        }
        if self.package_index.is_busy() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        let engine = match &mut self.engine {
            EngineState::Ready(e) => Some(&mut **e),
            _ => None,
        };
        if let Some(run) = self
            .packages_window
            .show(ctx, &pal, &mut self.package_index, engine)
        {
            actions.push(Action::Submit(Source::Menu(run.menu.into()), run.code));
        }

        let engine = match &mut self.engine {
            EngineState::Ready(e) => Some(&mut **e),
            _ => None,
        };
        let shown = self.help_window.shown_package().map(str::to_string);
        let on_cran = shown.and_then(|n| self.package_index.index().map(|ix| ix.get(&n).is_some()));
        let mirror = self.package_index.mirror().to_string();
        self.help_window.set_cran(&mirror, on_cran);
        match self.help_window.show(ctx, &pal, engine) {
            Some(HelpOut::Run(code)) => actions.push(Action::Submit(Source::Typed, code)),
            Some(HelpOut::FindPackages(topic)) => actions.push(Action::FindPackagesFor(topic)),
            None => {}
        }

        // a typed Stata line waiting for a value from R
        if let Some((q, source, text, helpers)) = self.stata.asking.clone() {
            let answer = match &self.engine {
                EngineState::Ready(e) => e.query_result(q).map(|r| {
                    if !r.ok {
                        self.stata.live.unsend(&helpers);
                    }
                    if r.ok {
                        Ok(r.text.clone())
                    } else {
                        Err(format!("R could not work the value out: {}", r.text.trim()))
                    }
                }),
                _ => Some(Err("R is not running".into())),
            };
            match answer {
                Some(a) => {
                    self.stata.asking = None;
                    self.stata.live.give(a);
                    actions.push(Action::SubmitStata(source, text));
                }
                None => ctx.request_repaint_after(Duration::from_millis(30)),
            }
        }

        // a value a typed line left (levelsof, local()), asked once it has run
        match (self.stata.after.clone(), &mut self.engine) {
            (Some(After::Line(id, code)), EngineState::Ready(e)) => {
                match e.history().get(id).and_then(|h| h.outcome) {
                    Some(Outcome::Ok) => {
                        let q = e.query(&code);
                        self.stata.after = Some(After::Answer(q));
                        ctx.request_repaint_after(Duration::from_millis(30));
                    }
                    // R stopped at the line: the next step asks again
                    Some(_) => self.stata.after = None,
                    None => ctx.request_repaint_after(Duration::from_millis(30)),
                }
            }
            (Some(After::Answer(q)), EngineState::Ready(e)) => match e.query_result(q) {
                Some(r) => {
                    let a = if r.ok {
                        Ok(r.text.clone())
                    } else {
                        Err(format!("R could not work the value out: {}", r.text.trim()))
                    };
                    self.stata.live.give(a);
                    self.stata.after = None;
                }
                None => ctx.request_repaint_after(Duration::from_millis(30)),
            },
            (Some(_), _) => self.stata.after = None,
            (None, _) => {}
        }
        if self.stata.after.is_none() && !self.stata.held.is_empty() {
            for (source, text) in std::mem::take(&mut self.stata.held) {
                actions.push(Action::SubmitStata(source, text));
            }
        }

        // the do-file run moves on as R lets it, in the session it started in
        let session = self.session_name.clone();
        let mut dofile_out = Vec::new();
        let was_moving = self.dofile.is_moving();
        if let EngineState::Ready(engine) = &mut self.engine {
            dofile_out.extend(self.dofile.poll(engine, &session));
        }
        // the run moved on after this frame drew Results: draw them again
        if was_moving {
            ctx.request_repaint();
        }
        dofile_out.extend(self.dofile.show(ctx, &pal, &session));
        // save the script's changes before another replaces them?
        self.script_question(ctx, &mut actions);
        self.restore_question(ctx);
        if self.dofile.is_running() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        for out in dofile_out {
            match out {
                DoFileOut::Guide(line) => actions.push(Action::OpenStataGuide(line)),
                DoFileOut::Follow(name) => self.stata.follow = Some(name),
                DoFileOut::OpenDocument(name) => actions.push(Action::OpenDocument(name)),
                DoFileOut::Install(code) => actions.push(Action::Submit(
                    Source::Menu("Packages > Install".into()),
                    code,
                )),
            }
        }

        if let Some(i) = self.confirm_close {
            let name = self.session_labels().get(i).cloned().unwrap_or_default();
            let mut open = true;
            let mut decision: Option<bool> = None;
            egui::Window::new("Close session")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("End {name}?"));
                    ui.label(
                        RichText::new("Its R stops and every object in it is lost.").color(pal.dim),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Close session").clicked() {
                            decision = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            decision = Some(false);
                        }
                    });
                });
            if decision == Some(true) {
                self.close_session(i);
            }
            if !open || decision.is_some() {
                self.confirm_close = None;
            }
        }

        if let Some(mut text) = self.renaming.take() {
            let mut open = true;
            let mut decision: Option<bool> = None;
            egui::Window::new("Rename session")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(220.0));
                    edit.request_focus();
                    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Rename").clicked() || enter {
                            decision = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            decision = Some(false);
                        }
                    });
                });
            if decision == Some(true) {
                self.rename_session(&text);
            }
            if open && decision.is_none() {
                self.renaming = Some(text);
            }
        }

        if self.feedback_window.is_open() {
            self.feedback_window.show(ctx, feedback_file());
        }

        // asked once, on the first run that keeps settings: how many decimals
        // Results shows (the slider moves the tables behind it at once)
        if self.keep_settings && self.prefs.is_kept() && self.prefs.decimals.is_none() {
            let (n, _answered) = crate::prefs::decimals_question(ctx, &mut self.prefs);
            crate::result_table::set_decimals(ctx, n);
        }

        if self.plan_window.is_open() {
            let dialog_ctx = self
                .dataset
                .as_deref()
                .and_then(|name| self.dialog_context(name));
            // borrows only the engine field, so the plan window can be shown
            let engine = match &self.engine {
                EngineState::Ready(e) => Some(&**e),
                _ => None,
            };
            let table = self
                .dataset
                .as_deref()
                .and_then(|name| engine.and_then(|e| e.table(name)));
            let rows = table.map_or(0, |t| t.nrow);
            // the columns' labels give their plain words in the plan
            let labels: Vec<(String, String)> = table
                .map(|t| {
                    t.columns
                        .iter()
                        .filter_map(|c| c.label().map(|l| (c.name.clone(), l.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            let data = dialog_ctx.as_ref().map(|c| PlanData {
                ctx: c,
                rows,
                labels,
                table,
            });
            let today = rcraft_engine::package_index::today();
            self.plan_window
                .show(ctx, data, self.prefs.style, self.stata.on, &today);
        }
        for asked in self.plan_window.take() {
            self.plan_asked(ctx, asked);
        }
        // the kept plan's checklist ticks as its dialogs run
        self.tick_plan();

        if self.sources_window.is_open() {
            self.sources_window.show(ctx);
        }
        for asked in self.sources_window.take() {
            match asked {
                SourcesOut::Practice(ex) => {
                    self.perform(ctx, Action::OpenPlanStep(Box::new(ex.step())));
                }
                SourcesOut::AllSources => self.perform(ctx, Action::OpenManualPage("data-sources")),
                SourcesOut::Plan => self.perform(ctx, Action::OpenPlan),
            }
        }

        if self.prefs_window.is_open() {
            if let Some(PrefsOut::Changed) = self.prefs_window.show(ctx, &mut self.prefs) {
                self.apply_prefs(ctx);
            }
        }

        if self.plugins_window.is_open() {
            let names = self.packages_window.installed_names();
            let folder = plugins_folder();
            let shown = self.plugins_window.show(
                ctx,
                folder.as_deref(),
                (!names.is_empty()).then_some(names.as_slice()),
            );
            if let Some(PluginsOut::Changed(say)) = shown {
                self.perform(ctx, Action::ReloadPlugins);
                self.plugin_notes.insert(0, say);
            }
        }

        // what loading the plugins had to say goes into Results once R is up
        if !self.plugin_notes.is_empty() {
            if let EngineState::Ready(engine) = &mut self.engine {
                let notes = std::mem::take(&mut self.plugin_notes);
                let bad = notes.iter().any(|n| n.starts_with("Plugin "));
                let outcome = if bad { Outcome::Error } else { Outcome::Ok };
                engine.echo(
                    "Reload plugins",
                    &notes.join(
                        "
",
                    ),
                    outcome,
                );
            }
        }

        // a plot that has just been drawn is shown in the Graph tab
        if let EngineState::Ready(engine) = &self.engine {
            if self.graph.note_new(engine) {
                self.view = View::Graph;
            }
        }

        // a catalog dialog sees the data frame's columns as they are now
        let fresh = self
            .spec_dialog
            .dataset()
            .and_then(|name| self.dialog_context(name));
        if let Some(fresh) = fresh {
            self.spec_dialog.refresh(fresh);
        }
        self.watch_chosen_frames();
        // the package list on disk (read once, no network) says which version CRAN lists
        if self.spec_dialog.is_open() {
            self.package_index.ensure_loaded();
        }
        let index = self.package_index.index();
        let cran = |name: &str| index.and_then(|ix| ix.get(name)).map(|p| p.version.clone());
        let engine = match &mut self.engine {
            EngineState::Ready(e) => Some(&mut **e),
            _ => None,
        };
        match self.spec_dialog.show(ctx, &pal, engine, &cran) {
            Some(SpecAction::Run(run)) => {
                // a renamed object is followed only when it was the one shown;
                // otherwise the window would wait for a data frame that never comes
                let follow = if rcraft_catalog::data::is_object_menu(&run.menu) {
                    self.dataset.as_deref() == Some(run.dataset.as_str())
                } else {
                    true
                };
                match run.writes.filter(|p| !p.is_empty()) {
                    Some(path) => actions.push(writing(
                        Source::Menu(run.menu),
                        run.code,
                        PathBuf::from(path),
                    )),
                    None => actions.push(Action::Submit(Source::Menu(run.menu), run.code)),
                }
                if !run.replaces && follow {
                    actions.push(Action::ShowWhenListed(run.result));
                }
            }
            Some(SpecAction::Help(spec)) => {
                self.help_window.show_dialog(dialog_help::for_spec(&*spec))
            }
            Some(SpecAction::Install { code }) => {
                actions.push(Action::Submit(
                    Source::Menu("Packages > Install".into()),
                    code,
                ));
            }
            None => {}
        }

        for action in actions {
            self.perform(ctx, action);
        }
    }
}

impl App {
    fn menu_bar(&self, ui: &mut egui::Ui, pal: &Palette, out: &mut Vec<Action>) {
        egui::menu::bar(ui, |ui| {
            // the mark: a rounded square drawn in code, then the name
            let (mark, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(mark, egui::Rounding::same(7.0), pal.text);
            ui.painter().text(
                mark.center(),
                egui::Align2::CENTER_CENTER,
                "R",
                look::bold(ui.ctx(), 15.0),
                pal.canvas,
            );
            ui.label(
                RichText::new("RCraft")
                    .font(look::bold(ui.ctx(), 16.5))
                    .color(pal.text),
            );
            ui.add_space(14.0);
            ui.menu_button("File", |ui| {
                if ui.button("Use my file…").clicked() {
                    out.push(Action::OpenImport);
                    ui.close_menu();
                }
                if ui
                    .button("Example data…")
                    .on_hover_text("Data frames to practice on, from R's own datasets package")
                    .clicked()
                {
                    out.push(Action::OpenFreeSpec(&rcraft_catalog::examples::EXAMPLE_DATA));
                    ui.close_menu();
                }
                if ui
                    .button("Practice data…")
                    .on_hover_text("Data that comes with R, one for each kind of question Plan my analysis answers")
                    .clicked()
                {
                    out.push(Action::OpenFreeSpec(&rcraft_catalog::practice::PRACTICE_DATA));
                    ui.close_menu();
                }
                if ui
                    .button("Run do-file…")
                    .on_hover_text("Run a Stata do-file on R, unchanged")
                    .clicked()
                {
                    out.push(Action::OpenDoFile);
                    ui.close_menu();
                }
                if crate::platform::opens_folders()
                    && ui
                        .button("Open a folder…")
                        .on_hover_text(
                            "Give R a whole folder (a do-file and the data it reads); \
                             its do-file opens",
                        )
                        .clicked()
                {
                    out.push(Action::OpenFolder);
                    ui.close_menu();
                }
                if ui.button("Open script…").clicked() {
                    out.push(Action::OpenScript);
                    ui.close_menu();
                }
                if ui.button("Save script").clicked() {
                    out.push(Action::SaveScript);
                    ui.close_menu();
                }
                if ui.button("Save script as…").clicked() {
                    out.push(Action::SaveScriptAs);
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .button("Save session as…")
                    .on_hover_text(
                        "The commands that ran without error, as an R script, a Quarto or an R \
                         Markdown document",
                    )
                    .clicked()
                {
                    out.push(Action::SaveSessionAs);
                    ui.close_menu();
                }
                if ui
                    .button("Open project…")
                    .on_hover_text("A project saved by RCraft: its script, objects and package list")
                    .clicked()
                {
                    out.push(Action::OpenProject);
                    ui.close_menu();
                }
                // a browser's projects are .zip files, not folders to list
                if crate::platform::can_choose_folder() {
                    ui.add_enabled_ui(!self.recent_projects.is_empty(), |ui| {
                        ui.menu_button("Open recent project", |ui| {
                            for path in self.recent_projects.paths().iter().take(8) {
                                let p = std::path::Path::new(path);
                                // the folder's name says which project; the full path on hover
                                let label = p
                                    .parent()
                                    .and_then(|d| d.file_name())
                                    .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                                if ui.button(label).on_hover_text(path.as_str()).clicked() {
                                    out.push(Action::OpenProjectPath(p.to_path_buf()));
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                }
                if ui
                    .button("Save project…")
                    .on_hover_text(
                        "The script, R's objects, the log and the package list together in a folder",
                    )
                    .clicked()
                {
                    out.push(Action::SaveProjectAs);
                    ui.close_menu();
                }
                if ui
                    .button("Save session as Quarto project…")
                    .on_hover_text("A folder with _quarto.yml and the session as a Quarto document")
                    .clicked()
                {
                    out.push(Action::SaveSessionProjectAs);
                    ui.close_menu();
                }
                ui.separator();
                let has_data = self
                    .dataset
                    .as_deref()
                    .is_some_and(|name| self.engine().is_some_and(|e| e.table(name).is_some()));
                spec_menu(ui, has_data, rcraft_catalog::save::SPECS, out);
                ui.separator();
                if crate::platform::can_quit() && ui.button("Quit").clicked() {
                    out.push(Action::Quit);
                    ui.close_menu();
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.button("Clear results").clicked() {
                    out.push(Action::ClearResults);
                    ui.close_menu();
                }
                if ui.button("Copy session log").clicked() {
                    out.push(Action::CopyLog);
                    ui.close_menu();
                }
                if ui.button("Copy session as script").clicked() {
                    out.push(Action::CopyScript);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Preferences…").clicked() {
                    out.push(Action::OpenPrefs);
                    ui.close_menu();
                }
                ui.menu_button("Accent", |ui| {
                    for accent in Accent::ALL {
                        let dot = RichText::new("●").color(accent.color(pal.dark));
                        let selected = self.accent == accent;
                        let label =
                            format!("{}{}", if selected { "✓ " } else { "   " }, accent.name());
                        ui.horizontal(|ui| {
                            ui.label(dot);
                            if ui.selectable_label(selected, label).clicked() {
                                out.push(Action::SetAccent(accent));
                                ui.close_menu();
                            }
                        });
                    }
                });
                ui.menu_button("Appearance", |ui| {
                    for (theme, name) in [
                        (egui::ThemePreference::System, "Match the system"),
                        (egui::ThemePreference::Light, "Light"),
                        (egui::ThemePreference::Dark, "Dark"),
                    ] {
                        if ui.selectable_label(self.theme == theme, name).clicked() {
                            out.push(Action::SetTheme(theme));
                            ui.close_menu();
                        }
                    }
                });
            });
            ui.menu_button("Data", |ui| {
                let has_data = self
                    .dataset
                    .as_deref()
                    .is_some_and(|name| self.engine().is_some_and(|e| e.table(name).is_some()));
                spec_menu(ui, has_data, rcraft_catalog::data::SPECS, out);
                plugin_menu(ui, "Data", &self.plugins, has_data, out);
            });
            ui.menu_button("Statistics", |ui| {
                if ui
                    .button("Plan my analysis…")
                    .on_hover_text(
                        "A few questions about your aim and your data, then a written plan: \
                         the model, the checks, the R",
                    )
                    .clicked()
                {
                    out.push(Action::OpenPlan);
                    ui.close_menu();
                }
                ui.separator();
                let has_data = self
                    .dataset
                    .as_deref()
                    .is_some_and(|name| self.engine().is_some_and(|e| e.table(name).is_some()));
                spec_menu(ui, has_data, rcraft_catalog::stats::SPECS, out);
                plugin_menu(ui, "Statistics", &self.plugins, has_data, out);
            });
            ui.menu_button("Graphs", |ui| {
                let has_data = self
                    .dataset
                    .as_deref()
                    .is_some_and(|name| self.engine().is_some_and(|e| e.table(name).is_some()));
                spec_menu(ui, has_data, rcraft_catalog::graphs::SPECS, out);
                plugin_menu(ui, "Graphs", &self.plugins, has_data, out);
                ui.separator();
                let has_plot = self
                    .engine()
                    .is_some_and(|e| !crate::graph_view::plots(e).is_empty());
                if ui
                    .add_enabled(has_plot, egui::Button::new("Export plot…"))
                    .on_disabled_hover_text("Draw a plot first")
                    .clicked()
                {
                    out.push(Action::OpenPlotExport(String::new()));
                    ui.close_menu();
                }
            });
            ui.menu_button("Reports", |ui| {
                for spec in rcraft_catalog::report::REPORT_SPECS {
                    if ui
                        .button(format!("{}…", spec.entry))
                        .on_hover_text(spec.about)
                        .clicked()
                    {
                        out.push(Action::OpenFreeSpec(spec));
                        ui.close_menu();
                    }
                }
                ui.separator();
                ui.label(
                    RichText::new("A table goes in from its data frame's menu in Objects")
                        .small()
                        .color(pal.dim),
                );
                let has_data = self
                    .dataset
                    .as_deref()
                    .is_some_and(|name| self.engine().is_some_and(|e| e.table(name).is_some()));
                plugin_menu(ui, "Reports", &self.plugins, has_data, out);
            });
            ui.menu_button("Packages", |ui| {
                if ui.button("Find and install…").clicked() {
                    out.push(Action::OpenPackages(PackagesTab::Find));
                    ui.close_menu();
                }
                if ui.button("Installed packages…").clicked() {
                    out.push(Action::OpenPackages(PackagesTab::Installed));
                    ui.close_menu();
                }
                if ui.button("Project package list…").clicked() {
                    out.push(Action::OpenPackages(PackagesTab::List));
                    ui.close_menu();
                }
                if ui.button("Packages from another R version…").clicked() {
                    out.push(Action::OpenPackages(PackagesTab::OtherR));
                    ui.close_menu();
                }
                // a plugin is a file in a folder of RCraft's own, which a browser lacks
                if crate::platform::keeps_plugins() {
                    ui.separator();
                    if ui
                        .button("Plugins…")
                        .on_hover_text(
                            "The plugin files: import one, export one to share, or remove one",
                        )
                        .clicked()
                    {
                        out.push(Action::OpenPlugins);
                        ui.close_menu();
                    }
                    if ui
                        .button("Reload plugins")
                        .on_hover_text(
                            "Read the plugins folder again: one .toml file there is one menu entry",
                        )
                        .clicked()
                    {
                        out.push(Action::ReloadPlugins);
                        ui.close_menu();
                    }
                }
                let has_data = self
                    .dataset
                    .as_deref()
                    .is_some_and(|name| self.engine().is_some_and(|e| e.table(name).is_some()));
                plugin_menu(ui, "Packages", &self.plugins, has_data, out);
            });
            ui.menu_button("Session", |ui| {
                if ui.button("Stop the running command").clicked() {
                    out.push(Action::Interrupt);
                    ui.close_menu();
                }
                if ui.button("Restart R").clicked() {
                    out.push(Action::Restart);
                    ui.close_menu();
                }
                ui.separator();
                if crate::platform::can_choose_folder() {
                    if ui.button("Working folder…").clicked() {
                        out.push(Action::ChooseFolder);
                        ui.close_menu();
                    }
                    ui.separator();
                }
                let labels = self.session_labels();
                for (j, label) in labels.iter().enumerate() {
                    if ui.selectable_label(j == self.active, label).clicked() {
                        out.push(Action::SwitchSession(j));
                        ui.close_menu();
                    }
                }
                if ui.button("New R session").clicked() {
                    out.push(Action::NewSession);
                    ui.close_menu();
                }
                if ui.button("Rename this session…").clicked() {
                    out.push(Action::AskRenameSession);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(labels.len() > 1, egui::Button::new("Close this session…"))
                    .on_disabled_hover_text("The only session cannot be closed")
                    .clicked()
                {
                    out.push(Action::AskCloseSession(self.active));
                    ui.close_menu();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui
                    .button("RCraft manual")
                    .on_hover_text(
                        "Getting started, the menus, the Command window, packages, projects",
                    )
                    .clicked()
                {
                    out.push(Action::OpenManual);
                    ui.close_menu();
                }
                if ui.button("Search R help…").clicked() {
                    out.push(Action::OpenHelp);
                    ui.close_menu();
                }
                if ui.button("Vignettes and package manuals…").clicked() {
                    out.push(Action::HelpRequest(HelpCommand::Vignettes {
                        package: None,
                    }));
                    ui.close_menu();
                }
                if ui
                    .button("Find data…")
                    .on_hover_text(
                        "Real places to get data, public or restricted, by topic; \
                         links open in your browser only on a click",
                    )
                    .clicked()
                {
                    out.push(Action::OpenFindData);
                    ui.close_menu();
                }
                if ui.button("Stata and R: what differs…").clicked() {
                    out.push(Action::OpenStataGuide("general".into()));
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .button("Feedback and ideas…")
                    .on_hover_text(
                        "Note what is not working, missing or could be better; kept on this computer",
                    )
                    .clicked()
                {
                    out.push(Action::OpenFeedback);
                    ui.close_menu();
                }
                ui.separator();
                ui.label(format!(
                    "{} {}",
                    rcraft_core::PRODUCT,
                    rcraft_core::version()
                ));
                ui.label("Runs your code in R. The window never runs R itself.");
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(engine) = self.engine() {
                    ui.label(RichText::new(short_version(engine.r_version())).color(pal.dim));
                }
            });
        });
    }

    fn status_bar(&self, ui: &mut egui::Ui, pal: &Palette, out: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            let (text, color) = match &self.engine {
                EngineState::Starting(_) => ("Starting R…".to_string(), pal.dim),
                EngineState::Failed(_) => ("R is not available".to_string(), pal.error),
                EngineState::Ready(e) if self.needs_restart || !e.is_running() => {
                    ("R stopped. Session > Restart R".to_string(), pal.warning)
                }
                EngineState::Ready(e) if e.is_busy() => ("Running…".to_string(), pal.accent),
                EngineState::Ready(_) => ("R ready".to_string(), pal.accent),
            };
            // R's state and the data in memory as small chips; room, not divider lines
            look::chip(
                ui,
                &text,
                pal.text,
                look::mix(color, pal.canvas, 14),
                Some(color),
            );
            ui.add_space(6.0);
            if self.sessions.len() > 1 {
                ui.label(RichText::new(format!("Session {}", self.session_name)).color(pal.dim));
                ui.add_space(6.0);
            }
            let data_note = match (&self.dataset, self.engine()) {
                (Some(name), Some(engine)) => match engine.table(name) {
                    Some(t) => format!(
                        "{name}: {} observations × {} variables",
                        t.nrow,
                        t.columns.len()
                    ),
                    None => name.clone(),
                },
                _ => "No data in memory".to_string(),
            };
            look::chip(
                ui,
                &data_note,
                pal.text,
                look::mix(pal.dim, pal.canvas, 12),
                None,
            );
            if let Some(message) = &self.message {
                ui.add_space(6.0);
                ui.label(RichText::new(message).color(pal.error));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // the folder R is in (what getwd() says), not the program's own
                let folder = self
                    .engine()
                    .and_then(|e| e.working_dir())
                    .unwrap_or("(R is starting)")
                    .to_string();
                let label = egui::Label::new(
                    RichText::new(format!("Working folder: {folder}")).color(pal.dim),
                )
                .truncate();
                if crate::platform::can_choose_folder() {
                    if ui
                        .add(label.sense(egui::Sense::click()))
                        .on_hover_text(format!(
                            "{folder}
Click to choose another folder"
                        ))
                        .clicked()
                    {
                        out.push(Action::ChooseFolder);
                    }
                } else {
                    // a browser's R has one folder of its own
                    ui.add(label).on_hover_text(folder.as_str());
                }
            });
        });
    }

    fn side_panel(&self, ui: &mut egui::Ui, pal: &Palette, out: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = look::TAB_GAP;
            for (tab, label) in [
                (SideTab::Variables, "Variables"),
                (SideTab::Objects, "Objects"),
            ] {
                let chosen = self.side_tab == tab;
                if look::tab(ui, pal, chosen, label).clicked() && !chosen {
                    out.push(Action::SetSideTab(tab));
                }
            }
        });
        ui.add_space(look::AFTER_TABS);
        let frames: Vec<String> = self
            .engine()
            .map(|e| {
                e.workspace()
                    .iter()
                    .filter(|w| w.is_data_frame())
                    .map(|w| w.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        if self.side_tab == SideTab::Variables && !frames.is_empty() {
            let shown = self.dataset.clone().unwrap_or_else(|| "(none)".into());
            let saved = look::dropdown_begin(ui, pal);
            egui::ComboBox::from_id_salt("dataset")
                .selected_text(RichText::new(shown).monospace())
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    for name in &frames {
                        let chosen = self.dataset.as_deref() == Some(name.as_str());
                        if ui
                            .selectable_label(chosen, RichText::new(name).monospace())
                            .clicked()
                            && !chosen
                        {
                            out.push(Action::SelectDataset(Some(name.clone())));
                        }
                    }
                });
            look::dropdown_end(ui, saved);
            // no type filter: every variable is listed (the owner, 2026-12-05)
        }
        // the variable list takes at most 60% of what the Current data card leaves, and never
        // so much that History drops under about five lines (SW24)
        let properties_id = egui::Id::new(PROPERTIES_HEIGHT_ID);
        let properties = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(properties_id))
            .unwrap_or(0.0);
        let rest = (ui.available_height() - properties).max(0.0);
        let variables = (rest * 0.6).min(rest - HISTORY_ROOM).max(60.0);
        egui::ScrollArea::vertical()
            .id_salt("variables")
            .max_height(variables)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                if self.side_tab == SideTab::Objects {
                    let items = self.engine().map_or(&[][..], |e| e.workspace());
                    let mut clicks = Vec::new();
                    data_view::object_list(ui, pal, items, self.dataset.as_deref(), &mut clicks);
                    for click in clicks {
                        match click {
                            ObjectClick::Open(name) => {
                                out.push(Action::SelectDataset(Some(name)));
                                out.push(Action::SetSideTab(SideTab::Variables));
                            }
                            ObjectClick::Insert(name) => out.push(Action::Insert(name)),
                            ObjectClick::Dialog(spec, name) => {
                                out.push(Action::OpenObjectSpec(spec, name));
                            }
                        }
                    }
                    return;
                }
                let table = self
                    .dataset
                    .as_deref()
                    .and_then(|name| self.engine().and_then(|e| e.table(name)));
                if let Some(table) = table {
                    let mut clicks = Vec::new();
                    data_view::variable_list(ui, pal, table, self.type_filter, &mut clicks);
                    data_view::conversion_report(ui, pal, table);
                    for click in clicks {
                        out.push(match click {
                            VariableClick::Insert(name) => Action::Insert(name),
                            VariableClick::Pick(name) => Action::PickVariable(Some(name)),
                        });
                    }
                } else if let Some(why) = self
                    .dataset
                    .as_deref()
                    .and_then(|name| self.engine().and_then(|e| e.table_error(name)))
                {
                    ui.label(RichText::new(why).color(pal.error));
                } else if let Some(name) = self.dataset.as_deref() {
                    let progress = self.engine().and_then(|e| e.table_progress(name));
                    ui.label(RichText::new(bringing_over(progress)).color(pal.dim));
                } else {
                    ui.label(
                        RichText::new("Create or open a data frame to see its variables.")
                            .color(pal.dim),
                    );
                }
            });
        let top = ui.cursor().top();
        self.properties_pane(ui, pal, out);
        let drawn = ui.cursor().top() - top;
        if (drawn - properties).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(properties_id, drawn));
            ui.ctx().request_repaint();
        }
        ui.separator();
        let count = self.engine().map_or(0, |e| e.history().len());
        look::section_title(ui, pal, &format!("History  {count}"));
        egui::ScrollArea::vertical()
            .id_salt("history")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if let Some(engine) = self.engine() {
                    history_list(ui, pal, engine.history(), self.stata.on, out);
                }
            });
    }

    fn script_pane(&mut self, ui: &mut egui::Ui, pal: &Palette, busy: bool, out: &mut Vec<Action>) {
        let stata = self.stata.on;
        // Ctrl+S saves the script, Ctrl+O opens one
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            out.push(Action::SaveScript);
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            out.push(Action::OpenScript);
        }
        // Ctrl+F finds in the script, Ctrl+H replaces
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            out.push(Action::OpenFind(false));
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::H)) {
            out.push(Action::OpenFind(true));
        }
        ui.horizontal(|ui| {
            let title = self.script_file.title(&self.script);
            let label = look::pane_heading(ui, pal, &title);
            if let Some(path) = self.script_file.path() {
                label.on_hover_text(path.display().to_string());
            }
            stata_switch(ui, stata, out);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let run_all = ui.add_enabled(!busy, look::run_all_button(pal));
                if run_all.clicked() {
                    let script = self.script.clone();
                    out.push(if stata {
                        Action::SubmitStata(Source::Script, script)
                    } else {
                        Action::Submit(Source::Script, script)
                    });
                }
                if stata
                    && ui
                        .button("Copy R")
                        .on_hover_text("Copies the whole script's R, RCraft's helpers first")
                        .clicked()
                {
                    let r = self.stata.translation(&self.script).script();
                    ui.ctx().copy_text(r);
                }
                // the script's sections and functions; a pick moves the cursor there
                let sections = script_tools::outline(&self.script);
                if !sections.is_empty() {
                    ui.menu_button("Outline", |ui| {
                        for sec in &sections {
                            let indent = "   ".repeat(sec.depth.saturating_sub(1).min(3));
                            if ui.button(format!("{indent}{}", sec.title)).clicked() {
                                out.push(Action::GoToLine(sec.line));
                                ui.close_menu();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Sections (# Title ----) and functions in the script");
                }
                if ui
                    .button("Find")
                    .on_hover_text("Find and replace in the script (Ctrl+F, Ctrl+H)")
                    .clicked()
                {
                    out.push(Action::OpenFind(false));
                }
            });
        });
        self.find_bar(ui, pal, out);
        let editor = egui::Id::new(SCRIPT_ID);
        // Tab in Stata mode completes the line up to the cursor, as on the
        // Command line (taken before the editor would insert a tab)
        if stata
            && ui.memory(|m| m.has_focus(editor))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab))
        {
            let at = egui::TextEdit::load_state(ui.ctx(), editor)
                .and_then(|s| s.cursor.char_range())
                .map(|r| r.primary.index);
            let done = at.and_then(|at| {
                stata_mode::complete_at(&self.script, at, |line| self.complete_stata(line))
            });
            match done {
                Some((text, cursor, shown)) => {
                    self.script = text;
                    let mut state =
                        egui::TextEdit::load_state(ui.ctx(), editor).unwrap_or_default();
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::one(
                            egui::text::CCursor::new(cursor),
                        )));
                    state.store(ui.ctx(), editor);
                    self.stata.script_choices =
                        (!shown.is_empty()).then(|| (self.script.clone(), shown));
                }
                None => self.stata.script_choices = None,
            }
        }
        if let Some((for_script, shown)) = &self.stata.script_choices {
            if stata && *for_script == self.script {
                ui.label(
                    RichText::new(shown.join("   "))
                        .monospace()
                        .small()
                        .color(pal.accent),
                );
            }
        }
        let draw_editor = |ui: &mut egui::Ui, script: &mut String| {
            egui::ScrollArea::vertical()
                .id_salt("script")
                // a short window shrinks the box rather than the Results area
                .min_scrolled_height(18.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::TextEdit::multiline(script)
                        .id(editor)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(8)
                        .lock_focus(true)
                        .show(ui)
                })
                .inner
        };
        let output = if stata {
            // two panes: the Stata, and its R line by line, the cursor's marked
            let cursor_line = egui::TextEdit::load_state(ui.ctx(), editor)
                .and_then(|s| s.cursor.char_range())
                .map_or(0, |r| {
                    stata_mode::line_of(&self.script, r.primary.index) + 1
                });
            let mut picked = None;
            let shown = ui.columns(2, |cols| {
                let [left, right] = cols else {
                    return None;
                };
                let shown = draw_editor(left, &mut self.script);
                let t = self.stata.translation(&self.script);
                egui::ScrollArea::both()
                    .id_salt("script-r")
                    .min_scrolled_height(18.0)
                    .auto_shrink([false, false])
                    .show(right, |ui| {
                        picked = stata_mode::translation_pane(ui, pal, t, cursor_line);
                    });
                Some(shown)
            });
            // a click on an R block selects its Stata
            // a click on a note opens the guide on its line's command
            if let Some(stata_mode::Clicked::Guide(i)) = picked {
                if let Some(l) = self.stata.translation(&self.script).lines.get(i) {
                    out.push(Action::OpenStataGuide(l.stata.clone()));
                }
            }
            let picked = match picked {
                Some(stata_mode::Clicked::Line(i)) => Some(i),
                _ => None,
            };
            let span = picked.and_then(|i| {
                self.stata
                    .translation(&self.script)
                    .lines
                    .get(i)
                    .map(|l| l.span)
            });
            if let Some(span) = span {
                let (a, b) = stata_mode::char_range(&self.script, span.line, span.lines);
                let mut state = egui::TextEdit::load_state(ui.ctx(), editor).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(a),
                        egui::text::CCursor::new(b),
                    )));
                state.store(ui.ctx(), editor);
                ui.memory_mut(|m| m.request_focus(editor));
            }
            shown
        } else {
            Some(draw_editor(ui, &mut self.script))
        };
        let Some(output) = output else {
            return;
        };
        // Ctrl+Enter: run the selection, or the line the cursor is on
        let pressed = output.response.has_focus()
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        if pressed && !busy {
            let chosen = output.cursor_range.and_then(|r| {
                selection_or_line(
                    &self.script,
                    r.primary.ccursor.index,
                    r.secondary.ccursor.index,
                )
            });
            if let Some(code) = chosen {
                out.push(if stata {
                    Action::SubmitStata(Source::Script, code)
                } else {
                    Action::Submit(Source::Script, code)
                });
            }
        }
    }

    fn results_pane(&mut self, ui: &mut egui::Ui, pal: &Palette, out: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = look::TAB_GAP;
            for (view, label) in [
                (View::Results, "Results"),
                (View::Data, "Data"),
                (View::Graph, "Graph"),
            ] {
                let chosen = self.view == view;
                if look::tab(ui, pal, chosen, label).clicked() && !chosen {
                    out.push(Action::SetView(view));
                }
            }
            if self.view == View::Data {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let saved = look::dropdown_begin(ui, pal);
                    egui::ComboBox::from_id_salt("label-view")
                        .selected_text(self.label_view.label())
                        .show_ui(ui, |ui| {
                            for choice in LabelView::ALL {
                                ui.selectable_value(&mut self.label_view, choice, choice.label());
                            }
                        });
                    look::dropdown_end(ui, saved);
                    ui.label(
                        RichText::new("Show labelled values as")
                            .small()
                            .color(pal.dim),
                    );
                });
            }
        });
        ui.add_space(look::AFTER_TABS);
        if self.view == View::Data {
            self.data_pane(ui, pal, out);
            return;
        }
        if self.view == View::Graph {
            match &mut self.engine {
                EngineState::Ready(engine) => {
                    if let Some(plot) = self.graph.show(ui, pal, engine) {
                        out.push(Action::OpenPlotExport(plot));
                    }
                }
                _ => {
                    ui.label(RichText::new("R is not running.").color(pal.dim));
                }
            }
            return;
        }
        egui::ScrollArea::both()
            .id_salt("results")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| match &self.engine {
                EngineState::Starting(_) => {
                    ui.label(RichText::new("Starting R…").color(pal.dim));
                }
                EngineState::Failed(why) => {
                    ui.label(RichText::new(why).color(pal.error));
                    if why.starts_with(NO_R_FOUND) {
                        self.portable.show(ui, pal);
                        return;
                    }
                    ui.label(
                        RichText::new(format!(
                            "RCraft needs R {MIN_VERSION} or later. Install R, then restart RCraft."
                        ))
                        .color(pal.dim),
                    );
                }
                EngineState::Ready(engine) => {
                    let cran =
                        |name: &str| self.package_index.index().map(|ix| ix.get(name).is_some());
                    let ask = ResultsAsk {
                        stata: self.stata.on,
                        offers: &self.offers,
                        fixes: &self.fixes,
                        on_cran: &cran,
                    };
                    results_list(ui, pal, engine, &ask, out)
                }
            });
        if let Some(slug) = crate::model_results::card_window(ui.ctx(), pal) {
            out.push(Action::OpenManualPage(slug));
        }
        if let Some(slug) = crate::model_shelf::window(ui.ctx(), pal) {
            out.push(Action::OpenManualPage(slug));
        }
        // a model check's "you could" step or Try link (P8.7.2)
        match crate::model_results::take_step(ui.ctx()) {
            Some(rcraft_engine::explain::Step::Run { what, code, show }) => {
                out.push(Action::Submit(Source::Menu(what), code));
                if let Some(name) = show {
                    out.push(Action::ShowWhenListed(name));
                }
            }
            Some(rcraft_engine::explain::Step::RobustDialog(model)) => {
                out.push(Action::OpenObjectSpec(
                    &rcraft_catalog::postest::ROBUST,
                    model,
                ));
            }
            // a picture from the Visualizations shelf, saved to a file (P8.7.3)
            Some(rcraft_engine::explain::Step::SaveAs { what, body, ext }) => {
                let mut chooser = crate::platform::FileDialog::new()
                    .set_title("Save the picture")
                    .set_file_name(format!("model.{ext}"))
                    .add_filter(ext.to_uppercase(), &[ext]);
                if let Some(dir) = self.script_folder() {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(path) = chooser.save_file_or_name() {
                    if let Some(code) =
                        rcraft_catalog::model_shelf::to_file(&body, &path.to_string_lossy(), ext)
                    {
                        out.push(writing(Source::Menu(what), code, path));
                    }
                }
            }
            // the table for a paper, saved as Word or CSV (P8.7.3b)
            Some(rcraft_engine::explain::Step::SaveTable {
                what,
                before,
                after,
                ext,
            }) => {
                let mut chooser = crate::platform::FileDialog::new()
                    .set_title("Save the table")
                    .set_file_name(format!("table.{ext}"))
                    .add_filter(
                        if ext == "docx" {
                            "Word document"
                        } else {
                            "CSV"
                        },
                        &[ext],
                    );
                if let Some(dir) = self.script_folder() {
                    chooser = chooser.set_directory(dir);
                }
                if let Some(path) = chooser.save_file_or_name() {
                    let code = rcraft_catalog::model_shelf::with_path(
                        &before,
                        &after,
                        &path.to_string_lossy(),
                    );
                    out.push(writing(Source::Menu(what), code, path));
                }
            }
            None => {}
        }
    }

    fn data_pane(&mut self, ui: &mut egui::Ui, pal: &Palette, out: &mut Vec<Action>) {
        if !self.open_frames.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for name in &self.open_frames {
                    let chosen = self.dataset.as_deref() == Some(name.as_str());
                    let text = RichText::new(name).monospace();
                    if ui.selectable_label(chosen, text).clicked() && !chosen {
                        out.push(Action::SelectDataset(Some(name.clone())));
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text("Close this tab. The data frame stays in R.")
                        .clicked()
                    {
                        out.push(Action::CloseFrame(name.clone()));
                    }
                    ui.add_space(6.0);
                }
            });
            ui.separator();
        }
        let Some(name) = self.dataset.clone() else {
            ui.label(
                RichText::new("No data frame yet. Create one, or open a data file.").color(pal.dim),
            );
            return;
        };
        let (table, error) = match &self.engine {
            EngineState::Ready(engine) => (engine.table(&name), engine.table_error(&name)),
            _ => (None, None),
        };
        match (table, error) {
            (Some(table), _) => data_view::grid(ui, pal, table, self.label_view, &mut self.grid_x),
            (None, Some(why)) => {
                ui.label(RichText::new(why).color(pal.error));
            }
            (None, None) => {
                let progress = self.engine().and_then(|e| e.table_progress(&name));
                ui.label(RichText::new(bringing_over(progress)).color(pal.dim));
            }
        }
    }

    fn command_pane(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        busy: bool,
        out: &mut Vec<Action>,
    ) {
        let id = egui::Id::new(COMMAND_ID);
        // the recall keys, taken before the text box can use them
        let has_focus = ui.memory(|m| m.has_focus(id));
        let mut recalled: Option<String> = None;
        // where the cursor goes in a recalled line, in characters (the end if None)
        let mut cursor_at: Option<usize> = None;
        if has_focus {
            if let EngineState::Ready(engine) = &self.engine {
                // on a many-line entry the arrows move the cursor between lines
                // and recall only from its first (Up) or last (Down) line
                let cursor = cursor_index(ui.ctx(), id, &self.command);
                let arrow_up = arrow_recalls(&self.command, cursor, true);
                let arrow_down = arrow_recalls(&self.command, cursor, false);
                let back = ui.input_mut(|i| {
                    (arrow_up && i.consume_key(Modifiers::NONE, Key::ArrowUp))
                        || i.consume_key(Modifiers::NONE, Key::PageUp)
                });
                let forward = ui.input_mut(|i| {
                    (arrow_down && i.consume_key(Modifiers::NONE, Key::ArrowDown))
                        || i.consume_key(Modifiers::NONE, Key::PageDown)
                });
                if self.stata.on {
                    // the Stata typed, not the R it became
                    if back {
                        recalled = self.stata.previous();
                    } else if forward {
                        recalled = self.stata.next();
                    }
                } else if back {
                    recalled = self.recall.previous(engine.history(), &self.command);
                } else if forward {
                    recalled = self.recall.next(engine.history());
                }
            }
        }
        // F1 asks for help on the word at the end of the line, or opens the search
        if has_focus && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            out.push(match help::word_at_end(&self.command) {
                Some(word) => {
                    let line = format!("?{word}");
                    match help::parse_command(&line) {
                        Some(request) => Action::Help(request, line),
                        None => Action::OpenHelp,
                    }
                }
                None => Action::OpenHelp,
            });
        }
        // R's answer to an earlier Tab, if it has come and the line is the same
        if let Some(ask) = self.tab_pending.clone() {
            let answer = self
                .engine()
                .and_then(|e| e.query_result(ask.id))
                .map(|r| (r.ok, r.text.clone()));
            match answer {
                Some((ok, text)) => {
                    self.tab_pending = None;
                    if ok && self.command == ask.line {
                        if let Some(c) = tab::parse_answer(&ask.before, &text) {
                            let (done, cursor, shown) =
                                tab::finish(&ask.before, &ask.after, &c, &ask.close);
                            self.completions = shown;
                            recalled = Some(done);
                            cursor_at = Some(cursor);
                        } else {
                            self.completions.clear();
                        }
                    }
                }
                None => ui.ctx().request_repaint_after(Duration::from_millis(30)),
            }
        }
        // Tab completes an `rc` line (commands, CRAN package names, options);
        // any other line is completed by R itself (names, columns, files)
        // Each completes the text before the cursor; what follows it stays.
        if has_focus && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
            let (before, after) = split_at_cursor(ui.ctx(), id, &self.command);
            let t = before.trim_start();
            if self.stata.on {
                // a Stata line: completed here, from what the session holds
                match self.complete_stata(&before) {
                    Some((done, shown)) => {
                        self.completions = shown;
                        cursor_at = Some(done.chars().count());
                        recalled = Some(done + &after);
                    }
                    None => self.completions.clear(),
                }
            } else if t == "rc" || t.starts_with("rc ") || t.starts_with("rc\t") {
                if let Some(done) = self.complete_rc_line(&before) {
                    cursor_at = Some(done.chars().count());
                    recalled = Some(done + &after);
                }
            } else if !busy && !before.trim().is_empty() && self.tab_pending.is_none() {
                let line = self.command.clone();
                if let EngineState::Ready(engine) = &mut self.engine {
                    let (code, close) = tab::query(&before);
                    let id = engine.query(&code);
                    self.tab_pending = Some(TabAsk {
                        id,
                        line,
                        before,
                        after,
                        close,
                    });
                }
            }
        }
        // Enter runs the entry; Shift+Enter starts a new line
        let mut submit = has_focus
            && ui.input_mut(|i| {
                let plain = i.events.iter().any(|e| {
                    matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. }
                        if !modifiers.shift)
                });
                plain && i.consume_key(Modifiers::NONE, Key::Enter)
            });
        if submit {
            self.focus_command = true;
        }
        // Run and Stop stand on the right from the top, beside the title, so a
        // short panel still shows them whole
        let panel_height = ui.available_height();
        ui.horizontal_top(|ui| {
            let button_width = 64.0;
            let field_width = (ui.available_width() - button_width - 16.0).max(80.0);
            // the box fills the panel, so it follows the panel's edge; it is given its
            // width, or the scroll area would take all of it and push Run and Stop out
            ui.allocate_ui_with_layout(
                egui::vec2(field_width, panel_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.horizontal(|ui| {
                        pane_title(ui, pal, "Command");
                        stata_switch(ui, self.stata.on, out);
                        ui.add(
                            egui::Label::new(
                                RichText::new("Page Up / Page Down: earlier commands")
                                    .small()
                                    .color(pal.dim),
                            )
                            .truncate(),
                        );
                    });
                    if !self.completions.is_empty() {
                        ui.label(
                            RichText::new(self.completions.join("   "))
                                .monospace()
                                .small()
                                .color(pal.accent),
                        );
                    }
                    // (a little under the room left, so the box's own border is not cut off)
                    let height = (ui.available_height() - 6.0).max(24.0);
                    egui::ScrollArea::vertical()
                        .id_salt("command-scroll")
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let field = egui::TextEdit::multiline(&mut self.command)
                                .id(id)
                                .font(TextStyle::Monospace)
                                .return_key(egui::KeyboardShortcut::new(
                                    Modifiers::SHIFT,
                                    Key::Enter,
                                ))
                                .hint_text(if self.stata.on {
                                    "Type Stata and press Enter (Shift+Enter: new line)"
                                } else {
                                    "Type R code and press Enter (Shift+Enter: new line)"
                                })
                                .desired_rows(1)
                                .desired_width(field_width)
                                .min_size(egui::vec2(field_width, height));
                            ui.add(field);
                        });
                },
            );
            ui.vertical(|ui| {
                if ui
                    .add_enabled(
                        !busy,
                        look::primary_button(pal, "Run").min_size(egui::vec2(button_width, 0.0)),
                    )
                    .clicked()
                {
                    submit = true;
                }
                if ui
                    .add_enabled(
                        busy,
                        egui::Button::new("Stop").min_size(egui::vec2(button_width, 0.0)),
                    )
                    .clicked()
                {
                    out.push(Action::Interrupt);
                }
            });
        });
        if let Some(text) = recalled {
            self.command = text;
            self.focus_command = true;
            match cursor_at {
                Some(at) => cursor_to(ui.ctx(), id, at),
                None => cursor_to_end(ui.ctx(), id, &self.command),
            }
        }
        // R still starting, or not found: the line stays in the box, with a note
        if submit && !self.command.trim().is_empty() && !busy && self.refuse_while_not_ready() {
            submit = false;
        }
        if submit && !self.command.trim().is_empty() && !busy {
            let code = std::mem::take(&mut self.command);
            self.recall.reset();
            self.completions.clear();
            out.push(if rcraft_engine::feedback::is_command(&code) {
                Action::OpenFeedback
            } else if self.stata.on {
                Action::SubmitStata(Source::Typed, code)
            } else {
                match rc::parse(&code) {
                    Some(Ok(command)) => Action::Rc(command, code),
                    Some(Err(why)) => Action::RcError(why, code),
                    None => match help::parse_command(&code) {
                        Some(request) => Action::Help(request, code),
                        None => Action::Submit(Source::Typed, code),
                    },
                }
            });
        }
        if self.focus_command {
            ui.memory_mut(|m| m.request_focus(id));
            self.focus_command = false;
        }
    }
}

/// Commands that post their results and then stop with an error (Stata keeps them), so
/// that a failed line of these is not taken back.
fn posts_before_failing(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or("");
    first.contains("lasso") || first.starts_with("elasticnet") || first.starts_with("nlsur")
}

/// The Stata mode switch, on the Command and Script panes alike.
fn stata_switch(ui: &mut egui::Ui, on: bool, out: &mut Vec<Action>) {
    let response = ui
        .selectable_label(on, "Stata")
        .on_hover_text("Stata mode: type Stata; RCraft translates it to R and runs the R");
    if response.clicked() {
        out.push(Action::SetStataMode(!on));
    }
}

fn pane_title(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    look::pane_heading(ui, pal, text);
}

/// In Stata mode a click puts back a Stata line (the `# Stata:` comment its R starts
/// with), else the code.
fn history_list(
    ui: &mut egui::Ui,
    pal: &Palette,
    history: &History,
    stata: bool,
    out: &mut Vec<Action>,
) {
    let entries = history.entries();
    let start = entries.len().saturating_sub(HISTORY_SHOWN);
    // one line per command, cut with … in a narrow panel, so more commands fit
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    // tight rows, like a list, not like buttons
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.spacing_mut().button_padding.y = 3.0;
    ui.spacing_mut().interact_size.y = 0.0;
    for entry in entries.iter().skip(start) {
        let first = stata_mode::history_line(&entry.code);
        let more = if entry.code.trim_end().lines().count() > 1 {
            " …"
        } else {
            ""
        };
        // a Stata line as Stata shows it
        let shown = match first.strip_prefix(rcraft_statatr::data_r::STATA_COMMENT) {
            Some(line) => format!(". {line}"),
            None => format!("{first}{more}"),
        };
        let text = RichText::new(shown).monospace();
        let text = match entry.outcome {
            Some(Outcome::Ok) | None => text,
            Some(_) => text.color(pal.error),
        };
        let response = ui
            .selectable_label(false, text)
            .on_hover_text("Click to put this back in the Command line");
        if response.clicked() {
            let back = match first.strip_prefix(rcraft_statatr::data_r::STATA_COMMENT) {
                Some(line) if stata => line.to_string(),
                _ => entry.code.trim_end().to_string(),
            };
            out.push(Action::SetCommand(back));
        }
    }
}

/// What Results needs besides the engine: Stata mode, the installs and
/// fixes offered under commands, and what CRAN has.
struct ResultsAsk<'a> {
    stata: bool,
    offers: &'a InstallOffers,
    fixes: &'a ErrorFixes,
    on_cran: &'a dyn Fn(&str) -> Option<bool>,
}

/// The commands and what they printed. A Stata-mode command shows its Stata
/// as Stata does (`. summarize y`), the R it became under it and the notes;
/// in Stata mode a click on its Stata puts that line back.
fn results_list(
    ui: &mut egui::Ui,
    pal: &Palette,
    engine: &Engine,
    ask: &ResultsAsk,
    out: &mut Vec<Action>,
) {
    let ResultsAsk {
        stata,
        offers,
        fixes,
        on_cran,
    } = *ask;
    for block in engine.results().blocks() {
        // a Stata command's output: its own card when it reads as a table
        let mut as_stata = false;
        let mut stata_line = String::new();
        if let Some(entry) = engine.history().get(block.command) {
            match stata_mode::parts(&entry.code) {
                Some(parts) => {
                    as_stata = true;
                    stata_line = parts
                        .iter()
                        .find_map(|p| match p {
                            stata_mode::Part::Stata(s) => Some(s.clone()),
                            _ => None,
                        })
                        .unwrap_or_default();
                    stata_parts(ui, pal, &parts, stata, out);
                }
                None => {
                    for (i, line) in stata_mode::shown_lines(&entry.code).iter().enumerate() {
                        let prompt = if i == 0 { "> " } else { "+ " };
                        mono(ui, &format!("{prompt}{line}"), pal.accent, true);
                    }
                }
            }
        }
        for (n, item) in block.items.iter().enumerate() {
            match item {
                Item::Text {
                    table: Some(table),
                    text,
                    ..
                } if !as_stata => match table.model.as_deref() {
                    Some(facts) => {
                        crate::model_results::show(ui, pal, table, text, facts, (block.command, n));
                    }
                    None => {
                        crate::result_card::show_table(ui, pal, table, text, (block.command, n))
                    }
                },
                // messages stay as they were: dim, outside any card
                Item::Text {
                    stream: Stream::Stderr,
                    text,
                    ..
                } => {
                    mono(ui, text.trim_end_matches('\n'), pal.dim, false);
                }
                // printed text with no table: the printout card (P8.7r)
                Item::Text { text, .. } => {
                    if text.trim().is_empty() {
                        continue;
                    }
                    let links = as_stata && crate::asdoc_link::has_file_line(text);
                    // a Stata printout that reads as a table is a card (P8.7r)
                    let layout = if as_stata && !links {
                        rcraft_engine::stata_layout::read(text)
                    } else {
                        None
                    };
                    if let Some(layout) = layout {
                        crate::result_card::show_stata(
                            ui,
                            pal,
                            text,
                            &layout,
                            &stata_line,
                            (block.command, n),
                        );
                        continue;
                    }
                    crate::result_card::show_printout(ui, pal, text, (block.command, n), |ui| {
                        if links {
                            document_lines(ui, pal, text, pal.text, out);
                        } else {
                            mono(ui, text.trim_end_matches('\n'), pal.text, false);
                        }
                    });
                }
                Item::Warning(message) => {
                    mono(ui, &format!("Warning: {message}"), pal.warning, false);
                }
                Item::Error { message, call } => {
                    // a Stata line: Stata's words and r(#) where RCraft knows them
                    let stata_text = rcraft_statatr::dofile::stata_error_text(message);
                    let text = if as_stata && stata_text != *message {
                        stata_text
                    } else if call.is_empty() {
                        format!("Error: {message}")
                    } else {
                        format!("Error in {call} : {message}")
                    };
                    mono(ui, &text, pal.error, false);
                }
                Item::Notice(note) => {
                    ui.label(RichText::new(format!("({note})")).italics().color(pal.dim));
                }
                Item::Plot { .. } => {
                    ui.label(
                        RichText::new("(a plot was drawn; see the Graph tab)")
                            .italics()
                            .color(pal.dim),
                    );
                }
            }
        }
        // an error that names something R could not find: the close names, the
        // corrected line and the buttons (P8.7e); a Stata line's R is not what was typed
        if block.outcome == Some(Outcome::Error) && !as_stata {
            let mut clicks = Vec::new();
            fixes.show(ui, pal, block.command, engine.is_busy(), &mut clicks);
            out.extend(clicks.into_iter().map(Action::ErrorFix));
        }
        if block.outcome.is_some() {
            if let Some((package, need)) = needed_package(&block.items) {
                let entry = engine.history().get(block.command);
                // an offer's own install never offers another
                let from_install =
                    entry.is_some_and(|e| e.source == Source::Menu("Packages > Install".into()));
                if !from_install {
                    // a Stata block's code is not R to run again as it is: its
                    // one Stata line is sent again, to be translated afresh
                    let rerun = entry.and_then(|e| {
                        if !as_stata {
                            Some(Rerun::R(e.source.clone(), e.code.clone()))
                        } else {
                            stata_mode::parts(&e.code)
                                .and_then(|p| single_stata_line(&p))
                                .map(|line| Rerun::Stata(e.source.clone(), line))
                        }
                    });
                    let offer = Offer {
                        command: block.command,
                        package: &package,
                        need,
                        rerun,
                    };
                    install_offer(ui, pal, &offer, engine.is_busy(), offers, on_cran, out);
                }
            }
        }
        ui.add_space(6.0);
    }
}

/// P1A.10: installs offered in Results.
#[derive(Default)]
struct InstallOffers {
    /// The install started from an offer: its command, the package, and the
    /// command to run again once it has worked.
    running: Option<OfferedInstall>,
    /// Packages installed from an offer, with the install's command.
    done: Vec<(String, CommandId)>,
}

/// An install started from an offer: its command, the package, and the
/// command (with where it came from) to run again once it has worked.
type OfferedInstall = (CommandId, String, Option<Rerun>);

/// One command's offer.
struct Offer<'a> {
    command: CommandId,
    package: &'a str,
    need: Need,
    rerun: Option<Rerun>,
}

/// The package a command's output says must be installed, if any: in its
/// error, a warning (`require()`), or a message (`requireNamespace()`).
fn needed_package(items: &[Item]) -> Option<(String, Need)> {
    items.iter().find_map(|item| match item {
        Item::Error { message, .. } | Item::Warning(message) => package_to_install(message),
        Item::Text {
            stream: Stream::Stderr,
            text,
            ..
        } => package_to_install(text),
        _ => None,
    })
}

/// R code an offer runs: the install into RCraft's library, then a check
/// that the package now loads (install.packages only warns when it fails).
fn offer_install_code(package: &str, library: Option<&str>) -> String {
    let install = crate::packages::install_code(&[package], library);
    format!(
        "{install}\nif (!requireNamespace({name}, quietly = TRUE)) \
         stop({why}, call. = FALSE)",
        name = rcraft_rcodegen::r_string(package),
        why = rcraft_rcodegen::r_string(&format!(
            "The package {package} could not be installed; R's messages above say why."
        )),
    )
}

/// Where an offer's install comes from, as the card says it: CRAN into
/// RCraft's own library on a computer; webR's package site, kept for this
/// page's R only, in a browser (a reload starts without it).
fn offer_source_note(from_cran: bool) -> &'static str {
    if from_cran {
        "RCraft can install it from CRAN (with the packages it needs) into RCraft's own \
         library. The install runs as a command, so it shows here and in the log."
    } else {
        "RCraft can download it from webR's package site (with the packages it needs). It is \
         kept in this browser for your next visit (a private window keeps nothing). The \
         install runs as a command, so it shows here and in the log."
    }
}

/// The one Stata line a Stata-mode command was made from, when it was one
/// line that translated: the line to send again after an install. A command
/// of several lines, or one with a line that was not translated, is not run
/// again by itself.
fn single_stata_line(parts: &[stata_mode::Part]) -> Option<String> {
    use stata_mode::Part;
    let mut lines = parts.iter().filter_map(|p| match p {
        Part::Stata(s) => Some(s),
        _ => None,
    });
    let line = lines.next()?;
    let one = lines.next().is_none();
    let whole = !parts.iter().any(|p| matches!(p, Part::Refused(_)));
    (one && whole).then(|| line.clone())
}

/// Says what a command needs and offers to install it, with or without
/// running the command again.
fn install_offer(
    ui: &mut egui::Ui,
    pal: &Palette,
    offer: &Offer,
    busy: bool,
    offers: &InstallOffers,
    on_cran: &dyn Fn(&str) -> Option<bool>,
    out: &mut Vec<Action>,
) {
    let package = offer.package;
    let what = match offer.need {
        Need::Missing => format!("The R package {package} is not installed."),
        Need::Newer => format!("This needs a newer version of the R package {package}."),
        Need::Reinstall => format!(
            "The R package {package} was installed for an older R and must be installed again."
        ),
    };
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.label(RichText::new(what).color(pal.warning));
        let installed = offers
            .done
            .iter()
            .any(|(p, at)| p == package && *at > offer.command);
        if installed {
            ui.label(RichText::new(format!("{package} has been installed since.")).color(pal.dim));
            return;
        }
        if offers
            .running
            .as_ref()
            .is_some_and(|(_, p, _)| p == package)
        {
            ui.label(RichText::new(format!("Installing {package}…")).color(pal.dim));
            return;
        }
        if on_cran(package) == Some(false) {
            ui.label(
                RichText::new(format!(
                    "{package} is not on CRAN. Packages > Other sources installs from \
                     Bioconductor, r-universe, GitHub or a file."
                ))
                .small()
                .color(pal.dim),
            );
            return;
        }
        ui.label(
            RichText::new(offer_source_note(crate::platform::installs_from_cran()))
                .small()
                .color(pal.dim),
        );
        let free = !busy && offers.running.is_none();
        ui.horizontal(|ui| {
            if let Some(rerun) = &offer.rerun {
                if ui
                    .add_enabled(
                        free,
                        egui::Button::new(format!("Install {package} and run again")),
                    )
                    .clicked()
                {
                    out.push(Action::InstallNeeded {
                        package: package.to_string(),
                        rerun: Some(rerun.clone()),
                    });
                }
            }
            if ui
                .add_enabled(free, egui::Button::new(format!("Install {package}")))
                .clicked()
            {
                out.push(Action::InstallNeeded {
                    package: package.to_string(),
                    rerun: None,
                });
            }
        });
    });
}

/// A Stata-mode command in Results: its Stata, its R, its notes.
fn stata_parts(
    ui: &mut egui::Ui,
    pal: &Palette,
    parts: &[stata_mode::Part],
    stata: bool,
    out: &mut Vec<Action>,
) {
    use stata_mode::Part;
    // the Stata line a note is about, for its page in the guide
    let mut line = "";
    for part in parts {
        match part {
            Part::Helpers(helpers) => mono(ui, helpers, pal.dim, false),
            Part::Stata(s) => {
                line = s;
                let text = RichText::new(format!(". {s}"))
                    .monospace()
                    .strong()
                    .color(pal.accent);
                let label = egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend);
                if stata {
                    let response = ui
                        .add(label.sense(egui::Sense::click()))
                        .on_hover_text("Click to put this Stata back in the Command line");
                    if response.clicked() {
                        out.push(Action::SetCommand(s.clone()));
                    }
                } else {
                    ui.add(label);
                }
            }
            Part::R(r) => mono(ui, &format!("  {r}"), pal.dim, false),
            Part::Note(n) => {
                let note = RichText::new(format!("  note: {n}"))
                    .small()
                    .color(pal.warning);
                guide_link(ui, note, line, out);
            }
            Part::Refused(why) => {
                let why = RichText::new(format!("  not translated: {why}")).color(pal.error);
                guide_link(ui, why, line, out);
            }
        }
    }
}

/// A note under a Stata line: a click opens the differences guide on its
/// command.
fn guide_link(ui: &mut egui::Ui, text: RichText, line: &str, out: &mut Vec<Action>) {
    let response = ui
        .add(egui::Label::new(text).sense(egui::Sense::click()))
        .on_hover_text("Click for where R and Stata differ here");
    if response.clicked() {
        out.push(Action::OpenStataGuide(line.to_string()));
    }
}

/// Where plugins are kept on this computer.
/// Where feedback notes are kept (Help > Feedback and ideas).
fn feedback_file() -> Option<crate::feedback_window::Keep> {
    use crate::feedback_window::Keep;
    // a browser has no folder of its own: the notes go to the page's storage
    if crate::platform::store_kept() {
        return Some(Keep::Browser);
    }
    rcraft_engine::feedback::file(&Env::from_process()).map(Keep::File)
}

fn plugins_folder() -> Option<std::path::PathBuf> {
    rcraft_rhost::library::plugins_dir(&Env::from_process())
}

/// Reads the plugins folder; a folder that is not there holds none.
fn load_plugins() -> plugin::Loaded {
    plugins_folder().map_or_else(plugin::Loaded::default, |dir| plugin::load_dir(&dir))
}

/// The plugins that belong in menu `top`, after its built-in entries; a path
/// with more than two parts makes submenus ("Statistics > My tools > Robust").
fn plugin_menu(
    ui: &mut egui::Ui,
    top: &str,
    plugins: &[Arc<PluginSpec>],
    has_data: bool,
    out: &mut Vec<Action>,
) {
    let mine: Vec<&Arc<PluginSpec>> = plugins
        .iter()
        .filter(|p| p.path().first() == Some(&top))
        .collect();
    if mine.is_empty() {
        return;
    }
    ui.separator();
    plugin_level(ui, &mine, 1, has_data, out);
}

fn plugin_level(
    ui: &mut egui::Ui,
    specs: &[&Arc<PluginSpec>],
    depth: usize,
    has_data: bool,
    out: &mut Vec<Action>,
) {
    let mut opened: Vec<String> = Vec::new();
    for spec in specs {
        let path = spec.path();
        let Some(name) = path.get(depth).map(|n| n.to_string()) else {
            continue;
        };
        if depth + 1 == path.len() {
            let enabled = has_data || !spec.needs_data();
            let button = ui
                .add_enabled(enabled, egui::Button::new(format!("{name}…")))
                .on_hover_text(spec.about())
                .on_disabled_hover_text("Open a data frame first");
            if button.clicked() {
                out.push(Action::OpenPlugin(Arc::clone(spec)));
                ui.close_menu();
            }
        } else if !opened.contains(&name) {
            opened.push(name.clone());
            let group: Vec<&Arc<PluginSpec>> = specs
                .iter()
                .filter(|s| {
                    s.path().get(depth) == Some(&name.as_str()) && s.path().len() > depth + 1
                })
                .copied()
                .collect();
            ui.menu_button(name, |ui| {
                plugin_level(ui, &group, depth + 1, has_data, out)
            });
        }
    }
}

/// The submenu of a dialog whose menu path has three parts ("Data > Factor >
/// Reference level" is in Factor); `None` for a plain Data menu entry.
fn menu_group(spec: &'static Spec) -> Option<&'static str> {
    let mut path = spec.menu.split(" > ").skip(1);
    let group = path.next()?;
    path.next().map(|_| group)
}

/// A menu's dialogs in order; those with a three-part path are grouped into a
/// submenu named by its middle part ("Data > Factor > Reference level").
fn spec_menu(
    ui: &mut egui::Ui,
    has_data: bool,
    specs: &'static [&'static Spec],
    out: &mut Vec<Action>,
) {
    let mut opened: Vec<&str> = Vec::new();
    for spec in specs {
        match menu_group(spec) {
            None => spec_button(ui, has_data, spec, out),
            Some(group) if !opened.contains(&group) => {
                opened.push(group);
                ui.menu_button(group, |ui| {
                    for member in specs {
                        if menu_group(member) == Some(group) {
                            spec_button(ui, has_data, member, out);
                        }
                    }
                });
            }
            Some(_) => {}
        }
    }
}

fn spec_button(ui: &mut egui::Ui, has_data: bool, spec: &'static Spec, out: &mut Vec<Action>) {
    let button = ui
        .add_enabled(has_data, egui::Button::new(format!("{}…", spec.entry)))
        .on_disabled_hover_text("Open a data frame first");
    if button.clicked() {
        out.push(Action::OpenSpec(spec));
        ui.close_menu();
    }
}

/// P2C.17w: text with asdoc's `Click to Open File:  name` lines, each with
/// its name as a link: a click opens the file (desktop) or downloads its
/// newest copy (browser).
fn document_lines(
    ui: &mut egui::Ui,
    pal: &Palette,
    text: &str,
    color: egui::Color32,
    out: &mut Vec<Action>,
) {
    use crate::asdoc_link::{Piece, MARK};
    let tip = crate::asdoc_link::click_tip();
    for piece in crate::asdoc_link::pieces(text) {
        match piece {
            Piece::Text(t) => mono(ui, t.trim_end_matches('\n'), color, false),
            Piece::File(name) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    mono(ui, MARK, color, false);
                    let link = RichText::new(name)
                        .monospace()
                        .color(pal.accent)
                        .underline();
                    if ui.link(link).on_hover_text(tip).clicked() {
                        out.push(Action::OpenDocument(name.to_string()));
                    }
                });
            }
        }
    }
}

fn mono(ui: &mut egui::Ui, text: &str, color: egui::Color32, strong: bool) {
    let mut rich = RichText::new(text).monospace().color(color);
    if strong {
        rich = rich.strong();
    }
    ui.add(egui::Label::new(rich).wrap_mode(egui::TextWrapMode::Extend));
}

/// "R version 4.4.3 (2025-02-28 ucrt)" as "R 4.4.3".
fn short_version(full: &str) -> String {
    let number = full
        .split_whitespace()
        .skip_while(|w| *w != "version")
        .nth(1)
        .unwrap_or("");
    if number.is_empty() {
        full.to_string()
    } else {
        format!("R {number}")
    }
}

/// The selected text, or the line the cursor is on if nothing is selected.
/// `a` and `b` are the two ends of the selection, in characters.
fn selection_or_line(text: &str, a: usize, b: usize) -> Option<String> {
    let (lo, hi) = (a.min(b), a.max(b));
    let picked: String = if lo != hi {
        text.chars().skip(lo).take(hi - lo).collect()
    } else {
        let before: String = text.chars().take(lo).collect();
        let line_index = before.matches('\n').count();
        text.lines().nth(line_index).unwrap_or("").to_string()
    };
    if picked.trim().is_empty() {
        None
    } else {
        Some(picked)
    }
}

/// Puts the text cursor at the end of the text in the box with `id`.
fn cursor_to_end(ctx: &egui::Context, id: egui::Id, text: &str) {
    cursor_to(ctx, id, text.chars().count());
}

/// Puts the text box's cursor `at` characters into its text.
fn cursor_to(ctx: &egui::Context, id: egui::Id, at: usize) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let at = egui::text::CCursor::new(at);
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(at)));
    state.store(ctx, id);
}

/// The text box's text before and after its cursor (the end when it has none;
/// the far end of a selection).
fn split_at_cursor(ctx: &egui::Context, id: egui::Id, text: &str) -> (String, String) {
    let at = egui::TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map_or(usize::MAX, |r| r.primary.index.max(r.secondary.index));
    split_at_char(text, at)
}

/// The text cursor's place in the box with `id`, in characters (the end when
/// it has none).
fn cursor_index(ctx: &egui::Context, id: egui::Id, text: &str) -> usize {
    egui::TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map_or(usize::MAX, |r| r.primary.index)
        .min(text.chars().count())
}

/// Whether the Up (`up`) or Down arrow recalls an earlier command rather than
/// moving the cursor: always on a one-line entry, otherwise only with the
/// cursor on the first (Up) or last (Down) line.
fn arrow_recalls(text: &str, cursor: usize, up: bool) -> bool {
    let chars = text.chars();
    if up {
        !chars.take(cursor).any(|c| c == '\n')
    } else {
        !chars.skip(cursor).any(|c| c == '\n')
    }
}

fn split_at_char(text: &str, at: usize) -> (String, String) {
    let byte = text.char_indices().nth(at).map_or(text.len(), |(b, _)| b);
    let (before, after) = text.split_at(byte);
    (before.to_string(), after.to_string())
}

/// A Tab completion asked of R: the line when it was asked, the text before
/// and after the cursor, and what closes a single finished choice.
#[derive(Clone, Debug)]
struct TabAsk {
    id: QueryId,
    line: String,
    before: String,
    after: String,
    close: String,
}

/// How a failed start says that no R was found, so the window offers one.
pub(crate) const NO_R_FOUND: &str = "No R found.";

impl App {
    /// R is ready and nothing is running (or R could not start).
    pub fn is_settled(&self) -> bool {
        match &self.engine {
            EngineState::Ready(e) => {
                e.is_quiet()
                    && !self.help_window.is_busy()
                    && !self.dofile.is_running()
                    && self.stata.asking.is_none()
                    && self.stata.after.is_none()
                    && self.stata.held.is_empty()
            }
            EngineState::Failed(_) => !self.portable.is_busy(),
            EngineState::Starting(_) => false,
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.engine, EngineState::Ready(_))
    }

    /// Puts the preferences into force: theme, text size, the snapshot packages
    /// install from, and the style dialogs start in.
    fn apply_prefs(&mut self, ctx: &egui::Context) {
        if self.accent != self.prefs.accent {
            self.accent = self.prefs.accent;
            look::apply_colors(ctx, self.accent);
        }
        self.theme = self.prefs.theme.egui();
        ctx.set_theme(self.theme);
        look::apply_font_size(ctx, self.prefs.font_size);
        crate::result_table::set_decimals(ctx, self.prefs.decimals_shown());
        // a snapshot that is no date cannot get here; the mirror is the fallback
        let _ = self
            .package_index
            .set_snapshot(self.prefs.snapshot.as_deref());
        self.spec_dialog.set_preferred(self.prefs.style);
    }

    pub fn set_theme(&mut self, ctx: &egui::Context, theme: egui::ThemePreference) {
        self.perform(ctx, Action::SetTheme(theme));
    }

    /// Opens "Use my file" on a file, as if it had been dropped on the window.
    pub fn open_import(&mut self, path: &std::path::Path) {
        self.import.open_with(path);
    }

    /// For pictures: gives the Packages window the task views of a downloaded
    /// `Views.rds`, and opens (and filters by) one of them when named.
    pub fn show_packages_views(
        &mut self,
        path: &std::path::Path,
        view: Option<&str>,
    ) -> Result<(), String> {
        let bytes =
            std::fs::read(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
        let node = rcraft_rpkg::rds::read(&bytes).map_err(|e| e.to_string())?;
        let views = rcraft_rpkg::views::Views::from_node(&node).map_err(|e| e.to_string())?;
        self.package_index.set_views(views);
        self.packages_window.preset_view(view);
        Ok(())
    }

    /// For pictures: a GitHub install waiting for its yes.
    pub fn show_packages_source_demo(&mut self) {
        self.packages_window.preset_source_demo(&self.package_index);
    }

    /// For pictures: opens a package list file in the Packages window.
    pub fn show_packages_lock(&mut self, path: &std::path::Path) -> Result<(), String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("could not read {}: {e}", path.display()))?;
        self.packages_window.load_lock_text(&text);
        Ok(())
    }

    /// For pictures: the Packages window with a made-up install failure showing.
    pub fn show_packages_failure(&mut self, kind: &str) -> Result<(), String> {
        self.packages_window.preset_failure(kind)
    }

    /// Opens the Packages window for a picture: over a package list read from
    /// `from` (a downloaded `packages.rds`) or a tiny made-up one, never over the
    /// user's cache or the network.
    pub fn show_packages(
        &mut self,
        tab: &str,
        query: &str,
        select: Option<&str>,
        confirm: bool,
        from: Option<&std::path::Path>,
    ) -> Result<(), String> {
        let tab = match tab.to_ascii_lowercase().as_str() {
            "find" => PackagesTab::Find,
            "installed" => PackagesTab::Installed,
            "list" => PackagesTab::List,
            "other" => PackagesTab::OtherR,
            "browse" => PackagesTab::Browse,
            other => {
                return Err(format!(
                    "unknown Packages tab {other}; use find or installed"
                ))
            }
        };
        let index = match from {
            Some(path) => {
                let bytes = std::fs::read(path)
                    .map_err(|e| format!("could not read {}: {e}", path.display()))?;
                let node = rcraft_rpkg::rds::read(&bytes).map_err(|e| e.to_string())?;
                let table = rcraft_rpkg::table::from_node(&node, rcraft_rpkg::index::DB_COLUMNS)
                    .map_err(|e| e.to_string())?;
                rcraft_rpkg::index::Index::from_tables(
                    Some(&table),
                    None,
                    rcraft_engine::package_index::unix_now(),
                )
            }
            None => rcraft_rpkg::index::sample(),
        };
        self.package_index = PackageIndexService::in_memory(index);
        self.packages_window.open_on(tab);
        self.packages_window
            .preset(&self.package_index, query, select, confirm);
        Ok(())
    }

    /// Opens a Data menu dialog by its name (case does not matter) on the
    /// data frame shown in Variables, with some values already set.
    /// Shows the Help window on the page of a dialog, by menu entry name (or
    /// `Use my file` or `Packages`).
    pub fn show_dialog_help(&mut self, entry: &str) -> Result<(), String> {
        let page = if entry.eq_ignore_ascii_case("Use my file") {
            dialog_help::use_my_file()
        } else if entry.eq_ignore_ascii_case("Packages") {
            dialog_help::packages_window()
        } else {
            let spec = rcraft_catalog::all_specs()
                .into_iter()
                .find(|s| s.entry.eq_ignore_ascii_case(entry))
                .ok_or_else(|| format!("no dialog called {entry}"))?;
            dialog_help::for_spec(spec)
        };
        self.help_window.show_dialog(page);
        Ok(())
    }

    pub fn open_dialog(
        &mut self,
        ctx: &egui::Context,
        entry: &str,
        set: &[(String, String)],
    ) -> Result<(), String> {
        let spec = rcraft_catalog::data::SPECS
            .iter()
            .chain(rcraft_catalog::data::OBJECT_SPECS)
            .chain(rcraft_catalog::stats::SPECS)
            .chain(rcraft_catalog::graphs::SPECS)
            .chain(rcraft_catalog::postest::MODEL_SPECS)
            .chain(rcraft_catalog::report::MODEL_REPORTS)
            .chain(rcraft_catalog::report::TABLE_REPORTS)
            .chain(rcraft_catalog::report::REPORT_SPECS)
            .chain(rcraft_catalog::examples::SPECS)
            .chain(rcraft_catalog::practice::SPECS)
            .chain(rcraft_catalog::save::SPECS)
            .chain(rcraft_catalog::plot_export::PLOT_SPECS)
            .find(|s| s.entry.eq_ignore_ascii_case(entry))
            .ok_or_else(|| format!("no dialog called {entry}"))?;
        if rcraft_catalog::report::REPORT_SPECS
            .iter()
            .chain(rcraft_catalog::examples::SPECS)
            .chain(rcraft_catalog::practice::SPECS)
            .any(|s| s.entry == spec.entry)
        {
            self.perform(ctx, Action::OpenFreeSpec(spec));
        } else if spec.entry == rcraft_catalog::plot_export::EXPORT_PLOT.entry {
            // a plot needs no data frame
            self.perform(ctx, Action::OpenPlotExport(String::new()));
        } else if rcraft_catalog::data::is_object_menu(spec.menu) {
            // the Objects pane's dialogs work on the object shown in Variables
            let name = self
                .dataset
                .clone()
                .ok_or_else(|| format!("{entry}: no data frame is shown in Variables"))?;
            self.perform(ctx, Action::OpenObjectSpec(spec, name));
        } else {
            self.perform(ctx, Action::OpenSpec(spec));
        }
        if self.spec_dialog.dataset().is_none() {
            return Err(format!("{entry}: no data frame is shown in Variables"));
        }
        for (id, value) in set {
            self.spec_dialog.set_text(id, value);
        }
        Ok(())
    }

    /// Switches the left pane to the Objects list.
    pub fn show_objects(&mut self, ctx: &egui::Context) {
        self.perform(ctx, Action::SetSideTab(SideTab::Objects));
    }

    /// Lists only the variables of one type, named as in the filter menu
    /// (`Factors`, `Numbers`, `Text`, ...; case does not matter).
    pub fn filter_variables(&mut self, ctx: &egui::Context, name: &str) -> Result<(), String> {
        let found = TypeFilter::ALL
            .into_iter()
            .find(|f| f.label().eq_ignore_ascii_case(name));
        match found {
            Some(filter) => {
                self.perform(ctx, Action::SetTypeFilter(filter));
                Ok(())
            }
            None => Err(format!("unknown type filter {name}")),
        }
    }

    /// Switches the middle pane to the Data tab.
    pub fn show_data(&mut self, ctx: &egui::Context) {
        self.perform(ctx, Action::SetView(View::Data));
    }

    pub fn set_accent(&mut self, ctx: &egui::Context, accent: Accent) {
        self.perform(ctx, Action::SetAccent(accent));
    }

    /// Turns Stata mode on or off (pictures and tests).
    pub fn set_stata_mode(&mut self, ctx: &egui::Context, on: bool) {
        self.perform(ctx, Action::SetStataMode(on));
    }

    /// Puts text in the Command box (pictures).
    pub fn set_command_text(&mut self, ctx: &egui::Context, text: &str) {
        self.perform(ctx, Action::SetCommand(text.to_string()));
    }

    /// Runs a line of Stata as if typed in the Command window (pictures).
    pub fn submit_stata(&mut self, ctx: &egui::Context, code: &str) {
        self.perform(ctx, Action::SubmitStata(Source::Typed, code.to_string()));
    }

    /// Opens the differences guide on the command this Stata line runs (pictures).
    pub fn show_stata_guide(&mut self, line: &str) {
        self.help_window.show_stata(line);
    }

    /// Opens the do-file window on this file, and runs it if asked (pictures).
    pub fn open_dofile(&mut self, path: &std::path::Path, run: bool) {
        self.dofile.open_file(path);
        if run {
            let session = self.session_name.clone();
            self.dofile.run_now(&session);
        }
    }

    /// Puts this text in the Script Editor (pictures).
    pub fn set_script(&mut self, text: &str) {
        self.script = text.to_string();
    }

    /// What the user is looking at, for a new feedback note's Where: the open
    /// dialog, else Stata mode when it is on.
    fn feedback_place(&self) -> String {
        match self.spec_dialog.menu_path() {
            Some(path) => path,
            None if self.stata.on => "Stata mode".into(),
            None => String::new(),
        }
    }

    /// Whether the feedback window is open.
    #[cfg(test)]
    pub fn feedback_open(&self) -> bool {
        self.feedback_window.is_open()
    }

    pub fn submit_typed(&mut self, code: &str) {
        if rcraft_engine::feedback::is_command(code) {
            let place = self.feedback_place();
            self.feedback_window.open(feedback_file().as_ref(), &place);
            return;
        }
        match rc::parse(code) {
            Some(Ok(command)) => self.run_rc(command, code),
            Some(Err(why)) => {
                if let EngineState::Ready(engine) = &mut self.engine {
                    engine.echo(code, &why, Outcome::Error);
                }
            }
            None => match help::parse_command(code) {
                Some(request) => {
                    if let EngineState::Ready(engine) = &mut self.engine {
                        engine.echo(code, "Opening the Help window.", Outcome::Ok);
                    }
                    self.help_window.request(request);
                }
                None => {
                    if let EngineState::Ready(engine) = &mut self.engine {
                        if let Err(e) = engine.submit(Source::Typed, code) {
                            self.message = Some(e.to_string());
                        }
                    }
                }
            },
        }
    }
}

/// What shows while a table comes over from R: how far along, once its file
/// has come and is being taken in.
fn bringing_over(progress: Option<f32>) -> String {
    match progress {
        Some(p) => format!("Bringing the table over… {:.0}%", p * 100.0),
        None => "Bringing the table over…".to_string(),
    }
}

/// The checks that make the Stata mode entries and Vignettes Verified.
#[cfg(test)]
mod menu_checks;

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_statatr::dofile::Ran;

    #[test]
    fn shortens_the_version() {
        assert_eq!(
            short_version("R version 4.4.3 (2025-02-28 ucrt)"),
            "R 4.4.3"
        );
        assert_eq!(short_version("something else"), "something else");
    }

    #[test]
    fn runs_the_selection_when_there_is_one() {
        let text = "a <- 1\nb <- 2\nc <- 3";
        assert_eq!(selection_or_line(text, 7, 13), Some("b <- 2".into()));
        // either end first
        assert_eq!(selection_or_line(text, 13, 7), Some("b <- 2".into()));
    }

    #[test]
    fn arrows_recall_on_one_line_and_at_the_ends_of_many() {
        // one line: both arrows recall wherever the cursor is
        assert!(arrow_recalls("plot(x)", 3, true));
        assert!(arrow_recalls("plot(x)", 3, false));
        assert!(arrow_recalls("", 0, true));
        // many lines: Up only on the first, Down only on the last
        let t = "a <- 1\nb <- 2\nc <- 3";
        assert!(arrow_recalls(t, 3, true));
        assert!(!arrow_recalls(t, 3, false));
        assert!(!arrow_recalls(t, 9, true));
        assert!(!arrow_recalls(t, 9, false));
        assert!(!arrow_recalls(t, 17, true));
        assert!(arrow_recalls(t, 17, false));
        // by characters, not bytes
        assert!(arrow_recalls("é\nü", 1, true));
        assert!(!arrow_recalls("é\nü", 1, false));
    }

    fn key_event(key: Key, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn run_frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>, h: f32) {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, h));
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| app.ui(ctx),
        );
    }

    #[test]
    fn find_data_opens_from_help_and_from_the_plan() {
        use rcraft_catalog::sources::{Access, Topic};
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(!app.sources_window.is_open());
        app.perform(&ctx, Action::OpenFindData);
        assert!(app.sources_window.is_open());
        let all = app.sources_window.shown().len();
        app.sources_window
            .set_filters(Some(Topic::Health), Some(Access::Open), "");
        let shown = app.sources_window.shown();
        assert!(!shown.is_empty() && shown.len() < all);
        assert!(shown
            .iter()
            .all(|s| s.has_topic(Topic::Health) && s.has_access(Access::Open)));
        run_frame(&mut app, &ctx, vec![], 700.0);
        app.sources_window.set_filters(None, None, "no such source");
        assert!(app.sources_window.shown().is_empty());
        run_frame(&mut app, &ctx, vec![], 700.0);

        // No data yet? in the plan opens it too
        let mut app = App::new(&ctx);
        app.perform(&ctx, Action::OpenPlan);
        app.plan_window.push(PlanOut::FindData);
        run_frame(&mut app, &ctx, vec![], 700.0);
        assert!(app.sources_window.is_open());
        assert!(app.plan_window.take().is_empty());

        // P8.6e: its practice data opens the practice dialog with that
        // example chosen, and its link opens the manual's full list
        let ex = rcraft_catalog::practice::PRACTICE
            .iter()
            .find(|p| p.frame == "quine")
            .expect("an example");
        app.sources_window.push(SourcesOut::Practice(ex));
        run_frame(&mut app, &ctx, vec![], 700.0);
        assert_eq!(
            app.spec_dialog.menu_path().as_deref(),
            Some("File > Practice data > Practice data")
        );
        let code = app.spec_dialog.code().and_then(Result::ok);
        assert_eq!(code.as_deref(), Some(ex.code));
        app.sources_window.push(SourcesOut::AllSources);
        run_frame(&mut app, &ctx, vec![], 700.0);
        assert_eq!(app.help_window.shown_manual(), Some("data-sources"));

        // "Your own question? Plan my analysis" opens the plan
        let mut app = App::new(&ctx);
        app.sources_window.push(SourcesOut::Plan);
        run_frame(&mut app, &ctx, vec![], 700.0);
        assert!(app.plan_window.is_open());
    }

    #[test]
    fn practice_data_opens_from_the_plan_and_the_plan_is_made_on_it() {
        use rcraft_catalog::plan::{Aim, Design, Groups, Outcome};
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.perform(&ctx, Action::OpenPlan);
        let a = app.plan_window.answers_mut();
        a.aim = Aim::Compare;
        a.outcome = Outcome::Number;
        a.design = Design::Once;
        a.groups = Groups::Two;
        app.plan_window.make(None);
        let ex = app
            .plan_window
            .made()
            .and_then(rcraft_catalog::practice::for_answers)
            .expect("practice data for comparing two groups");
        assert_eq!(ex.frame, "ToothGrowth");
        app.plan_window.ask_practice(ex);
        run_frame(&mut app, &ctx, vec![], 700.0);
        assert_eq!(
            app.spec_dialog.menu_path().as_deref(),
            Some("File > Practice data > Practice data")
        );
        let code = app.spec_dialog.code().and_then(Result::ok);
        assert_eq!(code.as_deref(), Some(ex.code));
        // the survey example opens its own dialog, which needs survey
        let survey = rcraft_catalog::practice::PRACTICE
            .iter()
            .find(|p| p.needs_survey())
            .expect("the survey example");
        assert_eq!(survey.step().spec.needs, &["survey"]);

        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        // Run, as the dialog runs it: the data frame is shown, and the plan
        // is made again on its columns
        let menu = app.spec_dialog.menu_path().unwrap_or_default();
        app.perform(&ctx, Action::Submit(Source::Menu(menu), ex.code.into()));
        app.perform(&ctx, Action::ShowWhenListed(ex.frame.into()));
        assert!(frames_until(&mut app, &ctx, |a| {
            a.dataset.as_deref() == Some(ex.frame)
                && a.engine().is_some_and(|e| e.table(ex.frame).is_some())
        }));
        run_frame(&mut app, &ctx, vec![], 700.0);
        assert!(app.plan_window.is_on_practice());
        let made = app.plan_window.made().cloned().unwrap_or_default();
        assert_eq!((made.y.as_str(), made.group.as_str()), ("len", "supp"));
        assert_eq!(made.size, Some(60));
        let main = app.plan_window.plan().map(|p| p.main.clone());
        let main = main.expect("a plan");
        let dialog_ctx = app.dialog_context(ex.frame).expect("its columns");
        let code = main
            .code(&dialog_ctx, rcraft_rcodegen::dialog::Style::Base)
            .unwrap_or_default();
        assert!(code.contains("len ~ supp"), "{code}");
    }

    #[test]
    fn a_kept_plan_is_written_read_back_reported_and_exported() {
        use rcraft_catalog::plan::{Aim, Outcome};
        let ctx = egui::Context::default();
        let dir = std::env::temp_dir().join(format!("rcraft-plan-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        let script = dir.join("analysis.R");
        let mut app = App::new(&ctx);
        app.script_file
            .save(&script, "# analysis\n")
            .expect("the script saved");
        app.perform(&ctx, Action::OpenPlan);
        {
            let a = app.plan_window.answers_mut();
            a.aim = Aim::Compare;
            a.outcome = Outcome::Number;
            a.y = "score".into();
            a.group = "tutoring".into();
        }
        app.plan_window.make(None);
        let kept = app.plan_window.keep_now("", "2026-12-06");
        app.plan_window
            .push(PlanOut::Keep(Box::new(kept.expect("a plan to keep"))));
        run_frame(&mut app, &ctx, vec![], 900.0);
        let path = dir.join("plan.md");
        let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default();
        assert!(
            read(&path).starts_with("# Analysis plan"),
            "{:?}",
            app.message
        );
        assert!(app.plan_window.kept().is_some());

        // a note is written at once
        if let Some(k) = app.plan_window.kept_mut() {
            k.add_change("Used ranks: two outliers", "2026-12-07");
        }
        app.plan_window.push(PlanOut::Changed);
        run_frame(&mut app, &ctx, vec![], 900.0);
        assert!(read(&path).contains("2026-12-07: Used ranks: two outliers"));

        // another session with the script there reads it back
        let mut other = App::new(&ctx);
        other
            .script_file
            .save(&script, "# analysis\n")
            .expect("the script saved");
        other.perform(&ctx, Action::OpenPlan);
        assert!(other.plan_window.kept().is_some());
        assert_eq!(other.plan_window.kept(), app.plan_window.kept());
        run_frame(&mut other, &ctx, vec![], 900.0);

        // the pre-registration
        let pre = dir.join("preregistration.md");
        app.perform(&ctx, Action::ExportPlanTo(pre.clone()));
        let text = read(&pre);
        assert!(text.contains("\n# Does score differ"), "{text}");
        assert!(text.contains("## Changes since we wrote this"));
        assert!(text.contains("Used ranks"));

        // Add to report opens Add text to report with the plan in it
        let step = app.plan_window.kept().map(|k| k.report_step());
        app.perform(&ctx, Action::OpenPlanStep(Box::new(step.expect("a step"))));
        assert!(app
            .spec_dialog
            .menu_path()
            .is_some_and(|p| p.ends_with("Add text to report")));
        let code = app
            .spec_dialog
            .code()
            .and_then(Result::ok)
            .unwrap_or_default();
        assert!(
            code.contains("Analysis plan") && code.contains("We planned to use"),
            "{code}"
        );

        // a plan.md that is not an RCraft plan is not written over
        let mine = dir.join("mine");
        std::fs::create_dir_all(&mine).expect("a folder");
        std::fs::write(mine.join("plan.md"), "my own notes\n").expect("a file");
        let mut third = App::new(&ctx);
        third
            .script_file
            .save(&mine.join("analysis.R"), "# analysis\n")
            .expect("the script saved");
        third.perform(&ctx, Action::OpenPlan);
        assert!(third.plan_window.kept().is_none());
        third.plan_window.make(None);
        let kept = third.plan_window.keep_now("", "2026-12-06");
        third
            .plan_window
            .push(PlanOut::Keep(Box::new(kept.expect("a plan"))));
        run_frame(&mut third, &ctx, vec![], 900.0);
        assert_eq!(read(&mine.join("plan.md")), "my own notes\n");
        assert!(third.plan_window.kept().is_none());
        assert!(third
            .message
            .as_deref()
            .is_some_and(|m| m.contains("left as it is")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_my_analysis_writes_a_plan_and_opens_its_dialog_filled_in() {
        use rcraft_catalog::plan::{Aim, Design, Outcome};
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        // with no data the plan is still written, without R
        app.perform(&ctx, Action::OpenPlan);
        assert!(app.plan_window.is_open());
        app.plan_window.make(None);
        assert_eq!(
            app.plan_window.plan().map(|p| p.main.spec.entry),
            Some("Summary statistics")
        );
        run_frame(&mut app, &ctx, vec![], 700.0);

        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                "d <- data.frame(score = c(3, 1, 2, 5), school = factor(c('a', 'a', 'b', 'b')), \
                 gpa = c(2.5, 3, 3.5, 4))"
                    .into(),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| {
            a.dataset.as_deref() == Some("d") && a.engine().is_some_and(|e| e.table("d").is_some())
        }));
        let a = app.plan_window.answers_mut();
        a.aim = Aim::Relate;
        a.outcome = Outcome::Number;
        a.design = Design::Grouped;
        a.y = "score".into();
        a.group = "gpa".into();
        a.cluster = "school".into();
        let dialog_ctx = app.dialog_context("d");
        let data = dialog_ctx.as_ref().map(|c| PlanData {
            ctx: c,
            rows: 4,
            labels: Vec::new(),
            table: None,
        });
        app.plan_window.make(data.as_ref());
        let step = app.plan_window.plan().map(|p| p.main.clone());
        let step = step.expect("a plan");
        assert_eq!(step.spec.entry, "Linear mixed model");
        app.perform(&ctx, Action::OpenPlanStep(Box::new(step)));
        let code = app
            .spec_dialog
            .code()
            .and_then(Result::ok)
            .unwrap_or_default();
        assert!(code.contains("score ~ gpa + (1 | school)"), "{code}");
        run_frame(&mut app, &ctx, vec![], 700.0);

        // kept (P8.6c), its checklist ticks as its dialogs run, and a
        // Statistics dialog that is not in the plan is logged
        let dir = std::env::temp_dir().join(format!("rcraft-plan-ticks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        app.script_file
            .save(&dir.join("analysis.R"), "# analysis\n")
            .expect("the script saved");
        let kept = app.plan_window.keep_now("d", "2026-12-06");
        app.plan_window
            .push(PlanOut::Keep(Box::new(kept.expect("a plan"))));
        run_frame(&mut app, &ctx, vec![], 700.0);
        let missing = app
            .plan_window
            .kept()
            .and_then(|k| {
                k.items
                    .iter()
                    .find(|i| i.role == rcraft_catalog::plan_file::Role::Check)
            })
            .map(|i| i.menu.clone())
            .unwrap_or_default();
        assert!(missing.contains("Missing"), "{missing}");
        for (menu, code) in [
            (missing.as_str(), "invisible(1)"),
            (
                "Statistics > Generalized models > Poisson model",
                "invisible(2)",
            ),
        ] {
            // one at a time: R takes the next command once it is ready
            assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
            app.perform(&ctx, Action::Submit(Source::Menu(menu.into()), code.into()));
        }
        let ticked = frames_until(&mut app, &ctx, |a| {
            a.plan_window.kept().is_some_and(|k| {
                k.done_count() == 1 && k.changes.iter().any(|c| c.text.contains("Poisson"))
            })
        });
        let runs: Vec<String> = app
            .engine()
            .map(|e| {
                e.history()
                    .entries()
                    .iter()
                    .rev()
                    .take(4)
                    .map(|h| format!("{:?} {:?} {:?}", h.source, h.outcome, h.code))
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            ticked,
            "{:?}\n{runs:?}\nseen {}",
            app.plan_window.kept(),
            app.plan_seen
        );
        let text = std::fs::read_to_string(dir.join("plan.md")).unwrap_or_default();
        assert!(text.contains("- [x] Look for missing values"), "{text}");
        assert!(
            text.contains("Poisson model, which is not in the plan"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_line_sent_while_r_is_starting_or_missing_says_so() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        // R is still starting: said, not dropped without a word
        let (_keep_open, rx) = std::sync::mpsc::channel();
        app.engine = EngineState::Starting(rx);
        app.perform(&ctx, Action::Submit(Source::Typed, "1+1".into()));
        assert!(
            app.message
                .as_deref()
                .is_some_and(|m| m.contains("still starting")),
            "{:?}",
            app.message
        );
        // R not found: said too, for R and Stata lines alike
        app.engine = EngineState::Failed("R not found".into());
        app.message = None;
        app.perform(&ctx, Action::Submit(Source::Typed, "1+1".into()));
        assert!(app
            .message
            .as_deref()
            .is_some_and(|m| m.contains("not found")));
        app.message = None;
        app.perform(&ctx, Action::SubmitStata(Source::Typed, "display 1".into()));
        assert!(app
            .message
            .as_deref()
            .is_some_and(|m| m.contains("not found")));
    }

    #[test]
    fn feedback_typed_opens_the_feedback_window_in_r_and_stata_mode() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(!app.feedback_open());
        app.submit_typed("feedback");
        assert!(app.feedback_open());
        assert_eq!(app.feedback_place(), "");
        let mut stata = App::new(&ctx);
        stata.stata.on = true;
        stata.perform(
            &ctx,
            Action::SubmitStata(Source::Typed, " feedback ".into()),
        );
        assert!(stata.feedback_open());
        assert_eq!(stata.feedback_place(), "Stata mode");
        // and the Help menu's entry
        let mut menu = App::new(&ctx);
        menu.perform(&ctx, Action::OpenFeedback);
        assert!(menu.feedback_open());
        run_frame(&mut menu, &ctx, vec![], 700.0);
    }

    #[test]
    fn enter_runs_and_shift_enter_adds_a_line() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        let id = egui::Id::new(COMMAND_ID);
        app.perform(&ctx, Action::SetCommand("x <- 1".into()));
        app.focus_command = true;
        run_frame(&mut app, &ctx, vec![], 700.0);
        run_frame(&mut app, &ctx, vec![], 700.0);
        assert!(ctx.memory(|m| m.has_focus(id)));
        cursor_to_end(&ctx, id, &app.command);
        run_frame(&mut app, &ctx, vec![], 700.0);
        run_frame(
            &mut app,
            &ctx,
            vec![key_event(Key::Enter, Modifiers::SHIFT)],
            700.0,
        );
        assert_eq!(app.command, "x <- 1\n");
        // plain Enter adds no line: it submits (the box clears when R is
        // there to take it, and stays as typed when it is not)
        run_frame(
            &mut app,
            &ctx,
            vec![key_event(Key::Enter, Modifiers::NONE)],
            700.0,
        );
        assert!(!app.command.contains("\n\n"));
        assert!(app.command.is_empty() || app.command == "x <- 1\n");
    }

    /// Types `text` in the Command box and presses Enter, as the window does.
    fn enter_in_command_box(app: &mut App, ctx: &egui::Context, text: &str) {
        let id = egui::Id::new(COMMAND_ID);
        app.perform(ctx, Action::SetCommand(text.into()));
        app.focus_command = true;
        run_frame(app, ctx, vec![], 700.0);
        run_frame(app, ctx, vec![], 700.0);
        cursor_to_end(ctx, id, &app.command);
        run_frame(app, ctx, vec![], 700.0);
        run_frame(
            app,
            ctx,
            vec![key_event(Key::Enter, Modifiers::NONE)],
            700.0,
        );
    }

    fn history_codes(app: &App) -> Vec<String> {
        app.engine()
            .map(|e| {
                e.history()
                    .entries()
                    .iter()
                    .map(|h| h.code.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn several_lines_in_the_command_box_run_as_one_submission_in_r_mode() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let before = history_codes(&app).len();
        let text = "sw7_a <- 2\nsw7_b <- sw7_a + 3\nprint(sw7_b * 10)";
        enter_in_command_box(&mut app, &ctx, text);
        assert!(app.command.is_empty(), "the box takes the whole entry");
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let codes = history_codes(&app);
        assert_eq!(codes.len(), before + 1, "one submission: {codes:?}");
        assert_eq!(codes.last().map(String::as_str), Some(text));
        assert!(newest_text(&app).contains("50"), "{}", newest_text(&app));
    }

    #[test]
    fn several_lines_in_the_command_box_are_stepped_in_order_in_stata_mode() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(&ctx, Action::SetStataMode(true));
        let before = history_codes(&app).len();
        let text = "scalar sw7a = 2
scalar sw7b = sw7a + 3
display sw7b * 10";
        enter_in_command_box(&mut app, &ctx, text);
        assert!(app.command.is_empty(), "the box takes the whole entry");
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let codes = history_codes(&app);
        assert_eq!(codes.len(), before + 1, "one submission: {codes:?}");
        let code = codes.last().cloned().unwrap_or_default();
        let at = |s: &str| code.find(s).unwrap_or(usize::MAX);
        assert!(
            at("# Stata: scalar sw7a = 2") < at("# Stata: scalar sw7b = sw7a + 3")
                && at("# Stata: scalar sw7b = sw7a + 3") < at("# Stata: display sw7b * 10"),
            "{code}"
        );
        assert!(newest_text(&app).contains("50"), "{}", newest_text(&app));
        // and the Stata the user typed is what Page Up brings back, as one entry
        assert_eq!(app.stata.previous().as_deref(), Some(text));
    }

    #[test]
    fn the_command_box_follows_the_panel_height() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        let id = egui::Id::new(COMMAND_ID);
        let height_at = |app: &mut App, ctx: &egui::Context, panel: f32| -> f32 {
            let screen_h = 700.0;
            let state = egui::containers::panel::PanelState {
                rect: egui::Rect::from_min_size(
                    egui::pos2(0.0, screen_h - panel),
                    egui::vec2(1000.0, panel),
                ),
            };
            ctx.data_mut(|d| d.insert_persisted(egui::Id::new("command"), state));
            run_frame(app, ctx, vec![], screen_h);
            run_frame(app, ctx, vec![], screen_h);
            ctx.read_response(id).map_or(0.0, |r| r.rect.height())
        };
        let small = height_at(&mut app, &ctx, COMMAND_PANE_MIN_HEIGHT);
        let big = height_at(&mut app, &ctx, 260.0);
        assert!(small > 0.0, "the box was not drawn");
        assert!(big > small + 100.0, "small {small}, big {big}");
    }

    #[test]
    fn a_line_r_stops_in_does_not_happen_for_the_translator_either() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let dir = std::env::temp_dir()
            .join(format!("rcraft-sw15-{}", std::process::id()))
            .display()
            .to_string()
            .replace('\\', "/");
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                format!(
                    "dir.create('{dir}', showWarnings = FALSE); set.seed(1); \
                     haven::write_dta(data.frame(x = rnorm(20), y = rnorm(20)), '{dir}/a.dta')"
                ),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        app.perform(&ctx, Action::SetStataMode(true));
        let run = |app: &mut App, line: &str| {
            app.perform(&ctx, Action::SubmitStata(Source::Typed, line.to_string()));
            assert!(frames_until(app, &ctx, |a| a.is_settled()), "{line}");
        };
        run(&mut app, &format!("use \"{dir}/a.dta\", clear"));
        run(&mut app, "regress y x");
        // a file that is not there: R stops, and Stata's data are still the first file's
        run(&mut app, &format!("use \"{dir}/nosuch.dta\", clear"));
        let outcome = |app: &App| {
            app.engine()
                .and_then(|e| e.history().entries().last().and_then(|h| h.outcome))
        };
        if outcome(&app) == Some(Outcome::Ok) {
            eprintln!("skipped: R did not stop on a missing file");
            return;
        }
        run(&mut app, "summarize x");
        assert_eq!(outcome(&app), Some(Outcome::Ok), "{}", newest_text(&app));
        assert!(newest_text(&app).contains("Obs"), "{}", newest_text(&app));
        // and the model is the regression's
        run(&mut app, "predict yhat");
        assert_eq!(outcome(&app), Some(Outcome::Ok), "{}", newest_text(&app));
    }

    #[test]
    fn the_results_tabs_keep_room_when_the_window_is_short_and_the_command_panel_tall() {
        for (screen_h, panel) in [
            (360.0, 400.0),
            (420.0, 260.0),
            (520.0, 400.0),
            (700.0, 600.0),
            (700.0, COMMAND_PANE_MIN_HEIGHT),
        ] {
            let ctx = egui::Context::default();
            let mut app = App::new(&ctx);
            let mut shapes = Vec::new();
            for _ in 0..3 {
                let state = egui::containers::panel::PanelState {
                    rect: egui::Rect::from_min_size(
                        egui::pos2(0.0, screen_h - panel),
                        egui::vec2(900.0, panel),
                    ),
                };
                ctx.data_mut(|d| d.insert_persisted(egui::Id::new("command"), state));
                let screen =
                    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, screen_h));
                let out = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| app.ui(ctx),
                );
                shapes = out.shapes;
            }
            let label = |what: &str| {
                shapes.iter().find_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) if t.galley.text() == what => Some(t.pos),
                    _ => None,
                })
            };
            let (Some(results), Some(command)) = (label("Results"), label("Command")) else {
                panic!("Results or Command not drawn: window {screen_h}, panel {panel}");
            };
            // the Results area (its tabs and some lines) is above the Command panel
            assert!(
                command.y - results.y >= 80.0,
                "window {screen_h}, panel {panel}: Results at {}, Command at {}",
                results.y,
                command.y
            );
        }
    }
    #[test]
    fn run_and_stop_stay_inside_the_window_at_every_panel_height() {
        for stata in [false, true] {
            for (w, panel) in [
                (1000.0, COMMAND_PANE_MIN_HEIGHT),
                (1000.0, 260.0),
                (520.0, 160.0),
            ] {
                let ctx = egui::Context::default();
                let mut app = App::new(&ctx);
                if stata {
                    app.set_stata_mode(&ctx, true);
                }
                app.perform(
                    &ctx,
                    Action::SetCommand("a <- 1\nb <- 2\nc <- 3\nd <- 4".into()),
                );
                let screen_h = 700.0;
                let mut shapes = Vec::new();
                for _ in 0..3 {
                    let state = egui::containers::panel::PanelState {
                        rect: egui::Rect::from_min_size(
                            egui::pos2(0.0, screen_h - panel),
                            egui::vec2(w, panel),
                        ),
                    };
                    ctx.data_mut(|d| d.insert_persisted(egui::Id::new("command"), state));
                    let screen =
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, screen_h));
                    let out = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ctx| app.ui(ctx),
                    );
                    shapes = out.shapes;
                }
                // Run and Stop are drawn inside the window (the box leaves them room,
                // not pushing them past its edge), one over the other, above the status bar
                let label = |what: &str| {
                    shapes.iter().find_map(|s| match &s.shape {
                        egui::epaint::Shape::Text(t) if t.galley.text() == what => Some(t.pos),
                        _ => None,
                    })
                };
                let (Some(run), Some(stop)) = (label("Run"), label("Stop")) else {
                    panic!("Run and Stop are not drawn: stata {stata}, width {w}, panel {panel}");
                };
                let at = format!("stata {stata}, width {w}, panel {panel}: {run:?} {stop:?}");
                assert!(run.x + 30.0 <= w && stop.x + 30.0 <= w, "{at}");
                assert!(stop.y > run.y && stop.y + 14.0 <= screen_h - 24.0, "{at}");
            }
        }
    }

    #[test]
    fn runs_the_current_line_without_a_selection() {
        let text = "a <- 1\nb <- 2\nc <- 3";
        assert_eq!(selection_or_line(text, 0, 0), Some("a <- 1".into()));
        assert_eq!(selection_or_line(text, 9, 9), Some("b <- 2".into()));
        assert_eq!(selection_or_line(text, 20, 20), Some("c <- 3".into()));
    }

    #[test]
    fn blank_lines_and_empty_text_run_nothing() {
        assert_eq!(selection_or_line("a\n\nb", 2, 2), None);
        assert_eq!(selection_or_line("", 0, 0), None);
    }

    /// At 820 points wide the tagline pushed Reports, Packages, Session and Help off the
    /// bar, and at 1024 the R version sat on top of Help: the tagline is no longer drawn (SW20).
    #[test]
    fn every_menu_stays_on_the_bar_in_a_narrow_window() {
        for width in [820.0, 1024.0, 1240.0] {
            let ctx = egui::Context::default();
            let mut app = App::new(&ctx);
            let mut shapes = Vec::new();
            for _ in 0..3 {
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 640.0));
                let out = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| app.ui(ctx),
                );
                shapes = out.shapes;
            }
            let text = |what: &str| {
                shapes.iter().find_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) if t.galley.text() == what => {
                        Some(t.visual_bounding_rect())
                    }
                    _ => None,
                })
            };
            let Some(help) = text("Help") else {
                panic!("the Help menu is not drawn at {width} points wide");
            };
            assert!(
                help.right() <= width - 60.0,
                "at {width} points wide the Help menu ends at {}, leaving no room for the R version",
                help.right()
            );
            assert!(
                text("Menu-driven like Stata, accepts Stata syntax and files, but fully powered by R.")
                    .is_none(),
                "the tagline is never drawn, but it is at {width} points wide"
            );
        }
    }

    #[test]
    fn multibyte_text_is_cut_by_characters() {
        let text = "é <- 1\nü <- 2";
        assert_eq!(selection_or_line(text, 7, 13), Some("ü <- 2".into()));
    }

    /// Runs frames until `done` or a minute has passed.
    fn frames_until(app: &mut App, ctx: &egui::Context, done: impl Fn(&App) -> bool) -> bool {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0));
        let started = rcraft_core::platform::Instant::now();
        while started.elapsed() < Duration::from_secs(60) {
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(started.elapsed().as_secs_f64()),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| app.ui(ctx));
            if done(app) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn an_import_switches_to_the_new_data_frame_and_a_failed_one_does_not() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let menu = || Source::Menu("File > Use my file".into());
        app.perform(
            &ctx,
            Action::Submit(menu(), "imported <- data.frame(a = 1:3)".into()),
        );
        app.perform(&ctx, Action::ShowWhenListed("imported".into()));
        assert!(frames_until(&mut app, &ctx, |a| {
            a.dataset.as_deref() == Some("imported")
                && a.engine().is_some_and(|e| e.table("imported").is_some())
        }));
        assert_eq!(app.view, View::Data);
        assert_eq!(app.show_when_listed, None);

        // a failing import: the wish is dropped and Results is shown
        app.perform(
            &ctx,
            Action::Submit(menu(), "broken <- read.table(\"no/such/file.csv\")".into()),
        );
        app.perform(&ctx, Action::ShowWhenListed("broken".into()));
        assert!(frames_until(&mut app, &ctx, |a| a
            .show_when_listed
            .is_none()
            && a.is_settled()));
        assert_eq!(app.view, View::Results);
        assert_eq!(app.dataset.as_deref(), Some("imported"));
    }

    #[test]
    fn the_objects_tab_lists_everything_and_the_tab_and_filter_are_remembered() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                "frame1 <- data.frame(a = 1:3); answer <- 42".into(),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| {
            a.engine()
                .is_some_and(|e| e.workspace().iter().any(|w| w.name == "answer"))
        }));
        let items = app
            .engine()
            .map(|e| e.workspace().to_vec())
            .unwrap_or_default();
        let frame = items.iter().find(|w| w.name == "frame1");
        let other = items.iter().find(|w| w.name == "answer");
        assert_eq!(frame.and_then(|w| w.dims), Some((3, 1)));
        assert!(other.is_some_and(|w| !w.is_data_frame()));

        assert_eq!(app.side_tab, SideTab::Variables);
        app.perform(&ctx, Action::SetSideTab(SideTab::Objects));
        app.perform(&ctx, Action::SetTypeFilter(TypeFilter::Factors));
        assert_eq!(app.side_tab, SideTab::Objects);
        assert_eq!(app.type_filter, TypeFilter::Factors);
    }

    #[test]
    fn a_plugin_entry_needs_a_data_frame_only_when_it_uses_one() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        let plugin = |text: &str| Arc::new(PluginSpec::parse("t.toml", text).expect("valid"));
        let with_data = plugin(
            "menu = \"Statistics > Tools > Spread\"\ncode = \"mad({x})\"\n\
             [[widget]]\nkind = \"variable\"\nname = \"x\"\n",
        );
        app.perform(&ctx, Action::OpenPlugin(with_data));
        assert!(!app.spec_dialog.is_open());
        assert_eq!(
            app.message.as_deref(),
            Some("Spread: open a data frame first.")
        );
        let free = plugin("menu = \"Packages > Tools > Info\"\ncode = \"sessionInfo()\"\n");
        app.perform(&ctx, Action::OpenPlugin(free));
        assert!(app.spec_dialog.is_open());
        assert_eq!(
            app.spec_dialog.code(),
            Some(Ok("sessionInfo()".to_string()))
        );
    }

    #[test]
    fn a_data_dialog_needs_a_data_frame_and_runs_its_code_as_a_menu_command() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        // nothing shown yet: the dialog does not open
        assert!(app.open_dialog(&ctx, "Sort rows", &[]).is_err());
        assert!(app.open_dialog(&ctx, "No such dialog", &[]).is_err());

        app.perform(
            &ctx,
            Action::Submit(Source::Typed, "d <- data.frame(x = c(3, 1, 2))".into()),
        );
        assert!(frames_until(&mut app, &ctx, |a| {
            a.dataset.as_deref() == Some("d") && a.engine().is_some_and(|e| e.table("d").is_some())
        }));
        let set = [
            ("by1".to_string(), "x".to_string()),
            ("result".to_string(), "sorted".to_string()),
        ];
        assert!(app.open_dialog(&ctx, "sort ROWS", &set).is_ok());
        assert_eq!(app.spec_dialog.dataset(), Some("d"));

        // what Run hands over, done the way the window does it
        let code = app.spec_dialog.code();
        assert_eq!(
            code,
            Some(Ok(
                "sorted <- d[order(d[[\"x\"]]), , drop = FALSE]".to_string()
            ))
        );
        let code = code.and_then(Result::ok);
        app.perform(
            &ctx,
            Action::Submit(
                Source::Menu("Data > Sort rows".into()),
                code.unwrap_or_default(),
            ),
        );
        app.perform(&ctx, Action::ShowWhenListed("sorted".into()));
        assert!(frames_until(&mut app, &ctx, |a| {
            a.dataset.as_deref() == Some("sorted")
                && a.engine().is_some_and(|e| e.table("sorted").is_some())
        }));
        let last = app
            .engine()
            .and_then(|e| e.history().entries().last().cloned());
        assert_eq!(
            last.map(|h| h.source),
            Some(Source::Menu("Data > Sort rows".into()))
        );
    }

    #[test]
    fn a_statistics_dialog_takes_several_variables_and_prints_in_results() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                "d <- data.frame(x = c(1, 2, 3, 4), y = c(2, 4, 5, 9))".into(),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| {
            a.dataset.as_deref() == Some("d") && a.engine().is_some_and(|e| e.table("d").is_some())
        }));
        // several variables are set as one comma-separated list
        let set = [("vars".to_string(), "x, y".to_string())];
        assert!(app.open_dialog(&ctx, "correlation", &set).is_ok());
        let code = app.spec_dialog.code().and_then(Result::ok);
        let code = code.unwrap_or_default();
        assert!(code.ends_with("d[c(\"x\", \"y\")], \"pearson\")"), "{code}");
        app.perform(
            &ctx,
            Action::Submit(
                Source::Menu("Statistics > Descriptives > Correlation".into()),
                code,
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let printed = app.engine().map(|e| {
            e.results()
                .blocks()
                .iter()
                .flat_map(|b| b.items.iter())
                .filter_map(|i| match i {
                    Item::Text { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect::<String>()
        });
        assert!(
            printed.is_some_and(|t| t.contains("Correlations") && t.contains("0.9")),
            "the table is in Results"
        );
        let last = app
            .engine()
            .and_then(|e| e.history().entries().last().cloned());
        assert_eq!(
            last.map(|h| h.source),
            Some(Source::Menu(
                "Statistics > Descriptives > Correlation".into()
            ))
        );
    }

    #[test]
    fn a_new_plot_opens_the_graph_tab_and_keeps_following_the_newest() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        assert_eq!(app.view, View::Results);
        app.perform(&ctx, Action::Submit(Source::Typed, "plot(1:5)".into()));
        assert!(frames_until(&mut app, &ctx, |a| a.view == View::Graph));
        let count = |a: &App| a.engine().map_or(0, |e| crate::graph_view::plots(e).len());
        assert_eq!(count(&app), 1);
        assert_eq!(app.graph.shown(), None, "the newest is followed");
        // the user goes back to Results; a command that draws nothing leaves them there
        app.perform(&ctx, Action::SetView(View::Results));
        app.perform(&ctx, Action::Submit(Source::Typed, "x <- 1".into()));
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        assert_eq!(app.view, View::Results);
        // the next plot brings the Graph tab back, with the added line in a new snapshot
        app.perform(&ctx, Action::Submit(Source::Typed, "abline(h = 3)".into()));
        assert!(frames_until(&mut app, &ctx, |a| a.view == View::Graph));
        assert_eq!(count(&app), 2);
    }

    #[test]
    fn export_plot_opens_without_a_data_frame_on_the_plot_shown() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        // no data frame is open, and a plot is all the dialog needs
        app.perform(&ctx, Action::Submit(Source::Typed, "plot(1:5)".into()));
        assert!(frames_until(&mut app, &ctx, |a| a.view == View::Graph));
        let name = app
            .engine()
            .and_then(|e| crate::graph_view::plots(e).pop())
            .and_then(|p| p.path.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        assert!(name.ends_with(".png"), "{name}");
        app.perform(&ctx, Action::OpenPlotExport(name.clone()));
        assert_eq!(app.spec_dialog.dataset(), Some("(plot)"));
        app.spec_dialog.set_text("file", "out/p.svg");
        app.spec_dialog.set_text("format", "svg");
        let code = app
            .spec_dialog
            .code()
            .and_then(Result::ok)
            .unwrap_or_default();
        assert!(code.contains(&format!("plots[[\"{name}\"]]")), "{code}");
        assert!(code.contains("grDevices::svg(\"out/p.svg\""), "{code}");
        // the scripted route opens the same dialog, on the newest plot
        assert!(app.open_dialog(&ctx, "Export plot", &[]).is_ok());
        assert_eq!(app.spec_dialog.dataset(), Some("(plot)"));
    }

    #[test]
    fn the_objects_menu_renames_and_removes_any_object() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                "frame1 <- data.frame(a = 1:3); answer <- 42".into(),
            ),
        );
        let listed = |a: &App, name: &str| {
            a.engine()
                .is_some_and(|e| e.workspace().iter().any(|w| w.name == name))
        };
        assert!(frames_until(&mut app, &ctx, |a| listed(a, "answer")
            && a.dataset.as_deref() == Some("frame1")));

        // rename a plain object: the data frame shown stays shown
        let rename = &rcraft_catalog::data::RENAME_OBJECT;
        app.perform(&ctx, Action::OpenObjectSpec(rename, "answer".into()));
        assert_eq!(app.spec_dialog.dataset(), Some("answer"));
        app.spec_dialog.set_text("result", "reply");
        let code = app.spec_dialog.code().and_then(Result::ok);
        assert!(code
            .as_deref()
            .is_some_and(|c| c.contains("reply <- answer")));
        app.perform(
            &ctx,
            Action::Submit(Source::Menu(rename.menu.into()), code.unwrap_or_default()),
        );
        assert!(frames_until(&mut app, &ctx, |a| listed(a, "reply")
            && !listed(a, "answer")
            && a.is_settled()));
        assert_eq!(app.dataset.as_deref(), Some("frame1"));
        assert_eq!(app.show_when_listed, None);

        // remove the data frame that is shown: the window lets go of it
        let remove = &rcraft_catalog::data::REMOVE_OBJECT;
        app.perform(&ctx, Action::OpenObjectSpec(remove, "frame1".into()));
        let code = app.spec_dialog.code().and_then(Result::ok);
        assert_eq!(code.as_deref(), Some("rm(frame1)"));
        app.perform(
            &ctx,
            Action::Submit(Source::Menu(remove.menu.into()), code.unwrap_or_default()),
        );
        assert!(frames_until(&mut app, &ctx, |a| !listed(a, "frame1")
            && a.dataset.is_none()
            && a.is_settled()));
    }

    #[test]
    fn data_frames_open_as_tabs_and_closing_one_picks_a_neighbour() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        for name in ["a", "b", "c"] {
            app.perform(&ctx, Action::SelectDataset(Some(name.into())));
            app.track_open_frames();
        }
        assert_eq!(app.open_frames, ["a", "b", "c"]);
        assert_eq!(app.dataset.as_deref(), Some("c"));
        // going back to one already open adds nothing
        app.perform(&ctx, Action::SelectDataset(Some("a".into())));
        app.track_open_frames();
        assert_eq!(app.open_frames.len(), 3);
        // closing a tab that is not shown leaves the one shown
        app.perform(&ctx, Action::CloseFrame("c".into()));
        assert_eq!(app.open_frames, ["a", "b"]);
        assert_eq!(app.dataset.as_deref(), Some("a"));
        // closing the one shown goes to its neighbour on the left, else the first
        app.perform(&ctx, Action::SelectDataset(Some("b".into())));
        app.perform(&ctx, Action::CloseFrame("b".into()));
        assert_eq!(app.dataset.as_deref(), Some("a"));
        app.perform(&ctx, Action::CloseFrame("a".into()));
        assert_eq!(app.dataset, None);
        assert!(app.open_frames.is_empty());
        // closing one that is not there is harmless
        app.perform(&ctx, Action::CloseFrame("zzz".into()));
    }

    #[test]
    fn a_tab_whose_data_frame_is_gone_from_r_is_dropped() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start here");
            return;
        }
        app.submit_typed("one <- data.frame(x = 1); two <- data.frame(y = 2)");
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()
            && a.engine().is_some_and(|e| e.workspace().len() == 2)));
        for name in ["one", "two"] {
            app.perform(&ctx, Action::SelectDataset(Some(name.into())));
            app.track_open_frames();
        }
        assert_eq!(app.open_frames, ["one", "two"]);
        app.submit_typed("rm(one)");
        assert!(frames_until(&mut app, &ctx, |a| a.open_frames == ["two"]));
    }

    /// The names of the objects in the live session's workspace.
    fn object_names(app: &App) -> Vec<String> {
        app.engine()
            .map(|e| e.workspace().iter().map(|w| w.name.clone()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn sessions_are_separate_keep_their_own_state_and_a_parked_one_goes_on_working() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start here");
            return;
        }
        app.submit_typed("first <- data.frame(a = 1)");
        assert!(frames_until(&mut app, &ctx, |a| {
            a.is_settled() && object_names(a) == ["first"]
        }));
        app.command = "typed in the first".into();
        app.script = "# the first script".into();

        // a second session starts empty, with nothing of the first one's
        app.perform(&ctx, Action::NewSession);
        assert_eq!(app.sessions.len(), 2);
        assert_eq!(app.active, 1);
        assert_eq!(app.session_name, "R 2");
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        assert!(app.is_ready(), "the second R did not start");
        assert!(object_names(&app).is_empty(), "{:?}", object_names(&app));
        assert_eq!(app.command, "");
        assert_ne!(app.script, "# the first script");

        // a slow command in the second session, then back to the first
        app.submit_typed("second <- data.frame(b = 2); Sys.sleep(1.5); done <- TRUE");
        app.perform(&ctx, Action::SwitchSession(0));
        assert_eq!(app.session_name, "R 1");
        assert_eq!(app.command, "typed in the first");
        assert_eq!(app.script, "# the first script");
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        assert_eq!(object_names(&app), ["first"]);

        // the second session carried on while it was parked
        app.perform(&ctx, Action::SwitchSession(1));
        assert!(frames_until(&mut app, &ctx, |a| {
            a.is_settled() && object_names(a) == ["done", "second"]
        }));

        // ending the shown session goes back to the other one
        app.close_session(1);
        assert_eq!(app.sessions.len(), 1);
        assert_eq!(app.session_name, "R 1");
        assert_eq!(app.active, 0);
        assert!(frames_until(&mut app, &ctx, |a| {
            a.is_settled() && object_names(a) == ["first"]
        }));

        // the only session cannot be closed
        app.close_session(0);
        assert_eq!(app.sessions.len(), 1);
        assert!(app.is_ready());
    }

    #[test]
    fn a_new_session_starts_where_the_shown_one_is_and_closing_an_earlier_one_keeps_the_shown() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start here");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rcraft-sessions-{}", std::process::id()));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        assert!(std::fs::write(dir.join("marker.txt"), "x").is_ok());
        let in_dir = |a: &App| {
            a.engine()
                .and_then(|e| e.working_dir())
                .is_some_and(|w| std::path::Path::new(w).join("marker.txt").exists())
        };
        app.perform(&ctx, Action::SetFolder(dir.clone()));
        assert!(frames_until(&mut app, &ctx, in_dir));
        app.perform(&ctx, Action::NewSession);
        app.perform(&ctx, Action::NewSession);
        assert_eq!(app.sessions.len(), 3);
        assert_eq!(app.session_name, "R 3");
        // the new sessions started in the folder the one they were made from is in
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled() && in_dir(a)));
        let labels = app.session_labels();
        assert_eq!(labels.len(), 3);
        assert!(
            labels.get(2).is_some_and(|l| l.starts_with("R 3")),
            "{labels:?}"
        );
        assert!(
            labels.get(2).is_some_and(|l| l.contains("rcraft-sessions")),
            "{labels:?}"
        );
        // close the first while the third is shown: the third stays shown
        app.close_session(0);
        assert_eq!(app.sessions.len(), 2);
        assert_eq!(app.active, 1);
        assert_eq!(app.session_name, "R 3");
        app.perform(&ctx, Action::SwitchSession(0));
        assert_eq!(app.session_name, "R 2");
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled() && in_dir(a)));
        // renaming: the label follows; blank keeps the name; long names are cut
        app.rename_session("  Survey\nanalysis ");
        assert_eq!(app.session_name, "Survey analysis");
        app.rename_session("   ");
        assert_eq!(app.session_name, "Survey analysis");
        app.rename_session(&"x".repeat(80));
        assert_eq!(app.session_name.chars().count(), 30);
        app.perform(&ctx, Action::AskRenameSession);
        assert_eq!(app.renaming.as_deref(), Some(app.session_name.as_str()));
        app.renaming = None;
        app.rename_session("R 2");
        // requests out of range do nothing
        app.perform(&ctx, Action::SwitchSession(9));
        app.close_session(9);
        assert_eq!(app.sessions.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn choosing_a_working_folder_moves_r_and_a_restart_keeps_it() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start here");
            return;
        }
        assert!(frames_until(&mut app, &ctx, |a| a
            .engine()
            .is_some_and(|e| e.working_dir().is_some())));
        let dir = std::env::temp_dir().join(format!("rcraft-app-folder-{}", std::process::id()));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        assert!(std::fs::write(dir.join("marker.txt"), "x").is_ok());
        let in_dir = |a: &App| {
            a.engine()
                .and_then(|e| e.working_dir())
                .is_some_and(|w| std::path::Path::new(w).join("marker.txt").exists())
        };
        app.perform(&ctx, Action::SetFolder(dir.clone()));
        assert!(frames_until(&mut app, &ctx, in_dir), "R did not move");
        // a restarted R begins in the folder chosen, not where the program started
        app.perform(&ctx, Action::Restart);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        assert!(
            frames_until(&mut app, &ctx, in_dir),
            "the restart went elsewhere"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_dialogs_help_page_opens_in_the_help_window() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(app.show_dialog_help("no such dialog").is_err());
        assert!(!app.help_window.open);
        for name in ["Join", "Linear model", "Use my file", "Packages"] {
            assert!(app.show_dialog_help(name).is_ok(), "{name}");
            assert!(app.help_window.open);
        }
        // it stays up through frames, with no R needed for these pages
        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| app.ui(ctx));
        }
        assert!(app.help_window.open);
    }

    #[test]
    fn the_packages_window_opens_on_a_tab_and_rejects_an_unknown_one() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(app
            .show_packages("nonsense", "", None, false, None)
            .is_err());
        assert!(!app.packages_window.open);
        assert!(app
            .show_packages("find", "robust", Some("sandwich"), false, None)
            .is_ok());
        assert!(app.packages_window.open);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        // the window stays up through frames, over the made-up list, with no network
        assert!(app.packages_window.open);
        assert!(!app.package_index.is_busy());
    }

    #[test]
    fn the_installed_tab_lists_what_r_has() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        assert!(app
            .show_packages("installed", "", None, false, None)
            .is_ok());
        assert!(frames_until(&mut app, &ctx, |a| a
            .packages_window
            .installed_names()
            .iter()
            .any(|n| n == "stats")));
    }

    /// The text of the newest Results block.
    fn newest_text(app: &App) -> String {
        let Some(engine) = app.engine() else {
            return String::new();
        };
        let mut out = String::new();
        if let Some(block) = engine.results().blocks().last() {
            for item in &block.items {
                if let Item::Text { text, .. } = item {
                    out.push_str(text);
                }
            }
        }
        out
    }

    fn app_with_sample_index(ctx: &egui::Context) -> App {
        let mut app = App::new(ctx);
        app.package_index = PackageIndexService::in_memory(rcraft_rpkg::index::sample());
        app
    }

    #[test]
    fn rc_search_and_describe_answer_in_results_without_r_running_them() {
        let ctx = egui::Context::default();
        let mut app = app_with_sample_index(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.submit_typed("rc search robust");
        let text = newest_text(&app);
        assert!(text.contains("sandwich"), "{text}");
        assert!(text.contains("rc describe NAME"), "{text}");
        app.submit_typed("rc describe fixest");
        let text = newest_text(&app);
        assert!(text.starts_with("fixest 0.12.1"), "{text}");
        assert!(text.contains("Imports: Rcpp (>= 1.0)"), "{text}");
        // a name that differs only in case is suggested
        app.submit_typed("rc describe FIXEST");
        assert!(newest_text(&app).contains("Did you mean \"fixest\""));
        // they are in the history and the log, and a comment in the script
        let e = app.engine();
        let history: Vec<&str> = e
            .map(|e| {
                e.history()
                    .entries()
                    .iter()
                    .map(|h| h.code.as_str())
                    .collect()
            })
            .unwrap_or_default();
        assert!(history.contains(&"rc search robust"), "{history:?}");
        let script = e.map(|e| e.script_text()).unwrap_or_default();
        assert!(script.contains("# rc search robust"), "{script}");
        assert!(!script.contains("\nrc search"), "{script}");
    }

    #[test]
    fn a_wrong_rc_line_says_what_is_wrong_and_other_lines_go_to_r() {
        let ctx = egui::Context::default();
        let mut app = app_with_sample_index(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.submit_typed("rc install");
        assert!(newest_text(&app).contains("needs a package name"));
        app.submit_typed("rc help");
        assert!(newest_text(&app).contains("rc install PACKAGE"));
        // R code that begins with rc is R
        app.submit_typed("rc <- 41 + 1");
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        app.submit_typed("cat(rc)");
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        assert_eq!(newest_text(&app).trim(), "42");
    }

    #[test]
    fn rc_install_opens_the_list_to_say_yes_to_and_runs_nothing() {
        let ctx = egui::Context::default();
        let mut app = app_with_sample_index(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let before = app.engine().map(|e| e.history().len()).unwrap_or(0);
        app.submit_typed("rc install fixest");
        assert!(app.packages_window.open);
        // once R has listed its packages the list is there, waiting
        assert!(frames_until(&mut app, &ctx, |a| a
            .packages_window
            .has_confirmation()));
        let after = app.engine().map(|e| e.history().len()).unwrap_or(0);
        assert_eq!(after, before + 1, "only the typed line was recorded");
        let code = app.packages_window.confirmation_code().unwrap_or_default();
        assert!(code.contains("install.packages(\"fixest\""), "{code}");
    }

    #[test]
    fn ssc_install_offers_the_r_package_of_that_name_or_says_there_is_none() {
        let ctx = egui::Context::default();
        let mut app = app_with_sample_index(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(&ctx, Action::SetStataMode(true));
        // an R package of that name: the list to say yes to, nothing installed
        app.perform(
            &ctx,
            Action::SubmitStata(Source::Typed, "ssc install fixest".into()),
        );
        assert!(app.packages_window.open);
        assert!(frames_until(&mut app, &ctx, |a| a
            .packages_window
            .has_confirmation()));
        let code = app.packages_window.confirmation_code().unwrap_or_default();
        assert!(code.contains("install.packages(\"fixest\""), "{code}");
        // none: said so in Results
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        app.perform(
            &ctx,
            Action::SubmitStata(Source::Typed, "ssc install estout".into()),
        );
        let said = app
            .engine()
            .and_then(|e| e.results().blocks().last().cloned())
            .map(|b| {
                b.items
                    .iter()
                    .map(|i| match i {
                        Item::Text { text, .. } => text.clone(),
                        Item::Error { message, .. } => message.clone(),
                        _ => String::new(),
                    })
                    .collect::<String>()
            })
            .unwrap_or_default();
        assert!(said.contains("No R package called estout"), "{said}");
    }

    #[test]
    fn stata_mode_runs_each_line_after_the_ones_before() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rcraft-stata-mode-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir
            .join("cars.dta")
            .display()
            .to_string()
            .replace('\\', "/");
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                format!(
                    "stopifnot(requireNamespace(\"haven\", quietly = TRUE), requireNamespace(\"dplyr\", quietly = TRUE)); \
                     haven::write_dta(data.frame(x = c(1, 2, 3), y = c(2, 4, 7)), \"{file}\")"
                ),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let made = app
            .engine()
            .and_then(|e| e.history().entries().last().and_then(|h| h.outcome));
        if made != Some(Outcome::Ok) {
            eprintln!("skipped: haven and dplyr are needed");
            return;
        }
        // the switch: an untouched script starts over as Stata
        app.perform(&ctx, Action::SetStataMode(true));
        assert!(app.stata.on);
        assert_eq!(app.script, stata_mode::SCRIPT_START);
        let run = |app: &mut App, line: &str| {
            app.perform(&ctx, Action::SubmitStata(Source::Typed, line.to_string()));
            assert!(frames_until(app, &ctx, |a| a.is_settled()), "{line}");
        };
        run(&mut app, &format!("use \"{file}\""));
        // the data the Stata works on is shown
        assert!(frames_until(&mut app, &ctx, |a| a.dataset.as_deref() == Some("cars")));
        run(&mut app, "summarize y");
        run(&mut app, "display r(mean)");
        assert!(
            newest_text(&app).contains("4.3333333"),
            "{}",
            newest_text(&app)
        );
        // the helpers went to R once, with the line that needed them, and fold in Results
        let codes: Vec<String> = app
            .engine()
            .map(|e| {
                e.history()
                    .entries()
                    .iter()
                    .map(|h| h.code.clone())
                    .collect()
            })
            .unwrap_or_default();
        let summarize = codes
            .iter()
            .find(|c| c.contains("# Stata: summarize y"))
            .cloned()
            .unwrap_or_default();
        assert!(
            summarize.contains("stata_summarize <- function"),
            "{summarize}"
        );
        assert!(
            stata_mode::shown_lines(&summarize).len() < 6,
            "{:?}",
            stata_mode::shown_lines(&summarize)
        );
        let display = codes
            .iter()
            .find(|c| c.contains("# Stata: display r(mean)"))
            .cloned()
            .unwrap_or_default();
        // what came before (stata_fmt came with summarize's table) does not come again
        assert!(!display.contains("<- function"), "{display}");
        // a line that cannot be translated says why and leaves the session as it was
        run(&mut app, "xtlogit y x");
        assert!(
            codes_last(&app).contains("not translated"),
            "{}",
            codes_last(&app)
        );
        // Page Up brings back the Stata typed
        assert_eq!(app.stata.previous().as_deref(), Some("xtlogit y x"));
        // Tab from the data's variables
        let vars: Vec<String> = app
            .engine()
            .and_then(|e| e.table("cars"))
            .map(|t| t.columns.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default();
        assert_eq!(
            app.stata.complete("regress y if x", &vars, None),
            Some(("regress y if x".to_string(), Vec::new()))
        );
        // a restart forgets what the translator followed; switching off restores R's script
        app.perform(&ctx, Action::Restart);
        assert_eq!(app.stata.live.data(), None);
        app.perform(&ctx, Action::SetStataMode(false));
        assert_eq!(app.script, SCRIPT_START);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SW1: data opened outside Stata (File > Use my file, R code, picking a
    /// data frame) is the data a Stata line works on.
    #[test]
    fn stata_mode_works_on_data_opened_outside_stata() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        // the frame as "Use my file" leaves it: made in R, no Stata line
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                "outside <- data.frame(x = c(1, 2, 3), y = c(2, 4, 7)); other <- data.frame(q = c(10, 20))"
                    .into(),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        app.perform(&ctx, Action::SelectDataset(Some("outside".into())));
        app.perform(&ctx, Action::SetStataMode(true));
        let run = |app: &mut App, line: &str| {
            app.perform(&ctx, Action::SubmitStata(Source::Typed, line.to_string()));
            assert!(frames_until(app, &ctx, |a| a.is_settled()), "{line}");
        };
        run(&mut app, "summarize y");
        run(&mut app, "display r(mean)");
        assert!(
            newest_text(&app).contains("4.3333333"),
            "{}",
            newest_text(&app)
        );
        // describe sees the variables
        run(&mut app, "describe");
        assert!(newest_text(&app).contains("y"), "{}", newest_text(&app));
        // picking another data frame afterwards moves Stata to it
        app.perform(&ctx, Action::SelectDataset(Some("other".into())));
        run(&mut app, "summarize q");
        run(&mut app, "display r(mean)");
        assert!(newest_text(&app).contains("15"), "{}", newest_text(&app));
    }

    #[test]
    fn stata_mode_says_why_and_keeps_the_model_when_a_line_fails() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rcraft-stata-sw3-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir
            .join("cars.dta")
            .display()
            .to_string()
            .replace('\\', "/");
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                format!(
                    "stopifnot(requireNamespace(\"haven\", quietly = TRUE), requireNamespace(\"dplyr\", quietly = TRUE)); \
                     haven::write_dta(data.frame(x = c(1, 2, 3, 5), z = c(2, 1, 4, 3), y = c(2, 4, 7, 8)), \"{file}\")"
                ),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let made = app
            .engine()
            .and_then(|e| e.history().entries().last().and_then(|h| h.outcome));
        if made != Some(Outcome::Ok) {
            eprintln!("skipped: haven and dplyr are needed");
            return;
        }
        app.perform(&ctx, Action::SetStataMode(true));
        // everything the newest block printed or said, and how it ended
        let run = |app: &mut App, line: &str| -> (String, Option<Outcome>) {
            app.perform(&ctx, Action::SubmitStata(Source::Typed, line.to_string()));
            assert!(frames_until(app, &ctx, |a| a.is_settled()), "{line}");
            let mut out = String::new();
            let mut outcome = None;
            if let Some(block) = app.engine().and_then(|e| e.results().blocks().last()) {
                outcome = block.outcome;
                for item in &block.items {
                    match item {
                        Item::Text { text, .. } => out.push_str(text),
                        Item::Warning(m) => out.push_str(&format!("Warning: {m}\n")),
                        Item::Error { message, .. } => out.push_str(&format!("Error: {message}\n")),
                        _ => {}
                    }
                }
            }
            (out, outcome)
        };
        run(&mut app, &format!("use \"{file}\""));
        let (_, o) = run(&mut app, "regress y x z");
        assert_eq!(o, Some(Outcome::Ok));
        // a variable the data lack: Stata's r(111), and the model before stays
        let (text, o) = run(&mut app, "regress y nosuchvar");
        assert_ne!(o, Some(Outcome::Ok), "{text}");
        assert!(text.contains("variable nosuchvar not found"), "{text}");
        assert!(!text.contains("object 'nosuchvar'"), "{text}");
        let (text, o) = run(&mut app, "predict p");
        assert_eq!(o, Some(Outcome::Ok), "{text}");
        assert!(!text.contains("stata_estimates"), "{text}");
        let (text, _) = run(&mut app, "tabulate nosuchvar");
        assert!(text.contains("variable nosuchvar not found"), "{text}");
        // list leaves no warning about its separator column
        let (text, o) = run(&mut app, "list x in 1/2");
        assert_eq!(o, Some(Outcome::Ok), "{text}");
        assert!(!text.contains("stata_sep_"), "{text}");
        // a line that is not translated shows its reason in Results
        let (text, _) = run(&mut app, "sysuse auto");
        assert!(text.contains("Stata's example datasets"), "{text}");
        assert!(text.contains("File > Use my file"), "{text}");
        let (text, _) = run(&mut app, "summary x");
        assert!(text.contains("summary is not a Stata command"), "{text}");
        assert!(text.contains("did you mean summarize?"), "{text}");
        // help <command> opens the guide's page and sends R nothing
        app.perform(
            &ctx,
            Action::SubmitStata(Source::Typed, "help summarize".into()),
        );
        assert!(app.help_window.open);
        assert_eq!(app.help_window.shown_stata(), Some("summarize"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_note_opens_the_differences_guide_on_its_command() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        app.perform(&ctx, Action::OpenStataGuide("qui: reg y x".into()));
        assert!(app.help_window.open);
        assert_eq!(app.help_window.shown_stata(), Some("regress"));
        app.perform(&ctx, Action::OpenStataGuide("tab2 g h".into()));
        assert_eq!(app.help_window.shown_stata(), Some("tabulate"));
        // a command with no page of its own: the page on what differs everywhere
        app.perform(&ctx, Action::OpenStataGuide("xtlogit y x".into()));
        assert_eq!(app.help_window.shown_stata(), Some("general"));
    }

    fn codes_last(app: &App) -> String {
        app.engine()
            .and_then(|e| e.history().entries().last().map(|h| h.code.clone()))
            .unwrap_or_default()
    }

    #[test]
    fn the_line_splits_at_the_cursor_in_characters() {
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(split_at_char("mean(é)", 6), s("mean(é", ")"));
        assert_eq!(split_at_char("abc", 0), s("", "abc"));
        assert_eq!(split_at_char("abc", 99), s("abc", ""));
        assert_eq!(split_at_char("", 0), s("", ""));
    }

    /// Starts `code` and gives its command, without waiting for it.
    fn submit_now(app: &mut App, code: &str) -> CommandId {
        match &mut app.engine {
            EngineState::Ready(e) => e.submit(Source::Typed, code).unwrap_or_default(),
            _ => 0,
        }
    }

    #[test]
    fn a_missing_package_is_offered_and_the_command_runs_again_after() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let submit = |app: &mut App, code: &str| {
            app.perform(&ctx, Action::Submit(Source::Typed, code.into()));
            assert!(frames_until(app, &ctx, |a| a.is_settled()), "{code}");
        };
        let last_block = |app: &App| {
            app.engine()
                .and_then(|e| e.results().blocks().last().cloned())
                .map(|b| b.items)
                .unwrap_or_default()
        };
        // library(), pkg::f() and require() all say which package
        for code in ["library(zzpkgq)", "zzpkgq::f()", "require(zzpkgq)"] {
            submit(&mut app, code);
            assert_eq!(
                needed_package(&last_block(&app)),
                Some(("zzpkgq".to_string(), Need::Missing)),
                "{code}: {:?}",
                last_block(&app)
            );
        }
        submit(&mut app, "stop('nothing to do with packages')");
        assert_eq!(needed_package(&last_block(&app)), None);

        // the offer's install code is R that parses
        let code = offer_install_code("zzpkgq", Some("C:/lib"));
        submit(
            &mut app,
            &format!(
                "invisible(parse(text = {}))",
                rcraft_rcodegen::r_string(&code)
            ),
        );
        let outcome = app
            .engine()
            .and_then(|e| e.history().entries().last().and_then(|h| h.outcome));
        assert_eq!(outcome, Some(Outcome::Ok), "{code}");

        // an install that worked: noted, and the command runs again
        let id = submit_now(&mut app, "invisible(1)");
        app.offers.running = Some((
            id,
            "zzpkgq".into(),
            Some(Rerun::R(Source::Typed, "ran_again <- TRUE".into())),
        ));
        assert!(frames_until(&mut app, &ctx, |a| a.offers.running.is_none()
            && a.is_settled()));
        assert_eq!(app.offers.done, vec![("zzpkgq".to_string(), id)]);
        let last = app
            .engine()
            .and_then(|e| e.history().entries().last().map(|h| h.code.clone()));
        assert_eq!(last.as_deref(), Some("ran_again <- TRUE"));

        // one that failed: nothing noted, nothing run again
        let id = submit_now(&mut app, "stop('no')");
        app.offers.running = Some((
            id,
            "other".into(),
            Some(Rerun::R(Source::Typed, "not_run <- TRUE".into())),
        ));
        assert!(frames_until(&mut app, &ctx, |a| a.offers.running.is_none()
            && a.is_settled()));
        assert_eq!(app.offers.done.len(), 1);
        let last = app
            .engine()
            .and_then(|e| e.history().entries().last().map(|h| h.code.clone()));
        assert_eq!(last.as_deref(), Some("stop('no')"));
    }

    #[test]
    fn only_a_single_translated_stata_line_is_run_again_after_an_install() {
        use stata_mode::Part;
        let one = vec![
            Part::Helpers("# helpers".into()),
            Part::Stata("sum mpg".into()),
            Part::R("stata_summarize(x)".into()),
            Part::Note("a note".into()),
        ];
        assert_eq!(single_stata_line(&one).as_deref(), Some("sum mpg"));
        // several lines (a do-file run): not sent again by itself
        let two = vec![Part::Stata("sum mpg".into()), Part::Stata("sum wt".into())];
        assert_eq!(single_stata_line(&two), None);
        // a line that was not translated did not run
        let refused = vec![Part::Stata("foo".into()), Part::Refused("no".into())];
        assert_eq!(single_stata_line(&refused), None);
        assert_eq!(single_stata_line(&[]), None);
    }

    #[test]
    fn the_install_card_says_where_the_package_comes_from() {
        assert!(offer_source_note(true).contains("CRAN"));
        let web = offer_source_note(false);
        assert!(web.contains("webR's package site"), "{web}");
        assert!(web.contains("for your next visit"), "{web}");
        assert!(!web.contains("CRAN"), "{web}");
    }

    #[test]
    fn a_stata_line_runs_again_through_stata_after_the_install_worked() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let id = submit_now(&mut app, "invisible(1)");
        app.offers.running = Some((
            id,
            "zzpkgq".into(),
            Some(Rerun::Stata(Source::Typed, "display 7".into())),
        ));
        assert!(frames_until(&mut app, &ctx, |a| a.offers.running.is_none()
            && a.stata.after.is_none()
            && a.is_settled()));
        assert_eq!(app.offers.done, vec![("zzpkgq".to_string(), id)]);
        // the new command is the Stata line, translated afresh (not R's text)
        let last = app
            .engine()
            .and_then(|e| e.history().entries().last().map(|h| h.code.clone()))
            .unwrap_or_default();
        let parts = stata_mode::parts(&last).unwrap_or_default();
        assert!(
            parts.contains(&stata_mode::Part::Stata("display 7".into())),
            "{last}"
        );
    }

    /// Asks R (a hidden question) and waits for the answer.
    fn ask_r(app: &mut App, ctx: &egui::Context, code: &str) -> String {
        let id = match &mut app.engine {
            EngineState::Ready(e) => e.query(code),
            _ => return String::new(),
        };
        let answered = |a: &App| a.engine().is_some_and(|e| e.query_result(id).is_some());
        assert!(frames_until(app, ctx, answered), "no answer to {code}");
        app.engine()
            .and_then(|e| e.query_result(id).map(|r| r.text.clone()))
            .unwrap_or_default()
    }

    /// P2C.17w: the `Click to Open File` name leads to the file R wrote (in
    /// R's folder or the one `save()` named), a file that is gone is said so
    /// plainly, and the files are written again from the kept documents.
    #[test]
    fn an_asdoc_file_line_leads_to_its_file() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rcraft-asdoc-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(dir.join("sub"));
        let folder = dir.display().to_string().replace('\\', "/");
        app.perform(
            &ctx,
            Action::Submit(Source::Typed, format!("setwd(\"{folder}\")")),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        app.perform(&ctx, Action::SetStataMode(true));
        let run = |app: &mut App, line: &str| {
            app.perform(&ctx, Action::SubmitStata(Source::Typed, line.to_string()));
            assert!(frames_until(app, &ctx, |a| a.is_settled()), "{line}");
        };
        run(&mut app, "asdoc, text(Hello) save(t.docx) replace");
        let printed = newest_text(&app);
        if !printed.contains(crate::asdoc_link::MARK) {
            eprintln!("skipped: asdoc did not run here: {printed}");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        // the line is a name that is a link
        assert_eq!(
            crate::asdoc_link::pieces(&printed),
            vec![crate::asdoc_link::Piece::File("t.docx")],
            "{printed}"
        );
        run(&mut app, "asdoc, text(Deeper) save(sub/u.docx) replace");
        // R says where each one is: the folder it works in, and the one save() named
        // the same file, whatever the system calls the folder (macOS: /private/var)
        let same = |found: &str, wanted: std::path::PathBuf| {
            !found.is_empty()
                && std::fs::canonicalize(found).ok() == std::fs::canonicalize(wanted).ok()
        };
        let at = ask_r(&mut app, &ctx, &crate::asdoc_link::locate_code("t.docx"));
        assert!(same(&at, dir.join("t.docx")), "{at}");
        let deeper = ask_r(&mut app, &ctx, &crate::asdoc_link::locate_code("u.docx"));
        assert!(same(&deeper, dir.join("sub").join("u.docx")), "{deeper}");
        assert_eq!(
            ask_r(&mut app, &ctx, &crate::asdoc_link::locate_code("nope.docx")),
            ""
        );
        // the files written again from the kept documents are the same bytes
        let before = std::fs::read(dir.join("sub").join("u.docx")).unwrap_or_default();
        let before_t = std::fs::read(dir.join("t.docx")).unwrap_or_default();
        assert!(before.starts_with(b"PK") && before_t.starts_with(b"PK"));
        let _ = std::fs::remove_file(dir.join("sub").join("u.docx"));
        let _ = std::fs::remove_file(dir.join("t.docx"));
        let _ = ask_r(&mut app, &ctx, crate::asdoc_link::REWRITE_CODE);
        assert_eq!(
            std::fs::read(dir.join("sub").join("u.docx")).unwrap_or_default(),
            before
        );
        assert_eq!(
            std::fs::read(dir.join("t.docx")).unwrap_or_default(),
            before_t
        );
        // a file that is there is not touched by the rewrite (one the user changed stays)
        let _ = std::fs::write(dir.join("t.docx"), b"changed");
        let _ = ask_r(&mut app, &ctx, crate::asdoc_link::REWRITE_CODE);
        assert_eq!(
            std::fs::read(dir.join("t.docx")).unwrap_or_default(),
            b"changed"
        );
        // a file that is gone: the click says so, and nothing is opened
        let _ = std::fs::remove_file(dir.join("t.docx"));
        let _ = std::fs::remove_file(dir.join("sub").join("u.docx"));
        app.perform(&ctx, Action::OpenDocument("u.docx".into()));
        assert!(frames_until(&mut app, &ctx, |a| a.document_open.is_none()));
        let said = app.message.clone().unwrap_or_default();
        assert!(said.contains("u.docx is not there any more"), "{said}");
        app.message = None;
        // a name asdoc never wrote
        app.perform(&ctx, Action::OpenDocument("nope.docx".into()));
        assert!(frames_until(&mut app, &ctx, |a| a.document_open.is_none()));
        let said = app.message.clone().unwrap_or_default();
        assert!(said.contains("nope.docx is not there any more"), "{said}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn installed_packages_are_packed_and_put_back_into_another_library() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let tf = std::env::temp_dir()
            .join(format!("rcraft-keep-{}.tgz", std::process::id()))
            .to_string_lossy()
            .replace('\\', "/");
        let other = tf.replace(".tgz", "-other.tgz");
        let pack = crate::package_keep::pack_code(&tf);
        let unpack = crate::package_keep::unpack_code(&tf);
        let unpack_other = crate::package_keep::unpack_code(&other);
        let code = format!(
            "local({{\n\
             mk <- function(lib, ...) {{ dir.create(lib)\n\
               for (p in c(...)) {{ dir.create(file.path(lib, p))\n\
                 writeLines(c(paste('Package:', p), 'Version: 1.0'), file.path(lib, p, 'DESCRIPTION'))\n\
                 writeLines('new', file.path(lib, p, 'data.txt')) }} }}\n\
             l1 <- tempfile('l1'); l2 <- tempfile('l2'); l3 <- tempfile('l3')\n\
             mk(l1, 'zzone', 'zztwo'); mk(l2, 'zzone'); mk(l3)\n\
             writeLines('old', file.path(l2, 'zzone', 'data.txt'))\n\
             old_paths <- .libPaths()\n\
             .libPaths(c(l1, old_paths))\n\
             r1 <- paste(capture.output({pack}), collapse = '')\n\
             stopifnot(grepl('^kept', r1), grepl('zzone', r1), grepl('zztwo', r1), file.exists('{tf}'))\n\
             .libPaths(c(l2, old_paths))\n\
             r2 <- paste(capture.output({unpack}), collapse = '')\n\
             stopifnot(grepl('^restored', r2), grepl('zztwo', r2), !grepl('zzone', r2))\n\
             stopifnot(identical(readLines(file.path(l2, 'zztwo', 'data.txt')), 'new'))\n\
             stopifnot(identical(readLines(file.path(l2, 'zzone', 'data.txt')), 'old'))\n\
             wd <- setwd(l1); writeLines('R 0.0 elsewhere', '.rcraft-packages-tag')\n\
             utils::tar('{other}', c('.rcraft-packages-tag', 'zzone'), compression = 'gzip', tar = 'internal'); setwd(wd)\n\
             .libPaths(c(l3, old_paths))\n\
             r3 <- paste(capture.output({unpack_other}), collapse = '')\n\
             stopifnot(identical(r3, 'other'), length(list.files(l3)) == 0)\n\
             .libPaths(c(l1, old_paths)); unlink(file.path(l1, c('zzone', 'zztwo')), recursive = TRUE)\n\
             r4 <- paste(capture.output({pack}), collapse = '')\n\
             stopifnot(identical(r4, 'none'), !file.exists('{tf}'))\n\
             unlink(c('{other}'))\n\
             }})"
        );
        app.perform(&ctx, Action::Submit(Source::Typed, code));
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let last = app.engine().and_then(|e| {
            e.history()
                .entries()
                .last()
                .map(|h| (h.outcome, h.code.len()))
        });
        let text = app
            .engine()
            .and_then(|e| e.results().blocks().last().cloned())
            .map(|b| format!("{:?}", b.items))
            .unwrap_or_default();
        assert_eq!(last.map(|l| l.0), Some(Some(Outcome::Ok)), "{text}");
    }

    #[test]
    fn a_mistyped_name_gets_a_card_whose_buttons_work() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(
            &ctx,
            Action::Submit(Source::Typed, "lm(mpg ~ wtt, data = mtcars)".into()),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let failed = app
            .engine()
            .and_then(|e| e.results().blocks().last().map(|b| b.command))
            .unwrap_or_default();
        // R is asked out of sight, and the card appears with the answer
        assert!(frames_until(&mut app, &ctx, |a| a
            .fixes
            .offer(failed)
            .is_some()));
        let offer = app.fixes.offer(failed).cloned();
        let line = offer
            .as_ref()
            .and_then(|o| o.suggestions.first())
            .and_then(|s| s.line.clone());
        assert_eq!(
            offer.and_then(|o| o.question()).as_deref(),
            Some("Did you mean `wt`?")
        );
        assert_eq!(line.as_deref(), Some("lm(mpg ~ wt, data = mtcars)"));

        // Explain this error and Show the variables
        app.perform(&ctx, Action::SetSideTab(SideTab::Objects));
        app.perform(&ctx, Action::ErrorFix(FixClick::Explain(failed)));
        app.perform(&ctx, Action::ErrorFix(FixClick::ShowVariables(failed)));
        assert_eq!(app.side_tab, SideTab::Variables);
        // frames with both open draw without trouble
        assert!(frames_until(&mut app, &ctx, |_| true));
        app.perform(&ctx, Action::ErrorFix(FixClick::Explain(failed)));
        app.perform(&ctx, Action::ErrorFix(FixClick::ShowVariables(failed)));
        assert!(frames_until(&mut app, &ctx, |_| true));

        // Use it and run again: a new command; the failed one stays as it was
        app.perform(
            &ctx,
            Action::ErrorFix(FixClick::Run(line.unwrap_or_default())),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let (codes, outcomes): (Vec<String>, Vec<Option<Outcome>>) = app
            .engine()
            .map(|e| {
                e.history()
                    .entries()
                    .iter()
                    .map(|h| (h.code.clone(), h.outcome))
                    .unzip()
            })
            .unwrap_or_default();
        assert_eq!(
            codes,
            [
                "lm(mpg ~ wtt, data = mtcars)",
                "lm(mpg ~ wt, data = mtcars)"
            ]
        );
        assert_eq!(outcomes, [Some(Outcome::Error), Some(Outcome::Ok)]);
        let script = app.engine().map(|e| e.script_text()).unwrap_or_default();
        assert!(script.contains("lm(mpg ~ wt, data = mtcars)"), "{script}");
    }

    #[test]
    fn tab_in_the_window_completes_at_the_cursor() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                "my_cars2 <- data.frame(mpg = 1, cyl = 2)".into(),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let id = egui::Id::new(COMMAND_ID);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0));
        // types `line`, puts the cursor `at` characters in, presses Tab
        let mut press_tab = |line: &str, at: usize| -> String {
            app.perform(&ctx, Action::SetCommand(line.into()));
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| app.ui(ctx),
            );
            cursor_to(&ctx, id, at);
            let tab = egui::Event::Key {
                key: Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![tab],
                    ..Default::default()
                },
                |ctx| app.ui(ctx),
            );
            assert!(frames_until(&mut app, &ctx, |a| a.tab_pending.is_none()
                && a.is_settled()));
            app.command.clone()
        };
        // a name in the middle of the line; what follows stays
        assert_eq!(press_tab("summary(my_ca)", 13), "summary(my_cars2)");
        // a column inside [[" at the end, closed
        assert_eq!(press_tab("my_cars2[[\"cy", 13), "my_cars2[[\"cyl\"]]");
        // an argument name
        assert_eq!(press_tab("mean(1:3, na.r", 14), "mean(1:3, na.rm = ");
    }

    #[test]
    fn tab_completes_rc_lines() {
        let ctx = egui::Context::default();
        let mut app = app_with_sample_index(&ctx);
        app.command = "rc ins".into();
        let done = app.complete_rc();
        assert_eq!(done.as_deref(), Some("rc install"));
        assert_eq!(app.completions, vec!["install", "installed"]);
        app.command = "rc install fixe".into();
        assert_eq!(app.complete_rc().as_deref(), Some("rc install fixest "));
        assert!(app.completions.is_empty());
        app.command = "plot(".into();
        assert_eq!(app.complete_rc(), None);
    }

    /// P2C: a do-file run in the window, line by line in R, a value worked out
    /// by R on the way, and the choice at each problem.
    #[test]
    fn a_do_file_runs_line_by_line_and_asks_at_a_problem() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rcraft-dofile-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("d.csv"), "x,y\n1,2\n2,4\n3,7\n");
        let dofile = dir.join("run.do");
        let _ = std::fs::write(
            &dofile,
            "import delimited d.csv, clear\nsummarize y\nlocal m = r(mean)\ngenerate dy = y - `m'\n\
             foreach v of varlist x-y {\n  quietly summarize `v'\n  display \"@`v' \" r(max)\n}\n\
             bogus line\ndisplay \"after\"\nregress y nosuchvar\ndisplay \"end\"\n",
        );
        let stopped = |a: &App| {
            a.dofile
                .outcome()
                .is_some_and(|(done, _, problem)| done || problem)
        };
        app.open_dofile(&dofile, true);
        assert!(frames_until(&mut app, &ctx, stopped));
        let log = app.dofile.log_text();
        if log.contains("there is no package") {
            eprintln!("skipped: readr and dplyr are needed");
            return;
        }
        // the first problem: a line that is not translated
        let (done, ran, problem) = app.dofile.outcome().unwrap_or_default();
        assert!(!done && problem, "{log}");
        assert_eq!(ran.last(), Some(&Ran::Skipped), "{log}");
        assert!(log.contains("m is \"4.333333333333333\""), "{log}");
        assert!(log.contains("@x 3") && log.contains("@y 7"), "{log}");
        app.dofile.go_on(false);
        // the second: R stops with an error; then on without asking
        assert!(frames_until(&mut app, &ctx, stopped));
        let (done, ran, problem) = app.dofile.outcome().unwrap_or_default();
        assert!(!done && problem, "{}", app.dofile.log_text());
        assert!(matches!(ran.last(), Some(Ran::Error(_))), "{ran:?}");
        app.dofile.go_on(true);
        assert!(frames_until(&mut app, &ctx, stopped));
        let (done, ran, _) = app.dofile.outcome().unwrap_or_default();
        assert!(done, "{ran:?}");
        let log = app.dofile.log_text();
        assert!(log.contains(". display \"end\"\nend"), "{log}");
        assert!(
            log.contains("1 stopped with an error in R, 1 were not run"),
            "{log}"
        );
        // the data it left are shown
        assert!(frames_until(&mut app, &ctx, |a| a.dataset.as_deref() == Some("d")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// P2C part two: a typed Stata line whose value only R knows is worked
    /// out by R first, and the lines after it use it.
    #[test]
    fn a_typed_stata_line_gets_a_value_from_r() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rcraft-typed-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("d.csv"), "x,y\n1,2\n2,4\n3,7\n");
        let file = dir.join("d.csv").display().to_string().replace('\\', "/");
        app.perform(&ctx, Action::SetStataMode(true));
        let run = |app: &mut App, line: &str| {
            app.perform(&ctx, Action::SubmitStata(Source::Typed, line.to_string()));
            assert!(frames_until(app, &ctx, |a| a.is_settled()), "{line}");
        };
        run(&mut app, &format!("import delimited \"{file}\", clear"));
        let ok = app
            .engine()
            .and_then(|e| e.history().entries().last().and_then(|h| h.outcome));
        if ok != Some(Outcome::Ok) {
            eprintln!("skipped: readr and dplyr are needed");
            return;
        }
        run(&mut app, "summarize y");
        run(&mut app, "local m = r(mean)");
        run(&mut app, "display `m' * 3");
        assert!(newest_text(&app).contains("13"), "{}", newest_text(&app));
        // a varlist with a range: the data's names from R
        run(&mut app, "foreach v of varlist x-y {\ndisplay \"[`v']\"\n}");
        let text = newest_text(&app);
        assert!(text.contains("[x]") && text.contains("[y]"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// P2C.11: typed Stata lines draw Stata's own random numbers, in turn; a
    /// value worked out by R out of sight (`local r = runiform()`) takes its
    /// draw once. The numbers are Stata 19's after `set seed 11`.
    #[test]
    fn typed_stata_lines_draw_statas_numbers_in_turn() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings(false);
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(&ctx, Action::SetStataMode(true));
        let run = |app: &mut App, line: &str| {
            app.perform(&ctx, Action::SubmitStata(Source::Typed, line.to_string()));
            assert!(frames_until(app, &ctx, |a| a.is_settled()), "{line}");
        };
        run(&mut app, "set seed 11");
        run(&mut app, "display %21x runiform()");
        assert!(
            newest_text(&app).contains("+1.536165793c6e4X-003"),
            "{}",
            newest_text(&app)
        );
        run(&mut app, "local r = runiform()");
        run(&mut app, "display %21x runiform()");
        assert!(
            newest_text(&app).contains("+1.831909afac7caX-002"),
            "{}",
            newest_text(&app)
        );
    }

    /// P7.3: File > Open script and Save script, with real files: an R script
    /// with Windows line endings and a do-file (which turns Stata mode on);
    /// changes not saved are asked about before another script replaces them
    /// (Cancel keeps all, Don't save lets them go, Save writes them first);
    /// Save as gives the script a new file.
    /// Closing the window with a script not saved asks first, session by
    /// session (the live one first); Cancel keeps the window open, and once
    /// each is saved or let go the window closes.
    #[test]
    fn closing_asks_about_each_unsaved_script() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings = false;
        assert!(!app.hold_close(), "nothing typed: closes at once");

        app.script.push_str("x <- 1\n");
        let mut other = SessionUi::hollow();
        other.name = "R 2".into();
        other.script.push_str("y <- 2\n");
        app.sessions.push(other);

        assert!(app.hold_close());
        assert_eq!(app.script_ask, Some(ScriptAsk::Quit));
        assert_eq!(app.active, 0);
        app.perform(&ctx, Action::ScriptAnswer(None));
        assert_eq!(app.script_ask, None);
        assert!(app.script.ends_with("x <- 1\n"), "Cancel keeps the script");

        assert!(app.hold_close());
        app.perform(&ctx, Action::ScriptAnswer(Some(false)));
        // the next is the other session's, shown so it can be seen
        assert!(app.hold_close());
        assert_eq!(app.active, 1);
        assert_eq!(app.session_name, "R 2");
        assert!(app.script.ends_with("y <- 2\n"));
        app.perform(&ctx, Action::ScriptAnswer(Some(false)));
        assert!(!app.hold_close(), "both let go: closes");
    }

    #[test]
    fn scripts_open_and_save_and_changes_are_not_lost_unasked() {
        let dir = std::env::temp_dir().join(format!("rcraft-scripts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let (a, b, c) = (dir.join("a.R"), dir.join("b.do"), dir.join("c.R"));
        assert!(std::fs::write(&a, "x <- 1\r\ny <- 2\r\n").is_ok());
        assert!(std::fs::write(&b, "sysuse auto\nsummarize price\n").is_ok());
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings = false;

        // nothing typed yet: opens at once, Windows endings made plain
        app.perform(&ctx, Action::OpenScriptPath(a.clone()));
        assert_eq!(app.script, "x <- 1\ny <- 2\n");
        assert_eq!(app.script_file.title(&app.script), "a.R");
        assert!(!app.stata.on);

        // changed: opening another asks, and Cancel keeps everything
        app.script.push_str("z <- 3\n");
        assert_eq!(app.script_file.title(&app.script), "a.R •");
        app.perform(&ctx, Action::OpenScriptPath(b.clone()));
        assert_eq!(app.script_ask, Some(ScriptAsk::Open(b.clone())));
        app.perform(&ctx, Action::ScriptAnswer(None));
        assert_eq!(app.script_ask, None);
        assert!(app.script.ends_with("z <- 3\n"));

        // Don't save: the do-file opens in Stata mode, a.R is as it was on disk
        app.perform(&ctx, Action::OpenScriptPath(b.clone()));
        app.perform(&ctx, Action::ScriptAnswer(Some(false)));
        assert_eq!(app.script, "sysuse auto\nsummarize price\n");
        assert!(app.stata.on);
        assert_eq!(
            std::fs::read(&a).unwrap_or_default(),
            b"x <- 1\r\ny <- 2\r\n".to_vec()
        );

        // Save: the do-file's change is written before a.R replaces it
        app.script.push_str("regress price mpg\n");
        app.perform(&ctx, Action::OpenScriptPath(a.clone()));
        app.perform(&ctx, Action::ScriptAnswer(Some(true)));
        assert_eq!(
            std::fs::read_to_string(&b).unwrap_or_default(),
            "sysuse auto\nsummarize price\nregress price mpg\n"
        );
        assert_eq!(app.script, "x <- 1\ny <- 2\n");
        assert!(!app.stata.on);

        // Save as: a new file, which the script then belongs to, keeping a.R's endings out of it
        app.script.push_str("w <- 4\n");
        app.perform(&ctx, Action::SaveScriptTo(c.clone()));
        assert_eq!(
            std::fs::read_to_string(&c).unwrap_or_default(),
            "x <- 1\ny <- 2\nw <- 4\n"
        );
        assert_eq!(app.script_file.title(&app.script), "c.R");
        assert_eq!(app.message, None);

        // a file that cannot be read says why and leaves the script alone
        app.perform(&ctx, Action::OpenScriptPath(dir.join("missing.R")));
        assert!(app
            .message
            .as_deref()
            .is_some_and(|m| m.contains("missing.R")));
        assert!(app.script.ends_with("w <- 4\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// P7.3: find and replace in the Script Editor, and the outline, through
    /// the window's actions: Next and Previous select each match in turn
    /// (whole words, wrapping), Replace changes the selected match and moves
    /// on, Replace all says how many, and an outline pick puts the cursor at
    /// the start of its line.
    #[test]
    fn find_replace_and_the_outline_move_through_the_script() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings = false;
        app.script = "# Models ----\nfit <- lm(y ~ x)\nfit2 <- 1\nsummary(fit)\n".into();
        app.perform(&ctx, Action::OpenFind(true));
        assert!(app.find.open && app.find.replace);
        app.find.search.needle = "fit".into();
        app.find.search.whole_word = true;

        let at = |s: &str, from: usize| s.chars().skip(from).take(3).collect::<String>();
        app.perform(&ctx, Action::FindStep(true));
        let first = editor_selection(&ctx);
        assert_eq!(first, Some((14, 17)), "{:?}", app.find.note);
        assert_eq!(app.find.note.as_deref(), Some("2 found"));
        app.perform(&ctx, Action::FindStep(true));
        let second = editor_selection(&ctx).unwrap_or_default();
        assert_eq!(at(&app.script, second.0), "fit");
        assert!(second.0 > 30, "summary(fit), not fit2: {second:?}");
        // wraps to the first, and back again
        app.perform(&ctx, Action::FindStep(true));
        assert_eq!(editor_selection(&ctx), Some((14, 17)));
        app.perform(&ctx, Action::FindStep(false));
        assert_eq!(editor_selection(&ctx), Some(second));

        // Replace: the selected match, then the next is selected
        app.find.with = "model".into();
        app.perform(&ctx, Action::ReplaceOne);
        assert!(app.script.ends_with("summary(model)\n"), "{}", app.script);
        assert_eq!(editor_selection(&ctx), Some((14, 17)));
        app.perform(&ctx, Action::ReplaceAll);
        assert_eq!(
            app.script,
            "# Models ----\nmodel <- lm(y ~ x)\nfit2 <- 1\nsummary(model)\n"
        );
        assert_eq!(app.find.note.as_deref(), Some("1 replaced"));
        app.perform(&ctx, Action::FindStep(true));
        assert_eq!(app.find.note.as_deref(), Some("Not found"));

        // the outline lists the section; a pick goes to its line
        let sections = script_tools::outline(&app.script);
        assert_eq!(sections.first().map(|s| s.title.as_str()), Some("Models"));
        app.perform(&ctx, Action::GoToLine(2));
        let line3 = "# Models ----\nmodel <- lm(y ~ x)\n".chars().count();
        assert_eq!(editor_selection(&ctx), Some((line3, line3)));

        // what is selected becomes what to look for
        select_in_editor(&ctx, line3, line3 + 4);
        app.perform(&ctx, Action::OpenFind(false));
        assert_eq!(app.find.search.needle, "fit2");
        app.perform(&ctx, Action::CloseFind);
        assert!(!app.find.open);
    }

    /// P7.4: File > Save session as writes the kind its ending names, and Save
    /// session as Quarto project writes _quarto.yml and the document into a
    /// folder, never over files already there.
    #[test]
    fn the_session_saves_as_a_script_a_document_or_a_quarto_project() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings = false;
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(&ctx, Action::Submit(Source::Typed, "kept <- 41 + 1".into()));
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let dir = std::env::temp_dir().join(format!("rcraft-save-session-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());

        for (name, start) in [
            ("s.R", "# Script from an RCraft session"),
            ("s.qmd", "---\ntitle: \"RCraft session: "),
            ("s.Rmd", "---\ntitle: \"RCraft session: "),
        ] {
            app.perform(&ctx, Action::SaveSessionTo(dir.join(name)));
            assert_eq!(app.message, None, "{name}");
            let text = std::fs::read_to_string(dir.join(name)).unwrap_or_default();
            assert!(
                text.starts_with(start) && text.contains("kept <- 41 + 1"),
                "{name}: {text}"
            );
        }
        let rmd = std::fs::read_to_string(dir.join("s.Rmd")).unwrap_or_default();
        assert!(rmd.contains("output: html_document"), "{rmd}");

        let project = dir.join("project");
        app.perform(&ctx, Action::SaveSessionProject(project.clone()));
        assert_eq!(app.message, None);
        assert_eq!(
            std::fs::read_to_string(project.join("_quarto.yml")).unwrap_or_default(),
            "project:\n  type: default\n"
        );
        let docs: Vec<std::path::PathBuf> = std::fs::read_dir(&project)
            .map(|r| r.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        assert!(
            docs.iter()
                .any(|p| p.extension().is_some_and(|e| e == "qmd")),
            "{docs:?}"
        );
        // again into the same folder: nothing is written over
        app.perform(&ctx, Action::SaveSessionProject(project.clone()));
        assert!(
            app.message
                .as_deref()
                .is_some_and(|m| m.contains("already there")),
            "{:?}",
            app.message
        );
        assert_eq!(file_stem_of("Session 2: test/run"), "Session_2__test_run");
        assert_eq!(file_stem_of("  ::  "), "session");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// P7.2: the Reports menu's dialogs open with no data frame shown.
    #[test]
    fn the_reports_dialogs_need_no_data_frame() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings = false;
        assert_eq!(app.dataset, None);
        for spec in rcraft_catalog::report::REPORT_SPECS {
            assert!(
                app.open_dialog(&ctx, spec.entry, &[]).is_ok(),
                "{}",
                spec.entry
            );
            assert_eq!(
                app.spec_dialog.dataset(),
                Some("(report)"),
                "{}",
                spec.entry
            );
        }
    }

    /// P7.5: a project saved from one session and opened in a fresh one: the
    /// same objects (identical in R), the script, R's working folder, the log,
    /// and a package list the Packages window reads, naming the packages the
    /// session had loaded with their versions.
    #[test]
    fn a_project_saved_and_opened_again_brings_the_work_back() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings = false;
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rcraft-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folder = dir.join("wages");
        let want = dir
            .join("want.rds")
            .display()
            .to_string()
            .replace('\\', "/");
        assert!(std::fs::create_dir_all(&dir).is_ok());
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                format!(
                    "set.seed(3); d <- data.frame(w = rnorm(25), e = rep(1:5, 5)); \
                     fit <- lm(w ~ e, data = d); .hidden <- 'kept too'; \
                     saveRDS(list(d = d, b = coef(fit), h = .hidden), '{want}')"
                ),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        app.script = "fit <- lm(w ~ e, data = d)\nsummary(fit)\n".into();
        app.perform(&ctx, Action::SaveProjectTo(folder.clone()));
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        assert_eq!(app.message, None);
        for name in [
            "wages.rcraft",
            "script.R",
            "workspace.RData",
            "session.log",
            "rcraft-packages.txt",
        ] {
            assert!(folder.join(name).is_file(), "{name}");
        }
        assert_eq!(app.script_file.title(&app.script), "script.R");
        assert!(std::fs::read_to_string(folder.join("session.log"))
            .unwrap_or_default()
            .contains("fit <- lm(w ~ e"));
        let list = std::fs::read_to_string(folder.join("rcraft-packages.txt")).unwrap_or_default();
        let lock =
            rcraft_rpkg::lockfile::Lock::parse(&list).unwrap_or_else(|e| panic!("{e}\n{list}"));
        assert!(lock.packages.iter().any(|p| p.name == "stats"), "{list}");

        // a fresh session: the work comes back
        let mut fresh = App::new(&ctx);
        fresh.keep_settings = false;
        assert!(frames_until(&mut fresh, &ctx, |a| a.is_settled()));
        fresh.perform(&ctx, Action::OpenProjectPath(folder.join("wages.rcraft")));
        assert!(frames_until(&mut fresh, &ctx, |a| a.is_settled()));
        assert_eq!(fresh.script, "fit <- lm(w ~ e, data = d)\nsummary(fit)\n");
        // it heads File > Open recent project
        let opened = folder.join("wages.rcraft").display().to_string();
        assert_eq!(fresh.recent_projects.paths(), std::slice::from_ref(&opened));
        let wd = folder.display().to_string().replace('\\', "/");
        fresh.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                format!(
                    "stopifnot(identical(readRDS('{want}'), list(d = d, b = coef(fit), h = .hidden)), \
                     normalizePath(getwd(), '/') == normalizePath('{wd}', '/'))"
                ),
            ),
        );
        assert!(frames_until(&mut fresh, &ctx, |a| a.is_settled()));
        let last = fresh
            .engine()
            .and_then(|e| e.history().entries().last().and_then(|h| h.outcome));
        assert_eq!(last, Some(Outcome::Ok), "{}", newest_text(&fresh));

        // a project file that names a path outside its folder is refused
        let bad = dir.join("bad.rcraft");
        let text = std::fs::read_to_string(folder.join("wages.rcraft"))
            .unwrap_or_default()
            .replace("script\tscript.R", "script\t../escape.R");
        assert!(std::fs::write(&bad, text).is_ok());
        fresh.perform(&ctx, Action::OpenProjectPath(bad));
        assert!(
            fresh
                .message
                .as_deref()
                .is_some_and(|m| m.contains("not a file name")),
            "{:?}",
            fresh.message
        );
        // and is not remembered; a project that is gone is taken off the list
        assert_eq!(fresh.recent_projects.paths(), std::slice::from_ref(&opened));
        let _ = std::fs::remove_dir_all(&dir);
        fresh.perform(&ctx, Action::OpenProjectPath(folder.join("wages.rcraft")));
        assert!(fresh.recent_projects.is_empty());
    }

    /// P8.1: Properties for a real data frame and a picked variable agree with
    /// what R says of them; another data frame shows its own again.
    #[test]
    fn properties_agree_with_r() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.keep_settings = false;
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        if !app.is_ready() {
            eprintln!("skipped: R did not start");
            return;
        }
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                "d <- data.frame(x = c(2.5, NA, 4, 4, 10), g = factor(c('a', 'b', 'a', NA, 'c'))); \
                 attr(d$x, 'label') <- 'A measure'"
                    .into(),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| {
            a.dataset.as_deref() == Some("d") && a.engine().is_some_and(|e| e.table("d").is_some())
        }));
        let Some(table) = app.engine().and_then(|e| e.table("d")).cloned() else {
            panic!("no table d");
        };
        let whole = crate::properties::of_table("d", &table);
        let get = |p: &[(String, String)], k: &str| {
            p.iter()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        assert_eq!(get(&whole, "Observations"), "5");
        assert_eq!(get(&whole, "Missing"), "2 of 10 (20%)");
        app.perform(&ctx, Action::PickVariable(Some("x".into())));
        assert_eq!(app.picked_variable.as_deref(), Some("x"));
        let col = table.columns.iter().find(|c| c.name == "x").cloned();
        let p = col
            .as_ref()
            .map(crate::properties::of_column)
            .unwrap_or_default();
        app.perform(
            &ctx,
            Action::Submit(
                Source::Typed,
                "cat(mean(d$x, na.rm = TRUE), length(unique(na.omit(d$x))), sum(is.na(d$x)), \
                 min(d$x, na.rm = TRUE), max(d$x, na.rm = TRUE), sep = '|')"
                    .into(),
            ),
        );
        assert!(frames_until(&mut app, &ctx, |a| a.is_settled()));
        let r = newest_text(&app);
        let r: Vec<&str> = r.trim().split('|').collect();
        assert_eq!(
            vec![
                get(&p, "Mean"),
                get(&p, "Unique values"),
                get(&p, "Missing")
                    .split(' ')
                    .next()
                    .unwrap_or("")
                    .to_string(),
                get(&p, "Min"),
                get(&p, "Max"),
            ],
            r,
            "{p:?}"
        );
        assert_eq!(get(&p, "Label"), "A measure");
        let g = table
            .columns
            .iter()
            .find(|c| c.name == "g")
            .map(crate::properties::of_column);
        assert_eq!(
            g.as_ref().map(|p| get(p, "Levels")),
            Some("3: a, b, c".to_string())
        );
        // another data frame: its own properties
        app.perform(&ctx, Action::SelectDataset(Some("d".into())));
        assert_eq!(app.picked_variable, None);
    }
}
