//! P8.5.2: the `RSession` seam, the R session the engine drives.
//!
//! On desktop it is R as a child process; in the browser edition it is webR
//! (the `rcraft-rweb` crate). Both are an [`rcraft_rhost::Session`] over a
//! different link, so the engine sees one kind of session, and a test can
//! give it a stand-in.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rcraft_core::platform::MaybeSend;
use rcraft_rhost::{Event, FileTake, InterruptOutcome, Session, SessionError};
use rcraft_rproto::RunId;

/// What the engine needs from an R session.
pub trait RSession: MaybeSend {
    /// The version string R reported.
    fn r_version(&self) -> &str;
    /// RCraft's own package library for this session, if there is one.
    fn library(&self) -> Option<&Path>;
    fn is_running(&self) -> bool;
    /// Whether R's answers can be waited for (not in a browser).
    fn can_wait(&self) -> bool;
    /// Sends code to R and returns at once.
    fn run(&mut self, code: &str) -> Result<RunId, SessionError>;
    /// The next event, waiting up to `wait` where waiting is possible.
    fn next_event(&mut self, wait: Duration) -> Option<Event>;
    /// The folder a restarted R starts in.
    fn set_working_dir(&mut self, dir: Option<PathBuf>);
    fn interrupt(&mut self) -> InterruptOutcome;
    /// A fresh R with the same settings.
    fn restart(&mut self) -> Result<(), SessionError>;
    /// Reads a file R wrote (at most `max` bytes), and deletes it.
    fn take_file(&mut self, path: &Path, max: u64) -> FileTake;
    /// Reads a file R wrote (at most `max` bytes) and leaves it.
    fn read_file(&mut self, path: &Path, max: u64) -> FileTake;
    /// Deletes a file R wrote.
    fn delete_file(&mut self, path: &Path);
    /// A second R for RCraft's own questions that need nothing from this
    /// one's objects (P8.5 phase 5a, the browser edition's helper): it is
    /// free while this R runs the user's command. `None` where there is no
    /// such R (desktop) or it is not up yet; asking starts it.
    fn background(&mut self) -> Option<&mut dyn RSession> {
        None
    }
}

/// The browser edition's R: the user's webR, and the helper webR that
/// answers RCraft's background questions (P8.5 phase 5a).
pub struct WebSession {
    main: Session,
    helper: rcraft_rweb::Helper,
}

impl WebSession {
    pub fn new(main: Session, helper: rcraft_rweb::Helper) -> WebSession {
        WebSession { main, helper }
    }
}

impl RSession for WebSession {
    fn r_version(&self) -> &str {
        RSession::r_version(&self.main)
    }
    fn library(&self) -> Option<&Path> {
        RSession::library(&self.main)
    }
    fn is_running(&self) -> bool {
        RSession::is_running(&self.main)
    }
    fn can_wait(&self) -> bool {
        RSession::can_wait(&self.main)
    }
    fn run(&mut self, code: &str) -> Result<RunId, SessionError> {
        RSession::run(&mut self.main, code)
    }
    fn next_event(&mut self, wait: Duration) -> Option<Event> {
        RSession::next_event(&mut self.main, wait)
    }
    fn set_working_dir(&mut self, dir: Option<PathBuf>) {
        RSession::set_working_dir(&mut self.main, dir);
    }
    fn interrupt(&mut self) -> InterruptOutcome {
        RSession::interrupt(&mut self.main)
    }
    fn restart(&mut self) -> Result<(), SessionError> {
        RSession::restart(&mut self.main)
    }
    fn take_file(&mut self, path: &Path, max: u64) -> FileTake {
        RSession::take_file(&mut self.main, path, max)
    }
    fn read_file(&mut self, path: &Path, max: u64) -> FileTake {
        RSession::read_file(&mut self.main, path, max)
    }
    fn delete_file(&mut self, path: &Path) {
        RSession::delete_file(&mut self.main, path);
    }
    fn background(&mut self) -> Option<&mut dyn RSession> {
        self.helper
            .session()
            .map(|session| session as &mut dyn RSession)
    }
}

impl RSession for Session {
    fn r_version(&self) -> &str {
        Session::r_version(self)
    }
    fn library(&self) -> Option<&Path> {
        Session::library(self)
    }
    fn is_running(&self) -> bool {
        Session::is_running(self)
    }
    fn can_wait(&self) -> bool {
        Session::can_wait(self)
    }
    fn run(&mut self, code: &str) -> Result<RunId, SessionError> {
        Session::run(self, code)
    }
    fn next_event(&mut self, wait: Duration) -> Option<Event> {
        Session::next_event(self, wait)
    }
    fn set_working_dir(&mut self, dir: Option<PathBuf>) {
        Session::set_working_dir(self, dir);
    }
    fn interrupt(&mut self) -> InterruptOutcome {
        Session::interrupt(self)
    }
    fn restart(&mut self) -> Result<(), SessionError> {
        Session::restart(self)
    }
    fn take_file(&mut self, path: &Path, max: u64) -> FileTake {
        Session::take_file(self, path, max)
    }
    fn read_file(&mut self, path: &Path, max: u64) -> FileTake {
        Session::read_file(self, path, max)
    }
    fn delete_file(&mut self, path: &Path) {
        Session::delete_file(self, path);
    }
}
