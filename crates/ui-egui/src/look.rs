//! How the window looks: the linen look, accent colours, light and dark,
//! fonts and sizes.
//!
//! The linen look (chosen by the owner on 2026-12-05): the Script, Results
//! and Command panes sit on soft rounded cards over a warm backdrop, beside a
//! light side panel; words are a warm taupe; buttons and fields are flat
//! fills with no outline; tabs are words with a line under the chosen one.
//!
//! The accent is the one bright colour: the Run buttons, the arrows of the
//! drop-down boxes, the short bars before section titles, the mark beside the
//! pane being typed in, selections and the echo of each command in Results.
//! Eight are offered under Edit > Preferences; Orange is the default. Each has
//! a light-mode and a dark-mode shade, checked for contrast as text and under
//! the Run button's words.
//!
//! The interface font is Inter (SIL Open Font License, `assets/fonts/inter/`),
//! compiled in so the window looks the same everywhere; the computer's own
//! interface font stands behind it for characters Inter lacks. Code and R's
//! output use Cascadia Mono (SIL Open Font License, `assets/fonts/cascadia/`),
//! also compiled in, so the desktop and the browser edition show the same
//! fixed-width font; the computer's own stands behind it.

use eframe::egui::{self, Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Accent {
    #[default]
    Orange,
    Blue,
    Indigo,
    Teal,
    Plum,
    Forest,
    Amber,
    Rose,
}

impl Accent {
    pub const ALL: [Accent; 8] = [
        Accent::Orange,
        Accent::Blue,
        Accent::Indigo,
        Accent::Teal,
        Accent::Plum,
        Accent::Forest,
        Accent::Amber,
        Accent::Rose,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Accent::Orange => "Orange",
            Accent::Blue => "Blue",
            Accent::Indigo => "Indigo",
            Accent::Teal => "Teal",
            Accent::Plum => "Plum",
            Accent::Forest => "Forest",
            Accent::Amber => "Amber",
            Accent::Rose => "Rose",
        }
    }

    /// The word kept in `preferences.txt`.
    pub fn key(self) -> &'static str {
        match self {
            Accent::Orange => "orange",
            Accent::Blue => "blue",
            Accent::Indigo => "indigo",
            Accent::Teal => "teal",
            Accent::Plum => "plum",
            Accent::Forest => "forest",
            Accent::Amber => "amber",
            Accent::Rose => "rose",
        }
    }

    /// The accent a saved word names.
    pub fn from_key(text: &str) -> Option<Accent> {
        Accent::ALL.into_iter().find(|a| a.key() == text)
    }

    /// The accent for a light window.
    pub fn light(self) -> Color32 {
        let (r, g, b) = match self {
            Accent::Orange => (0xc0, 0x50, 0x10),
            Accent::Blue => (0x1f, 0x5f, 0x99),
            Accent::Indigo => (0x4b, 0x4d, 0xa8),
            Accent::Teal => (0x0e, 0x76, 0x6e),
            Accent::Plum => (0x7a, 0x3e, 0x9d),
            Accent::Forest => (0x2d, 0x6a, 0x3e),
            Accent::Amber => (0x9c, 0x5a, 0x00),
            Accent::Rose => (0xb0, 0x34, 0x5f),
        };
        Color32::from_rgb(r, g, b)
    }

    /// The accent for a dark window.
    pub fn dark(self) -> Color32 {
        let (r, g, b) = match self {
            Accent::Orange => (0xf0, 0x96, 0x5a),
            Accent::Blue => (0x7f, 0xb3, 0xe6),
            Accent::Indigo => (0xa5, 0xa8, 0xf0),
            Accent::Teal => (0x5f, 0xcb, 0xbe),
            Accent::Plum => (0xc7, 0x9b, 0xe6),
            Accent::Forest => (0x85, 0xcc, 0x95),
            Accent::Amber => (0xf0, 0xb3, 0x5a),
            Accent::Rose => (0xf0, 0x9a, 0xb8),
        };
        Color32::from_rgb(r, g, b)
    }

    pub fn color(self, dark: bool) -> Color32 {
        if dark {
            self.dark()
        } else {
            self.light()
        }
    }
}

