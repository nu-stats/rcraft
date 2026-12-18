//! The browser edition's side of the window's platform seam (P8.5.1,
//! P8.5.2): the window drawn with WebGL on a page's canvas, and R (webR)
//! started on the browser's event loop, since a page has no threads.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use rcraft_engine::Engine;
use rcraft_rhost::SessionConfig;

use super::Platform;
use crate::app::App;

pub(crate) struct Browser;

impl Platform for Browser {
    /// The PNG as it is, through the browser's clipboard.
    fn copy_picture(png: &[u8]) -> Result<(), String> {
        clipboard::write(vec![("image/png", png.to_vec())])
    }

    /// The table as HTML, with its cells as plain text beside it.
    fn copy_html(html: &str, text: &str) -> Result<(), String> {
        clipboard::write(vec![
            ("text/html", html.as_bytes().to_vec()),
            ("text/plain", text.as_bytes().to_vec()),
        ])
    }

    fn take_copy_problem() -> Option<String> {
        clipboard::take_problem()
    }

    fn manual_picture(name: &str) -> Option<Vec<u8>> {
        pictures::get(name)
    }

    fn manual_pictures(names: &[&str]) -> Option<std::collections::HashMap<String, Vec<u8>>> {
        pictures::all(names)
    }

    fn pdf_fonts() -> Result<bool, String> {
        fonts::ready()
    }

    fn package_list_fetch() -> Option<(Box<dyn rcraft_engine::PageFetch>, String)> {
        Some((Box::new(list::Fetch), list::URL.to_string()))
    }

    fn store_kept() -> bool {
        storage::local().is_some()
    }

    fn store_get(key: &str) -> Option<String> {
        storage::local()?
            .get_item(&storage::name(key))
            .ok()
            .flatten()
    }

    fn store_put(key: &str, text: &str) -> bool {
        storage::local().is_some_and(|s| s.set_item(&storage::name(key), text).is_ok())
    }

    fn store_remove(key: &str) {
        if let Some(s) = storage::local() {
            let _ = s.remove_item(&storage::name(key));
        }
    }

    fn blob_kept() -> bool {
        blobs::available()
    }

    fn blob_put(key: &str, bytes: Vec<u8>) {
        blobs::put(key, bytes);
    }

    fn blob_get(key: &str) -> super::Stored {
        blobs::get(key)
    }

    fn blob_remove(key: &str) {
        blobs::remove(key);
    }

    fn take_blob_problem() -> Option<String> {
        blobs::take_problem()
    }

    fn stamp() -> String {
        let now = js_sys::Date::new_0();
        String::from(now.to_locale_string("en-US", &js_sys::Object::new()))
    }

    /// Starts webR on the browser's event loop, so the window opens at once
    /// and shows "Starting R…" meanwhile. There is no folder to start in.
    fn start_engine(_folder: Option<PathBuf>) -> Receiver<Result<Engine, String>> {
        let (tx, rx) = channel();
        wasm_bindgen_futures::spawn_local(async move {
            let result = Engine::start_web(SessionConfig::web())
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
        });
        rx
    }

    fn engine_ready(engine: &Engine) {
        note(&format!("R ready: {}", engine.r_version()));
    }

    fn each_frame(engine: &Engine) {
        watch(
            engine
                .history()
                .entries()
                .last()
                .map(|e| (e.id, e.outcome.is_some(), e.code.as_str())),
        );
    }
}

/// The browser's async Clipboard API (P8.5.4b): `navigator.clipboard.write`
/// with one `ClipboardItem`. It is called through `js_sys::Reflect`, because
/// `web-sys` offers these types only behind its unstable-API build flag.
///
/// The call must come from the click that asked for it (the browser wants
/// a user gesture), so it starts at once; the answer is a promise, and a
/// refusal is kept for [`take_problem`].
mod clipboard {
    use std::cell::RefCell;

