//! P8.7.3: the Visualizations shelf under a linear model's checks in Results
//! (idea 14 of the design pictures). Tiles show the tables and figures usually
//! shown with the model, each drawn from it; a click opens a card with the
//! picture, a reading in plain words, the R it adds to the Script and the
//! buttons Add to Results, Save as PNG, Save as PDF and Copy R code (a table
//! copies as cells for Word and also saves as Word and CSV, P8.7.3b; the
//! prediction panel has sliders). The numbers
//! and the R come from [`rcraft_engine::visuals`]; a button hands a
//! [`Step`](rcraft_engine::explain::Step) to the app, as the checks' do.

use eframe::egui::{self, RichText};
use rcraft_engine::explain::{self, LmFacts, Step};
use rcraft_engine::logit_visuals;
use rcraft_engine::poisson_visuals;
use rcraft_engine::visuals::{self, Viz};

use crate::look::{self, Palette};
use crate::model_results::{card_link, draw_picture, note, request, rocky_box, tick};
use crate::result_table::decimals;

/// The open card and what its controls hold.
#[derive(Clone)]
struct Open {
    viz: Viz,
    facts: LmFacts,
    /// The tile that was clicked: the card sits just above it.
    anchor: egui::Rect,
    pane: egui::Rect,
    frame: u64,
    /// Coefficient plot: standardized β, or the slopes in their own units.
    standardized: bool,
    /// Predicted outcome: the predictor along the axis.
    predictor: String,
    /// What would it predict: each predictor's setting.
    values: Vec<f64>,
    /// A logistic model's controls (P8.7o step 3).
    logit: logit_visuals::Choices,
}

fn open_id() -> egui::Id {
    egui::Id::new("rcraft-shelf-card")
}

fn area_id() -> egui::Id {
    egui::Id::new("rcraft-shelf-card-area")
}

fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Open>>(open_id(), None));
}

/// Opens the card of `viz`, with the controls set as a reader first wants
/// them: standardized when it can be, the predictor with the largest effect,
/// every slider at its average.
fn open(ui: &egui::Ui, facts: &LmFacts, viz: Viz, anchor: egui::Rect) {
    let card = Open {
        viz,
        facts: facts.clone(),
        anchor,
        pane: ui.clip_rect(),
        frame: ui.ctx().cumulative_pass_nr(),
        standardized: visuals::standardized_ok(facts),
        predictor: visuals::default_predictor(facts).unwrap_or_default(),
        values: visuals::settings(facts).iter().map(|s| s.mean).collect(),
        logit: logit_visuals::choices(facts),
    };
    ui.ctx().data_mut(|d| d.insert_temp(open_id(), Some(card)));
}

/// The shelf: a heading and a tile for each figure the model can draw.
pub fn section(ui: &mut egui::Ui, pal: &Palette, facts: &LmFacts, salt: egui::Id) {
    let tiles = visuals::offered(facts);
    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(
            RichText::new("Visualizations")
                .font(look::bold(ui.ctx(), 15.0))
                .color(pal.text),
        );
        let words = if tiles.is_empty() {
            visuals::why_none(facts)
        } else if facts.is_count() {
            "tables and figures usually shown with a count model · drawn from this model · click one to look, then add it"
        } else if facts.is_logistic() {
            "tables and figures usually shown with a logistic model · drawn from this model · click one to look, then add it"
        } else {
            "tables and figures usually shown with a linear model · drawn from this model · click one to look, then add it"
        };
        ui.label(RichText::new(words).small().color(pal.dim));
    });
    if tiles.is_empty() {
        return;
    }
    ui.add_space(8.0);
    // as many tiles to a row as the pane holds (a framed tile does not wrap
    // by itself in a wrapping row)
    // the width that shows: Results scrolls sideways, so the room it offers
    // can run past the pane
    let shown = (ui.clip_rect().right() - ui.cursor().left()).min(ui.available_width());
    let per_row = ((shown + 12.0) / (TILE_WIDTH + 20.0 + 12.0)).floor();
    let per_row = (per_row as usize).max(1);
    for row in tiles.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for &viz in row {
                let r = tile(ui, pal, facts, viz, salt);
                if r.clicked() {
                    open(ui, facts, viz, r.rect);
                }
            }
        });
        ui.add_space(12.0);
    }
    // what a count model's shelf leaves out, and why
    if facts.is_count() {
        for line in poisson_visuals::gate_notes(facts) {
            ui.add(egui::Label::new(RichText::new(line).small().color(pal.dim)).wrap());
        }
    }
    ui.add_space(-6.0);
}

