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
pub(crate) use web::{set_context, wake};

/// A chooser that may answer on a later frame.
pub(crate) trait PickLater {
    /// The file picked, when the chooser answers at once (desktop). In a
    /// browser it returns `None`: the file arrives through
    /// [`take_received`] once it has reached R.
    fn pick_file_or_later(self) -> Option<PathBuf>;
    /// As [`PickLater::pick_file_or_later`], but a browser's chooser takes
    /// several files at once (a do-file and the data it reads), all put in
    /// one folder in R's file system. Desktop picks one file: the others are
    /// on the disk already.
    fn pick_files_or_later(self) -> Option<PathBuf>;
    /// As [`PickLater::pick_file_or_later`], for an archive that must reach
    /// the window whole. A browser unpacks a zip that has a do-file in it
    /// (a folder of a do-file and its data); a project zip has its script
    /// in it (`script.do` in Stata mode) and must not be taken for one.
    fn pick_archive_or_later(self) -> Option<PathBuf>;
    /// Where to save: desktop asks with the system's save dialog. A browser
    /// cannot ask; it returns the file name the dialog suggests, and the
    /// file is then downloaded under it ([`write_file`], or [`download`]
    /// for a file R writes).
    fn save_file_or_name(self) -> Option<PathBuf>;
}

/// The bytes of a file (on desktop, read from the disk; in a browser, one
/// the user gave).
pub(crate) fn read_file(path: &Path) -> std::io::Result<Vec<u8>> {
    current::read_file(path)
}

/// Writes `bytes` to the file at `path`. In a browser the page downloads
/// them instead, under the file's name: RCraft's own files cannot reach the
/// user's disk there.
pub(crate) fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    current::write_file(path, bytes)
}

/// Whether a file or a folder is there (in a browser, one the user gave).
pub(crate) fn exists(path: &Path) -> bool {
    current::exists(path)
}

/// Whether File > Open a folder… is offered: in a browser, a folder's files
/// are given to R that way (on desktop they are on the disk already).
pub(crate) fn opens_folders() -> bool {
    current::opens_folders()
}

/// Opens the browser's folder chooser: every file in the folder chosen goes
/// to R, keeping the folder's own layout, and the window then opens its
/// do-file (or its first file). Does nothing on desktop.
pub(crate) fn open_folder_later() {
    current::open_folder_later();
}

/// Of files given at once (several picked, a folder, a packed folder), the
/// ones the window opens, in order: the do-file nearest the top, so a
/// do-file given with its data runs where that data is; or else the first
/// file, followed by the SAS format catalogues when it is a SAS file.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn shown_first(paths: &[String]) -> Vec<String> {
    let ext = |p: &str| {
        Path::new(p)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    };
    let depth = |p: &str| p.matches('/').count();
    if let Some(dofile) = paths
        .iter()
        .filter(|p| matches!(ext(p).as_str(), "do" | "doh"))
        .min_by(|a, b| depth(a).cmp(&depth(b)).then(a.cmp(b)))
    {
        return vec![dofile.clone()];
    }
    let Some(first) = paths.iter().find(|p| ext(p) != "sas7bcat") else {
        return paths.first().cloned().into_iter().collect();
    };
    let mut out = vec![first.clone()];
    if ext(first) == "sas7bdat" {
        out.extend(paths.iter().filter(|p| ext(p) == "sas7bcat").cloned());
    }
    out
}

/// Where a file given with others goes, under `folder`: its path in the set
/// (a folder's own layout, or a packed folder's), each part made safe, so
/// nothing lands above `folder`. `None` when no name is left.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn path_in_set(folder: &str, rel: &str) -> Option<String> {
    let parts: Vec<String> = rel
        .split(['/', '\\'])
        .filter(|p| !matches!(p.trim(), "" | "." | ".."))
        .map(rcraft_rdata::unpack::safe_file_name)
        .collect();
    if parts.is_empty() {
        return None;
    }
    Some(format!(
        "{}/{}",
        folder.trim_end_matches('/'),
        parts.join("/")
    ))
}

