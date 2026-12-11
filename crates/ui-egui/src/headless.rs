//! Draws the real window to a PNG file with no window and no graphics
//! driver: the same `App` runs frame by frame, and the software rasterizer
//! paints what egui produces.
//!
//! Used to look at the interface on machines where no window can open, and
//! for pictures in the documentation. With a demo file, each line in it is
//! run as a typed command first, one at a time.

use rcraft_core::platform::Instant;
use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{self, Color32, Pos2, Rect};

use crate::app::App;
use crate::look::Accent;
use crate::softraster::{encode_png, Canvas, Textures, MAX_SIDE};

/// Frames to wait after the last command, so the window has settled.
const SETTLE_FRAMES: u32 = 15;
/// Give up after this long (R failing to start, a command that never ends).
const GIVE_UP: Duration = Duration::from_secs(90);
/// Most demo lines read.
const MAX_DEMO_LINES: usize = 200;

#[derive(Clone, Debug)]
pub struct HeadlessOptions {
    pub output: PathBuf,
    pub demo: Option<PathBuf>,
    pub dark: bool,
    /// Show the Data tab instead of Results.
    pub show_data: bool,
    /// Show the Objects list instead of Variables.
    pub show_objects: bool,
    /// List only variables of this type (`Factors`, `Numbers`, ...).
    pub filter: Option<String>,
    /// After the demo, open this Data menu dialog (`"Sort rows"`) ...
    pub dialog: Option<String>,
    /// After the demo, show the Help window on this dialog's page instead.
    pub dialog_help: Option<String>,
    /// After everything else has settled, press the primary mouse button at
    /// each of these points (in points, from the top left), one after the
    /// other, letting the window settle between them.
    pub clicks: Vec<[f32; 2]>,
    /// ... with these values set, as (widget id, value).
    pub set: Vec<(String, String)>,
    /// Open "Use my file" on this file.
    pub import: Option<PathBuf>,
    /// The recent files "Use my file" offers, newest first. A picture never
    /// reads or changes the user's own list.
    pub recent: Vec<String>,
    /// Open the Packages window on this tab (`find` or `installed`) ...
    pub packages: Option<String>,
    /// ... with this search typed in and this package selected ...
    pub packages_query: String,
    pub packages_select: Option<String>,
    /// ... and the install list for it showing, waiting for a yes ...
    pub packages_confirm: bool,
    /// ... or a made-up install failure (`compiler`, `newer-r`, `network`) ...
    pub packages_failure: Option<String>,
    /// ... or a package list file opened in the Project list tab.
    pub packages_lock: Option<PathBuf>,
    /// ... with the task views from a downloaded `Views.rds`, and this one open.
    pub packages_views: Option<PathBuf>,
    pub packages_view: Option<String>,
    /// ... or a made-up GitHub install waiting for its yes.
    pub packages_source_demo: bool,
    /// ... over the package list read from this downloaded `packages.rds` (a
    /// small made-up list when none). A picture never reaches the network or
    /// reads the user's own cache.
    pub packages_from: Option<PathBuf>,
    /// Stata mode on, the demo lines run as Stata ...
    pub stata: bool,
    /// ... and this file in the Script Editor.
    pub script: Option<PathBuf>,
    /// Show the differences guide on the command of this Stata line.
    pub stata_guide: Option<String>,
    /// Open the do-file window on this file (P2C) ...
    pub dofile: Option<PathBuf>,
    /// ... and run it on R.
    pub dofile_run: bool,
    /// Text in the Command box, and the height of the Command panel in points.
    pub command_text: Option<String>,
    pub command_height: Option<f32>,
    pub accent: Accent,
    /// Width and height in points.
    pub size: [u32; 2],
    pub pixels_per_point: f32,
}

impl HeadlessOptions {
    pub fn new(output: PathBuf) -> HeadlessOptions {
        HeadlessOptions {
            output,
            demo: None,
            dark: false,
            show_data: false,
            show_objects: false,
            filter: None,
            dialog: None,
            dialog_help: None,
            clicks: Vec::new(),
            set: Vec::new(),
            import: None,
            recent: Vec::new(),
            packages: None,
            packages_query: String::new(),
            packages_select: None,
            packages_confirm: false,
            packages_failure: None,
            packages_lock: None,
            packages_views: None,
            packages_view: None,
            packages_source_demo: false,
            packages_from: None,
            stata: false,
            script: None,
            stata_guide: None,
            dofile: None,
            dofile_run: false,
            command_text: None,
            command_height: None,
            accent: Accent::default(),
            size: [1240, 780],
            pixels_per_point: 1.0,
        }
    }
}

