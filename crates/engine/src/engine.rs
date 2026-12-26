//! The engine: one R session plus the history, results and transcript that
//! the interface reads. The interface stays thin (AGENTS.md section 3): it
//! calls [`Engine::submit`] and [`Engine::poll`] and draws what it finds.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rcraft_core::platform::Instant;

use rcraft_rdata::{BridgeError, Decoder, Table};
use rcraft_rhost::{
    Event, FileTake, InterruptOutcome, Limit, RunStatus, Session, SessionConfig, SessionError,
    Stream,
};
use rcraft_rproto::RunId;

use crate::rsession::{RSession, WebSession};

use crate::history::{CommandId, History, Outcome, Source};
use crate::results::{Item, Results};
use crate::transcript::Transcript;
use crate::workspace::{
    parse_listing, parse_working_dir, WorkspaceItem, AUTO_REFRESH_CELLS, LISTING_R,
};

/// The most events handled in one [`Engine::poll`], so a flood of output
/// cannot freeze an interface that polls once per frame.
const MAX_EVENTS_PER_POLL: usize = 500;

/// How long a new command waits for a hidden query to end.
const INTERNAL_WAIT: Duration = Duration::from_secs(30);

/// Most text kept from a hidden query's output.
const MAX_INTERNAL_BYTES: usize = 4 * 1024 * 1024;

/// While a script runs (a do-file, line after line), the workspace is listed
/// and watched tables brought over at most this often, not after each line:
/// each listing is a trip to R, and a watched table a copy of it.
const SCRIPT_REFRESH: Duration = Duration::from_millis(250);
/// How long a poll spends decoding a table that has come in: the window
/// draws between, so a big table does not freeze it.
const DECODE_SLICE: Duration = Duration::from_millis(40);
/// Values decoded between looks at the clock (text values; see
/// [`Decoder::step`]).
const DECODE_PIECE: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineError {
    /// Nothing but whitespace was submitted.
    Empty,
    Session(SessionError),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::Empty => write!(f, "there is nothing to run"),
            EngineError::Session(e) => write!(f, "{e}"),
        }
    }
}

impl From<SessionError> for EngineError {
    fn from(e: SessionError) -> Self {
        EngineError::Session(e)
    }
}

/// What a call to [`Engine::poll`] found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Polled {
    /// Results, history or the log changed: redraw.
    pub changed: bool,
    /// The command that was running has ended.
    pub finished: Option<CommandId>,
    /// The workspace listing or a watched table changed.
    pub data_changed: bool,
}

pub struct Engine {
    session: Box<dyn RSession>,
    history: History,
    results: Results,
    transcript: Transcript,
    /// The command in flight, with the run id R knows it by.
    current: Option<(RunId, CommandId)>,
    /// The newest command, for notes that arrive after it has finished.
    last_command: Option<CommandId>,
    /// A hidden query in flight (the workspace listing, a table fetch).
    internal: Option<InternalRun>,
    /// A command sent while a hidden query was still running, where R's
    /// answers cannot be waited for (the browser): it runs as soon as the
    /// query ends, before any other hidden query, as desktop's short wait does.
    waiting: Option<(CommandId, String)>,
    workspace: Vec<WorkspaceItem>,
    /// The folder R is working in, as of the last listing.
    working_dir: Option<String>,
    /// The workspace may have changed since it was last listed.
    stale: bool,
    /// Data frames the interface wants kept up to date.
    watched: BTreeSet<String>,
    tables: BTreeMap<String, Table>,
    table_errors: BTreeMap<String, String>,
    fetch_queue: VecDeque<String>,
    /// Tables R has written whose file is still being read (in a browser,
    /// R's files are reached only by asking): the name and the file.
    reading: Vec<(String, PathBuf)>,
    /// Tables whose file has come and is being decoded, a piece each poll.
    decoding: Vec<(String, Decoder)>,
    /// Questions the interface asked R, waiting their turn.
    query_queue: VecDeque<(QueryId, String)>,
    /// Questions that need nothing from the user's R ([`Engine::query_background`]),
    /// not yet sent anywhere.
    background_queue: VecDeque<(QueryId, String)>,
    /// The background question the helper R is answering (browser edition).
    background: Option<BackgroundRun>,
    query_results: BTreeMap<QueryId, QueryResult>,
    next_query: QueryId,
    /// When the workspace was last marked for listing after a command.
    refreshed: Option<Instant>,
    /// A script's command ended and its listing waits for [`SCRIPT_REFRESH`].
    deferred: bool,
}

/// Names a question asked with [`Engine::query`].
pub type QueryId = u64;

/// R's answer to a question: what it printed, or the error message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryResult {
    pub ok: bool,
    pub text: String,
}

/// Most answers kept.
const MAX_QUERY_RESULTS: usize = 32;

/// A background question the helper R is answering.
struct BackgroundRun {
    id: QueryId,
    /// What was asked, to ask the user's R if the helper cannot answer.
    code: String,
    run: RunId,
    out: String,
    failed: bool,
}

/// A query the engine runs for itself. Its output never reaches the history,
/// the log or the Results window.
struct InternalRun {
    run: RunId,
    kind: InternalKind,
    out: String,
    failed: bool,
}

enum InternalKind {
    Query(QueryId),
    Listing,
    Fetch { name: String, path: PathBuf },
}

impl Engine {
    /// Starts R (desktop: a child process) and waits until it is ready.
    pub fn start(config: SessionConfig) -> Result<Engine, SessionError> {
        Ok(Engine::with_session(Box::new(Session::start(config)?)))
    }

    /// The browser edition: starts R (webR) without blocking the page
    /// (P8.5.1). On desktop it says that webR is for browsers.
    pub async fn start_web(config: SessionConfig) -> Result<Engine, SessionError> {
        let helper = rcraft_rweb::Helper::new(config.clone());
        Ok(Engine::with_session(Box::new(WebSession::new(
            rcraft_rweb::start(config).await?,
            helper,
        ))))
    }

