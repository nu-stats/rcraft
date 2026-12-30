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

use crate::look::{self, Palette};
use crate::result_table::{
    copy_table, cut_cell_short, cut_text, decimals, save_csv, settle_copy, SHOWN_ROWS,
};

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
        "anova" => (named("Analysis of variance"), outcome_line(&table.above)),
        "coef" => (named("Coefficients"), String::new()),
        _ => (named("Table"), size),
    }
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
                !t.is_empty() && !t.starts_with("Analysis of") && !t.starts_with("Response: ")
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => table.above.clone(),
    }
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
    if !matches!(kind, "anova" | "coef") {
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
        "Estimate" => "Coefficient",
        "Std. Error" => "SE",
        "t value" => "t",
        "z value" => "z",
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
            "Hide R's printout"
        } else {
            "R's printout ›"
        };
        if crate::model_results::hot(
            ui,
            RichText::new(words).color(pal.link),
            true,
            "R's own text, with every digit",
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
fn tile(ui: &mut egui::Ui, pal: &Palette, name: &str, value: &str) {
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
        });
}

/// R's lines around a grid, small and dim, numbers cut to `places`.
fn notes(ui: &mut egui::Ui, pal: &Palette, text: &str, places: usize) {
    let text = cut_text(text, places);
    let text = text.trim_matches(['\n', '\r']);
    if text.trim().is_empty() {
        return;
    }
    ui.add(
        egui::Label::new(RichText::new(text).small().color(pal.dim))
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

/// The grid: `columns` over `rows`, numbers right-aligned in a block centered
/// under each title, as the model card draws its coefficients. `dim_diagonal`
/// draws a correlation matrix's ones faint.
#[allow(clippy::too_many_arguments)]
fn grid(
    ui: &mut egui::Ui,
    pal: &Palette,
    corner: &str,
    columns: &[String],
    numeric: &[bool],
    rows: &[(String, Vec<String>)],
    places: usize,
    dim_diagonal: bool,
    id: egui::Id,
) {
    let faint = look::mix(pal.text, pal.canvas, 45);
    let shown: Vec<(String, Vec<String>)> = rows
        .iter()
        .take(SHOWN_ROWS)
        .map(|(name, cells)| {
            let cells = cells
                .iter()
                .zip(numeric.iter().chain(std::iter::repeat(&false)))
                .map(|(c, num)| {
                    if *num {
                        cut_cell_short(c, places).trim().to_string()
                    } else {
                        c.trim().to_string()
                    }
                })
                .collect();
            (name.clone(), cells)
        })
        .collect();
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.fonts(|f| f.glyph_width(&mono, '0')).max(1.0);
    let small = egui::TextStyle::Small.resolve(ui.style());
    let len = |s: &str| s.chars().count();
    let chars: Vec<usize> = (0..columns.len())
        .map(|j| {
            shown
                .iter()
                .map(|(_, cells)| cells.get(j).map_or(0, |c| len(c)))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let title_widths: Vec<f32> = columns
        .iter()
        .map(|t| ui.fonts(|f| f.layout_no_wrap(t.clone(), small.clone(), pal.dim).size().x))
        .collect();
    let width = |j: usize| {
        let body = glyph * chars.get(j).copied().unwrap_or(0) as f32;
        body.max(title_widths.get(j).copied().unwrap_or(0.0))
            .max(40.0)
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
                    ui.label(RichText::new(corner).small().strong().color(pal.dim));
                    for (j, title) in columns.iter().enumerate() {
                        let w = title_widths.get(j).copied().unwrap_or(0.0);
                        block(ui, width(j), (width(j) - w) / 2.0, |ui| {
                            ui.label(RichText::new(title).small().strong().color(pal.dim))
                        });
                    }
                    ui.end_row();
                    for (i, (name, cells)) in shown.iter().enumerate() {
                        let total = is_total(name);
                        if total {
                            // the thin line above a total row, across the grid
                            let y = ui.cursor().top() - 5.0;
                            let left = ui.min_rect().left();
                            let right = ui.max_rect().right().max(left);
                            ui.painter().hline(
                                left..=right,
                                y,
                                egui::Stroke::new(1.0_f32, pal.line()),
                            );
                        }
                        let rich = |text: &str, color| {
                            let r = RichText::new(text).monospace().color(color);
                            if total {
                                r.strong()
                            } else {
                                r
                            }
                        };
                        ui.label(rich(name, pal.text));
                        for (j, text) in cells.iter().enumerate() {
                            let color = if text == "NA" || (dim_diagonal && i == j) {
                                faint
                            } else {
                                pal.text
                            };
                            let num = numeric.get(j).copied().unwrap_or(false);
                            let w = width(j);
                            let body = glyph * chars.get(j).copied().unwrap_or(0) as f32;
                            let lead = if num {
                                (w - body) / 2.0
                                    + glyph
                                        * chars
                                            .get(j)
                                            .copied()
                                            .unwrap_or(0)
                                            .saturating_sub(len(text))
                                            as f32
                            } else {
                                0.0
                            };
                            block(ui, w, lead, |ui| ui.label(rich(text, color)));
                        }
                        ui.end_row();
                    }
                });
        });
    if rows.len() > SHOWN_ROWS {
        ui.label(
            RichText::new(format!(
                "First {SHOWN_ROWS} of {} rows shown; Copy table takes them all.",
                rows.len()
            ))
            .small()
            .italics()
            .color(pal.dim),
        );
    }
}

/// Draws a table R returned as a card. `printed` is R's own text for it.
pub fn show_table(
    ui: &mut egui::Ui,
    pal: &Palette,
    table: &ResultTable,
    printed: &str,
    salt: impl std::hash::Hash,
) {
    let id = ui.make_persistent_id(("result-card", salt));
    let places = decimals(ui.ctx());
    let open_id = id.with("printout");
    let (title, about) = title_of(table);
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
    match summary_grid(table) {
        Some(summary) => {
            let numeric = vec![true; table.columns.len()];
            let columns: Vec<String> = table.columns.iter().map(|c| c.trim().to_string()).collect();
            grid(ui, pal, "", &columns, &numeric, &summary, places, false, id);
        }
        None if !columns.is_empty() => {
            let cor = table.kind == "cor";
            grid(
                ui,
                pal,
                &table.corner,
                &columns,
                &numeric,
                &rows,
                places,
                cor,
                id,
            );
        }
        None => {}
    }
    ui.add_space(2.0);
    notes(ui, pal, &table.below, places);
    if printout_open(ui, open_id) {
        printout_frame(ui, pal, printed, Some(table), id);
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
}
