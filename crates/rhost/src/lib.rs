//! Finds, installs and supervises R; manages the package library.
//!
//! P1.1 lives here: [`find`] looks for installed copies of R.

mod download;
pub mod find;
pub mod folder;
pub mod library;
pub mod pinokio;
pub mod portable;
mod process;
pub mod procinfo;
pub mod recent;
pub mod session;

pub use session::{
    items_of_line, Event, FileTake, InterruptOutcome, Limit, Link, RError, Raw, RunOutput,
    RunStatus, Session, SessionConfig, SessionError, Stream,
};

pub use find::{find_installs, Env, Platform, RInstall, RVersion, MIN_VERSION};
