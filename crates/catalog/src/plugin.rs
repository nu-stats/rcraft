//! Dialog-spec plugins (P9.1): a menu entry for any R function, written as a
//! text file instead of Rust. One TOML file in the plugins folder is one
//! dialog: its menu path, what it does, the packages it needs, its widgets and
//! a code template. A [`PluginSpec`] is the same kind of dialog as a built-in
//! [`rcraft_rcodegen::dialog::Spec`] (both are a [`Dialog`]), so the window
//! draws it with the same code and the same checks.
//!
//! ```toml
//! menu = "Statistics > My tools > Robust regression"
//! about = "Robust linear regression with MASS::rlm"
//! needs = ["MASS"]
//! code = "{out} <- MASS::rlm({y} ~ {x}, data = {data})\nsummary({out})"
//!
//! [[widget]]
//! kind = "variable"
//! name = "y"
//! label = "Outcome"
//! filter = "numeric"
//! ```
//!
//! The format, in short (the full page is `docs/plugins.md`):
//!
//! - Top level keys: `menu` (required, `"Menu > ... > Name"`, the first part one
//!   of [`MENUS`]), `about`, `needs` (R packages) and `code` (required).
//! - `{name}` in `code` is filled in from the widget of that name; `{data}` is
//!   always the data frame the dialog works on; `{name:string}` writes a
//!   variable or data frame as an R string (`"my value"`) instead of a name;
//!   `{{` and `}}` are literal braces. A `{` that does not start `{name}` is
//!   plain R.
//! - `[[widget]]` kinds: `data` (another data frame of the workspace),
//!   `variable`, `variables`, `number`, `text`, `choice`, `check`, `output`.
//!
//! Everything a person chooses or types reaches R through the same quoting
//! the built-in dialogs use (names in backticks when R needs them, text as an
//! R string), so a column called `home town` is safe. A file that is wrong is
//! refused with the line it is wrong on; it never stops the others loading.
//!
//! The widgets and package lists are leaked once each (interned), because
//! [`Widget`] holds `'static` text. A file is at most [`MAX_FILE_BYTES`] and has
//! at most [`MAX_WIDGETS`] widgets, and equal text is shared, so reloading
//! the plugins over and over does not grow memory.

use std::collections::BTreeSet;
use std::fmt;
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rcraft_rcodegen::dialog::{
    Args, Dialog, Opt, Problem, Style, TextDefault, TextRule, VarKind, Widget,
};
use rcraft_rcodegen::{r_name, r_string};
use toml_edit::{ArrayOfTables, Document, Item, Table};

/// The menus a plugin may add to, as the first part of its `menu`.
pub const MENUS: &[&str] = &["Data", "Statistics", "Graphs", "Reports", "Packages"];

/// The most a plugin file may hold (bytes); a larger file is refused.
pub const MAX_FILE_BYTES: u64 = 64 * 1024;
/// The most widgets one plugin may have.
pub const MAX_WIDGETS: usize = 40;
const MAX_CODE_CHARS: usize = 20_000;
const MAX_OPTIONS: usize = 60;
const MAX_NEEDS: usize = 12;
const MAX_TEXT: usize = 200;

/// Menu paths that belong to the app but are not dialogs.
const RESERVED_MENUS: &[&str] = &[
    "Packages > Find and install",
    "Packages > Installed packages",
    "Packages > Project package list",
    "Packages > Packages from another R version",
    "Packages > Reload plugins",
];

/// What is wrong with a plugin file, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginError {
    /// The line of the file (the first is 1).
    pub line: usize,
    pub message: String,
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

fn error(line: usize, message: impl Into<String>) -> PluginError {
    PluginError {
        line,
        message: message.into(),
    }
}

/// How a widget's value goes into the code.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Fill {
    /// A column, as a name (`NULL` when optional and none is chosen).
    Variable,
    /// Columns, each a name, joined by `join`.
    Variables { join: String },
    /// Another data frame, as a name.
    Frame,
    /// A number, as typed.
    Number,
    /// Text as an R string.
    TextString,
    /// Text as an R expression, as typed.
    TextExpression,
    /// Text as a name.
    TextName,
    /// A choice's value, as the file wrote it.
    Choice,
    /// `TRUE` or `FALSE`.
    Check,
    /// The name of what the code makes.
    Output,
}

impl Fill {
    /// Whether `{name:string}` means something for it.
    fn can_be_a_string(&self) -> bool {
        matches!(self, Fill::Variable | Fill::Variables { .. } | Fill::Frame)
    }
}

/// One piece of the code template.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    /// The data frame the dialog works on.
    Data,
    /// The widget at this position, as a name or (`{name:string}`) as an R
    /// string.
    Field(usize, bool),
}

/// A dialog read from a plugin file.
#[derive(Clone, Debug)]
pub struct PluginSpec {
    /// The file it came from (its name only), for messages.
    pub file: String,
    entry: String,
    menu: String,
    about: String,
    needs: &'static [&'static str],
    widgets: &'static [Widget],
    fills: Vec<Fill>,
    parts: Vec<Part>,
    uses_data: bool,
}

impl PluginSpec {
    /// Reads and checks one plugin file. `file` is its name, for messages.
    pub fn parse(file: &str, text: &str) -> Result<PluginSpec, PluginError> {
        parse(file, text)
    }

    /// Where it sits, as a path of names: `["Statistics", "My tools", "Robust"]`.
    pub fn path(&self) -> Vec<&str> {
        self.menu.split(" > ").collect()
    }

    /// Whether it works on a data frame (it has a variable or data frame widget
    /// or its code uses `{data}`); otherwise it opens without one.
    pub fn needs_data(&self) -> bool {
        self.uses_data
    }
}

impl Dialog for PluginSpec {
    fn entry(&self) -> &str {
        &self.entry
    }
    fn menu(&self) -> &str {
        &self.menu
    }
    fn about(&self) -> &str {
        &self.about
    }
    fn widgets(&self) -> &[Widget] {
        self.widgets
    }
    fn needs(&self) -> &[&'static str] {
        self.needs
    }
    fn styles(&self) -> &[Style] {
        &[Style::Base]
    }
    fn check(&self, _: &Args) -> Vec<Problem> {
        Vec::new()
    }
    fn code(&self, a: &Args, _: Style) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Text(t) => out.push_str(t),
                Part::Data => out.push_str(&a.data()),
                Part::Field(i, string) => {
                    let (Some(w), Some(fill)) = (self.widgets.get(*i), self.fills.get(*i)) else {
                        continue;
                    };
                    out.push_str(&fill_in(a, w.id(), fill, *string));
                }
            }
        }
        out
    }
}

fn fill_in(a: &Args, id: &str, fill: &Fill, string: bool) -> String {
    match fill {
        Fill::Variable if string => a.var_string(id).unwrap_or_else(|| "NULL".into()),
        Fill::Variable => a.var(id).unwrap_or_else(|| "NULL".into()),
        Fill::Variables { .. } if string => {
            let names: Vec<String> = a.vars(id).into_iter().map(r_string).collect();
            if names.is_empty() {
                "NULL".into()
            } else {
                format!("c({})", names.join(", "))
            }
        }
        Fill::Variables { join } => {
            let names: Vec<String> = a.vars(id).into_iter().map(r_name).collect();
            if names.is_empty() {
                "NULL".into()
            } else {
                names.join(join)
            }
        }
        Fill::Frame if string => r_string(a.var_text(id)),
        Fill::Frame => r_name(a.var_text(id)),
        Fill::Number => a.number(id).to_string(),
        Fill::TextString => r_string(a.choice(id)),
        Fill::TextExpression => a.expr(id).to_string(),
        Fill::TextName | Fill::Output => a.name(id),
        Fill::Choice => a.choice(id).to_string(),
        Fill::Check => if a.flag(id) { "TRUE" } else { "FALSE" }.to_string(),
    }
}

