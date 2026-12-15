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
