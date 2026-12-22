//! Session protocol to R: request, result, stream, interrupt.
//!
//! This crate is the wire format only: no processes. `rhost` runs R and uses
//! these types.
//!
//! **Requests** go to R's standard input as text headers, then code bytes:
//!
//! ```text
//! RUN <id> <nbytes>\n<code bytes>\n
//! QUIT\n
//! ```
//!
//! **Frames** come back on R's standard output as lines that start with a
//! per-session token and a tab, mixed with whatever the code prints. Fields
//! are separated by tabs; free text is escaped (see [`escape`]). The token is
//! random per session, so printed output cannot be mistaken for a frame.
//!
//! ```text
//! <token>\tREADY\t<R version string>\t<R's process id>
//! <token>\tBEGIN\t<id>
//! <token>\tWARN\t<id>\t<message>
//! <token>\tERROR\t<id>\t<message>\t<call>
//! <token>\tTABLE\t<id>\t<file name>   (a table R printed: see [`table`])
//! <token>\tPLOT\t<id>\t<file name>    (a page R drew, as a PNG in the plot folder)
//! <token>\tSYNC\t<id>        (on standard error, just before END)
//! <token>\tEND\t<id>\t<ok|error|interrupted>
//! ```
//!
//! Everything else on standard output is the run's printed output; standard
//! error carries messages and is kept separate by the pipe itself.

pub mod model;
pub mod table;

use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::{BuildHasher, Hasher};

/// The R program that implements the other end. Run as
/// `Rscript --vanilla <file> <token>`.
pub const BOOTSTRAP_R: &str = include_str!("bootstrap.R");

/// P8.5 phase 5a: the user's R side of the browser edition's R helpers (typed
/// at R's console after the bootstrap, see [`console_start_lines`]).
pub const POOL_R: &str = include_str!("pool.R");

/// P8.5 phase 5a: faster permutation tests in the browser edition (typed at
/// R's console after [`POOL_R`]; the loop the Permutation test dialog writes
/// is answered with the same shuffles, computed in blocks or by the helpers).
pub const PERMUTE_R: &str = include_str!("permute.R");

/// P8.5 phase 5a: what each helper R is given at its console when the pool
/// starts (after `.rcraft_pool_token` is set to the pool's token).
pub const POOL_HELPER_R: &str = include_str!("pool_helper.R");

/// Where the user's R and the helpers keep a job's files in their own file
/// systems (the browser edition).
pub const POOL_DIR: &str = "/tmp/rcraft-pool";

/// Largest request (code) RCraft will send in one run.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024 * 1024;

/// What to write to R's standard input to end the session.
pub const QUIT: &[u8] = b"QUIT\n";

/// Identifies one run within a session.
pub type RunId = u64;

/// How a run ended, as reported by R.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Error,
    Interrupted,
}

/// One message from R's side of the protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    Ready {
        r_version: String,
        /// R's own process id (on Windows `Rscript` starts R as a child, so
        /// this differs from the id of the process RCraft started).
        pid: u32,
    },
    Begin {
        run: RunId,
    },
    Warning {
        run: RunId,
        message: String,
    },
    Error {
        run: RunId,
        message: String,
        call: String,
    },
    /// A table R printed, written to this file in the plot folder.
    Table {
        run: RunId,
        file: String,
    },
    /// A page R drew, written as a PNG to this file in the plot folder
    /// (P8.5.4a: a browser's R has files of its own, so RCraft learns of each
    /// page from R instead of listing the folder).
    Plot {
        run: RunId,
        file: String,
    },
    End {
        run: RunId,
        status: Status,
    },
    /// Sent on standard error just before `End`, so the reader of that stream
    /// can tell that everything R wrote there for the run has been read.
    Sync {
        run: RunId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProtoError {
    TooLarge(usize),
    BadFrame(String),
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtoError::TooLarge(n) => write!(
                f,
                "that is {n} bytes of code; the limit for one run is {MAX_REQUEST_BYTES}"
            ),
            ProtoError::BadFrame(why) => write!(f, "unreadable message from R: {why}"),
        }
    }
}

