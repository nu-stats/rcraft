//! P8.5.2: webR as the session's [`Link`].
//!
//! The first start waits (without blocking the page) until R is ready, as in
//! Gate 1. A restart cannot wait: [`Link::fresh`] starts a new webR in the
//! background and returns at once. Lines typed before R is up (a command run
//! straight after the restart) wait in the link and are typed once R is
//! ready; R's `Ready` frame then reaches the session with its output.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};

use rcraft_rhost::{FileTake, Link, Raw, Session, SessionConfig, SessionError, Stream};
use rcraft_rproto::{
    console_run_lines, console_start_lines, is_quit_request, new_token, parse_pool_request, Frame,
    RunId,
};

use crate::webr::{cross_origin_isolated, hardware_threads, Handle};
use crate::{forward, keep_tail, pool_rt, Message};

/// Files R wrote that are being read: what each read gave, once it has.
type Reads = BTreeMap<PathBuf, Option<Result<Vec<u8>, String>>>;

/// Where a link's webR is.
#[derive(Default)]
enum State {
    /// Starting in the background; the lines typed meanwhile, in order.
    Starting(Vec<String>),
    Running(Handle),
    #[default]
    Closed,
}

/// webR, reached by typing at its console.
pub(crate) struct WebLink {
    /// Shared with the background start of a restart. A `Cell` (taken and
    /// put back) rather than a `RefCell`, so no borrow can ever panic.
    state: Rc<Cell<State>>,
    /// Where R writes its plot pages and result tables in webR's own file
    /// system ([`rcraft_rproto::CONSOLE_FILE_DIR`]).
    plot_dir: PathBuf,
    /// Files R wrote that are being read, and what each read gave once it
    /// has (webR's files are reached only by asking, P8.5.3).
    reads: Rc<Cell<Reads>>,
    /// The user's R (false for the helper that answers RCraft's background
    /// questions, P8.5 phase 5a, whose files and jobs are its own).
    main: bool,
}

/// Starts webR and `bootstrap.R`, and waits until R reports ready.
pub(crate) async fn start(config: SessionConfig, main: bool) -> Result<Session, SessionError> {
    let token = new_token();
    let (handle, r_version, pid) = boot(&token, main).await?;
    let (tx, raw) = channel();
    pump(handle.clone(), token, tx);
    let link = WebLink::with(State::Running(handle), main);
    let mut session = Session::with_link(config, Box::new(link), raw);
    session.set_ready(r_version, pid);
    Ok(session)
}

/// Starts webR, types `bootstrap.R` in console mode, and reads R's messages
/// until it is ready: the handle, R's version string and process id.
async fn boot(token: &str, main: bool) -> Result<(Handle, String, u32), SessionError> {
    let handle = if main {
        Handle::start().await
    } else {
        Handle::start_helper().await
    }
    .map_err(SessionError::Spawn)?;
    // the user's R hands jobs that split cleanly to the R helpers (pool.R)
    if main && pool_rt::enabled() {
        handle
            .type_line("options(rcraft.pool = TRUE)")
            .map_err(SessionError::Io)?;
    }
    // R's detectCores() cannot ask the system in a browser (it gives NA, and
    // mclapply(mc.cores = detectCores()) then stops): bootstrap.R answers from this
    if let Some(n) = hardware_threads() {
        handle
            .type_line(&format!("options(rcraft.cores = {n}L)"))
            .map_err(SessionError::Io)?;
    }
    for line in console_start_lines(token) {
        handle.type_line(&line).map_err(SessionError::Io)?;
    }
    let mut tail = String::new();
    loop {
        match handle.next().await {
            Message::Stdout(line) => {
                for item in forward(token, Message::Stdout(line)) {
                    if let Raw::Frame(Frame::Ready { r_version, pid }) = item {
                        return Ok((handle, r_version, pid));
                    }
                }
            }
            Message::Stderr(line) => keep_tail(&mut tail, &line),
            Message::Closed => return Err(SessionError::StartFailed(tail)),
            Message::Prompt | Message::Other => {}
        }
    }
}

/// Reads R's messages until the worker ends, sending each on as the items
/// the session reads. Runs on the browser's event loop.
fn pump(handle: Handle, token: String, tx: Sender<Raw>) {
    wasm_bindgen_futures::spawn_local(async move {
        loop {
            let message = handle.next().await;
            // a job the user's R hands to the helpers (pool.R): served on
            // the side, while R waits at its console for the answer
            if let Message::Stdout(line) = &message {
                if let Some(request) = parse_pool_request(&token, line) {
                    wasm_bindgen_futures::spawn_local(pool_rt::serve(handle.clone(), request));
                    continue;
                }
            }
            // q() in a browser: R cannot exit, so its worker is ended here, and
            // the session sees R go, as when R dies
            if let Message::Stdout(line) = &message {
                if is_quit_request(&token, line) {
                    handle.close();
                    for item in forward(&token, Message::Closed) {
                        let _ = tx.send(item);
                    }
                    return;
                }
            }
            let last = message == Message::Closed;
            for item in forward(&token, message) {
                if tx.send(item).is_err() {
                    return;
                }
            }
            if last {
                return;
            }
        }
    });
}