    use eframe::web_sys::{Blob, BlobPropertyBag};
    use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    thread_local! {
        static PROBLEM: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    /// The browser's own words for a failure.
    fn why(e: &JsValue) -> String {
        let message = Reflect::get(e, &"message".into())
            .ok()
            .and_then(|m| m.as_string())
            .filter(|m| !m.is_empty());
        let name = Reflect::get(e, &"name".into())
            .ok()
            .and_then(|m| m.as_string())
            .filter(|m| !m.is_empty());
        match (name, message) {
            (Some(n), Some(m)) => format!("{n}: {m}"),
            (Some(t), None) | (None, Some(t)) => t,
            (None, None) => e.as_string().unwrap_or_else(|| format!("{e:?}")),
        }
    }

    fn get(on: &JsValue, name: &str) -> Result<JsValue, String> {
        match Reflect::get(on, &name.into()) {
            Ok(v) if !v.is_undefined() && !v.is_null() => Ok(v),
            _ => Err(format!("this browser has no {name}")),
        }
    }

    /// Starts putting `parts` (type and bytes) on the clipboard as one item.
    pub(super) fn write(parts: Vec<(&'static str, Vec<u8>)>) -> Result<(), String> {
        let failed = |e: JsValue| format!("the browser would not copy: {}", why(&e));
        let global = js_sys::global();
        let navigator = get(&global, "navigator")?;
        let clipboard = get(&navigator, "clipboard").map_err(|_| {
            "the browser's clipboard needs a secure page (https or localhost)".to_string()
        })?;
        let item_type: Function = get(&global, "ClipboardItem")?
            .dyn_into()
            .map_err(|_| "this browser has no ClipboardItem".to_string())?;
        let data = Object::new();
        for (mime, bytes) in parts {
            let options = BlobPropertyBag::new();
            options.set_type(mime);
            let blob = Blob::new_with_u8_array_sequence_and_options(
                &Array::of1(&Uint8Array::from(bytes.as_slice())),
                &options,
            )
            .map_err(failed)?;
            Reflect::set(&data, &mime.into(), &blob).map_err(failed)?;
        }
        let item = Reflect::construct(&item_type, &Array::of1(&data)).map_err(failed)?;
        let write: Function = get(&clipboard, "write")?
            .dyn_into()
            .map_err(|_| "this browser cannot write to the clipboard".to_string())?;
        let promise: Promise = write
            .call1(&clipboard, &Array::of1(&item))
            .map_err(failed)?
            .dyn_into()
            .map_err(|_| "the browser's clipboard gave no answer".to_string())?;
        PROBLEM.with(|p| p.borrow_mut().take());
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(e) = JsFuture::from(promise).await {
                let text = failed(e);
                PROBLEM.with(|p| *p.borrow_mut() = Some(text));
                // draw the window again, so the refusal shows
                super::super::files::wake();
            }
        });
        Ok(())
    }

    /// The refusal of a copy that had started, once.
    pub(super) fn take_problem() -> Option<String> {
        PROBLEM.with(|p| p.borrow_mut().take())
    }
}

/// The manual's pictures (P8.5.4c): the browser edition's program leaves
/// them out (about 4 MB of PNG files, half of what a visitor downloads), so
/// each is fetched from the site's own `manual/` folder the first time a
/// page shows it, then kept for the page's life. The browser caches it too.
mod pictures {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use eframe::web_sys;
    use js_sys::{Function, Promise, Reflect, Uint8Array};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    /// A file is never larger than this (the manual's pictures are under 1 MB).
    const MAX_BYTES: u32 = 16 * 1024 * 1024;

    enum Slot {
        Loading,
        Ready(Vec<u8>),
        /// Handed over, or could not be had: not asked for again.
        Done,
    }

    thread_local! {
        static SLOTS: RefCell<HashMap<String, Slot>> = RefCell::new(HashMap::new());
    }

    enum Kept {
        Loading,
        Got(Vec<u8>),
        Failed,
    }

    thread_local! {
        static KEPT: RefCell<HashMap<String, Kept>> = RefCell::new(HashMap::new());
    }

