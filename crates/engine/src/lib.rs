//! Session state, history, log and the link between catalog and R.

pub mod checks;
pub mod compare;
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
pub mod results;
pub mod rocky;
pub mod sources;
pub mod transcript;
pub mod visuals;
pub mod workspace;

pub use engine::{Engine, EngineError, Polled, QueryId, QueryResult};
pub use history::{CommandId, History, HistoryEntry, Outcome, Recall, Source};
pub use package_index::{PackageIndexService, Status as IndexStatus};
pub use results::{Item, ResultBlock, ResultTable, Results};
pub use transcript::{DocKind, Transcript};
pub use workspace::WorkspaceItem;

/// `rcraft-<process id>-<name>` in the system's temporary folder. A browser
/// has neither (asking std for them panics there), so in the browser edition
/// it is `/tmp/rcraft-<name>`, a path in webR's own file system (P8.5.1).
pub(crate) fn scratch_path(name: &str) -> std::path::PathBuf {
    #[cfg(target_arch = "wasm32")]
    return std::path::PathBuf::from(format!("/tmp/rcraft-{name}"));
    #[cfg(not(target_arch = "wasm32"))]
    std::env::temp_dir().join(format!("rcraft-{}-{name}", std::process::id()))
}
