//! P2C.17w: the `Click to Open File:  name` line asdoc prints after every
//! line that writes a document is a link. On the desktop a click opens the
//! file with the program the computer uses for it. In the browser a click
//! downloads the newest copy of the file from R's own file system (each
//! `asdoc` line writes the whole file again, so it is read at the click).
//!
//! The line prints only the file's name, and `save()` may have named a
//! folder, so R is asked where the document of that name is (a hidden
//! query: nothing reaches History, the log or Results). The documents'
//! state is kept in R (`stata_ad`), so a kept workspace and a project zip
//! carry it; the browser writes the files again from it when they are
//! loaded ([`REWRITE_CODE`]).

use std::path::{Path, PathBuf};

use rcraft_engine::{Engine, FileTake, QueryId};

/// What asdoc prints before the file's name.
pub const MARK: &str = "Click to Open File:  ";

/// Largest document the browser hands over, in bytes.
const MAX_BYTES: u64 = 500_000_000;

/// The kinds of file asdoc writes: the only ones a click will open.
const KINDS: &[&str] = &["docx", "doc", "rtf", "xlsx", "html", "tex", "md"];

/// A piece of what a command printed.
#[derive(Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Lines to show as they are.
    Text(&'a str),
    /// A `Click to Open File:` line, with the file's name.
    File(&'a str),
}

/// Splits printed text into plain stretches and the file lines.
pub fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if let Some(name) = bare.strip_prefix(MARK) {
            let name = name.trim();
            if !name.is_empty() {
                if at > start {
                    out.push(Piece::Text(&text[start..at]));
                }
                out.push(Piece::File(name));
                start = at + line.len();
            }
        }
        at += line.len();
    }
    if start < text.len() {
        out.push(Piece::Text(&text[start..]));
    }
    out
}

/// What a hover says a click on the file's name does.
pub fn click_tip() -> &'static str {
    if crate::platform::saves_as_download() {
        "Click to download the newest copy of this file"
    } else {
        "Click to open this file"
    }
}

/// Whether `text` has a file line (a quick look, before splitting).
pub fn has_file_line(text: &str) -> bool {
    text.contains(MARK)
}

/// Whether `name` is a kind of file asdoc writes.
pub fn is_document(name: &str) -> bool {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| KINDS.contains(&e.as_str()))
}

/// R that says where the document called `name` is: the newest one written
/// with that name, or nothing when there is none. (The helper keeps its
/// documents in the workspace's `stata_ad`; this runs inside `local()`, so
/// it names the global environment.)
pub fn locate_code(name: &str) -> String {
    format!(
        "local({{ n <- {}; g <- globalenv(); f <- character(0); \
         if (exists(\"stata_ad\", envir = g, inherits = FALSE)) {{ a <- get(\"stata_ad\", envir = g); \
         f <- unique(c(a$current, names(a$docs))) }}; \
         f <- f[basename(f) == n]; cat(if (length(f)) f[[1L]] else \"\") }})",
        rcraft_rcodegen::r_string(name)
    )
}

/// R that writes the documents kept in `stata_ad` again where their files
/// are missing (the browser's file system starts empty on every visit),
/// from the kept state, with the writers asdoc itself uses.
pub const REWRITE_CODE: &str = "local({ g <- globalenv(); \
has <- function(n, mode = \"any\") exists(n, envir = g, mode = mode, inherits = FALSE); \
if (!has(\"stata_ad\") || !has(\"stata_ad_render\", \"function\") || !has(\"stata_ad_format\", \"function\")) return(invisible(NULL)); \
a <- get(\"stata_ad\", envir = g); render <- get(\"stata_ad_render\", envir = g); fmt <- get(\"stata_ad_format\", envir = g); \
for (f in names(a$docs)) { if (file.exists(f)) next; \
tryCatch({ dir.create(dirname(f), showWarnings = FALSE, recursive = TRUE); \
writeBin(render(a$docs[[f]], fmt(f)), f) }, error = function(e) NULL) } })";

/// What a click on a file line is doing.
#[derive(Debug)]
pub struct Open {
    name: String,
    stage: Stage,
}

#[derive(Debug)]
enum Stage {
    /// R was asked where the file is.
    Asked(QueryId),
    /// The browser is reading the file from R.
    Reading(PathBuf),
}

/// How a click ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    /// Still going: call again next frame.
    Waiting,
    /// Finished; the words to show, if any.
    Finished(Option<String>),
}

