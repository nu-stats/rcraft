//! File dialogs: the system's own on desktop (`rfd`).
//!
//! A browser has no dialog that answers at once: it picks a file or saves one
//! only after the click's frame has ended. Until the browser edition's file
//! phase (P8.5) turns these into two-step uploads and downloads, the browser
//! build uses this stand-in, which shows no dialog and picks nothing, so
//! every Browse… and Save… there is a no-op rather than a crash (P8.5.1).

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use rfd::FileDialog;

#[cfg(target_arch = "wasm32")]
pub(crate) use web::FileDialog;

#[cfg(target_arch = "wasm32")]
mod web {
    use std::path::{Path, PathBuf};

    /// Same calls as `rfd::FileDialog`; nothing is ever picked.
    #[derive(Default)]
    pub(crate) struct FileDialog;

    impl FileDialog {
        pub(crate) fn new() -> Self {
            FileDialog
        }
        pub(crate) fn add_filter(self, _name: impl Into<String>, _ext: &[impl ToString]) -> Self {
            self
        }
        pub(crate) fn set_directory<P: AsRef<Path>>(self, _dir: P) -> Self {
            self
        }
        pub(crate) fn set_file_name(self, _name: impl Into<String>) -> Self {
            self
        }
        pub(crate) fn set_title(self, _title: impl Into<String>) -> Self {
            self
        }
        pub(crate) fn pick_file(self) -> Option<PathBuf> {
            None
        }
        pub(crate) fn pick_folder(self) -> Option<PathBuf> {
            None
        }
        pub(crate) fn save_file(self) -> Option<PathBuf> {
            None
        }
    }
}
