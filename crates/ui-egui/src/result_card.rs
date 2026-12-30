//! P8.7r: one look for every result. A table R returned (a test, a frequency
//! or cross table, a summary, a correlation matrix, a data frame, a matrix,
//! an anova table) is drawn as the linear model's card is (idea 14): a title
//! line with what it is and what it is about, R's printout and Copy table at
//! the right; for a test its statistic, degrees of freedom and p-value as
//! tiles; then the grid, column titles small and dim over the numbers, the
//! numbers right-aligned in a fixed-width font and cut to the decimals chosen
//! in Preferences (a tiny one keeps two significant digits), rows striped, a
//! total row under a thin line; R's lines around it small and dim under it.
//! Text with no table sits in the printout frame the model card opens, so
//! nothing in Results looks out of place. Copy table and Save as CSV take R's
//! own cells; the printout is R's own text, every digit.

use std::borrow::Cow;

use eframe::egui::{self, RichText};
use rcraft_engine::ResultTable;

use rcraft_engine::stata_layout::{Grid, Layout, Part};

use crate::look::{self, Palette};
use crate::result_table::{
    copy_table, cut_cell_short, cut_text, decimals, save_csv, settle_copy, SHOWN_ROWS,
};

/// The current data's variable labels, by variable name.
pub(crate) type Labels = std::collections::BTreeMap<String, String>;

/// The variable labels of `table`'s columns (their `label` attribute).
pub(crate) fn labels_of(table: Option<&rcraft_rdata::Table>) -> Labels {
    let mut out = Labels::new();
    for c in table.map(|t| t.columns.as_slice()).unwrap_or_default() {
        let label = c
            .attrs
            .iter()
            .find(|a| a.key == "label")
            .and_then(|a| match &a.value {
                rcraft_rdata::AttrValue::Text(t) => t.first().cloned().flatten(),
                rcraft_rdata::AttrValue::Number(_) => None,
            });
        if let Some(label) = label.filter(|l| !l.trim().is_empty()) {
            out.insert(c.name.clone(), label.trim().to_string());
        }
    }
    out
}

/// Rows that are variables (a model's terms, a correlation's or summary's
/// variables) get their labels; a table of values does not.
fn label_rows(rows: &mut [GridRow], labels: &Labels) {
    for row in rows {
        if let Some(l) = labels.get(row.name.trim()) {
            row.label = l.clone();
        }
    }
}

/// "Outcome: y" said with its label, as the model card says it.
fn outcome_words(name: &str, labels: &Labels) -> String {
    match labels.get(name.trim()) {
        Some(l) => format!("Outcome: {l} ({name})"),
        None => format!("Outcome: {name}"),
    }
}

/// The title a table of `kind` gets, and the words beside it.
pub(crate) fn title_of(table: &ResultTable) -> (String, String) {
    let rows = table.rows.len();
    let cols = table.columns.len();
    let size = format!(
        "{rows} {} × {cols} {}",
        if rows == 1 { "row" } else { "rows" },
        if cols == 1 { "column" } else { "columns" }
    );
    let named = |fallback: &str| {
        if table.title.is_empty() {
            fallback.to_string()
        } else {
            table.title.clone()
        }
    };
    match table.kind.as_str() {
        "test" => (named("Test"), first_line(&table.above)),
        "freq" => (named("Frequency table"), table.corner.clone()),
        "cross" => {
            let about = if table.corner.is_empty() {
                size
            } else {
                table.corner.clone()
            };
            (named("Cross table"), about)
        }
        "summary" => (
            named("Summary statistics"),
            format!(
                "{cols} {}",
                if cols == 1 { "variable" } else { "variables" }
            ),
        ),
        "cor" => (
            named("Correlations"),
            format!(
                "{cols} {}",
                if cols == 1 { "variable" } else { "variables" }
            ),
        ),
        "anova" => (named(&anova_title(&table.above)), anova_about(&table.above)),
        "fit" => (
            named("Model fit"),
            format!("{rows} {}", if rows == 1 { "model" } else { "models" }),
        ),
        "coef" => (named("Coefficients"), String::new()),
        "model" => (
            named("Model"),
            if table.corner.is_empty() {
                String::new()
            } else {
                format!("Outcome: {}", table.corner)
            },
        ),
        _ => (named("Table"), size),
    }
}

/// An anova table's title in words, from R's heading above it.
fn anova_title(above: &str) -> String {
    let head = first_line(above);
    let models = above.lines().any(|l| l.starts_with("Model 1:"));
    if head.starts_with("Likelihood ratio test") {
        "Likelihood-ratio test"
    } else if models {
        "Model comparison"
    } else if head.starts_with("Analysis of Deviance") {
        "Analysis of deviance"
    } else {
        "Analysis of variance"
    }
    .to_string()
}

/// The words beside an anova table's title: the outcome and R's type of
/// sums of squares ("Type II tests").
fn anova_about(above: &str) -> String {
    let head = first_line(above);
    let kind = head
        .split_once('(')
        .and_then(|(_, r)| r.strip_suffix(')'))
        .map(str::to_string);
    [kind, Some(outcome_line(above))]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The first line of R's text that has words in it.
fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

/// "Response: mpg" in an anova table's text, said as the model card says it.
fn outcome_line(text: &str) -> String {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("Response: "))
        .map(|r| format!("Outcome: {}", r.trim()))
        .unwrap_or_default()
}

/// R's lines above the grid that the title line does not already say.
fn notes_above(table: &ResultTable) -> String {
    match table.kind.as_str() {
        // the data: line is beside the title
        "test" => String::new(),
        // the title and the response are in the title line
        "anova" => table
            .above
            .lines()
            .filter(|l| {
                let t = l.trim();
                !t.is_empty()
                    && !t.starts_with("Analysis of")
                    && !t.starts_with("Anova Table")
                    && !t.starts_with("Likelihood ratio test")
                    && !t.starts_with("Response: ")
            })
            .collect::<Vec<_>>()
            .join("\n"),
        // the call, residuals and the like are in R's printout, as on the
        // model card; a mixed model's random effects stay
        "model" => {
            let lines: Vec<&str> = table.above.lines().collect();
            let Some(from) = lines.iter().position(|l| l.starts_with("Random effects:")) else {
                return String::new();
            };
            let rest = lines.get(from..).unwrap_or_default();
            let end = rest
                .iter()
                .position(|l| l.starts_with("Number of obs"))
                .map_or(rest.len(), |at| at + 1);
            rest.get(..end).unwrap_or_default().join("\n")
        }
        _ => table.above.clone(),
    }
}