/// What to say when the file is gone.
pub fn gone(name: &str) -> String {
    format!("{name} is not there any more. Run the asdoc line again to write it.")
}

impl Open {
    /// Starts a click on the file called `name`: asks R where it is.
    pub fn start(engine: &mut Engine, name: &str) -> Open {
        Open {
            name: name.to_string(),
            stage: Stage::Asked(engine.query(&locate_code(name))),
        }
    }

    /// Called every frame until it is done.
    pub fn step(&mut self, engine: &mut Engine) -> Done {
        loop {
            match &self.stage {
                Stage::Asked(id) => {
                    let Some(answer) = engine.query_result(*id) else {
                        return Done::Waiting;
                    };
                    let path = answer.text.trim().to_string();
                    if !answer.ok || path.is_empty() || !is_document(&path) {
                        return Done::Finished(Some(gone(&self.name)));
                    }
                    let path = PathBuf::from(path);
                    if crate::platform::saves_as_download() {
                        self.stage = Stage::Reading(path);
                    } else {
                        return Done::Finished(open_on_computer(&self.name, &path));
                    }
                }
                Stage::Reading(path) => {
                    return match engine.read_written(path, MAX_BYTES) {
                        FileTake::Later => Done::Waiting,
                        FileTake::Bytes(bytes) => {
                            Done::Finished(crate::platform::download(&self.name, &bytes).err().map(
                                |why| format!("The browser did not download {}: {why}", self.name),
                            ))
                        }
                        FileTake::TooLarge => Done::Finished(Some(format!(
                            "{} is over {} MB, too big for the browser to download.",
                            self.name,
                            MAX_BYTES / 1_000_000
                        ))),
                        // R has no such file now
                        FileTake::Failed(_) => Done::Finished(Some(gone(&self.name))),
                    };
                }
            }
        }
    }
}

/// Opens the file on the computer; the words to show when it cannot be.
fn open_on_computer(name: &str, path: &Path) -> Option<String> {
    if !crate::platform::is_file(path) {
        return Some(gone(name));
    }
    crate::platform::open_file(path)
        .err()
        .map(|why| format!("The computer would not open {name}: {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_line_is_cut_out_of_the_text_around_it() {
        let text = "(printed)\nClick to Open File:  t.docx\nafter\n";
        assert_eq!(
            pieces(text),
            vec![
                Piece::Text("(printed)\n"),
                Piece::File("t.docx"),
                Piece::Text("after\n")
            ]
        );
    }

    #[test]
    fn two_file_lines_and_a_bare_one() {
        let text = "Click to Open File:  a.docx\nClick to Open File:  b b.rtf";
        assert_eq!(
            pieces(text),
            vec![Piece::File("a.docx"), Piece::File("b b.rtf")]
        );
    }

    #[test]
    fn text_without_a_file_line_stays_whole() {
        assert_eq!(
            pieces("hello\nthere\n"),
            vec![Piece::Text("hello\nthere\n")]
        );
        assert!(pieces("").is_empty());
        assert!(!has_file_line("hello"));
        // the mark alone, with no name, is text
        assert_eq!(
            pieces("Click to Open File:  \n"),
            vec![Piece::Text("Click to Open File:  \n")]
        );
        // the mark in the middle of a line is text
        assert_eq!(
            pieces("see Click to Open File:  x.docx\n"),
            vec![Piece::Text("see Click to Open File:  x.docx\n")]
        );
    }

    #[test]
    fn windows_line_ends_do_not_stay_in_the_name() {
        assert_eq!(
            pieces("Click to Open File:  t.docx\r\n"),
            vec![Piece::File("t.docx")]
        );
    }

    #[test]
    fn only_the_kinds_asdoc_writes_are_documents() {
        for ok in [
            "a.docx", "a.DOC", "a.rtf", "a.xlsx", "a.html", "a.tex", "a.md",
        ] {
            assert!(is_document(ok), "{ok}");
        }
        for no in ["a.exe", "a.bat", "a", "a.docx.exe", ""] {
            assert!(!is_document(no), "{no}");
        }
    }

    #[test]
    fn the_locate_code_quotes_the_name() {
        let code = locate_code("it's \"a\".docx");
        assert!(code.contains("\"it's \\\"a\\\".docx\""), "{code}");
    }

    #[test]
    fn the_gone_message_says_what_to_do() {
        let words = gone("t.docx");
        assert!(words.starts_with("t.docx is not there any more."));
        assert!(words.contains("asdoc line"));
    }
}
