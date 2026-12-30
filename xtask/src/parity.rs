//! `cargo xtask parity`: the browser edition's parity list (P8.5, Phase 6).
//!
//! `docs/web-parity.md` says, for every menu item, window, pane and catalog
//! dialog, whether it works the same in the browser edition, with a limit, or
//! on the desktop only. The part between the two marker lines is written by
//! this task; the rest of the file is prose and stays as written.
//!
//! * Menu items are found in the window's own source (`menu_bar` in
//!   `crates/ui-egui/src/app.rs`), windows by their titles, and dialogs by the
//!   catalog (`all_specs`). Each menu item and window needs a row in the tables
//!   below, and a row with nothing to match is stale: both fail the check, so a
//!   new menu item or window cannot appear without a decision.
//! * A "limited" or "desktop only" row must say why (and, for limited, what to
//!   do instead). A dialog is "desktop only" or "limited" only through
//!   `rcraft_catalog::NO_BROWSER_BUILD`, the list of R packages webR cannot
//!   provide, so a dialog turns "same" to "limited" only with that reason.
//! * `cargo xtask parity` writes the file; `--check` (ci runs it) fails when the
//!   file is out of date.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use rcraft_catalog::{all_specs, no_browser_build, NO_BROWSER_CHOICE};

use crate::{root, Result};

const DOC: &str = "docs/web-parity.md";
const BEGIN: &str =
    "<!-- parity:begin: written by `cargo xtask parity`, edit xtask/src/parity.rs -->";
const END: &str = "<!-- parity:end -->";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Same,
    Limited,
    Desktop,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Same => "Same",
            Kind::Limited => "Limited",
            Kind::Desktop => "Desktop only",
        }
    }
}

/// One decision: what the browser edition does with `item`.
struct Row {
    item: &'static str,
    kind: Kind,
    /// What the browser does; required unless the row is plain "same".
    note: &'static str,
}

const fn same(item: &'static str, note: &'static str) -> Row {
    Row {
        item,
        kind: Kind::Same,
        note,
    }
}

const fn limited(item: &'static str, note: &'static str) -> Row {
    Row {
        item,
        kind: Kind::Limited,
        note,
    }
}

const fn desktop(item: &'static str, note: &'static str) -> Row {
    Row {
        item,
        kind: Kind::Desktop,
        note,
    }
}

/// Every item of the menu bar (the bar's own source lists them; the dialogs
/// that fill the menus come from the catalog and have rows of their own).
const MENU_ROWS: &[Row] = &[
    limited("File > Use my file…", "Pick a file and answer the questions on the next step (a browser cannot open a file by itself). Feather needs `arrow`, which webR lacks; a packed file over 64 MB must be unpacked first. See \"Opening data files\""),
    same("File > Example data…", ""),
    same("File > Practice data…", ""),
    limited("File > Run do-file…", "Pick the do-file and the files it reads together, or a folder or a zip. A data file over 64 MB inside a folder is not found beside the do-file"),
    limited("File > Open a folder…", "Browser only: a folder cannot be looked into, so its files are all given to R, keeping their layout, and its do-file opens"),
    limited("File > Open script…", "Pick a file; it is read into the Script pane"),
    limited("File > Save script", "Downloads a fresh copy under the script's name (`script.R` if new): a browser cannot ask where to save"),
    limited("File > Save script as…", "Downloads under the name typed"),
    limited("File > Save session as…", "Downloads the R script, Quarto or R Markdown file"),
    same("File > Open project…", "A project is one `.zip` in the browser; a folder zipped by hand opens too"),
    desktop("File > Open recent project", "Projects are not folders in a browser, so there is no list of them; open the `.zip` again. The item is not shown"),
    same("File > Save project…", "Downloads one `.zip` with the project's script, objects, log, package list and plan"),
    same("File > Save session as Quarto project…", "Downloads one `.zip` with `_quarto.yml` and the document"),
    desktop("File > Quit", "A page cannot close itself; close the tab. The item is not shown"),
    same("Edit > Clear results", ""),
    limited("Edit > Copy session log", "Needs the browser to allow the clipboard; if it refuses, the text is selected so it can be copied by hand"),
    limited("Edit > Copy session as script", "Same as Copy session log"),
    limited("Edit > Preferences…", "Kept in the browser's storage for the page. The package snapshot row (a dated CRAN snapshot) is not shown, since webR has none"),
    same("Edit > Accent", ""),
    same("Edit > Appearance", ""),
    same("Statistics > Plan my analysis…", "The plan is worked out in the page; nothing is sent"),
    limited("Graphs > Export plot…", "Downloads the PNG, SVG or PDF"),
    limited("Packages > Find and install…", "Searches webR's own list (names and versions, no titles), fetched when the user presses Download; install asks first"),
    limited("Packages > Installed packages…", "Lists what webR's R has, with what this page installed. There is no Update all: each visit fetches a package fresh from webR's site"),
    limited("Packages > Project package list…", "Kept in the project's `.zip`; installs come from webR's package site, and last until the page is closed or reloaded"),
    desktop("Packages > Packages from another R version…", "A browser has one R, so there is no other version to copy from"),
    desktop("Packages > Plugins…", "A plugin is a `.toml` file in a folder of RCraft's own, which a page does not have. The item is not shown. On hold: keeping plugins in the browser's storage"),
    desktop("Packages > Reload plugins", "As Plugins. The item is not shown"),
    same("Session > Stop the running command", "Interrupts R as on desktop when the host sends the two cross-origin headers; without them it restarts R"),
    same("Session > Restart R", "Starts a fresh R in a new worker; objects kept in the browser's storage are offered back"),
    desktop("Session > Working folder…", "R in a browser has one folder of its own (`/home/web_user`). The item is not shown, and the folder in the status bar is not clickable"),
    same("Session > New R session", "Each session is its own copy of webR (about 70 MB each)"),
    same("Session > Rename this session…", ""),
    same("Session > Close this session…", ""),
    same("Help > RCraft manual", "The pictures are fetched from the site the first time a page shows one"),
    same("Help > Search R help…", "The help pages of webR's R"),
    same("Help > Vignettes and package manuals…", "Package manuals are saved as PDF in the page"),
    limited("Help > Find data…", "Links open in a new tab, only on a click"),
    same("Help > Stata and R: what differs…", ""),
    limited("Help > Feedback and ideas…", "Notes are kept in this browser, for this page only (clearing the site's data forgets them); Copy all puts them on the clipboard"),
];

