//! P8.5.1: R in a browser, through webR.
//!
//! webR runs R (compiled to WebAssembly, GPL like R) in a Web Worker: a
//! separate process of the browser with its own memory. RCraft never links
//! it. It loads webR's own loader (`webr.mjs`, MIT, served unmodified from the
//! site's `webr/` folder) and uses only four of its calls: start, type a line
//! at R's console, read the next message R sent, and stop. No R objects cross
//! over, and there is no handwritten JavaScript: the calls are declared here
//! through `wasm-bindgen`.
//!
//! R's console is the only input. `bootstrap.R` is typed at it in console
//! mode ([`rcraft_rproto::console_start_lines`]) and each request after it
//! ([`rcraft_rproto::console_run_lines`]); what R prints comes back as
//! `stdout` and `stderr` messages, a line each, read by [`Link::pump`] in the
//! background and handed to the session as the same `Raw` items the desktop's
//! reader threads send.

use std::sync::mpsc::Sender;

use js_sys::{Object, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(raw_module = "./webr/webr.mjs")]
extern "C" {
    /// webR's main-thread handle; it starts and talks to R's worker.
    #[derive(Clone)]
    type WebR;

    #[wasm_bindgen(constructor, catch)]
    fn new(options: &JsValue) -> Result<WebR, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn init(this: &WebR) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = writeConsole)]
    fn write_console(this: &WebR, line: &str) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch)]
    fn read(this: &WebR) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn interrupt(this: &WebR) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch)]
    fn close(this: &WebR) -> Result<(), JsValue>;
}

/// One message from R's worker, as far as RCraft reads them.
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

/// A running webR.
pub(crate) struct Link {
    webr: WebR,
    /// Whether Stop can interrupt R: only with webR's fast channel, which
    /// needs the page to be cross-origin isolated (the site's two headers).
    can_interrupt: bool,
    closed: bool,
}

fn js_text(e: &JsValue) -> String {
    e.as_string()
        .or_else(|| {
            Reflect::get(e, &JsValue::from_str("message"))
                .ok()
                .and_then(|m| m.as_string())
        })
        .unwrap_or_else(|| format!("{e:?}"))
}

/// Where webR's files are: the `webr/` folder next to the page, as a full
/// address (webR's worker resolves its own files against it).
fn base_url() -> String {
    let href = Reflect::get(&js_sys::global(), &JsValue::from_str("location"))
        .and_then(|l| Reflect::get(&l, &JsValue::from_str("href")))
        .ok()
        .and_then(|h| h.as_string())
        .unwrap_or_default();
    let page = href.split(['?', '#']).next().unwrap_or_default();
    let folder = page
        .rfind('/')
        .map_or("", |at| page.get(..=at).unwrap_or(""));
    format!("{folder}webr/")
}

fn cross_origin_isolated() -> bool {
    Reflect::get(&js_sys::global(), &JsValue::from_str("crossOriginIsolated"))
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

impl Link {
    /// Starts webR and waits until R is up.
    pub(crate) async fn start() -> Result<Link, String> {
        let options = Object::new();
        Reflect::set(
            &options,
            &JsValue::from_str("baseUrl"),
            &JsValue::from_str(&base_url()),
        )
        .map_err(|e| js_text(&e))?;
        let webr =
            WebR::new(&options).map_err(|e| format!("webR did not load: {}", js_text(&e)))?;
        let started = webr.init().map_err(|e| js_text(&e))?;
        JsFuture::from(started)
            .await
            .map_err(|e| format!("R did not start in the browser: {}", js_text(&e)))?;
        Ok(Link {
            webr,
            can_interrupt: cross_origin_isolated(),
            closed: false,
        })
    }

    /// Types `line` at R's console (webR adds the line break).
    pub(crate) fn type_line(&self, line: &str) -> Result<(), String> {
        if self.closed {
            return Err("R has stopped".into());
        }
        self.webr.write_console(line).map_err(|e| js_text(&e))
    }

    /// The next message from R, waiting for it.
    pub(crate) async fn next(&self) -> Message {
        next_message(&self.webr).await
    }

    /// Whether Stop can interrupt R on this page.
    pub(crate) fn can_interrupt(&self) -> bool {
        self.can_interrupt && !self.closed
    }

    /// Asks R to stop what it is doing. False when this page cannot.
    pub(crate) fn interrupt(&self) -> bool {
        self.can_interrupt && !self.closed && self.webr.interrupt().is_ok()
    }

    /// Ends R's worker.
    pub(crate) fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            let _ = self.webr.close();
        }
    }

    /// Reads R's messages until the worker ends, sending each line on as
    /// `forward` makes it. Runs in the background (the browser's event loop).
    pub(crate) fn pump<T: 'static>(
        &self,
        tx: Sender<T>,
        forward: impl Fn(Message) -> Vec<T> + 'static,
    ) {
        let webr = self.webr.clone();
        wasm_bindgen_futures::spawn_local(async move {
            loop {
                let message = next_message(&webr).await;
                let last = matches!(message, Message::Closed);
                for item in forward(message) {
                    if tx.send(item).is_err() {
                        return;
                    }
                }
                if last {
                    return;
                }
            }
        });
    }
}

async fn next_message(webr: &WebR) -> Message {
    let Ok(promise) = webr.read() else {
        return Message::Closed;
    };
    let Ok(message) = JsFuture::from(promise).await else {
        return Message::Closed;
    };
    let field = |name: &str| Reflect::get(&message, &JsValue::from_str(name)).ok();
    let kind = field("type")
        .and_then(|t| t.as_string())
        .unwrap_or_default();
    let data = || {
        field("data")
            .and_then(|d| d.as_string())
            .unwrap_or_default()
    };
    match kind.as_str() {
        "stdout" => Message::Stdout(data()),
        "stderr" => Message::Stderr(data()),
        "prompt" => Message::Prompt,
        "closed" => Message::Closed,
        _ => Message::Other,
    }
}