    /// All of `names` as PNG bytes for the manual's PDF, once every one has
    /// come or failed (a failed one is left out, and the PDF shows its
    /// caption alone); `None` until then. The first call starts the downloads.
    pub(super) fn all(names: &[&str]) -> Option<HashMap<String, Vec<u8>>> {
        let mut waiting = false;
        for name in names {
            let start = KEPT.with(|k| {
                let mut k = k.borrow_mut();
                if k.contains_key(*name) {
                    return false;
                }
                k.insert((*name).to_string(), Kept::Loading);
                true
            });
            if start {
                let name = (*name).to_string();
                wasm_bindgen_futures::spawn_local(async move {
                    let kept = match fetch(&format!("manual/{name}")).await {
                        Ok(bytes) => Kept::Got(bytes),
                        Err(why) => {
                            web_sys::console::warn_1(
                                &format!("manual picture {name}: {why}").into(),
                            );
                            Kept::Failed
                        }
                    };
                    KEPT.with(|k| k.borrow_mut().insert(name, kept));
                    // draw the window again, so the PDF is written
                    super::super::files::wake();
                });
            }
            KEPT.with(|k| {
                waiting |= matches!(k.borrow().get(*name), Some(Kept::Loading) | None);
            });
        }
        if waiting {
            return None;
        }
        Some(KEPT.with(|k| {
            k.borrow()
                .iter()
                .filter_map(|(n, v)| match v {
                    Kept::Got(b) => Some((n.clone(), b.clone())),
                    _ => None,
                })
                .collect()
        }))
    }

    /// The picture's PNG, once it has come, and only once; the first call
    /// starts the download.
    pub(super) fn get(name: &str) -> Option<Vec<u8>> {
        let start = SLOTS.with(|slots| {
            let mut slots = slots.borrow_mut();
            match slots.remove(name) {
                Some(Slot::Ready(bytes)) => {
                    slots.insert(name.to_string(), Slot::Done);
                    return Err(Some(bytes));
                }
                Some(other) => {
                    slots.insert(name.to_string(), other);
                    return Err(None);
                }
                None => {}
            }
            slots.insert(name.to_string(), Slot::Loading);
            Ok(())
        });
        match start {
            Err(answer) => answer,
            Ok(()) => {
                let name = name.to_string();
                wasm_bindgen_futures::spawn_local(async move {
                    let slot = match fetch(&format!("manual/{name}")).await {
                        Ok(bytes) => Slot::Ready(bytes),
                        Err(why) => {
                            web_sys::console::warn_1(
                                &format!("manual picture {name}: {why}").into(),
                            );
                            Slot::Done
                        }
                    };
                    SLOTS.with(|slots| slots.borrow_mut().insert(name, slot));
                    // draw the window again, so the picture shows
                    super::super::files::wake();
                });
                None
            }
        }
    }

    pub(super) async fn fetch(path: &str) -> Result<Vec<u8>, String> {
        let why = |e: JsValue| e.as_string().unwrap_or_else(|| format!("{e:?}"));
        let window = web_sys::window().ok_or("the page has no window")?;
        let response = JsFuture::from(window.fetch_with_str(path))
            .await
            .map_err(why)?;
        let ok = Reflect::get(&response, &"ok".into())
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !ok {
            return Err("the site has no such file".to_string());
        }
        let array_buffer: Function = Reflect::get(&response, &"arrayBuffer".into())
            .map_err(why)?
            .dyn_into()
            .map_err(|_| "no arrayBuffer".to_string())?;
        let promise: Promise = array_buffer
            .call0(&response)
            .map_err(why)?
            .dyn_into()
            .map_err(|_| "no answer".to_string())?;
        let buffer = JsFuture::from(promise).await.map_err(why)?;
        let bytes = Uint8Array::new(&buffer);
        if bytes.length() > MAX_BYTES {
            return Err("the file is too large".to_string());
        }
        Ok(bytes.to_vec())
    }
}

/// The package list of webR's own repository (P8.5.10): the browser edition
/// finds packages there, not on CRAN (CRAN sends no files a page may read, and
/// has no browser builds). The list has names, versions and dependencies, no
/// titles. It is fetched by the page, once the user asks.
mod list {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use rcraft_engine::PageFetch;

    /// webR 0.6.1 carries R 4.6.
    pub(super) const URL: &str = "https://repo.r-wasm.org/bin/emscripten/contrib/4.6/PACKAGES.gz";

