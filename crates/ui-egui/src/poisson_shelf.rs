//! P8.7o Poisson step 3: a Poisson model's tiles on the Visualizations shelf,
//! the counterpart of [`crate::logit_shelf`], whose controls, lines and
//! ratio plot it shares: [`crate::model_shelf`] keeps the shelf, the card and
//! its buttons, and here are the tiles' small pictures and the card's
//! pictures. The rate ratios run on a log scale with plain numbers, the axis
//! "Multiplies the expected count by", the line at 1 "no change" with "lower
//! count" and "higher count" either side; counts run up from 0. The numbers
//! come from [`rcraft_engine::poisson_visuals`]; nothing is run until a
//! button is.

use eframe::egui::{self, RichText};
use rcraft_engine::explain::{self, LmFacts};
use rcraft_engine::logit_visuals::{self as lv, Choices};
use rcraft_engine::poisson_visuals::{self as pv, CountChart, SeenChart};
use rcraft_engine::visuals::Viz;

use crate::logit_shelf::{
    along_controls, draw_odds, level_controls, levels_grid, line_color, per_controls, ratio_thumb,
    styled_line, Words,
};
use crate::look::{self, Palette};
use crate::model_results::note;
use crate::model_shelf::{apa_table, cut};

/// The top of a count axis: 1, 2 or 5 times a power of ten that holds `y`.
fn nice_top(y: f64) -> f64 {
    if !(y.is_finite() && y > 0.0) {
        return 1.0;
    }
    let base = 10f64.powf(y.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * base)
        .find(|t| *t >= y * 0.999)
        .unwrap_or(10.0 * base)
}

// ---- the tiles' small pictures ----

/// A Poisson tile's small picture, painted from the model's numbers.
pub(crate) fn thumbnail(ui: &egui::Ui, pal: &Palette, facts: &LmFacts, viz: Viz, rect: egui::Rect) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::Rounding::same(8.0), pal.canvas);
    let inner = rect.shrink2(egui::vec2(12.0, 10.0));
    let c = pv::choices(facts);
    match viz {
        Viz::RateRatio => ratio_thumb(&painter, pal, &lv::odds_rows(facts, &c, 2), inner),
        Viz::Count | Viz::CountAtLevels => {
            let chart = if viz == Viz::Count {
                pv::count_chart(facts, &c.along)
            } else {
                pv::levels_chart(facts, &c)
            };
            if let Some(chart) = chart {
                small_chart(&painter, pal, &chart, inner);
            }
        }
        Viz::CountsSeen => {
            if let Some(chart) = pv::seen_chart(facts) {
                let top = nice_top(
                    chart
                        .groups
                        .iter()
                        .flat_map(|g| [g[0], g[4]])
                        .fold(1.0_f64, f64::max),
                );
                let at = |x: f64, y: f64| {
                    egui::pos2(
                        inner.left() + (x / top) as f32 * inner.width(),
                        inner.bottom() - (y / top).clamp(0.0, 1.0) as f32 * inner.height(),
                    )
                };
                painter.extend(egui::Shape::dashed_line(
                    &[at(0.0, 0.0), at(top, top)],
                    egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.canvas, 60)),
                    4.0,
                    3.0,
                ));
                for g in &chart.groups {
                    painter.line_segment(
                        [at(g[0], g[3]), at(g[0], g[4])],
                        egui::Stroke::new(1.0_f32, look::mix(pal.accent, pal.canvas, 50)),
                    );
                    painter.circle_filled(at(g[0], g[1]), 3.0, pal.accent);
                }
            }
        }
        Viz::RateTable => {
            if let Some(t) = pv::table(facts) {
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
        Viz::CountIf => {
            let set = pv::settings(facts);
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
            if let Some(p) = pv::predict(facts, &c.values) {
                painter.text(
                    egui::pos2(inner.left(), inner.bottom() - 6.0),
                    egui::Align2::LEFT_BOTTOM,
                    pv::count_text(p.mu),
                    look::bold(ui.ctx(), 20.0),
                    pal.text,
                );
            }
        }
        _ => {}
    }
}