/// R's lines under the grid, without the significance codes the stars
/// footnote says in words.
fn notes_below(table: &ResultTable) -> String {
    if !matches!(table.kind.as_str(), "model" | "coef" | "anova") {
        return table.below.clone();
    }
    table
        .below
        .lines()
        .filter(|l| {
            let t = l.trim();
            t != "---" && !t.starts_with("Signif. codes:")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// How many of a test's columns are tiles: the statistic, its degrees of
/// freedom and the p-value, which come first; none when there is no p-value.
pub(crate) fn tile_count(table: &ResultTable) -> usize {
    if table.kind != "test" || table.rows.len() != 1 {
        return 0;
    }
    table
        .columns
        .iter()
        .position(|c| c == "p-value")
        .map_or(0, |at| at + 1)
}

/// R's short column names of an anova or coefficient table said in words,
/// as the model card says them (display only: Copy table keeps R's).
pub(crate) fn plain_head(kind: &str, name: &str) -> String {
    if !matches!(kind, "anova" | "coef" | "model") {
        return name.to_string();
    }
    match name {
        "Df" => "df",
        "Res.Df" | "Resid. Df" => "Residual df",
        "Sum Sq" | "Sum of Sq" => "Sum of squares",
        "Mean Sq" => "Mean square",
        "RSS" => "Residual sum of squares",
        "Resid. Dev" => "Residual deviance",
        "F value" => "F",
        "Pr(>F)" | "Pr(>Chi)" | "Pr(>|t|)" | "Pr(>|z|)" | "Pr(>Chisq)" => "p-value",
        "#Df" => "Parameters",
        "LogLik" => "Log likelihood",
        "Chisq" => "Chi-squared",
        "Estimate" | "Value" | "coef" => "Coefficient",
        "exp(coef)" => "Hazard ratio",
        "Std. Error" | "se(coef)" => "SE",
        "t value" | "t-value" => "t",
        "z value" => "z",
        "p" => "p-value",
        other => other,
    }
    .to_string()
}

/// A row R adds for the totals (`addmargins`, a "Total" row): drawn under a
/// thin line, its numbers heavier.
fn is_total(name: &str) -> bool {
    matches!(name.trim(), "Sum" | "Total")
}

/// A summary of a data frame read as a grid: each cell "Min.   :10.40" split
/// at its colon, so the rows are the measures and the cells their numbers.
/// `None` when the cells do not all line up that way (a factor's counts).
pub(crate) fn summary_grid(table: &ResultTable) -> Option<Vec<(String, Vec<String>)>> {
    if table.kind != "summary" || table.rows.is_empty() {
        return None;
    }
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (_, cells) in &table.rows {
        let mut name: Option<String> = None;
        let mut values = Vec::with_capacity(cells.len());
        for cell in cells {
            let t = cell.trim();
            if t.is_empty() || t == "NA" {
                values.push(String::new());
                continue;
            }
            let (left, right) = t.split_once(':')?;
            let left = left.trim().to_string();
            match &name {
                Some(n) if *n != left => return None,
                Some(_) => {}
                None => name = Some(left),
            }
            values.push(right.trim().to_string());
        }
        out.push((name?, values));
    }
    Some(out)
}

/// The title line of a card: its title, the words beside it, and at the
/// right R's printout (opened or not, kept under `open_id`) and Copy table.
pub(crate) fn title_line(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    about: &str,
    table: Option<&ResultTable>,
    open_id: egui::Id,
) {
    title_line_named(ui, pal, title, about, table, open_id, "R's printout");
}

/// [`title_line`] with the printout's name: "R's printout" for R's own text,
/// "Printout" for Stata mode's.
pub(crate) fn title_line_named(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    about: &str,
    table: Option<&ResultTable>,
    open_id: egui::Id,
    printout: &str,
) {
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(title)
                .font(look::bold(ui.ctx(), 17.0))
                .color(pal.text),
        );
        if !about.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new(about).size(13.0).color(pal.dim));
        }
        let Some(table) = table else {
            return;
        };
        // at the right of the visible pane, as on the model card
        let room = ui.clip_rect().right() - ui.cursor().left() - 290.0;
        ui.add_space(room.max(16.0));
        let words = if open {
            format!("Hide {}", printout.to_lowercase().replace("r's", "R's"))
        } else {
            format!("{printout} ›")
        };
        if crate::model_results::hot(
            ui,
            RichText::new(words).color(pal.link),
            true,
            "The printed text, with every digit",
        )
        .clicked()
        {
            open = !open;
            ui.data_mut(|d| d.insert_temp(open_id, open));
        }
        ui.add_space(6.0);
        let copied = open_id.with("copied");
        if ui
            .button("Copy table")
            .on_hover_text("Copy R's table; it pastes as cells into a spreadsheet or a document")
            .clicked()
        {
            copy_table(ui, table, copied);
        }
        settle_copy(ui, table, copied);
        if let Some(note) = ui.data(|d| d.get_temp::<String>(copied)) {
            ui.label(RichText::new(note).small().color(pal.dim));
        }
    });
}

/// Whether the printout under `open_id` is open.
pub(crate) fn printout_open(ui: &egui::Ui, open_id: egui::Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false)
}

/// R's own text in the printout frame, with Save as CSV for a table.
pub(crate) fn printout_frame(
    ui: &mut egui::Ui,
    pal: &Palette,
    text: &str,
    table: Option<&ResultTable>,
    id: egui::Id,
) {
    ui.add_space(8.0);
    egui::Frame::none()
        .stroke(egui::Stroke::new(1.0_f32, pal.field))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            if let Some(table) = table {
                ui.horizontal(|ui| {
                    if ui.small_button("Save as CSV…").clicked() {
                        let note = save_csv(table);
                        ui.data_mut(|d| d.insert_temp(id.with("saved"), note));
                    }
                    if let Some(note) = ui.data(|d| d.get_temp::<String>(id.with("saved"))) {
                        ui.label(RichText::new(note).small().color(pal.dim));
                    }
                });
            }
            egui::ScrollArea::horizontal()
                .id_salt(id.with("text"))
                .auto_shrink([true, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(text.trim_end_matches('\n'))
                                .monospace()
                                .color(pal.text),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
        });
}

/// Text with no table: the title line "Printout" with Copy, over the frame.
/// `body` draws the text (plain, or with links to files).
pub fn show_printout(
    ui: &mut egui::Ui,
    pal: &Palette,
    text: &str,
    salt: impl std::hash::Hash,
    body: impl FnOnce(&mut egui::Ui),
) {
    let id = ui.make_persistent_id(("printout-card", salt));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Printout")
                .font(look::bold(ui.ctx(), 17.0))
                .color(pal.text),
        );
        let room = ui.clip_rect().right() - ui.cursor().left() - 120.0;
        ui.add_space(room.max(16.0));
        if ui
            .button("Copy")
            .on_hover_text("Copy this text as it is")
            .clicked()
        {
            ui.ctx().copy_text(text.trim_end_matches('\n').to_string());
            ui.data_mut(|d| d.insert_temp(id, "Copied.".to_string()));
        }
        if let Some(note) = ui.data(|d| d.get_temp::<String>(id)) {
            ui.label(RichText::new(note).small().color(pal.dim));
        }
    });
    ui.add_space(4.0);
    egui::Frame::none()
        .stroke(egui::Stroke::new(1.0_f32, pal.field))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt(id.with("text"))
                .auto_shrink([true, true])
                .show(ui, body);
        });
    ui.add_space(4.0);
}

