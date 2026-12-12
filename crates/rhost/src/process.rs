//! P8.5.2: the desktop's R, a child process (one side of the `RSession`
//! seam; the browser's is the `rcraft-rweb` crate).
//!
//! `Rscript` runs `bootstrap.R`'s protocol loop. Requests go to its standard
//! input; its standard output and standard error are read by a thread each,
//! which turn what R printed into the session's [`Raw`] items. Everything
//! here needs an operating system's processes, pipes and threads, so it is
//! part of the platform seam (`cargo xtask platform`).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread;
use std::time::Duration;

use rcraft_core::platform::{self, Instant};
use rcraft_rproto::{encode_run, frame_marker, RunId, BOOTSTRAP_R, QUIT};

use crate::session::{classify, read_chunks, Link, Raw, SessionConfig, SessionError, Stream};

/// Events buffered between the reader threads and the session.
const CHANNEL_CAPACITY: usize = 1024;
/// How long [`ProcessLink::stop`] lets an idle R quit on its own.
const QUIT_GRACE: Duration = Duration::from_millis(500);

/// R as a child process.
pub(crate) struct ProcessLink {
    child: Child,
    stdin: Option<ChildStdin>,
    /// The session's own folder: `bootstrap.R` and the plot folder.
    script_dir: PathBuf,
    /// Where R's graphics device writes each page (inside `script_dir`).
    plot_dir: PathBuf,
}

/// Starts `Rscript` with `bootstrap.R` and `token`, and the threads that read
/// its output. R is not yet ready: the session waits for its `Ready` frame.
pub(crate) fn start(
    config: &SessionConfig,
    token: &str,
) -> Result<(ProcessLink, Receiver<Raw>), SessionError> {
    let script_dir = make_script_dir()?;
    let script = script_dir.join("bootstrap.R");
    std::fs::write(&script, BOOTSTRAP_R).map_err(|e| SessionError::Io(e.to_string()))?;
    let plot_dir = script_dir.join("plots");
    std::fs::create_dir_all(&plot_dir).map_err(|e| SessionError::Io(e.to_string()))?;

    let mut command = Command::new(&config.install.rscript);
    command
        .arg("--vanilla")
        .arg(&script)
        .arg(token)
        .env("RCRAFT_PLOT_DIR", &plot_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = &config.working_dir {
        command.current_dir(dir);
    }
    if let Some(home) = crate::portable::r_home_for(&config.install.rscript) {
        // RHOME tells Rscript where R is; R_HOME keeps another R's from being used
        command.env("RHOME", &home).env("R_HOME", &home);
    }
    if !config.install.path_prepend.is_empty() {
        let existing = std::env::var_os("PATH").unwrap_or_default();
        let parts = config
            .install
            .path_prepend
            .iter()
            .cloned()
            .chain(std::env::split_paths(&existing));
        if let Ok(joined) = std::env::join_paths(parts) {
            command.env("PATH", joined);
        }
    }
    if let Some(lib) = &config.library {
        crate::library::prepare(lib);
    }
    if let Some(lib) = config.library.as_ref().filter(|l| l.is_dir()) {
        let existing = std::env::var_os("R_LIBS");
        if let Some(value) = crate::library::libs_value(existing.as_deref(), lib) {
            command.env("R_LIBS", value);
        }
    }
    no_console_window(&mut command);

    let mut child = command.spawn().map_err(|e| {
        let _ = std::fs::remove_dir_all(&script_dir);
        SessionError::Spawn(e.to_string())
    })?;
    let stdin = child.stdin.take();
    let (stdout, stderr) = match (child.stdout.take(), child.stderr.take()) {
        (Some(o), Some(e)) => (o, e),
        _ => {
            kill_tree(&mut child);
            let _ = std::fs::remove_dir_all(&script_dir);
            return Err(SessionError::Spawn("no output pipes".into()));
        }
    };

    let (tx, raw) = sync_channel(CHANNEL_CAPACITY);
    spawn_reader(stdout, Stream::Stdout, token.to_string(), tx.clone());
    spawn_reader(stderr, Stream::Stderr, token.to_string(), tx);
    Ok((
        ProcessLink {
            child,
            stdin,
            script_dir,
            plot_dir,
        },
        raw,
    ))
}

impl Link for ProcessLink {
    fn send_run(&mut self, id: RunId, code: &str) -> Result<(), SessionError> {
        let bytes = encode_run(id, code)?;
        let stdin = self.stdin.as_mut().ok_or(SessionError::NotRunning)?;
        stdin
            .write_all(&bytes)
            .and_then(|()| stdin.flush())
            .map_err(|e| SessionError::Io(e.to_string()))
    }

    fn can_wait(&self) -> bool {
        true
    }

    fn can_interrupt(&self) -> bool {
        CAN_SIGNAL
    }

    fn interrupt(&self, pid: u32) -> bool {
        send_interrupt(pid)
    }

    fn kill(&mut self) {
        kill_tree(&mut self.child);
    }

    fn exit_code(&mut self) -> Option<i32> {
        self.stdin = None;
        wait_briefly(&mut self.child)
    }

    /// Asks R to quit (and, when it is idle, gives it a moment to), then
    /// makes sure it is gone and cleans up.
    fn stop(&mut self, idle: bool) {
        if let Some(stdin) = self.stdin.take() {
            // the pipe closes at the block's end, so R reads the end of its input
            let asked = {
                let mut stdin = stdin;
                stdin.write_all(QUIT).and_then(|()| stdin.flush()).is_ok()
            };
            if asked && idle {
                let deadline = Instant::now() + QUIT_GRACE;
                while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(10));
                }
            }
        }
        kill_tree(&mut self.child);
        let _ = std::fs::remove_dir_all(&self.script_dir);
    }

    fn plot_dir(&self) -> &Path {
        &self.plot_dir
    }

    fn fresh(
        &mut self,
        config: &SessionConfig,
        token: &str,
    ) -> Result<(Box<dyn Link>, Receiver<Raw>), SessionError> {
        let (link, raw) = start(config, token)?;
        Ok((Box::new(link), raw))
    }
}

