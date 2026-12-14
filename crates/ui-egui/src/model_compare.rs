//! P8.7.4: Compare models. A **Pin** button on a linear (or, since P8.7o, a
//! logistic or Poisson) model's line keeps the
//! model for the session; **Compare models** opens a card with the pinned
//! models side by side (each term with its estimate and R's stars, R²,
//! adjusted R², AIC, BIC and the rows used), a verdict in plain words (whether
//! the rows used are the same, which model fits better) and the R it adds to
//! the Script. The numbers are R's: the card asks R out of sight (the same
//! steps as the printed R) each time the pins or the choice of rows change;
//! the words come from [`rcraft_engine::compare`]. A button hands a
//! [`Step`](rcraft_engine::explain::Step) to the app, as the checks' do.

use eframe::egui::{self, RichText};
use rcraft_engine::compare::{self, CompareFacts, ModelKind, Pin};
use rcraft_engine::explain::{LmFacts, Step};
use rcraft_engine::{Engine, QueryId};

use crate::look::{self, Palette};
use crate::model_results::{card_link, hot, note, request, GOOD};
use crate::model_shelf::code_block;
use crate::result_table::decimals;

/// The pinned models, kept for the session.
fn pins_id() -> egui::Id {
    egui::Id::new("rcraft-compare-pins")
}

fn open_id() -> egui::Id {
    egui::Id::new("rcraft-compare-card")
}

fn area_id() -> egui::Id {
    egui::Id::new("rcraft-compare-card-area")
}

fn pins(ctx: &egui::Context) -> Vec<Pin> {
    ctx.data(|d| d.get_temp::<Vec<Pin>>(pins_id()))
        .unwrap_or_default()
}

fn set_pins(ctx: &egui::Context, pins: Vec<Pin>) {
    ctx.data_mut(|d| d.insert_temp(pins_id(), pins));
}

/// Whether two pins are the same model: the same call (or object), rows and R².
fn same(a: &Pin, b: &Pin) -> bool {
    a.call == b.call && a.object == b.object && a.n == b.n && a.r2 == b.r2
}

/// What R was asked for, and its answer.
#[derive(Clone)]
struct Asked {
    pins: Vec<Pin>,
    common: bool,
    id: QueryId,
}

#[derive(Clone)]
enum Answer {
    Waiting,
    Facts(Box<CompareFacts>),
    /// R's refusal, in its words, or why nothing came back.
    Failed(String),
}

/// The open card.
#[derive(Clone)]
struct Open {
    /// What was clicked: the card sits just above it.
    anchor: egui::Rect,
    pane: egui::Rect,
    frame: u64,
    /// Fit each model again on the rows every model can use.
    common: bool,
    asked: Option<Asked>,
    answer: Answer,
}

fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Option<Open>>(open_id(), None));
}

/// What a kind of model is called in the window's words.
fn kind_word(kind: ModelKind) -> &'static str {
    match kind {
        ModelKind::Linear => "linear",
        ModelKind::Logistic => "logistic",
        ModelKind::Poisson => "Poisson",
        ModelKind::NegBin => "negative binomial",
        ModelKind::ZeroInfl | ModelKind::ZeroPart => "zero-inflated",
    }
}

