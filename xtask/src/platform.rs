//! `cargo xtask platform` (P8.5.2): the browser edition's crash guard.
//!
//! In a browser (wasm32) some of Rust's standard library compiles but panics
//! when called: starting a thread, pausing, std's clock (`Instant`,
//! `SystemTime`), a channel wait with a time limit, the temporary folder and
//! the process id. Code that both builds share must reach these only through
//! the seam, which has a browser answer for each:
//!
//! - `rcraft_core::platform`: clock, background jobs, pauses, channel waits,
//!   the scratch folder, the process id;
//! - `rcraft_rhost`'s R process (`process.rs`) and portable-R download
//!   (`download.rs`), and the `rcraft-rweb` crate (R in a browser), behind the
//!   `RSession` seam;
//! - `rcraft_rpkg`'s HTTP fetchers (`http.rs`, `http_web.rs`);
//! - `ui-egui`'s `platform` folder (file dialogs, clipboard, the window).
//!
//! The guard also refuses new `cfg(target_arch …)` branches outside the
//! seam, so browser-only and desktop-only code cannot spread again.
//!
//! It reads the crates' sources (not `apps/`, whose shells are one platform
//! each, nor this tool), leaving out test code: `#[cfg(test)]` items and
//! modules, and `tests/` folders. Comments and string literals are blanked
//! first, so prose that names a banned call is fine.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{root, Result};

/// The seam: files (or folders, ending in `/`) where the banned calls and
/// target branches belong.
const SEAM: &[&str] = &[
    "crates/core/src/platform.rs",
    "crates/rhost/src/process.rs",
    "crates/rhost/src/download.rs",
    "crates/rweb/",
    "crates/rpkg/src/http.rs",
    "crates/rpkg/src/http_web.rs",
    "crates/ui-egui/src/platform/",
];

/// A call that panics in a browser, as written in code, and what to use.
struct Banned {
    text: &'static str,
    /// The text must not follow an identifier character (so `thread::spawn`
    /// does not match inside `my_thread::spawn`).
    word_start: bool,
    why: &'static str,
}

const BANNED: &[Banned] = &[
    Banned {
        text: "thread::spawn",
        word_start: true,
        why: "a thread (a browser has none): use rcraft_core::platform::spawn",
    },
    Banned {
        text: "thread::Builder",
        word_start: true,
        why: "a thread (a browser has none): use rcraft_core::platform::spawn",
    },
    Banned {
        text: "thread::scope",
        word_start: true,
        why: "a thread (a browser has none): use rcraft_core::platform::spawn",
    },
    Banned {
        text: "thread::sleep",
        word_start: true,
        why: "a pause (a browser cannot): use rcraft_core::platform::sleep",
    },
    Banned {
        text: "std::thread",
        word_start: true,
        why: "threads (a browser has none): use rcraft_core::platform",
    },
    Banned {
        text: ".recv_timeout(",
        word_start: false,
        why: "a channel wait uses std's clock: use rcraft_core::platform::recv_timeout",
    },
    Banned {
        text: "temp_dir(",
        word_start: true,
        why: "the temporary folder (a browser has none): use rcraft_core::platform::scratch_dir",
    },
    Banned {
        text: "process::id(",
        word_start: true,
        why: "the process id (a browser has none): use rcraft_core::platform::process_id",
    },
    Banned {
        text: "std::time::Instant",
        word_start: true,
        why: "std's clock: use rcraft_core::platform::Instant",
    },
    Banned {
        text: "std::time::SystemTime",
        word_start: true,
        why: "std's clock: use rcraft_core::platform::SystemTime",
    },
    Banned {
        text: "std::time::UNIX_EPOCH",
        word_start: true,
        why: "std's clock: use rcraft_core::platform::UNIX_EPOCH",
    },
    Banned {
        text: "target_arch",
        word_start: true,
        why:
            "a platform branch: put it behind the seam (rcraft_core::platform, ui-egui's platform)",
    },
    Banned {
        text: "target_family",
        word_start: true,
        why:
            "a platform branch: put it behind the seam (rcraft_core::platform, ui-egui's platform)",
    },
];