    /// `None` while the file is on its way.
    type Slot = Option<Result<Vec<u8>, String>>;

    thread_local! {
        static FILES: RefCell<HashMap<String, Slot>> =
            RefCell::new(HashMap::new());
    }

    pub(super) struct Fetch;

    impl PageFetch for Fetch {
        fn start(&self, url: &str) {
            let url = url.to_string();
            FILES.with(|f| f.borrow_mut().insert(url.clone(), None));
            wasm_bindgen_futures::spawn_local(async move {
                let got = super::pictures::fetch(&url).await;
                FILES.with(|f| f.borrow_mut().insert(url, Some(got)));
            });
        }

        fn take(&self, url: &str) -> Option<Result<Vec<u8>, String>> {
            FILES.with(|f| {
                let mut f = f.borrow_mut();
                match f.get(url) {
                    Some(Some(_)) => f.remove(url).flatten(),
                    _ => None,
                }
            })
        }
    }
}

/// The browser's own storage (P8.5.5): small things kept between visits, such
/// as the preferences and the autosave. Each page address has its own; the
/// keys start with `rcraft.` so they cannot meet another app's.
mod storage {
    use eframe::web_sys::Storage;

    /// `localStorage`, if the browser has it and lets this page use it (a
    /// private window or a blocked setting may not).
    pub(super) fn local() -> Option<Storage> {
        eframe::web_sys::window()?.local_storage().ok().flatten()
    }

    pub(super) fn name(key: &str) -> String {
        format!("rcraft.{key}")
    }
}

/// The browser's own database, IndexedDB (P8.5.5b): big things kept between
/// visits, such as R's saved workspace (localStorage holds only about 5 MB).
/// One database, `rcraft`, with one store, `blobs`, keyed by name. It is used
/// through `js_sys::Reflect`, because its calls answer with events, which
/// [`wait_for`] turns into promises.
mod blobs {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use js_sys::{Array, Function, Promise, Reflect, Uint8Array};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    use super::super::Stored;

    const DATABASE: &str = "rcraft";
    const STORE: &str = "blobs";

