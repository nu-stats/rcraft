//! P8.7.1: a linear model's summary in Results with links, drawn as in the
//! design pictures (idea 14). A "Linear model" line names the outcome, the
//! data and the rows used; under it each term's name, estimate, standard
//! error, t and 95% interval, with R's stars beside the standard error. Names
//! and stars are links, and the numbers open the same cards; a term whose
//! interval reaches zero (a null finding at the 5% level) is drawn faded.
//! R², adjusted R², the residual standard error and the F test sit under it
//! as tiles. Each link opens a card ([`rcraft_engine::explain`]) just above
//! what was clicked, which stays in view with a ring round it. R's printout
//! opens R's own table and text, with Copy and Save as CSV; Copy table takes
//! R's own cells.
//!
//! P8.7.2: under the tiles a "Model checks" line sums up the checks (fine,
//! worth a look, comes from the design); a click opens a strip of chips, one
//! per check with its test and number, and the assumptions table. A chip
//! opens its card, whose "You could" buttons, like the table's Try links,
//! hand a [`Step`] to the app ([`take_step`]).

use eframe::egui::{self, RichText};
use rcraft_engine::checks::{self, Check, CheckStatus};
use rcraft_engine::explain::{
    self, Card, LmFacts, Measure, Note, Picture, PictureKind, Step, TermFacts, Tone, Topic,
};
use rcraft_engine::ResultTable;

use crate::look::{self, Palette};
use crate::result_table::{copy_table, cut_cell_short, decimals, settle_copy, SHOWN_ROWS};

/// An open card, where it was opened from, and the pane it belongs to.
#[derive(Clone)]
struct Open {
    card: Card,
    /// What was clicked: the card sits just above it.
    anchor: egui::Rect,
    /// The Results pane's visible part.
    pane: egui::Rect,
    /// The frame it was opened in (a click that opens it does not close it).
    frame: u64,
}

/// Where the open card is kept between frames.
fn card_id() -> egui::Id {
    egui::Id::new("rcraft-explain-card")
}

fn area_id() -> egui::Id {
    egui::Id::new("rcraft-explain-card-area")
}

/// Opens `card` beside `anchor`.
fn open(ui: &egui::Ui, card: Card, anchor: egui::Rect) {
    let open = Open {
        card,
        anchor,
        pane: ui.clip_rect(),
        frame: ui.ctx().cumulative_pass_nr(),
    };
    ui.ctx().data_mut(|d| d.insert_temp(card_id(), Some(open)));
}

fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Open>>(card_id(), None));
}

/// Where a step asked for (a card's "You could" button, a Try link) waits
/// for the app.
fn step_id() -> egui::Id {
    egui::Id::new("rcraft-model-check-step")
}

pub(crate) fn request(ctx: &egui::Context, step: Step) {
    ctx.data_mut(|d| d.insert_temp(step_id(), Some(step)));
}

/// The step asked for since the last call, if any: R to run, or a dialog to
/// open.
pub fn take_step(ctx: &egui::Context) -> Option<Step> {
    ctx.data_mut(|d| d.remove_temp::<Option<Step>>(step_id()))
        .flatten()
}

/// A status's color: green when fine, the accent when worth a look, dim
/// when it comes from the design.
fn status_color(pal: &Palette, status: CheckStatus) -> egui::Color32 {
    match status {
        CheckStatus::Fine => GOOD,
        CheckStatus::Look => pal.accent,
        CheckStatus::Design => pal.dim,
    }
}

/// A dot in `color`, the height of a line of text.
fn dot(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

/// The "Model checks" line and, when opened, the chips and the assumptions
/// table (P8.7.2).
fn checks_section(
    ui: &mut egui::Ui,
    pal: &Palette,
    facts: &LmFacts,
    id: egui::Id,
    clicked: &mut Option<(Topic, egui::Rect)>,
) {
    let Some(summary) = checks::summary(facts) else {
        // none on purpose (a weighted model): say why, so nothing seems lost
        if let Some(note) = checks::skipped_note(facts) {
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                dot(ui, pal.dim);
                ui.label(
                    RichText::new("Model checks")
                        .font(look::bold(ui.ctx(), 15.0))
                        .color(pal.text),
                );
                ui.label(RichText::new(note).color(pal.dim));
            });
        }
        return;
    };
    let open_id = id.with("checks-open");
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let worst = if facts.checks.iter().any(|c| c.status == CheckStatus::Look) {
        CheckStatus::Look
    } else if facts.checks.iter().any(|c| c.status == CheckStatus::Design) {
        CheckStatus::Design
    } else {
        CheckStatus::Fine
    };
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        dot(ui, status_color(pal, worst));
        ui.label(
            RichText::new("Model checks")
                .font(look::bold(ui.ctx(), 15.0))
                .color(pal.text),
        );
        let words = format!("{summary} {}", if open { "‹" } else { "›" });
        let hover = if open {
            "Hide the checks"
        } else {
            "Open the full checks: each test, its number, and the assumptions table"
        };
        if hot(ui, RichText::new(words).color(pal.link), true, hover).clicked() {
            open = !open;
            ui.data_mut(|d| d.insert_temp(open_id, open));
        }
    });
    if !open {
        return;
    }
    ui.add_space(8.0);
    // wrapped at the visible pane's right (Results scrolls sideways, so its
    // own width is no guide)
    let room = ui.clip_rect().right() - ui.cursor().left() - 12.0;
    let per_row = ((room + CHIP_GAP) / (CHIP_WIDTH + 24.0 + CHIP_GAP)).floor();
    let per_row = if per_row.is_finite() && per_row >= 1.0 {
        (per_row as usize).min(facts.checks.len().max(1))
    } else {
        1
    };
    for row in facts.checks.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = CHIP_GAP;
            for c in row {
                let r = check_chip(ui, pal, c);
                if r.clicked() {
                    *clicked = Some((Topic::Check(c.kind), r.rect));
                }
            }
        });
        ui.add_space(4.0);
    }
    ui.add_space(2.0);
    ui.label(
        RichText::new(if facts.is_zeroinfl() {
            "Click a check for its numbers (the exact p, the zeros seen and expected), what it means here and, for a serious problem, what you could do"
        } else if facts.is_count() {
            "Click a check for its numbers (the exact p, the counts seen and expected, Cook's D), what it means here and, for a serious problem, what you could do"
        } else {
            "Click a check for its numbers (the exact p, the VIF, Cook's D), what it means here and, for a serious problem, what you could do"
        })
        .small()
        .color(pal.dim),
    );
    ui.add_space(10.0);
    assumptions_table(ui, pal, facts, id, clicked);
}