/// Every window RCraft draws by title; `source` below finds them.
const WINDOW_ROWS: &[Row] = &[
    same("Restore your last session?", "Browser only: offered after a reload or a closed tab, from the browser's storage"),
    same("Save the script?", ""),
    same("Close session", ""),
    same("Rename session", ""),
    limited("Feedback and ideas", "Notes are kept in this browser; see the menu row"),
    same("Help", "The manual, R help and package manuals; Save as PDF is made in the page"),
    limited("Use my file", "Two steps: pick the file, then answer. See \"Opening data files\""),
    limited("Packages", "Four tabs and a task-views card: Find, Installed, Project list and Other sources; Task views, Bioconductor, GitHub and \"From another R\" say desktop only, with why"),
    same("Plan my analysis", ""),
    desktop("Plugins", "See the menu row. Not reachable in the browser"),
    same("Numbers in Results", "Asked on a first visit"),
    limited("Preferences", "See the menu row"),
    limited("Find data", "Links open in a new tab, only on a click"),
];

/// Panes and windows that are not drawn from one title.
const PANE_ROWS: &[Row] = &[
    same("Dialogs (one for every catalog entry)", "One window code and one list of dialogs serve both editions; a dialog that needs a package webR lacks says desktop only (the dialog table below)"),
    same("Script pane, Command window, History", "Stata mode and Tab completion included"),
    same("Variables and Objects tabs", ""),
    limited("Data tab (the data view and editor)", "Same table, with R's memory for the whole table at about 4 times its size in the page; above 300 MB a table stays in R and the view says so"),
    same("Results pane, model cards, the Visualizations shelf, Compare models", ""),
    limited("Graph tab", "Save, Export and Copy download or use the clipboard; see \"Results\""),
    limited("Run do-file window", "Same window; the files it reads come in with it (several files, a folder or a zip)"),
    same("Stata mode (translator and corpus)", "Runs through R; the first Stata line asks for `dplyr` once per page"),
];