/// Width of a tile's picture.
const TILE_WIDTH: f32 = 214.0;
/// Height of a tile's picture: the same for every tile.
const THUMB_HEIGHT: f32 = 104.0;
/// Height of a whole tile (picture, title, two lines of words, Open).
const TILE_HEIGHT: f32 = 176.0;

/// A tile: a small picture of the figure, its title and what it shows.
fn tile(
    ui: &mut egui::Ui,
    pal: &Palette,
    facts: &LmFacts,
    viz: Viz,
    salt: egui::Id,
) -> egui::Response {
    let frame = egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            // Top-down inside the tile (the shelf's own layout runs left to
            // right), every tile the same size.
            ui.vertical(|ui| {
                ui.set_width(TILE_WIDTH);
                ui.set_min_height(TILE_HEIGHT);
                ui.spacing_mut().item_spacing.y = 2.0;
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(TILE_WIDTH, THUMB_HEIGHT),
                    egui::Sense::hover(),
                );
                thumbnail(ui, pal, facts, viz, rect);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(viz.title())
                        .font(look::bold(ui.ctx(), 14.0))
                        .color(pal.text),
                );
                ui.label(RichText::new(viz.about()).small().color(pal.dim));
                ui.add_space(2.0);
                ui.label(RichText::new("Open ›").small().underline().color(pal.link));
            });
        });
    ui.interact(
        frame.response.rect,
        salt.with(("shelf-tile", viz.title())),
        egui::Sense::click(),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .on_hover_text("Look at it, read it, then add it to Results")
}

