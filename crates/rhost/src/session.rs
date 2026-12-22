//! P1.3: one supervised R process.
//!
//! A [`Session`] starts `Rscript` running the protocol loop from `rproto`,
//! sends it code, and turns what comes back into [`Event`]s: printed output,
//! messages, warnings, errors and the end of each run. R is a separate
//! process (AGENTS.md section 1), so if it crashes, hangs or is stopped the
//! app is unaffected and the session can be restarted.
//!
//! One run at a time. Output reaches the caller through a bounded channel, so
//! a caller that stops reading slows R down instead of growing memory, and a
//! run that prints more than the cap is cut off with a note.
//!
//! Limits worth knowing:
//! - Standard output and standard error are read by separate threads, so the
//!   order between a message and the output around it is approximate.
//! - R buffers its standard output when piped; output appears when R flushes
//!   (after each top-level expression and at the end of a run, or when the
//!   code calls `flush.console()`).
//! - Interrupting a run sends SIGINT on Unix. Windows has no way to do that
//!   without `unsafe`, which RCraft forbids, so there the interrupt stops the
//!   session and the caller restarts it (state in memory is lost).
//!
//! P8.5.2: how the session reaches its R is a [`Link`]: on desktop a child
//! process (`process.rs`), in the browser edition webR (the `rcraft-rweb`
//! crate). Everything else here is shared by both.

use std::collections::VecDeque;
use std::fmt;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use rcraft_core::platform::{self, Instant};
use rcraft_rproto::{
    new_token, parse_frame, parse_frame_after_text, Frame, ProtoError, RunId, Status,
};

use crate::find::RInstall;
use crate::procinfo;

/// Longest chunk read from R in one piece when it prints no newline.
const MAX_CHUNK_BYTES: u64 = 64 * 1024;
/// How much of R's standard error is kept for start-up failure messages.
const STDERR_TAIL_BYTES: usize = 4096;

/// Which output stream a piece of text came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Ok,
    Error,
    Interrupted,
    /// R died during the run (crash, out of memory, killed from outside).
    Crashed,
}

/// Which limit a run went over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// It ran longer than `max_run_time`: interrupted.
    Time,
    /// R used more than `max_memory_bytes`: stopped, because a process that
    /// is out of memory may not answer an interrupt. Restart to go on.
    Memory,
}

/// Something that happened in the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Started {
        run: RunId,
    },
    Output {
        run: RunId,
        stream: Stream,
        text: String,
    },
    Warning {
        run: RunId,
        message: String,
    },
    Error {
        run: RunId,
        message: String,
        call: String,
    },
    /// The run printed more than the cap; later output of this run is dropped.
    Truncated {
        run: RunId,
    },
    /// The run went over a limit from the settings, and RCraft is stopping it.
    /// A `Finished` event follows.
    LimitReached {
        run: RunId,
        limit: Limit,
    },
    /// A graphics page the run drew, written as a PNG file in the session's
    /// plot folder. Sent just before `Finished`, in page order.
    Plot {
        run: RunId,
        path: PathBuf,
    },
    /// A table the run printed (its visible value), with what R printed for it.
    Table {
        run: RunId,
        table: Box<rcraft_rproto::table::ResultTable>,
        text: String,
    },
    Finished {
        run: RunId,
        status: RunStatus,
    },
    /// The R process has ended; the session must be restarted to use R again.
    Exited {
        code: Option<i32>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionError {
    Spawn(String),
    /// R did not report ready in time; carries the end of its error output.
    StartTimeout(String),
    /// R ended before it was ready; carries the end of its error output.
    StartFailed(String),
    Busy,
    NotRunning,
    Proto(ProtoError),
    Io(String),
    TimedOut,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Spawn(e) => write!(f, "could not start R: {e}"),
            SessionError::StartTimeout(e) => write!(f, "R did not start in time. {e}"),
            SessionError::StartFailed(e) => write!(f, "R stopped while starting. {e}"),
            SessionError::Busy => write!(f, "R is still running the previous code"),
            SessionError::NotRunning => write!(f, "R is not running; restart the session"),
            SessionError::Proto(e) => write!(f, "{e}"),
            SessionError::Io(e) => write!(f, "could not talk to R: {e}"),
            SessionError::TimedOut => write!(f, "the run took longer than the time limit"),
        }
    }
}

impl From<ProtoError> for SessionError {
    fn from(e: ProtoError) -> Self {
        SessionError::Proto(e)
    }
}

/// What [`Session::interrupt`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterruptOutcome {
    /// SIGINT was sent; the run ends as `Interrupted` and R stays up.
    Signalled,
    /// R was stopped (no way to signal it on this system). Restart to go on.
    SessionStopped,
    /// Nothing was running.
    Idle,
}

#[derive(Clone, Debug)]
pub struct SessionConfig {
    pub install: RInstall,
    pub working_dir: Option<PathBuf>,
    pub startup_timeout: Duration,
    /// Per run, across both streams.
    pub max_output_bytes: usize,
    /// A run longer than this is interrupted (`Limit::Time`). `None`: no limit.
    pub max_run_time: Option<Duration>,
    /// A run R has not begun this long after it was sent means R is not
    /// answering (default [`BEGIN_WITHIN`]); R is then stopped.
    pub begin_within: Duration,
    /// R using more than this many bytes is stopped (`Limit::Memory`).
    /// Checked every couple of seconds while a run is going. `None`: no limit.
    pub max_memory_bytes: Option<u64>,
    /// RCraft's own package library, put first on R's search path when the
    /// folder exists. `None`: leave R's libraries as they are. By default the
    /// folder for this install's R minor version
    /// ([`crate::library::user_library_dir`]), which the session creates.
    pub library: Option<PathBuf>,
}