/// Names that a `use std::…` statement must not bring in.
const BANNED_IMPORTS: &[(&str, &str)] = &[
    (
        "thread",
        "threads (a browser has none): use rcraft_core::platform",
    ),
    ("Instant", "std's clock: use rcraft_core::platform::Instant"),
    (
        "SystemTime",
        "std's clock: use rcraft_core::platform::SystemTime",
    ),
    (
        "UNIX_EPOCH",
        "std's clock: use rcraft_core::platform::UNIX_EPOCH",
    ),
    (
        "temp_dir",
        "the temporary folder: use rcraft_core::platform::scratch_dir",
    ),
];

pub fn check() -> Result {
    let root = root();
    let mut files = Vec::new();
    let crates = root.join("crates");
    let entries = fs::read_dir(&crates).map_err(|e| format!("{}: {e}", crates.display()))?;
    for entry in entries.flatten() {
        let src = entry.path().join("src");
        if src.is_dir() {
            collect(&src, &mut files)?;
        }
    }
    files.sort();
    let mut problems = Vec::new();
    let mut checked = 0usize;
    for file in &files {
        let rel = relative(&root, file);
        if in_seam(&rel) || test_only_file(file) {
            continue;
        }
        let text = fs::read_to_string(file).map_err(|e| format!("{rel}: {e}"))?;
        checked += 1;
        for (line, why) in scan(&text) {
            problems.push(format!("{rel}:{line}: {why}"));
        }
    }
    if problems.is_empty() {
        println!("platform: {checked} files outside the seam call nothing a browser cannot do");
        Ok(())
    } else {
        Err(format!(
            "{} call(s) a browser cannot make, outside the platform seam (see xtask/src/platform.rs):\n  {}",
            problems.len(),
            problems.join("\n  ")
        ))
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

fn in_seam(rel: &str) -> bool {
    SEAM.iter().any(|s| {
        if s.ends_with('/') {
            rel.starts_with(s)
        } else {
            rel == *s
        }
    })
}

/// A file that its parent declares as `#[cfg(test)] mod <name>;`, or a file
/// named `tests.rs` (or in a `tests` folder) inside `src`.
fn test_only_file(file: &Path) -> bool {
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if stem == "tests" || stem == "test" {
        return true;
    }
    let Some(dir) = file.parent() else {
        return false;
    };
    // `name.rs` is declared in `dir.rs`, `dir/mod.rs` or `dir/lib.rs`/`main.rs`
    // (or `name/mod.rs` in the folder above)
    let (name, parents) = if stem == "mod" {
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        let Some(up) = dir.parent() else {
            return false;
        };
        (
            name.to_string(),
            vec![
                up.with_extension("rs"),
                up.join("mod.rs"),
                up.join("lib.rs"),
                up.join("main.rs"),
            ],
        )
    } else {
        (
            stem.to_string(),
            vec![
                dir.with_extension("rs"),
                dir.join("mod.rs"),
                dir.join("lib.rs"),
                dir.join("main.rs"),
            ],
        )
    };
    parents
        .iter()
        .any(|p| fs::read_to_string(p).is_ok_and(|text| declares_test_module(&strip(&text), &name)))
}

/// Whether `code` (already stripped) declares `mod <name>;` under `#[cfg(test)]`.
fn declares_test_module(code: &str, name: &str) -> bool {
    let lines: Vec<&str> = code.lines().collect();
    lines.iter().enumerate().any(|(i, line)| {
        let decl = line.trim();
        let wanted = [format!("mod {name};"), format!("pub(crate) mod {name};")];
        wanted.iter().any(|w| decl == w)
            && lines
                .get(..i)
                .unwrap_or_default()
                .iter()
                .rev()
                .take_while(|l| l.trim().starts_with("#["))
                .any(|l| is_cfg_test(l))
    })
}

fn is_cfg_test(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    compact.starts_with("#[cfg(test)]") || compact.starts_with("#[cfg(all(test")
}

/// The banned calls in `text`: (line number from 1, why).
fn scan(text: &str) -> Vec<(usize, String)> {
    let code = strip(text);
    let code = blank_test_items(&code);
    let mut found = Vec::new();
    for (i, line) in code.lines().enumerate() {
        for b in BANNED {
            if contains(line, b.text, b.word_start) {
                found.push((i + 1, format!("`{}`: {}", b.text.trim_matches('('), b.why)));
                break;
            }
        }
    }
    found.extend(banned_imports(&code));
    found.sort_by_key(|(line, _)| *line);
    found.dedup_by_key(|(line, _)| *line);
    found
}

fn contains(line: &str, text: &str, word_start: bool) -> bool {
    let mut from = 0;
    while let Some(at) = line.get(from..).and_then(|rest| rest.find(text)) {
        let start = from + at;
        let before = line.get(..start).and_then(|b| b.chars().next_back());
        let ident_before = before.is_some_and(|c| c.is_alphanumeric() || c == '_');
        // `std::thread` must not count inside `web_std::thread`; `::` before
        // is fine (`std::thread::spawn`)
        if !word_start || !ident_before {
            return true;
        }
        from = start + text.len();
    }
    false
}

/// `use std::…;` statements that bring in a banned name.
fn banned_imports(code: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut line_no = 1usize;
    let mut rest = code;
    let offset_line = |s: &str| s.matches('\n').count();
    while let Some(at) = find_word(rest, "use") {
        let before = rest.get(..at).unwrap_or_default();
        line_no += offset_line(before);
        let after = rest.get(at + 3..).unwrap_or_default();
        let end = after.find(';').unwrap_or(after.len());
        let stmt = after.get(..end).unwrap_or_default();
        let path = stmt.trim_start().trim_start_matches("::");
        if path.starts_with("std::") || path.starts_with("std ::") {
            for (name, why) in BANNED_IMPORTS {
                if words(stmt).any(|w| w == *name) {
                    found.push((line_no, format!("`use std::…{name}`: {why}")));
                }
            }
        }
        line_no += offset_line(stmt);
        rest = after.get(end..).unwrap_or_default();
    }
    found
}

/// Where `word` first stands alone in `s`.
fn find_word(s: &str, word: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(at) = s.get(from..).and_then(|r| r.find(word)) {
        let start = from + at;
        let end = start + word.len();
        let ident = |c: char| c.is_alphanumeric() || c == '_';
        let before_ok = s
            .get(..start)
            .and_then(|b| b.chars().next_back())
            .is_none_or(|c| !ident(c));
        let after_ok = s
            .get(end..)
            .and_then(|a| a.chars().next())
            .is_none_or(|c| c.is_whitespace() || c == ':');
        if before_ok && after_ok {
            return Some(start);
        }
        from = end;
    }
    None
}

fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}

/// `text` with comments, string literals and character literals replaced by
/// spaces (line breaks kept, so line numbers stay right).
fn strip(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    let at = |k: usize| chars.get(k).copied();
    let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
    while let Some(c) = at(i) {
        // line comment
        if c == '/' && at(i + 1) == Some('/') {
            while let Some(c) = at(i) {
                if c == '\n' {
                    break;
                }
                out.push(' ');
                i += 1;
            }
            continue;
        }
        // block comment (nested)
        if c == '/' && at(i + 1) == Some('*') {
            let mut depth = 0usize;
            while let Some(c) = at(i) {
                if c == '/' && at(i + 1) == Some('*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if c == '*' && at(i + 1) == Some('/') {
                    depth = depth.saturating_sub(1);
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(blank(c));
                    i += 1;
                }
            }
            continue;
        }
        // raw string: r"..", r#".."#, br#".."#
        let ident_before = i > 0 && at(i - 1).is_some_and(|p| p.is_alphanumeric() || p == '_');
        if !ident_before && (c == 'r' || (c == 'b' && at(i + 1) == Some('r'))) {
            let start = if c == 'b' { i + 2 } else { i + 1 };
            let mut k = start;
            while at(k) == Some('#') {
                k += 1;
            }
            if at(k) == Some('"') {
                let hashes = k - start;
                for p in i..=k {
                    out.push(blank(at(p).unwrap_or(' ')));
                }
                i = k + 1;
                while let Some(c) = at(i) {
                    if c == '"' && (1..=hashes).all(|h| at(i + h) == Some('#')) {
                        for _ in 0..=hashes {
                            out.push(' ');
                        }
                        i += hashes + 1;
                        break;
                    }
                    out.push(blank(c));
                    i += 1;
                }
                continue;
            }
        }
        // string
        if c == '"' {
            out.push(' ');
            i += 1;
            while let Some(c) = at(i) {
                if c == '\\' {
                    out.push(' ');
                    out.push(blank(at(i + 1).unwrap_or(' ')));
                    i += 2;
                    continue;
                }
                out.push(blank(c));
                i += 1;
                if c == '"' {
                    break;
                }
            }
            continue;
        }
        // character literal (not a lifetime): 'x' or '\..'
        if c == '\'' {
            let close = if at(i + 1) == Some('\\') {
                (i + 2..i + 12).find(|&k| at(k) == Some('\''))
            } else if at(i + 2) == Some('\'') {
                Some(i + 2)
            } else {
                None
            };
            if let Some(end) = close {
                for _ in i..=end {
                    out.push(' ');
                }
                i = end + 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `code` (already stripped) with every item under `#[cfg(test)]` blanked:
/// a `mod … { … }` or `fn … { … }` up to its closing brace, or a one-line
/// item up to its `;`.
fn blank_test_items(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let mut keep = vec![true; lines.len()];
    let mut i = 0usize;
    while i < lines.len() {
        if !lines.get(i).is_some_and(|l| is_cfg_test(l.trim())) {
            i += 1;
            continue;
        }
        // from the attribute to the end of the item
        let mut depth = 0i64;
        let mut opened = false;
        let mut j = i;
        while j < lines.len() {
            let line = lines.get(j).copied().unwrap_or_default();
            if let Some(slot) = keep.get_mut(j) {
                *slot = false;
            }
            let is_attr = line.trim_start().starts_with("#[");
            for ch in line.chars() {
                match ch {
                    '{' => {
                        depth += 1;
                        opened = true;
                    }
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            if !is_attr && ((opened && depth <= 0) || (!opened && line.trim_end().ends_with(';'))) {
                break;
            }
            j += 1;
        }
        i = j + 1;
    }
    lines
        .iter()
        .zip(keep)
        .map(|(l, k)| if k { *l } else { "" })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines_of(text: &str) -> Vec<usize> {
        scan(text).into_iter().map(|(l, _)| l).collect()
    }

    #[test]
    fn finds_the_calls_a_browser_cannot_make() {
        let text = "fn a() {\n    std::thread::spawn(|| {});\n    let d = std::env::temp_dir();\n    let n = std::process::id();\n    let _ = rx.recv_timeout(d);\n}\n";
        assert_eq!(lines_of(text), vec![2, 3, 4, 5]);
    }

    #[test]
    fn finds_std_clock_imports_over_several_lines() {
        let text = "use std::time::{\n    Duration,\n    Instant,\n};\nuse std::{fs, thread};\nuse web_time::Instant;\n";
        assert_eq!(lines_of(text), vec![1, 5]);
    }

    #[test]
    fn web_time_and_platform_calls_are_fine() {
        let text = "use std::time::Duration;\nuse rcraft_core::platform::{self, Instant};\nfn a() { let t = Instant::now(); platform::spawn(\"x\", || ()); platform::sleep(t.elapsed()); }\n";
        assert!(scan(text).is_empty(), "{:?}", scan(text));
    }

    #[test]
    fn comments_and_strings_do_not_count() {
        let text = "// std::thread::spawn here\n/* temp_dir() */\nconst S: &str = \"process::id()\";\nconst R: &str = r#\"thread::sleep \"\"#;\nlet c = '{';\n";
        assert!(scan(text).is_empty(), "{:?}", scan(text));
    }

    #[test]
    fn test_code_does_not_count() {
        let text = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn b() { std::thread::sleep(d); let c = '}'; }\n}\nfn c() { std::thread::sleep(d); }\n";
        assert_eq!(lines_of(text), vec![6]);
    }

    #[test]
    fn target_branches_count() {
        let text = "#[cfg(target_arch = \"wasm32\")]\nfn a() {}\nfn b() { if cfg!(target_arch = \"x86_64\") {} }\n";
        assert_eq!(lines_of(text), vec![1, 3]);
    }

    #[test]
    fn names_inside_other_names_do_not_count() {
        let text = "fn a() { my_thread::spawn(); web_std::thread::x(); let z = not_temp_dir(); }\n";
        assert!(scan(text).is_empty(), "{:?}", scan(text));
    }

    #[test]
    fn the_seam_is_matched_by_file_and_folder() {
        assert!(in_seam("crates/core/src/platform.rs"));
        assert!(in_seam("crates/ui-egui/src/platform/web.rs"));
        assert!(!in_seam("crates/ui-egui/src/app.rs"));
        assert!(!in_seam("crates/core/src/platform.rs.bak"));
    }

    #[test]
    fn a_test_module_declaration_is_found() {
        let code = strip("#[cfg(test)]\nmod menu_checks;\nmod other;\n");
        assert!(declares_test_module(&code, "menu_checks"));
        assert!(!declares_test_module(&code, "other"));
    }
}