/// Colours for the window, for one mode.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub accent: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub command: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub on_accent: Color32,
    /// Links: blue, as in a web page and RCraft's PDF manuals, apart from
    /// the accent that code is shown in.
    pub link: Color32,
    /// The cards the panes sit on, and dialogs.
    pub canvas: Color32,
    /// Behind the cards: the window's own colour.
    pub backdrop: Color32,
    /// The side panel (Variables, Properties, History).
    pub sidebar: Color32,
    /// Text boxes, code and plain buttons: a soft fill with no outline.
    pub field: Color32,
}

impl Palette {
    pub fn new(accent: Accent, dark: bool) -> Palette {
        if dark {
            Palette {
                dark,
                accent: accent.dark(),
                text: rgb(236, 229, 220),
                dim: rgb(172, 160, 148),
                command: rgb(250, 248, 245),
                error: rgb(255, 112, 112),
                warning: rgb(240, 179, 90),
                on_accent: rgb(16, 20, 24),
                link: rgb(122, 176, 255),
                canvas: rgb(38, 34, 31),
                backdrop: rgb(27, 24, 22),
                sidebar: rgb(32, 29, 26),
                field: rgb(50, 45, 41),
            }
        } else {
            Palette {
                dark,
                accent: accent.light(),
                text: rgb(84, 71, 60),
                dim: rgb(118, 104, 90),
                command: rgb(59, 50, 42),
                error: rgb(196, 40, 40),
                warning: rgb(156, 90, 0),
                on_accent: Color32::WHITE,
                link: rgb(13, 77, 179),
                canvas: rgb(253, 251, 247),
                backdrop: rgb(240, 234, 225),
                sidebar: rgb(231, 227, 221),
                field: rgb(244, 239, 231),
            }
        }
    }

    /// The thin lines that remain (separators, a dialog's edge).
    pub fn line(&self) -> Color32 {
        mix(self.text, self.canvas, if self.dark { 14 } else { 10 })
    }
}

/// A link: its words in the link colour. (`ui.link` alone shows them in the
/// text colour, as the theme sets one colour for all text.)
pub fn link(ui: &mut egui::Ui, text: impl Into<egui::RichText>) -> egui::Response {
    let color = ui.visuals().hyperlink_color;
    ui.link(text.into().color(color))
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// `a` over `b` at `percent` (0 to 100), as `color-mix(in srgb)` does.
pub fn mix(a: Color32, b: Color32, percent: u8) -> Color32 {
    let p = u16::from(percent.min(100));
    let m = |x: u8, y: u8| ((u16::from(x) * p + u16::from(y) * (100 - p)) / 100) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The family of the heavier interface face (Inter SemiBold), for titles,
/// tabs and the Run buttons.
const BOLD: &str = "rcraft-bold";

/// The heavier interface face at `size` points; the plain face where `ctx`
/// has not got RCraft's fonts (egui would stop on a family it does not know).
pub fn bold(ctx: &egui::Context, size: f32) -> FontId {
    let family = FontFamily::Name(BOLD.into());
    if ctx.fonts(|f| f.families().contains(&family)) {
        FontId::new(size, family)
    } else {
        FontId::proportional(size)
    }
}

/// The panels of the main window, for their frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Menu,
    Status,
    Side,
    /// Script, Results and Command: the backdrop around a card.
    Work,
}

/// The frame of one panel of the main window.
pub fn panel_frame(pal: &Palette, panel: Panel) -> egui::Frame {
    use egui::Margin;
    let (fill, margin) = match panel {
        Panel::Menu => (pal.canvas, Margin::symmetric(18.0, 6.0)),
        Panel::Status => (pal.backdrop, Margin::symmetric(24.0, 7.0)),
        Panel::Side => (pal.sidebar, Margin::symmetric(20.0, 18.0)),
        Panel::Work => (pal.backdrop, Margin::same(6.0)),
    };
    egui::Frame::none().fill(fill).inner_margin(margin)
}

/// A pane's contents on a soft rounded card with a warm shadow.
pub fn card<R>(ui: &mut egui::Ui, pal: &Palette, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 18.0,
        spread: 0.0,
        color: if pal.dark {
            Color32::from_black_alpha(90)
        } else {
            Color32::from_rgba_unmultiplied(110, 80, 50, 34)
        },
    };
    egui::Frame::none()
        .fill(pal.canvas)
        .rounding(Rounding::same(16.0))
        .inner_margin(egui::Margin::symmetric(20.0, 10.0))
        .shadow(shadow)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            add(ui)
        })
        .inner
}