/// A chip's width inside its margins, and the gap between chips.
const CHIP_WIDTH: f32 = 212.0;
const CHIP_GAP: f32 = 10.0;

/// A check's chip: a dot in its status's color and its name, over its test
/// and number.
fn check_chip(ui: &mut egui::Ui, pal: &Palette, c: &Check) -> egui::Response {
    let frame = egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(12.0, 7.0))
        .show(ui, |ui| {
            ui.set_width(CHIP_WIDTH);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    dot(ui, status_color(pal, c.status));
                    ui.add(
                        egui::Label::new(
                            RichText::new(checks::name(c.kind))
                                .small()
                                .underline()
                                .color(pal.link),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{} · {}", checks::test(c.kind), checks::verdict(c)))
                            .small()
                            .color(pal.text),
                    )
                    .wrap_mode(egui::TextWrapMode::Extend),
                );
            });
        });
    ui.interact(
        frame.response.rect,
        ui.id().with(("check-chip", c.kind)),
        egui::Sense::click(),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .on_hover_text(format!("{}: {}", checks::name(c.kind), checks::finding(c)))
}

/// The assumptions table (P8.7k): for each assumption its check and result,
/// why it was flagged (a link to its card), what a failure does to the estimates and to the
/// p-values, and a Try link to the usual remedy.
fn assumptions_table(
    ui: &mut egui::Ui,
    pal: &Palette,
    facts: &LmFacts,
    id: egui::Id,
    clicked: &mut Option<(Topic, egui::Rect)>,
) {
    let rows = checks::assumptions(facts);
    if rows.is_empty() {
        return;
    }
    ui.label(
        RichText::new("Assumptions")
            .font(look::bold(ui.ctx(), 14.0))
            .color(pal.text),
    );
    ui.add_space(4.0);
    let cell = |ui: &mut egui::Ui, width: f32, text: RichText| {
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.add(egui::Label::new(text).wrap());
        });
    };
    const WIDTHS: [f32; 6] = [160.0, 135.0, 125.0, 115.0, 115.0, 155.0];
    egui::ScrollArea::horizontal()
        .id_salt(id.with("assumptions"))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new(id.with("assumptions-grid"))
                .striped(true)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    for (head, width) in [
                        "Assumption",
                        "Check and result",
                        "Why flagged",
                        "If it fails: the estimates",
                        "If it fails: the p-values",
                        "Try",
                    ]
                    .into_iter()
                    .zip(WIDTHS)
                    {
                        cell(
                            ui,
                            width,
                            RichText::new(head).small().strong().color(pal.dim),
                        );
                    }
                    ui.end_row();
                    for row in &rows {
                        ui.horizontal(|ui| {
                            ui.set_width(WIDTHS[0]);
                            ui.spacing_mut().item_spacing.x = 4.0;
                            dot(ui, status_color(pal, row.status));
                            match row.kind {
                                Some(kind) => {
                                    let r = hot(
                                        ui,
                                        RichText::new(row.name).color(pal.link),
                                        true,
                                        "What this check means in this model",
                                    );
                                    if r.clicked() {
                                        *clicked = Some((Topic::Check(kind), r.rect));
                                    }
                                }
                                None => {
                                    ui.label(RichText::new(row.name).color(pal.text));
                                }
                            }
                        });
                        cell(ui, WIDTHS[1], RichText::new(&row.result).color(pal.text));
                        // why it was flagged, a link to the card with the
                        // test's numbers, its picture and what they show
                        ui.vertical(|ui| {
                            ui.set_width(WIDTHS[2]);
                            match row.kind {
                                Some(kind) => {
                                    let r = ui
                                        .add(
                                            egui::Label::new(
                                                RichText::new(&row.why).color(pal.link),
                                            )
                                            .wrap()
                                            .sense(egui::Sense::click()),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(
                                            "The test's results, its picture and what they show",
                                        );
                                    if r.clicked() {
                                        *clicked = Some((Topic::Check(kind), r.rect));
                                    }
                                }
                                None => {
                                    ui.add(
                                        egui::Label::new(RichText::new(&row.why).color(pal.text))
                                            .wrap(),
                                    );
                                }
                            }
                        });
                        cell(ui, WIDTHS[3], RichText::new(row.estimates).color(pal.text));
                        cell(ui, WIDTHS[4], RichText::new(row.p_values).color(pal.text));
                        ui.vertical(|ui| {
                            ui.set_width(WIDTHS[5]);
                            match &row.try_it {
                                Some(remedy) => {
                                    let r = hot(
                                        ui,
                                        RichText::new(&remedy.label).color(pal.link),
                                        true,
                                        &remedy.hover,
                                    );
                                    if r.clicked() {
                                        request(ui.ctx(), remedy.step.clone());
                                    }
                                }
                                None => {
                                    ui.label(RichText::new("—").color(pal.dim));
                                }
                            }
                        });
                        ui.end_row();
                    }
                });
        });
}

/// The green of a note that says all is well.
pub(crate) const GOOD: egui::Color32 = egui::Color32::from_rgb(106, 160, 90);

/// A number for the grid: `places` decimals, ASCII minus, like R's cells.
fn grid_num(x: f64, places: usize) -> String {
    explain::fixed(x, places).replace('−', "-")
}

/// Text that opens a card on a click; `underline` draws it as a link at rest.
pub(crate) fn hot(
    ui: &mut egui::Ui,
    text: RichText,
    underline: bool,
    hover: &str,
) -> egui::Response {
    let text = if underline { text.underline() } else { text };
    let r = ui
        .add(
            egui::Label::new(text)
                .sense(egui::Sense::click())
                .wrap_mode(egui::TextWrapMode::Extend),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hover);
    if r.hovered() && !underline {
        let rect = r.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            egui::Stroke::new(1.0_f32, ui.visuals().hyperlink_color),
        );
    }
    r
}

