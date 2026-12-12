//! Files: the file dialogs, and the files the data dialog looks at.
//!
//! On desktop the dialogs are the system's own (`rfd`), and a file is a path
//! on the computer's disk.
//!
//! In a browser (P8.5.3) a file the user picks or drops on the window comes
//! as bytes, after the click's frame has ended. RCraft puts it in webR's own
//! file system (`/home/web_user/uploads`), where R reads it, keeps the bytes
//! to look at it (its kind, its text, the files in an archive), and hands the
//! path to the window on a later frame ([`take_received`]). Browse… in the
//! data dialog uses that ([`PickLater`]); the other Browse… and Save…
//! buttons still pick nothing there, rather than crash, until later steps of
//! the browser edition's file phase.

use std::path::{Path, PathBuf};

use rcraft_rdata::sniff::{SniffError, Sniffed};
use rcraft_rdata::unpack::{Inner, UnpackError};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use rfd::FileDialog;

#[cfg(target_arch = "wasm32")]
pub(crate) use web::FileDialog;

#[cfg(not(target_arch = "wasm32"))]
use desktop as current;
#[cfg(target_arch = "wasm32")]
use web as current;

#[cfg(target_arch = "wasm32")]
pub(crate) use web::set_context;

/// A chooser that may answer on a later frame.
pub(crate) trait PickLater {
    /// The file picked, when the chooser answers at once (desktop). In a
    /// browser it returns `None`: the file arrives through
    /// [`take_received`] once it has reached R.
    fn pick_file_or_later(self) -> Option<PathBuf>;
}

/// Whether there is a file at `path`.
pub(crate) fn is_file(path: &Path) -> bool {
    current::is_file(path)
}

/// The files inside the file at `path`, or `None` when it is not packed (see
/// [`rcraft_rdata::unpack::open_path`]).
pub(crate) fn open_packed(path: &Path, max: u64) -> Result<Option<Vec<Inner>>, UnpackError> {
    current::open_packed(path, max)
}

/// Puts a file taken out of the archive at `archive` where R can read it,
/// and says where.
pub(crate) fn take_out(archive: &Path, inner: &Inner) -> Result<PathBuf, UnpackError> {
    current::take_out(archive, inner)
}

/// Looks at the text file at `path`.
pub(crate) fn sniff(path: &Path) -> Result<Sniffed, SniffError> {
    current::sniff(path)
}

/// Whether a file is still on its way to R (a browser only).
pub(crate) fn sending() -> bool {
    current::sending()
}

/// A file the user picked or dropped that has reached R since the last
/// call, or why it could not (a browser only).
pub(crate) fn take_received() -> Option<Result<PathBuf, String>> {
    current::take_received()
}