/// A short line in the accent down the left edge of the card being typed in.
pub fn active_mark(ui: &egui::Ui, pal: &Palette, active: bool) {
    if !active {
        return;
    }
    let r = ui.max_rect();
    let x = r.left() - 11.0;
    let bar = egui::Rect::from_min_max(
        egui::pos2(x - 1.5, r.top() + 2.0),
        egui::pos2(x + 1.5, r.bottom() - 2.0),
    );
    ui.painter()
        .rect_filled(bar, Rounding::same(1.5), pal.accent);
}

/// A small rounded chip in the status bar, with a coloured dot when given.
pub fn chip(
    ui: &mut egui::Ui,
    text: &str,
    words: Color32,
    fill: Color32,
    dot: Option<Color32>,
) -> egui::Response {
    let galley = egui::WidgetText::from(egui::RichText::new(text).small().color(words))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Small,
        );
    let dot_room = if dot.is_some() { 14.0 } else { 0.0 };
    let pad = egui::vec2(11.0, 4.0);
    let (rect, response) = ui.allocate_exact_size(
        galley.size() + 2.0 * pad + egui::vec2(dot_room, 0.0),
        egui::Sense::hover(),
    );
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(rect.height() / 2.0), fill);
        if let Some(c) = dot {
            painter.circle_filled(
                egui::pos2(rect.left() + pad.x + 3.5, rect.center().y),
                3.5,
                c,
            );
        }
        painter.galley(rect.min + pad + egui::vec2(dot_room, 0.0), galley, words);
    }
    response
}

/// A button that runs code: a flat fill in the accent, its words in the
/// heavier face.
pub struct RunButton {
    text: String,
    pal: Palette,
    min: egui::Vec2,
}

impl RunButton {
    pub fn min_size(mut self, min: egui::Vec2) -> RunButton {
        self.min = min;
        self
    }
}

impl egui::Widget for RunButton {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let pal = self.pal;
        let enabled = ui.is_enabled();
        let words = if enabled {
            pal.on_accent
        } else {
            mix(pal.on_accent, pal.accent, 60)
        };
        let size = ui.text_style_height(&TextStyle::Button);
        let galley = egui::WidgetText::from(
            egui::RichText::new(self.text)
                .font(bold(ui.ctx(), size))
                .color(words),
        )
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Button,
        );
        let pad = egui::vec2(16.0, 6.0);
        let (rect, response) = ui.allocate_exact_size(
            (galley.size() + 2.0 * pad).max(self.min),
            egui::Sense::click(),
        );
        if ui.is_rect_visible(rect) {
            let hovered = enabled && response.hovered();
            let fill = match (enabled, hovered) {
                (false, _) => mix(pal.accent, pal.canvas, 45),
                (true, true) => mix(pal.accent, Color32::BLACK, 88),
                (true, false) => pal.accent,
            };
            let painter = ui.painter();
            painter.rect_filled(rect, Rounding::same(7.0), fill);
            painter.galley(rect.center() - galley.size() / 2.0, galley, words);
        }
        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// The main button of a dialog or pane (Run), filled with the accent.
pub fn primary_button(pal: &Palette, text: &str) -> RunButton {
    RunButton {
        text: text.to_string(),
        pal: *pal,
        min: egui::Vec2::ZERO,
    }
}

/// Run all, on the Script pane.
pub fn run_all_button(pal: &Palette) -> RunButton {
    primary_button(pal, "▶  Run all")
}

