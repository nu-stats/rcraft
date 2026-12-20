//! `asdoc` and `asdocx` (P2C.17, `plan/asdocx-parity.md`): a line adds to
//! a document and writes it to a file, Word (`.docx`, the default
//! `myfile.docx`), Rich Text (`.doc`, `.rtf`), Excel, HTML, LaTeX or
//! Markdown by the file's extension. The same feature as StatCraft's
//! built-in asdoc, and the same files byte for byte: the document and its
//! writers are a port of StatCraft's (statcraft@17188c5), in the R helper
//! `asdoc/asdoc.R`, and the line is read here by StatCraft's rules
//! (`crates/engine/src/commands/asdoc/mod.rs` and `text.rs`). Behavior
//! notes: `plan/stata/asdoc.md`.
//!
//! Built so far (P2C.17a): text paragraphs, `text()` with `\b`, `\i`,
//! `\par`, `\line`, `\cr`, `\tab`, `\super` and `\sub`; `fs()`, `font()`
//! (asdoc's: the document's font; asdocx's: the paragraph's), `btp`,
//! `save()` (`.docx` added to a name without an extension), `replace` and
//! adding to the file, and the defaults of the name typed: `asdocx` 12 pt
//! on A4, `asdoc` 10 pt on Letter. Under `asdocx`, `fs()` and `font()`
//! last for the session, as in StatCraft. `asdoc` in front of a command
//! (its table) comes in P2C.17b and c; page setup, headings, saved
//! defaults and the rest in later phases, so those lines are not
//! translated yet.

use super::{no, Command, Out, Session, Untranslated};
use crate::expr_r::{r_number, r_text};
use crate::lang::syntax::{options, Opt};

pub(super) const ASDOC_HELPER: &str = include_str!("asdoc/asdoc.R");

/// Options of later phases that change a document of text alone, with the
/// phase that brings them: a line that gives one is not translated yet.
const LATER: &[(&str, usize, &str)] = &[
    ("landscape", 9, "P2C.17d"),
    ("portrait", 8, "P2C.17d"),
    ("paper", 5, "P2C.17d"),
    ("dfont", 5, "P2C.17d"),
    ("pagebreak", 9, "P2C.17d"),
    ("linebreak", 5, "P2C.17f"),
    ("row", 3, "P2C.17b"),
];

impl Session {
    pub(super) fn asdoc(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        let asdocx = c.name == "asdocx";
        let cmd = if asdocx { "asdocx" } else { "asdoc" };
        if c.prefixes
            .iter()
            .any(|p| matches!(p, crate::reader::Prefix::By { .. }))
        {
            return Err(no(format!("by with {cmd} is not translated yet")));
        }
        let rest = after_word(&c.text, &c.written);
        // a `text(` left open is closed, as asdocx does
        let rest = mend(rest);
        let (main, opt_text) = split_at_comma(&rest);
        let main = main.trim();
        if asdocx && is_subcommand(main) {
            return Err(no(format!("asdocx {main} is not translated yet (P2C.17g)")));
        }
        if !main.is_empty() {
            return Err(no(format!(
                "{cmd} with a command (a table of its results) is not translated yet (P2C.17b)"
            )));
        }
        let given = options(opt_text.as_deref().unwrap_or(""));
        if let Some(o) = given.iter().find(|o| is_style(o)) {
            return Err(no(format!(
                "{cmd} with the option {} is not translated yet (P2C.17f)",
                o.name
            )));
        }
        if let Some((o, phase)) = given.iter().find_map(|o| {
            LATER
                .iter()
                .find(|(full, min, _)| o.is(full, *min))
                .map(|(_, _, phase)| (o, *phase))
        }) {
            return Err(no(format!(
                "{cmd} with the option {} is not translated yet ({phase})",
                o.name
            )));
        }
        let arg = |full: &str, min: usize| -> Option<String> {
            given
                .iter()
                .find(|o| o.is(full, min))
                .and_then(|o| o.arg.clone())
        };
        let has = |full: &str, min: usize| given.iter().any(|o| o.is(full, min));
        // fs(): a number in points; one that does not read is no size, as
        // in StatCraft (NA: typed, so it replaces a lasting one)
        let fs = if has("fs", 2) {
            match arg("fs", 2).and_then(|a| a.trim().parse::<f64>().ok()) {
                Some(v) if v.is_finite() => r_number(v),
                Some(_) => {
                    return Err(no(format!(
                        "{cmd} with a size that is not a number is not translated"
                    )))
                }
                None => "NA".to_string(),
            }
        } else {
            "NULL".to_string()
        };
        let font = if has("font", 4) {
            match font_name(arg("font", 4)) {
                Some(f) => r_text(&f),
                None => "NA".to_string(),
            }
        } else {
            "NULL".to_string()
        };
        let save = match arg("save", 4) {
            Some(name) => r_text(name.trim().trim_matches('"')),
            None => "NULL".to_string(),
        };
        // btp: brackets in text become parentheses
        let text = match arg("text", 4) {
            Some(t) if has("btp", 3) => r_text(&t.replace('[', "(").replace(']', ")")),
            Some(t) => r_text(&t),
            None => "NULL".to_string(),
        };
        self.helpers.insert("stata_asdoc");
        out.line(format!(
            "stata_ad_text_line({}, save = {save}, replace = {}, text = {text}, fs = {fs}, font = {font})",
            if asdocx { "TRUE" } else { "FALSE" },
            if has("replace", 7) { "TRUE" } else { "FALSE" },
        ));
        Ok(())
    }
}