/// A file dropped on the window as bytes (a browser; desktop drops come
/// with their path).
pub(crate) fn receive_dropped(name: &str, bytes: &[u8]) {
    current::receive_dropped(name, bytes);
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use super::*;
    use rcraft_rdata::{sniff, unpack};

    impl PickLater for rfd::FileDialog {
        fn pick_file_or_later(self) -> Option<PathBuf> {
            self.pick_file()
        }
    }

    pub(super) fn is_file(path: &Path) -> bool {
        path.is_file()
    }

    pub(super) fn open_packed(path: &Path, max: u64) -> Result<Option<Vec<Inner>>, UnpackError> {
        unpack::open_path(path, max)
    }

    pub(super) fn take_out(archive: &Path, inner: &Inner) -> Result<PathBuf, UnpackError> {
        unpack::write_beside(archive, inner)
    }

    pub(super) fn sniff(path: &Path) -> Result<Sniffed, SniffError> {
        sniff::sniff_file(path)
    }

    pub(super) fn sending() -> bool {
        false
    }

    pub(super) fn take_received() -> Option<Result<PathBuf, String>> {
        None
    }

    pub(super) fn receive_dropped(_name: &str, _bytes: &[u8]) {}
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;

    use std::cell::Cell;
    use std::collections::{BTreeMap, VecDeque};
    use std::rc::Rc;

    use eframe::web_sys::{File, HtmlInputElement};
    use rcraft_rdata::{sniff, unpack};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    thread_local! {
        /// Files on their way to R, by their path there.
        static SENDING: Cell<BTreeMap<String, Rc<[u8]>>> = const { Cell::new(BTreeMap::new()) };
        /// Files picked or dropped that have reached R (or why not).
        static RECEIVED: Cell<VecDeque<Result<PathBuf, String>>> =
            const { Cell::new(VecDeque::new()) };
        /// The window, woken when a file arrives.
        static CONTEXT: Cell<Option<eframe::egui::Context>> = const { Cell::new(None) };
    }

    /// Tells this module which window to wake when a file arrives.
    pub(crate) fn set_context(ctx: &eframe::egui::Context) {
        CONTEXT.with(|c| c.set(Some(ctx.clone())));
    }

    fn wake() {
        CONTEXT.with(|c| {
            let ctx = c.take();
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
            c.set(ctx);
        });
    }

    /// Same calls as `rfd::FileDialog`. Only [`PickLater`] picks a file; the
    /// rest pick nothing yet.
    #[derive(Default)]
    pub(crate) struct FileDialog {
        /// The endings the filters name, for the browser's chooser, which
        /// lists those files first (as desktop's first filter does) and
        /// offers all files as well.
        endings: Vec<String>,
    }

    impl FileDialog {
        pub(crate) fn new() -> Self {
            FileDialog::default()
        }
        pub(crate) fn add_filter(
            mut self,
            _name: impl Into<String>,
            ext: &[impl ToString],
        ) -> Self {
            for e in ext {
                let e = e.to_string();
                if e != "*" && !self.endings.contains(&e) {
                    self.endings.push(e);
                }
            }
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

    impl PickLater for FileDialog {
        /// Opens the browser's own file chooser (the click that asked for it
        /// lets the page do so). The file comes through [`take_received`].
        fn pick_file_or_later(self) -> Option<PathBuf> {
            if let Err(why) = open_chooser(&self) {
                arrived(Err(format!(
                    "The browser's file chooser did not open: {why}"
                )));
            }
            None
        }
    }

    fn js_text(e: &JsValue) -> String {
        e.as_string().unwrap_or_else(|| format!("{e:?}"))
    }

    fn open_chooser(dialog: &FileDialog) -> Result<(), String> {
        let document = eframe::web_sys::window()
            .and_then(|w| w.document())
            .ok_or("the page has no document")?;
        let input: HtmlInputElement = document
            .create_element("input")
            .map_err(|e| js_text(&e))?
            .dyn_into()
            .map_err(|_| "not an input box")?;
        input.set_type("file");
        if !dialog.endings.is_empty() {
            let accept: Vec<String> = dialog.endings.iter().map(|e| format!(".{e}")).collect();
            input.set_accept(&accept.join(","));
        }
        let chooser = input.clone();
        let changed = wasm_bindgen::closure::Closure::once_into_js(move || {
            if let Some(file) = chooser.files().and_then(|list| list.get(0)) {
                wasm_bindgen_futures::spawn_local(read_picked(file));
            }
        });
        input.set_onchange(Some(changed.unchecked_ref()));
        input.click();
        Ok(())
    }

    /// Reads a picked file's bytes and sends it to R.
    async fn read_picked(file: File) {
        let name = file.name();
        let read = match JsFuture::from(file.array_buffer()).await {
            Ok(buffer) => js_sys::Uint8Array::new(&buffer).to_vec(),
            Err(e) => {
                arrived(Err(format!(
                    "\"{name}\" could not be read: {}",
                    js_text(&e)
                )));
                return;
            }
        };
        send(&name, read.into(), true);
    }

    /// Where a file named `name` goes in webR's file system.
    fn upload_path(name: &str) -> String {
        format!(
            "{}/{}",
            rcraft_rweb::UPLOAD_FOLDER,
            unpack::safe_file_name(name)
        )
    }

    /// Puts the bytes in webR's file system under `name`; when `announce`,
    /// the path is handed to the window once R has the file.
    fn send(name: &str, bytes: Rc<[u8]>, announce: bool) -> String {
        let path = upload_path(name);
        SENDING.with(|s| {
            let mut sending = s.take();
            sending.insert(path.clone(), Rc::clone(&bytes));
            s.set(sending);
        });
        let to = path.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let sent = rcraft_rweb::upload(&to, bytes).await;
            SENDING.with(|s| {
                let mut sending = s.take();
                sending.remove(&to);
                s.set(sending);
            });
            match sent {
                Ok(()) if announce => arrived(Ok(PathBuf::from(&to))),
                Ok(()) => wake(),
                Err(why) => arrived(Err(format!("The file could not be given to R: {why}"))),
            }
        });
        path
    }

    fn arrived(got: Result<PathBuf, String>) {
        RECEIVED.with(|r| {
            let mut received = r.take();
            received.push_back(got);
            r.set(received);
        });
        wake();
    }

    /// The bytes of the file at `path` in webR's file system, if the user
    /// gave it.
    fn bytes_of(path: &Path) -> Option<Rc<[u8]>> {
        let key = path.to_string_lossy();
        SENDING
            .with(|s| {
                let sending = s.take();
                let found = sending.get(key.as_ref()).cloned();
                s.set(sending);
                found
            })
            .or_else(|| rcraft_rweb::uploaded(&key))
    }

    fn missing() -> std::io::Error {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "it was not found (in the browser, choose it again with Browse…)",
        )
    }

    pub(super) fn is_file(path: &Path) -> bool {
        bytes_of(path).is_some()
    }

    pub(super) fn open_packed(path: &Path, max: u64) -> Result<Option<Vec<Inner>>, UnpackError> {
        let bytes = bytes_of(path).ok_or_else(|| UnpackError::Io(missing().to_string()))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        unpack::open_bytes(&bytes, &name, max)
    }

    pub(super) fn take_out(_archive: &Path, inner: &Inner) -> Result<PathBuf, UnpackError> {
        let path = send(&inner.name, inner.bytes.as_slice().into(), false);
        Ok(PathBuf::from(path))
    }

    pub(super) fn sniff(path: &Path) -> Result<Sniffed, SniffError> {
        let bytes = bytes_of(path).ok_or_else(|| SniffError::Io(missing().to_string()))?;
        let head = bytes.get(..sniff::HEAD_BYTES + 1).unwrap_or(&bytes);
        sniff::sniff_bytes(head, bytes.len() as u64)
    }

    pub(super) fn sending() -> bool {
        SENDING.with(|s| {
            let sending = s.take();
            let any = !sending.is_empty();
            s.set(sending);
            any
        })
    }

    pub(super) fn take_received() -> Option<Result<PathBuf, String>> {
        RECEIVED.with(|r| {
            let mut received = r.take();
            let next = received.pop_front();
            r.set(received);
            next
        })
    }

    pub(super) fn receive_dropped(name: &str, bytes: &[u8]) {
        send(name, bytes.into(), true);
    }
}