/// A grid cell exactly `width` wide, its content starting `lead` points in.
fn block<R>(ui: &mut egui::Ui, width: f32, lead: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 22.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(lead.clamp(0.0, width));
            add(ui)
        },
    )
    .inner
}

/// A cell aligned to the right.
pub(crate) fn right<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add)
        .inner
}

/// "Outcome: Miles per gallon (mpg) · cars · all 32 observations".
fn outcome_line(f: &LmFacts) -> String {
    let mut parts = Vec::new();
    if f.response_label.is_empty() {
        parts.push(format!("Outcome: {}", f.response));
    } else {
        parts.push(format!("Outcome: {} ({})", f.response_label, f.response));
    }
    if f.is_logistic() && !f.yes.is_empty() {
        parts.push(format!("the chance that {} is {}", f.response, f.yes));
    }
    if f.is_count() && !f.offset.is_empty() {
        parts.push(format!("offset {}", f.offset));
    }
    if !f.data.is_empty() {
        parts.push(f.data.clone());
    }
    let whole = |x: f64| format!("{x:.0}");
    match (f.n, f.rows) {
        (Some(n), Some(rows)) if (rows - n).abs() < 0.5 => {
            parts.push(format!("all {} observations", whole(n)));
        }
        (Some(n), Some(rows)) => {
            parts.push(format!("{} of {} observations", whole(n), whole(rows)))
        }
        (Some(n), None) => parts.push(format!("{} observations", whole(n))),
        _ => {}
    }
    parts.join(" · ")
}

