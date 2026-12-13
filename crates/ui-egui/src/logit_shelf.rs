//! P8.7o step 3: a logistic model's tiles on the Visualizations shelf, the
//! counterpart of the linear ones in [`crate::model_shelf`], which keeps the
//! shelf, the card and its buttons: here are the tiles' small pictures, the
//! card's controls and pictures. The odds ratios run on a log scale with
//! plain numbers, the axis "Multiplies the odds by", the line at 1 "no
//! change" with "lower odds" and "higher odds" either side (the owner's
//! choice, 2026-12-10); a chance runs from 0% to 100%. The numbers come from
//! [`rcraft_engine::logit_visuals`]; nothing is run until a button is.

use eframe::egui::{self, RichText};
use rcraft_engine::explain::{self, LmFacts};
use rcraft_engine::logit_visuals::{self as lv, ChanceChart, Choices, Levels, OddsRow, Per};
use rcraft_engine::visuals::Viz;

use crate::look::{self, Palette};
use crate::model_results::{note, tick};
use crate::model_shelf::{apa_table, choice, cut};

/// The lines' colors after the accent: orange, then aqua (the order R's code
/// draws them in, [`rcraft_catalog::logit_shelf`]).
const ORANGE: egui::Color32 = egui::Color32::from_rgb(244, 114, 48);
const AQUA: egui::Color32 = egui::Color32::from_rgb(0, 168, 136);

pub(crate) fn line_color(pal: &Palette, i: usize) -> egui::Color32 {
    match i {
        0 => pal.accent,
        1 => ORANGE,
        _ => AQUA,
    }
}

/// A line drawn solid, dashed or dotted, so the lines tell apart without
/// their colors.
pub(crate) fn styled_line(
    painter: &egui::Painter,
    points: Vec<egui::Pos2>,
    color: egui::Color32,
    i: usize,
) {
    let stroke = egui::Stroke::new(2.0_f32, color);
    match i {
        0 => {
            painter.add(egui::Shape::line(points, stroke));
        }
        1 => {
            painter.extend(egui::Shape::dashed_line(&points, stroke, 7.0, 4.0));
        }
        _ => {
            painter.extend(egui::Shape::dotted_line(&points, color, 5.0, 1.4));
        }
    }
}

// ---- the tiles' small pictures ----

/// A logistic tile's small picture, painted from the model's numbers.
pub(crate) fn thumbnail(ui: &egui::Ui, pal: &Palette, facts: &LmFacts, viz: Viz, rect: egui::Rect) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::Rounding::same(8.0), pal.canvas);
    let inner = rect.shrink2(egui::vec2(12.0, 10.0));
    let c = lv::choices(facts);
    match viz {
        Viz::OddsRatio => ratio_thumb(&painter, pal, &lv::odds_rows(facts, &c, 2), inner),
        Viz::Chance | Viz::AtLevels | Viz::Calibration | Viz::Misses => {
            let chart = match viz {
                Viz::Chance => lv::chance_chart(facts, &c.along),
                Viz::AtLevels => lv::levels_chart(facts, &c),
                Viz::Misses => lv::misses_chart(facts),
                _ => lv::calibration_chart(facts),
            };
            if let Some(chart) = chart {
                small_chart(&painter, pal, &chart, inner);
            }
        }
        Viz::OddsTable => {
            if let Some(t) = lv::table(facts) {
                let mono = egui::FontId::monospace(9.5);
                painter.text(
                    inner.left_top(),
                    egui::Align2::LEFT_TOP,
                    "Table 1",
                    mono.clone(),
                    pal.text,
                );
                painter.hline(
                    inner.x_range(),
                    inner.top() + 15.0,
                    egui::Stroke::new(0.8_f32, pal.dim),
                );
                for (i, row) in t.rows.iter().take(5).enumerate() {
                    let cell = |j: usize| row.get(j).map_or("", String::as_str);
                    painter.text(
                        egui::pos2(inner.left(), inner.top() + 19.0 + 14.0 * i as f32),
                        egui::Align2::LEFT_TOP,
                        format!(
                            "{:<8} {:>8} {:>5}",
                            cut(cell(0), 8),
                            cut(cell(1), 8),
                            cell(3)
                        ),
                        mono.clone(),
                        pal.text,
                    );
                }
            }
        }
        Viz::ChanceIf => {
            let set = lv::settings(facts);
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
            if let Some(p) = lv::predict(facts, &c.values) {
                painter.text(
                    egui::pos2(inner.left(), inner.bottom() - 6.0),
                    egui::Align2::LEFT_BOTTOM,
                    lv::pct(p.p),
                    look::bold(ui.ctx(), 20.0),
                    pal.text,
                );
            }
        }
        _ => {}
    }
}