impl SessionConfig {
    pub fn new(install: RInstall) -> SessionConfig {
        let library =
            crate::library::user_library_dir(&crate::find::Env::from_process(), install.version);
        SessionConfig {
            install,
            working_dir: None,
            startup_timeout: Duration::from_secs(60),
            max_output_bytes: 16 * 1024 * 1024,
            max_run_time: None,
            begin_within: BEGIN_WITHIN,
            max_memory_bytes: None,
            library,
        }
    }

    /// The browser edition's settings (P8.5.1): R is webR's, which carries
    /// R 4.6.0 (webR 0.6.1), with no program to start and no library folder
    /// of RCraft's own (webR keeps packages in its own file system).
    pub fn web() -> SessionConfig {
        SessionConfig {
            install: RInstall {
                rscript: PathBuf::from("webR"),
                version: crate::find::RVersion {
                    major: 4,
                    minor: 6,
                    patch: 0,
                },
                path_prepend: Vec::new(),
            },
            working_dir: None,
            startup_timeout: Duration::from_secs(60),
            max_output_bytes: 16 * 1024 * 1024,
            max_run_time: None,
            begin_within: BEGIN_WITHIN,
            max_memory_bytes: None,
            library: None,
        }
    }
}

/// How often the limits are looked at while a caller waits for events.
const POLL_INTERVAL: Duration = Duration::from_millis(200);
/// How long an interrupted run may carry on before R is stopped outright.
const ESCALATE_AFTER: Duration = Duration::from_secs(10);

/// A run R has not begun (no `Begin` frame) this long after it was sent means
/// R is not answering at all (a browser can end R's worker without a word):
/// R is stopped, and the window starts a new one.
const BEGIN_WITHIN: Duration = Duration::from_secs(60);
/// How often R's memory is read (each read starts a system tool).
const MEMORY_CHECK_INTERVAL: Duration = Duration::from_secs(2);
/// How long standard error may stay open after standard output has closed;
/// R's last words (why it stopped) are on standard error.
const STDERR_GRACE: Duration = Duration::from_secs(2);

/// What a link sends from R: a protocol frame, text R printed, or the end of
/// one of R's output streams.
pub enum Raw {
    Frame(Frame),
    Text(Stream, String),
    Closed(Stream),
}

/// A file R wrote, as RCraft reads it ([`Link::take_file`], P8.5.3).
#[derive(Debug, PartialEq, Eq)]
pub enum FileTake {
    /// Its bytes; the file is deleted.
    Bytes(Vec<u8>),
    /// Larger than the limit asked for; the file is deleted.
    TooLarge,
    /// It could not be read, and why.
    Failed(String),
    /// It is being read (in a browser); ask again on a later poll.
    Later,
}

/// How a [`Session`] reaches its R (P8.5.2): the lower half of the
/// `RSession` seam. On desktop R is a child process (`process.rs`); in the
/// browser edition it is webR (the `rcraft-rweb` crate). What R sends comes
/// back on the [`Raw`] channel the link was made with.
pub trait Link: platform::MaybeSend {
    /// Sends run `id`'s request to R.
    fn send_run(&mut self, id: RunId, code: &str) -> Result<(), SessionError>;
    /// Whether R's answers can be waited for. A browser page cannot wait:
    /// what R sends arrives only once the page's current work has returned.
    fn can_wait(&self) -> bool;
    /// Whether R can be interrupted without stopping it.
    fn can_interrupt(&self) -> bool;
    /// Interrupts R's run (`pid` is R's own process id). False when that did
    /// not work.
    fn interrupt(&self, pid: u32) -> bool;
    /// Stops R at once.
    fn kill(&mut self);
    /// R's exit code, once its output has closed (waiting a moment for it
    /// where that is possible).
    fn exit_code(&mut self) -> Option<i32>;
    /// Ends R: asks it to quit (giving it a moment when it is `idle`), makes
    /// sure it is gone, and cleans up.
    fn stop(&mut self, idle: bool);
    /// Where R writes the plot pages and table files of a run.
    fn plot_dir(&self) -> &Path;
    /// Reads a file R wrote (at most `max` bytes), and deletes it. R's own
    /// files are the computer's on desktop; a browser's R has its own.
    fn take_file(&mut self, path: &Path, max: u64) -> FileTake {
        let take = match std::fs::metadata(path) {
            Ok(meta) if meta.len() > max => FileTake::TooLarge,
            Ok(_) => match std::fs::read(path) {
                Ok(bytes) => FileTake::Bytes(bytes),
                Err(e) => FileTake::Failed(e.to_string()),
            },
            Err(e) => FileTake::Failed(e.to_string()),
        };
        let _ = std::fs::remove_file(path);
        take
    }
    /// Reads a file R wrote (at most `max` bytes) and leaves it there, as
    /// the plot pages, which stay for the whole session (P8.5.4a).
    fn read_file(&mut self, path: &Path, max: u64) -> FileTake {
        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > max => FileTake::TooLarge,
            Ok(_) => match std::fs::read(path) {
                Ok(bytes) => FileTake::Bytes(bytes),
                Err(e) => FileTake::Failed(e.to_string()),
            },
            Err(e) => FileTake::Failed(e.to_string()),
        }
    }
    /// Deletes a file R wrote (one that is not there is fine).
    fn delete_file(&mut self, path: &Path) {
        let _ = std::fs::remove_file(path);
    }
    /// A fresh R of the same kind, started with `config` and `token`, and the
    /// channel it sends on. It is not ready yet: its `Ready` frame follows.
    fn fresh(
        &mut self,
        config: &SessionConfig,
        token: &str,
    ) -> Result<(Box<dyn Link>, Receiver<Raw>), SessionError>;
}