/// A tile's small picture, painted from the model's numbers.
fn thumbnail(ui: &egui::Ui, pal: &Palette, facts: &LmFacts, viz: Viz, rect: egui::Rect) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::Rounding::same(8.0), pal.canvas);
    let inner = rect.shrink2(egui::vec2(12.0, 10.0));
    match viz {
        Viz::Coef => {
            let rows = visuals::coef_rows(facts, visuals::standardized_ok(facts));
            let lo = rows.iter().map(|r| r.low).fold(0.0_f64, f64::min);
            let hi = rows.iter().map(|r| r.high).fold(0.0_f64, f64::max);
            let span = (hi - lo).max(1e-9);
            let x =
                |v: f64| inner.left() + 36.0 + ((v - lo) / span) as f32 * (inner.width() - 40.0);
            let step = inner.height() / rows.len().clamp(1, 6) as f32;
            for (i, r) in rows.iter().take(6).enumerate() {
                let y = inner.top() + step * (i as f32 + 0.5);
                let ink = if r.null {
                    look::mix(pal.text, pal.canvas, 40)
                } else {
                    pal.accent
                };
                painter.text(
                    egui::pos2(inner.left(), y),
                    egui::Align2::LEFT_CENTER,
                    cut(&r.label, 6),
                    egui::FontId::proportional(9.0),
                    pal.dim,
                );
                painter.line_segment(
                    [egui::pos2(x(r.low), y), egui::pos2(x(r.high), y)],
                    egui::Stroke::new(1.5_f32, look::mix(ink, pal.canvas, 55)),
                );
                painter.circle_filled(egui::pos2(x(r.est), y), 3.0, ink);
            }
            painter.vline(
                x(0.0),
                inner.y_range(),
                egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.canvas, 50)),
            );
        }
        Viz::Predicted => {
            let var = visuals::default_predictor(facts).unwrap_or_default();
            if let Some(rows) = visuals::curve(facts, &var) {
                let (x0, x1) = (
                    rows.first().map_or(0.0, |r| r[0]),
                    rows.last().map_or(1.0, |r| r[0]),
                );
                let y0 = rows.iter().map(|r| r[2]).fold(f64::INFINITY, f64::min);
                let y1 = rows.iter().map(|r| r[3]).fold(f64::NEG_INFINITY, f64::max);
                let (sx, sy) = ((x1 - x0).max(1e-9), (y1 - y0).max(1e-9));
                let at = |x: f64, y: f64| {
                    egui::pos2(
                        inner.left() + ((x - x0) / sx) as f32 * inner.width(),
                        inner.bottom() - ((y - y0) / sy) as f32 * inner.height(),
                    )
                };
                for pair in rows.windows(2) {
                    let [a, b] = pair else { continue };
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            at(a[0], a[2]),
                            at(b[0], b[2]),
                            at(b[0], b[3]),
                            at(a[0], a[3]),
                        ],
                        look::mix(pal.accent, pal.canvas, 35),
                        egui::Stroke::NONE,
                    ));
                }
                painter.add(egui::Shape::line(
                    rows.iter().map(|r| at(r[0], r[1])).collect(),
                    egui::Stroke::new(1.6_f32, pal.accent),
                ));
            }
        }
        Viz::Resid => {
            let pts: Vec<[f64; 2]> = facts.points.iter().map(|p| [p.fitted, p.resid]).collect();
            let (x0, x1) = pts
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                    (a.min(p[0]), b.max(p[0]))
                });
            let (y0, y1) = pts
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                    (a.min(p[1]), b.max(p[1]))
                });
            if x1 > x0 && y1 > y0 {
                let at = |x: f64, y: f64| {
                    egui::pos2(
                        inner.left() + ((x - x0) / (x1 - x0)) as f32 * inner.width(),
                        inner.bottom() - ((y - y0) / (y1 - y0)) as f32 * inner.height(),
                    )
                };
                painter.hline(
                    inner.x_range(),
                    at(x0, 0.0).y,
                    egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.canvas, 50)),
                );
                for p in pts.iter().take(200) {
                    painter.circle_filled(at(p[0], p[1]), 2.0, look::mix(pal.dim, pal.canvas, 70));
                }
            }
        }
        Viz::Table => {
            if let Some(t) = visuals::apa(facts) {
                let cell = |row: &Vec<String>, j: usize| row.get(j).cloned().unwrap_or_default();
                let mono = egui::FontId::monospace(9.5);
                let line = |y: f32, text: String, color: egui::Color32| {
                    painter.text(
                        egui::pos2(inner.left(), y),
                        egui::Align2::LEFT_TOP,
                        text,
                        mono.clone(),
                        color,
                    );
                };
                line(inner.top(), "Table 1".into(), pal.text);
                painter.hline(
                    inner.x_range(),
                    inner.top() + 15.0,
                    egui::Stroke::new(0.8_f32, pal.dim),
                );
                for (i, row) in t.rows.iter().take(5).enumerate() {
                    line(
                        inner.top() + 19.0 + 14.0 * i as f32,
                        format!(
                            "{:<8} {:>8} {:>5} {:>5}",
                            cut(&cell(row, 0), 8),
                            cell(row, 1),
                            cell(row, 2),
                            cell(row, 3)
                        ),
                        pal.text,
                    );
                }
            }
        }
        Viz::WhatIf => {
            let set = visuals::settings(facts);
            for (i, s) in set.iter().take(2).enumerate() {
                let y = inner.top() + 14.0 + 24.0 * i as f32;
                painter.text(
                    egui::pos2(inner.left(), y - 8.0),
                    egui::Align2::LEFT_TOP,
                    cut(&s.label, 10),
                    egui::FontId::proportional(9.0),
                    pal.dim,
                );
                let track = egui::Rect::from_min_max(
                    egui::pos2(inner.left() + 56.0, y),
                    egui::pos2(inner.right(), y + 2.0),
                );
                painter.rect_filled(
                    track,
                    egui::Rounding::same(1.0),
                    look::mix(pal.dim, pal.canvas, 35),
                );
                let mid = (s.mean - s.min) / (s.max - s.min).max(1e-9);
                painter.circle_filled(
                    egui::pos2(track.left() + mid as f32 * track.width(), y + 1.0),
                    4.0,
                    pal.accent,
                );
            }
            let values: Vec<f64> = set.iter().map(|s| s.mean).collect();
            if let Some(p) = visuals::predict(facts, &values) {
                painter.text(
                    egui::pos2(inner.left(), inner.bottom() - 6.0),
                    egui::Align2::LEFT_BOTTOM,
                    explain::num(p.fit, 2),
                    look::bold(ui.ctx(), 20.0),
                    pal.text,
                );
            }
        }
        // a Poisson model's tiles
        _ if viz.is_poisson() => crate::poisson_shelf::thumbnail(ui, pal, facts, viz, rect),
        // a logistic model's tiles
        _ => crate::logit_shelf::thumbnail(ui, pal, facts, viz, rect),
    }
}

/// `text` cut to `n` characters, with an ellipsis.
pub(crate) fn cut(text: &str, n: usize) -> String {
    if text.chars().count() <= n {
        text.to_string()
    } else {
        format!(
            "{}…",
            text.chars().take(n.saturating_sub(1)).collect::<String>()
        )
    }
}

/// Where the card goes: just above the tile when it fits, else below, else
/// at the top, across near the tile and inside the pane.
fn place(open: &Open, size: egui::Vec2, screen: egui::Rect) -> egui::Pos2 {
    let low = open.pane.left() + 2.0;
    let high = (open.pane.right() - size.x - 2.0).max(low);
    let left = (open.anchor.center().x - size.x * 0.35).clamp(low, high);
    let above = open.anchor.top() - 10.0 - size.y;
    let below = open.anchor.bottom() + 10.0;
    let top = if above >= screen.top() + 8.0 {
        above
    } else if below + size.y <= screen.bottom() - 8.0 {
        below
    } else {
        screen.top() + 8.0
    };
    egui::pos2(left, top)
}

