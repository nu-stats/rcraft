//! Feedback notes: what a user finds not working, missing or worth
//! improving, typed in Help > Feedback and ideas (or `feedback` in the
//! Command window) and kept on this computer, in `feedback.md` in RCraft's
//! folder. Nothing is sent anywhere.
//!
//! The file is plain text, a note to a block, so a person can read it and the
//! `/teleport-comments` review (`.claude/skills/teleport-comments`) can mark
//! each note reviewed or done:
//!
//! ```text
//! ## 3 | 2026-12-05 | Not working | new
//! Where: Statistics > Linear regression
//! The words of the note, on as many lines as it has.
//! ```

use std::path::{Path, PathBuf};

use rcraft_rhost::library::app_data_dir;
use rcraft_rhost::Env;

/// The file's name in RCraft's folder.
pub const FILE: &str = "feedback.md";
/// The longest note kept, in characters; the rest is cut.
pub const MAX_NOTE: usize = 10_000;
/// The most of the file that is read, in bytes.
const MAX_FILE: u64 = 8 * 1024 * 1024;

const TOP: &str = "# RCraft feedback\n\n\
Notes typed in Help > Feedback and ideas. They stay on this computer. \
Each starts with `## number | date | kind | status`; the status is `new` until the notes are reviewed.\n";

/// What a note is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    NotWorking,
    Missing,
    Improvement,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::NotWorking, Kind::Missing, Kind::Improvement];

    pub fn label(self) -> &'static str {
        match self {
            Kind::NotWorking => "Not working",
            Kind::Missing => "Missing",
            Kind::Improvement => "Improvement",
        }
    }

    /// What to write, for the window.
    pub fn hint(self) -> &'static str {
        match self {
            Kind::NotWorking => {
                "What you did, what you expected, and what happened instead (an error's words help)"
            }
            Kind::Missing => "A command, dialog, option or page you looked for and did not find",
            Kind::Improvement => "Anything that could be easier, clearer or quicker",
        }
    }

    fn of(label: &str) -> Option<Kind> {
        Kind::ALL
            .into_iter()
            .find(|k| k.label().eq_ignore_ascii_case(label.trim()))
    }
}

/// One note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: u32,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub kind: Kind,
    /// `new` until reviewed; then `reviewed …` or `done …`, as the review writes it.
    pub status: String,
    /// Where it was: a window, a dialog's menu path, a Stata command. May be empty.
    pub place: String,
    pub text: String,
}

impl Note {
    pub fn is_new(&self) -> bool {
        self.status.trim().eq_ignore_ascii_case("new")
    }
}

/// The file, in RCraft's folder; `None` where that folder is unknown.
pub fn file(env: &Env) -> Option<PathBuf> {
    app_data_dir(env).map(|d| d.join(FILE))
}

/// Whether a typed line asks for the feedback window: `feedback` alone.
pub fn is_command(line: &str) -> bool {
    matches!(line.trim(), "feedback" | "rc feedback")
}

/// The notes in a file's text; a block that cannot be read is left out.
pub fn parse(text: &str) -> Vec<Note> {
    let mut notes = Vec::new();
    let mut current: Option<(Note, Vec<&str>)> = None;
    let finish = |c: Option<(Note, Vec<&str>)>, notes: &mut Vec<Note>| {
        if let Some((mut note, lines)) = c {
            note.text = lines.join("\n").trim().to_string();
            notes.push(note);
        }
    };
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            finish(current.take(), &mut notes);
            current = header(head).map(|n| (n, Vec::new()));
            continue;
        }
        if let Some((note, lines)) = current.as_mut() {
            match line.strip_prefix("Where: ") {
                Some(place) if lines.is_empty() && note.place.is_empty() => {
                    note.place = place.trim().to_string();
                }
                // a line of the note that began `## ` or `Where: ` was saved
                // with a space before it
                _ => lines.push(
                    line.strip_prefix(' ')
                        .filter(|l| l.starts_with("## ") || l.starts_with("Where: "))
                        .unwrap_or(line),
                ),
            }
        }
    }
    finish(current.take(), &mut notes);
    notes
}

fn header(head: &str) -> Option<Note> {
    let mut parts = head.splitn(4, '|').map(str::trim);
    let id = parts.next()?.parse().ok()?;
    let date = parts.next()?.to_string();
    let kind = Kind::of(parts.next()?)?;
    let status = parts.next().unwrap_or("new").to_string();
    Some(Note {
        id,
        date,
        kind,
        status: if status.is_empty() {
            "new".into()
        } else {
            status
        },
        place: String::new(),
        text: String::new(),
    })
}

