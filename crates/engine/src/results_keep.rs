//! Results kept between visits (P8.5.5b): the History and the Results window
//! written as bytes, and read back, so the browser edition can offer them
//! again after a reload. Only the browser edition uses it; the desktop never
//! calls it.
//!
//! The bytes are blocks, each a line `@@ <kind> <byte count>` then that many
//! bytes then a newline, so any text (and a plot's PNG) can sit in one. A
//! damaged text is not a result set (`None`); a block of a kind not known is
//! skipped. Nothing here trusts the bytes: counts are checked against what
//! is left and the sizes read are capped.

use std::path::Path;

use rcraft_rhost::Stream;
use rcraft_rproto::table::parse_table;
use rcraft_rproto::{escape, unescape};

use crate::history::{History, Outcome, Source};
use crate::results::{Item, Results};

const HEADER: &[u8] = b"RCRAFT-RESULTS 1\n";

/// Most bytes kept: the newest commands stay, older ones are left out.
pub const MAX_BYTES: usize = 40 * 1024 * 1024;
/// Most commands read back.
const MAX_COMMANDS: usize = 5_000;
/// Most items one command may hold.
const MAX_ITEMS: usize = 5_000;

/// What one command left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptCommand {
    pub source: Source,
    pub code: String,
    pub outcome: Option<Outcome>,
    pub items: Vec<KeptItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeptItem {
    Text {
        stderr: bool,
        text: String,
    },
    /// A table, as the file R writes it.
    Table(String),
    Warning(String),
    Notice(String),
    Error {
        message: String,
        call: String,
    },
    /// A picture: its file name and its PNG.
    Plot {
        name: String,
        png: Vec<u8>,
    },
}

fn block(out: &mut Vec<u8>, kind: &str, body: &[u8]) {
    out.extend_from_slice(format!("@@ {kind} {}\n", body.len()).as_bytes());
    out.extend_from_slice(body);
    out.push(b'\n');
}

fn source_text(source: &Source) -> String {
    match source {
        Source::Typed => "typed".into(),
        Source::Script => "script".into(),
        Source::Menu(name) => format!("menu {}", escape(name)),
    }
}

fn source_from(text: &str) -> Source {
    match text {
        "script" => Source::Script,
        "typed" => Source::Typed,
        other => match other.strip_prefix("menu ") {
            Some(name) => Source::Menu(unescape(name)),
            None => Source::Typed,
        },
    }
}

fn outcome_text(outcome: Option<Outcome>) -> &'static str {
    match outcome {
        None => "running",
        Some(Outcome::Ok) => "ok",
        Some(Outcome::Error) => "error",
        Some(Outcome::Interrupted) => "interrupted",
        Some(Outcome::Crashed) => "crashed",
    }
}

fn outcome_from(text: &str) -> Option<Outcome> {
    match text {
        "ok" => Some(Outcome::Ok),
        "error" => Some(Outcome::Error),
        "interrupted" => Some(Outcome::Interrupted),
        "crashed" => Some(Outcome::Crashed),
        // a command that was still running when it was kept did not finish
        _ => Some(Outcome::Interrupted),
    }
}

/// The History and Results written as bytes. `png` gives a plot's bytes by
/// its path (a plot it cannot give is left out). The oldest commands are
/// left out when the bytes would pass [`MAX_BYTES`].
pub fn dump(
    history: &History,
    results: &Results,
    png: &dyn Fn(&Path) -> Option<Vec<u8>>,
) -> Vec<u8> {
    let mut commands: Vec<Vec<u8>> = Vec::new();
    for entry in history.entries() {
        let mut one = Vec::new();
        let head = format!(
            "{}\t{}\n{}",
            source_text(&entry.source),
            outcome_text(entry.outcome),
            entry.code
        );
        block(&mut one, "cmd", head.as_bytes());
        if let Some(b) = results
            .blocks()
            .iter()
            .rev()
            .find(|b| b.command == entry.id)
        {
            for item in &b.items {
                match item {
                    Item::Text {
                        text,
                        table: Some(table),
                        ..
                    } => block(&mut one, "tab", table.to_wire(text).as_bytes()),
                    Item::Text {
                        stream,
                        text,
                        table: None,
                    } => {
                        let kind = if *stream == Stream::Stderr {
                            "err"
                        } else {
                            "out"
                        };
                        block(&mut one, kind, text.as_bytes());
                    }
                    Item::Warning(s) => block(&mut one, "warn", s.as_bytes()),
                    Item::Notice(s) => block(&mut one, "note", s.as_bytes()),
                    Item::Error { message, call } => {
                        let body = format!("{}\t{}", escape(message), escape(call));
                        block(&mut one, "error", body.as_bytes());
                    }
                    Item::Plot { path } => {
                        if let Some(bytes) = png(path) {
                            let name = path
                                .file_name()
                                .map_or_else(|| "plot.png".into(), |n| n.to_string_lossy());
                            let mut body = format!("{}\n", name.replace('\n', " ")).into_bytes();
                            body.extend_from_slice(&bytes);
                            block(&mut one, "plot", &body);
                        }
                    }
                }
            }
        }
        commands.push(one);
    }
    // the newest stay when there is too much
    let mut total = HEADER.len();
    let mut kept: Vec<&Vec<u8>> = Vec::new();
    for one in commands.iter().rev() {
        if total + one.len() > MAX_BYTES {
            break;
        }
        total += one.len();
        kept.push(one);
    }
    let mut out = HEADER.to_vec();
    for one in kept.into_iter().rev() {
        out.extend_from_slice(one);
    }
    out
}