/// The x axis's ends: the lines' first and last x, else 0 to 1.
fn x_span(chart: &CountChart) -> (f64, f64) {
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

/// A count picture in a tile: no numbers, the lines only.
fn small_chart(painter: &egui::Painter, pal: &Palette, chart: &CountChart, inner: egui::Rect) {
    let (x0, x1) = x_span(chart);
    let top = chart
        .lines
        .iter()
        .flat_map(|l| l.points.iter().map(|p| p[1]))
        .fold(1.0_f64, f64::max)
        * 1.1;
    let at = |x: f64, y: f64| {
        egui::pos2(
            inner.left() + ((x - x0) / (x1 - x0).max(1e-9)) as f32 * inner.width(),
            inner.bottom() - (y / top).clamp(0.0, 1.0) as f32 * inner.height(),
        )
    };
    for d in &chart.dots {
        painter.circle_stroke(
            at(d[0], d[1]),
            1.8,
            egui::Stroke::new(0.8_f32, look::mix(pal.dim, pal.canvas, 60)),
        );
    }
    for (i, line) in chart.lines.iter().enumerate().take(3) {
        styled_line(
            painter,
            line.points.iter().map(|p| at(p[0], p[1])).collect(),
            line_color(pal, i),
            i,
        );
    }
}

// ---- the card ----

/// A Poisson tile's controls, picture and reading in its card. Returns what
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
        let (result, how) = match text.split_once(pv::HOW) {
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
    let noun = if facts.offset.is_empty() {
        "expected count"
    } else {
        "expected rate"
    };
    match viz {
        Viz::RateRatio => {
            per_controls(ui, pal, facts, c, places);
            draw_odds(
                ui,
                pal,
                &lv::odds_rows(facts, c, places),
                Words {
                    lower: "lower count",
                    higher: "higher count",
                    axis: "Multiplies the expected count by",
                    noun: "count",
                },
            );
            reading(ui, pv::rate_reading(facts, c, places), None);
            None
        }
        Viz::Count => {
            along_controls(ui, pal, facts, c, "", noun);
            if let Some(chart) = pv::count_chart(facts, &c.along) {
                draw_count(ui, pal, &chart);
            }
            reading(ui, pv::count_reading(facts, &c.along, places), None);
            None
        }
        Viz::CountAtLevels => {
            along_controls(ui, pal, facts, c, "", noun);
            along_controls(ui, pal, facts, c, "by", noun);
            level_controls(ui, pal, c);
            if let Some(chart) = pv::levels_chart(facts, c) {
                draw_count(ui, pal, &chart);
            }
            reading(ui, pv::levels_reading(facts, c), pv::levels_table(facts, c));
            None
        }
        Viz::CountsSeen => {
            if let Some(chart) = pv::seen_chart(facts) {
                draw_seen(ui, pal, &chart);
            }
            reading(ui, pv::seen_reading(facts), None);
            None
        }
        Viz::RateTable => {
            let t = pv::table(facts)?;
            apa_table(ui, pal, &t);
            Some((t.text(), "Copy table"))
        }
        Viz::CountIf => count_if(ui, pal, facts, c, places),
        _ => None,
    }
}

/// A count picture: counts up the side from 0, the lines with their bands and
/// a key, the counts seen as rings.
fn draw_count(ui: &mut egui::Ui, pal: &Palette, chart: &CountChart) {
    let width = ui.available_width().min(620.0);
    let (outer, _) = ui.allocate_exact_size(egui::vec2(width, 280.0), egui::Sense::hover());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, egui::Rounding::same(8.0), pal.field);
    let key_w = if chart.lines.len() > 1 { 150.0 } else { 0.0 };
    let plot = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 52.0, outer.top() + 30.0),
        egui::pos2(outer.right() - 16.0 - key_w, outer.bottom() - 40.0),
    );
    let (x0, x1) = x_span(chart);
    let top = nice_top(chart.y_top());
    let at = |x: f64, y: f64| {
        egui::pos2(
            plot.left() + ((x - x0) / (x1 - x0).max(1e-9)) as f32 * plot.width(),
            plot.bottom() - (y / top).clamp(0.0, 1.0) as f32 * plot.height(),
        )
    };
    let small = egui::FontId::proportional(11.0);
    let grid = egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.field, 25));
    for i in 0..5 {
        let y = top * f64::from(i) / 4.0;
        painter.hline(plot.x_range(), at(x0, y).y, grid);
        painter.text(
            egui::pos2(plot.left() - 6.0, at(x0, y).y),
            egui::Align2::RIGHT_CENTER,
            pv::count_text(y),
            small.clone(),
            pal.dim,
        );
    }
    for (x, align) in [
        (x0, egui::Align2::LEFT_TOP),
        ((x0 + x1) / 2.0, egui::Align2::CENTER_TOP),
        (x1, egui::Align2::RIGHT_TOP),
    ] {
        painter.text(
            egui::pos2(at(x, 0.0).x, plot.bottom() + 4.0),
            align,
            crate::model_results::tick(x, x1 - x0),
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
        cut(&chart.y_label, 70),
        small.clone(),
        pal.dim,
    );
    let clip = painter.with_clip_rect(plot.expand(2.0));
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
    for d in &chart.dots {
        clip.circle_stroke(
            at(d[0], d[1]),
            3.0,
            egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.field, 70)),
        );
    }
    for (i, line) in chart.lines.iter().enumerate().take(5) {
        styled_line(
            &clip,
            line.points.iter().map(|p| at(p[0], p[1])).collect(),
            line_color(pal, i),
            i,
        );
    }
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