/// The folder a packed folder named `name` is unpacked into, under `base`:
/// `base` itself when its files share one top folder (`proj/...`), so they
/// keep that folder's name; or else a folder named after the packed file.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn folder_for(base: &str, name: &str, files: &[&str]) -> String {
    let top = |f: &str| f.split_once(['/', '\\']).map(|(t, _)| t.to_string());
    let first = files.first().and_then(|f| top(f));
    if first.is_some() && files.iter().all(|f| top(f) == first) {
        return base.to_string();
    }
    let mut stem = rcraft_rdata::unpack::safe_file_name(name);
    for end in [
        ".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tgz", ".zip", ".tar",
    ] {
        if stem.to_ascii_lowercase().ends_with(end) {
            stem.truncate(stem.len() - end.len());
            break;
        }
    }
    path_in_set(base, &stem).unwrap_or_else(|| format!("{base}/unpacked"))
}

/// Whether a file is a do-file.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn is_do_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".do") || lower.ends_with(".doh")
}

/// The files of a picked or dropped zip when it is a folder with a do-file in
/// it, which the browser unpacks whole, keeping its layout, so the do-file
/// runs beside the data it reads. `None` for any other file, and for one
/// that must arrive whole (`whole`: a project zip, whose script may be a
/// do-file).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn folder_with_do_file(bytes: &[u8], name: &str, whole: bool, max: u64) -> Option<Vec<Inner>> {
    if whole {
        return None;
    }
    rcraft_rdata::unpack::open_folder(bytes, name, max)
        .ok()
        .flatten()
        .filter(|files| files.iter().any(|f| is_do_file(&f.name)))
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

/// Puts bytes in R's file system under `name` (a browser only; the desktop
/// has no use for it and answers `None`). The path is where R finds it once
/// [`sending`] is false again.
pub(crate) fn give_to_r(name: &str, bytes: &[u8]) -> Option<String> {
    current::give_to_r(name, bytes)
}

/// A file the user picked or dropped that has reached R since the last
/// call, or why it could not (a browser only).
pub(crate) fn take_received() -> Option<Result<PathBuf, String>> {
    current::take_received()
}

/// Files dropped on the window as bytes, with their names (a browser;
/// desktop drops come with their path). Several dropped together go to one
/// folder, as several picked do.
pub(crate) fn receive_dropped(files: &[(&str, &[u8])]) {
    current::receive_dropped(files);
}

/// Whether this edition reads Feather files (the browser edition does not
/// yet: they open in the desktop edition).
pub(crate) fn reads_feather() -> bool {
    current::reads_feather()
}

/// Whether the window can close itself (File > Quit): a browser page cannot,
/// the user closes the tab.
pub(crate) fn can_quit() -> bool {
    current::can_quit()
}

/// Whether the working folder can be chosen (Session > Working folder…): R in a
/// browser has one folder of its own, `/home/web_user`.
pub(crate) fn can_choose_folder() -> bool {
    current::can_choose_folder()
}

/// Whether plugins can be kept: a plugin is a .toml file in a folder of RCraft's
/// own, which a browser page does not have (Packages > Plugins is desktop only).
pub(crate) fn keeps_plugins() -> bool {
    current::keeps_plugins()
}

/// Whether R installs packages from CRAN here. In a browser they come from
/// webR's own package site, for this page only (`bootstrap.R` points
/// `install.packages` there).
pub(crate) fn installs_from_cran() -> bool {
    current::installs_from_cran()
}

/// Whether the file at `path` is large for this edition: a browser gives R
/// limited memory, so reading a file this big can take minutes or fail.
pub(crate) fn is_large(path: &Path) -> bool {
    current::is_large(path)
}

/// The most bytes this edition unpacks from one packed file, all inner files
/// together.
pub(crate) fn unpack_limit() -> u64 {
    current::unpack_limit()
}

/// Whether a file R writes (File > Save data as) comes to the user as a
/// download: a browser's R has its own files, which the user cannot reach.
pub(crate) fn saves_as_download() -> bool {
    current::saves_as_download()
}

/// Hands `bytes` to the user as a downloaded file called `name` (the
/// browser saves it in its downloads folder). Does nothing on desktop, where
/// R has written the file where the user asked.
pub(crate) fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
    current::download(name, bytes)
}

