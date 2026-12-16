//! The browser edition's autosave (P8.5.5): the script and the kept plan are
//! written to the browser's own storage a moment after they change, so a
//! closed tab or a crash loses nothing; the next visit offers to restore them.
//!
//! The text is one string under one key, made of blocks. Each block is a line
//! `@@ <kind> <byte count>`, then that many bytes, then a newline, so a script
//! may hold any text. A damaged or unknown text is not an autosave (`None`),
//! and a block of a kind not known is skipped, so a later version may add
//! blocks. Keeping an autosave is a convenience: nothing here fails loudly.

/// The storage key.
pub const KEY: &str = "autosave";

/// Largest autosave kept, in bytes: the browser's storage is about 5 MB in
/// all, and the preferences share it.
pub const MAX_BYTES: usize = 3 * 1024 * 1024;

const HEADER: &str = "RCRAFT-AUTOSAVE 1";

/// What an autosave holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Saved {
    /// When it was made, in words (the browser's own date format).
    pub stamp: String,
    /// The session's name.
    pub name: String,
    /// The script.
    pub script: String,
    /// The kept plan, as its Markdown file.
    pub plan: Option<String>,
    /// R's workspace is kept in the browser's database as well.
    pub data: bool,
}

impl Saved {
    /// The text to keep, or `None` when it is over [`MAX_BYTES`].
    pub fn to_text(&self) -> Option<String> {
        let mut out = format!("{HEADER}\n");
        block(&mut out, "stamp", &self.stamp);
        block(&mut out, "name", &self.name);
        block(&mut out, "script", &self.script);
        if let Some(plan) = &self.plan {
            block(&mut out, "plan", plan);
        }
        if self.data {
            block(&mut out, "data", "1");
        }
        (out.len() <= MAX_BYTES).then_some(out)
    }

    /// An autosave read back, or `None` for text that is not one.
    pub fn parse(text: &str) -> Option<Saved> {
        let mut rest = text.strip_prefix(HEADER)?.strip_prefix('\n')?;
        let mut saved = Saved::default();
        let mut has_script = false;
        while !rest.is_empty() {
            let (line, after) = rest.split_once('\n')?;
            let mut words = line.strip_prefix("@@ ")?.split(' ');
            let kind = words.next()?;
            let len: usize = words.next()?.parse().ok()?;
            let body = after.get(..len)?;
            rest = after.get(len..)?.strip_prefix('\n')?;
            match kind {
                "stamp" => saved.stamp = body.to_string(),
                "name" => saved.name = body.to_string(),
                "script" => {
                    saved.script = body.to_string();
                    has_script = true;
                }
                "plan" => saved.plan = Some(body.to_string()),
                "data" => saved.data = body == "1",
                _ => {}
            }
        }
        has_script.then_some(saved)
    }

    /// Whether there is anything worth offering back: a script that is not
    /// the one a new session starts with, or a plan.
    pub fn is_worth_restoring(&self, start: &str) -> bool {
        (self.script.trim() != start.trim() && !self.script.trim().is_empty())
            || self.plan.is_some()
            || self.data
    }

    /// The script's lines.
    pub fn lines(&self) -> usize {
        self.script.lines().count()
    }
}

fn block(out: &mut String, kind: &str, body: &str) {
    out.push_str(&format!("@@ {kind} {}\n{body}\n", body.len()));
}

/// When to write: the text is kept once it has stopped changing for a moment
/// and whenever it has changed since the last write.
#[derive(Debug, Default)]
pub struct Autosave {
    /// The text last kept (or found unchanged).
    last: Option<String>,
    /// The time (seconds) of the last look.
    looked: f64,
    /// Said once that the browser would not keep it.
    complained: bool,
}

/// Seconds between looks at what has changed.
const EVERY: f64 = 2.0;

impl Autosave {
    /// Whether it is time to look at the session again, at `now` seconds.
    pub fn due(&mut self, now: f64) -> bool {
        if now - self.looked >= EVERY || now < self.looked {
            self.looked = now;
            return true;
        }
        false
    }

    /// Forgets what was kept (the session went back to blank).
    pub fn forget(&mut self) {
        self.last = None;
    }