/// A tab of the side panel or of Results / Data / Graph: a word in the
/// heavier face, with a line under the chosen one.
pub fn tab(ui: &mut egui::Ui, pal: &Palette, chosen: bool, label: &str) -> egui::Response {
    let size = ui.text_style_height(&TextStyle::Heading);
    let color = if chosen { pal.text } else { pal.dim };
    let text = egui::RichText::new(label)
        .font(bold(ui.ctx(), size))
        .color(color);
    let response = ui
        .add(egui::Label::new(text).sense(egui::Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let rect = response.rect;
    let y = rect.bottom() + 6.0;
    let bar = if chosen {
        Some(pal.text)
    } else if response.hovered() {
        Some(mix(pal.dim, pal.canvas, 35))
    } else {
        None
    };
    if let Some(c) = bar {
        ui.painter().line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(3.0_f32, c),
        );
    }
    response
}

/// The room under a row of tabs.
pub const AFTER_TABS: f32 = 16.0;

/// The space between tabs.
pub const TAB_GAP: f32 = 24.0;

/// A section heading in the side panel: a short accent bar, then the words
/// in small spaced capitals.
pub fn section_title(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(4.0, 13.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, Rounding::same(2.0), pal.accent);
        ui.add_space(2.0);
        let size = ui.text_style_height(&TextStyle::Small);
        ui.label(
            egui::RichText::new(text.to_uppercase())
                .font(bold(ui.ctx(), size))
                .extra_letter_spacing(1.4)
                .color(pal.text),
        );
    });
}

/// The title of the Script and Command panes.
pub fn pane_heading(ui: &mut egui::Ui, pal: &Palette, text: &str) -> egui::Response {
    let size = ui.text_style_height(&TextStyle::Heading);
    ui.label(
        egui::RichText::new(text)
            .font(bold(ui.ctx(), size))
            .color(pal.text),
    )
}

/// A dialog's title, in the heavier face.
pub fn window_title(ctx: &egui::Context, text: &str) -> egui::WidgetText {
    egui::RichText::new(text).font(bold(ctx, 18.0)).into()
}

/// How wide these buttons are side by side, with the gap before each: what a
/// text field in the same row must leave free. A fixed guess here lets the
/// window widen every frame once the buttons outgrow it.
pub fn buttons_width(ui: &egui::Ui, labels: &[&str]) -> f32 {
    let font = TextStyle::Button.resolve(ui.style());
    let spacing = ui.spacing();
    let per = 2.0 * spacing.button_padding.x + spacing.item_spacing.x;
    labels
        .iter()
        .map(|text| {
            let width = ui.fonts(|f| {
                f.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            });
            width + per
        })
        .sum::<f32>()
        + 2.0
}

/// The width to ask of a one-line text field followed in its row by these
/// buttons: what is left once they have their room, less the field's own
/// inner margin (`TextEdit` draws that outside the width it is given).
pub fn field_width(ui: &egui::Ui, buttons: &[&str]) -> f32 {
    const FIELD_MARGIN: f32 = 8.0;
    (ui.available_width() - buttons_width(ui, buttons) - FIELD_MARGIN).max(120.0)
}

/// The most a window's frame can hold and stay on screen: the screen less a
/// little room and the frame's own margins.
pub fn window_room(ctx: &egui::Context) -> egui::Vec2 {
    let margin = ctx.style().spacing.window_margin.sum();
    ctx.screen_rect().size() - margin - egui::vec2(24.0, 60.0)
}

/// A block of code in a dialog: a soft fill, no outline.
pub fn code_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::none()
        .fill(ui.visuals().extreme_bg_color)
        .rounding(Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
}

/// Drop-down boxes in a tint of the accent, with the arrow in the accent.
/// Returns the colours to put back with `dropdown_end`.
pub fn dropdown_begin(ui: &mut egui::Ui, pal: &Palette) -> egui::Visuals {
    let saved = ui.visuals().clone();
    let accent = pal.accent;
    let under = ui.visuals().panel_fill;
    let v = ui.visuals_mut();
    v.override_text_color = Some(pal.text);
    v.widgets.inactive.weak_bg_fill = mix(accent, under, 14);
    v.widgets.inactive.fg_stroke = Stroke::new(1.5_f32, accent);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, mix(accent, under, 40));
    v.widgets.hovered.weak_bg_fill = mix(accent, under, 24);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, accent);
    v.widgets.active.weak_bg_fill = mix(accent, under, 32);
    v.widgets.open.weak_bg_fill = mix(accent, under, 24);
    v.widgets.open.fg_stroke = Stroke::new(1.5_f32, accent);
    saved
}

pub fn dropdown_end(ui: &mut egui::Ui, saved: egui::Visuals) {
    *ui.visuals_mut() = saved;
}

