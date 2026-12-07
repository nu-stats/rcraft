//! P8.7.1: a linear model's summary in Results with links. The coefficient
//! table R printed is drawn with each term's name, estimate, standard error,
//! t and stars as links, and its 95% interval beside them; a term whose
//! interval reaches zero (a null finding at the 5% level) is drawn faded.
//! R², adjusted R², the residual standard error and the F test sit under it
//! as tiles. Each link opens a card ([`rcraft_engine::explain`]) that reads
//! the number for this model in plain words. R's printed text stays in the
//! log and the script, and Copy and Save as CSV take R's own cells.

use eframe::egui::{self, RichText};
use rcraft_engine::explain::{self, Card, LmFacts, Measure, TermFacts, Topic};
use rcraft_engine::ResultTable;

use crate::look::{self, Palette};
use crate::result_table::{around, cut_cell, decimals, header, SHOWN_ROWS};

/// Where the open card is kept between frames.
fn card_id() -> egui::Id {
    egui::Id::new("rcraft-explain-card")
}

/// Opens `card` over the window.
fn open(ctx: &egui::Context, card: Card) {
    ctx.data_mut(|d| d.insert_temp(card_id(), Some(card)));
}

/// The lines R prints under the coefficients that the tiles show instead.
fn is_fit_line(line: &str) -> bool {
    let line = line.trim_start();
    [
        "Residual standard error:",
        "Multiple R-squared:",
        "F-statistic:",
    ]
    .iter()
    .any(|start| line.starts_with(start))
}

/// R's text under the table without the lines the tiles stand for.
fn below_without_fit(below: &str) -> String {
    below
        .lines()
        .filter(|l| !is_fit_line(l))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A number for the grid: ASCII minus, like R's cells beside it.
fn grid_num(x: f64, places: usize) -> String {
    explain::num(x, places).replace('−', "-")
}

/// Text that opens a card on a click.
fn hot(ui: &mut egui::Ui, text: RichText, hover: &str) -> egui::Response {
    let r = ui
        .add(
            egui::Label::new(text)
                .sense(egui::Sense::click())
                .wrap_mode(egui::TextWrapMode::Extend),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hover);
    if r.hovered() {
        let rect = r.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            egui::Stroke::new(1.0_f32, ui.visuals().hyperlink_color),
        );
    }
    r
}

/// A cell aligned to the right.
fn right<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add)
        .inner
}

