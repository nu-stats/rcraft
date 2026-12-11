//! The desktop window (layout B, "Workbench"; see `design/layouts.html`).
//!
//! Variables over History on the left, the Script above Results in the
//! middle, the Command line below, and a status bar. The interface stays
//! thin (AGENTS.md section 3): it reads the engine and sends it commands.
//!
//! Two ways to show it: a real window ([`run`]), and a picture drawn on the
//! CPU with no window and no graphics driver ([`run_headless`]).

mod app;
mod data_view;
mod dofile_window;
mod error_card;
mod feedback_window;
mod graph_view;
mod headless;
mod help_window;
mod import_dialog;
mod logit_shelf;
pub mod look;
mod model_compare;
mod model_results;
mod model_shelf;
mod plan_window;
pub(crate) use rcraft_engine::manual;
mod files;
mod package_window;
mod packages;
mod plugins_window;
mod portable_offer;
mod prefs;
mod project;
mod properties;
mod result_table;
mod script_file;
mod script_tools;
mod softraster;
#[cfg(not(target_arch = "wasm32"))]
mod softwindow;
mod sources_window;
mod spec_dialog;
mod stata_mode;

pub use headless::{run_headless, HeadlessOptions};
pub use look::Accent;

/// The window title: just the name.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) const WINDOW_TITLE: &str = "RCraft";

#[cfg(not(target_arch = "wasm32"))]
fn run_with(renderer: eframe::Renderer) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([760.0, 480.0]),
        renderer,
        ..Default::default()
    };
    eframe::run_native(
        "RCraft",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx)))),
    )
    .map_err(|e| e.to_string())
}

/// Opens the window and runs until it is closed.
///
/// Drawing uses `wgpu` (Direct3D, Vulkan or Metal), which works on machines
/// where OpenGL does not; if it cannot start, OpenGL is tried, and if that
/// cannot either, the window is drawn on the CPU (see `softwindow.rs`).
#[cfg(not(target_arch = "wasm32"))]
pub fn run() -> Result<(), String> {
    match run_with(eframe::Renderer::Wgpu) {
        Ok(()) => Ok(()),
        Err(first) => match run_with(eframe::Renderer::Glow) {
            Ok(()) => Ok(()),
            Err(second) => {
                eprintln!(
                    "rcraft-desktop: no graphics driver ({first}; {second}); drawing the window in software"
                );
                softwindow::run()
            }
        },
    }
}

/// Opens the window drawn on the CPU, whatever the graphics driver is doing.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_software() -> Result<(), String> {
    softwindow::run()
}

/// The browser edition (P8.5.1): draws the same window on a page's canvas,
/// with WebGL. Returns once the window is running; the browser drives it.
#[cfg(target_arch = "wasm32")]
pub async fn start_web(canvas: eframe::web_sys::HtmlCanvasElement) -> Result<(), String> {
    eframe::WebRunner::new()
        .start(
            canvas,
            eframe::WebOptions::default(),
            Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx)))),
        )
        .await
        .map_err(|e| format!("{e:?}"))?;
    web_notes::note("window running");
    Ok(())
}

/// Timing notes for the browser edition's measurements (P8.5.1), written to
/// the browser's console: when the window runs, when R is ready, and when
/// each command has finished (seen on the next frame), in milliseconds since
/// the page started loading.
#[cfg(target_arch = "wasm32")]
pub(crate) mod web_notes {
    use std::cell::Cell;

    thread_local! {
        static LOGGED: Cell<u64> = const { Cell::new(0) };
    }

    /// Milliseconds since the page started loading.
    pub(crate) fn now_ms() -> f64 {
        eframe::web_sys::window()
            .and_then(|w| w.performance())
            .map_or(0.0, |p| p.now())
    }

    pub(crate) fn note(text: &str) {
        let line = format!("RCraft at {:.0} ms: {text}", now_ms());
        eframe::web_sys::console::info_1(&line.into());
    }

    /// Called each frame with the newest command: its id, whether it has
    /// ended, and its code. Notes each command once, when it has ended.
    pub(crate) fn watch(newest: Option<(u64, bool, &str)>) {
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
}