/// What either side of 1 means, and the axis, in a ratio plot.
#[derive(Clone, Copy)]
pub(crate) struct Words<'a> {
    pub lower: &'a str,
    pub higher: &'a str,
    pub axis: &'a str,
}

/// The small picture of a ratio plot (odds ratios, rate ratios): a dot and
/// its interval for each of up to six predictors, on a log scale, with a line
/// at 1.
pub(crate) fn ratio_thumb(
    painter: &egui::Painter,
    pal: &Palette,
    rows: &[OddsRow],
    inner: egui::Rect,
) {
    let faint = egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.canvas, 50));
    let (a, b) = lv::odds_span(rows);
    let x = |v: f64| {
        inner.left()
            + 40.0
            + ((v.log10() - f64::from(a)) / f64::from(b - a).max(1.0)) as f32
                * (inner.width() - 42.0)
    };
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
            cut(&r.label, 7),
            egui::FontId::proportional(9.0),
            pal.dim,
        );
        painter.line_segment(
            [egui::pos2(x(r.low), y), egui::pos2(x(r.high), y)],
            egui::Stroke::new(1.5_f32, look::mix(ink, pal.canvas, 55)),
        );
        painter.circle_filled(egui::pos2(x(r.or), y), 3.0, ink);
    }
    painter.vline(x(1.0), inner.y_range(), faint);
}

/// A chance picture in a tile: no numbers, the lines or dots only.
fn small_chart(painter: &egui::Painter, pal: &Palette, chart: &ChanceChart, inner: egui::Rect) {
    let (x0, x1) = x_span(chart);
    let (y0, y1) = chart.y_span.unwrap_or((0.0, 1.0));
    let at = |x: f64, y: f64| {
        egui::pos2(
            inner.left() + ((x - x0) / (x1 - x0).max(1e-9)) as f32 * inner.width(),
            inner.bottom()
                - ((y - y0) / (y1 - y0).max(1e-9)).clamp(0.0, 1.0) as f32 * inner.height(),
        )
    };
    if chart.y_span.is_some() {
        painter.extend(egui::Shape::dashed_line(
            &[at(x0, 0.0), at(x1, 0.0)],
            egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.canvas, 60)),
            4.0,
            3.0,
        ));
        bound_lines(
            painter,
            &chart.bounds,
            &at,
            egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.canvas, 40)),
        );
    }
    for b in &chart.bars {
        painter.line_segment(
            [at(b[0], b[1]), at(b[0], b[2])],
            egui::Stroke::new(1.0_f32, look::mix(pal.accent, pal.canvas, 50)),
        );
    }
    if chart.diagonal {
        painter.extend(egui::Shape::dashed_line(
            &[at(x0, 0.0), at(x1, 1.0)],
            egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.canvas, 60)),
            4.0,
            3.0,
        ));
    }
    for (i, line) in chart.lines.iter().enumerate().take(3) {
        let color = line_color(pal, i);
        styled_line(
            painter,
            line.points.iter().map(|p| at(p[0], p[1])).collect(),
            color,
            i,
        );
    }
    for d in &chart.dots {
        painter.circle_filled(at(d[0], d[1]), 3.0, pal.accent);
    }
}

/// The x axis's ends: the lines' first and last x, else 0 to 1.
fn x_span(chart: &ChanceChart) -> (f64, f64) {
    let xs = chart
        .lines
        .iter()
        .flat_map(|l| l.points.iter().map(|p| p[0]))
        .filter(|x| x.is_finite());
    let (a, b) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
        (a.min(x), b.max(x))
    });
    if a.is_finite() && b > a {
        (a, b)
    } else {
        (0.0, 1.0)
    }
}

// ---- the card ----