/// The colours of the side panel: its own fill, and fields a little lighter.
pub fn sidebar_visuals(accent: Accent, dark: bool) -> egui::Visuals {
    let p = Palette::new(accent, dark);
    let mut v = visuals(accent, dark);
    let field = if dark {
        mix(Color32::WHITE, p.sidebar, 9)
    } else {
        mix(Color32::WHITE, p.sidebar, 55)
    };
    v.panel_fill = p.sidebar;
    v.extreme_bg_color = field;
    v.widgets.inactive.weak_bg_fill = field;
    v.selection.bg_fill = mix(p.accent, p.sidebar, 24);
    v.widgets.hovered.weak_bg_fill = mix(p.text, p.sidebar, 10);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, mix(p.text, p.sidebar, 12));
    v
}

/// Sets fonts and sizes once, when the window opens, at body size `font_size`
/// points (Edit > Preferences; 14 is the standard).
pub fn apply_static(ctx: &egui::Context, font_size: f32) {
    fonts(ctx);
    apply_font_size(ctx, font_size);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 7.0);
        style.spacing.button_padding = egui::vec2(16.0, 6.0);
        style.spacing.icon_width = 16.0;
        style.spacing.icon_width_inner = 9.0;
        style.spacing.menu_margin = egui::Margin::same(8.0);
        style.spacing.window_margin = egui::Margin::same(22.0);
        style.spacing.interact_size.y = 30.0;
    });
}

/// Sets the text sizes from the body size, keeping their proportions. The
/// standard 14 points draws Inter at 15.5, as it runs a little small.
pub fn apply_font_size(ctx: &egui::Context, body: f32) {
    let scale = if body.is_finite() {
        body.clamp(10.0, 24.0) / 14.0
    } else {
        1.0
    } * (15.5 / 14.0);
    ctx.all_styles_mut(|style| {
        use FontFamily::{Monospace, Proportional};
        style.text_styles = [
            (TextStyle::Small, FontId::new(11.5 * scale, Proportional)),
            (TextStyle::Body, FontId::new(14.0 * scale, Proportional)),
            (TextStyle::Button, FontId::new(14.0 * scale, Proportional)),
            (TextStyle::Heading, FontId::new(15.0 * scale, Proportional)),
            (TextStyle::Monospace, FontId::new(13.5 * scale, Monospace)),
        ]
        .into();
    });
}

/// Sets the colours for both modes from the chosen accent.
pub fn apply_colors(ctx: &egui::Context, accent: Accent) {
    ctx.set_visuals_of(egui::Theme::Light, visuals(accent, false));
    ctx.set_visuals_of(egui::Theme::Dark, visuals(accent, true));
}

fn visuals(accent: Accent, dark: bool) -> egui::Visuals {
    let p = Palette::new(accent, dark);
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let bg = p.canvas;
    let line = p.line();
    v.panel_fill = p.backdrop;
    v.window_fill = bg;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = mix(p.text, bg, 5);
    v.selection.bg_fill = mix(p.accent, bg, if dark { 26 } else { 14 });
    v.selection.stroke = Stroke::new(1.5_f32, p.accent);
    v.hyperlink_color = p.link;
    v.override_text_color = Some(p.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, line);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.weak_bg_fill = p.field;
    v.widgets.inactive.bg_fill = mix(p.text, bg, if dark { 22 } else { 16 });
    v.widgets.hovered.weak_bg_fill = mix(p.text, bg, if dark { 16 } else { 10 });
    v.widgets.hovered.bg_fill = mix(p.accent, bg, 30);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.command);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, mix(p.accent, bg, 45));
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.weak_bg_fill = mix(p.text, bg, if dark { 24 } else { 16 });
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.active.expansion = 0.0;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.command);
    v.widgets.open.weak_bg_fill = mix(p.text, bg, if dark { 16 } else { 10 });
    v.widgets.open.bg_stroke = Stroke::NONE;
    let r = Rounding::same(8.0);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.rounding = r;
    v.widgets.active.rounding = r;
    v.widgets.open.rounding = r;
    v.window_rounding = Rounding::same(16.0);
    v.menu_rounding = Rounding::same(10.0);
    v.window_stroke = Stroke::new(1.0_f32, line);
    v.window_highlight_topmost = false;
    v.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 10.0),
        blur: 32.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if dark { 110 } else { 38 }),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 18.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if dark { 90 } else { 30 }),
    };
    v
}