struct RunState {
    id: RunId,
    bytes: usize,
    truncated: bool,
    started: Instant,
    last_memory_check: Instant,
    /// When RCraft asked the run to stop (a limit, or an interrupt). A run
    /// still going [`ESCALATE_AFTER`] later is stopped outright.
    stopping_since: Option<Instant>,
    /// R has sent the run's `Begin`. Before that an interrupt would reach R
    /// while it still drops interrupts left over from the run before, so it
    /// waits (`interrupt_wanted`) and is sent when `Begin` arrives.
    begun: bool,
    interrupt_wanted: bool,
    /// The end frame from standard output, held until standard error has
    /// caught up (its `Sync`), so no message is lost to a race.
    end: Option<Status>,
    synced: bool,
    /// The pages the run drew, in page order, as R named them (`PLOT`).
    plots: Vec<PathBuf>,
}

pub struct Session {
    config: SessionConfig,
    link: Box<dyn Link>,
    raw: Receiver<Raw>,
    pending: VecDeque<Event>,
    next_id: RunId,
    current: Option<RunState>,
    stopped_by_us: bool,
    exited: bool,
    /// When standard output closed; the exit is reported once standard error
    /// has closed too, or [`STDERR_GRACE`] later.
    stdout_closed: Option<Instant>,
    stderr_closed: bool,
    stderr_tail: String,
    r_version: String,
    r_pid: u32,
    /// Where R's graphics device writes each page.
    plot_dir: PathBuf,
    /// A table file of this run being read (in a browser): R's next lines
    /// stay in the channel until it is in, so the table keeps its place.
    table_wait: Option<(RunId, PathBuf)>,
}

/// The event for a table R printed: the table, or a warning saying why it
/// could not be shown.
fn table_event(
    run: RunId,
    read: Result<(rcraft_rproto::table::ResultTable, String), String>,
) -> Event {
    match read {
        Ok((table, text)) => Event::Table {
            run,
            table: Box::new(table),
            text,
        },
        Err(why) => Event::Warning {
            run,
            message: format!("RCraft could not show a table R printed: {why}"),
        },
    }
}

impl Session {
    /// Starts R (a child process) and waits until it reports ready.
    pub fn start(config: SessionConfig) -> Result<Session, SessionError> {
        let token = new_token();
        let (link, raw) = crate::process::start(&config, &token)?;
        let mut session = Session::with_link(config, Box::new(link), raw);
        session.wait_until_ready()?;
        Ok(session)
    }

    /// A session over `link`, whose R sends on `raw`. R's version string and
    /// process id are filled in when its `Ready` frame arrives, or by
    /// [`Session::set_ready`] when the caller has read that frame itself.
    pub fn with_link(config: SessionConfig, link: Box<dyn Link>, raw: Receiver<Raw>) -> Session {
        let plot_dir = link.plot_dir().to_path_buf();
        Session {
            config,
            link,
            raw,
            pending: VecDeque::new(),
            next_id: 1,
            current: None,
            stopped_by_us: false,
            exited: false,
            stdout_closed: None,
            stderr_closed: false,
            stderr_tail: String::new(),
            r_version: String::new(),
            r_pid: 0,
            plot_dir,
            table_wait: None,
        }
    }

    /// Records what R's `Ready` frame said, for a link whose caller read it.
    pub fn set_ready(&mut self, r_version: String, pid: u32) {
        self.r_version = r_version;
        self.r_pid = pid;
    }

    /// The version string R reported, such as `R version 4.4.3 (...)`.
    pub fn r_version(&self) -> &str {
        &self.r_version
    }

    /// RCraft's own package library for this session (on R's search path
    /// when it exists), if there is one.
    pub fn library(&self) -> Option<&Path> {
        self.config.library.as_deref()
    }

    /// Whether R's answers can be waited for: not in a browser, where they
    /// arrive only once the page's current work has returned (P8.5.2).
    pub fn can_wait(&self) -> bool {
        self.link.can_wait()
    }

    /// Reads a file R wrote, and deletes it (see [`Link::take_file`]).
    pub fn take_file(&mut self, path: &Path, max: u64) -> FileTake {
        self.link.take_file(path, max)
    }

    /// Reads a file R wrote and leaves it (see [`Link::read_file`]).
    pub fn read_file(&mut self, path: &Path, max: u64) -> FileTake {
        self.link.read_file(path, max)
    }

    /// Deletes a file R wrote.
    pub fn delete_file(&mut self, path: &Path) {
        self.link.delete_file(path);
    }

    pub fn is_running(&self) -> bool {
        !self.exited
    }

    pub fn is_busy(&self) -> bool {
        self.current.is_some()
    }

    /// Sends code to R and returns at once; read the result with
    /// [`Session::next_event`].
    pub fn run(&mut self, code: &str) -> Result<RunId, SessionError> {
        if self.exited {
            return Err(SessionError::NotRunning);
        }
        if self.current.is_some() {
            return Err(SessionError::Busy);
        }
        let id = self.next_id;
        self.send_run(id, code)?;
        self.next_id += 1;
        let now = Instant::now();
        self.current = Some(RunState {
            id,
            bytes: 0,
            truncated: false,
            started: now,
            last_memory_check: now,
            stopping_since: None,
            begun: false,
            interrupt_wanted: false,
            end: None,
            synced: false,
            plots: Vec::new(),
        });
        Ok(id)
    }

    /// Sends run `id`'s request to R.
    fn send_run(&mut self, id: RunId, code: &str) -> Result<(), SessionError> {
        self.link.send_run(id, code)
    }

    /// The next raw item from R, waiting up to `wait`. A browser cannot wait
    /// (R's messages arrive only once this frame's work returns), so there it
    /// takes only what has come.
    fn next_raw(&self, wait: Duration) -> Result<Raw, RecvTimeoutError> {
        platform::recv_timeout(&self.raw, wait)
    }