/// The R behind a dialog, by what its packages allow in a browser.
fn dialog_row(spec: &rcraft_rcodegen::dialog::Spec) -> (Kind, String) {
    let mut blocked_styles = 0;
    let mut why = String::new();
    for style in spec.styles {
        let mut needed = spec.packages(*style);
        needed.sort_unstable();
        needed.dedup();
        let blockers = no_browser_build(&needed);
        if blockers.is_empty() {
            continue;
        }
        blocked_styles += 1;
        if why.is_empty() {
            let names: Vec<&str> = blockers.iter().map(|(p, _)| *p).collect();
            let reason = blockers.first().map_or("", |(_, w)| *w);
            why = format!("needs {}: {reason}", names.join(", "));
        }
    }
    if blocked_styles == 0 {
        if let Some((_, widget, value, why)) = NO_BROWSER_CHOICE
            .iter()
            .find(|(entry, ..)| *entry == spec.entry)
        {
            return (
                Kind::Limited,
                format!("the choice {widget} = {value} does not run in the browser: {why}"),
            );
        }
        (Kind::Same, String::new())
    } else if blocked_styles == spec.styles.len() {
        (Kind::Desktop, why)
    } else {
        (Kind::Limited, format!("one style {why}"))
    }
}

pub fn run(check_only: bool) -> Result {
    let app = read("crates/ui-egui/src/app.rs")?;
    let windows = window_titles(&ui_sources()?);
    let found = menu_items(&app)?;
    check_rows(&found, &windows)?;

    let generated = render(&found);
    let path = root().join(DOC);
    let current = fs::read_to_string(&path)
        .map_err(|e| format!("{DOC}: {e}"))?
        .replace("\r\n", "\n");
    let next = splice(&current, &generated)?;
    if check_only {
        if current != next {
            return Err(format!("{DOC} is out of date; run `cargo xtask parity`"));
        }
        println!("parity: {DOC} is up to date");
    } else {
        fs::write(&path, next).map_err(|e| format!("could not write {DOC}: {e}"))?;
        println!("parity: wrote {DOC}");
    }
    Ok(())
}

fn read(rel: &str) -> Result<String> {
    fs::read_to_string(root().join(rel)).map_err(|e| format!("{rel}: {e}"))
}

/// Every `.rs` file of the window crate, as one text.
fn ui_sources() -> Result<String> {
    let mut text = String::new();
    let mut dirs = vec![root().join("crates/ui-egui/src")];
    while let Some(dir) = dirs.pop() {
        let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                text.push_str(&read_path(&path)?);
                text.push('\n');
            }
        }
    }
    Ok(text)
}

