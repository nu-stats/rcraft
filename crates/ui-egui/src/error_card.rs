//! P8.7e: the card under an error that names something R could not find.
//! "Did you mean `wt`?", the corrected line, and three buttons: Use it and run
//! again, Show the variables, Explain this error. The words and the matching
//! come from `rcraft_engine::errorfix` (fixed rules, no service); this file
//! asks R out of sight what the line names, keeps the answers, and draws.
//!
//! The error, the original line and the log stay as they were; the corrected
//! line runs as a new command, so it shows in Results, History and the Script.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, RichText};
use rcraft_engine::errorfix::{self, Offer};
use rcraft_engine::{CommandId, Engine, Item, Outcome, QueryId};

use crate::look::{self, Palette};

/// Newest blocks looked at for a new error.
const RECENT_BLOCKS: usize = 20;
/// Column names written out under the card.
const MAX_SHOWN_COLUMNS: usize = 60;

/// A click on a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Click {
    /// Run this line as a new command.
    Run(String),
    /// Show the variables of this command's card.
    ShowVariables(CommandId),
    /// Show or hide the plain-words reading.
    Explain(CommandId),
}

enum State {
    /// R is being asked what the line names: the question, the line, what is missing.
    Asking(QueryId, String, errorfix::Missing),
    Ready(Offer),
}

struct Card {
    state: State,
    explain: bool,
    columns: bool,
}

/// The cards of one session, by the command that failed.
#[derive(Default)]
pub struct ErrorFixes {
    cards: HashMap<CommandId, Card>,
    /// Commands already looked at, so each error is asked about once.
    seen: HashSet<CommandId>,
    /// The columns of the data frame shown in Variables, for a card whose line
    /// names no data frame (read while a card shows variables).
    current: Option<(String, Vec<String>)>,
}

impl ErrorFixes {
    /// Looks at what finished: asks R about a new error that names something
    /// missing, and turns the answers that have come into offers.
    /// `is_stata` says that a command's code is Stata mode's (no card for it).
    pub fn update(
        &mut self,
        engine: &mut Engine,
        dataset: Option<&str>,
        is_stata: &dyn Fn(&str) -> bool,
    ) {
        let blocks = engine.results().blocks();
        let oldest = blocks.first().map(|b| b.command);
        let mut asks = Vec::new();
        for block in blocks.iter().rev().take(RECENT_BLOCKS) {
            if block.outcome != Some(Outcome::Error) || self.seen.contains(&block.command) {
                continue;
            }
            let Some(code) = engine.history().get(block.command).map(|h| h.code.clone()) else {
                continue;
            };
            let missing = block.items.iter().find_map(|item| match item {
                Item::Error { message, .. } => errorfix::read_error(message),
                _ => None,
            });
            self.seen.insert(block.command);
            if let (Some(missing), false) = (missing, is_stata(&code)) {
                asks.push((block.command, code, missing));
            }
        }
        for (command, code, missing) in asks {
            let query = engine.query(&errorfix::lookup_code(&code, missing.kind));
            self.cards.insert(
                command,
                Card {
                    state: State::Asking(query, code, missing),
                    explain: false,
                    columns: false,
                },
            );
        }
        for card in self.cards.values_mut() {
            let State::Asking(query, code, missing) = &card.state else {
                continue;
            };
            let Some(answer) = engine.query_result(*query) else {
                continue;
            };
            let pools = if answer.ok {
                errorfix::parse_pools(&answer.text)
            } else {
                errorfix::Pools::default()
            };
            card.state = State::Ready(errorfix::offer(code, missing, &pools));
        }
        // what Results dropped, and with it its card
        if let Some(oldest) = oldest {
            self.cards.retain(|id, _| *id >= oldest);
            self.seen.retain(|id| *id >= oldest);
        } else {
            self.cards.clear();
            self.seen.clear();
        }
        self.current = None;
        if self.cards.values().any(|c| c.columns) {
            self.current = dataset.and_then(|name| {
                let table = engine.table(name)?;
                Some((
                    name.to_string(),
                    table.columns.iter().map(|c| c.name.clone()).collect(),
                ))
            });
        }
    }

    /// The offer of a command, once R has answered.
    pub fn offer(&self, command: CommandId) -> Option<&Offer> {
        match &self.cards.get(&command)?.state {
            State::Ready(offer) => Some(offer),
            State::Asking(..) => None,
        }
    }

    pub fn toggle_explain(&mut self, command: CommandId) {
        if let Some(card) = self.cards.get_mut(&command) {
            card.explain = !card.explain;
        }
    }