fn make_script_dir() -> Result<PathBuf, SessionError> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("rcraft-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| SessionError::Io(e.to_string()))?;
    Ok(dir)
}

/// Reads one of R's output streams on its own thread, sending what it finds.
fn spawn_reader(
    source: impl Read + Send + 'static,
    stream: Stream,
    token: String,
    tx: SyncSender<Raw>,
) {
    thread::spawn(move || {
        let marker = frame_marker(&token);
        read_chunks(source, marker.as_bytes(), |chunk| {
            let (before, item) = classify(&token, stream, chunk);
            if let Some(text) = before {
                if tx.send(Raw::Text(stream, text)).is_err() {
                    return false;
                }
            }
            tx.send(item).is_ok()
        });
        let _ = tx.send(Raw::Closed(stream));
    });
}

/// Waits for `child` to end, at most `limit`, looking every `step`. Ok(true)
/// when it ended; Ok(false) when the time ran out (it is then stopped).
pub(crate) fn wait_child(
    child: &mut Child,
    limit: Duration,
    step: Duration,
) -> std::io::Result<bool> {
    let started = Instant::now();
    loop {
        match child.try_wait()? {
            Some(_) => return Ok(true),
            None if started.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(false);
            }
            None => platform::sleep(step),
        }
    }
}

/// Whether this system can interrupt R without stopping it.
const CAN_SIGNAL: bool = cfg!(unix);

#[cfg(unix)]
fn send_interrupt(pid: u32) -> bool {
    // `kill -INT 0` would signal a whole process group
    if pid == 0 {
        return false;
    }
    Command::new("kill")
        .args(["-INT", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn send_interrupt(_pid: u32) -> bool {
    false
}

/// Stops the process and everything it started. On Windows `Rscript.exe`
/// starts R as a child, so the whole tree is stopped.
fn kill_tree(child: &mut Child) {
    // Only act on a process we know is still ours: a finished process's id
    // may already belong to something else.
    #[cfg(windows)]
    if matches!(child.try_wait(), Ok(None)) {
        let mut taskkill = Command::new("taskkill");
        taskkill
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        no_console_window(&mut taskkill);
        let _ = taskkill.status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// The exit code, waiting a moment for the process to finish.
fn wait_briefly(child: &mut Child) -> Option<i32> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => return None,
        }
    }
}

#[cfg(windows)]
pub(crate) fn no_console_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(crate) fn no_console_window(_command: &mut Command) {}
