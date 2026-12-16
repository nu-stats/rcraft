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

    fn pdf_fonts() -> Result<(), String> {
        fonts::ready()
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
    /// window is drawn again when they arrive, and a failed fetch is told
    /// once (the next ask tries again).
    pub(super) fn ready() -> Result<(), String> {
        match STATE.with(Cell::get) {
            State::Ready => Ok(()),
            State::Loading => Err("The PDF's fonts are loading; save again in a moment.".into()),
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
                Err("The PDF's fonts are loading; save again in a moment.".into())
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