    /// The next event, waiting up to `timeout`. `None` means nothing happened
    /// in that time (or the session has ended and everything was read).
    /// In a browser it never waits.
    pub fn next_event(&mut self, timeout: Duration) -> Option<Event> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(event) = self.pending.pop_front() {
                return Some(event);
            }
            self.check_limits();
            if !self.exited
                && self
                    .stdout_closed
                    .is_some_and(|at| at.elapsed() >= STDERR_GRACE)
            {
                self.finish_exit();
            }
            if !self.pending.is_empty() {
                continue;
            }
            // a table still being read: R's next lines wait for it
            if let Some((run, path)) = self.table_wait.take() {
                self.take_table(run, path);
                if self.table_wait.is_some() {
                    return None;
                }
                continue;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            // wake regularly so the limits are looked at even when R is silent
            match self.next_raw(left.min(POLL_INTERVAL)) {
                Ok(raw) => self.handle(raw),
                Err(RecvTimeoutError::Timeout) => {
                    if !self.link.can_wait() || Instant::now() >= deadline {
                        return None;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.finish_exit();
                    return self.pending.pop_front();
                }
            }
        }
    }

    /// Looks at the time and memory limits for the run in progress.
    fn check_limits(&mut self) {
        if let Some(state) = self.current.as_ref() {
            if !state.begun
                && state.started.elapsed() > self.config.begin_within
                && !self.stopped_by_us
                && !self.exited
            {
                self.stop_now();
                return;
            }
        }
        // A run that was interrupted but is still going (R can be deep in
        // code that does not look for interrupts) is stopped after a while.
        if let Some(at) = self.current.as_ref().and_then(|s| s.stopping_since) {
            if at.elapsed() > ESCALATE_AFTER && !self.stopped_by_us && !self.exited {
                self.stop_now();
            }
            return;
        }
        let (run, over_time, check_memory) = match self.current.as_ref() {
            Some(state) if !self.exited => (
                state.id,
                self.config
                    .max_run_time
                    .is_some_and(|max| state.started.elapsed() > max),
                self.config.max_memory_bytes.is_some()
                    && state.last_memory_check.elapsed() >= MEMORY_CHECK_INTERVAL,
            ),
            _ => return,
        };
        if over_time {
            self.pending.push_back(Event::LimitReached {
                run,
                limit: Limit::Time,
            });
            self.interrupt();
            return;
        }
        if check_memory {
            if let Some(state) = self.current.as_mut() {
                state.last_memory_check = Instant::now();
            }
            let used = procinfo::memory_bytes(self.r_pid);
            if let (Some(used), Some(max)) = (used, self.config.max_memory_bytes) {
                if used > max {
                    self.mark_stopping();
                    self.pending.push_back(Event::LimitReached {
                        run,
                        limit: Limit::Memory,
                    });
                    self.stop_now();
                }
            }
        }
    }

    fn mark_stopping(&mut self) {
        if let Some(state) = self.current.as_mut() {
            state.stopping_since.get_or_insert_with(Instant::now);
        }
    }

    /// Kills R now and remembers that RCraft did it, so the run in progress
    /// is reported as interrupted rather than crashed.
    fn stop_now(&mut self) {
        self.stopped_by_us = true;
        self.link.kill();
    }

    /// Whether R can be interrupted without stopping it.
    fn can_signal(&self) -> bool {
        self.link.can_interrupt()
    }

    /// Interrupts R's run. False when that did not work.
    fn signal(&self) -> bool {
        self.link.interrupt(self.r_pid)
    }

    /// Stops the current run. See [`InterruptOutcome`]. A run that is still
    /// going [`ESCALATE_AFTER`] later is stopped outright, with R.
    pub fn interrupt(&mut self) -> InterruptOutcome {
        if self.current.is_none() || self.exited {
            return InterruptOutcome::Idle;
        }
        self.mark_stopping();
        if self.can_signal() {
            match self.current.as_mut() {
                Some(state) if !state.begun => {
                    state.interrupt_wanted = true;
                    return InterruptOutcome::Signalled;
                }
                _ => {
                    if self.signal() {
                        return InterruptOutcome::Signalled;
                    }
                }
            }
        }
        self.stop_now();
        InterruptOutcome::SessionStopped
    }

    /// R's own process id.
    pub fn r_pid(&self) -> u32 {
        self.r_pid
    }

    /// The folder a restarted R starts in (and the one R was started in, for
    /// the record). A running R is not moved; that is `setwd()`.
    pub fn set_working_dir(&mut self, dir: Option<PathBuf>) {
        self.config.working_dir = dir;
    }

    /// Ends this R and starts a fresh one with the same settings. Objects in
    /// the old session are gone.
    pub fn restart(&mut self) -> Result<(), SessionError> {
        self.stop();
        let token = new_token();
        let (link, raw) = self.link.fresh(&self.config, &token)?;
        let mut fresh = Session::with_link(self.config.clone(), link, raw);
        // on desktop R is ready before this returns, as before; a browser
        // cannot wait, so there R's `Ready` frame is read with its output,
        // and what is run meanwhile waits at R's console
        if fresh.link.can_wait() {
            fresh.wait_until_ready()?;
        }
        // The old value is dropped here; its R is already stopped.
        *self = fresh;
        Ok(())
    }