/// Draws the open card, if there is one. Esc, or a click outside it, shuts it.
/// Returns the manual page to open when Read more was clicked.
pub fn window(ctx: &egui::Context, pal: &Palette) -> Option<&'static str> {
    let mut open = ctx
        .data(|d| d.get_temp::<Option<Open>>(open_id()))
        .flatten()?;
    let screen = ctx.screen_rect();
    let width = (open.pane.width() - 60.0)
        .clamp(340.0, 720.0)
        .min(screen.width() - 24.0);
    let last = ctx.memory(|m| m.area_rect(area_id()));
    let height = last.map_or(520.0, |r| r.height());
    let at = place(&open, egui::vec2(width, height), screen);
    let mut manual = None;
    let mut shut = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let inner_width = width - 44.0;
    let shown = egui::Area::new(area_id())
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(pal.canvas)
                .stroke(egui::Stroke::NONE)
                .rounding(egui::Rounding::same(14.0))
                .inner_margin(egui::Margin::symmetric(22.0, 18.0))
                .show(ui, |ui| {
                    ui.set_width(inner_width);
                    let tallest = (screen.height() - 110.0).max(200.0);
                    egui::ScrollArea::vertical()
                        .id_salt("shelf-card-body")
                        .max_height(tallest)
                        .min_scrolled_height(tallest)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            body(ui, pal, &mut open, &mut manual, &mut shut);
                        });
                });
        });
    let card_rect = shown.response.rect;
    if !card_rect.intersects(open.anchor.expand(4.0)) {
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("rcraft-shelf-ring"),
        ))
        .rect_stroke(
            open.anchor.expand(4.0),
            egui::Rounding::same(14.0),
            egui::Stroke::new(1.5_f32, pal.accent),
        );
    }
    let (pressed, at_pointer, scrolled) = ctx.input(|i| {
        (
            i.pointer.any_pressed(),
            i.pointer.interact_pos(),
            i.raw_scroll_delta != egui::Vec2::ZERO,
        )
    });
    let outside = at_pointer.is_some_and(|p| !card_rect.contains(p));
    if open.frame != ctx.cumulative_pass_nr() && outside && (pressed || scrolled) {
        shut = true;
    }
    if shut {
        close(ctx);
    } else {
        // the controls' new settings stay for the next frame
        ctx.data_mut(|d| d.insert_temp(open_id(), Some(open)));
    }
    manual
}

/// A toggle button: filled when it is the one chosen.
pub(crate) fn choice(ui: &mut egui::Ui, pal: &Palette, text: &str, on: bool, hover: &str) -> bool {
    let (fill, ink) = if on {
        (pal.accent, egui::Color32::WHITE)
    } else {
        (pal.field, pal.text)
    };
    ui.add(
        egui::Button::new(RichText::new(text).color(ink))
            .fill(fill)
            .rounding(egui::Rounding::same(8.0)),
    )
    .on_hover_text(hover)
    .clicked()
}

/// The most lines of R a code block shows before it scrolls.
pub(crate) const CODE_LINES: f32 = 6.0;

/// The R in a shaded block, the one R box every model type shows (the
/// model dialog, the Visualizations shelf, Compare models): at most about
/// `CODE_LINES` lines high, scrolling down and across past that. `salt`
/// keeps each box's scroll place its own.
pub(crate) fn code_block(ui: &mut egui::Ui, pal: &Palette, salt: &str, code: &str) {
    let font = egui::FontId::monospace(12.0);
    let line = ui.fonts(|f| f.row_height(&font));
    egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // a solid bar that shows whenever there is more to see
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            egui::ScrollArea::both()
                .id_salt(("r-code", salt))
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .max_height(line * CODE_LINES)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(code).monospace().size(12.0).color(pal.text),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
        });
}

/// A reading's top (P8.7p batch 3): the answer in one bold line, then the
/// plain sentences with the numbers.
pub(crate) fn plain_top(ui: &mut egui::Ui, pal: &Palette, p: &visuals::Plain) {
    if !p.lead.is_empty() {
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                RichText::new(&p.lead)
                    .font(look::bold(ui.ctx(), 16.0))
                    .color(pal.text),
            )
            .wrap(),
        );
    }
    if !p.text.is_empty() {
        ui.add(egui::Label::new(RichText::new(&p.text).color(pal.text)).wrap());
    }
}

