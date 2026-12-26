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
    can_choose_folder, can_quit, download, exists, give_to_r, installs_from_cran, is_file,
    is_large, keeps_plugins, open_file, open_folder_later, open_packed, opens_folders, read_file,
    reads_feather, receive_dropped, saves_as_download, sending, sniff, take_out, take_received,
    unpack_limit, write_file, FileDialog, PickLater,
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
/// What the browser's database answered about a key.
// the desktop has no such database: only the browser edition builds the others
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stored {
    /// The look has not ended.
    Pending,
    /// Nothing is kept under it.
    Missing,
    /// The bytes, handed over this once.
    Found(Vec<u8>),
}

pub(crate) trait Platform {
    /// Puts a picture, the bytes of a PNG file, on the clipboard. The
    /// browser's clipboard answers later: `Ok` there means the copy has
    /// started, and a refusal comes through [`take_copy_problem`].
    fn copy_picture(png: &[u8]) -> Result<(), String>;
    /// Puts a formatted table on the clipboard, with `text` for programs that
    /// take plain text only (answers later in the browser, as above).
    fn copy_html(html: &str, text: &str) -> Result<(), String>;
    /// Why a copy that had started was refused, once: only the browser's
    /// clipboard says so after the fact.
    fn take_copy_problem() -> Option<String>;
    /// Starts R and the engine in the background, so the window opens at
    /// once; the answer comes on the channel. `folder` is where R starts.
    fn start_engine(folder: Option<PathBuf>) -> Receiver<Result<Engine, String>>;
    /// R is ready (the browser edition notes the time, for its measurements).
    fn engine_ready(engine: &Engine);
    /// Called each frame while R is ready (the browser edition notes when
    /// each command has finished, for its measurements).
    fn each_frame(engine: &Engine);
    /// The PNG of a manual picture that the program does not carry (the
    /// `lazy-pictures` build of the browser edition), once it has come: the
    /// first call starts the download and answers `None`, and the window is
    /// drawn again when it arrives. The desktop carries every picture.
    fn manual_picture(name: &str) -> Option<Vec<u8>>;
    /// Every one of `names`, a picture the program does not carry, as PNG
    /// bytes, for writing the manual as a PDF: `None` until all have come
    /// (or failed; a missing one is left out), the first call starting the
    /// downloads, and the window is drawn again when the last arrives. The
    /// desktop carries them all, and answers at once with none.
    fn manual_pictures(names: &[&str]) -> Option<std::collections::HashMap<String, Vec<u8>>>;

    /// Whether the PDF writer has its fonts: `Ok(true)` when it has, `Ok(false)`
    /// while they are on their way (the window is drawn again when they
    /// arrive, so the caller asks again then), `Err` with what to tell the
    /// user when they could not be had. The desktop carries them; the browser
    /// edition (`lazy-fonts`) fetches them on the first ask.
    fn pdf_fonts() -> Result<bool, String>;

    /// How the package list is downloaded when the page must do it (the browser
    /// edition): the fetcher and the address of webR's own list. The desktop
    /// downloads on a thread of its own, and answers `None`.
    fn package_list_fetch() -> Option<(Box<dyn rcraft_engine::PageFetch>, String)>;

    /// Whether this edition keeps small things (preferences, the autosave)
    /// in the browser's own storage between visits. The desktop keeps files.
    fn store_kept() -> bool;
    /// What was kept under `key`.
    fn store_get(key: &str) -> Option<String>;
    /// Keeps `text` under `key`; false when the browser has no room or refuses.
    fn store_put(key: &str, text: &str) -> bool;
    /// Forgets what was kept under `key`.
    fn store_remove(key: &str);
    /// Whether this edition keeps big things (R's saved workspace) in the
    /// browser's own database between visits.
    fn blob_kept() -> bool;
    /// Starts keeping `bytes` under `key` (the answer to a refusal comes later,
    /// from [`Platform::take_blob_problem`]).
    fn blob_put(key: &str, bytes: Vec<u8>);
    /// What was kept under `key`: the first call starts the look, and the
    /// window is drawn again when the answer is in. The bytes are handed over once.
    fn blob_get(key: &str) -> Stored;
    /// Forgets what was kept under `key`.
    fn blob_remove(key: &str);
    /// Why the browser would not keep something, once.
    fn take_blob_problem() -> Option<String>;
    /// The date and time now, as words for a person (the browser edition's
    /// autosave says when it was made).
    fn stamp() -> String;
}

/// See [`Platform::copy_picture`].
pub(crate) fn copy_picture(png: &[u8]) -> Result<(), String> {
    Current::copy_picture(png)
}

/// See [`Platform::copy_html`].
pub(crate) fn copy_html(html: &str, text: &str) -> Result<(), String> {
    Current::copy_html(html, text)
}

/// See [`Platform::take_copy_problem`].
pub(crate) fn take_copy_problem() -> Option<String> {
    Current::take_copy_problem()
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

/// See [`Platform::manual_picture`].
pub(crate) fn manual_picture(name: &str) -> Option<Vec<u8>> {
    Current::manual_picture(name)
}

/// See [`Platform::manual_pictures`].
pub(crate) fn manual_pictures(
    names: &[&str],
) -> Option<std::collections::HashMap<String, Vec<u8>>> {
    Current::manual_pictures(names)
}

/// See [`Platform::package_list_fetch`].
pub(crate) fn package_list_fetch() -> Option<(Box<dyn rcraft_engine::PageFetch>, String)> {
    Current::package_list_fetch()
}

/// See [`Platform::pdf_fonts`].
pub(crate) fn pdf_fonts() -> Result<bool, String> {
    Current::pdf_fonts()
}

/// See [`Platform::store_kept`].
pub(crate) fn store_kept() -> bool {
    Current::store_kept()
}

/// See [`Platform::store_get`].
pub(crate) fn store_get(key: &str) -> Option<String> {
    Current::store_get(key)
}

/// See [`Platform::store_put`].
pub(crate) fn store_put(key: &str, text: &str) -> bool {
    Current::store_put(key, text)
}

/// See [`Platform::store_remove`].
pub(crate) fn store_remove(key: &str) {
    Current::store_remove(key);
}

/// See [`Platform::blob_kept`].
pub(crate) fn blob_kept() -> bool {
    Current::blob_kept()
}

/// See [`Platform::blob_put`].
pub(crate) fn blob_put(key: &str, bytes: Vec<u8>) {
    Current::blob_put(key, bytes);
}

/// See [`Platform::blob_get`].
pub(crate) fn blob_get(key: &str) -> Stored {
    Current::blob_get(key)
}

/// See [`Platform::blob_remove`].
pub(crate) fn blob_remove(key: &str) {
    Current::blob_remove(key);
}

/// See [`Platform::take_blob_problem`].
pub(crate) fn take_blob_problem() -> Option<String> {
    Current::take_blob_problem()
}

/// See [`Platform::stamp`].
pub(crate) fn stamp() -> String {
    Current::stamp()
}
