//! P8.5.2: the window's platform seam (`Platform`): what differs between
//! the desktop window and the browser page.
//!
//! Window code calls the functions here, never the desktop-only pieces
//! (native file dialogs, the system clipboard, threads, the native or
//! software-drawn window) and never browser-only ones. Each platform
//! implements [`Platform`]; this module picks one at build time, the only
//! platform branch the window has. `cargo xtask platform` keeps it so.
//!
//! Lower layers have their own seams: `rcraft_core::platform` (clock,
//! background jobs, scratch folder) and the engine's `RSession` (R itself).

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use rcraft_engine::Engine;

mod files;

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
mod softwindow;
#[cfg(not(target_arch = "wasm32"))]
use desktop::Desktop as Current;

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web::Browser as Current;

pub(crate) use files::{
    download, exists, installs_from_cran, is_file, is_large, open_folder_later, open_packed,
    opens_folders, read_file, reads_feather, receive_dropped, saves_as_download, sending, sniff,
    take_out, take_received, unpack_limit, write_file, FileDialog, PickLater,
};

/// The entry points each shell calls: `run` and `run_software` for the
/// desktop app, `start_web` for the browser edition.
pub mod entry {
    #[cfg(not(target_arch = "wasm32"))]
    pub use super::desktop::{run, run_software};
    #[cfg(target_arch = "wasm32")]
    pub use super::web::start_web;
}

/// What the window needs from the platform it runs on.
pub(crate) trait Platform {
    /// Puts a picture (`width` × `height` RGBA pixels) on the clipboard.
    fn copy_picture(width: usize, height: usize, rgba: Vec<u8>) -> Result<(), String>;
    /// Puts a formatted table on the clipboard, with `text` for programs that
    /// take plain text only.
    fn copy_html(html: &str, text: &str) -> Result<(), String>;
    /// Starts R and the engine in the background, so the window opens at
    /// once; the answer comes on the channel. `folder` is where R starts.
    fn start_engine(folder: Option<PathBuf>) -> Receiver<Result<Engine, String>>;
    /// R is ready (the browser edition notes the time, for its measurements).
    fn engine_ready(engine: &Engine);
    /// Called each frame while R is ready (the browser edition notes when
    /// each command has finished, for its measurements).
    fn each_frame(engine: &Engine);
}

/// See [`Platform::copy_picture`].
pub(crate) fn copy_picture(width: usize, height: usize, rgba: Vec<u8>) -> Result<(), String> {
    Current::copy_picture(width, height, rgba)
}

/// See [`Platform::copy_html`].
pub(crate) fn copy_html(html: &str, text: &str) -> Result<(), String> {
    Current::copy_html(html, text)
}

/// See [`Platform::start_engine`].
pub(crate) fn start_engine(folder: Option<PathBuf>) -> Receiver<Result<Engine, String>> {
    Current::start_engine(folder)
}

/// See [`Platform::engine_ready`].
pub(crate) fn engine_ready(engine: &Engine) {
    Current::engine_ready(engine);
}

/// See [`Platform::each_frame`].
pub(crate) fn each_frame(engine: &Engine) {
    Current::each_frame(engine);
}