/// A test's tiles: its name small and dim over its value.
fn tile(ui: &mut egui::Ui, pal: &Palette, name: &str, value: &str) -> egui::Response {
    egui::Frame::none()
        .fill(pal.field)
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 8.0))
        .show(ui, |ui| {
            // as wide as its words, and never narrower than the model card's
            let small = egui::TextStyle::Small.resolve(ui.style());
            let words = ui.fonts(|f| f.layout_no_wrap(name.to_string(), small, pal.dim).size().x);
            // the font is looked up first: egui's fonts may not be asked
            // for inside their own lock
            let heavy = look::bold(ui.ctx(), 19.0);
            let digits = ui.fonts(|f| {
                f.layout_no_wrap(value.to_string(), heavy, pal.text)
                    .size()
                    .x
            });
            ui.set_width(words.max(digits).max(104.0));
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(name).small().color(pal.dim));
                ui.label(
                    RichText::new(value)
                        .font(look::bold(ui.ctx(), 19.0))
                        .color(pal.text),
                );
            });
        })
        .response
}

/// R's lines around a grid, small and dim, numbers cut to `places`.
fn notes(ui: &mut egui::Ui, pal: &Palette, text: &str, places: usize) {
    let text = cut_text(text, places);
    let text = text.trim_matches(['\n', '\r']);
    if text.trim().is_empty() {
        return;
    }
    ui.add(
        egui::Label::new(RichText::new(text).monospace().size(11.5).color(pal.dim))
            .wrap_mode(egui::TextWrapMode::Extend),
    );
}

/// A cell exactly `width` wide, its content starting `lead` points in.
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

/// One row of a card's grid.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GridRow {
    pub name: String,
    pub cells: Vec<String>,
    /// A thin line above it (a total, a difference).
    pub rule_above: bool,
    /// Its words heavier (a total).
    pub strong: bool,
    /// Drawn faint (a null finding at the 5% level).
    pub faded: bool,
    /// Stars after one cell: the column, the stars and what hovering says.
    pub stars: Option<(usize, String, String)>,
    /// The variable's label, drawn before its name.
    pub label: String,
}

/// A card's grid: its corner, column titles, which columns hold numbers,
/// and its rows. `dim_diagonal` draws a correlation matrix's ones faint.
pub(crate) struct GridSpec<'a> {
    pub corner: &'a str,
    pub columns: &'a [String],
    pub numeric: &'a [bool],
    pub rows: &'a [GridRow],
    pub dim_diagonal: bool,
}

/// A number cell cut to `places` decimals; "low to high" cut on each side.
fn cut_number(text: &str, places: usize) -> String {
    match text.split_once(" to ") {
        Some((lo, hi)) => format!(
            "{} to {}",
            cut_cell_short(lo.trim(), places).trim(),
            cut_cell_short(hi.trim(), places).trim()
        ),
        None => cut_cell_short(text, places).trim().to_string(),
    }
}

/// Draws a grid: numbers right-aligned in a block centered under each title,
/// as the model card draws its coefficients.
fn grid(ui: &mut egui::Ui, pal: &Palette, spec: &GridSpec, places: usize, id: egui::Id) {
    let faint = look::mix(pal.text, pal.canvas, 45);
    let faint_link = look::mix(pal.link, pal.canvas, 45);
    let shown: Vec<GridRow> = spec
        .rows
        .iter()
        .take(SHOWN_ROWS)
        .map(|row| {
            let cells = row
                .cells
                .iter()
                .enumerate()
                .map(|(j, c)| {
                    if spec.numeric.get(j).copied().unwrap_or(false) {
                        cut_number(c, places)
                    } else {
                        c.trim().to_string()
                    }
                })
                .collect();
            GridRow {
                cells,
                ..row.clone()
            }
        })
        .collect();
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.fonts(|f| f.glyph_width(&mono, '0')).max(1.0);
    let small = egui::TextStyle::Small.resolve(ui.style());
    let len = |s: &str| s.chars().count();
    let ncols = spec.columns.len();
    // the numbers' characters in each column, and the stars after them
    let chars: Vec<usize> = (0..ncols)
        .map(|j| {
            shown
                .iter()
                .map(|r| r.cells.get(j).map_or(0, |c| len(c)))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let star_chars: Vec<usize> = (0..ncols)
        .map(|j| {
            shown
                .iter()
                .filter_map(|r| r.stars.as_ref().filter(|(c, _, _)| *c == j))
                .map(|(_, s, _)| len(s))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let title_widths: Vec<f32> = spec
        .columns
        .iter()
        .map(|t| ui.fonts(|f| f.layout_no_wrap(t.clone(), small.clone(), pal.dim).size().x))
        .collect();
    let at = |v: &[usize], j: usize| v.get(j).copied().unwrap_or(0);
    let body = |j: usize| glyph * (at(&chars, j) + at(&star_chars, j)) as f32;
    let width = |j: usize| {
        body(j)
            .max(title_widths.get(j).copied().unwrap_or(0.0))
            .max(40.0)
    };
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // where the rows under a rule start, for the lines drawn after
            let mut rules: Vec<f32> = Vec::new();
            let drawn = egui::Grid::new(id.with("grid"))
                .striped(true)
                .spacing([30.0, 10.0])
                .min_row_height(22.0)
                .show(ui, |ui| {
                    ui.label(RichText::new(spec.corner).small().strong().color(pal.dim));
                    for (j, title) in spec.columns.iter().enumerate() {
                        let w = title_widths.get(j).copied().unwrap_or(0.0);
                        block(ui, width(j), (width(j) - w) / 2.0, |ui| {
                            ui.label(RichText::new(title).small().strong().color(pal.dim))
                        });
                    }
                    ui.end_row();
                    for (i, row) in shown.iter().enumerate() {
                        if row.rule_above {
                            rules.push(ui.cursor().top());
                        }
                        let ink = if row.faded { faint } else { pal.text };
                        let rich = |text: &str, color| {
                            let r = RichText::new(text).monospace().color(color);
                            if row.strong {
                                r.strong()
                            } else {
                                r
                            }
                        };
                        if row.label.is_empty() {
                            ui.label(rich(&row.name, ink));
                        } else {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let words = RichText::new(&row.label).color(ink);
                                ui.label(if row.strong { words.strong() } else { words });
                                ui.label(RichText::new(&row.name).monospace().small().color(faint));
                            });
                        }
                        for (j, text) in row.cells.iter().enumerate() {
                            let color = if text == "NA" || (spec.dim_diagonal && i == j) {
                                faint
                            } else {
                                ink
                            };
                            let num = spec.numeric.get(j).copied().unwrap_or(false);
                            let w = width(j);
                            let lead = if num {
                                (w - body(j)) / 2.0
                                    + glyph * at(&chars, j).saturating_sub(len(text)) as f32
                            } else {
                                0.0
                            };
                            let stars = row.stars.as_ref().filter(|(c, _, _)| *c == j);
                            block(ui, w, lead, |ui| {
                                ui.label(rich(text, color));
                                if let Some((_, stars, hover)) = stars {
                                    let link = if row.faded { faint_link } else { pal.link };
                                    ui.label(RichText::new(stars).monospace().color(link))
                                        .on_hover_text(hover.as_str());
                                }
                            });
                        }
                        ui.end_row();
                    }
                });
            // the thin line above a total or a difference, across the grid,
            // in the gap between the rows
            let rect = drawn.response.rect;
            for top in rules {
                ui.painter().hline(
                    rect.x_range(),
                    top - 5.0,
                    egui::Stroke::new(1.0_f32, look::mix(pal.text, pal.canvas, 30)),
                );
            }
        });
    if spec.rows.len() > SHOWN_ROWS {
        ui.label(
            RichText::new(format!(
                "First {SHOWN_ROWS} of {} rows shown; Copy table takes them all.",
                spec.rows.len()
            ))
            .small()
            .italics()
            .color(pal.dim),
        );
    }
}

