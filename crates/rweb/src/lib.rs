//! P8.5.2: R in a browser, the browser edition's side of the `RSession`
//! seam (the desktop's is `rcraft_rhost`'s child process).
//!
//! R is webR (R compiled to WebAssembly, GPL like R) in a Web Worker: a
//! separate process of the browser with its own memory. RCraft never links
//! it; it types at R's console and reads what R prints, with the same
//! `rproto` frames as on desktop (`bootstrap.R`'s console mode). The shared
//! [`Session`] does the rest, through the [`rcraft_rhost::Link`] this crate
//! provides.
//!
//! The whole crate is part of the platform seam (`cargo xtask platform`).
//! On desktop it builds but only says that webR runs in a browser, so the
//! code that uses it needs no platform branch of its own.

use rcraft_rhost::{items_of_line, Raw, Session, SessionConfig, SessionError, Stream};

#[cfg(target_arch = "wasm32")]
mod helper;
#[cfg(target_arch = "wasm32")]
mod link;
mod pool;
#[cfg(target_arch = "wasm32")]
mod pool_rt;
#[cfg(target_arch = "wasm32")]
mod webr;

#[cfg(target_arch = "wasm32")]
pub use helper::Helper;

/// P8.5 phase 5a: the helper R for RCraft's own background questions. On
/// desktop there is none (R is a child process the engine can ask while it
/// is busy only by waiting), so it never has a session.
#[cfg(not(target_arch = "wasm32"))]
pub struct Helper;

#[cfg(not(target_arch = "wasm32"))]
impl Helper {
    pub fn new(_config: SessionConfig) -> Helper {
        Helper
    }

    pub fn session(&mut self) -> Option<&mut Session> {
        None
    }
}

/// Starts webR and `bootstrap.R`, and waits (without blocking the page)
/// until R reports ready. Restarting it later is the session's own
/// [`Session::restart`], which does not wait.
#[cfg(target_arch = "wasm32")]
pub async fn start(config: SessionConfig) -> Result<Session, SessionError> {
    link::start(config, true).await
}

/// P8.5.3: where the files the user gives R (picked or dropped on the
/// window) are put, in webR's own file system.
pub const UPLOAD_FOLDER: &str = "/home/web_user/uploads";

/// P8.5.3: puts a file the user gave at `path` in webR's file system, where
/// R can read it. A restarted R gets it again.
#[cfg(target_arch = "wasm32")]
pub async fn upload(path: &str, bytes: std::rc::Rc<[u8]>) -> Result<(), String> {
    webr::upload(path, bytes).await
}

/// P8.5.3: gives R a big file the user picked (a browser `File` of `size`
/// bytes) at `path` in webR's file system without copying it, which works
/// where [`upload`] fails (past about 100 MB). A restarted R gets it again.
#[cfg(target_arch = "wasm32")]
pub async fn mount(path: &str, file: &wasm_bindgen::JsValue, size: u64) -> Result<(), String> {
    webr::mount_file(path, file, size as f64).await
}

/// P8.5.3: the bytes of a file the user gave, by its path in webR's file
/// system (RCraft looks at it as well: the kind, the text, the archive).
#[cfg(target_arch = "wasm32")]
pub fn uploaded(path: &str) -> Option<std::rc::Rc<[u8]>> {
    webr::uploaded(path)
}

/// P8.5.3: whether the user gave R files in `folder` (or in folders under
/// it) in webR's file system: a do-file's `cd` there finds it.
#[cfg(target_arch = "wasm32")]
pub fn has_folder(folder: &str) -> bool {
    webr::has_folder(folder)
}

/// On desktop there is no webR: R is a child process ([`Session::start`]).
#[cfg(not(target_arch = "wasm32"))]
pub async fn start(_config: SessionConfig) -> Result<Session, SessionError> {
    Err(SessionError::Spawn(
        "R through webR runs only in the browser edition".into(),
    ))
}

/// One message from R's worker, as far as RCraft reads them.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Message {
    /// A line R printed on standard output, without its line break.
    Stdout(String),
    /// A line on standard error.
    Stderr(String),
    /// R waits at its prompt (nothing to do with it).
    Prompt,
    /// R's worker has ended.
    Closed,
    /// Something RCraft does not use yet (plots on webR's canvas, pagers).
    Other,
}

/// A webR message as the items the session reads: the same ones the
/// desktop's reader threads send.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn forward(token: &str, message: Message) -> Vec<Raw> {
    match message {
        Message::Stdout(line) => line_items(token, Stream::Stdout, &line),
        Message::Stderr(line) => line_items(token, Stream::Stderr, &line),
        Message::Closed => vec![Raw::Closed(Stream::Stdout), Raw::Closed(Stream::Stderr)],
        Message::Prompt | Message::Other => Vec::new(),
    }
}