/// A logistic tile's controls, picture and reading in its card. Returns what
/// the card's copy button copies (a table or a prediction).
pub(crate) fn body(
    ui: &mut egui::Ui,
    pal: &Palette,
    facts: &LmFacts,
    c: &mut Choices,
    viz: Viz,
    places: usize,
) -> Option<(String, &'static str)> {
    // the result first, then "How to read it" under its own heading
    let reading = |ui: &mut egui::Ui, text: String, table: Option<lv::LevelsTable>| {
        let (result, how) = match text.split_once(lv::HOW) {
            Some((a, b)) => (a.to_string(), Some(b.to_string())),
            None => (text, None),
        };
        ui.add(egui::Label::new(RichText::new(result).color(pal.text).strong()).wrap());
        if let Some(t) = table {
            ui.add_space(6.0);
            levels_grid(ui, pal, &t);
        }
        if let Some(how) = how {
            ui.add_space(6.0);
            ui.label(RichText::new("How to read it").color(pal.dim).strong());
            let mut chars = how.chars();
            let how: String = chars
                .next()
                .map(|a| a.to_uppercase().chain(chars).collect())
                .unwrap_or_default();
            ui.add(egui::Label::new(RichText::new(how).color(pal.text)).wrap());
        }
    };
    match viz {
        Viz::OddsRatio => {
            per_controls(ui, pal, facts, c, places);
            draw_odds(
                ui,
                pal,
                &lv::odds_rows(facts, c, places),
                Words {
                    lower: "lower odds",
                    higher: "higher odds",
                    axis: "Multiplies the odds by",
                },
            );
            reading(ui, lv::odds_reading(facts, c, places), None);
            None
        }
        Viz::Chance => {
            along_controls(ui, pal, facts, c, "", "chance");
            if let Some(chart) = lv::chance_chart(facts, &c.along) {
                draw_chance(ui, pal, &chart);
            }
            reading(ui, lv::chance_reading(facts, &c.along, places), None);
            None
        }
        Viz::AtLevels => {
            along_controls(ui, pal, facts, c, "", "chance");
            along_controls(ui, pal, facts, c, "by", "chance");
            level_controls(ui, pal, c);
            if let Some(chart) = lv::levels_chart(facts, c) {
                draw_chance(ui, pal, &chart);
            }
            reading(ui, lv::levels_reading(facts, c), lv::levels_table(facts, c));
            None
        }
        Viz::Calibration => {
            if let Some(chart) = lv::calibration_chart(facts) {
                draw_chance(ui, pal, &chart);
            }
            reading(ui, lv::calibration_reading(facts), None);
            None
        }
        Viz::Misses => {
            if let Some(chart) = lv::misses_chart(facts) {
                draw_chance(ui, pal, &chart);
            }
            reading(ui, lv::misses_reading(facts), None);
            None
        }
        Viz::OddsTable => {
            let t = lv::table(facts)?;
            apa_table(ui, pal, &t);
            Some((t.text(), "Copy table"))
        }
        Viz::ChanceIf => chance_if(ui, pal, facts, c, places),
        _ => None,
    }
}

/// The chances under "Chance at chosen levels": a row for low, mean and
/// high values of the predictor along the bottom, a column for each line.
pub(crate) fn levels_grid(ui: &mut egui::Ui, pal: &Palette, t: &lv::LevelsTable) {
    egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.label(RichText::new(&t.title).strong().color(pal.text));
            ui.add_space(2.0);
            egui::Grid::new("logit-levels-table")
                .num_columns(t.columns.len() + 1)
                .spacing([24.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new(&t.rows_name).italics().color(pal.dim));
                    for c in &t.columns {
                        ui.label(
                            RichText::new(format!("{}\n{c}", t.columns_name))
                                .italics()
                                .color(pal.dim),
                        );
                    }
                    ui.end_row();
                    for (label, cells) in &t.rows {
                        ui.label(RichText::new(label).color(pal.text));
                        for cell in cells {
                            ui.label(RichText::new(cell).color(pal.text).monospace());
                        }
                        ui.end_row();
                    }
                });
            if !t.example.is_empty() {
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(&t.example_lead).color(pal.text)).wrap());
                ui.label(
                    RichText::new(t.example.join("\n"))
                        .monospace()
                        .color(pal.text),
                );
            }
        });
}