    /// An engine over any R session (the `RSession` seam, P8.5.2).
    pub fn with_session(session: Box<dyn RSession>) -> Engine {
        Engine {
            session,
            history: History::new(),
            results: Results::new(),
            transcript: Transcript::new(),
            current: None,
            last_command: None,
            internal: None,
            waiting: None,
            workspace: Vec::new(),
            working_dir: None,
            stale: true,
            watched: BTreeSet::new(),
            tables: BTreeMap::new(),
            table_errors: BTreeMap::new(),
            fetch_queue: VecDeque::new(),
            reading: Vec::new(),
            decoding: Vec::new(),
            query_queue: VecDeque::new(),
            background_queue: VecDeque::new(),
            background: None,
            query_results: BTreeMap::new(),
            next_query: 1,
            refreshed: None,
            deferred: false,
        }
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn results(&self) -> &Results {
        &self.results
    }

    pub fn r_version(&self) -> &str {
        self.session.r_version()
    }

    /// RCraft's own package library for this session's R version (where
    /// installs go), as a path R understands (forward slashes).
    pub fn library(&self) -> Option<String> {
        self.session
            .library()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
    }

    /// A command is running, or waiting its turn behind a hidden query.
    pub fn is_busy(&self) -> bool {
        self.current.is_some() || self.waiting.is_some()
    }

    pub fn is_running(&self) -> bool {
        self.session.is_running()
    }

    /// The session log as text.
    pub fn log_text(&self) -> &str {
        self.transcript.log_text()
    }

    /// The code that ran without error, as an R script.
    pub fn script_text(&self) -> String {
        self.transcript.script_text()
    }

    /// The code that ran without error as a Quarto or R Markdown document
    /// (P7.4), one chunk a command.
    pub fn document_text(&self, kind: crate::transcript::DocKind, title: &str) -> String {
        self.transcript.document_text(kind, title)
    }

    /// Also write the log to a file from now on.
    pub fn log_to(&mut self, path: &Path) -> std::io::Result<()> {
        self.transcript.log_to(path)
    }

    pub fn stop_logging(&mut self) {
        self.transcript.stop_logging();
    }

    /// Runs `code` as a new command. Returns at once; call [`Engine::poll`]
    /// to collect the result.
    pub fn submit(&mut self, source: Source, code: &str) -> Result<CommandId, EngineError> {
        if code.trim().is_empty() {
            return Err(EngineError::Empty);
        }
        // a hidden query is short; let it end rather than refuse the command.
        // A browser cannot wait (R's answer arrives only after this returns):
        // there it takes what has come, and a query still going keeps the
        // command waiting its turn.
        let limit = Instant::now() + INTERNAL_WAIT;
        while self.internal.is_some() && Instant::now() < limit {
            self.drain(Duration::from_millis(50));
            if !self.session.can_wait() {
                break;
            }
        }
        if self.internal.is_some()
            && !self.session.can_wait()
            && self.current.is_none()
            && self.waiting.is_none()
            && self.session.is_running()
        {
            let id = self.history.push(source, code);
            self.results.begin(id);
            self.transcript.command(code);
            self.waiting = Some((id, code.to_string()));
            self.last_command = Some(id);
            return Ok(id);
        }
        // ask R first, so a refused command (busy, not running) leaves no trace
        let run = self.session.run(code)?;
        let id = self.history.push(source, code);
        self.results.begin(id);
        self.transcript.command(code);
        self.current = Some((run, id));
        self.last_command = Some(id);
        Ok(id)
    }

    /// Records a command that RCraft answered itself, without R (the `rc`
    /// commands): `shown` is the line the user typed, `text` what to show under
    /// it. It appears in History, Results and the log like any command; in the
    /// script it is a comment, so a saved script stays valid R.
    pub fn echo(&mut self, shown: &str, text: &str, outcome: Outcome) -> CommandId {
        let id = self.history.push(Source::Typed, shown);
        self.results.begin(id);
        self.transcript.command(shown);
        if !text.is_empty() {
            let item = Item::Text {
                stream: Stream::Stdout,
                text: if text.ends_with('\n') {
                    text.to_string()
                } else {
                    format!("{text}\n")
                },
                table: None,
            };
            self.transcript.item(&item);
            self.results.add(id, item);
        }
        self.history.set_outcome(id, outcome);
        self.results.finish(id, outcome);
        let comment = format!("# {}", shown.trim().replace('\n', "\n# "));
        self.transcript.finished(&Source::Typed, &comment, outcome);
        id
    }

    /// Takes in what R has produced, waiting up to `wait` for the first
    /// event.
    pub fn poll(&mut self, wait: Duration) -> Polled {
        let mut polled = self.drain(wait);
        let before = (
            self.workspace.len(),
            self.tables.len(),
            self.table_errors.len(),
        );
        self.collect_reads();
        self.decode_some();
        self.start_internal();
        if before
            != (
                self.workspace.len(),
                self.tables.len(),
                self.table_errors.len(),
            )
        {
            polled.data_changed = true;
        }
        polled
    }

    /// Handles the events that are ready, waiting up to `wait` for the first.
    fn drain(&mut self, wait: Duration) -> Polled {
        let mut polled = Polled::default();
        if self.drain_background() {
            polled.changed = true;
        }
        let mut wait = wait;
        for _ in 0..MAX_EVENTS_PER_POLL {
            let Some(event) = self.session.next_event(wait) else {
                break;
            };
            wait = Duration::ZERO;
            let (workspace, tables, errors) = (
                self.workspace.len(),
                self.tables.len(),
                self.table_errors.len(),
            );
            if let Some(id) = self.apply(event) {
                polled.finished = Some(id);
            }
            if self.internal.is_none() || self.current.is_some() {
                polled.changed = true;
            }
            if (workspace, tables, errors)
                != (
                    self.workspace.len(),
                    self.tables.len(),
                    self.table_errors.len(),
                )
            {
                polled.data_changed = true;
                polled.changed = true;
            }
        }
        polled
    }

    /// The objects in R's workspace, as of the last listing.
    /// Sets the folder a restarted R starts in (see `Session::set_working_dir`).
    pub fn set_start_folder(&mut self, dir: Option<std::path::PathBuf>) {
        self.session.set_working_dir(dir);
    }

    /// P8.5.3l: reads a file R wrote (at most `max` bytes) and deletes it,
    /// so the browser edition can hand it to the user as a download. In a
    /// browser the bytes come on a later call ([`FileTake::Later`]).
    pub fn take_written(&mut self, path: &std::path::Path, max: u64) -> FileTake {
        self.session.take_file(path, max)
    }

    /// P8.5.4a: reads a file R wrote (at most `max` bytes) and leaves it, as
    /// the plot pages the Graph tab shows. In a browser the bytes come on a
    /// later call ([`FileTake::Later`]).
    pub fn read_written(&mut self, path: &std::path::Path, max: u64) -> FileTake {
        self.session.read_file(path, max)
    }

    /// The folder R is working in (what `getwd()` says), once the first
    /// listing of the workspace has come; it follows `setwd()`.
    pub fn working_dir(&self) -> Option<&str> {
        self.working_dir.as_deref()
    }

    pub fn workspace(&self) -> &[WorkspaceItem] {
        &self.workspace
    }

    /// Asks for the workspace to be listed again, and watched tables brought
    /// over again, as soon as R is free.
    pub fn refresh(&mut self) {
        self.stale = true;
        let names: Vec<String> = self.watched.iter().cloned().collect();
        for name in names {
            self.queue_fetch(&name);
        }
    }

    /// Keeps the data frame `name` brought over and up to date. It arrives
    /// through later calls to [`Engine::poll`]; see [`Engine::table`].
    pub fn watch(&mut self, name: &str) {
        if self.watched.insert(name.to_string()) {
            self.table_errors.remove(name);
            self.queue_fetch(name);
        }
    }

    /// Stops keeping `name`, and frees it.
    pub fn unwatch(&mut self, name: &str) {
        self.watched.remove(name);
        self.tables.remove(name);
        self.table_errors.remove(name);
        self.fetch_queue.retain(|n| n != name);
        self.decoding.retain(|(n, _)| n != name);
    }

    /// Asks R to run `code` out of sight and keep what it prints. The answer
    /// arrives through later calls to [`Engine::poll`]; see
    /// [`Engine::query_result`]. Nothing reaches the history, log or Results.
    pub fn query(&mut self, code: &str) -> QueryId {
        let id = self.next_query;
        self.next_query += 1;
        self.query_queue.push_back((id, code.to_string()));
        // at once if R is free, not at the next poll: a do-file's questions
        // come one after another
        self.start_internal();
        id
    }

    /// As [`Engine::query`], for a question that needs nothing from the
    /// user's objects or packages installed since R started (help text, a
    /// package's manual). While the user's R is free it is asked there, as
    /// any query; while it runs a command, the browser edition's helper R
    /// answers it, so the question neither waits for the command nor makes
    /// the next one wait. Where there is no helper (desktop) it waits.
    pub fn query_background(&mut self, code: &str) -> QueryId {
        let id = self.next_query;
        self.next_query += 1;
        self.background_queue.push_back((id, code.to_string()));
        self.start_internal();
        id
    }

    /// The answer to a question, once R has given it.
    pub fn query_result(&self, id: QueryId) -> Option<&QueryResult> {
        self.query_results.get(&id)
    }

    /// The data frame `name` as last brought over.
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.get(name)
    }