/// Reads the bytes [`dump`] wrote; `None` when they are not that.
pub fn parse(bytes: &[u8]) -> Option<Vec<KeptCommand>> {
    let mut rest = bytes.strip_prefix(HEADER)?;
    let mut commands: Vec<KeptCommand> = Vec::new();
    while !rest.is_empty() {
        let end = rest.iter().position(|b| *b == b'\n')?;
        let line = std::str::from_utf8(rest.get(..end)?).ok()?;
        let mut words = line.strip_prefix("@@ ")?.split(' ');
        let kind = words.next()?;
        let len: usize = words.next()?.parse().ok()?;
        let after = rest.get(end + 1..)?;
        let body = after.get(..len)?;
        rest = after.get(len..)?.strip_prefix(b"\n")?;
        let text = || std::str::from_utf8(body).ok().map(str::to_string);
        if kind == "cmd" {
            if commands.len() >= MAX_COMMANDS {
                return None;
            }
            let all = text()?;
            let (head, code) = all.split_once('\n')?;
            let (source, outcome) = head.split_once('\t')?;
            commands.push(KeptCommand {
                source: source_from(source),
                code: code.to_string(),
                outcome: outcome_from(outcome),
                items: Vec::new(),
            });
            continue;
        }
        let item = match kind {
            "out" => KeptItem::Text {
                stderr: false,
                text: text()?,
            },
            "err" => KeptItem::Text {
                stderr: true,
                text: text()?,
            },
            "tab" => KeptItem::Table(text()?),
            "warn" => KeptItem::Warning(text()?),
            "note" => KeptItem::Notice(text()?),
            "error" => {
                let all = text()?;
                let (message, call) = all.split_once('\t')?;
                KeptItem::Error {
                    message: unescape(message),
                    call: unescape(call),
                }
            }
            "plot" => {
                let at = body.iter().position(|b| *b == b'\n')?;
                let name = std::str::from_utf8(body.get(..at)?).ok()?.to_string();
                KeptItem::Plot {
                    name,
                    png: body.get(at + 1..)?.to_vec(),
                }
            }
            // a kind from a later version
            _ => continue,
        };
        let command = commands.last_mut()?;
        if command.items.len() >= MAX_ITEMS {
            return None;
        }
        command.items.push(item);
    }
    Some(commands)
}