/// A reading's rest: how to read the figure, the raw numbers on one gray
/// line and the "Let's ask Rocky" box.
pub(crate) fn plain_rest(ui: &mut egui::Ui, pal: &Palette, p: &visuals::Plain) {
    if !p.how.is_empty() {
        ui.add_space(2.0);
        ui.label(
            RichText::new("How to read it")
                .small()
                .strong()
                .color(pal.dim),
        );
        ui.add(egui::Label::new(RichText::new(&p.how).color(pal.text)).wrap());
    }
    if !p.raw.is_empty() {
        ui.add(egui::Label::new(RichText::new(&p.raw).small().color(pal.dim)).wrap());
    }
    if !p.rocky.is_empty() {
        ui.add_space(4.0);
        rocky_box(ui, pal, &p.rocky);
    }
}

/// A whole reading.
pub(crate) fn plain(ui: &mut egui::Ui, pal: &Palette, p: &visuals::Plain) {
    plain_top(ui, pal, p);
    plain_rest(ui, pal, p);
}

/// The card's content: title, controls, picture, reading, R, buttons.
fn body(
    ui: &mut egui::Ui,
    pal: &Palette,
    open: &mut Open,
    manual: &mut Option<&'static str>,
    shut: &mut bool,
) {
    ui.spacing_mut().item_spacing.y = 6.0;
    let places = decimals(ui.ctx());
    let viz = open.viz;
    let formula = if open.facts.formula.is_empty() {
        String::new()
    } else {
        format!("in {}", open.facts.formula)
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(viz.title())
                .font(look::bold(ui.ctx(), 20.0))
                .color(pal.text),
        );
        ui.label(
            RichText::new(format!("{} · {formula}", viz.about().to_lowercase())).color(pal.dim),
        );
    });
    ui.add_space(4.0);

    let mut copy: Option<(String, &str)> = None;
    match viz {
        Viz::Coef => {
            if visuals::standardized_ok(&open.facts) {
                ui.horizontal(|ui| {
                    if choice(
                        ui,
                        pal,
                        "Slopes on one scale",
                        open.standardized,
                        "Each slope per typical change: the lengths can be compared",
                    ) {
                        open.standardized = true;
                    }
                    if choice(
                        ui,
                        pal,
                        "Slopes in their own units",
                        !open.standardized,
                        "Each slope as R gives it",
                    ) {
                        open.standardized = false;
                    }
                    ui.label(
                        RichText::new("Order: largest effect first")
                            .small()
                            .color(pal.dim),
                    );
                });
            }
            draw_coef(ui, pal, &open.facts, open.standardized, places);
            plain(
                ui,
                pal,
                &visuals::coef_reading(&open.facts, open.standardized, places),
            );
        }
        Viz::Predicted => {
            let set = visuals::settings(&open.facts);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Along").color(pal.dim));
                for s in &set {
                    if choice(
                        ui,
                        pal,
                        &s.label,
                        open.predictor == s.name,
                        "Draw the outcome along this one",
                    ) {
                        open.predictor = s.name.clone();
                    }
                }
            });
            if let Some(pic) = visuals::curve_picture(&open.facts, &open.predictor) {
                draw_picture(ui, pal, &pic);
            }
            plain(
                ui,
                pal,
                &visuals::curve_reading(&open.facts, &open.predictor, places),
            );
        }
        Viz::Resid => {
            if let Some(pic) = visuals::residuals_picture(&open.facts) {
                draw_picture(ui, pal, &pic);
            }
            plain(ui, pal, &visuals::residuals_reading(&open.facts));
        }
        Viz::Table => {
            if let Some(t) = visuals::apa(&open.facts) {
                apa_table(ui, pal, &t);
                copy = Some((t.text(), "Copy table"));
            }
        }
        Viz::WhatIf => {
            copy = what_if(ui, pal, open, places);
        }
        // a Poisson model's tiles (they share the logistic model's controls)
        _ if viz.is_poisson() => {
            copy = crate::poisson_shelf::body(ui, pal, &open.facts, &mut open.logit, viz, places);
        }
        // a logistic model's tiles
        _ => {
            copy = crate::logit_shelf::body(ui, pal, &open.facts, &mut open.logit, viz, places);
        }
    }

    // the R it adds
    ui.add_space(6.0);
    ui.label(
        RichText::new("The R it adds to your Script")
            .small()
            .strong()
            .color(pal.dim),
    );
    let code = if viz.is_poisson() {
        poisson_visuals::code(&open.facts, viz, &open.logit)
    } else if viz.is_logit() {
        logit_visuals::code(&open.facts, viz, &open.logit)
    } else {
        visuals::code(
            &open.facts,
            viz,
            open.standardized,
            &open.predictor,
            &open.values,
        )
    };
    if let Some(c) = &code {
        code_block(ui, pal, "shelf", &c.code);
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let ready = code.is_some();
        let what = format!("Results > Visualizations > {}", viz.title());
        if ui
            .add_enabled(
                ready,
                egui::Button::new(RichText::new("Add to Results").color(egui::Color32::WHITE))
                    .fill(pal.accent)
                    .rounding(egui::Rounding::same(8.0)),
            )
            .on_hover_text(if viz.is_plot() {
                "Runs the R: the picture appears in the Graph tab, and the code in the Script"
            } else {
                "Runs the R and shows its output in Results"
            })
            .clicked()
        {
            if let Some(c) = &code {
                request(
                    ui.ctx(),
                    Step::Run {
                        what: what.clone(),
                        code: c.code.clone(),
                        show: None,
                    },
                );
                *shut = true;
            }
        }
        if let Some(body) = code.as_ref().and_then(|c| c.body.clone()) {
            for (text, ext) in [("Save as PNG", "png"), ("Save as PDF", "pdf")] {
                if ui
                    .button(text)
                    .on_hover_text("Choose a file; the picture is drawn again onto it")
                    .clicked()
                {
                    request(
                        ui.ctx(),
                        Step::SaveAs {
                            what: format!("{what} ({})", ext.to_uppercase()),
                            body: body.clone(),
                            ext,
                        },
                    );
                    *shut = true;
                }
            }
        }
        if viz == Viz::Table || viz == Viz::OddsTable || viz == Viz::RateTable {
            let p_hover = if viz == Viz::Table {
                "Choose a file; the table is written to it as a CSV, with the exact p of each slope"
            } else {
                "Choose a file; the table is written to it as a CSV"
            };
            for (text, ext, hover) in [
                (
                    "Save as Word",
                    "docx",
                    "Choose a file; the table is written to it as a Word document (needs the R packages flextable and officer)",
                ),
                ("Save as CSV", "csv", p_hover),
            ] {
                let parts = if viz == Viz::RateTable {
                    poisson_visuals::table_file(&open.facts, ext)
                } else if viz == Viz::OddsTable {
                    logit_visuals::table_file(&open.facts, ext)
                } else {
                    visuals::table_file(&open.facts, ext)
                };
                if ui
                    .add_enabled(parts.is_some(), egui::Button::new(text))
                    .on_hover_text(hover)
                    .clicked()
                {
                    if let Some((before, after)) = parts {
                        request(
                            ui.ctx(),
                            Step::SaveTable {
                                what: format!("{what} ({})", ext.to_uppercase()),
                                before,
                                after,
                                ext,
                            },
                        );
                        *shut = true;
                    }
                }
            }
        }
        if let Some((text, label)) = &copy {
            if ui.button(*label).clicked() {
                ui.ctx().copy_text(text.clone());
            }
        }
        if ui
            .add_enabled(ready, egui::Button::new("Copy R code"))
            .clicked()
        {
            if let Some(c) = &code {
                ui.ctx().copy_text(c.code.clone());
            }
        }
        ui.label(RichText::new("Esc closes").small().color(pal.dim));
    });

    ui.add_space(6.0);
    let logistic = open.facts.is_logistic();
    let poisson = open.facts.is_count();
    let more = if poisson {
        poisson_visuals::read_more(&open.facts)
    } else if logistic {
        logit_visuals::read_more()
    } else {
        visuals::read_more()
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new("Read more").color(pal.dim));
        if card_link(ui, pal, &format!("RCraft manual › {}", more.label)).clicked() {
            *manual = Some(more.slug);
            *shut = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Elsewhere").color(pal.dim));
        let e = if poisson {
            poisson_visuals::elsewhere(&open.facts)
        } else if logistic {
            logit_visuals::ELSEWHERE
        } else {
            visuals::ELSEWHERE
        };
        if card_link(ui, pal, e.label)
            .on_hover_text(format!(
                "Opens {} in your browser. RCraft sends nothing.",
                e.url
            ))
            .clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(e.url));
        }
    });
    let sources = visuals::sources(viz);
    ui.add_space(4.0);
    ui.label(RichText::new("Why a figure").strong().color(pal.dim));
    for s in &sources {
        ui.add(egui::Label::new(RichText::new(*s).small().color(pal.text)).wrap());
    }
    if ui.button("Copy citations").clicked() {
        ui.ctx().copy_text(sources.join("\n"));
    }
}