// ---------------------------------------------------------------------
// text that lives for the whole run, shared when equal

struct Pool<T: 'static>(Mutex<Vec<&'static [T]>>);

impl<T: PartialEq + 'static> Pool<T> {
    const fn new() -> Self {
        Pool(Mutex::new(Vec::new()))
    }

    fn get(&self, items: Vec<T>) -> &'static [T] {
        let mut pool = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = pool.iter().find(|s| ***s == *items.as_slice()) {
            return found;
        }
        let leaked: &'static [T] = Box::leak(items.into_boxed_slice());
        pool.push(leaked);
        leaked
    }
}

static WIDGETS: Pool<Widget> = Pool::new();
static OPTIONS: Pool<Opt> = Pool::new();
static KINDS: Pool<VarKind> = Pool::new();
static NAMES: Pool<&'static str> = Pool::new();

fn leak(s: &str) -> &'static str {
    static STRINGS: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut pool = STRINGS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = pool.get(s) {
        return found;
    }
    let leaked: &'static str = Box::leak(s.to_string().into_boxed_str());
    pool.insert(leaked);
    leaked
}

// ---------------------------------------------------------------------
// reading the file

struct Source<'a> {
    text: &'a str,
}

impl Source<'_> {
    /// The line of byte `offset` (the first line is 1).
    fn line(&self, offset: usize) -> usize {
        let before = self.text.as_bytes().get(..offset).unwrap_or(&[]);
        1 + before.iter().filter(|b| **b == b'\n').count()
    }

    fn at(&self, span: Option<Range<usize>>) -> usize {
        span.map_or(1, |s| self.line(s.start))
    }

    fn item(&self, item: &Item) -> usize {
        self.at(item.span())
    }

    fn key(&self, table: &Table, key: &str) -> usize {
        table
            .get_key_value(key)
            .map_or_else(|| self.at(table.span()), |(k, _)| self.at(k.span()))
    }

    /// A text value: `None` when the key is not there.
    fn text<'t>(&self, table: &'t Table, key: &str) -> Result<Option<&'t str>, PluginError> {
        match table.get(key) {
            None => Ok(None),
            Some(item) => item
                .as_str()
                .map(Some)
                .ok_or_else(|| error(self.item(item), format!("`{key}` must be text in quotes."))),
        }
    }

    fn flag(&self, table: &Table, key: &str) -> Result<Option<bool>, PluginError> {
        match table.get(key) {
            None => Ok(None),
            Some(item) => item
                .as_bool()
                .map(Some)
                .ok_or_else(|| error(self.item(item), format!("`{key}` must be true or false."))),
        }
    }

    fn count(&self, table: &Table, key: &str) -> Result<Option<usize>, PluginError> {
        match table.get(key) {
            None => Ok(None),
            Some(item) => item
                .as_integer()
                .and_then(|n| usize::try_from(n).ok())
                .map(Some)
                .ok_or_else(|| {
                    error(
                        self.item(item),
                        format!("`{key}` must be a whole number, 0 or more."),
                    )
                }),
        }
    }

    /// Keys the table may have; any other is refused (a typo would otherwise
    /// be silently ignored).
    fn only(&self, table: &Table, allowed: &[&str], what: &str) -> Result<(), PluginError> {
        for (key, _) in table.iter() {
            if !allowed.contains(&key) {
                return Err(error(
                    self.key(table, key),
                    format!(
                        "`{key}` is not a key of {what}; its keys are {}.",
                        allowed
                            .iter()
                            .map(|k| format!("`{k}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            }
        }
        Ok(())
    }
}

fn parse(file: &str, text: &str) -> Result<PluginSpec, PluginError> {
    let src = Source { text };
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(error(
            1,
            format!("the file is larger than {} KB.", MAX_FILE_BYTES / 1024),
        ));
    }
    let doc = Document::parse(text).map_err(|e| {
        let line = e.span().map_or(1, |s| src.line(s.start));
        error(line, e.message().to_string())
    })?;
    let root = doc
        .as_item()
        .as_table()
        .ok_or_else(|| error(1, "not a TOML table."))?;
    src.only(
        root,
        &["menu", "about", "needs", "code", "widget"],
        "a plugin file",
    )?;

    // the menu path
    let menu_item = root.get("menu").ok_or_else(|| {
        error(
            1,
            "`menu` is missing, e.g. menu = \"Statistics > My tools > Robust regression\".",
        )
    })?;
    let menu_text = menu_item
        .as_str()
        .ok_or_else(|| error(src.item(menu_item), "`menu` must be text in quotes."))?;
    let menu_line = src.item(menu_item);
    let parts: Vec<&str> = menu_text.split('>').map(str::trim).collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty() || p.chars().count() > 60) {
        return Err(error(
            menu_line,
            "`menu` is the menu and the entry's name, joined by \" > \", e.g. \"Statistics > Robust regression\".",
        ));
    }
    if parts.iter().any(|p| p.chars().any(char::is_control)) {
        return Err(error(menu_line, "`menu` cannot hold control characters."));
    }
    let top = parts.first().copied().unwrap_or_default();
    if !MENUS.contains(&top) {
        return Err(error(
            menu_line,
            format!(
                "`menu` must start with one of {}, not {top}.",
                MENUS.join(", ")
            ),
        ));
    }
    let menu = parts.join(" > ");
    let entry = parts.last().copied().unwrap_or_default().to_string();

    let about = src.text(root, "about")?.unwrap_or_default();
    if about.chars().count() > 400 || about.chars().any(char::is_control) {
        return Err(error(
            src.key(root, "about"),
            "`about` is one line of at most 400 characters.",
        ));
    }

    let needs = read_needs(&src, root)?;

    // the widgets
    let mut widgets: Vec<Widget> = Vec::new();
    let mut fills: Vec<Fill> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    match root.get("widget") {
        None => {}
        Some(Item::ArrayOfTables(tables)) => {
            read_widgets(&src, tables, &mut widgets, &mut fills, &mut names)?;
        }
        Some(other) => {
            return Err(error(
                src.item(other),
                "widgets are written as [[widget]] blocks, one for each.",
            ));
        }
    }

    // the code
    let code_item = root.get("code").ok_or_else(|| {
        error(
            1,
            "`code` is missing: the R that runs, with {name} for each widget.",
        )
    })?;
    let code = code_item
        .as_str()
        .ok_or_else(|| error(src.item(code_item), "`code` must be text in quotes."))?;
    if code.trim().is_empty() {
        return Err(error(src.item(code_item), "`code` is empty."));
    }
    if code.chars().count() > MAX_CODE_CHARS {
        return Err(error(
            src.item(code_item),
            format!("`code` is longer than {MAX_CODE_CHARS} characters."),
        ));
    }
    // where in the file a place of the code is, for the messages
    let code_span = code_item.span();
    let raw_code = code_span.clone().and_then(|s| text.get(s));
    let code_start = code_span.as_ref().map_or(0, |s| s.start);
    let line_in_code = |needle: &str| -> usize {
        raw_code
            .and_then(|raw| raw.find(needle))
            .map_or_else(|| src.item(code_item), |at| src.line(code_start + at))
    };
    let mut used = vec![false; widgets.len()];
    let mut parts_out: Vec<Part> = Vec::new();
    let mut uses_data = false;
    for piece in parse_template(code) {
        match piece {
            Piece::Text(t) => parts_out.push(Part::Text(t)),
            Piece::Name(name, None) if name == "data" => {
                uses_data = true;
                parts_out.push(Part::Data);
            }
            Piece::Name(name, modifier) => {
                let written = match &modifier {
                    Some(m) => format!("{{{name}:{m}}}"),
                    None => format!("{{{name}}}"),
                };
                let Some(i) = names.iter().position(|n| *n == name) else {
                    return Err(error(
                        line_in_code(&written),
                        format!(
                            "{written} in `code` has no widget called {name}. Add a [[widget]] with name = \"{name}\", or write {{{{{name}}}}} for the braces themselves."
                        ),
                    ));
                };
                let string = match modifier.as_deref() {
                    None => false,
                    Some("string") if fills.get(i).is_some_and(Fill::can_be_a_string) => true,
                    Some("string") => {
                        return Err(error(
                            line_in_code(&written),
                            format!(
                                "{written}: only a variable, variables or data widget can be written as a string."
                            ),
                        ));
                    }
                    Some(other) => {
                        return Err(error(
                            line_in_code(&written),
                            format!("{written}: `:{other}` is not known; the only one is :string."),
                        ));
                    }
                };
                if let Some(u) = used.get_mut(i) {
                    *u = true;
                }
                parts_out.push(Part::Field(i, string));
            }
        }
    }
    if let Some(i) = used.iter().position(|u| !u) {
        let name = names.get(i).cloned().unwrap_or_default();
        return Err(error(
            widget_line(&src, root, i),
            format!("the widget {name} is not used: put {{{name}}} in `code`."),
        ));
    }
    uses_data |= widgets.iter().any(|w| {
        matches!(
            w,
            Widget::Variable { .. } | Widget::Variables { .. } | Widget::Frame { .. }
        )
    });

    Ok(PluginSpec {
        file: file.to_string(),
        entry,
        menu,
        about: about.to_string(),
        needs,
        widgets: WIDGETS.get(widgets),
        fills,
        parts: parts_out,
        uses_data,
    })
}

/// The line of the `index`-th `[[widget]]`.
fn widget_line(src: &Source, root: &Table, index: usize) -> usize {
    root.get("widget")
        .and_then(Item::as_array_of_tables)
        .and_then(|t| t.get(index))
        .map_or(1, |t| src.at(t.span()))
}

fn read_needs(src: &Source, root: &Table) -> Result<&'static [&'static str], PluginError> {
    let Some(item) = root.get("needs") else {
        return Ok(&[]);
    };
    let line = src.item(item);
    let array = item.as_array().ok_or_else(|| {
        error(
            line,
            "`needs` is a list of R package names, e.g. [\"MASS\"].",
        )
    })?;
    if array.len() > MAX_NEEDS {
        return Err(error(
            line,
            format!("`needs` lists at most {MAX_NEEDS} packages."),
        ));
    }
    let mut out: Vec<&'static str> = Vec::new();
    for value in array {
        let name = value
            .as_str()
            .ok_or_else(|| error(line, "`needs` is a list of R package names in quotes."))?;
        if !is_package_name(name) {
            return Err(error(line, format!("{name} is not an R package name.")));
        }
        if !out.contains(&leak(name)) {
            out.push(leak(name));
        }
    }
    Ok(NAMES.get(out))
}

/// An R package name: letters, digits and dots, starting with a letter.
fn is_package_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.len() <= 60
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

/// A widget's name: what `{name}` in the code refers to.
fn is_widget_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.len() <= 32
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The widget kinds a plugin may use, with what each fills in. The parser's
/// messages and `docs/coverage.md` both read this list.
pub const WIDGET_KINDS: &[(&str, &str)] = &[
    ("data", "another data frame of the workspace, as a name"),
    ("variable", "one column, as a name"),
    ("variables", "several columns, each a name, joined"),
    ("number", "a number, as typed"),
    ("text", "text as an R string, an R expression or a name"),
    ("choice", "the chosen option's value, as written"),
    ("check", "TRUE or FALSE"),
    ("output", "the name the result is put in"),
];

/// What `{...}` may be in a plugin's `code`, with what it fills in.
pub const PLACEHOLDERS: &[(&str, &str)] = &[
    (
        "{name}",
        "what the widget called `name` holds, quoted for R",
    ),
    (
        "{data}",
        "the data frame the dialog works on; needs no widget",
    ),
    (
        "{name:string}",
        "a variable, variables or data widget written as an R string",
    ),
    ("{{ and }}", "a literal { and }"),
];

/// The version of the plugin file format, for the compatibility list. A new
/// kind of widget, key or placeholder that older files cannot use raises it.
pub const FORMAT_VERSION: u32 = 1;

fn kinds_text() -> String {
    WIDGET_KINDS
        .iter()
        .map(|(k, _)| *k)
        .collect::<Vec<_>>()
        .join(", ")
}

fn read_widgets(
    src: &Source,
    tables: &ArrayOfTables,
    widgets: &mut Vec<Widget>,
    fills: &mut Vec<Fill>,
    names: &mut Vec<String>,
) -> Result<(), PluginError> {
    if tables.len() > MAX_WIDGETS {
        return Err(error(
            1,
            format!("a plugin has at most {MAX_WIDGETS} widgets."),
        ));
    }
    for table in tables {
        let at = src.at(table.span());
        let kind = src.text(table, "kind")?.ok_or_else(|| {
            error(
                at,
                format!("this widget has no `kind`: one of {}.", kinds_text()),
            )
        })?;
        let name = src.text(table, "name")?.ok_or_else(|| {
            error(
                at,
                "this widget has no `name`: what {name} in `code` refers to.",
            )
        })?;
        let name_line = src.key(table, "name");
        if !is_widget_name(name) {
            return Err(error(
                name_line,
                format!(
                    "{name} is not a usable name: letters, digits and _, starting with a letter."
                ),
            ));
        }
        if name == "data" {
            return Err(error(
                name_line,
                "data is always the data frame the dialog works on; choose another name.",
            ));
        }
        if names.iter().any(|n| n == name) {
            return Err(error(name_line, format!("two widgets are called {name}.")));
        }
        let id = leak(name);
        let label = src.text(table, "label")?.unwrap_or(name);
        if label.chars().count() > MAX_TEXT || label.chars().any(char::is_control) {
            return Err(error(src.key(table, "label"), "`label` is one short line."));
        }
        let hint = src.text(table, "hint")?.unwrap_or_default();
        if hint.chars().count() > MAX_TEXT * 2 || hint.chars().any(char::is_control) {
            return Err(error(src.key(table, "hint"), "`hint` is one short line."));
        }
        let (label, hint) = (leak(label), leak(hint));
        let (widget, fill) = match kind {
            "data" => {
                src.only(table, &["kind", "name", "label", "hint"], "a data widget")?;
                (Widget::Frame { id, label, hint }, Fill::Frame)
            }
            "variable" => {
                src.only(
                    table,
                    &["kind", "name", "label", "hint", "filter", "required"],
                    "a variable widget",
                )?;
                let kinds = read_filter(src, table)?;
                let required = src.flag(table, "required")?.unwrap_or(true);
                (
                    Widget::Variable {
                        id,
                        label,
                        kinds,
                        required,
                        hint,
                    },
                    Fill::Variable,
                )
            }
            "variables" => {
                src.only(
                    table,
                    &["kind", "name", "label", "hint", "filter", "min", "join"],
                    "a variables widget",
                )?;
                let kinds = read_filter(src, table)?;
                let min = src.count(table, "min")?.unwrap_or(1);
                let join = src.text(table, "join")?.unwrap_or(" + ");
                if join.chars().count() > 10 || join.contains(['\n', '\r']) {
                    return Err(error(
                        src.key(table, "join"),
                        "`join` is a short separator such as \", \" or \" + \".",
                    ));
                }
                (
                    Widget::Variables {
                        id,
                        label,
                        kinds,
                        min,
                        hint,
                    },
                    Fill::Variables {
                        join: join.to_string(),
                    },
                )
            }
            "number" => {
                src.only(
                    table,
                    &["kind", "name", "label", "hint", "default"],
                    "a number widget",
                )?;
                let default = match table.get("default") {
                    None => String::new(),
                    Some(item) => {
                        let line = src.item(item);
                        let t = item
                            .as_integer()
                            .map(|n| n.to_string())
                            .or_else(|| item.as_float().map(|f| f.to_string()))
                            .or_else(|| item.as_str().map(str::to_string))
                            .ok_or_else(|| error(line, "`default` must be a number."))?;
                        if !t.trim().parse::<f64>().is_ok_and(f64::is_finite) {
                            return Err(error(line, format!("{t} is not a number.")));
                        }
                        t.trim().to_string()
                    }
                };
                (
                    Widget::Text {
                        id,
                        label,
                        default: fixed(&default),
                        rule: TextRule::Number,
                        hint,
                    },
                    Fill::Number,
                )
            }
            "text" => {
                src.only(
                    table,
                    &["kind", "name", "label", "hint", "default", "as"],
                    "a text widget",
                )?;
                let default = src.text(table, "default")?.unwrap_or_default();
                if default.chars().count() > MAX_TEXT || default.contains(['\n', '\r']) {
                    return Err(error(
                        src.key(table, "default"),
                        "`default` is one short line.",
                    ));
                }
                let (rule, fill) = match src.text(table, "as")?.unwrap_or("string") {
                    "string" => (TextRule::Any, Fill::TextString),
                    "expression" => (TextRule::Expression, Fill::TextExpression),
                    "name" => (TextRule::Name, Fill::TextName),
                    other => {
                        return Err(error(
                            src.key(table, "as"),
                            format!("`as` is string, expression or name, not {other}."),
                        ));
                    }
                };
                (
                    Widget::Text {
                        id,
                        label,
                        default: fixed(default),
                        rule,
                        hint,
                    },
                    fill,
                )
            }
            "choice" => {
                src.only(
                    table,
                    &["kind", "name", "label", "hint", "options", "default"],
                    "a choice widget",
                )?;
                read_choice(src, table, id, label, hint)?
            }
            "check" => {
                src.only(
                    table,
                    &["kind", "name", "label", "hint", "default"],
                    "a check widget",
                )?;
                let default = src.flag(table, "default")?.unwrap_or(false);
                (
                    Widget::Check {
                        id,
                        label,
                        default,
                        hint,
                    },
                    Fill::Check,
                )
            }
            "output" => {
                src.only(
                    table,
                    &["kind", "name", "label", "hint", "default"],
                    "an output widget",
                )?;
                let default = src.text(table, "default")?.unwrap_or("result");
                if default.trim().is_empty()
                    || default.chars().count() > 60
                    || default.contains(['\n', '\r'])
                {
                    return Err(error(
                        src.key(table, "default"),
                        "`default` is the name the result starts with.",
                    ));
                }
                (
                    Widget::Text {
                        id,
                        label,
                        default: fixed(default),
                        rule: TextRule::Name,
                        hint,
                    },
                    Fill::Output,
                )
            }
            other => {
                return Err(error(
                    src.key(table, "kind"),
                    format!(
                        "{other} is not a widget kind; the kinds are {}.",
                        kinds_text()
                    ),
                ));
            }
        };
        widgets.push(widget);
        fills.push(fill);
        names.push(name.to_string());
    }
    Ok(())
}

fn fixed(text: &str) -> TextDefault {
    if text.is_empty() {
        TextDefault::Empty
    } else {
        TextDefault::Fixed(leak(text))
    }
}

/// The column kinds a `filter` allows: one word or a list; empty for any.
fn read_filter(src: &Source, table: &Table) -> Result<&'static [VarKind], PluginError> {
    let Some(item) = table.get("filter") else {
        return Ok(&[]);
    };
    let line = src.item(item);
    let words: Vec<&str> = if let Some(w) = item.as_str() {
        vec![w]
    } else if let Some(array) = item.as_array() {
        array.iter().filter_map(|v| v.as_str()).collect()
    } else {
        Vec::new()
    };
    if words.is_empty() {
        return Err(error(
            line,
            "`filter` is a kind of variable (numeric, text, factor, logical, date, any) or a list of them.",
        ));
    }
    let mut kinds: Vec<VarKind> = Vec::new();
    for word in words {
        let kind = match word {
            "any" => return Ok(&[]),
            "numeric" | "number" => VarKind::Number,
            "text" | "string" | "character" => VarKind::Text,
            "factor" => VarKind::Factor,
            "logical" => VarKind::Logical,
            "date" => VarKind::Date,
            other => {
                return Err(error(
                    line,
                    format!(
                        "{other} is not a kind of variable: numeric, text, factor, logical, date or any."
                    ),
                ));
            }
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    Ok(KINDS.get(kinds))
}

/// A choice's options: strings, or `{ value = "...", label = "..." }`.
fn read_choice(
    src: &Source,
    table: &Table,
    id: &'static str,
    label: &'static str,
    hint: &'static str,
) -> Result<(Widget, Fill), PluginError> {
    let at = src.at(table.span());
    let item = table.get("options").ok_or_else(|| {
        error(
            at,
            "a choice needs `options`, e.g. options = [\"huber\", \"hampel\"].",
        )
    })?;
    let line = src.item(item);
    let array = item
        .as_array()
        .ok_or_else(|| error(line, "`options` is a list, e.g. [\"huber\", \"hampel\"]."))?;
    if array.is_empty() || array.len() > MAX_OPTIONS {
        return Err(error(
            line,
            format!("`options` lists between 1 and {MAX_OPTIONS} options."),
        ));
    }
    let mut options: Vec<Opt> = Vec::new();
    for value in array {
        let (v, l) = if let Some(s) = value.as_str() {
            (s, s)
        } else if let Some(t) = value.as_inline_table() {
            let v = t.get("value").and_then(|v| v.as_str());
            let l = t.get("label").and_then(|v| v.as_str());
            match (v, l) {
                (Some(v), l) => (v, l.unwrap_or(v)),
                _ => {
                    return Err(error(
                        line,
                        "an option is text or { value = \"...\", label = \"...\" }.",
                    ));
                }
            }
        } else {
            return Err(error(
                line,
                "an option is text or { value = \"...\", label = \"...\" }.",
            ));
        };
        if v.contains(['\n', '\r'])
            || l.chars().count() > MAX_TEXT
            || l.chars().any(char::is_control)
        {
            return Err(error(line, "an option is one short line."));
        }
        if options.iter().any(|o| o.value == v) {
            return Err(error(line, format!("the option {v} is listed twice.")));
        }
        options.push(Opt {
            value: leak(v),
            label: leak(l),
        });
    }
    let default = match src.text(table, "default")? {
        None => options.first().map_or("", |o| o.value),
        Some(d) => options
            .iter()
            .find(|o| o.value == d)
            .map(|o| o.value)
            .ok_or_else(|| {
                error(
                    src.key(table, "default"),
                    format!("`default` {d} is not one of the options."),
                )
            })?,
    };
    Ok((
        Widget::Choice {
            id,
            label,
            options: OPTIONS.get(options),
            default,
            hint,
        },
        Fill::Choice,
    ))
}

// ---------------------------------------------------------------------
// the code template

#[derive(Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    /// `{name}` or `{name:modifier}`.
    Name(String, Option<String>),
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Splits the code into text and `{name}` places. `{{` and `}}` are single
/// braces; a brace that does not start `{name}` or `{name:modifier}` is plain R.
fn parse_template(code: &str) -> Vec<Piece> {
    let chars: Vec<char> = code.chars().collect();
    let mut out: Vec<Piece> = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        match (c, chars.get(i + 1)) {
            ('{', Some('{')) => {
                text.push('{');
                i += 2;
            }
            ('}', Some('}')) => {
                text.push('}');
                i += 2;
            }
            ('{', _) => {
                let rest = chars.get(i + 1..).unwrap_or(&[]);
                let len = rest.iter().take_while(|ch| is_word(**ch)).count();
                let starts_ok = rest.first().is_some_and(|ch| !ch.is_ascii_digit());
                let after = rest.get(len..).unwrap_or(&[]);
                let modifier_len = match after.first() {
                    Some(':') => after
                        .get(1..)
                        .unwrap_or(&[])
                        .iter()
                        .take_while(|ch| is_word(**ch))
                        .count(),
                    _ => 0,
                };
                let (closes_at, modifier) = if modifier_len > 0 {
                    (
                        len + 1 + modifier_len,
                        Some(
                            after
                                .get(1..1 + modifier_len)
                                .unwrap_or(&[])
                                .iter()
                                .collect::<String>(),
                        ),
                    )
                } else {
                    (len, None)
                };
                if len > 0 && starts_ok && rest.get(closes_at) == Some(&'}') {
                    if !text.is_empty() {
                        out.push(Piece::Text(std::mem::take(&mut text)));
                    }
                    out.push(Piece::Name(rest.iter().take(len).collect(), modifier));
                    i += closes_at + 2;
                } else {
                    text.push('{');
                    i += 1;
                }
            }
            _ => {
                text.push(c);
                i += 1;
            }
        }
    }
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    out
}

// ---------------------------------------------------------------------
// the plugins folder

/// The plugins found in a folder, and a message for each file refused.
#[derive(Debug, Default)]
pub struct Loaded {
    pub plugins: Vec<Arc<PluginSpec>>,
    /// One line each: the file, the line in it and what is wrong. Shown in
    /// Results; the other plugins load regardless.
    pub problems: Vec<String>,
}

/// One file of the plugins folder: its name and what became of it.
struct Scanned {
    file: String,
    /// The plugin, or the message for Results (starting `Plugin <file> skipped`).
    outcome: Result<Arc<PluginSpec>, String>,
}

/// Reads every `.toml` file in `dir` (in name order). A folder that is not
/// there holds no plugins. A file that cannot be read or is wrong is skipped
/// with a message, and so is one whose menu path is already taken by a
/// built-in dialog or an earlier plugin.
pub fn load_dir(dir: &Path) -> Loaded {
    let mut loaded = Loaded::default();
    for s in scan(dir) {
        match s.outcome {
            Ok(spec) => loaded.plugins.push(spec),
            Err(message) => loaded.problems.push(message),
        }
    }
    loaded
}

fn scan(dir: &Path) -> Vec<Scanned> {
    let mut out: Vec<Scanned> = Vec::new();
    let Ok(read) = std::fs::read_dir(dir) else {
        return out;
    };
    let mut files: Vec<std::path::PathBuf> = read
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
        })
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    let mut taken: Vec<String> = crate::all_specs()
        .iter()
        .map(|s| s.menu.to_string())
        .chain(RESERVED_MENUS.iter().map(|m| (*m).to_string()))
        .collect();
    let mut owners: Vec<(String, String)> = Vec::new();
    for path in files {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let skip = |message: String| Scanned {
            file: name.clone(),
            outcome: Err(message),
        };
        let too_big = std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_FILE_BYTES);
        if too_big {
            out.push(skip(format!(
                "Plugin {name} skipped: the file is larger than {} KB.",
                MAX_FILE_BYTES / 1024
            )));
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                out.push(skip(format!(
                    "Plugin {name} skipped: it cannot be read ({e})."
                )));
                continue;
            }
        };
        match PluginSpec::parse(&name, &text) {
            Err(e) => out.push(skip(format!("Plugin {name} skipped, {e}"))),
            Ok(spec) => {
                if taken.contains(&spec.menu) {
                    let by = owners
                        .iter()
                        .find(|(m, _)| *m == spec.menu)
                        .map_or("RCraft itself".to_string(), |(_, f)| {
                            format!("the plugin {f}")
                        });
                    out.push(skip(format!(
                        "Plugin {name} skipped: \"{}\" is already a menu entry of {by}.",
                        spec.menu
                    )));
                } else {
                    taken.push(spec.menu.clone());
                    owners.push((spec.menu.clone(), name.clone()));
                    out.push(Scanned {
                        file: name,
                        outcome: Ok(Arc::new(spec)),
                    });
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------
// managing and sharing plugin files (P9.2)

/// A file of the plugins folder, for the Plugins window's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// The file's name.
    pub file: String,
    /// Its menu path; empty when the file is not usable.
    pub menu: String,
    /// The R packages it needs.
    pub needs: Vec<String>,
    /// Why it is not loaded, if it is not.
    pub problem: Option<String>,
}

/// The files of the plugins folder, in name order, each with its menu path
/// and packages, or what is wrong with it. A folder that is not there holds
/// none. The `removed` folder is not looked into.
pub fn list_dir(dir: &Path) -> Vec<Installed> {
    scan(dir)
        .into_iter()
        .map(|s| match s.outcome {
            Ok(spec) => Installed {
                file: s.file,
                menu: spec.menu.clone(),
                needs: spec.needs.iter().map(|n| (*n).to_string()).collect(),
                problem: None,
            },
            Err(message) => Installed {
                file: s.file,
                menu: String::new(),
                needs: Vec::new(),
                problem: Some(message),
            },
        })
        .collect()
}

/// The folder a removed plugin file is moved to, inside the plugins folder.
pub const REMOVED_FOLDER: &str = "removed";

/// A plain `.toml` file name: no folder part, not hidden.
fn is_plugin_file_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && Path::new(name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
}

/// Copies the plugin file `from` into `dir`, unchanged, after checking it as
/// loading would: it must be a file of at most [`MAX_FILE_BYTES`], valid, and
/// its menu path must be free. A file of the same name already in `dir` is
/// never overwritten. Returns the file's name.
pub fn import(dir: &Path, from: &Path) -> Result<String, String> {
    let name = from
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !is_plugin_file_name(&name) {
        return Err("A plugin is a file whose name ends in .toml.".into());
    }
    let meta = std::fs::metadata(from).map_err(|e| format!("{name} cannot be read ({e})."))?;
    if !meta.is_file() {
        return Err(format!("{name} is not a file."));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!(
            "{name} is larger than {} KB, the most a plugin file may be.",
            MAX_FILE_BYTES / 1024
        ));
    }
    let bytes = std::fs::read(from).map_err(|e| format!("{name} cannot be read ({e})."))?;
    let text = String::from_utf8(bytes.clone())
        .map_err(|_| format!("{name} is not text (it must be UTF-8)."))?;
    let spec =
        PluginSpec::parse(&name, &text).map_err(|e| format!("{name} is not a plugin: {e}"))?;
    let target = dir.join(&name);
    if target.exists() {
        return Err(format!(
            "The plugins folder already has {name}. Remove it first to bring in another."
        ));
    }
    let owner = scan(dir).into_iter().find_map(|s| {
        s.outcome
            .ok()
            .filter(|p| p.menu == spec.menu)
            .map(|_| s.file)
    });
    if let Some(owner) = owner {
        return Err(format!(
            "\"{}\" is already a menu entry of the plugin {owner}.",
            spec.menu
        ));
    }
    if crate::all_specs().iter().any(|s| s.menu == spec.menu)
        || RESERVED_MENUS.contains(&spec.menu.as_str())
    {
        return Err(format!(
            "\"{}\" is already a menu entry of RCraft itself.",
            spec.menu
        ));
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("The plugins folder cannot be made ({e})."))?;
    std::fs::write(&target, bytes).map_err(|e| format!("{name} cannot be copied in ({e})."))?;
    Ok(name)
}

/// Writes the plugin file `file` of `dir` to `to`, byte for byte.
pub fn export(dir: &Path, file: &str, to: &Path) -> Result<(), String> {
    if !is_plugin_file_name(file) {
        return Err(format!("{file} is not a plugin file name."));
    }
    let from = dir.join(file);
    let bytes = std::fs::read(&from).map_err(|e| format!("{file} cannot be read ({e})."))?;
    let same = match (std::fs::canonicalize(&from), std::fs::canonicalize(to)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same {
        return Err("That is the plugin file itself; choose another place.".into());
    }
    std::fs::write(to, bytes)
        .map_err(|e| format!("It cannot be written to {} ({e}).", to.display()))
}

/// Takes a plugin file out of use by moving it to the `removed` folder inside
/// `dir` (a name already there gets a number). The file is never deleted.
/// Returns where it went.
pub fn remove(dir: &Path, file: &str) -> Result<std::path::PathBuf, String> {
    if !is_plugin_file_name(file) {
        return Err(format!("{file} is not a plugin file name."));
    }
    let from = dir.join(file);
    if !from.is_file() {
        return Err(format!("{file} is not in the plugins folder."));
    }
    let bin = dir.join(REMOVED_FOLDER);
    std::fs::create_dir_all(&bin)
        .map_err(|e| format!("The removed folder cannot be made ({e})."))?;
    let stem = Path::new(file)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut to = bin.join(file);
    let mut n = 1;
    while to.exists() {
        n += 1;
        if n > 10_000 {
            return Err("The removed folder holds too many copies of that name.".into());
        }
        to = bin.join(format!("{stem}-{n}.toml"));
    }
    std::fs::rename(&from, &to).map_err(|e| format!("{file} cannot be moved ({e})."))?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rcodegen::dialog::{ColumnInfo, Context};

    const SAMPLE: &str = r#"menu = "Statistics > My tools > Robust regression"
about = "Robust linear regression with MASS::rlm"
needs = ["MASS"]
code = "{out} <- MASS::rlm({y} ~ {x}, data = {data}, method = {method}, maxit = {steps})\nsummary({out})"

[[widget]]
kind = "variable"
name = "y"
label = "Outcome"
filter = "numeric"

[[widget]]
kind = "variables"
name = "x"
label = "Predictors"
filter = ["numeric", "factor"]

[[widget]]
kind = "choice"
name = "method"
label = "Method"
options = ["\"M\"", { value = "\"MM\"", label = "MM (more robust)" }]

[[widget]]
kind = "number"
name = "steps"
label = "Iterations"
default = 20

[[widget]]
kind = "output"
name = "out"
label = "Put the model in"
default = "fit"
"#;

    fn context() -> Context {
        Context {
            dataset: "home prices".into(),
            frames: Vec::new(),
            columns: vec![
                ColumnInfo {
                    name: "price".into(),
                    kind: VarKind::Number,
                },
                ColumnInfo {
                    name: "floor area".into(),
                    kind: VarKind::Number,
                },
                ColumnInfo {
                    name: "town".into(),
                    kind: VarKind::Text,
                },
                ColumnInfo {
                    name: "type".into(),
                    kind: VarKind::Factor,
                },
            ],
        }
    }

    #[test]
    fn a_spec_file_becomes_a_dialog() {
        let spec = PluginSpec::parse("robust.toml", SAMPLE).expect("the sample is right");
        assert_eq!(spec.entry(), "Robust regression");
        assert_eq!(spec.menu(), "Statistics > My tools > Robust regression");
        assert_eq!(spec.path(), ["Statistics", "My tools", "Robust regression"]);
        assert_eq!(spec.about(), "Robust linear regression with MASS::rlm");
        assert_eq!(spec.needs(), ["MASS"]);
        assert_eq!(spec.packages(Style::Base), vec!["MASS"]);
        assert!(spec.needs_data());
        assert_eq!(spec.widgets().len(), 5);

        let ctx = context();
        let mut values = spec.defaults(&ctx);
        assert_eq!(values.text("steps"), "20");
        assert_eq!(values.text("out"), "fit");
        assert_eq!(values.text("method"), "\"M\"");

        // nothing is chosen yet: the dialog says what is missing, and writes no code
        let problems = spec.problems(&ctx, &values);
        assert!(problems.iter().any(|p| p.widget == "y"), "{problems:?}");
        assert!(spec.generate(&ctx, &values, Style::Base).is_err());

        // the filters limit what is offered
        let y: Vec<&str> = spec
            .choices(&spec.widgets()[0], &ctx)
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(y, ["price", "floor area"]);
        let x: Vec<&str> = spec
            .choices(&spec.widgets()[1], &ctx)
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(x, ["price", "floor area", "type"]);

        // names with spaces are quoted the way the built-in dialogs quote them
        values.set_text("y", "price");
        values.set_list("x", vec!["floor area".into(), "type".into()]);
        values.set_text("method", "\"MM\"");
        values.set_text("out", "my fit");
        assert_eq!(
            spec.generate(&ctx, &values, Style::Base),
            Ok(
                "`my fit` <- MASS::rlm(price ~ `floor area` + type, data = `home prices`, \
                method = \"MM\", maxit = 20)\nsummary(`my fit`)"
                    .to_string()
            )
        );

        // a choice only takes one of its options; a number only a number
        values.set_text("method", "\"M\"); system(\"x\"");
        assert!(spec.generate(&ctx, &values, Style::Base).is_err());
        values.set_text("method", "\"M\"");
        values.set_text("steps", "20); system(\"x\"");
        assert!(spec.generate(&ctx, &values, Style::Base).is_err());
    }

    #[test]
    fn every_kind_of_widget_fills_the_code_safely() {
        let text = r#"menu = "Data > Tools > Everything"
code = "f({v}, {vs}, {a}, {b}, {c}, {d}, {e}, {t}, {u}, {s}, {v:string}, {vs:string}, {a:string}) # {{braces}}\nx <- function() { 1 }"
[[widget]]
kind = "variable"
name = "v"
required = false
[[widget]]
kind = "variables"
name = "vs"
join = ", "
min = 0
[[widget]]
kind = "data"
name = "a"
[[widget]]
kind = "text"
name = "b"
default = "hi"
[[widget]]
kind = "text"
name = "c"
as = "expression"
default = "1:3"
[[widget]]
kind = "text"
name = "d"
as = "name"
default = "new one"
[[widget]]
kind = "check"
name = "e"
default = true
[[widget]]
kind = "number"
name = "t"
default = 0.5
[[widget]]
kind = "check"
name = "u"
[[widget]]
kind = "text"
name = "s"
"#;
        let spec = PluginSpec::parse("all.toml", text).expect("valid");
        let mut ctx = context();
        ctx.frames = vec![rcraft_rcodegen::dialog::Frame {
            name: "other frame".into(),
            columns: Vec::new(),
        }];
        let mut v = spec.defaults(&ctx);
        v.set_text("a", "other frame");
        v.set_text("s", "say \"hi\"");
        v.set_list("vs", vec!["price".into(), "floor area".into()]);
        assert_eq!(
            spec.generate(&ctx, &v, Style::Base),
            Ok(
                "f(NULL, price, `floor area`, `other frame`, \"hi\", 1:3, `new one`, TRUE, 0.5, \
                FALSE, \"say \\\"hi\\\"\", NULL, c(\"price\", \"floor area\"), \"other frame\") \
                # {braces}\nx <- function() { 1 }"
                    .to_string()
            )
        );
        // a variable can be written as an R string for `[[ ]]`
        v.set_text("v", "town");
        let code = spec.generate(&ctx, &v, Style::Base).expect("valid");
        assert!(code.starts_with("f(town, "), "{code}");
        assert!(code.contains("\"say \\\"hi\\\"\", \"town\", c("), "{code}");
        // an expression that would spill out of the call is refused
        v.set_text("c", "1), system(\"x\"");
        assert!(spec.generate(&ctx, &v, Style::Base).is_err());
    }

    #[test]
    fn a_dialog_without_variables_opens_without_a_data_frame() {
        let text = "menu = \"Packages > Tools > Session info\"\ncode = \"sessionInfo()\"\n";
        let spec = PluginSpec::parse("info.toml", text).expect("valid");
        assert!(!spec.needs_data());
        assert_eq!(
            spec.generate(&context(), &spec.defaults(&context()), Style::Base),
            Ok("sessionInfo()".to_string())
        );
    }

    #[test]
    fn a_bad_spec_file_is_refused_with_its_line() {
        let bad = |text: &str| -> PluginError {
            PluginSpec::parse("bad.toml", text).expect_err("this file is wrong")
        };

        // a TOML mistake: the line it is on
        let e = bad("menu = \"Data > A\"\ncode = \"x\"\nabout = \n");
        assert!(e.line == 3 || e.line == 4, "{e}");

        // a placeholder with no widget: the line of the placeholder in a
        // multi-line string
        let e = bad("menu = \"Data > A\"\ncode = \"\"\"\nfoo()\nbar({nope})\n\"\"\"\n");
        assert_eq!(e.line, 4, "{e}");
        assert!(e.message.contains("{nope}"), "{e}");

        // a widget that nothing uses
        let e = bad(
            "menu = \"Data > A\"\ncode = \"x\"\n\n[[widget]]\nkind = \"check\"\nname = \"idle\"\n",
        );
        assert_eq!(e.line, 4, "{e}");
        assert!(e.message.contains("idle"), "{e}");

        // an unknown kind, on the line of its `kind`
        let e = bad(
            "menu = \"Data > A\"\ncode = \"{a}\"\n\n[[widget]]\nname = \"a\"\nkind = \"slider\"\n",
        );
        assert_eq!(e.line, 6, "{e}");
        assert!(e.message.contains("slider"), "{e}");

        // an unknown key (a typo)
        let e = bad("menu = \"Data > A\"\ncode = \"x\"\nabuot = \"y\"\n");
        assert_eq!(e.line, 3, "{e}");

        // a menu that does not exist, and one with no entry name
        let e = bad("code = \"x\"\n\nmenu = \"Tools > A\"\n");
        assert_eq!(e.line, 3, "{e}");
        assert!(e.message.contains("Data, Statistics"), "{e}");
        assert_eq!(bad("menu = \"Data\"\ncode = \"x\"\n").line, 1);

        // missing pieces, a package name that is not one, a bad filter, a name used twice
        assert!(bad("menu = \"Data > A\"\n").message.contains("`code`"));
        assert!(bad("code = \"x\"\n").message.contains("`menu`"));
        let e = bad("menu = \"Data > A\"\nneeds = [\"a b\"]\ncode = \"x\"\n");
        assert_eq!((e.line, e.message.contains("a b")), (2, true));
        let e = bad(
            "menu = \"Data > A\"\ncode = \"{a}\"\n[[widget]]\nkind = \"variable\"\nname = \"a\"\nfilter = \"shiny\"\n",
        );
        assert_eq!(e.line, 6, "{e}");
        let e = bad(
            "menu = \"Data > A\"\ncode = \"{a}\"\n[[widget]]\nkind = \"check\"\nname = \"a\"\n[[widget]]\nkind = \"check\"\nname = \"a\"\n",
        );
        assert_eq!(e.line, 8, "{e}");
        // `data` is the dialog's own data frame
        let e = bad(
            "menu = \"Data > A\"\ncode = \"{data}\"\n[[widget]]\nkind = \"check\"\nname = \"data\"\n",
        );
        assert_eq!(e.line, 5, "{e}");
        // a number default that is not a number
        let e = bad(
            "menu = \"Data > A\"\ncode = \"{n}\"\n[[widget]]\nkind = \"number\"\nname = \"n\"\ndefault = \"many\"\n",
        );
        assert_eq!(e.line, 6, "{e}");
        // :string only for variables and data frames, and no other modifier
        let e = bad(
            "menu = \"Data > A\"\ncode = \"x\\n{n:string}\"\n[[widget]]\nkind = \"number\"\nname = \"n\"\n",
        );
        assert_eq!(e.line, 2, "{e}");
        assert!(e.message.contains("{n:string}"), "{e}");
        let e = bad(
            "menu = \"Data > A\"\ncode = \"{v:shout}\"\n[[widget]]\nkind = \"variable\"\nname = \"v\"\n",
        );
        assert!(e.message.contains(":shout"), "{e}");
        // a widget block that is not [[widget]]
        assert!(PluginSpec::parse(
            "w.toml",
            "menu = \"Data > A\"\ncode = \"x\"\n[widget]\nkind = \"check\"\n"
        )
        .is_err());
        // too big
        let big = format!(
            "menu = \"Data > A\"\ncode = \"x\"\n# {}\n",
            "x".repeat(70_000)
        );
        assert!(PluginSpec::parse("big.toml", &big).is_err());
        // the message reads with its line
        assert_eq!(
            bad("menu = \"Data > A\"\n").to_string(),
            format!("line 1: {}", bad("menu = \"Data > A\"\n").message)
        );
    }

    #[test]
    fn braces_that_are_not_placeholders_stay_as_r() {
        assert_eq!(
            parse_template("if (a) { b }\nf <- function(x) {x}\n{{y}} {1} {a:string}"),
            vec![
                Piece::Text("if (a) { b }\nf <- function(x) ".into()),
                Piece::Name("x".into(), None),
                Piece::Text("\n{y} {1} ".into()),
                Piece::Name("a".into(), Some("string".into())),
            ]
        );
    }

    #[test]
    fn a_plugins_folder_loads_the_good_files_and_names_the_bad_ones() {
        let dir = std::env::temp_dir().join(format!("rcraft-plugins-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let put = |name: &str, text: &str| assert!(std::fs::write(dir.join(name), text).is_ok());
        put("a-good.toml", SAMPLE);
        put("b-same-menu.toml", SAMPLE);
        put("c-bad.toml", "menu = \"Data > Mine\"\ncode = \"{x}\"\n");
        put(
            "d-builtin.toml",
            "menu = \"Data > Sort rows\"\ncode = \"sort()\"\n",
        );
        put("notes.txt", "not a plugin");
        let loaded = load_dir(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(loaded.plugins.len(), 1);
        assert_eq!(loaded.plugins[0].file, "a-good.toml");
        assert_eq!(loaded.problems.len(), 3, "{:?}", loaded.problems);
        assert!(loaded.problems[0].contains("b-same-menu.toml"));
        assert!(loaded.problems[0].contains("a-good.toml"));
        assert!(loaded.problems[1].contains("c-bad.toml") && loaded.problems[1].contains("line 2"));
        assert!(loaded.problems[2].contains("RCraft itself"));
        // a folder that is not there holds none
        assert!(load_dir(&dir).plugins.is_empty());
    }

    /// P9.2: a plugin goes from one person's folder to another's, byte for
    /// byte, and removing one moves it aside rather than deleting it.
    #[test]
    fn specs_export_and_import_unchanged() {
        let root = std::env::temp_dir().join(format!("rcraft-p92-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mine = root.join("mine");
        let theirs = root.join("theirs");
        let shared = root.join("robust-shared.toml");
        assert!(std::fs::create_dir_all(&mine).is_ok());
        // CRLF and a trailing comment: nothing about the file may be tidied
        let text = format!(
            "{}\r\n# shared by a colleague\r\n",
            SAMPLE.replace('\n', "\r\n")
        );
        assert!(std::fs::write(mine.join("robust.toml"), &text).is_ok());

        // the list shows the menu path and the packages
        let listed = list_dir(&mine);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].file, "robust.toml");
        assert_eq!(listed[0].menu, "Statistics > My tools > Robust regression");
        assert_eq!(listed[0].needs, ["MASS"]);
        assert_eq!(listed[0].problem, None);

        // export, then import into a folder that is not there yet
        assert_eq!(export(&mine, "robust.toml", &shared), Ok(()));
        assert_eq!(
            import(&theirs, &shared),
            Ok("robust-shared.toml".to_string())
        );
        let original = std::fs::read(mine.join("robust.toml")).unwrap_or_default();
        assert_eq!(original, text.as_bytes());
        assert_eq!(std::fs::read(&shared).unwrap_or_default(), original);
        assert_eq!(
            std::fs::read(theirs.join("robust-shared.toml")).unwrap_or_default(),
            original
        );
        assert_eq!(load_dir(&theirs).plugins.len(), 1);

        // nothing is overwritten, and a menu path is never taken twice
        let again = import(&theirs, &shared).unwrap_err();
        assert!(again.contains("already has"), "{again}");
        let copy = root.join("copy.toml");
        assert!(std::fs::write(&copy, &text).is_ok());
        let clash = import(&theirs, &copy).unwrap_err();
        assert!(clash.contains("robust-shared.toml"), "{clash}");
        // a file is checked first: a wrong one reaches nobody's folder
        let bad = root.join("bad.toml");
        assert!(std::fs::write(&bad, "menu = \"Data > Mine\"\ncode = \"{x}\"\n").is_ok());
        let refused = import(&theirs, &bad).unwrap_err();
        assert!(refused.contains("line 2"), "{refused}");
        assert!(!theirs.join("bad.toml").exists());
        let not_toml = root.join("notes.txt");
        assert!(std::fs::write(&not_toml, "hello").is_ok());
        assert!(import(&theirs, &not_toml).is_err());
        let big = root.join("big.toml");
        assert!(std::fs::write(&big, "#".repeat(MAX_FILE_BYTES as usize + 1)).is_ok());
        assert!(import(&theirs, &big).unwrap_err().contains("larger"));
        // a plugin file cannot be exported over itself
        assert!(export(&mine, "robust.toml", &mine.join("robust.toml")).is_err());
        assert!(export(&mine, "..\\evil.toml", &shared).is_err());

        // remove: the file moves to `removed`, is not loaded, is never deleted,
        // and a second one of the same name gets its own copy
        let moved = remove(&theirs, "robust-shared.toml").expect("it moves");
        assert_eq!(std::fs::read(&moved).unwrap_or_default(), original);
        assert!(moved.starts_with(theirs.join(REMOVED_FOLDER)));
        assert!(!theirs.join("robust-shared.toml").exists());
        assert!(load_dir(&theirs).plugins.is_empty());
        assert!(list_dir(&theirs).is_empty());
        assert!(remove(&theirs, "robust-shared.toml").is_err());
        assert_eq!(
            import(&theirs, &shared),
            Ok("robust-shared.toml".to_string())
        );
        let second = remove(&theirs, "robust-shared.toml").expect("it moves");
        assert_ne!(second, moved);
        assert!(moved.exists() && second.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn every_listed_widget_kind_is_one_the_parser_reads() {
        for (kind, _) in WIDGET_KINDS {
            let text = format!(
                "menu = \"Data > Mine\"\ncode = \"{{w}}\"\n[[widget]]\nkind = \"{kind}\"\nname = \"w\"\n"
            );
            if let Err(e) = PluginSpec::parse("k.toml", &text) {
                assert!(!e.message.contains("is not a widget kind"), "{kind}: {e}");
            }
        }
        let e = PluginSpec::parse(
            "k.toml",
            "menu = \"Data > Mine\"\ncode = \"{w}\"\n[[widget]]\nkind = \"nope\"\nname = \"w\"\n",
        )
        .unwrap_err();
        for (kind, _) in WIDGET_KINDS {
            assert!(e.message.contains(kind), "{e}");
        }
    }

    #[test]
    fn a_widgets_text_is_shared_when_a_plugin_is_read_again() {
        let one = PluginSpec::parse("a.toml", SAMPLE).expect("valid");
        let two = PluginSpec::parse("a.toml", SAMPLE).expect("valid");
        assert!(std::ptr::eq(one.widgets, two.widgets));
        assert!(std::ptr::eq(one.needs, two.needs));
    }
}