/// Puts what was kept back into History and Results. `put_plot` gives a
/// plot's PNG to R's file system and answers with the path R reads it at
/// (`None` leaves the plot out). Ids are made new, so a command run after
/// this follows the restored ones.
pub fn restore(
    history: &mut History,
    results: &mut Results,
    kept: Vec<KeptCommand>,
    put_plot: &mut dyn FnMut(&str, &[u8]) -> Option<std::path::PathBuf>,
) {
    for command in kept {
        let id = history.push(command.source, &command.code);
        results.begin(id);
        for item in command.items {
            let made = match item {
                KeptItem::Text { stderr, text } => Item::Text {
                    stream: if stderr {
                        Stream::Stderr
                    } else {
                        Stream::Stdout
                    },
                    text,
                    table: None,
                },
                KeptItem::Table(wire) => match parse_table(&wire) {
                    Ok((table, printed)) => Item::Text {
                        stream: Stream::Stdout,
                        text: printed,
                        table: Some(Box::new(table)),
                    },
                    // a table that does not read is left out
                    Err(_) => continue,
                },
                KeptItem::Warning(s) => Item::Warning(s),
                KeptItem::Notice(s) => Item::Notice(s),
                KeptItem::Error { message, call } => Item::Error { message, call },
                KeptItem::Plot { name, png } => match put_plot(&name, &png) {
                    Some(path) => Item::Plot { path },
                    None => continue,
                },
            };
            results.add(id, made);
        }
        if let Some(outcome) = command.outcome {
            history.set_outcome(id, outcome);
            results.finish(id, outcome);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::table::ResultTable;
    use std::path::PathBuf;

    fn sample() -> (History, Results) {
        let mut history = History::new();
        let mut results = Results::new();
        let a = history.push(
            Source::Menu("Statistics > Summary".into()),
            "summary(x)\n# é",
        );
        results.begin(a);
        results.add(
            a,
            Item::Text {
                stream: Stream::Stdout,
                text: "  x\n1 2\n".into(),
                table: Some(Box::new(ResultTable {
                    columns: vec!["x".into()],
                    numeric: vec![true],
                    rows: vec![("1".into(), vec!["2".into()])],
                    model_wire: "kind\tlm".into(),
                    ..ResultTable::default()
                })),
            },
        );
        results.add(
            a,
            Item::Text {
                stream: Stream::Stderr,
                text: "a message\n@@ tab 3\n".into(),
                table: None,
            },
        );
        results.add(a, Item::Warning("careful".into()));
        results.add(
            a,
            Item::Plot {
                path: PathBuf::from("/tmp/p-1.png"),
            },
        );
        results.finish(a, Outcome::Ok);
        history.set_outcome(a, Outcome::Ok);
        let b = history.push(Source::Typed, "oops");
        results.begin(b);
        results.add(
            b,
            Item::Error {
                message: "bad\nthing".into(),
                call: "f(x)".into(),
            },
        );
        results.finish(b, Outcome::Error);
        history.set_outcome(b, Outcome::Error);
        (history, results)
    }

    fn png(_: &Path) -> Option<Vec<u8>> {
        Some(vec![137, 80, 78, 71, 10, 0, 255, 10])
    }

    #[test]
    fn results_come_back_as_they_went() {
        let (history, results) = sample();
        let bytes = dump(&history, &results, &png);
        let kept = parse(&bytes).unwrap();
        assert_eq!(kept.len(), 2);
        let mut h2 = History::new();
        let mut r2 = Results::new();
        restore(&mut h2, &mut r2, kept, &mut |name, _| {
            Some(PathBuf::from(format!("/home/web_user/uploads/{name}")))
        });
        assert_eq!(h2.entries().len(), 2);
        assert_eq!(h2.entries()[0].code, "summary(x)\n# é");
        assert_eq!(
            h2.entries()[0].source,
            Source::Menu("Statistics > Summary".into())
        );
        assert_eq!(h2.entries()[1].outcome, Some(Outcome::Error));
        let items = &r2.blocks()[0].items;
        assert_eq!(items.len(), 4);
        match &items[0] {
            Item::Text {
                table: Some(t),
                text,
                ..
            } => {
                assert_eq!(text, "  x\n1 2\n");
                assert_eq!(t.model_wire, "kind\tlm");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(&items[3], Item::Plot { path } if path.ends_with("p-1.png")));
        assert!(
            matches!(&r2.blocks()[1].items[0], Item::Error { message, .. } if message == "bad\nthing")
        );
        // a command run now comes after the restored ones
        assert_eq!(h2.push(Source::Typed, "x"), 3);
    }

    #[test]
    fn damaged_bytes_are_not_results_and_never_a_crash() {
        let (history, results) = sample();
        let bytes = dump(&history, &results, &png);
        assert!(parse(b"").is_none());
        assert!(parse(b"RCRAFT-RESULTS 2\n").is_none());
        for cut in 0..bytes.len() {
            let _ = parse(&bytes[..cut]);
        }
        let mut lying = bytes.clone();
        lying.extend_from_slice(b"@@ out 99999\nshort\n");
        assert!(parse(&lying).is_none());
        // an item before any command is refused
        assert!(parse(b"RCRAFT-RESULTS 1\n@@ out 1\nx\n").is_none());
    }

    #[test]
    fn a_block_of_a_kind_not_known_is_skipped() {
        let mut bytes = HEADER.to_vec();
        block(&mut bytes, "cmd", b"typed\tok\n1+1");
        block(&mut bytes, "future", b"???");
        block(&mut bytes, "out", b"[1] 2\n");
        let kept = parse(&bytes).unwrap();
        assert_eq!(kept[0].items.len(), 1);
    }

    #[test]
    fn the_oldest_commands_go_when_there_is_too_much() {
        let mut history = History::new();
        let results = Results::new();
        let big = "x".repeat(MAX_BYTES / 2 + 1);
        for _ in 0..3 {
            history.push(Source::Typed, &big);
        }
        let kept = parse(&dump(&history, &results, &png)).unwrap();
        assert_eq!(kept.len(), 1);
    }
}
