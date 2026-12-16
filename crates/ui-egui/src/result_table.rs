//! A table in Results (P2.3): a data frame, matrix or table a command returned,
//! or the table inside a larger print (`summary(lm(...))`'s coefficients, an
//! anova table), drawn as a grid of R's own formatted cells, numbers on the
//! right, with R's text around it above and below. Copy puts an HTML table on
//! the clipboard (a formatted table in Word) with the tab-separated cells
//! beside it (cells in a spreadsheet or a plain editor); Save as CSV. R's
//! printed text stays in the log and the script.
//!
//! Numbers are shown with the decimals chosen in Preferences (2 to 5; 2
//! unless chosen): longer numbers are cut to that many places, never padded,
//! so each number is printed once. Copy and Save take R's cells as they are.

use crate::platform::PickLater;
use std::borrow::Cow;

use eframe::egui::{self, RichText};
use rcraft_engine::ResultTable;

use crate::look::Palette;
use crate::prefs::{DEFAULT_DECIMALS, MAX_DECIMALS, MIN_DECIMALS};

/// Rows drawn in Results; Copy and Save take them all.
pub const SHOWN_ROWS: usize = 200;

/// Where the number of decimals Results shows is kept for the frame.
fn decimals_id() -> egui::Id {
    egui::Id::new("rcraft-decimals")
}

/// Sets how many decimals tables in Results show (2 to 5).
pub fn set_decimals(ctx: &egui::Context, n: u8) {
    let n = n.clamp(MIN_DECIMALS, MAX_DECIMALS);
    ctx.data_mut(|d| d.insert_temp(decimals_id(), n));
}

/// How many decimals tables in Results show.
pub(crate) fn decimals(ctx: &egui::Context) -> usize {
    let n = ctx
        .data(|d| d.get_temp::<u8>(decimals_id()))
        .unwrap_or(DEFAULT_DECIMALS)
        .clamp(MIN_DECIMALS, MAX_DECIMALS);
    usize::from(n)
}

/// Draws `table`. `salt` tells this table's widgets from other tables'.
pub fn show(ui: &mut egui::Ui, pal: &Palette, table: &ResultTable, salt: impl std::hash::Hash) {
    let id = ui.make_persistent_id(("result-table", salt));
    let places = decimals(ui.ctx());
    around(ui, pal, &table.above, places);
    header(ui, pal, table, id);
    grid(ui, pal, table, id, places);
    if table.rows.len() > SHOWN_ROWS {
        ui.label(
            RichText::new(format!(
                "First {SHOWN_ROWS} of {} rows shown; Copy and Save as CSV take them all.",
                table.rows.len()
            ))
            .small()
            .italics()
            .color(pal.dim),
        );
    }
    around(ui, pal, &table.below, places);
}

/// The line over a table: its title, Copy and Save as CSV, and what they did.
pub(crate) fn header(ui: &mut egui::Ui, pal: &Palette, table: &ResultTable, id: egui::Id) {
    ui.horizontal(|ui| {
        if !table.title.is_empty() {
            ui.label(RichText::new(&table.title).strong().color(pal.text));
        }
        if ui
            .small_button("Copy")
            .on_hover_text("Copy the table; it pastes as cells into a spreadsheet or a document")
            .clicked()
        {
            copy_table(ui, table, id);
        }
        if ui.small_button("Save as CSV…").clicked() {
            let note = save_csv(table);
            ui.data_mut(|d| d.insert_temp(id, note));
        }
        settle_copy(ui, table, id);
        if let Some(note) = ui.data(|d| d.get_temp::<String>(id)) {
            ui.label(RichText::new(note).small().color(pal.dim));
        }
    });
}

/// Copies `table`: the HTML table, with the cells as plain text beside it;
/// plain text alone if the clipboard will not take HTML. What it did is kept
/// under `id` for the line to show.
pub(crate) fn copy_table(ui: &mut egui::Ui, table: &ResultTable, id: egui::Id) {
    let note = match copy_html(table) {
        Ok(()) => "Copied.".to_string(),
        Err(_) => {
            ui.ctx().copy_text(table.tsv());
            "Copied as text.".to_string()
        }
    };
    ui.data_mut(|d| {
        d.insert_temp(id, note);
        d.insert_temp(egui::Id::new("last-table-copy"), id);
    });
}

/// The browser's clipboard answers after the click: if it refused the
/// table copied last under `id`, the cells go as plain text instead, and
/// the note under `id` says so. Call it before showing that note.
pub(crate) fn settle_copy(ui: &mut egui::Ui, table: &ResultTable, id: egui::Id) {
    let waiting = ui.data(|d| {
        d.get_temp::<egui::Id>(egui::Id::new("last-table-copy")) == Some(id)
            && d.get_temp::<String>(id).as_deref() == Some("Copied.")
    });
    if waiting && crate::platform::take_copy_problem().is_some() {
        ui.ctx().copy_text(table.tsv());
        ui.data_mut(|d| d.insert_temp(id, "Copied as text.".to_string()));
    }
}