/// A random token for one session. Built from the standard library's
/// per-process random hash keys, so no extra crate is needed.
pub fn new_token() -> String {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(
        // the platform seam's clock: std's own panics in a browser
        rcraft_core::platform::SystemTime::now()
            .duration_since(rcraft_core::platform::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or_default(),
    );
    format!("rcraft{:016x}", hasher.finish())
}

/// The bytes that ask R to run `code`.
pub fn encode_run(id: RunId, code: &str) -> Result<Vec<u8>, ProtoError> {
    if code.len() > MAX_REQUEST_BYTES {
        return Err(ProtoError::TooLarge(code.len()));
    }
    let mut out = format!("RUN {id} {}\n", code.len()).into_bytes();
    out.extend_from_slice(code.as_bytes());
    out.push(b'\n');
    Ok(out)
}

/// Longest piece of code put in one console line (bytes before escaping).
/// R's console reads at most 4096 bytes a line; escaping can double a piece.
const CONSOLE_PIECE_BYTES: usize = 1000;

/// The console route (P8.5.1, the browser edition): R reads no standard
/// input there, only its console, so a request is typed at R's prompt as
/// lines. `code` goes in pieces short enough for one console line each, as R
/// string literals, then the run starts:
///
/// ```text
/// .rcraft_put("<piece>")
/// .rcraft_run(<id>)
/// ```
///
/// Both functions come from `bootstrap.R` started in console mode (see
/// [`console_start_lines`]); the run is the same handler and the same frames
/// as on standard input.
pub fn console_run_lines(id: RunId, code: &str) -> Result<Vec<String>, ProtoError> {
    if code.len() > MAX_REQUEST_BYTES {
        return Err(ProtoError::TooLarge(code.len()));
    }
    let mut lines: Vec<String> = pieces(code)
        .map(|p| format!(".rcraft_put({})", r_string(p)))
        .collect();
    lines.push(format!(".rcraft_run({id})"));
    Ok(lines)
}

/// Where R writes the plot pages and result tables of console mode (a
/// browser's R), in its own file system; RCraft reads them from there
/// (P8.5.3n tables, P8.5.4a plots).
pub const CONSOLE_FILE_DIR: &str = "/tmp/rcraft-files";

/// The console lines that start `bootstrap.R` in console mode with `token`:
/// the token, then the script in pieces, then one `eval`. R then sends its
/// `READY` frame on standard output.
pub fn console_start_lines(token: &str) -> Vec<String> {
    let mut lines = vec![
        format!(".rcraft_console_token <- {}", r_string(token)),
        // plots and result tables come to RCraft as files in this folder
        format!(
            "Sys.setenv(RCRAFT_PLOT_DIR = {dir}); dir.create({dir}, showWarnings = FALSE)",
            dir = r_string(CONSOLE_FILE_DIR)
        ),
        ".rcraft_src <- character()".to_string(),
    ];
    lines.extend(
        pieces(BOOTSTRAP_R).map(|p| format!(".rcraft_src <- c(.rcraft_src, {})", r_string(p))),
    );
    lines.push(EVAL_SRC.to_string());
    // the helpers' R code (P8.5 phase 5a), once the bootstrap's functions exist
    lines.extend(console_eval_lines(POOL_R));
    lines.extend(console_eval_lines(PERMUTE_R));
    lines
}

/// Evaluates the pieces gathered in `.rcraft_src`.
const EVAL_SRC: &str = "local({ src <- paste(.rcraft_src, collapse = \"\"); \
     rm(.rcraft_src, envir = globalenv()); \
     eval(parse(text = src, keep.source = FALSE), envir = globalenv()) })";

/// The console lines that evaluate `source` (R code of any length) in R's
/// workspace and leave nothing behind: its pieces, then one `eval`.
pub fn console_eval_lines(source: &str) -> Vec<String> {
    let mut lines = vec![".rcraft_src <- character()".to_string()];
    lines.extend(pieces(source).map(|p| format!(".rcraft_src <- c(.rcraft_src, {})", r_string(p))));
    lines.push(EVAL_SRC.to_string());
    lines
}

/// A job a user's R has handed to the R helpers (the `POOL` frame of
/// `pool.R`): its number, and how many chunks it holds. Its files are
/// [`pool_job_file`] in the user's R and [`pool_out_file`] for each helper's
/// answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolRequest {
    pub job: u32,
    pub chunks: usize,
}

/// Reads a `POOL` frame line, or `None` when `line` is anything else.
pub fn parse_pool_request(token: &str, line: &str) -> Option<PoolRequest> {
    let rest = line
        .trim_end_matches(['\n', '\r'])
        .strip_prefix(frame_marker(token).as_str())?;
    let mut fields = rest.split('\t');
    if fields.next()? != "POOL" {
        return None;
    }
    let job = fields.next()?.trim().parse().ok()?;
    let chunks = fields.next()?.trim().parse().ok()?;
    Some(PoolRequest { job, chunks })
}