    /// Runs `code` and collects everything, waiting at most `limit`. On
    /// timeout the run is interrupted, its end is waited for (R is stopped if
    /// it does not answer), and `TimedOut` is returned; the session is then
    /// free for the next run, or no longer running.
    pub fn run_to_end(&mut self, code: &str, limit: Duration) -> Result<RunOutput, SessionError> {
        // a browser page cannot wait for R: its answer arrives only after
        // this call returns
        if !self.link.can_wait() {
            return Err(SessionError::Io(
                "waiting for R is not possible in the browser".into(),
            ));
        }
        let id = self.run(code)?;
        let deadline = Instant::now() + limit;
        let mut out = RunOutput::default();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.interrupt();
                self.wait_for_end(id);
                return Err(SessionError::TimedOut);
            }
            let Some(event) = self.next_event(left.min(Duration::from_millis(250))) else {
                if self.exited && self.current.is_none() {
                    out.status = RunStatus::Crashed;
                    return Ok(out);
                }
                continue;
            };
            match event {
                Event::Output { run, stream, text } if run == id => match stream {
                    Stream::Stdout => out.stdout.push_str(&text),
                    Stream::Stderr => out.stderr.push_str(&text),
                },
                // a table R printed: what it printed is ordinary output here
                Event::Table { run, text, .. } if run == id => out.stdout.push_str(&text),
                Event::Warning { run, message } if run == id => out.warnings.push(message),
                Event::Error { run, message, call } if run == id => {
                    out.error = Some(RError { message, call });
                }
                Event::Truncated { run } if run == id => out.truncated = true,
                Event::LimitReached { run, limit } if run == id => out.limit = Some(limit),
                Event::Finished { run, status } if run == id => {
                    out.status = status;
                    return Ok(out);
                }
                _ => {}
            }
        }
    }

    /// Reads events until run `id` has ended, dropping them. Bounded: past
    /// [`ESCALATE_AFTER`] the limits check stops R, which ends the run.
    fn wait_for_end(&mut self, id: RunId) {
        let deadline = Instant::now() + ESCALATE_AFTER + STDERR_GRACE + Duration::from_secs(5);
        while self.current.as_ref().is_some_and(|s| s.id == id) && Instant::now() < deadline {
            let _ = self.next_event(POLL_INTERVAL);
        }
    }

    /// Waits until R reports ready (only for a link that can wait).
    fn wait_until_ready(&mut self) -> Result<(), SessionError> {
        let deadline = Instant::now() + self.config.startup_timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match platform::recv_timeout(&self.raw, left) {
                Ok(Raw::Frame(Frame::Ready { r_version, pid })) => {
                    self.r_pid = pid;
                    self.r_version = r_version;
                    return Ok(());
                }
                Ok(Raw::Closed(Stream::Stdout)) | Err(RecvTimeoutError::Disconnected) => {
                    // let the stderr reader deliver what it has
                    while let Ok(raw) = self.raw.try_recv() {
                        self.note_stderr(&raw);
                    }
                    let tail = self.stderr_tail.clone();
                    self.stop();
                    return Err(SessionError::StartFailed(tail));
                }
                Err(RecvTimeoutError::Timeout) => {
                    let tail = self.stderr_tail.clone();
                    self.stop();
                    return Err(SessionError::StartTimeout(tail));
                }
                Ok(other) => self.note_stderr(&other),
            }
        }
    }

    fn note_stderr(&mut self, raw: &Raw) {
        if let Raw::Text(Stream::Stderr, text) = raw {
            self.stderr_tail.push_str(text);
            let len = self.stderr_tail.len();
            if len > STDERR_TAIL_BYTES {
                let mut cut = len - STDERR_TAIL_BYTES;
                while !self.stderr_tail.is_char_boundary(cut) {
                    cut += 1;
                }
                self.stderr_tail.drain(..cut);
            }
        }
    }

    fn handle(&mut self, raw: Raw) {
        self.note_stderr(&raw);
        match raw {
            Raw::Frame(frame) => self.handle_frame(frame),
            Raw::Text(stream, text) => self.handle_text(stream, text),
            // the process is gone, but what it wrote last on standard error
            // (often why it stopped) may still be on its way
            Raw::Closed(Stream::Stdout) => {
                self.stdout_closed.get_or_insert_with(Instant::now);
                if self.stderr_closed {
                    self.finish_exit();
                }
            }
            Raw::Closed(Stream::Stderr) => {
                self.stderr_closed = true;
                if self.stdout_closed.is_some() {
                    self.finish_exit();
                }
            }
        }
    }

    /// Starts reading (and removing) a table file R wrote in the plot folder
    /// for `run`. On desktop the table is there at once; a browser reads it
    /// in the background, and R's next lines wait until it is in
    /// ([`Session::table_wait`]), so the table keeps its place in the output.
    fn read_table(&mut self, run: RunId, file: &str) {
        if !rcraft_rproto::table::is_table_file_name(file, run) {
            self.pending.push_back(table_event(
                run,
                Err(format!("unexpected file name {file}")),
            ));
            return;
        }
        let path = self.plot_dir.join(file);
        self.take_table(run, path);
    }

    /// Asks the link for the table file at `path`: its event, or a wait.
    fn take_table(&mut self, run: RunId, path: PathBuf) {
        use rcraft_rproto::table::{parse_table, MAX_TABLE_FILE_BYTES};
        let read = match self.link.take_file(&path, MAX_TABLE_FILE_BYTES) {
            FileTake::Later => {
                self.table_wait = Some((run, path));
                return;
            }
            FileTake::Bytes(bytes) => parse_table(&String::from_utf8_lossy(&bytes)),
            FileTake::TooLarge => Err("the table file is too large".to_string()),
            FileTake::Failed(why) => Err(why),
        };
        self.pending.push_back(table_event(run, read));
    }

    fn handle_frame(&mut self, frame: Frame) {
        match frame {
            // a fresh R that was not waited for (a browser's restart)
            Frame::Ready { r_version, pid } => self.set_ready(r_version, pid),
            Frame::Begin { run } => {
                let mut wanted = false;
                if let Some(state) = self.current.as_mut().filter(|s| s.id == run) {
                    state.begun = true;
                    wanted = std::mem::take(&mut state.interrupt_wanted);
                }
                if wanted && !self.exited && !self.signal() {
                    self.stop_now();
                }
                self.pending.push_back(Event::Started { run });
            }
            Frame::Warning { run, message } => {
                self.pending.push_back(Event::Warning { run, message });
            }
            Frame::Error { run, message, call } => {
                self.pending.push_back(Event::Error { run, message, call });
            }
            Frame::Table { run, file } => self.read_table(run, &file),
            Frame::Plot { run, file } => {
                let dir = &self.plot_dir;
                if let Some(state) = self.current.as_mut().filter(|s| s.id == run) {
                    if is_plot_file_name(&file, run) {
                        state.plots.push(dir.join(file));
                    }
                }
            }
            Frame::End { run, status } => {
                if let Some(state) = self.current.as_mut().filter(|s| s.id == run) {
                    state.end = Some(status);
                }
                self.finish_if_ready(run);
            }
            Frame::Sync { run } => {
                if let Some(state) = self.current.as_mut().filter(|s| s.id == run) {
                    state.synced = true;
                }
                self.finish_if_ready(run);
            }
        }
    }

    /// A run is over once R has said so on standard output and everything R
    /// wrote on standard error before that has been read too. The two streams
    /// are read by separate threads, so either may arrive first.
    fn finish_if_ready(&mut self, run: RunId) {
        let status = match self.current.as_ref() {
            Some(state) if state.id == run && state.synced => state.end,
            _ => None,
        };
        let Some(status) = status else { return };
        let plots = self.current.take().map(|s| s.plots).unwrap_or_default();
        let status = match status {
            Status::Ok => RunStatus::Ok,
            Status::Error => RunStatus::Error,
            Status::Interrupted => RunStatus::Interrupted,
        };
        for path in plots {
            self.pending.push_back(Event::Plot { run, path });
        }
        self.pending.push_back(Event::Finished { run, status });
    }

    fn handle_text(&mut self, stream: Stream, text: String) {
        let Some(state) = self.current.as_mut() else {
            // output with no run in progress (R start-up noise, late output)
            return;
        };
        let run = state.id;
        if state.truncated {
            return;
        }
        state.bytes = state.bytes.saturating_add(text.len());
        if state.bytes > self.config.max_output_bytes {
            state.truncated = true;
            self.pending.push_back(Event::Truncated { run });
            return;
        }
        self.pending.push_back(Event::Output { run, stream, text });
    }

    /// R's output streams have closed: the process is gone.
    fn finish_exit(&mut self) {
        if self.exited {
            return;
        }
        self.exited = true;
        let code = self.link.exit_code();
        if let Some(state) = self.current.take() {
            // R may have reported the end before it went away
            let status = match state.end {
                Some(Status::Ok) => RunStatus::Ok,
                Some(Status::Error) => RunStatus::Error,
                Some(Status::Interrupted) => RunStatus::Interrupted,
                None if self.stopped_by_us => RunStatus::Interrupted,
                None => RunStatus::Crashed,
            };
            self.pending.push_back(Event::Finished {
                run: state.id,
                status,
            });
        }
        self.pending.push_back(Event::Exited { code });
    }

    /// Asks R to quit (and, when it is idle, gives it a moment to), then
    /// makes sure it is gone and cleans up.
    fn stop(&mut self) {
        let idle = self.current.is_none();
        self.link.stop(idle);
        self.exited = true;
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What [`Session::run_to_end`] collects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunOutput {
    pub status: RunStatus,
    pub stdout: String,
    pub stderr: String,
    pub warnings: Vec<String>,
    pub error: Option<RError>,
    pub truncated: bool,
    /// Set when the run went over a limit from the settings.
    pub limit: Option<Limit>,
}

impl Default for RunOutput {
    fn default() -> Self {
        RunOutput {
            status: RunStatus::Ok,
            stdout: String::new(),
            stderr: String::new(),
            warnings: Vec::new(),
            error: None,
            truncated: false,
            limit: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RError {
    pub message: String,
    pub call: String,
}

/// Whether `file` is a page of run `run` as R names them: `<run>-001.png`,
/// `<run>-002.png`, ... in the plot folder, with no folder of its own.
fn is_plot_file_name(file: &str, run: RunId) -> bool {
    file.strip_prefix(&format!("{run}-"))
        .and_then(|rest| rest.strip_suffix(".png"))
        .is_some_and(|page| !page.is_empty() && page.bytes().all(|b| b.is_ascii_digit()))
}

/// What one piece of R's output is: text, or a frame, possibly after text
/// with no line break (`cat("hi")` leaves the cursor mid-line, so the next
/// frame is glued to it). On standard error the only frame is `Sync`; a frame
/// that cannot be read is kept as text rather than lost.
pub(crate) fn classify(token: &str, stream: Stream, chunk: String) -> (Option<String>, Raw) {
    let wanted = |frame: &Frame| stream == Stream::Stdout || matches!(frame, Frame::Sync { .. });
    match parse_frame(token, &chunk) {
        Some(Ok(frame)) if wanted(&frame) => (None, Raw::Frame(frame)),
        Some(_) if stream == Stream::Stdout => (None, Raw::Text(stream, chunk)),
        _ => match parse_frame_after_text(token, &chunk) {
            Some((text, Ok(frame))) if wanted(&frame) => {
                (Some(text.to_string()), Raw::Frame(frame))
            }
            _ => (None, Raw::Text(stream, chunk)),
        },
    }
}

/// A whole line R printed on `stream` (without its line break), as the
/// items a link sends: how webR's lines become the same items as the
/// desktop's reader threads send (P8.5.1).
pub fn items_of_line(token: &str, stream: Stream, line: &str) -> Vec<Raw> {
    let (before, item) = classify(token, stream, format!("{line}\n"));
    before
        .map(|text| Raw::Text(stream, text))
        .into_iter()
        .chain(std::iter::once(item))
        .collect()
}

/// Reads lines, or pieces of at most [`MAX_CHUNK_BYTES`] when a line is
/// longer, and passes each to `f`. Stops when `f` returns false or the
/// stream ends.
///
/// A piece cut short of a line break never ends inside a frame (`marker`
/// starts one) or inside a character: that tail is carried into the next
/// piece, so a frame glued to long unterminated output is still found.
pub(crate) fn read_chunks(source: impl Read, marker: &[u8], mut f: impl FnMut(String) -> bool) {
    let mut reader = BufReader::new(source);
    let mut buf: Vec<u8> = Vec::new();
    loop {
        let room = MAX_CHUNK_BYTES.saturating_sub(buf.len() as u64).max(1);
        let read = reader.by_ref().take(room).read_until(b'\n', &mut buf);
        if matches!(read, Ok(0) | Err(_)) {
            if !buf.is_empty() {
                let _ = f(String::from_utf8_lossy(&buf).into_owned());
            }
            return;
        }
        let carry = if buf.ends_with(b"\n") {
            Vec::new()
        } else {
            let cut = safe_cut(&buf, marker);
            buf.split_off(cut)
        };
        // Windows R writes CRLF; callers see the same text everywhere.
        if buf.ends_with(b"\r\n") {
            buf.truncate(buf.len() - 2);
            buf.push(b'\n');
        }
        if !f(String::from_utf8_lossy(&buf).into_owned()) {
            return;
        }
        buf = carry;
    }
}

/// Where to end a piece that has no line break: before a frame marker that
/// starts after the beginning, before a tail that could be the start of one,
/// and never inside a character or between `\r` and `\n`. Never 0, so a
/// piece always makes progress.
fn safe_cut(buf: &[u8], marker: &[u8]) -> usize {
    let mut cut = buf.len();
    let found = (!marker.is_empty())
        .then(|| buf.windows(marker.len()).position(|w| w == marker))
        .flatten();
    match found {
        Some(at) if at > 0 => cut = at,
        Some(_) => {}
        None => {
            for k in (1..marker.len().min(buf.len() + 1)).rev() {
                if marker.get(..k).is_some_and(|start| buf.ends_with(start)) {
                    cut = buf.len() - k;
                    break;
                }
            }
        }
    }
    // the last character must be whole: step back over continuation bytes to
    // its first byte and see whether all of it is in
    for i in (cut.saturating_sub(4)..cut).rev() {
        let Some(&b) = buf.get(i) else { break };
        if b & 0xC0 == 0x80 {
            continue;
        }
        let len = match b {
            0xF0.. => 4,
            0xE0.. => 3,
            0xC0.. => 2,
            _ => 1,
        };
        if i + len > cut {
            cut = i;
        }
        break;
    }
    if cut > 1 && buf.get(cut - 1) == Some(&b'\r') {
        cut -= 1;
    }
    if cut == 0 {
        buf.len()
    } else {
        cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A browser's link: a table file takes a while to read.
    struct LaterLink {
        dir: PathBuf,
        tries: u32,
    }

    impl Link for LaterLink {
        fn send_run(&mut self, _id: RunId, _code: &str) -> Result<(), SessionError> {
            Ok(())
        }
        fn can_wait(&self) -> bool {
            false
        }
        fn can_interrupt(&self) -> bool {
            false
        }
        fn interrupt(&self, _pid: u32) -> bool {
            false
        }
        fn kill(&mut self) {}
        fn exit_code(&mut self) -> Option<i32> {
            None
        }
        fn stop(&mut self, _idle: bool) {}
        fn plot_dir(&self) -> &Path {
            &self.dir
        }
        fn take_file(&mut self, _path: &Path, _max: u64) -> FileTake {
            self.tries += 1;
            if self.tries < 3 {
                FileTake::Later
            } else {
                FileTake::Bytes(b"RCT1\n\n\nn\n1\nx\t3\nTEXT\nx 3\\n\nABOVE\n\nBELOW\n\n".to_vec())
            }
        }
        fn fresh(
            &mut self,
            _config: &SessionConfig,
            _token: &str,
        ) -> Result<(Box<dyn Link>, Receiver<Raw>), SessionError> {
            Err(SessionError::Spawn("no fresh R in a test".into()))
        }
    }

    #[test]
    fn a_table_read_later_keeps_its_place_in_the_output() {
        let install = RInstall {
            rscript: PathBuf::new(),
            version: crate::find::RVersion {
                major: 4,
                minor: 4,
                patch: 0,
            },
            path_prepend: Vec::new(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let link = LaterLink {
            dir: PathBuf::from("/tmp/rcraft-tables"),
            tries: 0,
        };
        let mut s = Session::with_link(SessionConfig::new(install), Box::new(link), rx);
        let sent = [
            Frame::Table {
                run: 3,
                file: "3-t1.rct".into(),
            },
            Frame::Warning {
                run: 3,
                message: "after the table".into(),
            },
        ];
        for frame in sent {
            assert!(tx.send(Raw::Frame(frame)).is_ok());
        }
        assert!(
            s.next_event(Duration::ZERO).is_none(),
            "the table is not in yet"
        );
        assert!(
            matches!(
                s.next_event(Duration::ZERO),
                Some(Event::Table { run: 3, .. })
            ),
            "the table first"
        );
        assert!(matches!(
            s.next_event(Duration::ZERO),
            Some(Event::Warning { run: 3, message }) if message == "after the table"
        ));
    }
    /// A link whose R never answers: the way a browser's worker can end.
    struct SilentLink {
        dir: PathBuf,
        killed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl Link for SilentLink {
        fn send_run(&mut self, _id: RunId, _code: &str) -> Result<(), SessionError> {
            Ok(())
        }
        fn can_wait(&self) -> bool {
            false
        }
        fn can_interrupt(&self) -> bool {
            false
        }
        fn interrupt(&self, _pid: u32) -> bool {
            false
        }
        fn kill(&mut self) {
            self.killed.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        fn exit_code(&mut self) -> Option<i32> {
            None
        }
        fn stop(&mut self, _idle: bool) {}
        fn plot_dir(&self) -> &Path {
            &self.dir
        }
        fn take_file(&mut self, _path: &Path, _max: u64) -> FileTake {
            FileTake::Failed("none".into())
        }
        fn fresh(
            &mut self,
            _config: &SessionConfig,
            _token: &str,
        ) -> Result<(Box<dyn Link>, Receiver<Raw>), SessionError> {
            Err(SessionError::Spawn("no fresh R in a test".into()))
        }
    }

    #[test]
    fn a_run_r_never_begins_stops_that_r() {
        let install = RInstall {
            rscript: PathBuf::new(),
            version: crate::find::RVersion {
                major: 4,
                minor: 4,
                patch: 0,
            },
            path_prepend: Vec::new(),
        };
        let (_tx, rx) = std::sync::mpsc::channel();
        let killed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let link = SilentLink {
            dir: PathBuf::from("/tmp/rcraft-silent"),
            killed: std::sync::Arc::clone(&killed),
        };
        let mut config = SessionConfig::new(install);
        config.begin_within = Duration::from_millis(50);
        let mut s = Session::with_link(config, Box::new(link), rx);
        assert!(s.run("1 + 1").is_ok());
        assert!(s.next_event(Duration::ZERO).is_none());
        assert!(!killed.load(std::sync::atomic::Ordering::SeqCst), "not yet");
        std::thread::sleep(Duration::from_millis(80));
        let _ = s.next_event(Duration::ZERO);
        assert!(
            killed.load(std::sync::atomic::Ordering::SeqCst),
            "R that never begins is stopped"
        );
    }

    #[test]
    fn long_lines_are_split_not_buffered_whole() {
        let data = vec![b'a'; (MAX_CHUNK_BYTES as usize) * 2 + 10];
        let mut chunks = Vec::new();
        read_chunks(&data[..], b"", |c| {
            chunks.push(c.len());
            true
        });
        assert_eq!(chunks.iter().sum::<usize>(), data.len());
        assert!(chunks.iter().all(|&n| n as u64 <= MAX_CHUNK_BYTES));
    }

    #[test]
    fn lines_come_out_whole() {
        let mut chunks = Vec::new();
        read_chunks(&b"one\ntwo\nthree"[..], b"", |c| {
            chunks.push(c);
            true
        });
        assert_eq!(chunks, ["one\n", "two\n", "three"]);
    }

    #[test]
    fn crlf_becomes_lf() {
        let mut chunks = Vec::new();
        read_chunks(&b"a\r\nb\r\nc"[..], b"", |c| {
            chunks.push(c);
            true
        });
        assert_eq!(chunks, ["a\n", "b\n", "c"]);
    }

    #[test]
    fn invalid_utf8_does_not_panic() {
        let mut chunks = Vec::new();
        read_chunks(&[0xff, 0xfe, b'\n'][..], b"", |c| {
            chunks.push(c);
            true
        });
        assert_eq!(chunks.len(), 1);
    }

    const MARKER: &[u8] = b"rcraft0123456789abcdef\t";

    fn chunks_of(data: &[u8]) -> Vec<String> {
        let mut chunks = Vec::new();
        read_chunks(data, MARKER, |c| {
            chunks.push(c);
            true
        });
        chunks
    }

    #[test]
    fn a_frame_across_the_piece_boundary_stays_whole() {
        // the review found END lost when its marker straddled 64 KiB
        let cap = MAX_CHUNK_BYTES as usize;
        for before in [
            cap - 1,
            cap - 10,
            cap - MARKER.len(),
            cap - MARKER.len() + 1,
            cap,
        ] {
            let mut data = vec![b'a'; before];
            data.extend_from_slice(MARKER);
            data.extend_from_slice(b"END\t1\tok\n");
            let chunks = chunks_of(&data);
            let last = chunks.last().map(String::as_str).unwrap_or_default();
            let marker = std::str::from_utf8(MARKER).unwrap_or_default();
            assert!(
                last.starts_with(marker) || last.contains(&format!("a{marker}")),
                "{before}: the frame was split: {:?}",
                chunks.iter().map(|c| c.len()).collect::<Vec<_>>()
            );
            assert!(last.ends_with("END\t1\tok\n"), "{before}");
            assert_eq!(chunks.concat().len(), data.len());
        }
    }

    #[test]
    fn a_character_across_the_piece_boundary_stays_whole() {
        let cap = MAX_CHUNK_BYTES as usize;
        for before in [cap - 1, cap - 2, cap - 3] {
            let mut data = vec![b'a'; before];
            data.extend_from_slice("é中😀\n".as_bytes());
            let text = chunks_of(&data).concat();
            assert!(!text.contains('\u{fffd}'), "{before}");
            assert!(text.ends_with("é中😀\n"));
        }
    }

    #[test]
    fn crlf_across_the_piece_boundary_becomes_lf() {
        let mut data = vec![b'a'; MAX_CHUNK_BYTES as usize - 1];
        data.extend_from_slice(b"\r\nnext\n");
        let text = chunks_of(&data).concat();
        assert!(!text.contains('\r'));
        assert!(text.ends_with("a\nnext\n"));
    }

    #[test]
    fn only_the_runs_own_pages_are_plot_files() {
        assert!(is_plot_file_name("3-001.png", 3));
        assert!(is_plot_file_name("3-012.png", 3));
        assert!(!is_plot_file_name("31-001.png", 3), "another run");
        assert!(!is_plot_file_name("3-001.svg", 3));
        assert!(!is_plot_file_name("3-.png", 3));
        assert!(!is_plot_file_name("3-../x.png", 3), "no folders");
        assert!(!is_plot_file_name("live-0001.png", 3));
    }

    #[test]
    fn safe_cut_always_makes_progress() {
        assert_eq!(safe_cut(MARKER, MARKER), MARKER.len());
        assert_eq!(safe_cut(b"\r", MARKER), 1);
        assert_eq!(safe_cut(&[0xE4], MARKER), 1);
        assert_eq!(safe_cut(b"abc", b""), 3);
    }
}