/// Draws the grid of `table`, as R printed it.
fn grid(ui: &mut egui::Ui, pal: &Palette, table: &ResultTable, id: egui::Id, places: usize) {
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new(id.with("grid"))
                .striped(true)
                .spacing([14.0, 2.0])
                .show(ui, |ui| {
                    cell(ui, &table.corner, pal.dim, true, false);
                    for (name, numeric) in table.columns.iter().zip(&table.numeric) {
                        cell(ui, name, pal.text, true, *numeric);
                    }
                    ui.end_row();
                    for (name, cells) in table.rows.iter().take(SHOWN_ROWS) {
                        cell(ui, name, pal.dim, false, false);
                        for (value, numeric) in cells.iter().zip(&table.numeric) {
                            let color = if value == "NA" { pal.dim } else { pal.text };
                            let shown = if *numeric {
                                cut_cell(value, places)
                            } else {
                                Cow::Borrowed(value.as_str())
                            };
                            cell(ui, &shown, color, false, *numeric);
                        }
                        ui.end_row();
                    }
                });
        });
}

/// R's text above or below a table, as R printed it (blank lines at its ends
/// left out), its numbers cut to `places` decimals.
pub(crate) fn around(ui: &mut egui::Ui, pal: &Palette, text: &str, places: usize) {
    let text = cut_text(text, places);
    let text = text.trim_matches(['\n', '\r']);
    if text.trim().is_empty() {
        return;
    }
    ui.add(
        egui::Label::new(RichText::new(text).monospace().color(pal.text))
            .wrap_mode(egui::TextWrapMode::Extend),
    );
}

/// `v` with `places` decimals, or `None` when that would hide it: a number
/// that is not zero but would show as zero keeps R's digits.
fn cut(v: f64, places: usize) -> Option<String> {
    if !v.is_finite() {
        return None;
    }
    let shown = format!("{v:.places$}");
    let zero = shown
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.');
    if zero && v != 0.0 {
        None
    } else {
        Some(shown)
    }
}

/// A number cell as R printed it, cut to `places` decimals when it has more.
/// Whole numbers, words, `NA`, `<` values and e-notation stay as R wrote them.
pub(crate) fn cut_cell(text: &str, places: usize) -> Cow<'_, str> {
    let t = text.trim();
    if !t.contains('.') || t.contains(['e', 'E']) || t.starts_with('<') {
        return Cow::Borrowed(text);
    }
    let has = t.split_once('.').map_or(0, |(_, f)| f.len());
    if has <= places {
        return Cow::Borrowed(text);
    }
    match t.parse::<f64>().ok().and_then(|v| cut(v, places)) {
        Some(shown) => Cow::Owned(shown),
        None => Cow::Borrowed(text),
    }
}

/// Like [`cut_cell`], but a number that is not zero and would show as zero
/// gets just enough digits to show: two significant ones (0.001793 reads
/// 0.0018), not all of R's. The model grids use it so every row is short.
pub(crate) fn cut_cell_short(text: &str, places: usize) -> Cow<'_, str> {
    let cut = cut_cell(text, places);
    let t = cut.trim();
    if t.contains(['e', 'E']) || t.starts_with('<') || !t.contains('.') {
        return cut;
    }
    let Some(v) = t.parse::<f64>().ok().filter(|v| v.is_finite() && *v != 0.0) else {
        return cut;
    };
    let (_, fraction) = t.split_once('.').unwrap_or((t, ""));
    let shown = format!("{v:.places$}");
    let zero = shown
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.');
    if fraction.len() <= places || !zero {
        return cut;
    }
    // the zeros after the point, then two digits
    let lead = fraction.chars().take_while(|c| *c == '0').count();
    let want = lead + 2;
    let out = format!("{v:.want$}");
    Cow::Owned(out.trim_end_matches('0').trim_end_matches('.').to_string())
}

/// R's lines around a table with every number of more than `places` decimals
/// cut to that many. Shorter and whole numbers, numbers in e-notation or
/// inside names, and R's significance legend stay as R wrote them.
fn cut_text(text: &str, places: usize) -> Cow<'_, str> {
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    for line in text.split_inclusive('\n') {
        if line.contains("Signif. codes") {
            out.push_str(line);
            continue;
        }
        let cut = cut_line(line, places);
        changed |= matches!(cut, Cow::Owned(_));
        out.push_str(&cut);
    }
    if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(text)
    }
}

/// One line of [`cut_text`].
fn cut_line(line: &str, places: usize) -> Cow<'_, str> {
    let chars: Vec<char> = line.chars().collect();
    let joined = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '.' || c == '_');
    let mut out = String::with_capacity(line.len());
    let mut changed = false;
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let before = i.checked_sub(1).and_then(|b| chars.get(b).copied());
        if !c.is_ascii_digit() || joined(before) {
            out.push(c);
            i += 1;
            continue;
        }
        let mut j = i;
        while chars.get(j).is_some_and(char::is_ascii_digit) {
            j += 1;
        }
        let mut k = j;
        if chars.get(j) == Some(&'.') {
            k = j + 1;
            while chars.get(k).is_some_and(char::is_ascii_digit) {
                k += 1;
            }
        }
        let token: String = chars
            .get(i..k)
            .map(|s| s.iter().collect())
            .unwrap_or_default();
        let long = k > j + 1 + places;
        let shown = if long && !joined(chars.get(k).copied()) {
            token.parse::<f64>().ok().and_then(|v| cut(v, places))
        } else {
            None
        };
        match shown {
            Some(shown) => {
                out.push_str(&shown);
                changed = true;
            }
            None => out.push_str(&token),
        }
        i = k.max(i + 1);
    }
    if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(line)
    }
}