    /// How far a table that has come in is decoded, from 0 to 1; `None` when
    /// none is being decoded.
    pub fn table_progress(&self, name: &str) -> Option<f32> {
        self.decoding
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d.progress())
    }

    /// Why `name` could not be brought over, if it could not.
    pub fn table_error(&self, name: &str) -> Option<&str> {
        self.table_errors.get(name).map(String::as_str)
    }

    /// True while R runs a command or a hidden query, or one is waiting, or a
    /// table R has written is still on its way (in the browser the file comes
    /// a moment after R has finished).
    pub fn is_working(&self) -> bool {
        self.current.is_some()
            || self.waiting.is_some()
            || self.internal.is_some()
            || self.stale
            || !self.fetch_queue.is_empty()
            || !self.query_queue.is_empty()
            || !self.background_queue.is_empty()
            || self.background.is_some()
            || !self.reading.is_empty()
            || !self.decoding.is_empty()
    }

    /// A script's listing is waiting its turn (see [`Engine::is_working`],
    /// which does not count it): keep polling, so it comes.
    pub fn refresh_waiting(&self) -> bool {
        self.deferred
    }

    /// Nothing running or waiting, and the workspace listed since the last
    /// command: what is listed is what R has.
    pub fn is_quiet(&self) -> bool {
        !self.is_working() && !self.deferred
    }

    fn queue_fetch(&mut self, name: &str) {
        if !self.fetch_queue.iter().any(|n| n == name) {
            self.fetch_queue.push_back(name.to_string());
        }
    }

    /// Starts the command waiting its turn, or else the next hidden query,
    /// if R is free.
    fn start_internal(&mut self) {
        self.start_background();
        if self.deferred && self.refreshed.is_none_or(|t| t.elapsed() >= SCRIPT_REFRESH) {
            self.after_command();
        }
        if self.current.is_none() && self.internal.is_none() {
            if let Some((id, code)) = self.waiting.take() {
                match self.session.run(&code) {
                    Ok(run) => self.current = Some((run, id)),
                    Err(e) => {
                        self.add(id, Item::Notice(e.to_string()));
                        self.finish(id, Outcome::Error);
                    }
                }
                return;
            }
        }
        if self.current.is_some() || self.internal.is_some() || !self.session.is_running() {
            return;
        }
        let (kind, code) = if let Some((id, code)) = self.query_queue.pop_front() {
            (InternalKind::Query(id), code)
        } else if let Some(name) = self.fetch_queue.pop_front() {
            let path = crate::scratch_path(&format!("table-{}.rcb", next_table_number()));
            let variable = format!(
                "get({}, envir = globalenv())",
                rcraft_rdata::r_string(&name)
            );
            let code =
                rcraft_rdata::write_code(&variable, &path.to_string_lossy().replace('\\', "/"));
            (InternalKind::Fetch { name, path }, code)
        } else if self.stale {
            self.stale = false;
            (InternalKind::Listing, LISTING_R.to_string())
        } else {
            return;
        };
        match self.session.run(&code) {
            Ok(run) => {
                self.internal = Some(InternalRun {
                    run,
                    kind,
                    out: String::new(),
                    failed: false,
                });
            }
            Err(_) => {
                // R is busy or gone; try again on a later poll
                match kind {
                    InternalKind::Listing => self.stale = true,
                    InternalKind::Query(id) => self.query_queue.push_front((id, code)),
                    InternalKind::Fetch { name, .. } => self.fetch_queue.push_front(name),
                }
            }
        }
    }

    /// Sends the background questions where they are answered soonest: to the
    /// user's R while it is free (so an answer sees what that R sees), to the
    /// helper R while it is busy with a command.
    fn start_background(&mut self) {
        if self.background_queue.is_empty() {
            return;
        }
        let free = self.current.is_none() && self.waiting.is_none() && self.internal.is_none();
        if free || !self.session.is_running() {
            while let Some(question) = self.background_queue.pop_front() {
                self.query_queue.push_back(question);
            }
            return;
        }
        if self.background.is_some() {
            return;
        }
        let Some((id, code)) = self.background_queue.pop_front() else {
            return;
        };
        let started = self
            .session
            .background()
            .and_then(|helper| helper.run(&code).ok());
        match started {
            Some(run) => {
                self.background = Some(BackgroundRun {
                    id,
                    code,
                    run,
                    out: String::new(),
                    failed: false,
                });
            }
            // no helper yet (it starts when asked for), or it is busy: the
            // question waits, and goes to the user's R if that frees first
            None => self.background_queue.push_front((id, code)),
        }
    }

    /// Takes in what the helper R has answered. True when something changed.
    fn drain_background(&mut self) -> bool {
        let Some(mut run) = self.background.take() else {
            return false;
        };
        let mut finished = false;
        match self.session.background() {
            Some(helper) => {
                for _ in 0..MAX_EVENTS_PER_POLL {
                    let Some(event) = helper.next_event(Duration::ZERO) else {
                        break;
                    };
                    match event {
                        Event::Output {
                            run: r,
                            stream: Stream::Stdout,
                            text,
                        } if r == run.run && run.out.len() < MAX_INTERNAL_BYTES => {
                            run.out.push_str(&text);
                        }
                        Event::Table { run: r, text, .. }
                            if r == run.run && run.out.len() < MAX_INTERNAL_BYTES =>
                        {
                            run.out.push_str(&text);
                        }
                        Event::Error {
                            run: r, message, ..
                        } if r == run.run => {
                            run.failed = true;
                            run.out = message;
                        }
                        Event::Truncated { run: r } | Event::LimitReached { run: r, .. }
                            if r == run.run =>
                        {
                            run.failed = true;
                        }
                        Event::Finished { run: r, status } if r == run.run => {
                            run.failed |= status != RunStatus::Ok;
                            finished = true;
                            break;
                        }
                        Event::Exited { .. } => {
                            run.failed = true;
                            finished = true;
                            break;
                        }
                        _ => {}
                    }
                }
            }
            // the helper is gone: the question fails
            None => {
                run.failed = true;
                finished = true;
            }
        }
        if !finished {
            self.background = Some(run);
        } else if run.failed {
            // the helper does not see what the user's R sees (a package
            // installed since it started, say): the user's R is asked, so
            // the helper only ever makes an answer come sooner
            self.query_queue.push_back((run.id, run.code));
        } else {
            self.keep_answer(run.id, true, run.out);
        }
        finished
    }

    fn keep_answer(&mut self, id: QueryId, ok: bool, text: String) {
        self.query_results.insert(id, QueryResult { ok, text });
        while self.query_results.len() > MAX_QUERY_RESULTS {
            self.query_results.pop_first();
        }
    }

    /// A hidden query ended: use what it found.
    fn finish_internal(&mut self, done: InternalRun) {
        match done.kind {
            InternalKind::Query(id) => self.keep_answer(id, !done.failed, done.out),
            InternalKind::Listing => {
                if !done.failed {
                    self.workspace = parse_listing(&done.out);
                    self.working_dir = parse_working_dir(&done.out);
                    // a watched object that is gone or no longer a data frame
                    let gone: Vec<String> = self
                        .watched
                        .iter()
                        .filter(|n| {
                            !self
                                .workspace
                                .iter()
                                .any(|w| &w.name == *n && w.is_data_frame())
                        })
                        .cloned()
                        .collect();
                    for name in gone {
                        self.tables.remove(&name);
                        self.table_errors
                            .insert(name, "this is no longer a data frame".to_string());
                    }
                }
            }
            InternalKind::Fetch { name, path } => {
                if !self.watched.contains(&name) {
                    self.session.delete_file(&path);
                } else if done.failed {
                    let why = fetch_failed(done.out.trim());
                    self.tables.remove(&name);
                    self.table_errors.insert(name, why);
                    self.session.delete_file(&path);
                } else {
                    self.reading.push((name, path));
                    self.collect_reads();
                }
            }
        }
    }

    /// Stops the command in flight. See [`InterruptOutcome`]; on Windows the
    /// session is stopped and [`Engine::restart`] is needed.
    pub fn interrupt(&mut self) -> InterruptOutcome {
        // a command still waiting its turn is simply not started
        if self.current.is_none() {
            if let Some((id, _)) = self.waiting.take() {
                self.add(id, Item::Notice("stopped before it started".into()));
                self.finish(id, Outcome::Interrupted);
                return InterruptOutcome::Signalled;
            }
        }
        self.session.interrupt()
    }

    /// A fresh R session. History, results and the log are kept; the objects
    /// in R are gone.
    pub fn restart(&mut self) -> Result<(), SessionError> {
        self.session.restart()?;
        self.current = None;
        if let Some((id, _)) = self.waiting.take() {
            self.finish(id, Outcome::Interrupted);
        }
        self.drop_internal();
        self.reading.clear();
        self.decoding.clear();
        self.workspace.clear();
        self.tables.clear();
        self.table_errors.clear();
        self.stale = true;
        self.deferred = false;
        let names: Vec<String> = self.watched.iter().cloned().collect();
        self.fetch_queue.clear();
        self.query_queue.clear();
        self.background_queue.clear();
        self.background = None;
        self.query_results.clear();
        for name in names {
            self.queue_fetch(&name);
        }
        self.transcript.item(&Item::Notice(
            "R was restarted; objects from before are gone".into(),
        ));
        Ok(())
    }

    /// A new R after the old one stopped (it quit, died or was ended): as
    /// [`Engine::restart`], with a plain note of what happened and what is kept.
    pub fn restart_after_stop(&mut self) -> Result<(), SessionError> {
        self.restart()?;
        let note = "RCraft started a new R by itself. Your script, results and history are kept; \
                    the objects in R are gone.";
        match self.last_command {
            Some(command) => self.add(command, Item::Notice(note.into())),
            None => self.transcript.item(&Item::Notice(note.into())),
        }
        Ok(())
    }

    /// P8.5.5b: History and Results as bytes for the browser edition to keep
    /// (see [`crate::results_keep`]). `png` gives a plot's bytes by its path.
    pub fn keep_results(&self, png: &dyn Fn(&std::path::Path) -> Option<Vec<u8>>) -> Vec<u8> {
        crate::results_keep::dump(&self.history, &self.results, png)
    }

    /// P8.5.5b: the paths of the plots in Results, oldest first.
    pub fn plot_paths(&self) -> Vec<std::path::PathBuf> {
        self.results
            .blocks()
            .iter()
            .flat_map(|b| b.items.iter())
            .filter_map(|i| match i {
                Item::Plot { path } => Some(path.clone()),
                _ => None,
            })
            .collect()
    }

    /// P8.5.5b: puts back the History and Results [`Engine::keep_results`]
    /// made. `put_plot` gives a plot to R's file system and answers with the
    /// path R reads it at. False when the bytes are not a kept result set.
    pub fn restore_results(
        &mut self,
        bytes: &[u8],
        put_plot: &mut dyn FnMut(&str, &[u8]) -> Option<std::path::PathBuf>,
    ) -> bool {
        let Some(kept) = crate::results_keep::parse(bytes) else {
            return false;
        };
        crate::results_keep::restore(&mut self.history, &mut self.results, kept, put_plot);
        true
    }

    /// Clears the Results window (the history and log are kept).
    pub fn clear_results(&mut self) {
        self.results.clear();
    }

    /// Handles one event. Returns the command id if it was the end of one.
    fn apply(&mut self, event: Event) -> Option<CommandId> {
        if let Event::Exited { code } = &event {
            let note = match code {
                Some(c) => format!("R has stopped (exit code {c})"),
                None => "R has stopped".to_string(),
            };
            if let Some(command) = self.current.map(|c| c.1).or(self.last_command) {
                self.add(command, Item::Notice(note));
            }
            return None;
        }
        if self.take_internal_event(&event) {
            return None;
        }
        let (run, command) = self.current?;
        let item = match event {
            Event::Started { .. } => return None,
            Event::Output {
                run: r,
                stream,
                text,
            } if r == run => Item::Text {
                stream,
                text,
                table: None,
            },
            Event::Warning { run: r, message } if r == run => Item::Warning(message),
            Event::Error {
                run: r,
                message,
                call,
            } if r == run => Item::Error { message, call },
            Event::Plot { run: r, path } if r == run => Item::Plot { path },
            Event::Table {
                run: r,
                table,
                text,
            } if r == run => Item::Text {
                stream: Stream::Stdout,
                text,
                table: Some(table),
            },
            Event::Truncated { run: r } if r == run => {
                Item::Notice("output cut off: more than the limit was printed".into())
            }
            Event::LimitReached { run: r, limit } if r == run => Item::Notice(match limit {
                Limit::Time => "stopped: the command ran longer than the time limit".into(),
                Limit::Memory => {
                    "stopped: R used more memory than the limit; restart the session".into()
                }
            }),
            Event::Finished { run: r, status } if r == run => {
                let outcome = match status {
                    RunStatus::Ok => Outcome::Ok,
                    RunStatus::Error => Outcome::Error,
                    RunStatus::Interrupted => Outcome::Interrupted,
                    RunStatus::Crashed => Outcome::Crashed,
                };
                self.finish(command, outcome);
                return Some(command);
            }
            _ => return None,
        };
        self.add(command, item);
        None
    }

    /// Gives an event to the hidden query it belongs to, if any.
    fn take_internal_event(&mut self, event: &Event) -> bool {
        let Some(internal) = self.internal.as_mut() else {
            return false;
        };
        let run = match event {
            Event::Started { run }
            | Event::Output { run, .. }
            | Event::Warning { run, .. }
            | Event::Error { run, .. }
            | Event::Truncated { run }
            | Event::LimitReached { run, .. }
            | Event::Plot { run, .. }
            | Event::Table { run, .. }
            | Event::Finished { run, .. } => *run,
            Event::Exited { .. } => return false,
        };
        if run != internal.run {
            return false;
        }
        match event {
            Event::Output {
                stream: Stream::Stdout,
                text,
                ..
            } if internal.out.len() < MAX_INTERNAL_BYTES => internal.out.push_str(text),
            Event::Table { text, .. } if internal.out.len() < MAX_INTERNAL_BYTES => {
                internal.out.push_str(text)
            }
            Event::Error { message, .. } => {
                internal.failed = true;
                // an R error is the reason, shown if the table cannot come over
                internal.out = message.clone();
            }
            Event::Truncated { .. } | Event::LimitReached { .. } => internal.failed = true,
            Event::Finished { status, .. } => {
                if *status != RunStatus::Ok {
                    internal.failed = true;
                }
                if let Some(done) = self.internal.take() {
                    self.finish_internal(done);
                }
            }
            _ => {}
        }
        true
    }

    /// Reads the table files R has written, as far as they can be read now,
    /// and takes in the tables.
    fn collect_reads(&mut self) {
        let mut left = Vec::new();
        for (name, path) in std::mem::take(&mut self.reading) {
            let read = match self.session.take_file(&path, rcraft_rdata::MAX_FILE_BYTES) {
                FileTake::Later => {
                    left.push((name, path));
                    continue;
                }
                FileTake::Bytes(bytes) => match Decoder::new(bytes) {
                    Ok(decoder) => {
                        if self.watched.contains(&name) {
                            self.decoding.retain(|(n, _)| n != &name);
                            self.decoding.push((name, decoder));
                        }
                        continue;
                    }
                    Err(e) => Err(e),
                },
                FileTake::TooLarge => Err(BridgeError::TooLarge("the table file")),
                FileTake::Failed(why) => Err(BridgeError::Io(why)),
            };
            if !self.watched.contains(&name) {
                continue;
            }
            match read {
                Ok(table) => {
                    self.table_errors.remove(&name);
                    self.tables.insert(name, table);
                }
                Err(e) => {
                    self.tables.remove(&name);
                    self.table_errors.insert(name, e.to_string());
                }
            }
        }
        self.reading = left;
    }

    /// Decodes the tables that have come in, for about [`DECODE_SLICE`] a
    /// poll, so the window keeps drawing while a big one is taken in.
    fn decode_some(&mut self) {
        if self.decoding.is_empty() {
            return;
        }
        let until = Instant::now() + DECODE_SLICE;
        let mut left = Vec::new();
        for (name, mut decoder) in std::mem::take(&mut self.decoding) {
            // each table gets at least one piece, so all of them move on
            let done = loop {
                match decoder.step(DECODE_PIECE) {
                    Ok(None) if Instant::now() < until => {}
                    Ok(None) => break None,
                    Ok(Some(table)) => break Some(Ok(table)),
                    Err(e) => break Some(Err(e)),
                }
            };
            match done {
                None => left.push((name, decoder)),
                Some(Ok(table)) => {
                    self.table_errors.remove(&name);
                    self.tables.insert(name, table);
                }
                Some(Err(e)) => {
                    self.tables.remove(&name);
                    self.table_errors.insert(name, e.to_string());
                }
            }
        }
        self.decoding = left;
    }

    /// Forgets a hidden query that can no longer finish (R was stopped).
    fn drop_internal(&mut self) {
        if let Some(InternalRun {
            kind: InternalKind::Fetch { path, .. },
            ..
        }) = self.internal.take()
        {
            self.session.delete_file(&path);
        }
    }

    fn add(&mut self, command: CommandId, item: Item) {
        self.transcript.item(&item);
        self.results.add(command, item);
    }

    fn finish(&mut self, command: CommandId, outcome: Outcome) {
        self.history.set_outcome(command, outcome);
        self.results.finish(command, outcome);
        if let Some(entry) = self.history.get(command) {
            let (source, code) = (entry.source.clone(), entry.code.clone());
            self.transcript.finished(&source, &code, outcome);
        }
        self.current = None;
        // the command may have changed the workspace and the tables; a
        // script's next line comes at once, so its listing may wait a little
        let script = self
            .history
            .get(command)
            .is_some_and(|e| e.source == Source::Script);
        if script && self.refreshed.is_some_and(|t| t.elapsed() < SCRIPT_REFRESH) {
            self.deferred = true;
        } else {
            self.after_command();
        }
    }

    /// Marks the workspace for listing and the watched tables for fetching.
    fn after_command(&mut self) {
        self.deferred = false;
        self.refreshed = Some(Instant::now());
        self.stale = true;
        let names: Vec<String> = self
            .watched
            .iter()
            .filter(|n| {
                self.workspace
                    .iter()
                    .find(|w| &w.name == *n)
                    .is_none_or(|w| w.cells() <= AUTO_REFRESH_CELLS)
            })
            .cloned()
            .collect();
        for name in names {
            self.queue_fetch(&name);
        }
    }
}