/// What follows the command's word on the line (prefixes and the word
/// itself left out).
fn after_word<'a>(text: &'a str, word: &str) -> &'a str {
    let mut from = 0;
    while let Some(k) = text.get(from..).and_then(|s| s.find(word)) {
        let at = from + k;
        let end = at + word.len();
        let before = text.get(..at).and_then(|s| s.chars().last());
        let after = text.get(end..).and_then(|s| s.chars().next());
        let starts = before.is_none_or(|c| c.is_whitespace() || c == ':');
        let ends = after.is_none_or(|c| c.is_whitespace() || c == ',');
        if starts && ends {
            return text.get(end..).unwrap_or("");
        }
        from = end;
    }
    ""
}

/// `asdocx setdefaults`, `resetfmt` and `collect on|off`.
fn is_subcommand(main: &str) -> bool {
    let words: Vec<String> = main.split_whitespace().map(str::to_lowercase).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    matches!(
        words.as_slice(),
        ["resetfmt"] | ["setdefaults"] | ["collect", "on" | "off"]
    )
}

/// `title` given bare (the document's title), `h1`–`h9`, `heading1`–`heading9`.
fn is_style(o: &Opt) -> bool {
    if o.arg.is_some() {
        return false;
    }
    if o.is("title", 5) {
        return true;
    }
    let n = o
        .name
        .strip_prefix("heading")
        .or_else(|| o.name.strip_prefix('h'));
    matches!(n.map(|n| (n.len(), n.parse::<u8>())), Some((1, Ok(1..=9))))
}

/// A font's name, quotes taken off; none when empty.
fn font_name(arg: Option<String>) -> Option<String> {
    arg.map(|f| f.trim().trim_matches('"').trim().to_string())
        .filter(|f| !f.is_empty())
}

/// Splits the arguments at the first comma outside quotes and brackets.
fn split_at_comma(text: &str) -> (String, Option<String>) {
    let mut depth = 0i32;
    let mut quote = false;
    for (i, c) in text.char_indices() {
        match c {
            '"' => quote = !quote,
            '(' | '[' if !quote => depth += 1,
            ')' | ']' if !quote => depth -= 1,
            ',' if !quote && depth == 0 => {
                return (
                    text.get(..i).unwrap_or("").to_string(),
                    Some(text.get(i + 1..).unwrap_or("").to_string()),
                )
            }
            _ => {}
        }
    }
    (text.to_string(), None)
}

/// Closes a `text(` left open at the end of the line (a quote, then the
/// brackets), as asdocx does, so `local t asdocx, text(` works.
fn mend(rest: &str) -> String {
    let Some(at) = text_option_at(rest) else {
        return rest.to_string();
    };
    let mut depth = 0usize;
    let mut quote = false;
    for c in rest.get(at..).unwrap_or("").chars() {
        match c {
            '"' => quote = !quote,
            '(' if !quote => depth += 1,
            ')' if !quote => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if depth == 0 {
        return rest.to_string();
    }
    let mut out = rest.trim_end().to_string();
    if quote {
        out.push('"');
    }
    for _ in 0..depth {
        out.push(')');
    }
    out
}

/// Where `text(` starts among the options, if it is there.
fn text_option_at(rest: &str) -> Option<usize> {
    let comma = rest.find(',')?;
    let opts = rest.get(comma..)?;
    let mut search = 0;
    while let Some(k) = opts.get(search..).and_then(|s| s.find("text")) {
        let start = search + k;
        let before = opts.get(..start).and_then(|s| s.chars().last());
        let after = opts.get(start + 4..).unwrap_or("").trim_start();
        let word_start = before.is_none_or(|c| c == ',' || c.is_whitespace());
        if word_start && after.starts_with('(') {
            return Some(comma + start);
        }
        search = start + 4;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_line_as_statcraft_does() {
        assert_eq!(after_word("asdoc, text(a)", "asdoc"), ", text(a)");
        assert_eq!(
            after_word("quietly asdocx , text(a)", "asdocx"),
            " , text(a)"
        );
        assert_eq!(mend(", text(Results (n"), ", text(Results (n))");
        assert_eq!(mend(", text(\"a b"), ", text(\"a b\")");
        assert_eq!(mend(", text(done) fs(3)"), ", text(done) fs(3)");
        let (main, opts) = split_at_comma(" , text(a, b) save(x.docx)");
        assert_eq!(main.trim(), "");
        assert_eq!(opts.as_deref(), Some(" text(a, b) save(x.docx)"));
        assert!(is_subcommand("setdefaults"));
        assert!(is_subcommand("collect ON"));
        assert!(!is_subcommand("sum x"));
        let o = options("title h3 heading9 h10 title(x) h");
        let styles: Vec<bool> = o.iter().map(is_style).collect();
        assert_eq!(styles, vec![true, true, true, false, false, false]);
        assert_eq!(
            font_name(Some(" \"Arial\" ".into())).as_deref(),
            Some("Arial")
        );
        assert_eq!(font_name(Some("\"\"".into())), None);
    }
}
