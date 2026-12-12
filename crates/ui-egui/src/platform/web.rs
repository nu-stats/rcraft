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
    /// Not yet: P8.5's graphs phase.
    fn copy_picture(_width: usize, _height: usize, _rgba: Vec<u8>) -> Result<(), String> {
        Err("copying a picture does not work in the browser edition yet".into())
    }

    /// Not yet: P8.5's graphs and exports phase.
    fn copy_html(_html: &str, _text: &str) -> Result<(), String> {
        Err("copying a formatted table does not work in the browser edition yet".into())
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