/// R's table rows as grid rows: a "Sum" or "Total" row under a line.
fn rows_of(rows: &[(String, Vec<String>)]) -> Vec<GridRow> {
    rows.iter()
        .map(|(name, cells)| GridRow {
            name: name.clone(),
            cells: cells.clone(),
            rule_above: is_total(name),
            strong: is_total(name),
            ..GridRow::default()
        })
        .collect()
}

/// The line under a coefficient grid that says what its stars and faint
/// rows mean, as the model card says it.
/// `faint`: the grid draws null findings faint (a coefficient table).
fn footnote(ui: &mut egui::Ui, pal: &Palette, faint: bool) {
    let words = if faint {
        "Hover over a star for its p · faded: a null finding at the 5% level"
    } else {
        "Hover over a star for its p"
    };
    ui.label(RichText::new(words).small().color(pal.dim));
}

/// R's printed p ("0.0027", "< 2e-16") as a number.
fn p_value(printed: &str) -> Option<f64> {
    let t = printed.trim().trim_start_matches('<').trim();
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// What hovering a star says: R's p as printed.
fn p_hover(printed: &str) -> String {
    let t = printed.trim();
    match t.strip_prefix('<') {
        Some(rest) => format!("p < {}", rest.trim()),
        None => format!("p = {t}"),
    }
}

/// An R coefficient table (a model summary, coeftest) as the model card
/// draws it: the p column and R's stars column dropped, the stars after the
/// SE with the p on hover, and a term with p of .05 or more faint. `None`
/// when the table has no SE column. An anova table the same way, its stars
/// after the statistic before the p, nothing faint, its residuals under a
/// thin line.
pub(crate) fn r_coef_grid(table: &ResultTable) -> Option<(Vec<String>, Vec<bool>, Vec<GridRow>)> {
    let anova = table.kind == "anova";
    if !anova && !matches!(table.kind.as_str(), "model" | "coef") {
        return None;
    }
    let find = |f: &dyn Fn(&str) -> bool| table.columns.iter().position(|c| f(c.trim()));
    let p = find(&|c| c.starts_with("Pr(") || matches!(c, "p" | "p-value"));
    let se = if anova {
        p.filter(|p| *p > 0).map(|p| p - 1)?
    } else {
        find(&|c| matches!(c, "Std. Error" | "se(coef)" | "Std.Err"))?
    };
    let star = find(&str::is_empty);
    let keep: Vec<usize> = (0..table.columns.len())
        .filter(|j| Some(*j) != p && Some(*j) != star)
        .collect();
    let columns = keep
        .iter()
        .filter_map(|j| table.columns.get(*j))
        .map(|c| plain_head(&table.kind, c))
        .collect();
    let numeric = keep
        .iter()
        .map(|j| table.numeric.get(*j).copied().unwrap_or(false))
        .collect();
    let at = keep.iter().position(|j| *j == se);
    let rows = table
        .rows
        .iter()
        .map(|(name, cells)| {
            let mut row = GridRow {
                name: name.clone(),
                cells: keep
                    .iter()
                    .map(|j| cells.get(*j).cloned().unwrap_or_default())
                    .collect(),
                rule_above: anova && name.trim() == "Residuals",
                ..GridRow::default()
            };
            if let Some(printed) = p.and_then(|j| cells.get(j)) {
                let stars = match star.and_then(|j| cells.get(j)) {
                    Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                    _ => p_value(printed).map_or(String::new(), |v| stars_for(&v.to_string())),
                };
                if let (false, Some(at)) = (stars.is_empty(), at) {
                    row.stars = Some((at, stars, p_hover(printed)));
                }
                row.faded =
                    !anova && name != "(Intercept)" && p_value(printed).is_some_and(|v| v >= 0.05);
            }
            row
        })
        .collect();
    Some((columns, numeric, rows))
}

/// Draws a table R returned as a card. `printed` is R's own text for it.
pub fn show_table(
    ui: &mut egui::Ui,
    pal: &Palette,
    table: &ResultTable,
    printed: &str,
    labels: &Labels,
    salt: impl std::hash::Hash,
) {
    let id = ui.make_persistent_id(("result-card", salt));
    let places = decimals(ui.ctx());
    let open_id = id.with("printout");
    let (title, mut about) = title_of(table);
    if table.kind == "model" && !table.corner.is_empty() {
        about = outcome_words(&table.corner, labels);
    }
    if table.kind == "anova" {
        about = about
            .split(" · ")
            .map(|part| match part.strip_prefix("Outcome: ") {
                Some(name) => outcome_words(name, labels),
                None => part.to_string(),
            })
            .collect::<Vec<_>>()
            .join(" · ");
    }
    // which tables' rows are variables, and get their labels
    let variables = matches!(table.kind.as_str(), "model" | "coef" | "anova" | "cor");
    title_line(ui, pal, &title, &about, Some(table), open_id);
    ui.add_space(4.0);
    let tiles = tile_count(table);
    if tiles > 0 {
        if let Some((_, cells)) = table.rows.first() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (name, cell) in table.columns.iter().zip(cells).take(tiles) {
                    tile(ui, pal, name, &cut_cell_short(cell, places));
                }
            });
            ui.add_space(4.0);
        }
    }
    notes(ui, pal, &notes_above(table), places);
    let columns: Vec<String> = table
        .columns
        .iter()
        .skip(tiles)
        .map(|c| plain_head(&table.kind, c))
        .collect();
    let numeric: Vec<bool> = table.numeric.iter().skip(tiles).copied().collect();
    let rows: Cow<'_, [(String, Vec<String>)]> = if tiles > 0 {
        Cow::Owned(
            table
                .rows
                .iter()
                .map(|(n, c)| (n.clone(), c.iter().skip(tiles).cloned().collect()))
                .collect(),
        )
    } else {
        Cow::Borrowed(&table.rows)
    };
    let mut coef = r_coef_grid(table);
    if let Some((_, _, rows)) = &mut coef {
        label_rows(rows, labels);
    }
    if let Some((columns, numeric, rows)) = &coef {
        let spec = GridSpec {
            corner: "",
            columns,
            numeric,
            rows,
            dim_diagonal: false,
        };
        grid(ui, pal, &spec, places, id);
    }
    match summary_grid(table).filter(|_| coef.is_none()) {
        Some(summary) => {
            let numeric = vec![true; table.columns.len()];
            // the variables are the columns here: their labels with their names
            let columns: Vec<String> = table
                .columns
                .iter()
                .map(|c| match labels.get(c.trim()) {
                    Some(l) => format!("{l} ({})", c.trim()),
                    None => c.trim().to_string(),
                })
                .collect();
            let rows = rows_of(&summary);
            let spec = GridSpec {
                corner: "",
                columns: &columns,
                numeric: &numeric,
                rows: &rows,
                dim_diagonal: false,
            };
            grid(ui, pal, &spec, places, id);
        }
        None if coef.is_none() && !columns.is_empty() => {
            let mut rows = rows_of(&rows);
            if variables {
                label_rows(&mut rows, labels);
            }
            let spec = GridSpec {
                corner: &table.corner,
                columns: &columns,
                numeric: &numeric,
                rows: &rows,
                dim_diagonal: table.kind == "cor",
            };
            grid(ui, pal, &spec, places, id);
        }
        None => {}
    }
    ui.add_space(2.0);
    if coef
        .as_ref()
        .is_some_and(|(_, _, rows)| rows.iter().any(|r| r.stars.is_some() || r.faded))
    {
        ui.add_space(2.0);
        footnote(ui, pal, table.kind != "anova");
    }
    notes(ui, pal, &notes_below(table), places);
    if printout_open(ui, open_id) {
        printout_frame(ui, pal, printed, Some(table), id);
    }
    ui.add_space(6.0);
}