/// The coefficient plot: each slope's dot and interval, the null ones faded,
/// with the numbers at the right.
fn draw_coef(ui: &mut egui::Ui, pal: &Palette, facts: &LmFacts, standardized: bool, places: usize) {
    let rows = visuals::coef_rows(facts, standardized);
    if rows.is_empty() {
        return;
    }
    let row_h = 34.0;
    let width = ui.available_width().min(680.0);
    let (outer, _) = ui.allocate_exact_size(
        egui::vec2(width, rows.len() as f32 * row_h + 58.0),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, egui::Rounding::same(8.0), pal.field);
    let lo = rows.iter().map(|r| r.low).fold(0.0_f64, f64::min);
    let hi = rows.iter().map(|r| r.high).fold(0.0_f64, f64::max);
    let pad = (hi - lo).max(1e-9) * 0.06;
    let (lo, hi) = (lo - pad, hi + pad);
    let plot = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 150.0, outer.top() + 8.0),
        egui::pos2(outer.right() - 190.0, outer.bottom() - 44.0),
    );
    let x = |v: f64| plot.left() + ((v - lo) / (hi - lo)) as f32 * plot.width();
    let small = egui::FontId::proportional(11.0);
    painter.vline(
        x(0.0),
        plot.y_range(),
        egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.field, 60)),
    );
    for v in [lo + pad, (lo + hi) / 2.0, hi - pad] {
        painter.text(
            egui::pos2(x(v), plot.bottom() + 6.0),
            egui::Align2::CENTER_TOP,
            tick(v, hi - lo),
            small.clone(),
            pal.dim,
        );
    }
    painter.text(
        egui::pos2(plot.center().x, outer.bottom() - 4.0),
        egui::Align2::CENTER_BOTTOM,
        if standardized {
            "typical changes in the outcome, per typical change in each"
        } else {
            "change in the outcome per 1 unit of each"
        },
        egui::FontId::proportional(10.0),
        pal.dim,
    );
    let faded = look::mix(pal.text, pal.field, 45);
    for (i, r) in rows.iter().enumerate() {
        let y = plot.top() + row_h * (i as f32 + 0.5);
        let (ink, text) = if r.null {
            (look::mix(pal.dim, pal.field, 65), faded)
        } else {
            (pal.accent, pal.text)
        };
        painter.text(
            egui::pos2(outer.left() + 12.0, y),
            egui::Align2::LEFT_CENTER,
            cut(&r.label, 22),
            egui::FontId::proportional(13.0),
            text,
        );
        painter.line_segment(
            [egui::pos2(x(r.low), y), egui::pos2(x(r.high), y)],
            egui::Stroke::new(2.0_f32, look::mix(ink, pal.field, 55)),
        );
        painter.circle_filled(egui::pos2(x(r.est), y), 5.0, ink);
        painter.text(
            egui::pos2(outer.right() - 12.0, y),
            egui::Align2::RIGHT_CENTER,
            format!(
                "{} [{}, {}]",
                explain::num(r.est, places),
                explain::num(r.low, places),
                explain::num(r.high, places)
            ),
            egui::FontId::monospace(11.5),
            text,
        );
    }
}