/// Runs the window offscreen and writes the picture.
pub fn run_headless(options: &HeadlessOptions) -> Result<(), String> {
    let ppp = options.pixels_per_point.clamp(0.5, 4.0);
    let side = |points: u32| ((points as f32 * ppp).round() as usize).clamp(1, MAX_SIDE);
    let (width, height) = (side(options.size[0]), side(options.size[1]));
    let demo = read_demo(options.demo.as_deref())?;

    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(ppp);
    let mut app = App::new(&ctx);
    app.keep_settings(false);
    let mut recent = rcraft_rhost::recent::Recent::at(None);
    for path in options.recent.iter().rev() {
        recent.add(path);
    }
    app.use_recent(recent);
    app.set_theme(
        &ctx,
        if options.dark {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        },
    );
    app.set_accent(&ctx, options.accent);
    if options.stata {
        app.set_stata_mode(&ctx, true);
    }
    if let Some(path) = &options.script {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        app.set_script(&text);
    }
    if let Some(line) = &options.stata_guide {
        app.show_stata_guide(line);
    }
    let mut dofile_opened = options.dofile.is_none();
    if let Some(text) = &options.command_text {
        app.set_command_text(&ctx, text);
    }
    if options.show_data {
        app.show_data(&ctx);
    }
    if options.show_objects {
        app.show_objects(&ctx);
    }
    if let Some(name) = &options.filter {
        app.filter_variables(&ctx, name)?;
    }
    if let Some(path) = &options.import {
        app.open_import(path);
    }
    if let Some(tab) = &options.packages {
        app.show_packages(
            tab,
            &options.packages_query,
            options.packages_select.as_deref(),
            options.packages_confirm,
            options.packages_from.as_deref(),
        )?;
        if let Some(kind) = &options.packages_failure {
            app.show_packages_failure(kind)?;
        }
        if let Some(path) = &options.packages_lock {
            app.show_packages_lock(path)?;
        }
        if let Some(path) = &options.packages_views {
            app.show_packages_views(path, options.packages_view.as_deref())?;
        }
        if options.packages_source_demo {
            app.show_packages_source_demo();
        }
    }

    let screen = Rect::from_min_size(
        Pos2::ZERO,
        egui::vec2(width as f32 / ppp, height as f32 / ppp),
    );
    let mut textures = Textures::default();
    let started = Instant::now();
    let (mut next, mut settled) = (0usize, 0u32);
    let mut dialog_opened = false;
    let mut clicks = options.clicks.iter();
    let mut pending: std::collections::VecDeque<Vec<egui::Event>> =
        std::collections::VecDeque::new();
    let mut shapes: Vec<egui::epaint::ClippedShape>;
    loop {
        // the Command panel as if dragged to this height
        if let Some(h) = options.command_height {
            let state = egui::containers::panel::PanelState {
                rect: Rect::from_min_size(
                    Pos2::new(0.0, screen.height() - h),
                    egui::vec2(screen.width(), h),
                ),
            };
            ctx.data_mut(|d| d.insert_persisted(egui::Id::new("command"), state));
        }
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(started.elapsed().as_secs_f64()),
            focused: true,
            events: pending.pop_front().unwrap_or_default(),
            ..Default::default()
        };
        let output = ctx.run(raw, |ctx| app.ui(ctx));
        textures.apply(&output.textures_delta);
        shapes = output.shapes;

        if app.is_settled() {
            match demo.get(next) {
                Some(code) if app.is_ready() => {
                    if options.stata {
                        app.submit_stata(&ctx, code);
                    } else {
                        app.submit_typed(code);
                    }
                    next += 1;
                    settled = 0;
                }
                // the do-file, once R is ready (and after the demo)
                None if !dofile_opened && app.is_ready() => {
                    if let Some(path) = &options.dofile {
                        app.open_dofile(path, options.dofile_run);
                    }
                    dofile_opened = true;
                    settled = 0;
                }
                // after the demo, once the data frame has come over
                None if !dialog_opened && settled >= SETTLE_FRAMES / 2 => {
                    if let Some(entry) = &options.dialog {
                        app.open_dialog(&ctx, entry, &options.set)?;
                        settled = 0;
                    }
                    if let Some(entry) = &options.dialog_help {
                        app.show_dialog_help(entry)?;
                        settled = 0;
                    }
                    dialog_opened = true;
                }
                _ => settled += 1,
            }
        }
        if settled >= SETTLE_FRAMES && pending.is_empty() {
            // the next click, as three frames: the pointer arrives, presses, lets go
            if let Some(&[x, y]) = clicks.next() {
                let pos = Pos2::new(x, y);
                let button = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                pending.push_back(vec![egui::Event::PointerMoved(pos)]);
                pending.push_back(vec![button(true)]);
                pending.push_back(vec![button(false)]);
                settled = 0;
            } else {
                break;
            }
        }
        if started.elapsed() > GIVE_UP {
            return Err("the window did not settle within 90 seconds".into());
        }
        rcraft_core::platform::sleep(Duration::from_millis(30));
    }

    let background = if options.dark {
        Color32::from_rgb(26, 32, 39)
    } else {
        Color32::from_rgb(244, 246, 248)
    };
    let mut canvas = Canvas::new(width, height, background);
    let primitives = ctx.tessellate(shapes, ppp);
    canvas.draw(&primitives, &textures, ppp);
    let png = compressed_png(canvas.width, canvas.height, &canvas.pixels);
    std::fs::write(&options.output, png)
        .map_err(|e| format!("could not write {}: {e}", options.output.display()))
}