    thread_local! {
        static ANSWERS: RefCell<HashMap<String, Stored>> = RefCell::new(HashMap::new());
        static PROBLEM: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    fn indexed_db() -> Option<JsValue> {
        let db = Reflect::get(&js_sys::global(), &"indexedDB".into()).ok()?;
        (!db.is_undefined() && !db.is_null()).then_some(db)
    }

    pub(super) fn available() -> bool {
        indexed_db().is_some()
    }

    fn why(e: JsValue) -> String {
        let named = |key: &str| {
            Reflect::get(&e, &key.into())
                .ok()
                .and_then(|v| v.as_string())
                .filter(|v| !v.is_empty())
        };
        match (named("name"), named("message")) {
            (Some(n), Some(m)) => format!("{n}: {m}"),
            (Some(t), None) | (None, Some(t)) => t,
            (None, None) => e.as_string().unwrap_or_else(|| "the storage failed".into()),
        }
    }

    /// Calls `on.name(args)`.
    fn call(on: &JsValue, name: &str, args: &[JsValue]) -> Result<JsValue, String> {
        let f: Function = Reflect::get(on, &name.into())
            .map_err(why)?
            .dyn_into()
            .map_err(|_| format!("the browser's storage has no {name}"))?;
        let list = Array::new();
        for a in args {
            list.push(a);
        }
        f.apply(on, &list).map_err(why)
    }

    /// A promise that settles when `target` fires `done` (or its error or
    /// abort event); it holds the target's `result`, if it has one.
    fn wait_for(target: &JsValue, done: &str) -> Promise {
        let target = target.clone();
        let done = done.to_string();
        Promise::new(&mut |resolve, reject| {
            let source = target.clone();
            let ok = Closure::once_into_js(move |_e: JsValue| {
                let result = Reflect::get(&source, &"result".into()).unwrap_or(JsValue::UNDEFINED);
                let _ = resolve.call1(&JsValue::UNDEFINED, &result);
            });
            let failed = Closure::once_into_js(move |_e: JsValue| {
                let _ = reject.call1(
                    &JsValue::UNDEFINED,
                    &JsValue::from_str("the browser's storage refused"),
                );
            });
            let _ = Reflect::set(&target, &JsValue::from_str(&done), &ok);
            let _ = Reflect::set(&target, &"onerror".into(), &failed);
            let _ = Reflect::set(&target, &"onabort".into(), &failed);
        })
    }

    async fn open() -> Result<JsValue, String> {
        let factory = indexed_db().ok_or("this browser has no IndexedDB")?;
        let request = call(&factory, "open", &[DATABASE.into(), 1.into()])?;
        // the first visit makes the store
        let made = request.clone();
        let upgrade = Closure::once_into_js(move |_e: JsValue| {
            if let Ok(db) = Reflect::get(&made, &"result".into()) {
                let _ = call(&db, "createObjectStore", &[STORE.into()]);
            }
        });
        Reflect::set(&request, &"onupgradeneeded".into(), &upgrade).map_err(why)?;
        JsFuture::from(wait_for(&request, "onsuccess"))
            .await
            .map_err(why)
    }

    /// The store, in a transaction of this `mode`, and the transaction.
    fn store(db: &JsValue, mode: &str) -> Result<(JsValue, JsValue), String> {
        let tx = call(db, "transaction", &[STORE.into(), mode.into()])?;
        let store = call(&tx, "objectStore", &[STORE.into()])?;
        Ok((store, tx))
    }

    async fn write(key: &str, bytes: Vec<u8>) -> Result<(), String> {
        let db = open().await?;
        let (store, tx) = store(&db, "readwrite")?;
        let done = wait_for(&tx, "oncomplete");
        call(
            &store,
            "put",
            &[Uint8Array::from(bytes.as_slice()).into(), key.into()],
        )?;
        JsFuture::from(done).await.map_err(why)?;
        let _ = call(&db, "close", &[]);
        Ok(())
    }

    async fn delete(key: &str) -> Result<(), String> {
        let db = open().await?;
        let (store, tx) = store(&db, "readwrite")?;
        let done = wait_for(&tx, "oncomplete");
        call(&store, "delete", &[key.into()])?;
        JsFuture::from(done).await.map_err(why)?;
        let _ = call(&db, "close", &[]);
        Ok(())
    }

    async fn read(key: &str) -> Result<Option<Vec<u8>>, String> {
        let db = open().await?;
        let (store, _tx) = store(&db, "readonly")?;
        let request = call(&store, "get", &[key.into()])?;
        let found = JsFuture::from(wait_for(&request, "onsuccess"))
            .await
            .map_err(why)?;
        let _ = call(&db, "close", &[]);
        if found.is_undefined() || found.is_null() {
            return Ok(None);
        }
        Ok(Some(Uint8Array::new(&found).to_vec()))
    }

    fn problem(text: String) {
        PROBLEM.with(|p| *p.borrow_mut() = Some(text));
        super::super::files::wake();
    }

    pub(super) fn put(key: &str, bytes: Vec<u8>) {
        let key = key.to_string();
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(e) = write(&key, bytes).await {
                problem(format!("the browser would not keep your data: {e}"));
            }
        });
    }

    pub(super) fn remove(key: &str) {
        let key = key.to_string();
        // an older answer for it is stale now
        ANSWERS.with(|a| a.borrow_mut().remove(&key));
        wasm_bindgen_futures::spawn_local(async move {
            let _ = delete(&key).await;
        });
    }

    pub(super) fn get(key: &str) -> Stored {
        let asked = ANSWERS.with(|a| {
            let mut answers = a.borrow_mut();
            match answers.get(key) {
                Some(Stored::Pending) => Some(Stored::Pending),
                Some(_) => answers.remove(key),
                None => None,
            }
        });
        if let Some(answer) = asked {
            return answer;
        }
        ANSWERS.with(|a| a.borrow_mut().insert(key.to_string(), Stored::Pending));
        let key = key.to_string();
        wasm_bindgen_futures::spawn_local(async move {
            let answer = match read(&key).await {
                Ok(Some(bytes)) => Stored::Found(bytes),
                Ok(None) => Stored::Missing,
                Err(_) => Stored::Missing,
            };
            ANSWERS.with(|a| a.borrow_mut().insert(key, answer));
            super::super::files::wake();
        });
        Stored::Pending
    }

    pub(super) fn take_problem() -> Option<String> {
        PROBLEM.with(|p| p.borrow_mut().take())
    }
}

