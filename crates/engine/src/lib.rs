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