/// A fresh webR started in the background (a restart), and its channel.
fn launch(token: &str, main: bool) -> (WebLink, Receiver<Raw>) {
    let link = WebLink::with(State::Starting(Vec::new()), main);
    let state = Rc::clone(&link.state);
    let (tx, raw) = channel();
    let token = token.to_string();
    wasm_bindgen_futures::spawn_local(async move {
        match boot(&token, main).await {
            Ok((handle, r_version, pid)) => match state.take() {
                State::Starting(waiting) => {
                    let _ = tx.send(Raw::Frame(Frame::Ready { r_version, pid }));
                    for line in waiting {
                        if let Err(why) = handle.type_line(&line) {
                            let _ = tx.send(Raw::Text(Stream::Stderr, format!("{why}\n")));
                        }
                    }
                    state.set(State::Running(handle.clone()));
                    pump(handle, token, tx);
                }
                // stopped while it was starting
                other => {
                    state.set(other);
                    handle.close();
                }
            },
            Err(why) => {
                state.set(State::Closed);
                let _ = tx.send(Raw::Text(Stream::Stderr, format!("{why}\n")));
                let _ = tx.send(Raw::Closed(Stream::Stdout));
                let _ = tx.send(Raw::Closed(Stream::Stderr));
            }
        }
    });
    (link, raw)
}

impl WebLink {
    fn with(state: State, main: bool) -> WebLink {
        WebLink {
            state: Rc::new(Cell::new(state)),
            plot_dir: PathBuf::from(rcraft_rproto::CONSOLE_FILE_DIR),
            reads: Rc::default(),
            main,
        }
    }

    /// Starts reading the file at `path` in webR's file system (deleting it
    /// unless `keep`); the bytes are there on a later poll.
    fn fetch(&mut self, path: &Path, max: u64, keep: bool) -> FileTake {
        let Some(handle) = self.handle() else {
            return FileTake::Failed("R is not running".into());
        };
        let mut reads = self.reads.take();
        let take = match reads.remove(path) {
            Some(Some(Ok(bytes))) if bytes.len() as u64 > max => FileTake::TooLarge,
            Some(Some(Ok(bytes))) => FileTake::Bytes(bytes),
            Some(Some(Err(why))) => FileTake::Failed(why),
            Some(None) => {
                reads.insert(path.to_path_buf(), None);
                FileTake::Later
            }
            None => {
                reads.insert(path.to_path_buf(), None);
                let shared = Rc::clone(&self.reads);
                let key = path.to_path_buf();
                let name = path.to_string_lossy().replace('\\', "/");
                wasm_bindgen_futures::spawn_local(async move {
                    let got = handle.read_bytes(&name).await;
                    if !keep {
                        handle.remove(&name);
                    }
                    let mut reads = shared.take();
                    // a read the session has given up on is not kept
                    if let Some(slot) = reads.get_mut(&key) {
                        *slot = Some(got);
                    }
                    shared.set(reads);
                });
                FileTake::Later
            }
        };
        self.reads.set(reads);
        take
    }

    /// The running webR, if it is running.
    fn handle(&self) -> Option<Handle> {
        let state = self.state.take();
        let handle = match &state {
            State::Running(h) => Some(h.clone()),
            _ => None,
        };
        self.state.set(state);
        handle
    }

    /// Types `line` at R's console, or keeps it until R has started.
    fn type_line(&self, line: &str) -> Result<(), SessionError> {
        match self.state.take() {
            State::Starting(mut waiting) => {
                waiting.push(line.to_string());
                self.state.set(State::Starting(waiting));
                Ok(())
            }
            State::Running(handle) => {
                let typed = handle.type_line(line);
                self.state.set(State::Running(handle));
                typed.map_err(SessionError::Io)
            }
            State::Closed => Err(SessionError::NotRunning),
        }
    }

    /// Ends R's worker (one still starting is ended once it is up).
    fn close(&self) {
        if self.main {
            pool_rt::cancel();
        }
        if let State::Running(handle) = self.state.replace(State::Closed) {
            handle.close();
        }
    }
}

impl Link for WebLink {
    fn send_run(&mut self, id: RunId, code: &str) -> Result<(), SessionError> {
        for line in console_run_lines(id, code)? {
            self.type_line(&line)?;
        }
        Ok(())
    }

    fn can_wait(&self) -> bool {
        false
    }

    fn can_interrupt(&self) -> bool {
        cross_origin_isolated() && self.handle().is_some()
    }

    fn interrupt(&self, _pid: u32) -> bool {
        // R waiting for the helpers: they are stopped, and it is told to stop
        if self.main && pool_rt::cancel() {
            return true;
        }
        cross_origin_isolated() && self.handle().is_some_and(|h| h.interrupt())
    }

    fn kill(&mut self) {
        self.close();
    }

    fn exit_code(&mut self) -> Option<i32> {
        None
    }

    fn stop(&mut self, _idle: bool) {
        self.close();
    }

    fn plot_dir(&self) -> &Path {
        &self.plot_dir
    }

    /// Starts reading the file in webR's file system, and deleting it; the
    /// bytes are there on a later poll.
    fn take_file(&mut self, path: &Path, max: u64) -> FileTake {
        self.fetch(path, max, false)
    }

    /// As `take_file`, but the file stays (the plot pages, P8.5.4a).
    fn read_file(&mut self, path: &Path, max: u64) -> FileTake {
        self.fetch(path, max, true)
    }

    fn delete_file(&mut self, path: &Path) {
        if let Some(handle) = self.handle() {
            handle.remove(&path.to_string_lossy().replace('\\', "/"));
        }
    }

    fn fresh(
        &mut self,
        _config: &SessionConfig,
        token: &str,
    ) -> Result<(Box<dyn Link>, Receiver<Raw>), SessionError> {
        self.close();
        let (link, raw) = launch(token, self.main);
        Ok((Box::new(link), raw))
    }
}