/// Inter, compiled in (`assets/fonts/inter/`, SIL Open Font License 1.1).
const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/inter/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/inter/Inter-SemiBold.ttf");

/// Cascadia Mono, compiled in (`assets/fonts/cascadia/`, SIL Open Font
/// License 1.1): the font for code and R's output.
const CASCADIA_MONO: &[u8] =
    include_bytes!("../../../assets/fonts/cascadia/CascadiaMono-Regular.ttf");

/// Inter for the interface, in front of the computer's own interface font
/// (for characters Inter lacks) and egui's; Cascadia Mono for code, in front
/// of the computer's own fixed-width font and egui's.
fn fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
}

fn font_definitions() -> egui::FontDefinitions {
    const PROPORTIONAL: &[&str] = &[
        "C:/Windows/Fonts/segoeui.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    ];
    const MONOSPACE: &[&str] = &[
        "C:/Windows/Fonts/consola.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
    ];
    // a font file is read whole; skip anything unreasonably large
    let first_found = |list: &[&str]| {
        list.iter().find_map(|path| {
            let meta = std::fs::metadata(path).ok()?;
            if meta.len() > 64 * 1024 * 1024 {
                return None;
            }
            std::fs::read(path).ok()
        })
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".to_string(),
        egui::FontData::from_static(INTER_REGULAR),
    );
    fonts.font_data.insert(
        "inter-semibold".to_string(),
        egui::FontData::from_static(INTER_SEMIBOLD),
    );
    let mut proportional = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(bytes) = first_found(PROPORTIONAL) {
        fonts
            .font_data
            .insert("system-ui".to_string(), egui::FontData::from_owned(bytes));
        proportional.insert(0, "system-ui".to_string());
    }
    proportional.insert(0, "inter".to_string());
    let mut heavier = proportional.clone();
    heavier.insert(0, "inter-semibold".to_string());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts
        .families
        .insert(FontFamily::Name(BOLD.into()), heavier);
    fonts.font_data.insert(
        "cascadia-mono".to_string(),
        egui::FontData::from_static(CASCADIA_MONO),
    );
    let mut monospace = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    if let Some(bytes) = first_found(MONOSPACE) {
        fonts
            .font_data
            .insert("system-mono".to_string(), egui::FontData::from_owned(bytes));
        monospace.insert(0, "system-mono".to_string());
    }
    monospace.insert(0, "cascadia-mono".to_string());
    fonts.families.insert(FontFamily::Monospace, monospace);
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f64 {
        let f = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn every_accent_reads_as_text_in_both_modes() {
        for accent in Accent::ALL {
            for dark in [false, true] {
                let p = Palette::new(accent, dark);
                assert!(
                    contrast(p.accent, p.canvas) >= 4.5,
                    "{accent:?} dark={dark}"
                );
            }
        }
    }

    #[test]
    fn text_on_the_accent_button_is_readable() {
        for accent in Accent::ALL {
            for dark in [false, true] {
                let p = Palette::new(accent, dark);
                assert!(
                    contrast(p.on_accent, p.accent) >= 4.5,
                    "{accent:?} dark={dark}"
                );
            }
        }
    }

    #[test]
    fn words_read_on_every_surface() {
        for dark in [false, true] {
            let p = Palette::new(Accent::default(), dark);
            for surface in [p.canvas, p.backdrop, p.sidebar, p.field] {
                assert!(contrast(p.text, surface) >= 6.0, "text dark={dark}");
                assert!(contrast(p.dim, surface) >= 4.0, "dim dark={dark}");
            }
            assert!(
                contrast(p.dim, p.canvas) >= 4.5,
                "dim on a card dark={dark}"
            );
        }
    }

    #[test]
    fn links_are_blue_readable_and_unlike_the_text() {
        for accent in Accent::ALL {
            for dark in [false, true] {
                let p = Palette::new(accent, dark);
                let v = visuals(accent, dark);
                assert_eq!(v.hyperlink_color, p.link);
                assert!(contrast(p.link, p.canvas) >= 4.5, "{accent:?} dark={dark}");
                assert!(p.link.b() > p.link.r() && p.link.b() > p.link.g());
                assert_ne!(p.link, p.text);
            }
        }
        // `link` draws its words in the link colour, though the theme sets
        // one colour for all other text
        let ctx = egui::Context::default();
        ctx.set_visuals(visuals(Accent::default(), false));
        let frame = || {
            ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    link(ui, "Index");
                });
            })
        };
        let _ = frame();
        let mut color = None;
        for clipped in &frame().shapes {
            if let egui::Shape::Text(t) = &clipped.shape {
                color = t.galley.job.sections.first().map(|s| s.format.color);
            }
        }
        assert_eq!(color, Some(Palette::new(Accent::default(), false).link));
    }

    #[test]
    fn mixing_is_a_blend() {
        let a = Color32::from_rgb(200, 100, 0);
        let b = Color32::from_rgb(0, 100, 200);
        assert_eq!(mix(a, b, 0), b);
        assert_eq!(mix(a, b, 100), a);
        assert_eq!(mix(a, b, 50), Color32::from_rgb(100, 100, 100));
        assert_eq!(mix(a, b, 250), a);
    }

    #[test]
    fn orange_is_the_default() {
        assert_eq!(Accent::default(), Accent::Orange);
        assert_eq!(Accent::ALL.len(), 8);
        for a in Accent::ALL {
            assert_eq!(Accent::from_key(a.key()), Some(a));
        }
    }

    #[test]
    fn inter_is_compiled_in_and_comes_first() {
        // both faces are whole TrueType files
        for bytes in [INTER_REGULAR, INTER_SEMIBOLD] {
            assert!(bytes.len() > 100_000);
            assert_eq!(bytes.get(..4), Some(&[0u8, 1, 0, 0][..]));
        }
        let defs = font_definitions();
        let first =
            |family: &FontFamily| defs.families.get(family).and_then(|n| n.first().cloned());
        assert_eq!(first(&FontFamily::Proportional).as_deref(), Some("inter"));
        assert_eq!(
            first(&FontFamily::Name(BOLD.into())).as_deref(),
            Some("inter-semibold")
        );
        // the bold family falls back on the regular face, then the others
        let heavier = defs
            .families
            .get(&FontFamily::Name(BOLD.into()))
            .cloned()
            .unwrap_or_default();
        assert_eq!(heavier.get(1).map(String::as_str), Some("inter"));
    }

    #[test]
    fn cascadia_mono_is_compiled_in_and_comes_first_for_code() {
        assert!(CASCADIA_MONO.len() > 100_000);
        assert_eq!(CASCADIA_MONO.get(..4), Some(&[0u8, 1, 0, 0][..]));
        let defs = font_definitions();
        let mono = defs
            .families
            .get(&FontFamily::Monospace)
            .cloned()
            .unwrap_or_default();
        assert_eq!(mono.first().map(String::as_str), Some("cascadia-mono"));
        // egui's own fixed-width font still stands behind it
        assert!(mono.len() >= 2);
    }

    #[test]
    fn a_field_beside_buttons_never_widens_its_window() {
        // the "Use my file" row: a field, then two buttons; with a fixed guess
        // for the buttons the window grew a few points every frame
        let ctx = egui::Context::default();
        apply_static(&ctx, 14.0);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut text = String::from("cars.csv");
        let mut widths = Vec::new();
        for _ in 0..40 {
            let _ = ctx.run(input(), |ctx| {
                egui::Window::new("Use my file")
                    .resizable(true)
                    .default_width(700.0)
                    .default_pos(egui::pos2(100.0, 40.0))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("File:");
                            let width = field_width(ui, &["Browse…", "Look at file"]);
                            ui.add(egui::TextEdit::singleline(&mut text).desired_width(width));
                            let _ = ui.button("Browse…");
                            let _ = ui.button("Look at file");
                        });
                    });
            });
            if let Some(rect) = ctx.memory(|m| m.area_rect(egui::Id::new("Use my file"))) {
                widths.push(rect.width());
            }
        }
        let (first, last) = (widths[5], widths[widths.len() - 1]);
        assert!(last - first < 1.0, "the window grew from {first} to {last}");
        assert!(last < 800.0, "the window is {last} wide, not about 700");
    }
}
