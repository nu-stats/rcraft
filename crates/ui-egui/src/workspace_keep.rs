//! The browser edition keeps R's workspace (P8.5.5b): after commands have
//! run and R is idle, R saves every object in its workspace to one file in
//! its own file system, and the bytes go to the browser's database, so a
//! closed tab or a crash loses no data. The next visit offers them back
//! (the restore card), and Restore loads them again as a visible command.
//!
//! R is asked through a hidden query, so History, the log and Results are not
//! touched. Nothing here fails loudly: a workspace too large, or a browser
//! that will not keep it, is told once and the script and plan are still kept.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rcraft_engine::{CommandId, Engine, FileTake, QueryId};

/// The database key.
pub const KEY: &str = "workspace";

/// The database key of the kept History and Results.
pub const RESULTS_KEY: &str = "results";

/// Largest plot kept, in bytes.
const MAX_PLOT_BYTES: u64 = 10 * 1_000_000;

/// What a look in the database for the restore card has found.
#[derive(Debug, Default)]
pub enum Fetch {
    /// Not asked yet, or the answer has not come.
    #[default]
    Asking,
    Have(Vec<u8>),
    Gone,
}

impl Fetch {
    /// Asks the database for `key` until it answers.
    pub fn look(&mut self, key: &str) {
        if matches!(self, Fetch::Asking) {
            match crate::platform::blob_get(key) {
                crate::platform::Stored::Found(bytes) => *self = Fetch::Have(bytes),
                crate::platform::Stored::Missing => *self = Fetch::Gone,
                crate::platform::Stored::Pending => {}
            }
        }
    }

    pub fn is_asking(&self) -> bool {
        matches!(self, Fetch::Asking)
    }

    pub fn len(&self) -> usize {
        match self {
            Fetch::Have(b) => b.len(),
            _ => 0,
        }
    }

    /// The bytes, once.
    pub fn take(&mut self) -> Option<Vec<u8>> {
        match std::mem::replace(self, Fetch::Gone) {
            Fetch::Have(b) => Some(b),
            _ => None,
        }
    }
}

/// Where R writes the file, in webR's file system.
pub const FILE: &str = "/tmp/rcraft-workspace.RData";

/// Largest workspace kept, in bytes.
const MAX_BYTES: u64 = 400 * 1_000_000;

/// Seconds between saves at the most (a save stops R for a moment).
const EVERY: f64 = 8.0;

/// What R runs: saves every object, or says there is none.
pub const SAVE_CODE: &str = "local({ .n <- ls(globalenv(), all.names = TRUE); \
if (length(.n)) { save(list = .n, file = \"/tmp/rcraft-workspace.RData\", envir = globalenv()); cat(\"kept\") } \
else { unlink(\"/tmp/rcraft-workspace.RData\"); cat(\"empty\") } })";

/// A size in words for the restore card.
pub fn size_words(bytes: usize) -> String {
    if bytes < 1_000_000 {
        format!("{} KB", bytes.div_ceil(1000).max(1))
    } else {
        format!("{:.1} MB", bytes as f64 / 1e6)
    }
}

/// What the code that loads a kept workspace is, for a file at `path`.
pub fn load_code(path: &str) -> String {
    let quoted = path.replace('\\', "\\\\").replace('"', "\\\"");
    format!("load(\"{quoted}\", envir = globalenv())")
}

#[derive(Debug, Default)]
enum Job {
    #[default]
    Idle,
    /// R was asked to save, after this command.
    Asked(QueryId, CommandId),
    /// R saved; its file is being read, after this command.
    Reading(CommandId),
}

/// What a look at the job found.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    /// The workspace is in the browser's database.
    Kept,
    /// The workspace is empty: nothing is kept.
    Emptied,
    /// It could not be kept, and why.
    Problem(String),
}

#[derive(Debug, Default)]
pub struct WorkspaceKeep {
    job: Job,
    /// The newest command whose effects are kept.
    saved: CommandId,
    /// The time (seconds) a save last began.
    began: f64,
    /// The plots of Results, as bytes (`None`: could not be read).
    plots: HashMap<PathBuf, Option<Vec<u8>>>,
    /// The newest command, and how many plots, in the Results last kept.
    results_saved: (CommandId, usize),
    /// The time (seconds) Results were last kept.
    results_began: f64,
}