/// Draws a linear model's summary with its links. `salt` tells this table's
/// widgets from other tables'.
pub fn show(
    ui: &mut egui::Ui,
    pal: &Palette,
    table: &ResultTable,
    facts: &LmFacts,
    salt: impl std::hash::Hash + Copy,
) {
    let id = ui.make_persistent_id(("model-table", salt));
    let places = decimals(ui.ctx());
    let printout_id = id.with("printout");
    let mut printout = ui
        .data(|d| d.get_temp::<bool>(printout_id))
        .unwrap_or(false);
    let mut clicked: Option<(Topic, egui::Rect)> = None;

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(if facts.is_logistic() {
                "Logistic model"
            } else if facts.is_zero_part() {
                "Zero-inflated model, zero part"
            } else if facts.is_zinb() {
                "Zero-inflated negative binomial model, count part"
            } else if facts.is_zeroinfl() {
                "Zero-inflated Poisson model, count part"
            } else if facts.is_negbin() {
                "Negative binomial model"
            } else if facts.is_poisson() {
                "Poisson model"
            } else {
                "Linear model"
            })
            .font(look::bold(ui.ctx(), 17.0))
            .color(pal.text),
        );
        ui.add_space(6.0);
        ui.label(RichText::new(outcome_line(facts)).size(13.0).color(pal.dim));
        // at the right of the visible pane (Results scrolls sideways, so its
        // own width is no guide)
        let room = ui.clip_rect().right() - ui.cursor().left() - 290.0;
        ui.add_space(room.max(16.0));
        let words = if printout {
            "Hide R's printout"
        } else {
            "R's printout ›"
        };
        if hot(
            ui,
            RichText::new(words).color(pal.link),
            true,
            "R's own table and text",
        )
        .clicked()
        {
            printout = !printout;
            ui.data_mut(|d| d.insert_temp(printout_id, printout));
        }
        ui.add_space(6.0);
        if ui
            .button("Copy table")
            .on_hover_text("Copy R's table; it pastes as cells into a spreadsheet or a document")
            .clicked()
        {
            copy_table(ui, table, id.with("copied"));
        }
        settle_copy(ui, table, id.with("copied"));
        if let Some(note) = ui.data(|d| d.get_temp::<String>(id.with("copied"))) {
            ui.label(RichText::new(note).small().color(pal.dim));
        }
    });
    ui.add_space(8.0);

    let faded = look::mix(pal.text, pal.canvas, 45);
    let faded_link = look::mix(pal.link, pal.canvas, 45);
    let cell = |cells: &[String], i: usize| {
        cut_cell_short(cells.get(i).map_or("", String::as_str), places).to_string()
    };
    // a logistic or Poisson model reads its coefficients as ratios (P8.7o)
    let poisson = facts.is_count();
    let logistic = facts.is_logistic() || poisson || facts.is_zero_part();
    // the columns after R's three: for a logistic model the odds ratio, and
    // the 95% interval of the odds ratio; for a linear one the interval
    let titles: &[&str] = if poisson {
        &["Log rate", "SE", "z", "Rate ratio", "95% CI"]
    } else if logistic {
        &["Log odds", "SE", "z", "Odds ratio", "95% CI"]
    } else {
        &["Coefficient", "SE", "t", "95% CI"]
    };
    let ncols = titles.len();
    let computed = |t: &TermFacts| -> Vec<String> {
        if logistic {
            // the intercept raised to e is odds (or an expected count), not a ratio: its card reads it
            if t.is_intercept() {
                return vec![String::new(), String::new()];
            }
            match t.odds_ratio() {
                // two significant digits for a small ratio, so 0.00031 is not 0.00
                Some((r, lo, hi)) => {
                    let g = |x: f64| {
                        let s = if poisson {
                            rcraft_engine::poisson::ratio(x, places)
                        } else {
                            explain::num(x, places)
                        };
                        s.replace('−', "-")
                    };
                    vec![g(r), format!("{} to {}", g(lo), g(hi))]
                }
                None => vec![String::new(), String::new()],
            }
        } else {
            vec![format!(
                "{} to {}",
                grid_num(t.low, places),
                grid_num(t.high, places)
            )]
        }
    };
    let stars_of = |cells: &[String]| cells.get(4).map_or(String::new(), |s| s.trim().to_string());
    // Each column is a block of fixed width: its title centered at the top,
    // its numbers right-aligned (decimal points under each other) in a block
    // centered under the title. The numbers are monospaced, so their widths
    // come from their characters.
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.fonts(|f| f.glyph_width(&mono, '0')).max(1.0);
    let len = |s: &str| s.chars().count();
    let mut chars = vec![0usize; ncols];
    let mut star_chars = 0usize;
    for (name, cells) in table.rows.iter().take(SHOWN_ROWS) {
        let shown: Vec<String> = match facts.term(name) {
            Some(t) => {
                let mut shown = vec![cell(cells, 0), cell(cells, 1), cell(cells, 2)];
                shown.extend(computed(t));
                shown
            }
            None => (0..3).map(|j| cell(cells, j)).collect(),
        };
        for (most, text) in chars.iter_mut().zip(&shown) {
            *most = (*most).max(len(text));
        }
        star_chars = star_chars.max(len(&stars_of(cells)));
    }
    let small = egui::TextStyle::Small.resolve(ui.style());
    let title_widths: Vec<f32> = titles
        .iter()
        .map(|t| {
            ui.fonts(|f| {
                f.layout_no_wrap((*t).to_string(), small.clone(), pal.dim)
                    .size()
                    .x
            })
        })
        .collect();
    // the numbers' block in each column (the stars after the SE), and the
    // column's width
    let body: Vec<f32> = chars
        .iter()
        .enumerate()
        .map(|(j, c)| glyph * (c + if j == 1 { star_chars } else { 0 }) as f32)
        .collect();
    let widths: Vec<f32> = body
        .iter()
        .zip(&title_widths)
        .map(|(b, t)| b.max(*t).max(64.0))
        .collect();
    let width = |j: usize| widths.get(j).copied().unwrap_or(64.0);
    let body_of = |j: usize| body.get(j).copied().unwrap_or(0.0);
    let room_of = |j: usize| chars.get(j).copied().unwrap_or(0);
    // where a number of `n` characters starts in column `j` (`room`: the
    // characters the block keeps for the numbers, without the stars)
    let lead = |j: usize, room: usize, n: usize| {
        (width(j) - body_of(j)) / 2.0 + glyph * room.saturating_sub(n) as f32
    };
    let what = if logistic {
        "What this number means, with this model's numbers"
    } else {
        "What this number means in this model"
    };
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new(id.with("grid"))
                .striped(true)
                .spacing([30.0, 10.0])
                .min_row_height(22.0)
                .show(ui, |ui| {
                    ui.label("");
                    for (j, title) in titles.iter().enumerate() {
                        let w = title_widths.get(j).copied().unwrap_or(0.0);
                        block(ui, width(j), (width(j) - w) / 2.0, |ui| {
                            ui.label(RichText::new(*title).small().strong().color(pal.dim))
                        });
                    }
                    ui.end_row();
                    for (name, cells) in table.rows.iter().take(SHOWN_ROWS) {
                        let Some(t) = facts.term(name) else {
                            // a coefficient R left out: its NAs, as R printed them,
                            // and its name opens the card that says why (N3)
                            if facts.aliased.contains(name) {
                                let r = hot(
                                    ui,
                                    RichText::new(name).monospace().color(faded_link),
                                    true,
                                    "Why it is NA",
                                );
                                if r.clicked() {
                                    clicked = Some((Topic::Term(name.clone()), r.rect));
                                }
                            } else {
                                ui.label(RichText::new(name).monospace().color(pal.dim));
                            }
                            for j in 0..3 {
                                let text = cell(cells, j);
                                block(ui, width(j), lead(j, room_of(j), len(&text)), |ui| {
                                    ui.label(RichText::new(text).monospace().color(pal.dim))
                                });
                            }
                            for _ in 3..ncols {
                                ui.label("");
                            }
                            ui.end_row();
                            continue;
                        };
                        let null = !t.is_intercept() && t.is_null();
                        let (ink, link) = if null {
                            (faded, faded_link)
                        } else {
                            (pal.text, pal.link)
                        };
                        let r = term_name(ui, t, link, faded);
                        if r.clicked() {
                            clicked = Some((Topic::Term(t.name.clone()), r.rect));
                        }
                        let number = |ui: &mut egui::Ui, text: &str| {
                            hot(ui, RichText::new(text).monospace().color(ink), false, what)
                        };
                        let estimate = cell(cells, 0);
                        let r = block(ui, width(0), lead(0, room_of(0), len(&estimate)), |ui| {
                            number(ui, &estimate)
                        });
                        if r.clicked() {
                            clicked = Some((Topic::Term(t.name.clone()), r.rect));
                        }
                        // the standard error, with R's stars after it as a link
                        let se = cell(cells, 1);
                        block(ui, width(1), lead(1, room_of(1), len(&se)), |ui| {
                            let r = number(ui, &se);
                            if r.clicked() {
                                clicked = Some((Topic::Term(t.name.clone()), r.rect));
                            }
                            let star = stars_of(cells);
                            if !star.is_empty() {
                                let r = hot(
                                    ui,
                                    RichText::new(star).monospace().color(link),
                                    true,
                                    "The exact p",
                                );
                                if r.clicked() {
                                    clicked = Some((Topic::Stars(t.name.clone()), r.rect));
                                }
                            }
                        });
                        let stat = cell(cells, 2);
                        let r = block(ui, width(2), lead(2, room_of(2), len(&stat)), |ui| {
                            number(ui, &stat)
                        });
                        if r.clicked() {
                            clicked = Some((Topic::Term(t.name.clone()), r.rect));
                        }
                        for (k, text) in computed(t).iter().enumerate() {
                            let j = k + 3;
                            let r = block(ui, width(j), lead(j, room_of(j), len(text)), |ui| {
                                number(ui, text)
                            });
                            if r.clicked() {
                                clicked = Some((Topic::Term(t.name.clone()), r.rect));
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    if table.rows.len() > SHOWN_ROWS {
        ui.label(
            RichText::new(format!(
                "First {SHOWN_ROWS} of {} terms shown; Copy table takes them all.",
                table.rows.len()
            ))
            .small()
            .italics()
            .color(pal.dim),
        );
    }
    ui.add_space(2.0);
    ui.label(
        RichText::new(if poisson {
            "Click a star for the exact p · faded: a null finding at the 5% level · rate ratios and their 95% intervals (Wald) are the log rates raised to e"
        } else if logistic {
            "Click a star for the exact p · faded: a null finding at the 5% level · odds ratios and their 95% intervals (Wald) are the log odds raised to e"
        } else {
            "Click a star for the exact p · faded: a null finding at the 5% level"
        })
        .small()
            .color(pal.dim),
    );
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for &m in Measure::of(facts) {
            if let Some(v) = m.shown(facts, places) {
                let r = tile(ui, pal, m.name(), &v, id);
                if r.clicked() {
                    clicked = Some((Topic::Measure(m), r.rect));
                }
            }
        }
    });
    checks_section(ui, pal, facts, id, &mut clicked);
    crate::model_shelf::section(ui, pal, facts, id);
    if printout {
        ui.add_space(10.0);
        egui::Frame::none()
            .stroke(egui::Stroke::new(1.0_f32, pal.field))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                crate::result_table::show(ui, pal, table, ("printout", salt));
            });
    }
    ui.add_space(6.0);
    if let Some((topic, anchor)) = clicked {
        if let Some(card) = explain::card(facts, &topic, places) {
            open(ui, card, anchor);
        }
    }
}