/// The table in APA style: rules above and below the header and the body.
pub(crate) fn apa_table(ui: &mut egui::Ui, pal: &Palette, t: &visuals::Apa) {
    let columns = t.header.len().max(1);
    egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Table 1").strong().color(pal.text));
            ui.add_space(2.0);
            let rule = |ui: &mut egui::Ui| {
                let (r, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().hline(
                    r.x_range(),
                    r.center().y,
                    egui::Stroke::new(1.0_f32, pal.text),
                );
            };
            rule(ui);
            egui::Grid::new("shelf-apa")
                .num_columns(columns)
                .spacing([28.0, 4.0])
                .show(ui, |ui| {
                    for (j, h) in t.header.iter().enumerate() {
                        let text = RichText::new(*h).italics().color(pal.text);
                        if j == 0 {
                            ui.label(text);
                        } else {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| ui.label(text),
                            );
                        }
                    }
                    ui.end_row();
                });
            rule(ui);
            egui::Grid::new("shelf-apa-body")
                .num_columns(columns)
                .spacing([28.0, 4.0])
                .show(ui, |ui| {
                    for row in &t.rows {
                        for (j, cell) in row.iter().enumerate() {
                            let text = RichText::new(cell).color(pal.text);
                            if j == 0 {
                                ui.label(text);
                            } else {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| ui.label(text.monospace()),
                                );
                            }
                        }
                        ui.end_row();
                    }
                });
            rule(ui);
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(&t.note).small().color(pal.dim)).wrap());
        });
}