/// The two pictures of "Counts seen and expected", one above the other: the
/// groups of cases against the dashed line where seen and expected agree, and
/// the rows with each count, seen beside expected.
fn draw_seen(ui: &mut egui::Ui, pal: &Palette, chart: &SeenChart) {
    let width = ui.available_width().min(620.0);
    let small = egui::FontId::proportional(11.0);
    let grid = egui::Stroke::new(1.0_f32, look::mix(pal.dim, pal.field, 25));
    // the groups
    let (outer, _) = ui.allocate_exact_size(egui::vec2(width, 300.0), egui::Sense::hover());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, egui::Rounding::same(8.0), pal.field);
    let plot = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 52.0, outer.top() + 30.0),
        egui::pos2(outer.right() - 24.0, outer.bottom() - 40.0),
    );
    let top = nice_top(
        chart
            .groups
            .iter()
            .flat_map(|g| [g[0], g[4]])
            .fold(1.0_f64, f64::max),
    );
    let at = |x: f64, y: f64| {
        egui::pos2(
            plot.left() + (x / top).clamp(0.0, 1.0) as f32 * plot.width(),
            plot.bottom() - (y / top).clamp(0.0, 1.0) as f32 * plot.height(),
        )
    };
    for i in 0..5 {
        let v = top * f64::from(i) / 4.0;
        painter.hline(plot.x_range(), at(0.0, v).y, grid);
        painter.text(
            egui::pos2(plot.left() - 6.0, at(0.0, v).y),
            egui::Align2::RIGHT_CENTER,
            pv::count_text(v),
            small.clone(),
            pal.dim,
        );
        painter.text(
            egui::pos2(at(v, 0.0).x, plot.bottom() + 4.0),
            egui::Align2::CENTER_TOP,
            pv::count_text(v),
            small.clone(),
            pal.dim,
        );
    }
    let what = "count";
    painter.text(
        egui::pos2(plot.center().x, outer.bottom() - 6.0),
        egui::Align2::CENTER_BOTTOM,
        format!("Expected {what}, the group's average"),
        small.clone(),
        pal.dim,
    );
    painter.text(
        egui::pos2(outer.left() + 10.0, outer.top() + 8.0),
        egui::Align2::LEFT_TOP,
        format!("Groups of cases · {what} seen, the group's average, with its 95% interval"),
        small.clone(),
        pal.dim,
    );
    painter.extend(egui::Shape::dashed_line(
        &[at(0.0, 0.0), at(top, top)],
        egui::Stroke::new(1.0_f32, look::mix(pal.text, pal.field, 55)),
        5.0,
        4.0,
    ));
    let biggest = chart.groups.iter().map(|g| g[2]).fold(1.0_f64, f64::max);
    for g in &chart.groups {
        painter.line_segment(
            [at(g[0], g[3]), at(g[0], g[4])],
            egui::Stroke::new(1.5_f32, look::mix(pal.accent, pal.field, 55)),
        );
        painter.circle_filled(
            at(g[0], g[1]),
            3.5 + 4.0 * (g[2] / biggest).sqrt() as f32,
            pal.accent,
        );
    }
    // the rows with each count
    if chart.bars.is_empty() {
        return;
    }
    ui.add_space(8.0);
    let (outer, _) = ui.allocate_exact_size(egui::vec2(width, 240.0), egui::Sense::hover());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, egui::Rounding::same(8.0), pal.field);
    let plot = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 52.0, outer.top() + 30.0),
        egui::pos2(outer.right() - 24.0, outer.bottom() - 40.0),
    );
    let top = nice_top(
        chart
            .bars
            .iter()
            .flat_map(|b| [b[1], b[2]])
            .fold(1.0_f64, f64::max),
    );
    let y = |v: f64| plot.bottom() - (v / top).clamp(0.0, 1.0) as f32 * plot.height();
    for i in 0..5 {
        let v = top * f64::from(i) / 4.0;
        painter.hline(plot.x_range(), y(v), grid);
        painter.text(
            egui::pos2(plot.left() - 6.0, y(v)),
            egui::Align2::RIGHT_CENTER,
            pv::count_text(v),
            small.clone(),
            pal.dim,
        );
    }
    let n = chart.bars.len().max(1) as f32;
    let slot = plot.width() / n;
    let seen_ink = pal.accent;
    let expected_ink = look::mix(pal.dim, pal.field, 70);
    for (i, b) in chart.bars.iter().enumerate() {
        let left = plot.left() + slot * i as f32;
        let w = slot * 0.36;
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(left + slot * 0.1, y(b[1])),
                egui::pos2(left + slot * 0.1 + w, plot.bottom()),
            ),
            egui::Rounding::same(1.0),
            seen_ink,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(left + slot * 0.1 + w + 1.0, y(b[2])),
                egui::pos2(left + slot * 0.1 + 2.0 * w + 1.0, plot.bottom()),
            ),
            egui::Rounding::same(1.0),
            expected_ink,
        );
        painter.text(
            egui::pos2(left + slot / 2.0, plot.bottom() + 4.0),
            egui::Align2::CENTER_TOP,
            pv::count_text(b[0]),
            small.clone(),
            pal.dim,
        );
    }
    painter.text(
        egui::pos2(plot.center().x, outer.bottom() - 6.0),
        egui::Align2::CENTER_BOTTOM,
        "Count",
        small.clone(),
        pal.dim,
    );
    painter.text(
        egui::pos2(outer.left() + 10.0, outer.top() + 8.0),
        egui::Align2::LEFT_TOP,
        "Rows with each count",
        small.clone(),
        pal.dim,
    );
    for (i, (word, ink)) in [("seen", seen_ink), ("expected", expected_ink)]
        .iter()
        .enumerate()
    {
        let x = outer.right() - 150.0 + 70.0 * i as f32;
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x, outer.top() + 9.0), egui::vec2(10.0, 10.0)),
            egui::Rounding::same(1.0),
            *ink,
        );
        painter.text(
            egui::pos2(x + 14.0, outer.top() + 14.0),
            egui::Align2::LEFT_CENTER,
            *word,
            small.clone(),
            pal.text,
        );
    }
}