/// A term's name as a link: its label when it has one, with R's name beside
/// it, small. Returns the link's response.
fn term_name(
    ui: &mut egui::Ui,
    t: &TermFacts,
    link: egui::Color32,
    dim: egui::Color32,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let rich = if t.label.is_empty() {
            let rich = RichText::new(&t.name).color(link);
            if t.is_intercept() {
                rich
            } else {
                rich.monospace()
            }
        } else {
            RichText::new(&t.label).color(link)
        };
        let r = hot(ui, rich, true, "What this term means in this model");
        if !t.label.is_empty() {
            ui.label(RichText::new(&t.name).monospace().small().color(dim));
        }
        r
    })
    .inner
}

/// A fit measure's tile: its name as a link over its value.
fn tile(
    ui: &mut egui::Ui,
    pal: &Palette,
    name: &str,
    value: &str,
    salt: egui::Id,
) -> egui::Response {
    let frame = egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(104.0);
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(name).small().underline().color(pal.link));
                ui.label(
                    RichText::new(value)
                        .font(look::bold(ui.ctx(), 19.0))
                        .color(pal.text),
                );
            });
        });
    ui.interact(
        frame.response.rect,
        salt.with(("tile", name)),
        egui::Sense::click(),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .on_hover_text("What this measure means in this model")
}

/// Where the card goes: just above what was clicked when it fits there, else
/// just below, else at the top; across, near the click, inside the pane.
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

/// Draws the open card, if there is one, by what was clicked. Esc, or a click
/// outside it, shuts it. Returns the manual page to open when Read more was
/// clicked.
pub fn card_window(ctx: &egui::Context, pal: &Palette) -> Option<&'static str> {
    let open = ctx
        .data(|d| d.get_temp::<Option<Open>>(card_id()))
        .flatten()?;
    let screen = ctx.screen_rect();
    let width = (open.pane.width() - 60.0)
        .clamp(300.0, 700.0)
        .min(screen.width() - 24.0);
    let last = ctx.memory(|m| m.area_rect(area_id()));
    let height = last.map_or(440.0, |r| r.height());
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
                    title_line(ui, pal, &open.card);
                    // a tall card (a check's, with its picture) scrolls
                    // inside the window; the area's room is last frame's
                    // size, so the scroll area may grow past it to the
                    // screen's
                    let tallest = (screen.height() - 110.0).max(200.0);
                    egui::ScrollArea::vertical()
                        .id_salt("explain-card-body")
                        .max_height(tallest)
                        .min_scrolled_height(tallest)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            card_body(ui, pal, &open.card, &mut manual, &mut shut);
                        });
                });
        });
    let card_rect = shown.response.rect;
    // a ring round what was clicked, which stays in view, unless a tall card
    // covers it
    if !card_rect.intersects(open.anchor.expand(4.0)) {
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("rcraft-explain-ring"),
        ))
        .rect_stroke(
            open.anchor.expand(4.0),
            egui::Rounding::same(7.0),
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
    // a click that opened this card, or another, this frame does not close it
    if open.frame != ctx.cumulative_pass_nr() && outside && (pressed || scrolled) {
        shut = true;
    }
    if shut {
        close(ctx);
    }
    manual
}

/// The card's title, what it is about, and its pill at the right.
fn title_line(ui: &mut egui::Ui, pal: &Palette, card: &Card) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(&card.title)
                .font(look::bold(ui.ctx(), 20.0))
                .color(pal.text),
        );
        ui.add_space(4.0);
        ui.label(RichText::new(&card.context).color(pal.dim));
        if let Some(badge) = &card.badge {
            right(ui, |ui| {
                look::chip(ui, badge, pal.text, pal.field, Some(pal.dim))
            });
        }
    });
    ui.add_space(8.0);
}

/// A note: a dot in its tone, then its lead in bold and its text.
pub(crate) fn note(ui: &mut egui::Ui, pal: &Palette, n: &Note) {
    let dot = match n.tone {
        Tone::Good => GOOD,
        Tone::Warn => pal.accent,
        Tone::Plain => pal.dim,
    };
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 16.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(egui::pos2(rect.center().x, rect.top() + 9.0), 3.5, dot);
        let body = egui::TextStyle::Body.resolve(ui.style());
        let mut job = egui::text::LayoutJob::default();
        if !n.lead.is_empty() {
            job.append(
                &n.lead,
                0.0,
                egui::TextFormat::simple(look::bold(ui.ctx(), body.size), pal.text),
            );
        }
        job.append(
            &n.text,
            if n.lead.is_empty() { 0.0 } else { 4.0 },
            egui::TextFormat::simple(body, pal.text),
        );
        ui.add(egui::Label::new(job).wrap());
    });
}

/// A number on a picture's axis, with as many decimals as its range needs.
pub(crate) fn tick(value: f64, span: f64) -> String {
    let places = if span >= 50.0 {
        0
    } else if span >= 5.0 {
        1
    } else if span >= 0.5 {
        2
    } else {
        3
    };
    let text = format!("{value:.places$}");
    if text
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        format!("{:.places$}", 0.0)
    } else {
        text.replace('-', "−")
    }
}