/// Draws a linear model's summary with its links. `salt` tells this table's
/// widgets from other tables'.
pub fn show(
    ui: &mut egui::Ui,
    pal: &Palette,
    table: &ResultTable,
    facts: &LmFacts,
    salt: impl std::hash::Hash,
) {
    let id = ui.make_persistent_id(("model-table", salt));
    let places = decimals(ui.ctx());
    around(ui, pal, &table.above, places);
    header(ui, pal, table, id);
    let mut topic: Option<Topic> = None;
    let faded = look::mix(pal.text, pal.canvas, 45);
    let faded_link = look::mix(pal.link, pal.canvas, 45);
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new(id.with("grid"))
                .striped(true)
                .spacing([16.0, 3.0])
                .show(ui, |ui| {
                    let head = |ui: &mut egui::Ui, text: &str, at_right: bool| {
                        let rich = RichText::new(text).strong().color(pal.text);
                        if at_right {
                            right(ui, |ui| ui.label(rich));
                        } else {
                            ui.label(rich);
                        }
                    };
                    head(ui, "Term", false);
                    for name in ["Estimate", "Std. Error", "t value", "95% interval"] {
                        head(ui, name, true);
                    }
                    head(ui, "", false);
                    ui.end_row();
                    for (name, cells) in table.rows.iter().take(SHOWN_ROWS) {
                        let Some(t) = facts.term(name) else {
                            // a coefficient R left out: its NAs, as R printed them
                            ui.label(RichText::new(name).monospace().color(pal.dim));
                            for i in 0..3 {
                                let cell = cells.get(i).map_or("", String::as_str);
                                right(ui, |ui| {
                                    ui.label(RichText::new(cell).monospace().color(pal.dim))
                                });
                            }
                            ui.label("");
                            ui.label("");
                            ui.end_row();
                            continue;
                        };
                        let null = !t.is_intercept() && t.is_null();
                        let (ink, link) = if null {
                            (faded, faded_link)
                        } else {
                            (pal.text, pal.link)
                        };
                        if term_name(ui, t, link, faded).clicked() {
                            topic = Some(Topic::Term(t.name.clone()));
                        }
                        for i in 0..3 {
                            let cell = cells.get(i).map_or("", String::as_str);
                            let shown = cut_cell(cell, places);
                            let clicked = right(ui, |ui| {
                                hot(
                                    ui,
                                    RichText::new(shown.as_ref()).monospace().color(ink),
                                    "What this number means in this model",
                                )
                                .clicked()
                            });
                            if clicked {
                                topic = Some(Topic::Term(t.name.clone()));
                            }
                        }
                        right(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} to {}",
                                    grid_num(t.low, places),
                                    grid_num(t.high, places)
                                ))
                                .monospace()
                                .color(ink),
                            )
                        });
                        let star = cells.get(4).map_or("", |s| s.trim());
                        if star.is_empty() {
                            ui.label("");
                        } else if hot(
                            ui,
                            RichText::new(star).monospace().color(link),
                            "The exact p",
                        )
                        .clicked()
                        {
                            topic = Some(Topic::Stars(t.name.clone()));
                        }
                        ui.end_row();
                    }
                });
        });
    ui.label(
        RichText::new(
            "Click a name or number for what it means here · click a star for the exact p · \
             faded: a null finding at the 5% level",
        )
        .small()
        .color(pal.dim),
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for m in Measure::ALL {
            if let Some(v) = m.value(facts) {
                if tile(ui, pal, m.name(), &explain::num(v, places)).clicked() {
                    topic = Some(Topic::Measure(m));
                }
            }
        }
    });
    ui.add_space(4.0);
    around(ui, pal, &below_without_fit(&table.below), places);
    if let Some(topic) = topic {
        if let Some(card) = explain::card(facts, &topic, places) {
            open(ui.ctx(), card);
        }
    }
}

/// A term's name: its label when it has one (with R's name beside it, small),
/// as a link.
fn term_name(
    ui: &mut egui::Ui,
    t: &TermFacts,
    link: egui::Color32,
    dim: egui::Color32,
) -> egui::Response {
    ui.horizontal(|ui| {
        let words = if t.is_intercept() {
            "Intercept"
        } else if t.label.is_empty() {
            t.name.as_str()
        } else {
            t.label.as_str()
        };
        let mut rich = RichText::new(words).color(link);
        if t.label.is_empty() && !t.is_intercept() {
            rich = rich.monospace();
        }
        let r = hot(ui, rich, "What this term means in this model");
        if !t.label.is_empty() {
            ui.label(RichText::new(&t.name).monospace().small().color(dim));
        }
        r
    })
    .inner
}