/// The prediction panel: a slider for each predictor, the expected count, the
/// 95% interval of the average and the range of counts a single case may
/// show. Returns what Copy prediction copies.
fn count_if(
    ui: &mut egui::Ui,
    pal: &Palette,
    facts: &LmFacts,
    c: &mut Choices,
    places: usize,
) -> Option<(String, &'static str)> {
    let set = pv::settings(facts);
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
    if let Some(p) = pv::predict(facts, &c.values) {
        let label = pv::count_label(facts);
        let single = pv::single_case(p.mu);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(pv::count_text(p.mu))
                    .font(look::bold(ui.ctx(), 28.0))
                    .color(pal.text),
            );
            ui.label(RichText::new(label.to_lowercase()).color(pal.dim));
        });
        // the average's interval and the single case's range on one count bar
        let reach = single.map_or(p.high, |r| r.1 as f64).max(p.high);
        let top = nice_top(reach);
        let width = ui.available_width().min(620.0);
        let (outer, _) = ui.allocate_exact_size(egui::vec2(width, 62.0), egui::Sense::hover());
        let painter = ui.painter_at(outer);
        let track = egui::Rect::from_min_max(
            egui::pos2(outer.left(), outer.top() + 6.0),
            egui::pos2(outer.right() - 200.0, outer.top() + 16.0),
        );
        let x = |v: f64| track.left() + (v / top).clamp(0.0, 1.0) as f32 * track.width();
        painter.rect_filled(
            track,
            egui::Rounding::same(4.0),
            look::mix(pal.dim, pal.canvas, 20),
        );
        if let Some((lo, hi)) = single {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(x(lo as f64), track.top() - 3.0),
                    egui::pos2(
                        x(hi as f64 + 1.0).max(x(lo as f64) + 2.0),
                        track.bottom() + 3.0,
                    ),
                ),
                egui::Rounding::same(4.0),
                look::mix(pal.dim, pal.canvas, 45),
            );
        }
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x(p.low), track.top()),
                egui::pos2(x(p.high).max(x(p.low) + 2.0), track.bottom()),
            ),
            egui::Rounding::same(4.0),
            look::mix(pal.accent, pal.canvas, 45),
        );
        painter.circle_filled(egui::pos2(x(p.mu), track.center().y), 5.0, pal.accent);
        for (v, align) in [
            (0.0, egui::Align2::LEFT_TOP),
            (top / 2.0, egui::Align2::CENTER_TOP),
            (top, egui::Align2::RIGHT_TOP),
        ] {
            painter.text(
                egui::pos2(x(v), track.bottom() + 6.0),
                align,
                pv::count_text(v),
                egui::FontId::proportional(10.0),
                pal.dim,
            );
        }
        painter.text(
            egui::pos2(outer.right(), track.center().y - 8.0),
            egui::Align2::RIGHT_CENTER,
            format!(
                "average: {} to {}",
                pv::count_text(p.low),
                pv::count_text(p.high)
            ),
            egui::FontId::proportional(12.0),
            pal.text,
        );
        if let Some(r) = single {
            painter.text(
                egui::pos2(outer.right(), track.center().y + 8.0),
                egui::Align2::RIGHT_CENTER,
                format!("one case: {} to {}", r.0, r.1),
                egui::FontId::proportional(12.0),
                pal.dim,
            );
        }
        let text = format!(
            "{}: {} (95% interval of the average {} to {}{})",
            label,
            pv::count_text(p.mu),
            pv::count_text(p.low),
            pv::count_text(p.high),
            single.map_or(String::new(), |r| format!(
                "; a single case {} to {}, if the counts spread as a Poisson model says",
                r.0, r.1
            ))
        );
        copy = Some((text, "Copy prediction"));
    }
    for n in pv::count_notes(facts, &c.values) {
        note(ui, pal, &n);
    }
    copy
}