/// A Stata figure's name as the R cards say it; `None` for a figure that is
/// no tile (the number of observations goes beside the title, a model test's
/// p is in its tile's hover).
pub(crate) fn figure_name(name: &str) -> Option<String> {
    let plain = match name {
        "Number of obs" | "Prob > F" | "Prob > chi2" => return None,
        "R-squared" => "R²",
        "Adj R-squared" => "Adjusted R²",
        "Root MSE" => "Residual SE",
        "Pseudo R2" => "McFadden R²",
        "Degrees of freedom" => "df",
        "Pr(|T| > |t|)" | "Pr(|Z| > |z|)" => "p-value",
        n if n.starts_with("F(") => "F test",
        n if n.starts_with("LR chi2(") => "LR test",
        n if n.starts_with("Wald chi2(") => "Wald test",
        n => n,
    };
    Some(plain.to_string())
}

/// A model test's tile goes last, as on the model card.
fn is_model_test(plain: &str) -> bool {
    matches!(plain, "F test" | "LR test" | "Wald test")
}

/// Stata's column titles said as the R cards say them.
pub(crate) fn stata_head(name: &str) -> String {
    match name {
        "Std. err." | "Std. Err." => "SE".to_string(),
        "Std. dev." | "Std. Dev." => "SD".to_string(),
        n if n.contains("conf. interval") || n.contains("Conf. Interval") => {
            let level = n
                .trim_start_matches('[')
                .split('%')
                .next()
                .filter(|l| l.chars().all(|c| c.is_ascii_digit() || c == '.'))
                .unwrap_or("95");
            format!("{level}% CI")
        }
        n => n.to_string(),
    }
}

/// R's stars for a printed p: `***` below .001, `**` below .01, `*` below
/// .05, `.` below .1.
pub(crate) fn stars_for(p: &str) -> String {
    let Ok(v) = p.trim().parse::<f64>() else {
        return String::new();
    };
    if !v.is_finite() {
        return String::new();
    }
    if v < 0.001 {
        "***"
    } else if v < 0.01 {
        "**"
    } else if v < 0.05 {
        "*"
    } else if v < 0.1 {
        "."
    } else {
        ""
    }
    .to_string()
}

/// Whether an interval "low to high" reaches `at` (zero, or one for a ratio).
fn reaches(ci: &str, at: f64) -> bool {
    let Some((lo, hi)) = ci.split_once(" to ") else {
        return false;
    };
    match (lo.trim().parse::<f64>(), hi.trim().parse::<f64>()) {
        (Ok(lo), Ok(hi)) => lo <= at && at <= hi,
        _ => false,
    }
}

/// Where a Stata coefficient table's columns are: the estimate, the SE, the
/// p and the interval. `None` for any other table.
pub(crate) fn coef_columns(g: &Grid) -> Option<(usize, usize, usize, Option<usize>)> {
    let find = |f: &dyn Fn(&str) -> bool| g.columns.iter().position(|c| f(c));
    let se = find(&|c| c == "Std. err." || c == "Std. Err.")?;
    let p = find(&|c| c.starts_with("P>"))?;
    let ci = find(&|c| c.contains("interval") || c.contains("Interval"));
    if se == 0 {
        return None;
    }
    Some((se - 1, se, p, ci))
}

/// Whether every cell of column `j` that has something is a number (or a
/// "low to high" of numbers).
fn numeric_column(g: &Grid, j: usize) -> bool {
    let num = |t: &str| {
        let t = t.trim();
        !t.is_empty()
            && t.parse::<f64>().is_ok()
            && !t.chars().any(|c| c.is_alphabetic() && c != 'e' && c != 'E')
    };
    g.rows
        .iter()
        .filter_map(|r| r.cells.get(j))
        .filter(|c| !c.trim().is_empty() && c.trim() != ".")
        .all(|c| match c.split_once(" to ") {
            Some((a, b)) => num(a) && num(b),
            None => num(c),
        })
}

/// A Stata grid as a card's grid: titles said as the R cards say them; a
/// coefficient table's p made stars after the SE (the p on hover) and a term
/// whose interval reaches zero faint, as on the model card.
pub(crate) fn stata_grid(g: &Grid) -> (Vec<String>, Vec<bool>, Vec<GridRow>, bool) {
    let coef = coef_columns(g);
    // an analysis of variance's p: stars after its F, the p on hover
    let prob = if coef.is_none() {
        g.columns
            .iter()
            .position(|c| c.starts_with("Prob"))
            .filter(|p| *p > 0)
    } else {
        None
    };
    let drop = coef.map(|(_, _, p, _)| p).or(prob);
    let keep: Vec<usize> = (0..g.columns.len()).filter(|j| Some(*j) != drop).collect();
    let columns: Vec<String> = keep
        .iter()
        .filter_map(|j| g.columns.get(*j).map(|c| stata_head(c)))
        .collect();
    let numeric: Vec<bool> = keep.iter().map(|j| numeric_column(g, *j)).collect();
    let ratio = coef
        .and_then(|(est, _, _, _)| g.columns.get(est))
        .is_some_and(|c| {
            let c = c.to_lowercase();
            c.contains("ratio") || c == "irr"
        });
    let rows = g
        .rows
        .iter()
        .map(|r| {
            let cells: Vec<String> = keep
                .iter()
                .map(|j| r.cells.get(*j).cloned().unwrap_or_default())
                .collect();
            let mut row = GridRow {
                name: r.name.clone(),
                cells,
                rule_above: r.rule_above || (r.name == "Total" && prob.is_some()),
                strong: r.name == "Total",
                ..GridRow::default()
            };
            if let Some(p) = prob {
                let printed = r.cells.get(p).cloned().unwrap_or_default();
                let stars = stars_for(&printed);
                let at = keep.iter().position(|j| *j + 1 == p);
                if let (false, Some(at)) = (stars.is_empty(), at) {
                    let head = g.columns.get(p).cloned().unwrap_or_default();
                    row.stars = Some((at, stars, format!("{head} = {}", printed.trim())));
                }
            }
            if let Some((_, se, p, ci)) = coef {
                let printed = r.cells.get(p).cloned().unwrap_or_default();
                let stars = stars_for(&printed);
                let at = keep.iter().position(|j| *j == se);
                if let (false, Some(at)) = (stars.is_empty(), at) {
                    let head = g.columns.get(p).cloned().unwrap_or_default();
                    row.stars = Some((at, stars, format!("{head} = {}", printed.trim())));
                }
                let constant = matches!(r.name.as_str(), "_cons" | "/cut1" | "/cut2");
                let interval = ci.and_then(|c| r.cells.get(c)).map_or("", String::as_str);
                row.faded = !constant && reaches(interval, if ratio { 1.0 } else { 0.0 });
            }
            row
        })
        .collect();
    let square = g.rows.len() == g.columns.len()
        && g.rows.len() >= 2
        && g.rows.iter().zip(&g.columns).all(|(r, c)| r.name == *c);
    (columns, numeric, rows, square)
}