/// Per 1 SD, per 1 unit, or per a step typed for each predictor.
pub(crate) fn per_controls(
    ui: &mut egui::Ui,
    pal: &Palette,
    facts: &LmFacts,
    c: &mut Choices,
    places: usize,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Per").color(pal.dim));
        if lv::sd_ok(facts)
            && choice(
                ui,
                pal,
                "1 standard deviation",
                c.per == Per::Sd,
                "One standard deviation more of each predictor: the dots can be compared",
            )
        {
            c.per = Per::Sd;
        }
        if choice(
            ui,
            pal,
            "1 unit",
            c.per == Per::Unit,
            "One unit more, as R gives the coefficient raised to e",
        ) {
            c.per = Per::Unit;
        }
        if choice(
            ui,
            pal,
            "A step I choose",
            c.per == Per::Step,
            "Type a step for each predictor, such as 10 horsepower",
        ) {
            c.per = Per::Step;
        }
        ui.label(
            RichText::new("Order: furthest from 1 first")
                .small()
                .color(pal.dim),
        );
    });
    if c.per == Per::Step {
        ui.horizontal_wrapped(|ui| {
            for (t, step) in facts.slopes().zip(c.steps.iter_mut()) {
                let label = if t.label.is_empty() {
                    &t.name
                } else {
                    &t.label
                };
                ui.label(RichText::new(cut(label, 24)).color(pal.text));
                let speed = (*step * 0.02).max(1e-6);
                ui.add(
                    egui::DragValue::new(step)
                        .speed(speed)
                        .range(1e-9..=1e12)
                        .max_decimals(places.max(2)),
                );
                ui.add_space(8.0);
            }
        });
    }
}

/// The predictor along the axis, or (`which` "by") the one whose levels the
/// lines show.
pub(crate) fn along_controls(
    ui: &mut egui::Ui,
    pal: &Palette,
    facts: &LmFacts,
    c: &mut Choices,
    which: &str,
    noun: &str,
) {
    let set = lv::settings(facts);
    ui.horizontal_wrapped(|ui| {
        let by = which == "by";
        ui.label(RichText::new(if by { "Lines at" } else { "Along" }).color(pal.dim));
        for s in &set {
            if by && s.name == c.along {
                continue;
            }
            let on = if by {
                c.by == s.name
            } else {
                c.along == s.name
            };
            let hover = if by {
                "Draw a line at each level of this predictor"
            } else {
                &format!("Draw the {noun} along this predictor")
            };
            if choice(ui, pal, &s.label, on, hover) {
                if by {
                    c.by = s.name.clone();
                } else {
                    // the lines' predictor moves out of the way
                    if c.by == s.name {
                        c.by = c.along.clone();
                    }
                    c.along = s.name.clone();
                }
                c.typed = lv::typed_levels(facts, &c.by);
            }
        }
    });
}

/// Where the lines sit: low, mean and high, the quartiles, or values typed.
pub(crate) fn level_controls(ui: &mut egui::Ui, pal: &Palette, c: &mut Choices) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Levels").color(pal.dim));
        for (text, levels, hover) in [
            (
                "Low, mean, high",
                Levels::Sd,
                "The mean and one standard deviation either side",
            ),
            (
                "Quartiles",
                Levels::Quartiles,
                "The 25th percentile, the median and the 75th percentile",
            ),
            (
                "Values I type",
                Levels::Typed,
                "Up to three values of your own",
            ),
        ] {
            if choice(ui, pal, text, c.levels == levels, hover) {
                c.levels = levels;
            }
        }
        if c.levels == Levels::Typed {
            for v in c.typed.iter_mut() {
                let speed = (v.abs() * 0.01).max(0.01);
                ui.add(egui::DragValue::new(v).speed(speed).max_decimals(4));
            }
        }
    });
}

