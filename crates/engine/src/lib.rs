//! Session state, history, log and the link between catalog and R.

pub mod checks;
pub mod engine;
pub mod errorfix;
pub mod explain;
pub mod feedback;
pub mod history;
pub mod logit;
pub mod logit_checks;
pub mod logit_visuals;
pub mod manual;
pub mod manual_index;
pub mod manual_pdf;
pub mod manual_ref;
pub mod package_index;
pub mod poisson;
pub mod poisson_checks;
pub mod poisson_visuals;
pub mod results;
pub mod results_keep;
pub mod rocky;
pub mod rsession;
pub mod sources;
pub mod stata_layout;
pub mod transcript;
pub mod visuals;
pub mod workspace;
pub mod zeroinfl;

pub use engine::{Engine, EngineError, Polled, QueryId, QueryResult};
pub use history::{CommandId, History, HistoryEntry, Outcome, Recall, Source};
pub use package_index::{PackageIndexService, PageFetch, Status as IndexStatus};
pub use rcraft_rhost::FileTake;
pub use results::{Item, ResultBlock, ResultTable, Results};
pub use rsession::RSession;
pub use transcript::{DocKind, Transcript};
pub use workspace::WorkspaceItem;

/// `rcraft-<process id>-<name>` in the system's temporary folder; in the
/// browser edition `/tmp/rcraft-<name>`, a path in webR's own file system
/// (P8.5.1; the platform seam's answer, P8.5.2).
pub(crate) fn scratch_path(name: &str) -> std::path::PathBuf {
    rcraft_core::platform::scratch_path(name)
}