/// A number no other table file in this process has, so engines that share a
/// process (tests, several windows) never share a file.
fn next_table_number() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    COUNTER.fetch_add(1, Ordering::SeqCst)
}

/// Why R could not send a table to the window, in plain words: running out
/// of memory (a very big table, most often in the browser edition, where R
/// has about 2 GB) says what still works.
fn fetch_failed(why: &str) -> String {
    if why.is_empty() {
        return "R could not send this object".to_string();
    }
    let lower = why.to_ascii_lowercase();
    if lower.contains("could not allocate memory") || lower.contains("cannot allocate vector") {
        return "R ran out of memory bringing this table over, so it is not shown here. \
                The table is still in R: commands and models can use it. The desktop app \
                has more memory for very big tables."
            .to_string();
    }
    why.to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn running_out_of_memory_is_said_in_plain_words() {
        let r = "Error: 'R_Calloc' could not allocate memory (18326023 of 4 bytes)";
        assert!(super::fetch_failed(r).starts_with("R ran out of memory"));
        assert!(
            super::fetch_failed("Error: cannot allocate vector of size 2 Gb")
                .starts_with("R ran out of memory")
        );
        assert_eq!(super::fetch_failed(""), "R could not send this object");
        assert_eq!(super::fetch_failed("Error: other"), "Error: other");
    }

    use super::*;
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

    /// A stand-in for webR: R's answers cannot be waited for, one run at a
    /// time, and the test says when each run ends.
    #[derive(Default)]
    struct Fake {
        ran: Vec<String>,
        busy: bool,
        events: VecDeque<Event>,
        /// What each read of a table file gives, in turn.
        reads: VecDeque<FileTake>,
    }

    struct BrowserR(Arc<Mutex<Fake>>);

    fn lock(fake: &Mutex<Fake>) -> MutexGuard<'_, Fake> {
        fake.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl RSession for BrowserR {
        fn r_version(&self) -> &str {
            "R version 4.6.0"
        }
        fn library(&self) -> Option<&Path> {
            None
        }
        fn is_running(&self) -> bool {
            true
        }
        fn can_wait(&self) -> bool {
            false
        }
        fn run(&mut self, code: &str) -> Result<RunId, SessionError> {
            let mut fake = lock(&self.0);
            if fake.busy {
                return Err(SessionError::Busy);
            }
            fake.busy = true;
            fake.ran.push(code.to_string());
            Ok(fake.ran.len() as RunId)
        }
        fn next_event(&mut self, _wait: Duration) -> Option<Event> {
            lock(&self.0).events.pop_front()
        }
        fn set_working_dir(&mut self, _dir: Option<PathBuf>) {}
        fn interrupt(&mut self) -> InterruptOutcome {
            InterruptOutcome::Idle
        }
        fn restart(&mut self) -> Result<(), SessionError> {
            Ok(())
        }
        fn take_file(&mut self, _path: &Path, _max: u64) -> FileTake {
            lock(&self.0)
                .reads
                .pop_front()
                .unwrap_or(FileTake::Failed("no file".into()))
        }
        fn read_file(&mut self, path: &Path, max: u64) -> FileTake {
            self.take_file(path, max)
        }
        fn delete_file(&mut self, _path: &Path) {}
    }

    fn end_run(fake: &Mutex<Fake>, run: RunId) {
        let mut f = lock(fake);
        f.busy = false;
        f.events.push_back(Event::Finished {
            run,
            status: RunStatus::Ok,
        });
    }

    #[test]
    fn a_command_waits_its_turn_behind_a_hidden_query_in_the_browser() {
        let fake = Arc::new(Mutex::new(Fake::default()));
        let mut engine = Engine::with_session(Box::new(BrowserR(Arc::clone(&fake))));
        // the first poll lists the workspace, out of sight
        engine.poll(Duration::ZERO);
        assert_eq!(lock(&fake).ran.len(), 1);

        // a command while that is going: kept, not refused
        let submitted = engine.submit(Source::Typed, "1 + 1");
        assert!(submitted.is_ok(), "{submitted:?}");
        let id = submitted.unwrap_or_default();
        assert!(engine.is_busy());
        assert_eq!(engine.history().get(id).map(|e| e.outcome), Some(None));
        assert_eq!(lock(&fake).ran.len(), 1);

        // a second one while the first waits is refused, as on desktop
        assert!(engine.submit(Source::Typed, "2 + 2").is_err());

        // the listing ends: the command runs next, before any other query
        engine.query("cat(3)");
        end_run(&fake, 1);
        engine.poll(Duration::ZERO);
        assert_eq!(lock(&fake).ran.get(1).map(String::as_str), Some("1 + 1"));

        end_run(&fake, 2);
        engine.poll(Duration::ZERO);
        assert_eq!(
            engine.history().get(id).and_then(|e| e.outcome),
            Some(Outcome::Ok)
        );
        assert!(!engine.is_busy());
    }

    /// The browser's R with a helper R beside it (P8.5 phase 5a): the helper
    /// is up only when `ready` says so.
    struct WithHelper {
        main: BrowserR,
        helper: BrowserR,
        ready: Arc<Mutex<bool>>,
    }

    impl RSession for WithHelper {
        fn r_version(&self) -> &str {
            self.main.r_version()
        }
        fn library(&self) -> Option<&Path> {
            None
        }
        fn is_running(&self) -> bool {
            true
        }
        fn can_wait(&self) -> bool {
            false
        }
        fn run(&mut self, code: &str) -> Result<RunId, SessionError> {
            self.main.run(code)
        }
        fn next_event(&mut self, wait: Duration) -> Option<Event> {
            self.main.next_event(wait)
        }
        fn set_working_dir(&mut self, _dir: Option<PathBuf>) {}
        fn interrupt(&mut self) -> InterruptOutcome {
            InterruptOutcome::Idle
        }
        fn restart(&mut self) -> Result<(), SessionError> {
            Ok(())
        }
        fn take_file(&mut self, path: &Path, max: u64) -> FileTake {
            self.main.take_file(path, max)
        }
        fn read_file(&mut self, path: &Path, max: u64) -> FileTake {
            self.main.read_file(path, max)
        }
        fn delete_file(&mut self, _path: &Path) {}
        fn background(&mut self) -> Option<&mut dyn RSession> {
            if *self.ready.lock().unwrap_or_else(PoisonError::into_inner) {
                Some(&mut self.helper)
            } else {
                None
            }
        }
    }

    type Shared<T> = Arc<Mutex<T>>;

    fn with_helper() -> (Engine, Shared<Fake>, Shared<Fake>, Shared<bool>) {
        let main = Arc::new(Mutex::new(Fake::default()));
        let helper = Arc::new(Mutex::new(Fake::default()));
        let ready = Arc::new(Mutex::new(true));
        let engine = Engine::with_session(Box::new(WithHelper {
            main: BrowserR(Arc::clone(&main)),
            helper: BrowserR(Arc::clone(&helper)),
            ready: Arc::clone(&ready),
        }));
        (engine, main, helper, ready)
    }

    fn answer(fake: &Mutex<Fake>, run: RunId, text: &str) {
        let mut f = lock(fake);
        f.busy = false;
        f.events.push_back(Event::Output {
            run,
            stream: Stream::Stdout,
            text: text.to_string(),
        });
        f.events.push_back(Event::Finished {
            run,
            status: RunStatus::Ok,
        });
    }

    #[test]
    fn a_background_question_goes_to_the_helper_while_a_command_runs() {
        let (mut engine, main, helper, _) = with_helper();
        engine.poll(Duration::ZERO); // the listing starts on the user's R
        end_run(&main, 1);
        engine.poll(Duration::ZERO);
        let command = engine.submit(Source::Typed, "Sys.sleep(5)");
        assert!(command.is_ok(), "{command:?}");
        assert_eq!(lock(&main).ran.len(), 2);

        // help is asked for while that runs: the helper answers, the user's
        // R is not asked
        let q = engine.query_background("help text");
        assert_eq!(lock(&helper).ran, vec!["help text".to_string()]);
        assert_eq!(lock(&main).ran.len(), 2);
        assert!(engine.is_working());
        assert!(engine.query_result(q).is_none());
        answer(&helper, 1, "the help page");
        engine.poll(Duration::ZERO);
        let got = engine.query_result(q);
        assert_eq!(
            got.map(|r| (r.ok, r.text.as_str())),
            Some((true, "the help page"))
        );
        // the command is still running, unharmed
        assert!(engine.is_busy());
    }

    #[test]
    fn a_background_question_uses_the_users_r_when_that_is_free() {
        let (mut engine, main, helper, _) = with_helper();
        engine.poll(Duration::ZERO);
        end_run(&main, 1);
        engine.poll(Duration::ZERO);
        assert!(!engine.is_working());

        let q = engine.query_background("help text");
        assert_eq!(
            lock(&main).ran.get(1).map(String::as_str),
            Some("help text")
        );
        assert!(lock(&helper).ran.is_empty());
        answer(&main, 2, "from the user's R");
        engine.poll(Duration::ZERO);
        let got = engine.query_result(q);
        assert_eq!(got.map(|r| r.text.as_str()), Some("from the user's R"));
    }

    #[test]
    fn a_background_question_waits_for_a_helper_that_is_not_up_yet() {
        let (mut engine, main, helper, ready) = with_helper();
        *ready.lock().unwrap_or_else(PoisonError::into_inner) = false;
        engine.poll(Duration::ZERO);
        end_run(&main, 1);
        engine.poll(Duration::ZERO);
        let command = engine.submit(Source::Typed, "Sys.sleep(5)");
        assert!(command.is_ok(), "{command:?}");

        let q = engine.query_background("help text");
        assert!(lock(&helper).ran.is_empty());
        assert!(engine.is_working());
        // the helper comes up: the next poll sends it
        *ready.lock().unwrap_or_else(PoisonError::into_inner) = true;
        engine.poll(Duration::ZERO);
        assert_eq!(lock(&helper).ran, vec!["help text".to_string()]);
        answer(&helper, 1, "ok");
        engine.poll(Duration::ZERO);
        assert!(engine.query_result(q).is_some_and(|r| r.ok));
    }

    #[test]
    fn a_background_question_the_helper_cannot_answer_goes_to_the_users_r() {
        let (mut engine, main, helper, _) = with_helper();
        engine.poll(Duration::ZERO);
        end_run(&main, 1);
        engine.poll(Duration::ZERO);
        let command = engine.submit(Source::Typed, "Sys.sleep(5)");
        assert!(command.is_ok(), "{command:?}");
        let q = engine.query_background("help(nothing)");
        {
            let mut f = lock(&helper);
            f.busy = false;
            f.events.push_back(Event::Error {
                run: 1,
                message: "no help".into(),
                call: String::new(),
            });
            f.events.push_back(Event::Finished {
                run: 1,
                status: RunStatus::Error,
            });
        }
        engine.poll(Duration::ZERO);
        // not an answer yet: it waits for the user's R, which may know better
        assert!(engine.query_result(q).is_none());
        assert!(engine.is_working());
        end_run(&main, 2);
        engine.poll(Duration::ZERO);
        assert_eq!(
            lock(&main).ran.get(2).map(String::as_str),
            Some("help(nothing)")
        );
        answer(&main, 3, "found it");
        engine.poll(Duration::ZERO);
        let got = engine.query_result(q);
        assert_eq!(
            got.map(|r| (r.ok, r.text.as_str())),
            Some((true, "found it"))
        );
    }

    /// An empty table in R's columnar layout (see `rcraft_rdata::decode`).
    fn empty_table_file() -> Vec<u8> {
        let mut bytes = b"RCB1".to_vec();
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(&0i32.to_le_bytes());
        let body = bytes.len() as f64;
        bytes.extend_from_slice(b"RCBE");
        bytes.extend_from_slice(&body.to_le_bytes());
        bytes
    }

    #[test]
    fn a_table_still_on_its_way_counts_as_work_in_the_browser() {
        let fake = Arc::new(Mutex::new(Fake::default()));
        let mut engine = Engine::with_session(Box::new(BrowserR(Arc::clone(&fake))));
        engine.poll(Duration::ZERO);
        end_run(&fake, 1);
        engine.poll(Duration::ZERO);
        assert!(!engine.is_working());

        // R writes the table; the browser has the file only a moment later
        engine.watch("d");
        engine.poll(Duration::ZERO);
        assert_eq!(lock(&fake).ran.len(), 2);
        lock(&fake).reads.extend([
            FileTake::Later,
            FileTake::Later,
            FileTake::Bytes(empty_table_file()),
        ]);
        end_run(&fake, 2);
        engine.poll(Duration::ZERO);
        // R is done, but the window must keep polling for the file
        assert!(engine.table("d").is_none());
        assert!(engine.is_working());

        engine.poll(Duration::ZERO);
        assert!(engine.table("d").is_some());
        assert!(!engine.is_working());
    }

    #[test]
    fn stop_drops_a_command_still_waiting_its_turn() {
        let fake = Arc::new(Mutex::new(Fake::default()));
        let mut engine = Engine::with_session(Box::new(BrowserR(Arc::clone(&fake))));
        engine.poll(Duration::ZERO);
        let id = engine.submit(Source::Typed, "1 + 1").unwrap_or_default();
        assert_eq!(engine.interrupt(), InterruptOutcome::Signalled);
        assert_eq!(
            engine.history().get(id).and_then(|e| e.outcome),
            Some(Outcome::Interrupted)
        );
        assert!(!engine.is_busy());
        end_run(&fake, 1);
        engine.poll(Duration::ZERO);
        // it never reached R
        assert!(!lock(&fake).ran.iter().any(|c| c == "1 + 1"));
    }

    #[test]
    fn a_table_file_still_being_read_is_asked_for_again_on_a_later_poll() {
        let fake = Arc::new(Mutex::new(Fake::default()));
        let mut engine = Engine::with_session(Box::new(BrowserR(Arc::clone(&fake))));
        engine.poll(Duration::ZERO); // the listing
        end_run(&fake, 1);
        engine.poll(Duration::ZERO);
        engine.watch("df");
        engine.poll(Duration::ZERO); // R writes the table file
        assert_eq!(lock(&fake).ran.len(), 2);
        {
            let mut f = lock(&fake);
            f.reads.push_back(FileTake::Later);
            f.reads.push_back(FileTake::Later);
            f.reads.push_back(FileTake::Failed("gone".into()));
        }
        end_run(&fake, 2);
        engine.poll(Duration::ZERO); // R is done; the file is not read yet
        assert_eq!(engine.table_error("df"), None);
        engine.poll(Duration::ZERO); // now it is
        assert_eq!(
            engine.table_error("df"),
            Some("could not read the table file: gone")
        );
    }
}