/// The file's text for these notes.
pub fn render(notes: &[Note]) -> String {
    let mut t = String::from(TOP);
    for n in notes {
        t.push_str(&format!(
            "\n## {} | {} | {} | {}\n",
            n.id,
            one_line(&n.date),
            n.kind.label(),
            one_line(&n.status)
        ));
        if !n.place.trim().is_empty() {
            t.push_str(&format!("Where: {}\n", one_line(&n.place)));
        }
        for (k, line) in n.text.lines().enumerate() {
            // a line that would read as a new note's start, or a first line
            // that would read as the place, keeps a space before it
            if line.starts_with("## ") || (k == 0 && line.starts_with("Where: ")) {
                t.push(' ');
            }
            t.push_str(line);
            t.push('\n');
        }
    }
    t
}

fn one_line(s: &str) -> String {
    s.replace(['\n', '\r', '|'], " ").trim().to_string()
}

/// The notes in the file, oldest first; none when it is missing or unreadable.
pub fn load(path: &Path) -> Vec<Note> {
    load_checked(path).unwrap_or_default()
}

/// The notes in the file, oldest first. A missing file has none; a file that
/// is there but cannot be read (not UTF-8, over 8 MB, or locked) is an error
/// that says so, so that nothing writes over it.
pub fn load_checked(path: &Path) -> Result<Vec<Note>, String> {
    let name = path.display();
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("The notes file {name} cannot be read ({e}).")),
        Ok(m) if m.len() > MAX_FILE => {
            return Err(format!(
                "The notes file {name} is over 8 MB, so RCraft does not read it."
            ))
        }
        Ok(_) => {}
    }
    let bytes =
        std::fs::read(path).map_err(|e| format!("The notes file {name} cannot be read ({e})."))?;
    let text = String::from_utf8(bytes).map_err(|_| {
        format!(
            "The notes file {name} is not UTF-8 text (was it saved from another editor?), \
             so RCraft cannot read it."
        )
    })?;
    Ok(parse(&text))
}

fn save(path: &Path, notes: &[Note]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, render(notes)).map_err(|e| format!("{}: {e}", path.display()))
}

/// Adds a note dated `date` to `notes`; the note as kept. The browser edition
/// keeps its notes in the page's storage, so this does not touch a file.
pub fn add_to(
    notes: &mut Vec<Note>,
    kind: Kind,
    place: &str,
    text: &str,
    date: &str,
) -> Result<Note, String> {
    let text: String = text.trim().chars().take(MAX_NOTE).collect();
    if text.is_empty() {
        return Err("The note is empty.".into());
    }
    let id = notes
        .iter()
        .map(|n| n.id)
        .max()
        .map_or(1, |m| m.saturating_add(1));
    let note = Note {
        id,
        date: date.to_string(),
        kind,
        status: "new".into(),
        place: one_line(place),
        text,
    };
    notes.push(note.clone());
    Ok(note)
}

/// Adds a note dated `date` and saves the file; the note as kept.
pub fn add(path: &Path, kind: Kind, place: &str, text: &str, date: &str) -> Result<Note, String> {
    let mut notes = load_checked(path)?;
    let note = add_to(&mut notes, kind, place, text, date)?;
    save(path, &notes)?;
    Ok(note)
}

/// Takes the note `id` out of `notes`.
pub fn remove_from(notes: &mut Vec<Note>, id: u32) -> Result<(), String> {
    let before = notes.len();
    notes.retain(|n| n.id != id);
    if notes.len() == before {
        return Err(format!("There is no note {id}."));
    }
    Ok(())
}

/// Takes a note out of the file.
pub fn remove(path: &Path, id: u32) -> Result<(), String> {
    let mut notes = load_checked(path)?;
    remove_from(&mut notes, id)?;
    save(path, &notes)
}

