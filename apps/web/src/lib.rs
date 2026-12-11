//! RCraft's browser edition (P8.5): starts the same window as the desktop
//! app on the page's canvas. R is webR, in a Web Worker, reached by messages
//! only (see `rcraft-rhost`'s `webr` module); nothing of R is linked here.
//!
//! Build and try it with `cargo xtask web` and `cargo xtask serve`.

#![cfg(target_arch = "wasm32")]

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// The id of the page's canvas (see the page `cargo xtask web` writes).
const CANVAS_ID: &str = "rcraft";

/// Runs when the page loads the program.
#[wasm_bindgen(start)]
pub fn main() {
    wasm_bindgen_futures::spawn_local(async {
        if let Err(why) = start().await {
            eframe::web_sys::console::error_1(&why.into());
        }
    });
}

async fn start() -> Result<(), String> {
    let canvas = eframe::web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(CANVAS_ID))
        .ok_or_else(|| format!("RCraft: the page has no canvas with id {CANVAS_ID}"))?
        .dyn_into::<eframe::web_sys::HtmlCanvasElement>()
        .map_err(|_| format!("RCraft: {CANVAS_ID} is not a canvas"))?;
    rcraft_ui_egui::start_web(canvas).await
}