/// Opens the file at `path` with the program the computer uses for it
/// (P2C.17w). A browser cannot: it downloads the file instead, which the
/// caller does with [`download`].
pub(crate) fn open_file(path: &Path) -> Result<(), String> {
    current::open_file(path)
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use super::*;
    use rcraft_rdata::{sniff, unpack};

    impl PickLater for rfd::FileDialog {
        fn pick_file_or_later(self) -> Option<PathBuf> {
            self.pick_file()
        }
        fn pick_files_or_later(self) -> Option<PathBuf> {
            self.pick_file()
        }
        fn pick_archive_or_later(self) -> Option<PathBuf> {
            self.pick_file()
        }
        fn save_file_or_name(self) -> Option<PathBuf> {
            self.save_file()
        }
    }

    pub(super) fn is_file(path: &Path) -> bool {
        path.is_file()
    }

    pub(super) fn read_file(path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    pub(super) fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        std::fs::write(path, bytes)
    }

    pub(super) fn exists(path: &Path) -> bool {
        path.exists()
    }

    pub(super) fn opens_folders() -> bool {
        false
    }

    pub(super) fn open_folder_later() {}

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

    pub(super) fn receive_dropped(_files: &[(&str, &[u8])]) {}

    pub(super) fn give_to_r(_name: &str, _bytes: &[u8]) -> Option<String> {
        None
    }

    pub(super) fn reads_feather() -> bool {
        true
    }

    pub(super) fn installs_from_cran() -> bool {
        true
    }

    pub(super) fn can_quit() -> bool {
        true
    }

    pub(super) fn keeps_plugins() -> bool {
        true
    }

    pub(super) fn can_choose_folder() -> bool {
        true
    }

    pub(super) fn saves_as_download() -> bool {
        false
    }

    pub(super) fn download(_name: &str, _bytes: &[u8]) -> Result<(), String> {
        Ok(())
    }

    /// Starts the system's opener (`explorer`, `open`, `xdg-open`) on the
    /// file and does not wait for the program it starts.
    pub(super) fn open_file(path: &Path) -> Result<(), String> {
        use std::process::{Command, Stdio};
        let opener = if cfg!(target_os = "windows") {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let mut child = Command::new(opener)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("{opener}: {e}"))?;
        // reap it when it ends, so no zombie stays behind
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    pub(super) fn is_large(_path: &Path) -> bool {
        false
    }

    pub(super) fn unpack_limit() -> u64 {
        unpack::MAX_UNPACKED
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;

    use std::cell::Cell;
    use std::collections::{BTreeMap, VecDeque};
    use std::rc::Rc;

    use eframe::web_sys::{Blob, File, HtmlInputElement};
    use rcraft_rdata::{sniff, unpack};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    /// A picked file larger than this is mounted in R's file system in place,
    /// not copied in: webR's own copy fails past about 100 MB (measured), and
    /// the bytes would be held twice. RCraft then keeps only its first bytes,
    /// so a big packed file is not unpacked here.
    const MOUNT_ABOVE: u64 = 64 * 1024 * 1024;

    /// Above this a file gets a note about memory. Measured with webR 0.6.1:
    /// a 500 MB text table was read in about two minutes, so the note is a
    /// heads-up, never a refusal.
    const LARGE_FILE_BYTES: u64 = 200 * 1024 * 1024;

    /// The most a packed file unpacks to here: R in webR has at most 4 GB of
    /// memory, often less, and the unpacked bytes are held twice on the way
    /// (RCraft's copy and the browser's). Desktop allows 4 GB.
    const BROWSER_UNPACKED: u64 = 1_000_000_000;

    /// The start of a big file, and its size.
    type Head = (Rc<[u8]>, u64);

    thread_local! {
        /// Files on their way to R, by their path there.
        static SENDING: Cell<BTreeMap<String, Rc<[u8]>>> = const { Cell::new(BTreeMap::new()) };
        /// Big files mounted in R's file system, in place, by their path
        /// there: their first bytes (to look at them) and their size.
        static HEADS: Cell<BTreeMap<String, Head>> =
            const { Cell::new(BTreeMap::new()) };
        /// Big files being given to R, and the number of the next one's folder.
        static MOUNTING: Cell<u32> = const { Cell::new(0) };
        static MOUNTED: Cell<u32> = const { Cell::new(0) };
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

    pub(crate) fn wake() {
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
        /// The file name the dialog suggests: in a browser, the name a
        /// saved file is downloaded under.
        name: Option<String>,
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
        pub(crate) fn set_file_name(mut self, name: impl Into<String>) -> Self {
            self.name = Some(name.into());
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

    /// What a chooser takes.
    #[derive(Clone, Copy, PartialEq)]
    enum Take {
        One,
        /// One archive that reaches the window whole, never unpacked as a
        /// folder (a project zip).
        Archive,
        Several,
        Folder,
    }

    impl PickLater for FileDialog {
        /// Opens the browser's own file chooser (the click that asked for it
        /// lets the page do so). The file comes through [`take_received`].
        fn pick_file_or_later(self) -> Option<PathBuf> {
            choose(&self, Take::One);
            None
        }
        fn pick_files_or_later(self) -> Option<PathBuf> {
            choose(&self, Take::Several);
            None
        }
        fn pick_archive_or_later(self) -> Option<PathBuf> {
            choose(&self, Take::Archive);
            None
        }
        /// The suggested name: the browser downloads the file under it.
        fn save_file_or_name(self) -> Option<PathBuf> {
            Some(PathBuf::from(
                self.name.unwrap_or_else(|| "download".into()),
            ))
        }
    }

    fn choose(dialog: &FileDialog, take: Take) {
        if let Err(why) = open_chooser(dialog, take) {
            arrived(Err(format!(
                "The browser's file chooser did not open: {why}"
            )));
        }
    }

    pub(super) fn opens_folders() -> bool {
        true
    }

    pub(super) fn open_folder_later() {
        choose(&FileDialog::default(), Take::Folder);
    }

    fn js_text(e: &JsValue) -> String {
        e.as_string().unwrap_or_else(|| format!("{e:?}"))
    }

    fn open_chooser(dialog: &FileDialog, take: Take) -> Result<(), String> {
        let document = eframe::web_sys::window()
            .and_then(|w| w.document())
            .ok_or("the page has no document")?;
        let input: HtmlInputElement = document
            .create_element("input")
            .map_err(|e| js_text(&e))?
            .dyn_into()
            .map_err(|_| "not an input box")?;
        input.set_type("file");
        match take {
            Take::Folder => input.set_webkitdirectory(true),
            // several files are a do-file and its data: every kind is listed
            Take::Several => input.set_multiple(true),
            Take::One | Take::Archive if !dialog.endings.is_empty() => {
                let accept: Vec<String> = dialog.endings.iter().map(|e| format!(".{e}")).collect();
                input.set_accept(&accept.join(","));
            }
            Take::One | Take::Archive => {}
        }
        let chooser = input.clone();
        let changed = wasm_bindgen::closure::Closure::once_into_js(move || {
            let Some(list) = chooser.files() else {
                return;
            };
            let files: Vec<File> = (0..list.length()).filter_map(|i| list.get(i)).collect();
            match files.as_slice() {
                [] => {}
                [file] if take != Take::Folder => {
                    wasm_bindgen_futures::spawn_local(read_picked(
                        file.clone(),
                        take == Take::Archive,
                    ));
                }
                _ => {
                    let set = files
                        .into_iter()
                        .filter_map(|file| {
                            // a folder's files come with their path in it
                            let rel = if take == Take::Folder {
                                js_sys::Reflect::get(
                                    &file,
                                    &JsValue::from_str("webkitRelativePath"),
                                )
                                .ok()
                                .and_then(|p| p.as_string())
                                .filter(|p| !p.is_empty())
                                .unwrap_or_else(|| file.name())
                            } else {
                                file.name()
                            };
                            path_in_set(rcraft_rweb::UPLOAD_FOLDER, &rel)
                                .map(|path| (path, Given::File(file)))
                        })
                        .collect();
                    wasm_bindgen_futures::spawn_local(send_set(set));
                }
            }
        });
        input.set_onchange(Some(changed.unchecked_ref()));
        input.click();
        Ok(())
    }

    /// Reads a picked file's bytes and sends it to R.
    async fn read_picked(file: File, whole: bool) {
        let name = file.name();
        if file.size() > MOUNT_ABOVE as f64 {
            mount_picked(file).await;
            return;
        }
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
        received_one(&name, read.into(), whole);
    }

    /// One file given. A packed folder with a do-file in it is unpacked
    /// whole, keeping its layout, so the do-file runs beside the data it
    /// reads; any other file goes to R as it is.
    fn received_one(name: &str, bytes: Rc<[u8]>, whole: bool) {
        // a big dropped file is mounted, as a big picked one is: webR's own
        // copy fails past about 100 MB (P8.5.3, step 8)
        if bytes.len() as u64 > MOUNT_ABOVE {
            arrived(
                mount_bytes(name, &bytes)
                    .map(PathBuf::from)
                    .map_err(|e| format!("\"{name}\" could not be given to R: {e}")),
            );
            return;
        }
        let Some(files) = folder_with_do_file(&bytes, name, whole, BROWSER_UNPACKED) else {
            send(name, bytes, true);
            return;
        };
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        let folder = folder_for(rcraft_rweb::UPLOAD_FOLDER, name, &names);
        let set = files
            .into_iter()
            .filter_map(|f| {
                path_in_set(&folder, &f.name).map(|path| (path, Given::Bytes(f.bytes.into())))
            })
            .collect();
        wasm_bindgen_futures::spawn_local(send_set(set));
    }

    /// A file given with others: a browser's `File`, or bytes already read.
    enum Given {
        File(File),
        Bytes(Rc<[u8]>),
    }

    /// Gives R files given at once, each at its path, then hands the window
    /// the ones it opens ([`shown_first`]). A file over [`MOUNT_ABOVE`] is
    /// mounted in a folder of its own, as one given alone is.
    async fn send_set(set: Vec<(String, Given)>) {
        bump(&MOUNTING, 1);
        let mut given: Vec<(String, String)> = Vec::new();
        let mut problem = None;
        for (path, item) in set {
            match put(&path, item).await {
                Ok(at) => given.push((path, at)),
                Err(why) => {
                    problem.get_or_insert(why);
                }
            }
        }
        bump(&MOUNTING, -1);
        if let Some(why) = problem {
            arrived(Err(why));
        }
        let paths: Vec<String> = given.iter().map(|(p, _)| p.clone()).collect();
        for path in shown_first(&paths) {
            if let Some((_, at)) = given.iter().find(|(p, _)| *p == path) {
                arrived(Ok(PathBuf::from(at)));
            }
        }
        wake();
    }

    /// Gives R one file of a set at `path`; says where it is.
    async fn put(path: &str, item: Given) -> Result<String, String> {
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        let bytes: Rc<[u8]> = match item {
            Given::File(file) if file.size() > MOUNT_ABOVE as f64 => {
                let size = file.size() as u64;
                return mount_and_look(&file, &name, size)
                    .await
                    .map(|p| p.to_string_lossy().into_owned());
            }
            Given::File(file) => JsFuture::from(file.array_buffer())
                .await
                .map(|b| js_sys::Uint8Array::new(&b).to_vec().into())
                .map_err(|e| format!("\"{name}\" could not be read: {}", js_text(&e)))?,
            Given::Bytes(bytes) => bytes,
        };
        if bytes.len() as u64 > MOUNT_ABOVE {
            return mount_bytes(&name, &bytes)
                .map_err(|e| format!("\"{name}\" could not be given to R: {e}"));
        }
        SENDING.with(|s| {
            let mut sending = s.take();
            sending.insert(path.to_string(), Rc::clone(&bytes));
            s.set(sending);
        });
        let sent = rcraft_rweb::upload(path, bytes).await;
        SENDING.with(|s| {
            let mut sending = s.take();
            sending.remove(path);
            s.set(sending);
        });
        sent.map(|()| path.to_string())
            .map_err(|why| format!("\"{name}\" could not be given to R: {why}"))
    }

    /// Gives R a big file where the browser keeps it, and keeps its start.
    async fn mount_picked(file: File) {
        let name = file.name();
        let size = file.size() as u64;
        bump(&MOUNTING, 1);
        let got = mount_and_look(&file, &name, size).await;
        bump(&MOUNTING, -1);
        arrived(got);
    }

    fn bump(cell: &'static std::thread::LocalKey<Cell<u32>>, by: i32) -> u32 {
        cell.with(|c| {
            let n = c.get().saturating_add_signed(by);
            c.set(n);
            n
        })
    }

    async fn mount_and_look(file: &File, name: &str, size: u64) -> Result<PathBuf, String> {
        let head = file
            .slice_with_f64_and_f64(0.0, (sniff::HEAD_BYTES + 1) as f64)
            .map_err(|e| format!("\"{name}\" could not be read: {}", js_text(&e)))?;
        let head = JsFuture::from(head.array_buffer())
            .await
            .map_err(|e| format!("\"{name}\" could not be read: {}", js_text(&e)))?;
        let head: Rc<[u8]> = js_sys::Uint8Array::new(&head).to_vec().into();
        let folder = bump(&MOUNTED, 1);
        let path = format!(
            "{}/big{folder}/{}",
            rcraft_rweb::UPLOAD_FOLDER,
            unpack::safe_file_name(name)
        );
        rcraft_rweb::mount(&path, file, size)
            .await
            .map_err(|why| format!("The file could not be given to R: {why}"))?;
        HEADS.with(|h| {
            let mut heads = h.take();
            heads.insert(path.clone(), (head, size));
            h.set(heads);
        });
        Ok(PathBuf::from(path))
    }

    /// The start and the size of a big file mounted in R's file system.
    fn head_of(path: &Path) -> Option<Head> {
        let key = path.to_string_lossy();
        HEADS.with(|h| {
            let heads = h.take();
            let found = heads.get(key.as_ref()).cloned();
            h.set(heads);
            found
        })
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
        bytes_of(path).is_some() || head_of(path).is_some()
    }

    pub(super) fn read_file(path: &Path) -> std::io::Result<Vec<u8>> {
        bytes_of(path).map(|b| b.to_vec()).ok_or_else(missing)
    }

    /// The page downloads the bytes under the file's name.
    pub(super) fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let name = path
            .file_name()
            .map_or_else(|| "download".into(), |n| n.to_string_lossy().into_owned());
        download(&name, bytes).map_err(std::io::Error::other)
    }

    pub(super) fn exists(path: &Path) -> bool {
        if is_file(path) {
            return true;
        }
        let folder = path.to_string_lossy();
        let under = format!("{}/", folder.trim_end_matches('/'));
        rcraft_rweb::has_folder(&folder)
            || SENDING.with(|s| {
                let sending = s.take();
                let any = sending.keys().any(|p| p.starts_with(&under));
                s.set(sending);
                any
            })
    }

    pub(super) fn reads_feather() -> bool {
        false
    }

    pub(super) fn installs_from_cran() -> bool {
        false
    }

    pub(super) fn can_quit() -> bool {
        false
    }

    pub(super) fn keeps_plugins() -> bool {
        false
    }

    pub(super) fn can_choose_folder() -> bool {
        false
    }

    pub(super) fn saves_as_download() -> bool {
        true
    }

    pub(super) fn open_file(_path: &Path) -> Result<(), String> {
        Err("a browser downloads the file instead".into())
    }

    /// The page saves the bytes as a file: a link to them, clicked.
    pub(super) fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
        let window = eframe::web_sys::window().ok_or("the page has no window")?;
        let document = window.document().ok_or("the page has no document")?;
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|e| js_text(&e))?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| js_text(&e))?;
        let link: web_sys::HtmlAnchorElement = document
            .create_element("a")
            .map_err(|e| js_text(&e))?
            .dyn_into()
            .map_err(|_| "not a link")?;
        link.set_href(&url);
        link.set_download(name);
        link.click();
        // the browser has the file once the download has started
        let gone = wasm_bindgen::closure::Closure::once_into_js(move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        });
        let _ = window
            .set_timeout_with_callback_and_timeout_and_arguments_0(gone.unchecked_ref(), 60_000);
        Ok(())
    }

    pub(super) fn is_large(path: &Path) -> bool {
        head_of(path).is_some_and(|(_, size)| size > LARGE_FILE_BYTES)
    }

    pub(super) fn unpack_limit() -> u64 {
        BROWSER_UNPACKED
    }

    pub(super) fn open_packed(path: &Path, max: u64) -> Result<Option<Vec<Inner>>, UnpackError> {
        if let Some((head, _)) = head_of(path) {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            return if unpack::is_packed(&name, &head)? {
                Err(UnpackError::Io(format!(
                    "it is a packed file over {} MB, which the browser edition cannot unpack. \
                     Unpack it on your computer first, or use the desktop edition",
                    MOUNT_ABOVE / (1024 * 1024)
                )))
            } else {
                Ok(None)
            };
        }
        let bytes = bytes_of(path).ok_or_else(|| UnpackError::Io(missing().to_string()))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        unpack::open_bytes(&bytes, &name, max).map_err(|e| match e {
            UnpackError::TooLarge(max) => UnpackError::Io(format!(
                "it unpacks to more than {} MB, more than the browser edition unpacks. \
                 Unpack it on your computer first, or use the desktop edition",
                max / 1_000_000
            )),
            other => other,
        })
    }

    pub(super) fn take_out(_archive: &Path, inner: &Inner) -> Result<PathBuf, UnpackError> {
        if inner.bytes.len() as u64 > MOUNT_ABOVE {
            return mount_bytes(&inner.name, &inner.bytes).map(PathBuf::from);
        }
        let path = send(&inner.name, inner.bytes.as_slice().into(), false);
        Ok(PathBuf::from(path))
    }

    /// Gives R a big unpacked file the way a big picked file goes: the bytes
    /// become a browser `Blob`, mounted in R's file system in place (webR's
    /// own copy fails past about 100 MB). RCraft keeps its first bytes.
    fn mount_bytes(name: &str, bytes: &[u8]) -> Result<String, UnpackError> {
        let size = bytes.len() as u64;
        let head: Rc<[u8]> = bytes.get(..sniff::HEAD_BYTES + 1).unwrap_or(bytes).into();
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let blob = Blob::new_with_u8_array_sequence(&parts).map_err(|e| {
            UnpackError::Io(format!("the browser could not hold it: {}", js_text(&e)))
        })?;
        let folder = bump(&MOUNTED, 1);
        let path = format!(
            "{}/big{folder}/{}",
            rcraft_rweb::UPLOAD_FOLDER,
            unpack::safe_file_name(name)
        );
        HEADS.with(|h| {
            let mut heads = h.take();
            heads.insert(path.clone(), (head, size));
            h.set(heads);
        });
        bump(&MOUNTING, 1);
        let to = path.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let got = rcraft_rweb::mount(&to, &blob.into(), size).await;
            bump(&MOUNTING, -1);
            match got {
                Ok(()) => wake(),
                Err(why) => {
                    HEADS.with(|h| {
                        let mut heads = h.take();
                        heads.remove(&to);
                        h.set(heads);
                    });
                    arrived(Err(format!("The file could not be given to R: {why}")));
                }
            }
        });
        Ok(path)
    }

    pub(super) fn sniff(path: &Path) -> Result<Sniffed, SniffError> {
        if let Some((head, size)) = head_of(path) {
            return sniff::sniff_bytes(head.get(..sniff::HEAD_BYTES + 1).unwrap_or(&head), size);
        }
        let bytes = bytes_of(path).ok_or_else(|| SniffError::Io(missing().to_string()))?;
        let head = bytes.get(..sniff::HEAD_BYTES + 1).unwrap_or(&bytes);
        sniff::sniff_bytes(head, bytes.len() as u64)
    }

    pub(super) fn sending() -> bool {
        if MOUNTING.with(Cell::get) > 0 {
            return true;
        }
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

    pub(super) fn give_to_r(name: &str, bytes: &[u8]) -> Option<String> {
        Some(send(name, Rc::from(bytes), false))
    }

    pub(super) fn receive_dropped(files: &[(&str, &[u8])]) {
        match files {
            [] => {}
            [(name, bytes)] => received_one(name, Rc::from(*bytes), false),
            several => {
                let set = several
                    .iter()
                    .filter_map(|(name, bytes)| {
                        path_in_set(rcraft_rweb::UPLOAD_FOLDER, name)
                            .map(|path| (path, Given::Bytes(Rc::from(*bytes))))
                    })
                    .collect();
                wasm_bindgen_futures::spawn_local(send_set(set));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// A Stata project's zip has its script, `script.do`, in it.
    fn stata_project_zip() -> Vec<u8> {
        let project = crate::project::Project::new("p", true);
        crate::project_zip::pack(&crate::project_zip::Parts {
            project: &project,
            script: "asdoc, text(Hello) save(t.docx) replace\n",
            log: "",
            plan: None,
            workspace: Some(&[1, 2, 3]),
            packages: None,
        })
        .unwrap()
    }

    /// The browser edition could not open a Stata-mode project zip (P2C.17w2b):
    /// the zip has a do-file in it, so it was unpacked as a folder of a
    /// do-file and its data, and the window was handed `script.do`.
    #[test]
    fn a_project_zip_with_a_do_file_arrives_whole() {
        let zipped = stata_project_zip();
        let max = 1_000_000_000;
        // taken for a folder with a do-file, as any dropped zip with one is
        let as_folder = folder_with_do_file(&zipped, "p.zip", false, max).unwrap();
        assert!(as_folder.iter().any(|f| f.name.ends_with("script.do")));
        // chosen with Open project: whole, so the project can be read from it
        assert!(folder_with_do_file(&zipped, "p.zip", true, max).is_none());
        assert!(crate::project_zip::read(&zipped, "p.zip").is_ok());
    }

    #[test]
    fn a_zip_without_a_do_file_and_a_plain_file_are_never_a_folder() {
        let project = crate::project::Project::new("p", false);
        let zipped = crate::project_zip::pack(&crate::project_zip::Parts {
            project: &project,
            script: "x <- 1\n",
            log: "",
            plan: None,
            workspace: None,
            packages: None,
        })
        .unwrap();
        assert!(folder_with_do_file(&zipped, "p.zip", false, 1_000_000_000).is_none());
        assert!(folder_with_do_file(b"a,b\n1,2\n", "d.csv", false, 1_000_000_000).is_none());
    }

    #[test]
    fn the_do_file_nearest_the_top_opens_first() {
        let set = strings(&["u/proj/data/a.dta", "u/proj/sub/b.do", "u/proj/run.do"]);
        assert_eq!(shown_first(&set), ["u/proj/run.do"]);
        // without a do-file, the first file, and a SAS file's catalogues
        let set = strings(&["u/formats.sas7bcat", "u/a.sas7bdat", "u/b.csv"]);
        assert_eq!(shown_first(&set), ["u/a.sas7bdat", "u/formats.sas7bcat"]);
        assert_eq!(shown_first(&strings(&["u/b.csv", "u/c.csv"])), ["u/b.csv"]);
        assert_eq!(shown_first(&strings(&["u/f.sas7bcat"])), ["u/f.sas7bcat"]);
        assert!(shown_first(&[]).is_empty());
    }

    #[test]
    fn files_given_together_stay_inside_their_folder() {
        assert_eq!(
            path_in_set("/up", "proj/data/a.dta").as_deref(),
            Some("/up/proj/data/a.dta")
        );
        assert_eq!(
            path_in_set("/up/", "..\\..\\etc/./x:y.do").as_deref(),
            Some("/up/etc/xy.do")
        );
        assert_eq!(path_in_set("/up", "../."), None);
    }

    #[test]
    fn a_packed_folder_keeps_its_own_top_folder() {
        assert_eq!(
            folder_for("/up", "p.zip", &["proj/run.do", "proj/a.dta"]),
            "/up"
        );
        assert_eq!(
            folder_for("/up", "My Work.tar.gz", &["run.do", "a.dta"]),
            "/up/My Work"
        );
        assert_eq!(
            folder_for("/up", "w.zip", &["a/run.do", "b/a.dta"]),
            "/up/w"
        );
        // Windows' own zip tool writes `\` between folders
        assert_eq!(
            folder_for("/up", "p.zip", &["proj\\run.do", "proj\\a.dta"]),
            "/up"
        );
        assert!(is_do_file("RUN.DO") && is_do_file("x.doh") && !is_do_file("x.dta"));
    }
}