/// Every note as text to paste into a message, newest first.
pub fn as_text(notes: &[Note]) -> String {
    let mut t = String::new();
    for n in notes.iter().rev() {
        t.push_str(&format!(
            "{} ({}, {}, {})\n",
            n.kind.label(),
            n.date,
            if n.place.is_empty() {
                "no place given"
            } else {
                &n.place
            },
            n.status
        ));
        t.push_str(&n.text);
        t.push_str("\n\n");
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rcraft-feedback-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join(FILE)
    }

    #[test]
    fn notes_are_kept_numbered_and_read_back() {
        let f = temp("keep");
        assert!(load(&f).is_empty());
        let a = add(
            &f,
            Kind::NotWorking,
            "Statistics > Linear regression",
            "  Run did nothing.\nTwice.  ",
            "2026-12-05",
        )
        .unwrap();
        let b = add(&f, Kind::Improvement, "", "Bigger fonts", "2026-12-06").unwrap();
        assert_eq!((a.id, b.id), (1, 2));
        let notes = load(&f);
        assert_eq!(notes, vec![a.clone(), b.clone()]);
        assert_eq!(notes[0].text, "Run did nothing.\nTwice.");
        assert_eq!(notes[0].place, "Statistics > Linear regression");
        assert!(notes.iter().all(Note::is_new));
        // a removed note's number is not given again while a higher one stands
        remove(&f, 1).unwrap();
        assert!(remove(&f, 1).is_err());
        let c = add(&f, Kind::Missing, "Stata mode", "xtabond", "2026-12-07").unwrap();
        assert_eq!(c.id, 3);
        assert!(add(&f, Kind::Missing, "", "   ", "2026-12-07").is_err());
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }

    #[test]
    fn a_review_s_status_and_odd_text_survive() {
        let text = "# RCraft feedback\n\n## 4 | 2026-12-05 | missing | reviewed 2026-12-06\nWhere: Help\nline one\n\n## not a note\n## 5 | 2026-12-05 | Nonsense | new\nskipped\n## 6 | 2026-12-05 | Improvement\nno status\n";
        let notes = parse(text);
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert_eq!(notes[0].kind, Kind::Missing);
        assert_eq!(notes[0].status, "reviewed 2026-12-06");
        assert!(!notes[0].is_new());
        assert_eq!(notes[0].place, "Help");
        assert_eq!(notes[0].text, "line one");
        assert_eq!(notes[1].status, "new");
        // a note's own line that starts like a header, a pipe in the place
        let n = Note {
            id: 1,
            date: "2026-12-05".into(),
            kind: Kind::Improvement,
            status: "new".into(),
            place: "a | b\nc".into(),
            text: "## not a header\nWhere: not a place".into(),
        };
        let back = parse(&render(std::slice::from_ref(&n)));
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].text, n.text);
        assert_eq!(back[0].place, "a   b c");
        // with no place, a first line that starts like one stays the note's
        let n = Note {
            place: String::new(),
            text: "Where: the menus\nare".into(),
            ..n
        };
        let back = parse(&render(std::slice::from_ref(&n)));
        assert_eq!(
            (back[0].place.as_str(), back[0].text.as_str()),
            ("", "Where: the menus\nare")
        );
        // a very long note is cut
        let f = temp("long");
        let long = "x".repeat(MAX_NOTE + 50);
        assert_eq!(
            add(&f, Kind::Missing, "", &long, "d").unwrap().text.len(),
            MAX_NOTE
        );
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_written_over() {
        // Windows-1252 text (an "é" as the single byte 0xE9), as Notepad can save it
        let f = temp("cp1252");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        let old = b"# RCraft feedback\n\n## 1 | 2026-12-05 | Missing | new\nCaf\xe9 mode\n";
        std::fs::write(&f, old).unwrap();
        assert!(load_checked(&f).unwrap_err().contains("not UTF-8"));
        assert!(add(&f, Kind::Missing, "", "new note", "2026-12-06").is_err());
        assert!(remove(&f, 1).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), old, "the file was left alone");
        // a missing file is simply empty, and the first note makes it
        let g = temp("missing");
        assert_eq!(load_checked(&g), Ok(Vec::new()));
        assert!(add(&g, Kind::Missing, "", "first", "2026-12-06").is_ok());
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
        let _ = std::fs::remove_dir_all(g.parent().unwrap());
    }

    #[test]
    fn the_command_is_feedback_alone() {
        assert!(is_command(" feedback "));
        assert!(is_command("rc feedback"));
        assert!(!is_command("feedback <- 3"));
        assert!(!is_command("print(feedback)"));
    }

    #[test]
    fn notes_kept_without_a_file_number_render_and_come_back() {
        // the browser edition keeps the notes' text in the page's storage
        let mut notes = Vec::new();
        let a = add_to(&mut notes, Kind::Missing, "Help", "  first  ", "2026-12-21").unwrap();
        let b = add_to(&mut notes, Kind::NotWorking, "", "second", "2026-12-21").unwrap();
        assert_eq!((a.id, b.id), (1, 2));
        assert!(add_to(&mut notes, Kind::Missing, "", "   ", "2026-12-21").is_err());
        let back = parse(&render(&notes));
        assert_eq!(back, notes);
        remove_from(&mut notes, 1).unwrap();
        assert_eq!(notes.len(), 1);
        assert!(remove_from(&mut notes, 1).is_err());
        // the next number goes past the highest, so a removed one is not reused
        let c = add_to(&mut notes, Kind::Improvement, "", "third", "2026-12-21").unwrap();
        assert_eq!(c.id, 3);
    }
}