/// The picture as a compressed PNG (the manual's pictures are compiled into
/// the program, P2A.6), or the plain one `encode_png` writes if that fails.
/// The window is opaque, so red, green and blue are enough.
fn compressed_png(width: usize, height: usize, pixels: &[Color32]) -> Vec<u8> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let rgb: Vec<u8> = pixels
        .iter()
        .take(width.saturating_mul(height))
        .flat_map(|p| {
            let [r, g, b, _] = p.to_srgba_unmultiplied();
            [r, g, b]
        })
        .collect();
    let mut out = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut out, CompressionType::Best, FilterType::Adaptive);
    // the encoder insists on exactly the pixels the size needs
    let whole = Some(rgb.len()) == width.checked_mul(height).and_then(|n| n.checked_mul(3));
    let written = match (u32::try_from(width), u32::try_from(height)) {
        (Ok(w), Ok(h)) if whole => encoder
            .write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)
            .is_ok(),
        _ => false,
    };
    if written {
        out
    } else {
        encode_png(width, height, pixels)
    }
}

fn read_demo(path: Option<&Path>) -> Result<Vec<String>, String> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("could not read {}: {e}", path.display()))?;
    Ok(text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(MAX_DEMO_LINES)
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture is compressed, far smaller than its pixels, and reads back
    /// as the same pixels; a size that does not fit falls back to the plain PNG.
    #[test]
    fn a_picture_is_compressed_and_reads_back() {
        let (w, h) = (300usize, 200usize);
        let pixels: Vec<Color32> = (0..w * h)
            .map(|i| {
                if i % w < 150 {
                    Color32::from_rgb(244, 246, 248)
                } else {
                    Color32::from_rgb(20, 120, 110)
                }
            })
            .collect();
        let png = compressed_png(w, h, &pixels);
        assert!(png.len() < w * h / 10, "{} bytes", png.len());
        let back = image::load_from_memory(&png).map(|i| i.to_rgb8());
        assert!(back.is_ok());
        if let Ok(back) = back {
            assert_eq!((back.width(), back.height()), (300, 200));
            assert_eq!(back.get_pixel(0, 0).0, [244, 246, 248]);
            assert_eq!(back.get_pixel(299, 199).0, [20, 120, 110]);
        }
        // too few pixels for the size: the plain encoder's PNG, not a crash
        assert!(!compressed_png(4, 4, &[]).is_empty());
    }

    #[test]
    fn a_missing_demo_file_is_an_error_not_a_crash() {
        assert!(read_demo(Some(Path::new("definitely/not/here.txt"))).is_err());
        assert_eq!(read_demo(None), Ok(Vec::new()));
    }

    #[test]
    fn defaults_are_the_window_size_and_orange() {
        let o = HeadlessOptions::new(PathBuf::from("x.png"));
        assert_eq!(o.size, [1240, 780]);
        assert_eq!(o.accent, Accent::Orange);
        assert!(!o.dark);
    }
}