/// Whether `line` is the `QUIT` frame: R, in a browser, was asked to quit
/// (`q()`), which webR cannot do, so the host ends that R's worker itself.
pub fn is_quit_request(token: &str, line: &str) -> bool {
    line.trim_end_matches(['\n', '\r'])
        .strip_prefix(frame_marker(token).as_str())
        == Some("QUIT")
}

/// The file the user's R wrote for job `job`.
pub fn pool_job_file(job: u32) -> String {
    format!("{POOL_DIR}/job-{job}.rds")
}

/// The file the answers of helper `helper` to job `job` are copied to, in
/// the user's R.
pub fn pool_out_file(job: u32, helper: usize) -> String {
    format!("{POOL_DIR}/out-{job}-{helper}.rds")
}

/// `text` cut into pieces of at most [`CONSOLE_PIECE_BYTES`], never inside a
/// character.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut cut = rest.len().min(CONSOLE_PIECE_BYTES);
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        // a first character longer than the piece: take it whole
        if cut == 0 {
            cut = rest.chars().next().map_or(rest.len(), char::len_utf8);
        }
        let (piece, tail) = rest.split_at(cut);
        rest = tail;
        Some(piece)
    })
}

/// `text` as an R string literal on one line. A NUL (which no R string can
/// hold) is dropped.
fn r_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => {}
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Escapes free text for a frame field: backslash, newline, carriage return
/// and tab. The R side does the same.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Undoes [`escape`]. An unknown escape is kept as written.
pub fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// What every frame starts with: the token and a tab.
pub fn frame_marker(token: &str) -> String {
    format!("{token}\t")
}

/// Reads one line of R's standard output. `None` means the line is not a
/// frame (it is the run's printed output); `Some(Err(..))` means it carried
/// the token but could not be read.
pub fn parse_frame(token: &str, line: &str) -> Option<Result<Frame, ProtoError>> {
    let line = line.trim_end_matches(['\n', '\r']);
    let rest = line.strip_prefix(token)?.strip_prefix('\t')?;
    Some(parse_fields(rest))
}

/// Like [`parse_frame`], for a frame that follows text with no line break
/// (`cat("hi")` leaves the cursor mid-line, so R's next frame is glued to it).
/// Returns the text before the frame, which is never empty, and the frame.
pub fn parse_frame_after_text<'a>(
    token: &str,
    line: &'a str,
) -> Option<(&'a str, Result<Frame, ProtoError>)> {
    let marker = frame_marker(token);
    let at = line.find(&marker).filter(|&at| at > 0)?;
    let (text, frame) = line.split_at(at);
    Some((text, parse_frame(token, frame)?))
}