/// A fitting log's line (`Iteration 0:  Log likelihood = ...`): it stays in
/// the printout.
fn is_progress(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("Iteration ")
        || t.starts_with("Fitting ")
        || t.starts_with("Refining ")
        || t.starts_with("Rescale")
}

/// A Stata model's title as the R cards say it ("Logistic regression" is a
/// "Logistic model"); any other title as printed.
pub(crate) fn r_title(title: &str) -> String {
    match title.trim() {
        "Linear regression" => "Linear model",
        "Logistic regression" => "Logistic model",
        "Poisson regression" => "Poisson model",
        "Negative binomial regression" => "Negative binomial model",
        t => t,
    }
    .to_string()
}

/// The title a Stata printout gets when it prints none, from its command.
fn stata_title(command: &str, layout: &Layout) -> String {
    let word = command.split_whitespace().next().unwrap_or("");
    let two_way = layout.grids().any(|g| !g.over.is_empty());
    match word {
        "regress" | "reg" | "regr" | "regre" | "regres" => "Linear model",
        "summarize" | "su" | "sum" | "summ" | "summa" | "summar" | "summari" | "summariz"
        | "tabstat" => "Summary statistics",
        "tabulate" | "tab" | "ta" | "tabu" | "tabul" | "tabula" | "tabulat" | "tab1" | "tab2" => {
            if two_way {
                "Cross table"
            } else {
                "Frequency table"
            }
        }
        "correlate" | "corr" | "cor" | "corre" | "correl" | "correla" | "correlat" | "pwcorr" => {
            "Correlations"
        }
        "anova" | "anov" | "oneway" | "onewa" | "onew" => "Analysis of variance",
        "estat" if command.split_whitespace().nth(1) == Some("ic") => "Model fit",
        "lrtest" => "Likelihood-ratio test",
        _ => "Table",
    }
    .to_string()
}

/// A Stata grid as a table for Copy table and Save as CSV, with the cells as
/// they were printed.
fn stata_table(g: &Grid, title: &str) -> ResultTable {
    let numeric = (0..g.columns.len()).map(|j| numeric_column(g, j)).collect();
    ResultTable {
        title: title.to_string(),
        corner: g.corner.clone(),
        columns: g.columns.clone(),
        numeric,
        rows: g
            .rows
            .iter()
            .map(|r| (r.name.clone(), r.cells.clone()))
            .collect(),
        ..ResultTable::default()
    }
}