/// The odds-ratio plot: each predictor's dot and interval on a log scale
/// with plain numbers, the line at 1 marked "no change", "lower odds" and
/// "higher odds" either side, the numbers at the right.
pub(crate) fn draw_odds(ui: &mut egui::Ui, pal: &Palette, rows: &[OddsRow], words: Words) {
    if rows.is_empty() {
        return;
    }
    let row_h = 38.0;
    let width = ui.available_width().min(700.0);
    let (outer, _) = ui.allocate_exact_size(
        egui::vec2(width, rows.len() as f32 * row_h + 86.0),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, egui::Rounding::same(8.0), pal.field);
    let (a, b) = lv::odds_span(rows);
    let plot = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 170.0, outer.top() + 40.0),
        egui::pos2(outer.right() - 200.0, outer.bottom() - 44.0),
    );
    let x = |v: f64| {
        let v = v.max(1e-300);
        plot.left() + ((v.log10() - f64::from(a)) / f64::from(b - a).max(1.0)) as f32 * plot.width()
    };
    let small = egui::FontId::proportional(11.0);
    // the ticks: every power of ten, thinned to about six, or 1, 2 and 5
    // times them when the span is short
    let decades = b - a;
    let mut ticks: Vec<f64> = Vec::new();
    if decades <= 2 {
        for e in a..=b {
            for m in [1.0, 2.0, 5.0] {
                let v = m * 10f64.powi(e);
                if v.log10() <= f64::from(b) + 1e-9 {
                    ticks.push(v);
                }
            }
        }
    } else {
        let every = (decades + 5) / 6;
        let mut e = a;
        while e <= b {
            ticks.push(10f64.powi(e));
            e += every.max(1);
        }
        if !ticks.iter().any(|t| (*t - 1.0).abs() < 1e-12) {
            ticks.push(1.0);
        }
    }
    let grid = look::mix(pal.dim, pal.field, 25);
    for t in &ticks {
        painter.vline(x(*t), plot.y_range(), egui::Stroke::new(1.0_f32, grid));
        painter.text(
            egui::pos2(x(*t), plot.bottom() + 6.0),
            egui::Align2::CENTER_TOP,
            lv::or_tick(*t),
            small.clone(),
            pal.dim,
        );
    }
    // the line at 1 and what either side means
    let one = x(1.0);
    painter.extend(egui::Shape::dashed_line(
        &[
            egui::pos2(one, plot.top() - 4.0),
            egui::pos2(one, plot.bottom()),
        ],
        egui::Stroke::new(1.2_f32, look::mix(pal.text, pal.field, 60)),
        5.0,
        4.0,
    ));
    painter.text(
        egui::pos2(one, outer.top() + 8.0),
        egui::Align2::CENTER_TOP,
        "no change",
        small.clone(),
        pal.dim,
    );
    painter.text(
        egui::pos2(one - 8.0, outer.top() + 22.0),
        egui::Align2::RIGHT_TOP,
        format!("‹ {}", words.lower),
        small.clone(),
        pal.dim,
    );
    painter.text(
        egui::pos2(one + 8.0, outer.top() + 22.0),
        egui::Align2::LEFT_TOP,
        format!("{} ›", words.higher),
        small.clone(),
        pal.dim,
    );
    painter.text(
        egui::pos2(plot.center().x, outer.bottom() - 6.0),
        egui::Align2::CENTER_BOTTOM,
        format!("{} (log scale)", words.axis),
        small.clone(),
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
            egui::pos2(outer.left() + 12.0, y - 7.0),
            egui::Align2::LEFT_CENTER,
            cut(&r.label, 24),
            egui::FontId::proportional(13.0),
            text,
        );
        painter.text(
            egui::pos2(outer.left() + 12.0, y + 8.0),
            egui::Align2::LEFT_CENTER,
            cut(&r.per, 28),
            egui::FontId::proportional(10.5),
            pal.dim,
        );
        painter.line_segment(
            [egui::pos2(x(r.low), y), egui::pos2(x(r.high), y)],
            egui::Stroke::new(2.0_f32, look::mix(ink, pal.field, 55)),
        );
        painter.circle_filled(egui::pos2(x(r.or), y), 5.0, ink);
        painter.text(
            egui::pos2(outer.right() - 12.0, y),
            egui::Align2::RIGHT_CENTER,
            format!(
                "× {} [{}, {}]",
                lv::or_short(r.or),
                lv::or_short(r.low),
                lv::or_short(r.high)
            ),
            egui::FontId::monospace(11.5),
            text,
        );
    }
}

/// The 95% bounds of the binned residuals: a line above 0 and its mirror
/// below.
fn bound_lines(
    painter: &egui::Painter,
    bounds: &[[f64; 2]],
    at: &dyn Fn(f64, f64) -> egui::Pos2,
    stroke: egui::Stroke,
) {
    for sign in [1.0, -1.0] {
        let points: Vec<egui::Pos2> = bounds.iter().map(|b| at(b[0], sign * b[1])).collect();
        painter.add(egui::Shape::line(points, stroke));
    }
}

/// A miss on the y axis, in percentage points: "+20", "0", "−20".
fn miss_tick(y: f64) -> String {
    let v = (y * 100.0).round();
    if v.abs() < 0.5 {
        "0".into()
    } else if v > 0.0 {
        format!("+{v:.0}")
    } else {
        format!("−{:.0}", -v)
    }
}

