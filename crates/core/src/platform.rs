//! P8.5.2: the platform seam for code that the desktop app and the browser
//! edition share.
//!
//! In a browser (wasm32) parts of Rust's standard library compile but panic
//! when called: threads, pauses, std's clock (`Instant`, `SystemTime`), a
//! channel wait with a time limit, the temporary folder and the process id.
//! Shared code uses this module instead, which answers each one on both
//! builds. `cargo xtask platform` fails when code outside the seam calls the
//! std versions, so the list of crash spots cannot grow back.
//!
//! The desktop answers are std's own, so the desktop app behaves exactly as
//! before. The browser answers live in [`browser`], compiled on every build
//! so they are tested on desktop too.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// A clock that works in both builds: std's own on desktop, the page's
/// `performance.now()` and `Date.now()` in a browser.
pub use web_time::{Instant, SystemTime, UNIX_EPOCH};

/// Whether this is the browser edition.
pub const IN_BROWSER: bool = cfg!(target_arch = "wasm32");

/// Whether this build may block: wait for R, pause, or wait on a channel.
/// A browser page cannot (everything it waits for arrives only after the
/// current frame's work returns), so there these calls return at once.
pub const CAN_WAIT: bool = !IN_BROWSER;

#[cfg(not(target_arch = "wasm32"))]
use desktop as current;

#[cfg(target_arch = "wasm32")]
use browser as current;

/// Runs `job` in the background, under `name`. False when it could not
/// start: a browser has no threads, so there the job is dropped unrun and
/// whatever it would have sent never comes (callers treat a closed channel
/// as a failed job, never as a crash).
pub fn spawn(name: &str, job: impl FnOnce() + Send + 'static) -> bool {
    current::spawn(name, job)
}

/// Pauses for `time`. In a browser it returns at once (see [`CAN_WAIT`]).
pub fn sleep(time: Duration) {
    current::sleep(time);
}

/// The next message on `rx`, waiting at most `wait`. In a browser it takes
/// only what has already come (see [`CAN_WAIT`]).
pub fn recv_timeout<T>(rx: &Receiver<T>, wait: Duration) -> Result<T, RecvTimeoutError> {
    current::recv_timeout(rx, wait)
}

/// This program's process id; 0 in a browser.
pub fn process_id() -> u32 {
    current::process_id()
}

/// The folder for short-lived files: the system's temporary folder on
/// desktop, `/tmp` in webR's own file system in a browser.
pub fn scratch_dir() -> PathBuf {
    current::scratch_dir()
}

/// `rcraft-<process id>-<name>` in [`scratch_dir`] (`rcraft-<name>` in a
/// browser, where there is one RCraft per page).
pub fn scratch_path(name: &str) -> PathBuf {
    current::scratch_path(name)
}

/// `Send` on desktop, where the engine starts on a background thread;
/// nothing in a browser, which has no threads and whose handles to the page
/// (webR's among them) cannot be sent.
#[cfg(not(target_arch = "wasm32"))]
pub trait MaybeSend: Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + ?Sized> MaybeSend for T {}

/// `Send` on desktop; nothing in a browser.
#[cfg(target_arch = "wasm32")]
pub trait MaybeSend {}
#[cfg(target_arch = "wasm32")]
impl<T: ?Sized> MaybeSend for T {}

/// The processor this build is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cpu {
    X86_64,
    Aarch64,
    /// Anything else, a browser's WebAssembly included.
    Other,
}

/// The processor this build is for.
pub const CPU: Cpu = if cfg!(target_arch = "x86_64") {
    Cpu::X86_64
} else if cfg!(target_arch = "aarch64") {
    Cpu::Aarch64
} else {
    Cpu::Other
};

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use super::*;

    pub(super) fn spawn(name: &str, job: impl FnOnce() + Send + 'static) -> bool {
        std::thread::Builder::new()
            .name(name.to_string())
            .spawn(job)
            .is_ok()
    }

    pub(super) fn sleep(time: Duration) {
        std::thread::sleep(time);
    }

    pub(super) fn recv_timeout<T>(rx: &Receiver<T>, wait: Duration) -> Result<T, RecvTimeoutError> {
        rx.recv_timeout(wait)
    }

    pub(super) fn process_id() -> u32 {
        std::process::id()
    }

    pub(super) fn scratch_dir() -> PathBuf {
        std::env::temp_dir()
    }

    pub(super) fn scratch_path(name: &str) -> PathBuf {
        scratch_dir().join(format!("rcraft-{}-{name}", process_id()))
    }
}

/// The browser's answers. Compiled on every build, so desktop tests cover
/// them; used only in the browser edition.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub mod browser {
    use std::sync::mpsc::TryRecvError;

    use super::*;

    /// No threads: the job is dropped unrun.
    pub fn spawn(_name: &str, _job: impl FnOnce() + Send + 'static) -> bool {
        false
    }

    /// No pauses.
    pub fn sleep(_time: Duration) {}

    /// Only what has already come.
    pub fn recv_timeout<T>(rx: &Receiver<T>, _wait: Duration) -> Result<T, RecvTimeoutError> {
        rx.try_recv().map_err(|e| match e {
            TryRecvError::Empty => RecvTimeoutError::Timeout,
            TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
        })
    }

    pub fn process_id() -> u32 {
        0
    }

    /// webR's own file system (R writes its files there too).
    pub fn scratch_dir() -> PathBuf {
        PathBuf::from("/tmp")
    }

    pub fn scratch_path(name: &str) -> PathBuf {
        scratch_dir().join(format!("rcraft-{name}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn the_desktop_answers_are_std_s() {
        const { assert!(!IN_BROWSER) };
        const { assert!(CAN_WAIT) };
        assert_eq!(process_id(), std::process::id());
        assert_eq!(scratch_dir(), std::env::temp_dir());
        assert_eq!(
            scratch_path("x"),
            std::env::temp_dir().join(format!("rcraft-{}-x", std::process::id()))
        );
        let (tx, rx) = channel();
        assert!(spawn("platform-test", move || {
            let _ = tx.send(7);
        }));
        assert_eq!(recv_timeout(&rx, Duration::from_secs(10)), Ok(7));
        let before = Instant::now();
        sleep(Duration::from_millis(5));
        assert!(before.elapsed() >= Duration::from_millis(5));
    }

    #[test]
    fn the_browser_answers_never_block_or_panic() {
        let (tx, rx) = channel::<u8>();
        assert!(!browser::spawn("x", || {}));
        assert_eq!(
            browser::recv_timeout(&rx, Duration::from_secs(3600)),
            Err(RecvTimeoutError::Timeout)
        );
        tx.send(3).ok();
        assert_eq!(browser::recv_timeout(&rx, Duration::ZERO), Ok(3));
        drop(tx);
        assert_eq!(
            browser::recv_timeout(&rx, Duration::ZERO),
            Err(RecvTimeoutError::Disconnected)
        );
        let before = Instant::now();
        browser::sleep(Duration::from_secs(3600));
        assert!(before.elapsed() < Duration::from_secs(60));
        assert_eq!(browser::process_id(), 0);
        assert_eq!(browser::scratch_path("t"), PathBuf::from("/tmp/rcraft-t"));
    }

    #[test]
    fn the_cpu_is_known_on_desktop_builds() {
        assert_ne!(CPU, Cpu::Other);
    }
}