/// The Pin and Compare models controls on a linear, logistic or Poisson
/// model's line. The kinds are never pinned together.
pub fn controls(ui: &mut egui::Ui, pal: &Palette, facts: &LmFacts) {
    // a negative binomial model cannot be pinned yet (on hold), and a zero
    // part is pinned with its count part
    if facts.is_negbin() || facts.is_zero_part() {
        return;
    }
    let kept = pins(ui.ctx());
    let this = Pin::from_facts(facts);
    if let Some(this) = &this {
        let at = kept.iter().position(|p| same(p, this));
        let (label, hover) = if at.is_some() {
            ("Unpin", "Take this model out of Compare models")
        } else {
            (
                "Pin",
                "Keep this model to put beside others in Compare models",
            )
        };
        let full = at.is_none() && kept.len() >= compare::MAX_MODELS;
        let other_kind = at.is_none() && kept.iter().any(|p| p.kind != this.kind);
        if ui
            .add_enabled(!full && !other_kind, egui::Button::new(label))
            .on_hover_text(if other_kind {
                format!(
                    "Compare models holds {} models; unpin them to compare {} models",
                    kept.first().map_or("", |p| kind_word(p.kind)),
                    kind_word(this.kind)
                )
            } else if full {
                "Compare models holds five; unpin one first".to_string()
            } else {
                hover.to_string()
            })
            .clicked()
        {
            let mut next = kept.clone();
            match at {
                Some(i) => {
                    next.remove(i);
                }
                None => next.push(this.clone()),
            }
            set_pins(ui.ctx(), next);
        }
    } else {
        ui.add_enabled(false, egui::Button::new("Pin"))
            .on_disabled_hover_text(
                "Compare models needs the model saved as an object, as in fit <- lm(...) then summary(fit)",
            );
    }
    if !kept.is_empty() {
        let r = hot(
            ui,
            RichText::new(format!("Compare models ({}) ›", kept.len())).color(pal.link),
            true,
            "The pinned models side by side, with the test that says which fits better",
        );
        if r.clicked() {
            let card = Open {
                anchor: r.rect,
                pane: ui.clip_rect(),
                frame: ui.ctx().cumulative_pass_nr(),
                common: false,
                asked: None,
                answer: Answer::Waiting,
            };
            ui.ctx().data_mut(|d| d.insert_temp(open_id(), Some(card)));
        }
    }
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

/// Asks R for the comparison when the pins or the rows' choice are not what
/// it was last asked for, and takes its answer when it comes.
fn ask(ctx: &egui::Context, open: &mut Open, kept: &[Pin], engine: Option<&mut Engine>) {
    let Some(engine) = engine else {
        open.answer = Answer::Failed("R is not running.".into());
        return;
    };
    if kept.len() < 2 {
        open.asked = None;
        return;
    }
    let current = open
        .asked
        .as_ref()
        .is_some_and(|a| a.pins == kept && a.common == open.common);
    if !current {
        // a refit needs one plain data frame; without it, as fitted
        let common = open.common && compare::can_refit(kept);
        match compare::code(kept, common, false) {
            Some(code) => {
                let id = engine.query(&code);
                open.asked = Some(Asked {
                    pins: kept.to_vec(),
                    common: open.common,
                    id,
                });
                open.answer = Answer::Waiting;
            }
            None => {
                open.asked = None;
                open.answer = Answer::Failed("These models cannot be run again.".into());
            }
        }
    }
    if let (Some(asked), Answer::Waiting) = (&open.asked, &open.answer) {
        match engine.query_result(asked.id) {
            Some(r) if r.ok => {
                open.answer = match compare::parse_compare(&r.text) {
                    Some(f) => Answer::Facts(Box::new(f)),
                    None => Answer::Failed("R's answer could not be read.".into()),
                };
            }
            Some(r) => {
                let why = r.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
                open.answer = Answer::Failed(format!("R could not compare these models: {why}"));
            }
            None => ctx.request_repaint_after(std::time::Duration::from_millis(30)),
        }
    }
}

/// Draws the open card, if there is one. Esc, or a click outside it, shuts it.
/// Returns the manual page to open when Read more was clicked.
pub fn window(
    ctx: &egui::Context,
    pal: &Palette,
    engine: Option<&mut Engine>,
) -> Option<&'static str> {
    let mut open = ctx
        .data(|d| d.get_temp::<Option<Open>>(open_id()))
        .flatten()?;
    let kept = pins(ctx);
    ask(ctx, &mut open, &kept, engine);
    let screen = ctx.screen_rect();
    let width = (open.pane.width() - 60.0)
        .clamp(380.0, 860.0)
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
                        .id_salt("compare-card-body")
                        .max_height(tallest)
                        .min_scrolled_height(tallest)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            body(ui, pal, &mut open, &kept, &mut manual, &mut shut);
                        });
                });
        });
    let card_rect = shown.response.rect;
    if !card_rect.intersects(open.anchor.expand(4.0)) {
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("rcraft-compare-ring"),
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
        ctx.data_mut(|d| d.insert_temp(open_id(), Some(open)));
    }
    manual
}