/// A chance picture: 0% to 100% up the side, the lines with their bands
/// and a key, or the calibration groups with the dashed line where the
/// predicted chance and the share that was yes agree.
fn draw_chance(ui: &mut egui::Ui, pal: &Palette, chart: &ChanceChart) {
    let width = ui.available_width().min(620.0);
    let (outer, _) = ui.allocate_exact_size(egui::vec2(width, 280.0), egui::Sense::hover());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, egui::Rounding::same(8.0), pal.field);
    let key_w = if chart.lines.len() > 1 { 150.0 } else { 0.0 };
    let plot = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 48.0, outer.top() + 30.0),
        egui::pos2(outer.right() - 16.0 - key_w, outer.bottom() - 40.0),
    );
    let (x0, x1) = x_span(chart);
    let (y0, y1) = chart.y_span.unwrap_or((0.0, 1.0));
    let at = |x: f64, y: f64| {
        egui::pos2(
            plot.left() + ((x - x0) / (x1 - x0).max(1e-9)) as f32 * plot.width(),
            plot.bottom() - ((y - y0) / (y1 - y0).max(1e-9)).clamp(0.0, 1.0) as f32 * plot.height(),
        )
    };
    let small = egui::FontId::proportional(11.0);
    let grid = egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.field, 25));
    for i in 0..5 {
        let y = y0 + (y1 - y0) * f64::from(i) / 4.0;
        painter.hline(plot.x_range(), at(x0, y).y, grid);
        painter.text(
            egui::pos2(plot.left() - 6.0, at(x0, y).y),
            egui::Align2::RIGHT_CENTER,
            if chart.y_span.is_some() {
                miss_tick(y)
            } else {
                format!("{:.0}%", y * 100.0)
            },
            small.clone(),
            pal.dim,
        );
    }
    for (x, align) in [
        (x0, egui::Align2::LEFT_TOP),
        ((x0 + x1) / 2.0, egui::Align2::CENTER_TOP),
        (x1, egui::Align2::RIGHT_TOP),
    ] {
        let text = if chart.diagonal || chart.y_span.is_some() {
            format!("{:.0}%", x * 100.0)
        } else {
            tick(x, x1 - x0)
        };
        painter.text(
            egui::pos2(at(x, 0.0).x, plot.bottom() + 4.0),
            align,
            text,
            small.clone(),
            pal.dim,
        );
    }
    painter.text(
        egui::pos2(plot.center().x, outer.bottom() - 6.0),
        egui::Align2::CENTER_BOTTOM,
        &chart.x_label,
        small.clone(),
        pal.dim,
    );
    painter.text(
        egui::pos2(outer.left() + 10.0, outer.top() + 8.0),
        egui::Align2::LEFT_TOP,
        &chart.y_label,
        small.clone(),
        pal.dim,
    );
    let clip = painter.with_clip_rect(plot.expand(2.0));
    if chart.y_span.is_some() {
        clip.extend(egui::Shape::dashed_line(
            &[at(x0, 0.0), at(x1, 0.0)],
            egui::Stroke::new(1.0_f32, look::mix(pal.text, pal.field, 55)),
            5.0,
            4.0,
        ));
        bound_lines(
            &clip,
            &chart.bounds,
            &at,
            egui::Stroke::new(1.5_f32, look::mix(pal.dim, pal.field, 45)),
        );
    }
    for b in &chart.bars {
        clip.line_segment(
            [at(b[0], b[1]), at(b[0], b[2])],
            egui::Stroke::new(1.5_f32, look::mix(pal.accent, pal.field, 55)),
        );
    }
    if chart.diagonal {
        clip.extend(egui::Shape::dashed_line(
            &[at(0.0, 0.0), at(1.0, 1.0)],
            egui::Stroke::new(1.0_f32, look::mix(pal.text, pal.field, 55)),
            5.0,
            4.0,
        ));
    }
    for (i, line) in chart.lines.iter().enumerate().take(5) {
        let color = line_color(pal, i);
        // one mesh, no edges between its pieces
        let fill = look::mix(color, pal.field, 20);
        let mut mesh = egui::Mesh::default();
        for p in &line.points {
            mesh.colored_vertex(at(p[0], p[2]), fill);
            mesh.colored_vertex(at(p[0], p[3]), fill);
        }
        let n = u32::try_from(line.points.len()).unwrap_or(0);
        for k in 1..n {
            let (a, b, c, d) = (2 * k - 2, 2 * k - 1, 2 * k, 2 * k + 1);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
        clip.add(egui::Shape::mesh(mesh));
    }
    for (i, line) in chart.lines.iter().enumerate().take(5) {
        styled_line(
            &clip,
            line.points.iter().map(|p| at(p[0], p[1])).collect(),
            line_color(pal, i),
            i,
        );
    }
    let biggest = chart.dots.iter().map(|d| d[2]).fold(1.0_f64, f64::max);
    for d in &chart.dots {
        let r = 3.5 + 4.0 * (d[2] / biggest).sqrt() as f32;
        clip.circle_filled(at(d[0], d[1]), r, pal.accent);
    }
    // the key, with each line's color and stroke
    if chart.lines.len() > 1 {
        let left = plot.right() + 14.0;
        painter.text(
            egui::pos2(left, plot.top()),
            egui::Align2::LEFT_TOP,
            cut(&chart.key, 20),
            small.clone(),
            pal.text,
        );
        for (i, line) in chart.lines.iter().enumerate().take(5) {
            let y = plot.top() + 24.0 + 20.0 * i as f32;
            styled_line(
                &painter,
                vec![egui::pos2(left, y), egui::pos2(left + 22.0, y)],
                line_color(pal, i),
                i,
            );
            painter.text(
                egui::pos2(left + 28.0, y),
                egui::Align2::LEFT_CENTER,
                cut(&line.label, 20),
                small.clone(),
                pal.text,
            );
        }
    }
}