/// Round steps for an axis from `lo` to `hi`: about `want` of them, each 1,
/// 2 or 5 times a power of ten, at multiples of the step (0, 10, 20, 30 and
/// 1, 2, 3, 4, 5, never 12.5 or 0.1, 2.6, 5.2). Each comes with its text:
/// as many decimals as the step needs, and a plain "0".
pub(crate) fn round_ticks(lo: f64, hi: f64, want: f64) -> Vec<(f64, String)> {
    if !(lo.is_finite() && hi.is_finite() && hi > lo) {
        return Vec::new();
    }
    let step = rcraft_engine::logit_visuals::nice_step((hi - lo) / want.max(1.0));
    let places = if step >= 1.0 {
        0
    } else {
        (-step.log10()).ceil().clamp(0.0, 6.0) as usize
    };
    let first = (lo / step - 1e-9).ceil();
    let last = (hi / step + 1e-9).floor();
    let mut out = Vec::new();
    let mut k = first;
    while k <= last && out.len() < 12 {
        let v = k * step;
        let text = if v.abs() < step * 1e-6 {
            "0".to_string()
        } else {
            format!("{v:.places$}").replace('-', "−")
        };
        out.push((v, text));
        k += 1.0;
    }
    out
}

/// The top of a count axis and its step: the step is round (1, 2 or 5 times
/// a power of ten) and the top is a whole number of steps, four or so, that
/// holds `y`.
pub(crate) fn round_top(y: f64) -> (f64, f64) {
    if !(y.is_finite() && y > 0.0) {
        return (1.0, 0.25);
    }
    let step = rcraft_engine::logit_visuals::nice_step(y / 4.0);
    let n = (y / step - 1e-9).ceil().max(1.0);
    (n * step, step)
}

/// A check's picture (P8.7.2): its points or bars on a field, with its
/// level line, its dashed Q–Q line, its smooth curve, and the marked points
/// named. Drawn here from R's numbers; nothing is run again.
pub(crate) fn draw_picture(ui: &mut egui::Ui, pal: &Palette, pic: &Picture) {
    let width = ui.available_width().min(520.0);
    let (outer, _) = ui.allocate_exact_size(egui::vec2(width, 240.0), egui::Sense::hover());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, egui::Rounding::same(8.0), pal.field);
    let small = egui::FontId::proportional(11.0);
    let ink = pal.dim;
    let bars = pic.kind == PictureKind::Bars;
    let plot = egui::Rect::from_min_max(
        egui::pos2(outer.left() + 48.0, outer.top() + 34.0),
        egui::pos2(outer.right() - 14.0, outer.bottom() - 40.0),
    );
    // the ranges: every point, line and label, a little padded
    let xs = pic
        .points
        .iter()
        .chain(&pic.curve)
        .map(|p| p[0])
        .chain(pic.band.iter().map(|b| b[0]))
        .filter(|x| x.is_finite());
    let (mut x0, mut x1) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
        (a.min(x), b.max(x))
    });
    let ys = pic
        .points
        .iter()
        .chain(&pic.curve)
        .map(|p| p[1])
        .chain(pic.band.iter().flat_map(|b| [b[1], b[2]]))
        .chain(pic.level.as_ref().map(|l| l.0))
        .filter(|y| y.is_finite());
    let (mut y0, mut y1) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| {
        (a.min(y), b.max(y))
    });
    if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite()) {
        return;
    }
    if bars {
        x0 -= 0.6;
        x1 += 0.6;
        y0 = 0.0;
        // room over the tallest bar for the marked bars' names
        y1 += (y1 - y0).max(1e-9) * if pic.marked.is_empty() { 0.08 } else { 0.35 };
    } else {
        let pad = (x1 - x0).max(1e-9) * 0.05;
        x0 -= pad;
        x1 += pad;
        let pad = (y1 - y0).max(1e-9) * 0.08;
        y0 -= pad;
        y1 += pad;
    }
    if x1 - x0 <= 0.0 {
        x0 -= 1.0;
        x1 += 1.0;
    }
    if y1 - y0 <= 0.0 {
        y0 -= 1.0;
        y1 += 1.0;
    }
    let at = |x: f64, y: f64| {
        egui::pos2(
            plot.left() + ((x - x0) / (x1 - x0)) as f32 * plot.width(),
            plot.bottom() - ((y - y0) / (y1 - y0)) as f32 * plot.height(),
        )
    };
    let clip = painter.with_clip_rect(plot.expand(2.0));
    // the axes and their numbers
    let axis = egui::Stroke::new(1.0_f32, look::mix(ink, pal.field, 55));
    painter.line_segment([plot.left_bottom(), plot.right_bottom()], axis);
    painter.line_segment([plot.left_top(), plot.left_bottom()], axis);
    for y in [y0, (y0 + y1) / 2.0, y1] {
        painter.text(
            egui::pos2(plot.left() - 6.0, at(x0, y).y),
            egui::Align2::RIGHT_CENTER,
            tick(y, y1 - y0),
            small.clone(),
            ink,
        );
    }
    if pic.names.is_empty() {
        let (a, b) = if bars { (x0 + 0.6, x1 - 0.6) } else { (x0, x1) };
        for (x, align) in [
            (a, egui::Align2::LEFT_TOP),
            ((a + b) / 2.0, egui::Align2::CENTER_TOP),
            (b, egui::Align2::RIGHT_TOP),
        ] {
            let text = if bars {
                format!("{x:.0}")
            } else {
                tick(x, x1 - x0)
            };
            painter.text(
                egui::pos2(at(x, y0).x, plot.bottom() + 4.0),
                align,
                text,
                small.clone(),
                ink,
            );
        }
    } else {
        for (i, name) in pic.names.iter().enumerate() {
            painter.text(
                egui::pos2(at(i as f64 + 1.0, y0).x, plot.bottom() + 4.0),
                egui::Align2::CENTER_TOP,
                name,
                small.clone(),
                ink,
            );
        }
    }
    painter.text(
        egui::pos2(plot.center().x, outer.bottom() - 6.0),
        egui::Align2::CENTER_BOTTOM,
        &pic.x_label,
        small.clone(),
        ink,
    );
    painter.text(
        egui::pos2(outer.left() + 10.0, outer.top() + 7.0),
        egui::Align2::LEFT_TOP,
        &pic.y_label,
        small.clone(),
        ink,
    );
    // the level line (0, 4/n, a VIF of 5) and the dashed Q–Q line
    if let Some((y, label)) = &pic.level {
        let left = at(x0, *y);
        let right = at(x1, *y);
        clip.extend(egui::Shape::dashed_line(
            &[left, right],
            egui::Stroke::new(1.0_f32, ink),
            5.0,
            4.0,
        ));
        painter.text(
            egui::pos2(plot.right() - 2.0, left.y - 2.0),
            egui::Align2::RIGHT_BOTTOM,
            label,
            small.clone(),
            ink,
        );
    }
    if let Some((a, b)) = pic.line {
        clip.extend(egui::Shape::dashed_line(
            &[at(x0, a + b * x0), at(x1, a + b * x1)],
            egui::Stroke::new(1.2_f32, ink),
            6.0,
            4.0,
        ));
    }
    let plain = look::mix(pal.link, pal.field, 25);
    if bars {
        let slot = plot.width() / ((x1 - x0) as f32).max(1.0);
        let wide = (slot * 0.6).clamp(1.0, 34.0);
        for p in &pic.points {
            let top = at(p[0], p[1].max(0.0));
            let base = at(p[0], 0.0);
            clip.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(top.x - wide / 2.0, top.y),
                    egui::pos2(top.x + wide / 2.0, base.y),
                ),
                egui::Rounding::same(if wide > 6.0 { 2.0 } else { 0.0 }),
                plain,
            );
        }
        for (p, _) in &pic.marked {
            let top = at(p[0], p[1].max(0.0));
            let base = at(p[0], 0.0);
            clip.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(top.x - wide / 2.0, top.y),
                    egui::pos2(top.x + wide / 2.0, base.y),
                ),
                egui::Rounding::same(if wide > 6.0 { 2.0 } else { 0.0 }),
                pal.accent,
            );
        }
    } else {
        let r = if pic.points.len() > 400 { 1.6 } else { 2.6 };
        for p in &pic.points {
            clip.circle_filled(at(p[0], p[1]), r, plain);
        }
        for (p, _) in &pic.marked {
            clip.circle_filled(at(p[0], p[1]), r + 0.6, pal.accent);
        }
    }
    // the band round the curve, as strips between neighbouring settings
    for pair in pic.band.windows(2) {
        let [a, b] = pair else { continue };
        clip.add(egui::Shape::convex_polygon(
            vec![
                at(a[0], a[1]),
                at(b[0], b[1]),
                at(b[0], b[2]),
                at(a[0], a[2]),
            ],
            look::mix(pal.accent, pal.field, 28),
            egui::Stroke::NONE,
        ));
    }
    if pic.curve.len() >= 2 {
        let line: Vec<egui::Pos2> = pic.curve.iter().map(|p| at(p[0], p[1])).collect();
        clip.add(egui::Shape::line(
            line,
            egui::Stroke::new(2.0_f32, pal.accent),
        ));
    }
    // the marked points' names, each over its point, moved up clear of the
    // names already placed
    let mut placed: Vec<egui::Rect> = Vec::new();
    let mut marked: Vec<&([f64; 2], String)> = pic.marked.iter().collect();
    marked.sort_by(|a, b| b.0[1].total_cmp(&a.0[1]));
    for (p, name) in marked {
        let galley = painter.layout_no_wrap(name.clone(), small.clone(), pal.text);
        let size = galley.size() + egui::vec2(6.0, 2.0);
        let point = at(p[0], p[1]);
        let mut left =
            (point.x - size.x / 2.0).clamp(plot.left(), (plot.right() - size.x).max(plot.left()));
        let mut top = point.y - 4.0 - size.y;
        let mut tries = 0;
        while tries < 12
            && placed
                .iter()
                .any(|r| r.intersects(egui::Rect::from_min_size(egui::pos2(left, top), size)))
        {
            top -= size.y + 1.0;
            if top < outer.top() + 2.0 {
                top = point.y - 4.0 - size.y;
                left = (left + size.x * 0.6).min((plot.right() - size.x).max(plot.left()));
            }
            tries += 1;
        }
        let rect = egui::Rect::from_min_size(egui::pos2(left, top.max(outer.top() + 2.0)), size);
        painter.rect_filled(
            rect,
            egui::Rounding::same(3.0),
            look::mix(pal.field, pal.canvas, 50),
        );
        painter.galley(rect.min + egui::vec2(3.0, 1.0), galley, pal.text);
        placed.push(rect);
    }
}