/// One line R printed as the session's items, without terminal control
/// codes. webR tells R it runs in a terminal, so packages print them: once
/// `cli` is loaded (haven loads it), every command's output starts with a
/// "show the cursor" code, which would hide frames and answers from RCraft
/// (a hidden query that should say `yes` says `ESC[?25hyes`). Desktop R
/// prints into a pipe and never sends them.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn line_items(token: &str, stream: Stream, line: &str) -> Vec<Raw> {
    items_of_line(token, stream, &without_terminal_codes(line))
}

/// `text` without terminal control sequences (`ESC [` … a final letter).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn without_terminal_codes(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains('\u{1b}') {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.peek() != Some(&'[') {
            continue; // a lone escape
        }
        chars.next();
        // parameters and intermediates, then one final character
        for c in chars.by_ref() {
            if ('\u{40}'..='\u{7e}').contains(&c) {
                break;
            }
        }
    }
    std::borrow::Cow::Owned(out)
}

/// How much of R's standard error is kept for a start-up failure message.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const STDERR_TAIL_BYTES: usize = 4096;

/// Adds `line` to `tail`, keeping its last [`STDERR_TAIL_BYTES`].
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn keep_tail(tail: &mut String, line: &str) {
    tail.push_str(line);
    tail.push('\n');
    if tail.len() > STDERR_TAIL_BYTES {
        let mut cut = tail.len() - STDERR_TAIL_BYTES;
        while !tail.is_char_boundary(cut) {
            cut += 1;
        }
        tail.drain(..cut);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rproto::Frame;

    #[test]
    fn printed_lines_become_text_and_closing_ends_both_streams() {
        let items = forward("tok", Message::Stdout("hello".into()));
        assert!(matches!(
            items.as_slice(),
            [Raw::Text(Stream::Stdout, t)] if t == "hello\n"
        ));
        let items = forward("tok", Message::Closed);
        assert!(matches!(
            items.as_slice(),
            [Raw::Closed(Stream::Stdout), Raw::Closed(Stream::Stderr)]
        ));
        assert!(forward("tok", Message::Prompt).is_empty());
        assert!(forward("tok", Message::Other).is_empty());
    }

    #[test]
    fn terminal_codes_are_dropped_from_what_r_prints() {
        // what webR printed for a hidden query once cli was loaded
        let items = forward("tok", Message::Stdout("\u{1b}[?25hyes".into()));
        assert!(
            matches!(items.as_slice(), [Raw::Text(Stream::Stdout, t)] if t == "yes\n"),
            "{} items",
            items.len()
        );
        assert_eq!(
            without_terminal_codes("\u{1b}[1m\u{1b}[31mbold\u{1b}[0m é \u{1b}[?25l"),
            "bold é "
        );
        assert_eq!(without_terminal_codes("plain"), "plain");
        assert_eq!(without_terminal_codes("cut \u{1b}[12"), "cut ");
        assert_eq!(without_terminal_codes("lone \u{1b}x"), "lone x");

        // a frame behind the code is still a frame
        let token = rcraft_rproto::new_token();
        let line = format!("\u{1b}[?25h{}BEGIN\t3", rcraft_rproto::frame_marker(&token));
        let items = forward(&token, Message::Stdout(line));
        assert!(
            matches!(items.as_slice(), [Raw::Frame(Frame::Begin { run: 3 })]),
            "{} items",
            items.len()
        );
    }

    #[test]
    fn a_frame_line_becomes_a_frame() {
        let token = rcraft_rproto::new_token();
        let line = format!("{}BEGIN\t3", rcraft_rproto::frame_marker(&token));
        let items = forward(&token, Message::Stdout(line));
        assert!(
            matches!(items.as_slice(), [Raw::Frame(Frame::Begin { run: 3 })]),
            "{} items",
            items.len()
        );
    }

    #[test]
    fn the_tail_keeps_the_end_on_a_character_boundary() {
        let mut tail = String::new();
        for _ in 0..3000 {
            keep_tail(&mut tail, "é");
        }
        assert!(tail.len() <= STDERR_TAIL_BYTES);
        assert!(tail.ends_with("é\n"));
    }

    #[test]
    fn on_desktop_start_says_webr_is_for_browsers() {
        // a future that is ready at once: poll it by hand, no runtime needed
        use std::future::Future;
        use std::pin::pin;
        use std::task::{Context, Poll, Waker};
        let mut fut = pin!(start(SessionConfig::web()));
        let mut cx = Context::from_waker(Waker::noop());
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(Err(SessionError::Spawn(why))) => assert!(why.contains("browser")),
            _ => panic!("expected a refusal"),
        }
    }
}
