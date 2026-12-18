//! The desktop's side of the window's platform seam: a native window
//! (or one drawn on the CPU), the system clipboard, and R found on the
//! computer and started on a background thread.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use rcraft_engine::Engine;
use rcraft_rhost::{Env, SessionConfig, MIN_VERSION};

use super::Platform;
use crate::app::{App, NO_R_FOUND};

/// The window title: just the name.
pub(crate) const WINDOW_TITLE: &str = "RCraft";

pub(crate) struct Desktop;

/// The PNG `bytes` as a picture for the clipboard: width, height and
/// straight (not premultiplied) RGBA pixels.
fn clipboard_pixels(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| format!("could not read the plot: {e}"))?
        .to_rgba8();
    let (width, height) = (img.width() as usize, img.height() as usize);
    Ok((width, height, img.into_raw()))
}

impl Platform for Desktop {
    fn copy_picture(png: &[u8]) -> Result<(), String> {
        let (width, height, rgba) = clipboard_pixels(png)?;
        let image = arboard::ImageData {
            width,
            height,
            bytes: rgba.into(),
        };
        let mut clipboard =
            arboard::Clipboard::new().map_err(|e| format!("could not reach the clipboard: {e}"))?;
        clipboard
            .set_image(image)
            .map_err(|e| format!("could not copy the plot: {e}"))
    }

    fn copy_html(html: &str, text: &str) -> Result<(), String> {
        let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        clipboard
            .set_html(html, Some(text))
            .map_err(|e| e.to_string())
    }

    /// The desktop's clipboard answers at once, so nothing comes late.
    fn take_copy_problem() -> Option<String> {
        None
    }

    /// The desktop carries every picture, so none is ever asked for.
    fn manual_picture(_name: &str) -> Option<Vec<u8>> {
        None
    }

    fn manual_pictures(_names: &[&str]) -> Option<std::collections::HashMap<String, Vec<u8>>> {
        Some(std::collections::HashMap::new())
    }

    fn pdf_fonts() -> Result<bool, String> {
        Ok(true)
    }

    fn package_list_fetch() -> Option<(Box<dyn rcraft_engine::PageFetch>, String)> {
        None
    }

    fn store_kept() -> bool {
        false
    }

    fn store_get(_key: &str) -> Option<String> {
        None
    }

    fn store_put(_key: &str, _text: &str) -> bool {
        false
    }

    fn store_remove(_key: &str) {}

    fn stamp() -> String {
        String::new()
    }

    fn blob_kept() -> bool {
        false
    }

    fn blob_put(_key: &str, _bytes: Vec<u8>) {}

    fn blob_get(_key: &str) -> super::Stored {
        super::Stored::Missing
    }

    fn blob_remove(_key: &str) {}

    fn take_blob_problem() -> Option<String> {
        None
    }

    /// Finds R and starts the engine on another thread, so the window opens
    /// at once and shows "Starting R…" meanwhile.
    fn start_engine(folder: Option<PathBuf>) -> Receiver<Result<Engine, String>> {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let result = (|| {
                let install = rcraft_rhost::find_installs(&Env::from_process())
                    .into_iter()
                    .find(|i| i.is_supported())
                    .ok_or_else(|| {
                        format!("{NO_R_FOUND} RCraft needs R {MIN_VERSION} or later.")
                    })?;
                let mut config = SessionConfig::new(install);
                config.working_dir = folder;
                Engine::start(config).map_err(|e| e.to_string())
            })();
            let _ = tx.send(result);
        });
        rx
    }

    fn engine_ready(_engine: &Engine) {}

    fn each_frame(_engine: &Engine) {}
}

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
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
    .map_err(|e| e.to_string())
}

/// Opens the window and runs until it is closed.
///
/// Drawing uses `wgpu` (Direct3D, Vulkan or Metal), which works on machines
/// where OpenGL does not; if it cannot start, OpenGL is tried, and if that
/// cannot either, the window is drawn on the CPU (see `softwindow.rs`).
pub fn run() -> Result<(), String> {
    match run_with(eframe::Renderer::Wgpu) {
        Ok(()) => Ok(()),
        Err(first) => match run_with(eframe::Renderer::Glow) {
            Ok(()) => Ok(()),
            Err(second) => {
                eprintln!(
                    "rcraft-desktop: no graphics driver ({first}; {second}); drawing the window in software"
                );
                super::softwindow::run()
            }
        },
    }
}

/// Opens the window drawn on the CPU, whatever the graphics driver is doing.
pub fn run_software() -> Result<(), String> {
    super::softwindow::run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clipboard_gets_straight_rgba_pixels_and_garbage_is_an_error() {
        let mut img = image::RgbaImage::new(2, 1);
        img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        img.put_pixel(1, 0, image::Rgba([0, 0, 255, 128]));
        let mut png = Vec::new();
        assert!(img
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .is_ok());
        let clip = clipboard_pixels(&png);
        assert!(clip.is_ok());
        if let Ok((width, height, bytes)) = clip {
            assert_eq!((width, height), (2, 1));
            // half-clear kept as it is
            assert_eq!(&bytes[..], &[255, 0, 0, 255, 0, 0, 255, 128]);
        }
        assert!(clipboard_pixels(b"not a png").is_err());
        assert!(clipboard_pixels(&[]).is_err());
    }
}