/// Draws a Stata-mode printout that reads as a table ([`stata_layout`]) as a
/// card: the title Stata printed (or one from the command), the figures as
/// tiles, the tables as grids, the other lines small under them. `command`
/// is the Stata line it came from.
pub fn show_stata(
    ui: &mut egui::Ui,
    pal: &Palette,
    text: &str,
    layout: &Layout,
    command: &str,
    labels: &Labels,
    salt: impl std::hash::Hash,
) {
    let id = ui.make_persistent_id(("stata-card", salt));
    let places = decimals(ui.ctx());
    let open_id = id.with("printout");
    let grids: Vec<&Grid> = layout.grids().collect();
    let coef = grids.iter().position(|g| coef_columns(g).is_some());
    // with a coefficient table, the sums of squares are in the printout only,
    // as on the model card
    let shown: Vec<&Grid> = grids
        .iter()
        .enumerate()
        .filter(|(k, g)| coef.is_none() || Some(*k) == coef || g.corner != "Source")
        .map(|(_, g)| *g)
        .collect();
    // the lines before the first table: a title and words about it
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut seen_grid = false;
    for part in &layout.parts {
        match part {
            Part::Grid(_) => seen_grid = true,
            Part::Line(l) if is_progress(l) => {}
            Part::Line(l) if seen_grid => after.push(l.trim_end().to_string()),
            Part::Line(l) => before.push(l.trim().to_string()),
        }
    }
    let title = match before.first() {
        Some(t) if !t.starts_with('(') => r_title(&before.remove(0)),
        _ => stata_title(command, layout),
    };
    // the lines under the tables, their common indent taken off
    let indent = after
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let after: Vec<String> = after
        .iter()
        .map(|l| l.get(indent..).unwrap_or(l.as_str()).to_string())
        .collect();
    let mut about: Vec<String> = Vec::new();
    if let Some(k) = coef {
        if let Some(g) = grids.get(k) {
            about.push(outcome_words(&g.corner, labels));
        }
    } else if let Some(g) = grids.first() {
        if !g.over.is_empty() {
            about.push(format!("{} by {}", g.corner, g.over));
        }
    }
    let obs = layout
        .figures
        .iter()
        .find(|(n, _)| n == "Number of obs")
        .map(|(_, v)| v.clone());
    for line in before {
        match line.strip_prefix("(obs=").and_then(|r| r.strip_suffix(')')) {
            Some(n) if obs.is_none() => about.push(format!("{n} observations")),
            Some(_) => {}
            None => about.push(line),
        }
    }
    if let Some(n) = &obs {
        about.push(format!("{n} observations"));
    }
    let copy = coef
        .and_then(|k| grids.get(k))
        .or_else(|| shown.first())
        .map(|g| stata_table(g, &title));
    title_line_named(
        ui,
        pal,
        &title,
        &about.join(" · "),
        copy.as_ref(),
        open_id,
        "Printout",
    );
    ui.add_space(4.0);
    // the figures as tiles, a model test last; its p on hover
    let mut tiles: Vec<(String, String, String)> = Vec::new();
    let mut tests: Vec<(String, String, String)> = Vec::new();
    for (name, value) in &layout.figures {
        // a test with no table: its p is a tile, as on the R test cards
        let plain = match figure_name(name) {
            None if grids.is_empty() && name.starts_with("Prob") => "p-value".to_string(),
            None => continue,
            Some(plain) => plain,
        };
        let p = layout
            .figures
            .iter()
            .find(|(n, _)| n == "Prob > F" || n == "Prob > chi2")
            .map(|(n, v)| format!("{n} = {v}"))
            .unwrap_or_default();
        let hover = if is_model_test(&plain) {
            format!("{name} = {value}   {p}")
        } else {
            format!("{name} = {value}")
        };
        let entry = (
            plain.clone(),
            cut_cell_short(value, places).to_string(),
            hover,
        );
        if is_model_test(&plain) && !grids.is_empty() {
            tests.push(entry);
        } else {
            tiles.push(entry);
        }
    }
    // in the order the model card shows them, whatever order they printed in
    let rank = |name: &str| match name {
        "R²" => 0,
        "Adjusted R²" => 1,
        "McFadden R²" => 2,
        "Residual SE" => 3,
        _ => 4,
    };
    tiles.sort_by_key(|(name, _, _)| rank(name));
    tiles.extend(tests);
    if !tiles.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (name, value, hover) in &tiles {
                tile(ui, pal, name, value).on_hover_text(hover.as_str());
            }
        });
        ui.add_space(4.0);
    }
    for (k, g) in shown.iter().enumerate() {
        let (columns, numeric, mut rows, square) = stata_grid(g);
        // a tabulation's rows are values; any other table's are variables
        if !matches!(
            stata_title(command, layout).as_str(),
            "Frequency table" | "Cross table"
        ) {
            label_rows(&mut rows, labels);
        }
        let corner = if coef.is_some() {
            ""
        } else {
            g.corner.as_str()
        };
        let spec = GridSpec {
            corner,
            columns: &columns,
            numeric: &numeric,
            rows: &rows,
            dim_diagonal: square,
        };
        grid(ui, pal, &spec, places, id.with(("grid", k)));
        if Some(k) == shown.iter().position(|s| coef_columns(s).is_some()) {
            ui.add_space(2.0);
            footnote(ui, pal, true);
        } else if rows.iter().any(|r| r.stars.is_some()) {
            ui.add_space(2.0);
            footnote(ui, pal, false);
        }
        ui.add_space(6.0);
    }
    notes(ui, pal, &after.join("\n"), places);
    if printout_open(ui, open_id) {
        printout_frame(ui, pal, text, copy.as_ref(), id);
    }
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(kind: &str, columns: &[&str], rows: &[(&str, &[&str])]) -> ResultTable {
        ResultTable {
            kind: kind.into(),
            columns: columns.iter().map(|c| (*c).to_string()).collect(),
            numeric: vec![true; columns.len()],
            rows: rows
                .iter()
                .map(|(n, c)| {
                    (
                        (*n).to_string(),
                        c.iter().map(|x| (*x).to_string()).collect(),
                    )
                })
                .collect(),
            ..ResultTable::default()
        }
    }

    #[test]
    fn a_test_has_tiles_up_to_its_p_value() {
        let mut t = table(
            "test",
            &["t", "df", "p-value", "mean in group 0", "95% CI"],
            &[(
                "",
                &["-3.767", "18.33", "0.001374", "17.15", "-11.28 to -3.21"],
            )],
        );
        assert_eq!(tile_count(&t), 3);
        t.kind = "matrix".into();
        assert_eq!(tile_count(&t), 0, "only a test has tiles");
        let none = table("test", &["W"], &[("", &["0.9"])]);
        assert_eq!(tile_count(&none), 0, "no p-value, no tiles");
    }

    #[test]
    fn titles_say_what_the_table_is() {
        let mut t = table("test", &["t"], &[("", &["1"])]);
        t.title = "Welch Two Sample t-test".into();
        t.above = "\ndata:  mpg by am\n".into();
        assert_eq!(
            title_of(&t),
            ("Welch Two Sample t-test".into(), "data:  mpg by am".into())
        );
        let c = table(
            "cross",
            &["3", "4"],
            &[("4", &["1", "8"]), ("6", &["2", "4"])],
        );
        assert_eq!(
            title_of(&c),
            ("Cross table".into(), "2 rows × 2 columns".into())
        );
        let mut a = table("anova", &["Df"], &[("wt", &["1"])]);
        a.above = "Analysis of Variance Table\n\nResponse: mpg".into();
        assert_eq!(
            title_of(&a),
            ("Analysis of variance".into(), "Outcome: mpg".into())
        );
        assert_eq!(notes_above(&a), "");
        assert_eq!(plain_head("anova", "Pr(>F)"), "p-value");
        assert_eq!(plain_head("anova", "Sum Sq"), "Sum of squares");
        assert_eq!(plain_head("coef", "Std. Error"), "SE");
        assert_eq!(plain_head("cross", "Df"), "Df", "a table's own heads stay");
        let old = table("", &["x"], &[("1", &["2"])]);
        assert_eq!(title_of(&old).0, "Table", "a table kept before kinds");
    }

    #[test]
    fn variables_are_said_with_their_labels() {
        let mut data = rcraft_rdata::Table {
            nrow: 1,
            columns: Vec::new(),
        };
        for (name, label) in [("wt", Some("Weight")), ("hp", None), ("am", Some(" "))] {
            let mut c = rcraft_rdata::Column {
                name: name.into(),
                class: "numeric".into(),
                attrs: Vec::new(),
                dropped_attrs: 0,
                data: rcraft_rdata::Data::Double(vec![1.0]),
            };
            if let Some(l) = label {
                c.attrs.push(rcraft_rdata::Attr {
                    key: "label".into(),
                    value: rcraft_rdata::AttrValue::Text(vec![Some(l.into())]),
                    names: None,
                });
            }
            data.columns.push(c);
        }
        let labels = labels_of(Some(&data));
        assert_eq!(labels.len(), 1, "a blank label is no label");
        assert_eq!(labels.get("wt").map(String::as_str), Some("Weight"));
        assert!(labels_of(None).is_empty());
        let mut rows = rows_of(&[
            ("wt".to_string(), vec!["1".to_string()]),
            ("hp".to_string(), vec!["2".to_string()]),
        ]);
        label_rows(&mut rows, &labels);
        assert_eq!(rows[0].label, "Weight");
        assert_eq!(rows[1].label, "");
        assert_eq!(outcome_words("wt", &labels), "Outcome: Weight (wt)");
        assert_eq!(outcome_words("hp", &labels), "Outcome: hp");
    }

    #[test]
    fn model_fit_and_comparison_read_as_cards() {
        let mut c = table(
            "anova",
            &["Res.Df", "RSS", "Df", "Sum of Sq", "F", "Pr(>F)", ""],
            &[
                ("1", &["30", "278.32", "", "", "", "", ""]),
                (
                    "2",
                    &["29", "195.05", "1", "83.274", "12.381", "0.001451", "**"],
                ),
            ],
        );
        c.above = "Analysis of Variance Table\n\nModel 1: mpg ~ wt\nModel 2: mpg ~ wt + hp".into();
        assert_eq!(title_of(&c).0, "Model comparison");
        assert!(notes_above(&c).contains("Model 1: mpg ~ wt"));
        let (columns, _, rows) = r_coef_grid(&c).unwrap_or_default();
        assert_eq!(
            columns,
            [
                "Residual df",
                "Residual sum of squares",
                "df",
                "Sum of squares",
                "F"
            ]
        );
        assert_eq!(rows[0].stars, None);
        assert_eq!(rows[1].stars, Some((4, "**".into(), "p = 0.001451".into())));
        assert!(!rows[1].faded, "an anova row is never faint");
        let mut r = table(
            "anova",
            &["Df", "F value", "Pr(>F)"],
            &[
                ("wt", &["1", "126", "4.488e-12"]),
                ("Residuals", &["29", "", ""]),
            ],
        );
        r.above = "Anova Table (Type II tests)\n\nResponse: mpg".into();
        assert_eq!(
            title_of(&r),
            (
                "Analysis of variance".into(),
                "Type II tests · Outcome: mpg".into()
            )
        );
        let (_, _, rows) = r_coef_grid(&r).unwrap_or_default();
        assert!(rows[1].rule_above, "the residuals sit under a line");
        assert_eq!(
            rows[0].stars,
            Some((1, "***".into(), "p = 4.488e-12".into()))
        );
        let mut lr = table("anova", &["#Df", "LogLik"], &[]);
        lr.above = "Likelihood ratio test\n\nModel 1: am ~ wt".into();
        assert_eq!(title_of(&lr).0, "Likelihood-ratio test");
        assert_eq!(plain_head("anova", "#Df"), "Parameters");
        let f = table(
            "fit",
            &["df", "AIC"],
            &[("m1", &["3", "166"]), ("m2", &["4", "156"])],
        );
        assert_eq!(title_of(&f), ("Model fit".into(), "2 models".into()));
        // Stata's analysis of variance: stars after F, Prob > F on hover
        let g = Grid {
            corner: "Source".into(),
            over: String::new(),
            columns: ["SS", "df", "MS", "F", "Prob > F"]
                .map(String::from)
                .to_vec(),
            rows: vec![
                rcraft_engine::stata_layout::Row {
                    name: "Between groups".into(),
                    cells: ["6.48", "2", "3.24", "2.53", "0.0888"]
                        .map(String::from)
                        .to_vec(),
                    rule_above: false,
                },
                rcraft_engine::stata_layout::Row {
                    name: "Total".into(),
                    cells: ["79.57", "59", "1.35", "", ""].map(String::from).to_vec(),
                    rule_above: false,
                },
            ],
        };
        let (columns, _, rows, _) = stata_grid(&g);
        assert_eq!(columns, ["SS", "df", "MS", "F"]);
        assert_eq!(
            rows[0].stars,
            Some((3, ".".into(), "Prob > F = 0.0888".into()))
        );
        assert!(rows[1].rule_above && rows[1].strong);
    }

    #[test]
    fn a_stata_coefficient_table_reads_as_the_model_card() {
        let text = "
------------------------------------------------------------------------------
           y | Coefficient  Std. err.      t    P>|t|     [95% conf. interval]
-------------+----------------------------------------------------------------
           x |   1.890566   .1522152    12.42   0.000      1.58576    2.195371
           g |     .83764   .2836558     2.95   0.005     .2696291    1.405651
           z |      .0123   .0200000     0.62   0.540     -.027000    .0516000
       _cons |   1.115055   .2005242     5.56   0.000     .7135118    1.516597
------------------------------------------------------------------------------
";
        let layout = rcraft_engine::stata_layout::read(text);
        let g = layout
            .and_then(|l| l.grids().next().cloned())
            .unwrap_or_default();
        let (columns, numeric, rows, square) = stata_grid(&g);
        assert_eq!(columns, ["Coefficient", "SE", "t", "95% CI"]);
        assert_eq!(numeric, [true, true, true, true]);
        assert!(!square);
        assert_eq!(
            rows[0].stars,
            Some((1, "***".into(), "P>|t| = 0.000".into()))
        );
        assert_eq!(rows[1].stars.as_ref().map(|s| s.1.as_str()), Some("**"));
        assert_eq!(rows[2].stars, None);
        assert!(rows[2].faded, "its interval reaches zero");
        assert!(!rows[0].faded && !rows[3].faded);
        assert_eq!(cut_number("1.58576 to 2.195371", 2), "1.59 to 2.20");
        assert_eq!(cut_number(".1522152", 2), "0.15");
    }

    #[test]
    fn stata_figures_are_named_as_the_r_cards_name_them() {
        assert_eq!(figure_name("R-squared").as_deref(), Some("R²"));
        assert_eq!(figure_name("Root MSE").as_deref(), Some("Residual SE"));
        assert_eq!(figure_name("F(2, 57)").as_deref(), Some("F test"));
        assert_eq!(figure_name("Pr(|T| > |t|)").as_deref(), Some("p-value"));
        assert_eq!(figure_name("Number of obs"), None);
        assert_eq!(figure_name("Prob > F"), None);
        assert_eq!(stata_head("[95% conf. interval]"), "95% CI");
        assert_eq!(stata_head("[90% conf. interval]"), "90% CI");
        assert_eq!(stata_head("Std. dev."), "SD");
        assert_eq!(stars_for("0.049"), "*");
        assert_eq!(stars_for("0.20"), "");
        assert_eq!(r_title("Logistic regression"), "Logistic model");
        assert_eq!(
            r_title("Two-sample t test with equal variances"),
            "Two-sample t test with equal variances"
        );
        assert!(is_progress("Iteration 0:  Log likelihood = -41.588831"));
    }

    #[test]
    fn a_data_frame_summary_reads_as_measures() {
        let t = table(
            "summary",
            &["     mpg", "     cyl"],
            &[
                ("", &["Min.   :10.40  ", "Min.   :4.000  "]),
                ("", &["Max.   :33.90  ", "Max.   :8.000  "]),
            ],
        );
        let g = summary_grid(&t);
        assert_eq!(
            g,
            Some(vec![
                (
                    "Min.".to_string(),
                    vec!["10.40".to_string(), "4.000".to_string()]
                ),
                (
                    "Max.".to_string(),
                    vec!["33.90".to_string(), "8.000".to_string()]
                ),
            ])
        );
        // a factor's counts do not line up: the cells stay as R wrote them
        let f = table("summary", &["a", "b"], &[("", &["Min.   :1  ", "x:3  "])]);
        assert_eq!(summary_grid(&f), None);
    }

    #[test]
    fn an_r_coefficient_table_reads_as_the_model_card() {
        let t = table(
            "model",
            &["Estimate", "Std. Error", "t-value", "Pr(>|t|)", ""],
            &[
                ("(Intercept)", &["1.2", "0.3", "4.0", "0.20", ""]),
                ("value", &["0.11", "0.01", "9.29", "< 2.2e-16", "***"]),
                ("capital", &["0.31", "0.20", "1.55", "0.0781", "."]),
            ],
        );
        let g = r_coef_grid(&t);
        assert!(g.is_some());
        let (columns, _, rows) = g.unwrap_or_default();
        assert_eq!(columns, ["Coefficient", "SE", "t"]);
        assert_eq!(rows[1].stars, Some((1, "***".into(), "p < 2.2e-16".into())));
        assert_eq!(rows[2].stars, Some((1, ".".into(), "p = 0.0781".into())));
        assert!(!rows[0].faded && !rows[1].faded && rows[2].faded);
        // no stars column printed: the stars come from the p
        let s = table(
            "model",
            &["Value", "Std. Error", "z", "p"],
            &[("age", &["-0.01", "0.007", "-1.76", "0.0027"])],
        );
        let (columns, _, rows) = r_coef_grid(&s).unwrap_or_default();
        assert_eq!(columns, ["Coefficient", "SE", "z"]);
        assert_eq!(rows[0].stars, Some((1, "**".into(), "p = 0.0027".into())));
        // no SE column: no coefficient grid
        assert!(r_coef_grid(&table("model", &["a"], &[("x", &["1"])])).is_none());
        let mut m = table("model", &["coef"], &[]);
        m.corner = "Surv(time, status)".into();
        m.title = "Cox model".into();
        assert_eq!(
            title_of(&m),
            ("Cox model".into(), "Outcome: Surv(time, status)".into())
        );
    }
}