    pub fn toggle_columns(&mut self, command: CommandId) {
        if let Some(card) = self.cards.get_mut(&command) {
            card.columns = !card.columns;
        }
    }

    /// The first data frame the failing line names, for the Variables list.
    pub fn frame_named(&self, command: CommandId) -> Option<&str> {
        self.offer(command)?.frames.first().map(|f| f.name.as_str())
    }

    /// Draws the card under a failed command's error, if it has one.
    pub fn show(
        &self,
        ui: &mut egui::Ui,
        pal: &Palette,
        command: CommandId,
        busy: bool,
        out: &mut Vec<Click>,
    ) {
        let Some(card) = self.cards.get(&command) else {
            return;
        };
        let State::Ready(offer) = &card.state else {
            return;
        };
        egui::Frame::group(ui.style()).show(ui, |ui| {
            match offer.question() {
                Some(question) => {
                    ui.label(RichText::new(question).strong().color(pal.text));
                }
                None => {
                    let what = match &offer.missing.name {
                        Some(n) => format!("No name I can see is close to `{n}`."),
                        None => "R did not say which name.".to_string(),
                    };
                    ui.label(RichText::new(what).color(pal.warning));
                }
            }
            let several = offer.suggestions.len() > 1;
            for s in &offer.suggestions {
                if several {
                    ui.label(
                        RichText::new(format!("`{}`: {}", s.name, s.origin.describe()))
                            .small()
                            .color(pal.dim),
                    );
                } else {
                    ui.label(RichText::new(s.origin.describe()).small().color(pal.dim));
                }
                let Some(line) = &s.line else {
                    continue;
                };
                ui.label(RichText::new("Corrected line").small().color(pal.dim));
                ui.add(
                    egui::Label::new(RichText::new(line).monospace().color(pal.text))
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
                let label = if several {
                    format!("Use `{}` and run again", s.name)
                } else {
                    "Use it and run again".to_string()
                };
                if ui
                    .add_enabled(!busy, look::primary_button(pal, &label))
                    .on_hover_text("Runs the corrected line as a new command")
                    .clicked()
                {
                    out.push(Click::Run(line.clone()));
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Show the variables").clicked() {
                    out.push(Click::ShowVariables(command));
                }
                let label = if card.explain {
                    "Hide the explanation"
                } else {
                    "Explain this error"
                };
                if ui.button(label).clicked() {
                    out.push(Click::Explain(command));
                }
            });
            if card.columns {
                self.columns(ui, pal, offer);
            }
            if card.explain {
                explanation(ui, pal, offer);
            }
        });
    }

    fn columns(&self, ui: &mut egui::Ui, pal: &Palette, offer: &Offer) {
        let mut lists: Vec<(&str, &[String])> = offer
            .frames
            .iter()
            .map(|f| (f.name.as_str(), f.columns.as_slice()))
            .collect();
        if lists.is_empty() {
            if let Some((name, columns)) = &self.current {
                lists.push((name.as_str(), columns.as_slice()));
            }
        }
        if lists.is_empty() {
            ui.label(
                RichText::new("The Variables list at the left shows the data frame that is open.")
                    .small()
                    .color(pal.dim),
            );
            return;
        }
        for (name, columns) in lists {
            let shown = columns
                .iter()
                .take(MAX_SHOWN_COLUMNS)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let more = columns.len().saturating_sub(MAX_SHOWN_COLUMNS);
            let tail = if more > 0 {
                format!(", and {more} more (see the Variables list)")
            } else {
                String::new()
            };
            ui.label(
                RichText::new(format!("Variables in {name}"))
                    .small()
                    .color(pal.dim),
            );
            ui.label(
                RichText::new(format!("{shown}{tail}"))
                    .monospace()
                    .color(pal.text),
            );
        }
    }
}

fn explanation(ui: &mut egui::Ui, pal: &Palette, offer: &Offer) {
    let e = &offer.explanation;
    ui.separator();
    ui.label(RichText::new("What R said").small().strong().color(pal.dim));
    ui.label(RichText::new(&e.what).color(pal.text));
    ui.label(
        RichText::new("The usual cause")
            .small()
            .strong()
            .color(pal.dim),
    );
    ui.label(RichText::new(&e.cause).color(pal.text));
    ui.label(
        RichText::new("What to check")
            .small()
            .strong()
            .color(pal.dim),
    );
    for check in &e.checks {
        ui.label(RichText::new(format!("•  {check}")).color(pal.text));
    }
}