fn copy_html(table: &ResultTable) -> Result<(), String> {
    crate::platform::copy_html(&table.html(), &table.tsv())
}

fn cell(ui: &mut egui::Ui, text: &str, color: egui::Color32, strong: bool, right: bool) {
    let mut rich = RichText::new(text).monospace().color(color);
    if strong {
        rich = rich.strong();
    }
    let label = egui::Label::new(rich).wrap_mode(egui::TextWrapMode::Extend);
    if right {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(label);
        });
    } else {
        ui.add(label);
    }
}

/// Asks where to save, writes the CSV, and says what happened.
fn save_csv(table: &ResultTable) -> String {
    let name = if table.title.is_empty() {
        "table.csv".to_string()
    } else {
        format!("{}.csv", file_stem(&table.title))
    };
    let Some(path) = crate::platform::FileDialog::new()
        .set_file_name(name)
        .add_filter("CSV (comma-separated)", &["csv"])
        .save_file_or_name()
    else {
        return String::new();
    };
    match crate::platform::write_file(&path, table.csv().as_bytes()) {
        Ok(()) => format!("Saved {}.", path.display()),
        Err(e) => format!("Could not save: {e}"),
    }
}

/// A title as a file name: letters, digits, `-` and `_`, other characters as `_`.
fn file_stem(title: &str) -> String {
    let stem: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    if stem.is_empty() {
        "table".into()
    } else {
        stem
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_makes_a_safe_file_name() {
        assert_eq!(file_stem("By group: a/b"), "By_group__a_b");
        assert_eq!(file_stem(""), "table");
        assert_eq!(file_stem("é"), "é");
        assert_eq!(file_stem(&"x".repeat(100)).len(), 60);
    }

    #[test]
    fn numbers_are_cut_never_padded() {
        assert_eq!(cut_cell("0.123456", 2), "0.12");
        assert_eq!(cut_cell("  -3.14159", 3), "-3.142");
        assert_eq!(cut_cell("1.5", 4), "1.5", "never padded");
        assert_eq!(cut_cell("12", 2), "12");
        for kept in ["NA", "2.2e-16", "<2e-16", "1.0E5", "abc", "1.2.3"] {
            assert_eq!(cut_cell(kept, 2), kept);
        }
        // a small number that is not zero keeps R's digits
        assert_eq!(cut_cell("0.000123", 2), "0.000123");
        // the model grids shorten it to two significant digits
        assert_eq!(cut_cell_short("0.001793", 2), "0.0018");
        assert_eq!(cut_cell_short("0.002018", 2), "0.002");
        assert_eq!(cut_cell_short("-0.000123", 2), "-0.00012");
        assert_eq!(cut_cell_short("0.346641", 2), "0.35");
        assert_eq!(cut_cell_short("3.934", 2), "3.93");
        assert_eq!(cut_cell_short("0.000000", 2), "0.00");
        assert_eq!(cut_cell_short("12", 2), "12");
        assert_eq!(cut_cell("0.000000", 2), "0.00");
        assert_eq!(cut_cell("0.004", 2), "0.004");
        assert!(matches!(cut_cell("1.25", 2), Cow::Borrowed(_)));
    }

    #[test]
    fn text_around_a_table_is_cut_with_care() {
        let r = "Residual standard error: 3.04589 on 30 degrees of freedom\n\
                 Multiple R-squared:  0.75283,\tAdjusted R-squared:  0.74459 \n\
                 F-statistic: 91.375 on 1 and 30 DF,  p-value: 1.294e-10\n";
        assert_eq!(
            cut_text(r, 2),
            "Residual standard error: 3.05 on 30 degrees of freedom\n\
             Multiple R-squared:  0.75,\tAdjusted R-squared:  0.74 \n\
             F-statistic: 91.38 on 1 and 30 DF,  p-value: 1.294e-10\n"
        );
        let legend = "Signif. codes:  0 '***' 0.001 '**' 0.01 '*' 0.05 '.' 0.1 ' ' 1\n";
        assert_eq!(cut_text(legend, 2), legend);
        // names with digits, short numbers and e-notation stay
        for kept in ["x1.2345 and var_0.12345", "mean 1.5", "2.123456e-05", ""] {
            assert_eq!(cut_text(kept, 2), kept);
        }
        assert_eq!(cut_text("t = -2.345678", 3), "t = -2.346");
        assert_eq!(cut_text("p = 0.000412", 2), "p = 0.000412");
    }
}