/// The prediction panel: a slider for each predictor, the chance and its
/// 95% interval. Returns what Copy prediction copies.
fn chance_if(
    ui: &mut egui::Ui,
    pal: &Palette,
    facts: &LmFacts,
    c: &mut Choices,
    places: usize,
) -> Option<(String, &'static str)> {
    let set = lv::settings(facts);
    if set.len() != c.values.len() {
        return None;
    }
    ui.horizontal(|ui| {
        if ui.link("Reset to the average case").clicked() {
            c.values = set.iter().map(|s| s.mean).collect();
        }
    });
    egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (s, v) in set.iter().zip(c.values.iter_mut()) {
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
    if let Some(p) = lv::predict(facts, &c.values) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lv::pct(p.p))
                    .font(look::bold(ui.ctx(), 28.0))
                    .color(pal.text),
            );
            ui.label(
                RichText::new(format!(
                    "predicted {}",
                    lv::chance_label(facts).to_lowercase()
                ))
                .color(pal.dim),
            );
        });
        // the chance and its interval on a 0% to 100% bar
        let width = ui.available_width().min(620.0);
        let (outer, _) = ui.allocate_exact_size(egui::vec2(width, 40.0), egui::Sense::hover());
        let painter = ui.painter_at(outer);
        let track = egui::Rect::from_min_max(
            egui::pos2(outer.left(), outer.top() + 6.0),
            egui::pos2(outer.right() - 110.0, outer.top() + 16.0),
        );
        let x = |v: f64| track.left() + v.clamp(0.0, 1.0) as f32 * track.width();
        painter.rect_filled(
            track,
            egui::Rounding::same(4.0),
            look::mix(pal.dim, pal.canvas, 20),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x(p.low), track.top()),
                egui::pos2(x(p.high).max(x(p.low) + 2.0), track.bottom()),
            ),
            egui::Rounding::same(4.0),
            look::mix(pal.accent, pal.canvas, 45),
        );
        painter.circle_filled(egui::pos2(x(p.p), track.center().y), 5.0, pal.accent);
        painter.text(
            egui::pos2(outer.right(), track.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{} to {}", lv::pct(p.low), lv::pct(p.high)),
            egui::FontId::proportional(12.0),
            pal.text,
        );
        for (v, align) in [
            (0.0, egui::Align2::LEFT_TOP),
            (0.5, egui::Align2::CENTER_TOP),
            (1.0, egui::Align2::RIGHT_TOP),
        ] {
            painter.text(
                egui::pos2(x(v), track.bottom() + 4.0),
                align,
                format!("{:.0}%", v * 100.0),
                egui::FontId::proportional(10.0),
                pal.dim,
            );
        }
        let text = format!(
            "{}: {} (95% interval {} to {})",
            lv::chance_label(facts),
            lv::pct(p.p),
            lv::pct(p.low),
            lv::pct(p.high)
        );
        copy = Some((text, "Copy prediction"));
    }
    for n in lv::chance_notes(facts, &c.values) {
        note(ui, pal, &n);
    }
    copy
}