fn read_path(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The string literal that starts right after `at` (past spaces and line
/// breaks), if the text there is one.
fn literal_at(text: &str, at: usize) -> Option<String> {
    let rest = text.get(at..)?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
    None
}

/// Where each `needle` starts in `text`.
fn positions(text: &str, needle: &str) -> Vec<usize> {
    text.match_indices(needle).map(|(i, _)| i).collect()
}

/// The menu bar's items, as `"File > Use my file…"`, in the order of the
/// source: the named buttons and submenus of `menu_bar`, so the menus the
/// catalog fills in (dialogs) and the loops over labels are not here.
fn menu_items(app: &str) -> Result<Vec<String>> {
    let start = app
        .find("fn menu_bar(")
        .ok_or("app.rs has no menu_bar function")?;
    let end = app
        .get(start..)
        .and_then(|t| t.find("fn status_bar("))
        .map(|i| i + start)
        .ok_or("app.rs has no status_bar function after menu_bar")?;
    let body = app.get(start..end).unwrap_or_default();

    // (offset, kind of match, text after it)
    let mut hits: Vec<(usize, bool, String)> = Vec::new();
    for i in positions(body, "menu_button(") {
        if let Some(name) = literal_at(body, i + "menu_button(".len()) {
            hits.push((i, true, name));
        }
    }
    for needle in [".button(", "Button::new("] {
        for i in positions(body, needle) {
            if let Some(name) = literal_at(body, i + needle.len()) {
                hits.push((i, false, name));
            }
        }
    }
    hits.sort_by_key(|h| h.0);

    let indent_of = |at: usize| -> usize {
        let line_start = body
            .get(..at)
            .and_then(|t| t.rfind('\n'))
            .map_or(0, |i| i + 1);
        body.get(line_start..at)
            .map_or(0, |t| t.len() - t.trim_start().len())
    };
    let mut items = Vec::new();
    let mut top = String::new();
    // the open submenu and the indent of the line that opened it
    let mut sub: Option<(String, usize)> = None;
    let mut top_indent = 0;
    for (at, is_menu, name) in hits {
        let indent = indent_of(at);
        if let Some((_, sub_indent)) = &sub {
            if indent <= *sub_indent {
                sub = None;
            }
        }
        if is_menu {
            if top.is_empty() || indent <= top_indent {
                top = name;
                top_indent = indent;
                sub = None;
            } else {
                items.push(format!("{top} > {name}"));
                sub = Some((name, indent));
            }
        } else if let Some((s, _)) = &sub {
            items.push(format!("{top} > {s} > {name}"));
        } else if !top.is_empty() {
            items.push(format!("{top} > {name}"));
        }
    }
    Ok(items)
}

/// The titles of the windows drawn with a literal title.
fn window_titles(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for needle in ["Window::new(", "window_title(ctx, "] {
        for i in positions(src, needle) {
            if let Some(t) = literal_at(src, i + needle.len()) {
                if !out.contains(&t) {
                    out.push(t);
                }
            }
        }
    }
    out
}

fn check_rows(found: &[String], windows: &[String]) -> Result {
    let mut problems: Vec<String> = Vec::new();
    for row in MENU_ROWS.iter().chain(WINDOW_ROWS).chain(PANE_ROWS) {
        if row.kind != Kind::Same && row.note.trim().is_empty() {
            problems.push(format!(
                "\"{}\" is {} and needs a note saying why and what to do instead",
                row.item,
                row.kind.label()
            ));
        }
    }
    for item in found {
        if !MENU_ROWS.iter().any(|r| r.item == item) {
            problems.push(format!(
                "menu item \"{item}\" has no row in xtask/src/parity.rs (MENU_ROWS): say same, limited or desktop only"
            ));
        }
    }
    for row in MENU_ROWS {
        if !found.iter().any(|f| f == row.item) {
            problems.push(format!(
                "MENU_ROWS has \"{}\", which is not in the menu bar any more",
                row.item
            ));
        }
    }
    for title in windows {
        if !WINDOW_ROWS.iter().any(|r| r.item == title) {
            problems.push(format!(
                "window \"{title}\" has no row in xtask/src/parity.rs (WINDOW_ROWS)"
            ));
        }
    }
    for row in WINDOW_ROWS {
        if !windows.iter().any(|w| w == row.item) {
            problems.push(format!(
                "WINDOW_ROWS has \"{}\", which no window is titled any more",
                row.item
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

fn table(out: &mut String, head: &str, rows: &[Row]) {
    let _ = writeln!(out, "| {head} | Status | In the browser |\n|---|---|---|");
    for r in rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            r.item,
            r.kind.label(),
            cell(r.note)
        );
    }
    out.push('\n');
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn render(found: &[String]) -> String {
    let mut specs = all_specs();
    specs.sort_by_key(|s| s.menu);
    let dialogs: Vec<(&str, Kind, String)> = specs
        .iter()
        .map(|s| {
            let (kind, why) = dialog_row(s);
            (s.menu, kind, why)
        })
        .collect();

    let count = |rows: &[Row], k: Kind| rows.iter().filter(|r| r.kind == k).count();
    let count_dialogs = |k: Kind| dialogs.iter().filter(|d| d.1 == k).count();
    let mut out = String::new();
    out.push_str(BEGIN);
    out.push_str("\n\n## Every menu item, window and dialog\n\n");
    out.push_str(
        "Written by `cargo xtask parity` (ci checks that it is current). **Same**: the same code runs and \
         gives the same result. **Limited**: it works, with the limit and the equivalent given. **Desktop only**: \
         the browser cannot do it, and says so with the reason.\n\n",
    );
    out.push_str("| | Same | Limited | Desktop only |\n|---|---:|---:|---:|\n");
    for (name, rows) in [
        ("Menu items", MENU_ROWS),
        ("Windows", WINDOW_ROWS),
        ("Panes", PANE_ROWS),
    ] {
        let _ = writeln!(
            out,
            "| {name} ({}) | {} | {} | {} |",
            rows.len(),
            count(rows, Kind::Same),
            count(rows, Kind::Limited),
            count(rows, Kind::Desktop)
        );
    }
    let _ = writeln!(
        out,
        "| Dialogs ({}) | {} | {} | {} |\n",
        dialogs.len(),
        count_dialogs(Kind::Same),
        count_dialogs(Kind::Limited),
        count_dialogs(Kind::Desktop)
    );
    let _ = found;
    out.push_str("### Menu items\n\n");
    table(&mut out, "Menu item", MENU_ROWS);
    out.push_str("### Windows\n\n");
    table(&mut out, "Window", WINDOW_ROWS);
    out.push_str("### Panes\n\n");
    table(&mut out, "Pane", PANE_ROWS);
    out.push_str(
        "### Dialogs\n\nOne row for every dialog of the catalog. A dialog is **Desktop only** when every \
         style it can write needs an R package webR has no build of (`NO_BROWSER_BUILD` in \
         `crates/catalog/src/lib.rs`), and **Limited** when only some styles do.\n\n",
    );
    out.push_str("| Dialog | Status | In the browser |\n|---|---|---|\n");
    for (menu, kind, why) in &dialogs {
        let _ = writeln!(out, "| {menu} | {} | {} |", kind.label(), cell(why));
    }
    out.push('\n');
    out.push_str(END);
    out.push('\n');
    out
}

/// `doc` with the part between the markers replaced by `generated` (added at
/// the end when the markers are not there yet).
fn splice(doc: &str, generated: &str) -> Result<String> {
    match (doc.find(BEGIN), doc.find(END)) {
        (Some(a), Some(b)) if a < b => {
            let after = b + END.len();
            let tail = doc
                .get(after..)
                .unwrap_or_default()
                .trim_start_matches('\n');
            let head = doc.get(..a).unwrap_or_default();
            Ok(format!(
                "{head}{generated}{}{tail}",
                if tail.is_empty() { "" } else { "\n" }
            ))
        }
        (None, None) => Ok(format!("{}\n\n{generated}", doc.trim_end())),
        _ => Err(format!(
            "{DOC} has only one of the two parity marker lines (or in the wrong order)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
fn menu_bar(&self) {
            ui.menu_button("File", |ui| {
                if ui.button("Use my file…").clicked() {}
                if ui
                    .button("Open project…")
                    .clicked()
                {}
                ui.menu_button("Open recent project", |ui| {
                    if ui.button(label).clicked() {}
                    if ui.button("Clear list").clicked() {}
                });
                if ui.button("Quit").clicked() {}
            });
            ui.menu_button("Session", |ui| {
                ui.add_enabled(x, egui::Button::new("Close this session…"));
            });
}
fn status_bar() {}
"#;

    #[test]
    fn menu_items_are_read_from_the_bar() {
        let items = menu_items(SAMPLE).unwrap_or_default();
        assert_eq!(
            items,
            [
                "File > Use my file…",
                "File > Open project…",
                "File > Open recent project",
                "File > Open recent project > Clear list",
                "File > Quit",
                "Session > Close this session…",
            ]
        );
    }

    #[test]
    fn window_titles_are_read_from_the_source() {
        let src = r#"egui::Window::new("Help") x; look::window_title(ctx, "Preferences") egui::Window::new(title)"#;
        assert_eq!(window_titles(src), ["Help", "Preferences"]);
    }

    #[test]
    fn a_missing_or_stale_row_fails() {
        let mut found: Vec<String> = MENU_ROWS.iter().map(|r| r.item.to_string()).collect();
        let windows: Vec<String> = WINDOW_ROWS.iter().map(|r| r.item.to_string()).collect();
        assert!(check_rows(&found, &windows).is_ok());
        found.push("File > A new item".into());
        let err = check_rows(&found, &windows).unwrap_err();
        assert!(err.contains("A new item"), "{err}");
        found.pop();
        found.pop();
        let err = check_rows(&found, &windows).unwrap_err();
        assert!(err.contains("not in the menu bar"), "{err}");
    }

    #[test]
    fn every_limit_says_why() {
        for row in MENU_ROWS.iter().chain(WINDOW_ROWS).chain(PANE_ROWS) {
            assert!(
                row.kind == Kind::Same || !row.note.trim().is_empty(),
                "{}",
                row.item
            );
        }
    }

    #[test]
    fn the_generated_part_replaces_only_itself() {
        let doc = format!("# Title\n\nprose\n\n{BEGIN}\nold\n{END}\n\nafter\n");
        let new = splice(&doc, &format!("{BEGIN}\nnew\n{END}\n")).unwrap_or_default();
        assert!(new.contains("prose") && new.contains("new") && new.contains("after"));
        assert!(!new.contains("old"));
        // a second splice changes nothing
        assert_eq!(
            splice(&new, &format!("{BEGIN}\nnew\n{END}\n")).unwrap_or_default(),
            new
        );
        // no markers yet: added at the end
        let first = splice("# T\n", &format!("{BEGIN}\nx\n{END}\n")).unwrap_or_default();
        assert!(first.starts_with("# T") && first.contains("x"));
    }

    #[test]
    fn dialogs_needing_a_missing_package_are_marked() {
        let specs = all_specs();
        let rows: Vec<(Kind, String)> = specs.iter().map(|s| dialog_row(s)).collect();
        assert!(rows.iter().any(|(k, _)| *k == Kind::Desktop));
        assert!(rows.iter().any(|(k, _)| *k == Kind::Same));
        for (kind, why) in &rows {
            assert!(*kind == Kind::Same || !why.is_empty());
        }
    }
}