/// The PDF writer's fonts (P8.5.4d): the browser edition's program leaves
/// the four Noto font files out (about 1.2 MB compressed) and fetches them
/// from the site's own `fonts/` folder the first time a PDF is asked for.
/// The browser caches them too.
mod fonts {
    use std::cell::Cell;
    use std::cell::RefCell;

    use eframe::web_sys;
    use rcraft_engine::manual_pdf::PdfFace;

    #[derive(Clone, Copy, PartialEq)]
    enum State {
        Idle,
        Loading,
        Ready,
    }

    thread_local! {
        static STATE: Cell<State> = const { Cell::new(State::Idle) };
        static FAILED: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    /// Whether the fonts are here. The first call starts fetching them; the
    /// window is drawn again when they arrive
    pub(super) fn ready() -> Result<bool, String> {
        match STATE.with(Cell::get) {
            State::Ready => Ok(true),
            State::Loading => Ok(false),
            State::Idle => {
                if let Some(why) = FAILED.with(|f| f.borrow_mut().take()) {
                    return Err(format!(
                        "The PDF's fonts could not be fetched ({why}); save again to retry."
                    ));
                }
                STATE.with(|s| s.set(State::Loading));
                wasm_bindgen_futures::spawn_local(async {
                    let mut files = Vec::new();
                    let mut failure = None;
                    for face in PdfFace::ALL {
                        match super::pictures::fetch(&format!("fonts/{}", face.file_name())).await {
                            Ok(bytes) => files.push((face, bytes)),
                            Err(why) => {
                                web_sys::console::warn_1(
                                    &format!("PDF font {}: {why}", face.file_name()).into(),
                                );
                                failure = Some(why);
                                break;
                            }
                        }
                    }
                    match failure {
                        None => {
                            for (face, bytes) in files {
                                face.provide(bytes);
                            }
                            STATE.with(|s| s.set(State::Ready));
                        }
                        Some(why) => {
                            FAILED.with(|f| *f.borrow_mut() = Some(why));
                            STATE.with(|s| s.set(State::Idle));
                        }
                    }
                    super::super::files::wake();
                });
                Ok(false)
            }
        }
    }
}

/// The browser edition (P8.5.1): draws the same window on a page's canvas,
/// with WebGL. Returns once the window is running; the browser drives it.
pub async fn start_web(canvas: eframe::web_sys::HtmlCanvasElement) -> Result<(), String> {
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|cc| {
                super::files::set_context(&cc.egui_ctx);
                Ok(Box::new(App::new(&cc.egui_ctx)))
            }),
        )
        .await
        .map_err(|e| format!("{e:?}"))?;
    note("window running");
    Ok(())
}

// Timing notes for the browser edition's measurements (P8.5.1), written to
// the browser's console: when the window runs, when R is ready, and when
// each command has finished (seen on the next frame), in milliseconds since
// the page started loading.

thread_local! {
    static LOGGED: Cell<u64> = const { Cell::new(0) };
}

/// Milliseconds since the page started loading.
fn now_ms() -> f64 {
    eframe::web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now())
}

fn note(text: &str) {
    let line = format!("RCraft at {:.0} ms: {text}", now_ms());
    eframe::web_sys::console::info_1(&line.into());
}

/// Called each frame with the newest command: its id, whether it has
/// ended, and its code. Notes each command once, when it has ended.
fn watch(newest: Option<(u64, bool, &str)>) {
    let Some((id, done, code)) = newest else {
        return;
    };
    LOGGED.with(|logged| {
        if done && logged.get() != id {
            logged.set(id);
            note(&format!("command {id} finished: {code}"));
        }
    });
}