impl WorkspaceKeep {
    /// Keeps History and Results (the text, tables and plots shown) in the
    /// browser's database once R is idle and something has changed. True
    /// when it wrote them. Called every frame while R is ready.
    pub fn keep_results(&mut self, engine: &mut Engine, now: f64, newest: CommandId) -> bool {
        let paths = engine.plot_paths();
        for path in &paths {
            if !self.plots.contains_key(path) {
                match engine.read_written(path, MAX_PLOT_BYTES) {
                    FileTake::Later => {}
                    FileTake::Bytes(bytes) => {
                        self.plots.insert(path.clone(), Some(bytes));
                    }
                    FileTake::TooLarge | FileTake::Failed(_) => {
                        self.plots.insert(path.clone(), None);
                    }
                }
            }
        }
        let waiting = paths.iter().any(|p| !self.plots.contains_key(p));
        let known = self.plots.values().filter(|p| p.is_some()).count();
        let wait = now >= self.results_began && now - self.results_began < EVERY;
        if waiting || wait || !engine.is_quiet() || self.results_saved == (newest, known) {
            return false;
        }
        if newest == 0 && known == 0 {
            return false;
        }
        self.results_began = now;
        self.results_saved = (newest, known);
        let bytes = engine.keep_results(&|p| self.plots.get(p).cloned().flatten());
        crate::platform::blob_put(RESULTS_KEY, bytes);
        true
    }

    /// Called every frame while R is ready. `newest` is the newest command in
    /// the history; `now` is in seconds.
    pub fn tick(&mut self, engine: &mut Engine, now: f64, newest: CommandId) -> Step {
        loop {
            match std::mem::take(&mut self.job) {
                Job::Idle => {
                    let wait = now >= self.began && now - self.began < EVERY;
                    if newest == self.saved || !engine.is_quiet() || wait {
                        return Step::Nothing;
                    }
                    self.began = now;
                    self.job = Job::Asked(engine.query(SAVE_CODE), newest);
                    return Step::Nothing;
                }
                Job::Asked(id, command) => {
                    let Some(answer) = engine.query_result(id) else {
                        self.job = Job::Asked(id, command);
                        return Step::Nothing;
                    };
                    self.saved = command;
                    if !answer.ok {
                        return Step::Problem(
                            "R could not save your data for the browser to keep.".into(),
                        );
                    }
                    if answer.text.trim() == "empty" {
                        return Step::Emptied;
                    }
                    self.job = Job::Reading(command);
                }
                Job::Reading(command) => match engine.read_written(Path::new(FILE), MAX_BYTES) {
                    FileTake::Later => {
                        self.job = Job::Reading(command);
                        return Step::Nothing;
                    }
                    FileTake::Bytes(bytes) => {
                        crate::platform::blob_put(KEY, bytes);
                        return Step::Kept;
                    }
                    FileTake::TooLarge => {
                        return Step::Problem(format!(
                            "Your data is over {} MB, too large for the browser to keep; \
                                 the script is still kept.",
                            MAX_BYTES / 1_000_000
                        ));
                    }
                    FileTake::Failed(why) => {
                        return Step::Problem(format!(
                            "The browser could not read your data from R to keep it: {why}"
                        ));
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_load_code_quotes_its_path() {
        assert_eq!(
            load_code("/home/web_user/uploads/rcraft-workspace.RData"),
            "load(\"/home/web_user/uploads/rcraft-workspace.RData\", envir = globalenv())"
        );
        assert!(load_code("a\"b\\c").contains("a\\\"b\\\\c"));
    }

    #[test]
    fn sizes_are_said_in_kb_then_mb() {
        assert_eq!(size_words(194), "1 KB");
        assert_eq!(size_words(52_000), "52 KB");
        assert_eq!(size_words(12_345_678), "12.3 MB");
    }

    #[test]
    fn the_save_code_writes_where_the_reader_looks() {
        assert!(SAVE_CODE.contains(FILE));
    }
}