/// The card's content: the models pinned, the table, the verdict, the R, the
/// buttons and the words round them.
fn body(
    ui: &mut egui::Ui,
    pal: &Palette,
    open: &mut Open,
    kept: &[Pin],
    manual: &mut Option<&'static str>,
    shut: &mut bool,
) {
    ui.spacing_mut().item_spacing.y = 6.0;
    let places = decimals(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Compare models")
                .font(look::bold(ui.ctx(), 20.0))
                .color(pal.text),
        );
        ui.label(
            RichText::new(format!(
                "pinned {} models side by side · the numbers are R's",
                kept.first().map_or("linear", |p| kind_word(p.kind))
            ))
            .color(pal.dim),
        );
    });
    ui.add_space(2.0);

    // the pinned models
    let mut unpin: Option<usize> = None;
    for (i, p) in kept.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(compare::label(i + 1))
                    .strong()
                    .color(pal.text),
            );
            ui.label(RichText::new(&p.formula).monospace().color(pal.dim));
            if !p.data.is_empty() {
                ui.label(
                    RichText::new(format!("· {}", p.data))
                        .small()
                        .color(pal.dim),
                );
            }
            if ui
                .small_button("×")
                .on_hover_text("Unpin this model")
                .clicked()
            {
                unpin = Some(i);
            }
        });
    }
    if let Some(i) = unpin {
        let mut next = kept.to_vec();
        next.remove(i);
        set_pins(ui.ctx(), next);
    }
    if kept.len() < 2 {
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Pin at least two models: fit another with lm(), show its summary, and press Pin on its line.",
                )
                .color(pal.text),
            )
            .wrap(),
        );
        esc_line(ui, pal);
        return;
    }
    ui.add_space(4.0);

    let facts = match &open.answer {
        Answer::Waiting => {
            ui.label(RichText::new("R is working it out…").color(pal.dim));
            esc_line(ui, pal);
            return;
        }
        Answer::Failed(why) => {
            ui.add(egui::Label::new(RichText::new(why).color(pal.error)).wrap());
            esc_line(ui, pal);
            return;
        }
        Answer::Facts(f) => (**f).clone(),
    };

    let table = compare::table(&facts, places);
    draw_table(ui, pal, &table);
    ui.add_space(4.0);
    ui.label(
        RichText::new(match table.kind {
            ModelKind::Logistic => "Estimates are log odds · R's stars: *** p < .001 · ** p < .01 · * p < .05 · . p < .1 · standard errors in parentheses · lowest AIC and BIC in color",
            ModelKind::ZeroInfl => "Estimates are log expected counts (log rates when a model has an offset) for the count part, log odds for the zero part · R's stars: *** p < .001 · ** p < .01 · * p < .05 · . p < .1 · standard errors in parentheses · lowest AIC and BIC in color",
            ModelKind::Poisson | ModelKind::NegBin | ModelKind::ZeroPart => "Estimates are log expected counts (log rates when a model has an offset) · R's stars: *** p < .001 · ** p < .01 · * p < .05 · . p < .1 · standard errors in parentheses · lowest AIC and BIC in color",
            ModelKind::Linear => "R's stars: *** p < .001 · ** p < .01 · * p < .05 · . p < .1 · standard errors in parentheses · lowest AIC and BIC and highest adjusted R² in color",
        })
            .small()
            .color(pal.dim),
    );
    ui.add_space(6.0);
    ui.label(
        RichText::new("Which fits better")
            .font(look::bold(ui.ctx(), 15.0))
            .color(pal.text),
    );
    for n in compare::verdict(&facts) {
        note(ui, pal, &n);
    }

    // the choice of rows
    let refit_wanted = !facts.rows_same && facts.response_same && !open.common;
    if refit_wanted && compare::can_refit(kept) {
        let rows = facts.rows_common.map_or(String::new(), |n| {
            format!(" {}", rcraft_engine::explain::num(n, 0))
        });
        ui.add_space(2.0);
        if ui
            .add(
                egui::Button::new(
                    RichText::new(format!("Compare on the{rows} rows they share"))
                        .color(egui::Color32::WHITE),
                )
                .fill(pal.accent)
                .rounding(egui::Rounding::same(8.0)),
            )
            .on_hover_text(
                "Fits each model again on the rows that have a value for every variable any of them uses",
            )
            .clicked()
        {
            open.common = true;
        }
    } else if open.common && card_link(ui, pal, "Show the models as you fitted them").clicked() {
        open.common = false;
    }

    // the R it adds
    ui.add_space(6.0);
    ui.label(
        RichText::new("The R it adds to your Script")
            .small()
            .strong()
            .color(pal.dim),
    );
    let common = open.common && compare::can_refit(kept);
    let code = compare::code(kept, common, true);
    if let Some(c) = &code {
        code_block(ui, pal, "compare", c);
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                code.is_some(),
                egui::Button::new(RichText::new("Add to Results").color(egui::Color32::WHITE))
                    .fill(pal.accent)
                    .rounding(egui::Rounding::same(8.0)),
            )
            .on_hover_text("Runs the R and shows its tables and the test in Results, and the code in the Script")
            .clicked()
        {
            if let Some(c) = &code {
                request(
                    ui.ctx(),
                    Step::Run {
                        what: "Results > Compare models".into(),
                        code: c.clone(),
                        show: None,
                    },
                );
                *shut = true;
            }
        }
        if ui
            .button("Copy table")
            .on_hover_text("Copy the table; it pastes as cells into Word")
            .clicked()
        {
            ui.ctx().copy_text(table.text());
        }
        if ui
            .add_enabled(code.is_some(), egui::Button::new("Copy R code"))
            .clicked()
        {
            if let Some(c) = &code {
                ui.ctx().copy_text(c.clone());
            }
        }
        ui.label(RichText::new("Esc closes").small().color(pal.dim));
    });

    ui.add_space(6.0);
    let more = compare::read_more_for(table.kind);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Read more").color(pal.dim));
        if card_link(ui, pal, &format!("RCraft manual › {}", more.label)).clicked() {
            *manual = Some(more.slug);
            *shut = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Elsewhere").color(pal.dim));
        let e = compare::ELSEWHERE;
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
    let sources = compare::sources(kept.first().map_or(ModelKind::Linear, |p| p.kind));
    ui.add_space(4.0);
    ui.label(RichText::new("Why these tests").strong().color(pal.dim));
    for s in &sources {
        ui.add(egui::Label::new(RichText::new(*s).small().color(pal.text)).wrap());
    }
    if ui.button("Copy citations").clicked() {
        ui.ctx().copy_text(sources.join("\n"));
    }
}