/// A link that leaves the card, underlined at rest.
pub(crate) fn card_link(ui: &mut egui::Ui, pal: &Palette, text: &str) -> egui::Response {
    ui.add(
        egui::Label::new(RichText::new(text).underline().color(pal.link))
            .sense(egui::Sense::click()),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn card_body(
    ui: &mut egui::Ui,
    pal: &Palette,
    card: &Card,
    manual: &mut Option<&'static str>,
    shut: &mut bool,
) {
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.spacing_mut().interact_size.y = 16.0;
    // the answer first, in one bold line
    if !card.lead.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(&card.lead)
                    .font(look::bold(ui.ctx(), 16.0))
                    .color(pal.text),
            )
            .wrap(),
        );
        ui.add_space(8.0);
    }
    if !card.readings.is_empty() {
        egui::Grid::new("explain-readings")
            .num_columns(2)
            .spacing([22.0, 9.0])
            .min_col_width(104.0)
            .show(ui, |ui| {
                for (i, r) in card.readings.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let value = RichText::new(&r.value).monospace().strong().color(pal.text);
                        if i == 0 {
                            egui::Frame::none()
                                .fill(pal.field)
                                .rounding(egui::Rounding::same(4.0))
                                .inner_margin(egui::Margin::symmetric(4.0, 1.0))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(value)
                                            .wrap_mode(egui::TextWrapMode::Extend),
                                    )
                                });
                        } else {
                            ui.add(egui::Label::new(value).wrap_mode(egui::TextWrapMode::Extend));
                        }
                        if !r.caption.is_empty() {
                            ui.label(RichText::new(&r.caption).small().color(pal.dim));
                        }
                    });
                    ui.add(egui::Label::new(RichText::new(&r.text).color(pal.text)).wrap());
                    ui.end_row();
                }
            });
    }
    if let Some((heading, rows)) = &card.table {
        ui.label(RichText::new(heading).small().strong().color(pal.dim));
        ui.add_space(2.0);
        egui::Grid::new("explain-table")
            .num_columns(3)
            .spacing([26.0, 10.0])
            .show(ui, |ui| {
                for [name, stars, p] in rows {
                    ui.label(RichText::new(name).color(pal.text));
                    ui.label(RichText::new(stars).monospace().color(pal.text));
                    ui.label(RichText::new(p).color(pal.text));
                    ui.end_row();
                }
            });
    }
    if !card.raw.is_empty() {
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(&card.raw).small().color(pal.dim)).wrap());
    }
    if let Some(pic) = &card.picture {
        ui.add_space(8.0);
        draw_picture(ui, pal, pic);
    }
    if !card.notes.is_empty() {
        ui.add_space(8.0);
        for n in &card.notes {
            note(ui, pal, n);
        }
    }
    if !card.rocky.is_empty() {
        ui.add_space(10.0);
        rocky_box(ui, pal, &card.rocky);
    }
    if !card.actions.is_empty() {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("You could").strong().color(pal.dim));
            for a in &card.actions {
                if ui.button(&a.label).on_hover_text(&a.hover).clicked() {
                    request(ui.ctx(), a.step.clone());
                    *shut = true;
                }
            }
        });
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Read more").color(pal.dim));
        if card_link(
            ui,
            pal,
            &format!("RCraft manual › {}", card.read_more.label),
        )
        .clicked()
        {
            *manual = Some(card.read_more.slug);
            *shut = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Elsewhere").color(pal.dim));
        if card_link(ui, pal, card.elsewhere.label)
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
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button("Copy citations").clicked() {
            ui.ctx().copy_text(card.citations());
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Esc closes").small().color(pal.dim));
    });
}