/// A fit measure's tile: its name as a link over its value.
fn tile(ui: &mut egui::Ui, pal: &Palette, name: &str, value: &str) -> egui::Response {
    let frame = egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(18.0, 7.0))
        .show(ui, |ui| {
            ui.set_width(104.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(name).color(pal.link));
                ui.label(RichText::new(value).strong().size(17.0).color(pal.text));
            });
        });
    let r = ui
        .interact(
            frame.response.rect,
            ui.id().with(("tile", name)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("What this measure means in this model");
    if r.hovered() {
        ui.painter().rect_stroke(
            frame.response.rect,
            egui::Rounding::same(10.0),
            egui::Stroke::new(1.0_f32, pal.link),
        );
    }
    r
}

/// Draws the open card, if there is one, over the window. Esc or the close
/// button shuts it. Returns the manual page to open when Read more was clicked.
pub fn card_window(ctx: &egui::Context, pal: &Palette) -> Option<&'static str> {
    let card = ctx
        .data(|d| d.get_temp::<Option<Card>>(card_id()))
        .flatten()?;
    let mut manual = None;
    let mut open = true;
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let room = look::window_room(ctx);
    let width = 620.0_f32.min(room.x - 40.0).max(240.0);
    let height = (room.y - 160.0).max(160.0);
    egui::Window::new(look::window_title(ctx, &card.title))
        .id(egui::Id::new("rcraft-explain-window"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .min_width(width)
        .max_width(width)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&card.context).color(pal.dim));
                if let Some(badge) = &card.badge {
                    look::chip(ui, badge, pal.text, pal.field, None);
                }
            });
            egui::ScrollArea::vertical()
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| card_body(ui, pal, &card, &mut manual, &mut close));
        });
    if !open || close {
        ctx.data_mut(|d| d.insert_temp::<Option<Card>>(card_id(), None));
    }
    manual
}

fn card_body(
    ui: &mut egui::Ui,
    pal: &Palette,
    card: &Card,
    manual: &mut Option<&'static str>,
    close: &mut bool,
) {
    if !card.readings.is_empty() {
        ui.add_space(6.0);
        egui::Grid::new("explain-readings")
            .num_columns(2)
            .spacing([18.0, 10.0])
            .min_col_width(110.0)
            .show(ui, |ui| {
                for r in &card.readings {
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&r.value).strong().color(pal.text))
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                        if !r.caption.is_empty() {
                            ui.label(RichText::new(&r.caption).small().color(pal.dim));
                        }
                    });
                    ui.add(egui::Label::new(RichText::new(&r.text).color(pal.text)).wrap());
                    ui.end_row();
                }
            });
    }
    for (heading, text) in &card.sections {
        ui.add_space(8.0);
        ui.label(RichText::new(heading).strong().color(pal.dim));
        ui.add(egui::Label::new(RichText::new(text).color(pal.text)).wrap());
    }
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Read more").color(pal.dim));
        if look::link(ui, format!("RCraft manual › {}", card.read_more.label)).clicked() {
            *manual = Some(card.read_more.slug);
            *close = true;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Elsewhere").color(pal.dim));
        if look::link(ui, card.elsewhere.label)
            .on_hover_text(format!(
                "Opens {} in your browser. RCraft sends nothing.",
                card.elsewhere.url
            ))
            .clicked()
        {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(card.elsewhere.url));
        }
    });
    if !card.sources.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("Sources").strong().color(pal.dim));
        for s in &card.sources {
            ui.add(egui::Label::new(RichText::new(*s).small().color(pal.text)).wrap());
        }
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if ui.button("Copy citations").clicked() {
            ui.ctx().copy_text(card.citations());
        }
        ui.label(RichText::new("Esc closes").small().color(pal.dim));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fit_lines_go_to_the_tiles_and_the_rest_stays() {
        let below = "---\nSignif. codes:  0 '***' 0.001 '**' 0.01 '*' 0.05 '.' 0.1 ' ' 1\n\n\
                     Residual standard error: 2.561 on 28 degrees of freedom\n\
                     \x20 (2 observations deleted due to missingness)\n\
                     Multiple R-squared:  0.8369,\tAdjusted R-squared:  0.8194 \n\
                     F-statistic: 47.88 on 3 and 28 DF,  p-value: 3.768e-11\n";
        let kept = below_without_fit(below);
        assert!(kept.contains("Signif. codes"));
        assert!(kept.contains("deleted due to missingness"));
        assert!(!kept.contains("R-squared") && !kept.contains("F-statistic"));
        assert!(!kept.contains("Residual standard error"));
    }

    #[test]
    fn grid_numbers_use_rs_minus() {
        assert_eq!(grid_num(-4.8593, 2), "-4.86");
        assert_eq!(grid_num(0.0139, 2), "0.014");
    }
}