/// The prediction panel: a slider for each predictor, the predicted outcome
/// and the two intervals. Returns what Copy prediction copies.
fn what_if(
    ui: &mut egui::Ui,
    pal: &Palette,
    open: &mut Open,
    places: usize,
) -> Option<(String, &'static str)> {
    let set = visuals::settings(&open.facts);
    if set.len() != open.values.len() {
        return None;
    }
    ui.horizontal(|ui| {
        if ui.link("Reset to the average case").clicked() {
            open.values = set.iter().map(|s| s.mean).collect();
        }
    });
    egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (s, v) in set.iter().zip(open.values.iter_mut()) {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [150.0, 20.0],
                        egui::Label::new(RichText::new(&s.label).color(pal.text)).truncate(),
                    );
                    ui.spacing_mut().slider_width =
                        (ui.available_width() - 150.0).clamp(80.0, 320.0);
                    ui.add(egui::Slider::new(v, s.min..=s.max).show_value(false));
                    ui.label(
                        RichText::new(explain::num(*v, places))
                            .strong()
                            .color(pal.text),
                    );
                    if (*v - s.mean).abs() < 1e-9 * s.mean.abs().max(1.0) {
                        ui.label(RichText::new("at the average").small().color(pal.dim));
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(150.0);
                    ui.label(
                        RichText::new(format!(
                            "{} to {}",
                            explain::num(s.min, places),
                            explain::num(s.max, places)
                        ))
                        .small()
                        .color(pal.dim),
                    );
                });
            }
        });
    let mut copy = None;
    if let Some(p) = visuals::predict(&open.facts, &open.values) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(explain::num(p.fit, places))
                    .font(look::bold(ui.ctx(), 28.0))
                    .color(pal.text),
            );
            ui.label(
                RichText::new(format!(
                    "{} predicted",
                    visuals::outcome_in_words(&open.facts)
                ))
                .color(pal.dim),
            );
        });
        draw_intervals(ui, pal, open, &p, places);
        let text = format!(
            "{}: {} (average {} to {}; one case {} to {})",
            visuals::outcome(&open.facts),
            explain::num(p.fit, places),
            explain::num(p.average.0, places),
            explain::num(p.average.1, places),
            explain::num(p.one.0, places),
            explain::num(p.one.1, places)
        );
        copy = Some((text, "Copy prediction"));
    }
    for n in visuals::what_if_notes(&open.facts, &open.values) {
        note(ui, pal, &n);
    }
    if let Some(p) = visuals::what_if_reading(&open.facts, &open.values, places) {
        plain(ui, pal, &p);
    }
    copy
}

/// The two intervals on one scale: the average of cases like this (narrow)
/// and one case like this (wide).
fn draw_intervals(
    ui: &mut egui::Ui,
    pal: &Palette,
    open: &Open,
    p: &visuals::Prediction,
    places: usize,
) {
    let width = ui.available_width().min(680.0);
    let (outer, _) = ui.allocate_exact_size(egui::vec2(width, 62.0), egui::Sense::hover());
    let painter = ui.painter_at(outer);
    let f = &open.facts;
    let (lo, hi) = (
        p.one.0.min(f.y_min.unwrap_or(p.one.0)),
        p.one.1.max(f.y_max.unwrap_or(p.one.1)),
    );
    let span = (hi - lo).max(1e-9);
    let track = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 140.0, outer.top()),
        egui::pos2(outer.right() - 120.0, outer.bottom() - 16.0),
    );
    let x = |v: f64| track.left() + ((v - lo) / span) as f32 * track.width();
    for (i, (label, (a, b), tone)) in [
        ("An average case like this", p.average, 70),
        ("One case like this", p.one, 40),
    ]
    .into_iter()
    .enumerate()
    {
        let y = track.top() + 10.0 + 22.0 * i as f32;
        painter.text(
            egui::pos2(outer.left(), y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.0),
            pal.text,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x(a), y - 5.0),
                egui::pos2(x(b).max(x(a) + 2.0), y + 5.0),
            ),
            egui::Rounding::same(3.0),
            look::mix(pal.accent, pal.canvas, tone),
        );
        painter.circle_filled(egui::pos2(x(p.fit), y), 3.0, pal.text);
        painter.text(
            egui::pos2(outer.right(), y),
            egui::Align2::RIGHT_CENTER,
            format!("{} to {}", explain::num(a, places), explain::num(b, places)),
            egui::FontId::proportional(12.0),
            pal.text,
        );
    }
    for v in [lo, (lo + hi) / 2.0, hi] {
        painter.text(
            egui::pos2(x(v), outer.bottom()),
            egui::Align2::CENTER_BOTTOM,
            tick(v, span),
            egui::FontId::proportional(10.0),
            pal.dim,
        );
    }
}