fn parse_fields(rest: &str) -> Result<Frame, ProtoError> {
    let bad = |why: &str| ProtoError::BadFrame(format!("{why}: {rest}"));
    let mut fields = rest.split('\t');
    let kind = fields.next().unwrap_or_default();
    let mut next = |name: &str| fields.next().ok_or_else(|| bad(&format!("no {name}")));
    let run = |text: &str| text.parse::<RunId>().map_err(|_| bad("bad run id"));
    match kind {
        "READY" => Ok(Frame::Ready {
            r_version: unescape(next("version")?),
            pid: next("pid")?.parse().map_err(|_| bad("bad process id"))?,
        }),
        "BEGIN" => Ok(Frame::Begin {
            run: run(next("run id")?)?,
        }),
        "WARN" => Ok(Frame::Warning {
            run: run(next("run id")?)?,
            message: unescape(next("message")?),
        }),
        "ERROR" => Ok(Frame::Error {
            run: run(next("run id")?)?,
            message: unescape(next("message")?),
            call: unescape(next("call")?),
        }),
        "TABLE" => Ok(Frame::Table {
            run: run(next("run id")?)?,
            file: unescape(next("file name")?),
        }),
        "PLOT" => Ok(Frame::Plot {
            run: run(next("run id")?)?,
            file: unescape(next("file name")?),
        }),
        "SYNC" => Ok(Frame::Sync {
            run: run(next("run id")?)?,
        }),
        "END" => {
            let id = run(next("run id")?)?;
            let status = match next("status")? {
                "ok" => Status::Ok,
                "error" => Status::Error,
                "interrupted" => Status::Interrupted,
                other => return Err(bad(&format!("unknown status {other}"))),
            };
            Ok(Frame::End { run: id, status })
        }
        other => Err(bad(&format!("unknown frame {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "rcrafttoken";

    #[test]
    fn escape_round_trips() {
        for text in ["", "plain", "a\nb\tc\r\\d", "\\n is not a newline", "tab\t"] {
            assert_eq!(unescape(&escape(text)), text);
        }
        assert!(!escape("a\tb\nc").contains(['\t', '\n']));
    }

    #[test]
    fn a_frame_glued_to_unterminated_text_is_found() {
        let line = format!("hi{T}\tEND\t3\tok\n");
        let found = parse_frame_after_text(T, &line);
        assert_eq!(
            found,
            Some((
                "hi",
                Ok(Frame::End {
                    run: 3,
                    status: Status::Ok
                })
            ))
        );
        // a frame at the start of the line is parse_frame's job, and plain
        // text, or text that merely resembles the token, is not a frame
        assert!(parse_frame_after_text(T, &format!("{T}\tEND\t3\tok\n")).is_none());
        assert!(parse_frame_after_text(T, "no frame here\n").is_none());
        assert!(parse_frame_after_text(T, &format!("x {T} y\n")).is_none());
    }

    #[test]
    fn unescape_is_lenient() {
        assert_eq!(unescape("a\\qb"), "a\\qb");
        assert_eq!(unescape("trailing\\"), "trailing\\");
    }

    #[test]
    fn encodes_a_run() {
        let bytes = encode_run(7, "1 + 1").unwrap_or_default();
        assert_eq!(bytes, b"RUN 7 5\n1 + 1\n");
        // the length counts bytes, not characters
        let bytes = encode_run(1, "é").unwrap_or_default();
        assert!(bytes.starts_with(b"RUN 1 2\n"));
    }

    #[test]
    fn refuses_huge_code() {
        let big = "x".repeat(MAX_REQUEST_BYTES + 1);
        assert!(matches!(encode_run(1, &big), Err(ProtoError::TooLarge(_))));
    }

    #[test]
    fn parses_frames() {
        let line = |s: &str| format!("{T}\t{s}\n");
        assert_eq!(
            parse_frame(T, &line("READY\tR version 4.4.3\t4242")),
            Some(Ok(Frame::Ready {
                r_version: "R version 4.4.3".into(),
                pid: 4242
            }))
        );
        assert_eq!(
            parse_frame(T, &line("BEGIN\t3")),
            Some(Ok(Frame::Begin { run: 3 }))
        );
        assert_eq!(
            parse_frame(T, &line("WARN\t3\ta\\nb")),
            Some(Ok(Frame::Warning {
                run: 3,
                message: "a\nb".into()
            }))
        );
        assert_eq!(
            parse_frame(T, &line("ERROR\t3\tboom\tf(x)")),
            Some(Ok(Frame::Error {
                run: 3,
                message: "boom".into(),
                call: "f(x)".into()
            }))
        );
        assert_eq!(
            parse_frame(T, &line("SYNC\t3")),
            Some(Ok(Frame::Sync { run: 3 }))
        );
        assert_eq!(
            parse_frame(T, &line("TABLE\t3\t3-t1.rct")),
            Some(Ok(Frame::Table {
                run: 3,
                file: "3-t1.rct".into()
            }))
        );
        assert!(matches!(
            parse_frame(T, &line("TABLE\t3")),
            Some(Err(ProtoError::BadFrame(_)))
        ));
        assert_eq!(
            parse_frame(T, &line("PLOT\t3\t3-002.png")),
            Some(Ok(Frame::Plot {
                run: 3,
                file: "3-002.png".into()
            }))
        );
        assert!(matches!(
            parse_frame(T, &line("PLOT\t3")),
            Some(Err(ProtoError::BadFrame(_)))
        ));
        assert_eq!(
            parse_frame(T, &line("END\t3\tinterrupted")),
            Some(Ok(Frame::End {
                run: 3,
                status: Status::Interrupted
            }))
        );
    }

    #[test]
    fn ordinary_output_is_not_a_frame() {
        assert_eq!(parse_frame(T, "[1] 2\n"), None);
        assert_eq!(parse_frame(T, ""), None);
        // the token without its tab is just text
        assert_eq!(parse_frame(T, "rcrafttoken printed by a user\n"), None);
        // a different token is just text
        assert_eq!(parse_frame(T, "other\tEND\t1\tok\n"), None);
    }

    #[test]
    fn bad_frames_are_errors_not_crashes() {
        for body in [
            "",
            "NOPE",
            "READY\tR version 4.4.3",
            "READY\tR version 4.4.3\tx",
            "BEGIN",
            "BEGIN\tx",
            "END\t1",
            "END\t1\tmaybe",
            "ERROR\t1\tonly",
        ] {
            let line = format!("{T}\t{body}");
            assert!(matches!(parse_frame(T, &line), Some(Err(_))), "{body}");
        }
    }

    #[test]
    fn tokens_differ_between_sessions() {
        assert_ne!(new_token(), new_token());
        assert!(new_token().starts_with("rcraft"));
    }

    #[test]
    fn console_lines_quote_code_as_r_strings() {
        let lines = console_run_lines(7, "x <- \"a\\b\"\nprint(x)\t# é").unwrap_or_default();
        assert_eq!(
            lines,
            [
                ".rcraft_put(\"x <- \\\"a\\\\b\\\"\\nprint(x)\\t# é\")",
                ".rcraft_run(7)"
            ]
        );
        assert_eq!(
            console_run_lines(1, "a\u{1}\0b").unwrap_or_default(),
            [".rcraft_put(\"a\\x01b\")", ".rcraft_run(1)"]
        );
    }

    #[test]
    fn console_lines_stay_short_and_keep_characters_whole() {
        let code = "é".repeat(3000) + &"x".repeat(2500);
        let lines = console_run_lines(2, &code).unwrap_or_default();
        assert!(lines.len() > 5);
        assert!(lines.iter().all(|l| l.len() < 4096));
        let joined: String = pieces(&code).collect();
        assert_eq!(joined, code);
        assert!(pieces(&code).all(|p| p.len() <= CONSOLE_PIECE_BYTES));
    }

    #[test]
    fn console_start_sends_the_whole_bootstrap() {
        let lines = console_start_lines(T);
        assert_eq!(
            lines.first().map(String::as_str),
            Some(".rcraft_console_token <- \"rcrafttoken\"")
        );
        assert!(lines.iter().any(|l| l.contains("RCRAFT_PLOT_DIR")));
        assert!(lines.iter().all(|l| l.len() < 4096));
        let pieces_sent = lines
            .iter()
            .filter(|l| l.starts_with(".rcraft_src <- c("))
            .count();
        assert_eq!(
            pieces_sent,
            pieces(BOOTSTRAP_R).count() + pieces(POOL_R).count() + pieces(PERMUTE_R).count()
        );
    }

    #[test]
    fn a_pool_frame_is_read_and_nothing_else_is() {
        let line = format!("{}POOL\t3\t48", frame_marker(T));
        assert_eq!(
            parse_pool_request(T, &line),
            Some(PoolRequest { job: 3, chunks: 48 })
        );
        assert_eq!(
            parse_pool_request(T, &format!("{line}\r\n")),
            Some(PoolRequest { job: 3, chunks: 48 })
        );
        // another token, another frame, printed text, a broken frame
        assert_eq!(parse_pool_request("other", &line), None);
        assert_eq!(
            parse_pool_request(T, &format!("{}BEGIN\t3", frame_marker(T))),
            None
        );
        assert_eq!(parse_pool_request(T, "POOL\t3\t48"), None);
        assert_eq!(
            parse_pool_request(T, &format!("{}POOL\tx\t48", frame_marker(T))),
            None
        );
        assert_eq!(
            parse_pool_request(T, &format!("{}POOL\t3", frame_marker(T))),
            None
        );
        assert_eq!(pool_job_file(3), "/tmp/rcraft-pool/job-3.rds");
        assert_eq!(pool_out_file(3, 2), "/tmp/rcraft-pool/out-3-2.rds");
    }

    #[test]
    fn the_pool_scripts_fit_the_console() {
        for lines in [
            console_eval_lines(POOL_R),
            console_eval_lines(PERMUTE_R),
            console_eval_lines(POOL_HELPER_R),
        ] {
            assert!(lines.iter().all(|l| l.len() < 4096));
            assert_eq!(
                lines.first().map(String::as_str),
                Some(".rcraft_src <- character()")
            );
        }
        // the pool's frame goes out through the bootstrap's own emit()
        assert!(POOL_R.contains("emit(\"POOL\""));
        assert!(BOOTSTRAP_R.contains("assign(\".rcraft_emit\", emit"));
    }

    #[test]
    fn a_quit_frame_is_read_only_with_the_token() {
        assert!(is_quit_request(T, &format!("{}QUIT", frame_marker(T))));
        assert!(is_quit_request(T, &format!("{}QUIT\r\n", frame_marker(T))));
        assert!(!is_quit_request(
            "other",
            &format!("{}QUIT", frame_marker(T))
        ));
        assert!(!is_quit_request(T, "QUIT"));
        assert!(!is_quit_request(T, &format!("{}QUITS", frame_marker(T))));
    }
}