/// "Let's ask Rocky": the card's numbers in a scene from the film, in
/// a box of its own under the card's notes.
pub(crate) fn rocky_box(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    egui::Frame::none()
        .fill(pal.field)
        .stroke(egui::Stroke::new(
            1.0_f32,
            look::mix(pal.accent, pal.canvas, 55),
        ))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(rcraft_engine::rocky::TITLE)
                    .font(look::bold(ui.ctx(), 14.0))
                    .color(pal.accent),
            );
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(text).color(pal.text)).wrap());
            ui.add_space(4.0);
            ui.label(
                RichText::new(rcraft_engine::rocky::FOOTER)
                    .small()
                    .italics()
                    .color(pal.dim),
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(t: Vec<(f64, String)>) -> Vec<String> {
        t.into_iter().map(|(_, s)| s).collect()
    }

    #[test]
    fn an_axis_takes_round_steps_and_writes_zero_plainly() {
        assert_eq!(
            words(round_ticks(0.056, 5.2, 4.0)),
            ["1", "2", "3", "4", "5"]
        );
        assert_eq!(
            words(round_ticks(0.0, 50.0, 4.0)),
            ["0", "10", "20", "30", "40", "50"]
        );
        assert_eq!(
            words(round_ticks(0.0, 0.8, 4.0)),
            ["0", "0.2", "0.4", "0.6", "0.8"]
        );
        assert_eq!(
            words(round_ticks(-2.0, 2.0, 4.0)),
            ["−2", "−1", "0", "1", "2"]
        );
        assert!(round_ticks(1.0, 1.0, 4.0).is_empty());
    }

    #[test]
    fn a_count_axis_tops_out_on_a_whole_number_of_round_steps() {
        assert_eq!(round_top(7.7), (8.0, 2.0));
        assert_eq!(round_top(46.0), (50.0, 10.0));
        assert_eq!(round_top(0.0), (1.0, 0.25));
    }

    #[test]
    fn the_outcome_line_says_which_rows() {
        let mut f = LmFacts {
            response: "mpg".into(),
            response_label: "Miles per gallon".into(),
            data: "cars".into(),
            n: Some(32.0),
            rows: Some(32.0),
            ..LmFacts::default()
        };
        assert_eq!(
            outcome_line(&f),
            "Outcome: Miles per gallon (mpg) · cars · all 32 observations"
        );
        f.rows = Some(34.0);
        assert!(outcome_line(&f).ends_with("32 of 34 observations"));
        f.rows = None;
        f.data.clear();
        f.response_label.clear();
        assert_eq!(outcome_line(&f), "Outcome: mpg · 32 observations");
    }

    #[test]
    fn grid_numbers_use_rs_minus_and_the_chosen_decimals() {
        assert_eq!(grid_num(-4.8593, 2), "-4.86");
        assert_eq!(grid_num(-0.0139, 2), "-0.01");
        assert_eq!(grid_num(4.12841, 3), "4.128");
    }

    #[test]
    fn a_card_sits_above_what_was_clicked_when_it_fits() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 1300.0));
        let open = |anchor: egui::Rect| Open {
            card: explain::card(
                &LmFacts {
                    terms: vec![TermFacts {
                        name: "x".into(),
                        p: 0.5,
                        low: -1.0,
                        high: 1.0,
                        ..TermFacts::default()
                    }],
                    ..LmFacts::default()
                },
                &Topic::Term("x".into()),
                2,
            )
            .unwrap_or_else(|| panic!()),
            anchor,
            pane: egui::Rect::from_min_max(egui::pos2(275.0, 250.0), egui::pos2(1090.0, 1090.0)),
            frame: 0,
        };
        let size = egui::vec2(680.0, 560.0);
        // low on the screen: above it, at the pane's left
        let low = open(egui::Rect::from_min_size(
            egui::pos2(297.0, 630.0),
            egui::vec2(120.0, 22.0),
        ));
        let at = place(&low, size, screen);
        assert_eq!(at.y, 630.0 - 10.0 - 560.0);
        assert_eq!(at.x, 277.0);
        // near the top: below it; and never past the pane's right
        let high = open(egui::Rect::from_min_size(
            egui::pos2(1000.0, 300.0),
            egui::vec2(60.0, 22.0),
        ));
        let at = place(&high, size, screen);
        assert_eq!(at.y, 332.0);
        assert!(at.x + size.x <= 1090.0);
    }
}
