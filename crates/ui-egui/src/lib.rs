//! The desktop window (layout B, "Workbench"; see `design/layouts.html`).
//!
//! Variables over History on the left, the Script above Results in the
//! middle, the Command line below, and a status bar. The interface stays
//! thin (AGENTS.md section 3): it reads the engine and sends it commands.
//!
//! Two ways to show it: a real window (`run`), and a picture drawn on the
//! CPU with no window and no graphics driver ([`run_headless`]).

mod app;
mod asdoc_link;
mod asdocx_keep;
mod autosave;
mod data_view;
mod dofile_window;
mod error_card;
mod feedback_window;
mod graph_view;
mod headless;
mod help_window;
mod import_dialog;
mod logit_shelf;
pub mod look;
mod model_results;
mod model_shelf;
mod package_keep;
mod plan_window;
mod platform;
mod poisson_shelf;
mod workspace_keep;
pub(crate) use rcraft_engine::manual;
mod package_window;
mod packages;
mod plugins_window;
mod portable_offer;
mod prefs;
mod project;
mod project_zip;
mod properties;
mod result_card;
mod result_table;
mod script_file;
mod script_tools;
mod softraster;
mod sources_window;
mod spec_dialog;
mod stata_mode;

pub use headless::{run_headless, HeadlessOptions};
pub use look::Accent;
pub use platform::entry::*;