    /// Keeps `saved` if it differs from what was kept last. Returns what to
    /// tell the user, once, when the browser would not keep it.
    pub fn keep(&mut self, saved: &Saved, put: impl Fn(&str) -> bool) -> Option<String> {
        let Some(text) = saved.to_text() else {
            return self.complain(
                "The script and plan are too large for the browser to keep an autosave.",
            );
        };
        // the stamp changes every time: compare without it
        let body = text.split_once("@@ name").map(|(_, rest)| rest.to_string());
        if self.last == body {
            return None;
        }
        if put(&text) {
            self.last = body;
            self.complained = false;
            None
        } else {
            self.complain(
                "The browser would not keep an autosave (its storage may be full or blocked).",
            )
        }
    }

    fn complain(&mut self, text: &str) -> Option<String> {
        if self.complained {
            return None;
        }
        self.complained = true;
        Some(text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn saved() -> Saved {
        Saved {
            stamp: "12/15/2026, 4:05:00 PM".into(),
            name: "R 1".into(),
            script: "x <- 1\n@@ script 5\nlibrary(é)\n".into(),
            plan: Some("# Plan\n".into()),
            data: true,
        }
    }

    #[test]
    fn it_comes_back_as_it_went_even_with_marker_lines_and_accents() {
        let s = saved();
        let text = s.to_text().unwrap();
        assert_eq!(Saved::parse(&text), Some(s));
    }

    #[test]
    fn a_damaged_text_is_not_an_autosave_and_never_a_crash() {
        let text = saved().to_text().unwrap();
        assert_eq!(Saved::parse(""), None);
        assert_eq!(Saved::parse("RCRAFT-AUTOSAVE 2\n"), None);
        // cut anywhere, including inside an accented letter
        for cut in 0..text.len() {
            if let Some(part) = text.get(..cut) {
                let _ = Saved::parse(part);
            }
        }
        let lying = text.replacen("@@ script ", "@@ script 9", 1);
        assert_eq!(Saved::parse(&lying), None);
        assert_eq!(
            Saved::parse("RCRAFT-AUTOSAVE 1\n@@ name 99999999999999999999\nx\n"),
            None
        );
    }

    #[test]
    fn a_block_of_a_kind_not_known_is_skipped() {
        let text = format!("{HEADER}\n@@ future 3\nabc\n@@ script 2\nhi\n");
        let s = Saved::parse(&text).unwrap();
        assert_eq!(s.script, "hi");
    }

    #[test]
    fn a_new_session_is_not_worth_offering_back() {
        let start = "# a new session\n";
        let mut s = Saved {
            script: start.to_string(),
            ..Saved::default()
        };
        assert!(!s.is_worth_restoring(start));
        s.script = "  ".into();
        assert!(!s.is_worth_restoring(start));
        s.script = "x <- 1".into();
        assert!(s.is_worth_restoring(start));
        s.script = start.to_string();
        s.plan = Some("plan".into());
        assert!(s.is_worth_restoring(start));
        s.plan = None;
        assert!(!s.is_worth_restoring(start));
        s.data = true;
        assert!(s.is_worth_restoring(start));
    }

    #[test]
    fn too_large_is_not_kept_and_is_said_once() {
        let mut a = Autosave::default();
        let big = Saved {
            script: "x".repeat(MAX_BYTES),
            ..Saved::default()
        };
        assert!(big.to_text().is_none());
        assert!(a.keep(&big, |_| true).is_some());
        assert!(a.keep(&big, |_| true).is_none());
    }

    #[test]
    fn it_writes_only_what_changed_and_says_when_the_browser_refuses() {
        let writes = Cell::new(0);
        let mut a = Autosave::default();
        let mut s = saved();
        assert!(a
            .keep(&s, |_| {
                writes.set(writes.get() + 1);
                true
            })
            .is_none());
        // only the stamp changed: nothing to write
        s.stamp = "later".into();
        assert!(a
            .keep(&s, |_| {
                writes.set(writes.get() + 1);
                true
            })
            .is_none());
        assert_eq!(writes.get(), 1);
        s.script.push_str("y <- 2\n");
        assert!(a.keep(&s, |_| false).is_some());
        // told once; tried again next time
        assert!(a.keep(&s, |_| false).is_none());
        assert!(a.keep(&s, |_| true).is_none());
    }

    #[test]
    fn it_looks_every_two_seconds_and_survives_a_clock_that_goes_back() {
        let mut a = Autosave::default();
        assert!(a.due(5.0));
        assert!(!a.due(6.0));
        assert!(a.due(7.1));
        assert!(a.due(1.0));
    }
}