fn esc_line(ui: &mut egui::Ui, pal: &Palette) {
    ui.label(RichText::new("Esc closes").small().color(pal.dim));
}

/// The models side by side: a column each, each term's estimate with its
/// stars over its standard error, then the fit measures.
fn draw_table(ui: &mut egui::Ui, pal: &Palette, t: &compare::Table) {
    egui::ScrollArea::horizontal()
        .id_salt("compare-table")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("compare-grid")
                .striped(true)
                .spacing([26.0, 6.0])
                .min_col_width(70.0)
                .show(ui, |ui| {
                    ui.label("");
                    for (label, formula) in &t.models {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add(flat(RichText::new(label).strong().color(pal.text)));
                            ui.add(flat(
                                RichText::new(cut(formula, 34))
                                    .small()
                                    .monospace()
                                    .color(pal.dim),
                            ))
                            .on_hover_text(formula);
                        });
                    }
                    ui.end_row();
                    for row in &t.terms {
                        ui.label(RichText::new(&row.name).monospace().color(pal.text));
                        for (cell, se) in row.cells.iter().zip(&row.ses) {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add(flat(RichText::new(cell).monospace().color(pal.text)));
                                ui.add(flat(RichText::new(se).small().monospace().color(pal.dim)));
                            });
                        }
                        ui.end_row();
                    }
                    // a line between the terms and the fit measures
                    for _ in 0..=t.models.len() {
                        ui.separator();
                    }
                    ui.end_row();
                    for row in &t.fit {
                        ui.label(RichText::new(row.name).color(pal.dim));
                        for (i, cell) in row.cells.iter().enumerate() {
                            let text = RichText::new(cell).monospace();
                            if row.best == Some(i) {
                                ui.add(flat(text.strong().color(GOOD)));
                            } else {
                                ui.add(flat(text.color(pal.text)));
                            }
                        }
                        ui.end_row();
                    }
                });
        });
}

/// A label that keeps to one line, so a number's stars stay beside it.
fn flat(text: RichText) -> egui::Label {
    egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend)
}

/// `text` cut to `n` characters, with an ellipsis.
fn cut(text: &str, n: usize) -> String {
    if text.chars().count() <= n {
        text.to_string()
    } else {
        format!(
            "{}…",
            text.chars().take(n.saturating_sub(1)).collect::<String>()
        )
    }
}
