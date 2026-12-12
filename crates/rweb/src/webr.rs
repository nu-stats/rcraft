//! P8.5.1: webR's loader, declared for Rust.
//!
//! webR runs R (compiled to WebAssembly, GPL like R) in a Web Worker: a
//! separate process of the browser with its own memory. RCraft never links
//! it. It loads webR's own loader (`webr.mjs`, MIT, served unmodified from the
//! site's `webr/` folder) and uses only these of its calls: start, type a line
//! at R's console, read the next message R sent, stop, and (P8.5.3, the
//! owner's yes of 2026-12-12) make a folder and write, read and delete a file
//! in webR's own file system. No R objects cross over, and there is no
//! handwritten JavaScript: the calls are declared here through
//! `wasm-bindgen`.
//!
//! R's console is the only input. `bootstrap.R` is typed at it in console
//! mode ([`rcraft_rproto::console_start_lines`]) and each request after it
//! ([`rcraft_rproto::console_run_lines`]); what R prints comes back as
//! `stdout` and `stderr` messages, a line each, read by `link.rs` in the
//! background and handed to the session as the same `Raw` items the desktop's
//! reader threads send.

use crate::Message;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use js_sys::{Object, Promise, Reflect, Uint8Array};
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

    /// webR's file system: the files R sees, inside R's worker.
    type WebrFs;

    #[wasm_bindgen(method, getter, js_name = FS)]
    fn fs(this: &WebR) -> WebrFs;

    #[wasm_bindgen(method, catch)]
    fn mkdir(this: &WebrFs, path: &str) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = writeFile)]
    fn write_file(this: &WebrFs, path: &str, data: &Uint8Array) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = readFile)]
    fn read_file(this: &WebrFs, path: &str) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn unlink(this: &WebrFs, path: &str) -> Result<Promise, JsValue>;
}

thread_local! {
    /// The webR R runs in now (a restart starts a new one).
    static CURRENT: Cell<Option<WebR>> = const { Cell::new(None) };
    /// The files the user gave R (picked or dropped), by their path in
    /// webR's file system, so a restarted R has them again.
    static UPLOADS: Cell<BTreeMap<String, Rc<[u8]>>> = const { Cell::new(BTreeMap::new()) };
}

/// The webR R runs in now.
fn current() -> Option<WebR> {
    CURRENT.with(|c| {
        let webr = c.take();
        c.set(webr.clone());
        webr
    })
}

/// Makes `folder` and the folders above it in webR's file system (one that
/// is there already is fine).
async fn make_folders(fs: &WebrFs, folder: &str) {
    let mut path = String::new();
    for part in folder.split('/').filter(|p| !p.is_empty()) {
        path.push('/');
        path.push_str(part);
        if let Ok(made) = fs.mkdir(&path) {
            let _ = JsFuture::from(made).await;
        }
    }
}

async fn write_into(webr: &WebR, path: &str, bytes: &[u8]) -> Result<(), String> {
    let fs = webr.fs();
    if let Some(at) = path.rfind('/') {
        make_folders(&fs, path.get(..at).unwrap_or("")).await;
    }
    let data = Uint8Array::from(bytes);
    let written = fs.write_file(path, &data).map_err(|e| js_text(&e))?;
    JsFuture::from(written).await.map_err(|e| js_text(&e))?;
    Ok(())
}

/// Puts a file the user gave (`path` in webR's file system) where R can
/// read it, and keeps it for a restarted R.
pub(crate) async fn upload(path: &str, bytes: Rc<[u8]>) -> Result<(), String> {
    let webr = current().ok_or("R has not started yet")?;
    write_into(&webr, path, &bytes).await?;
    UPLOADS.with(|u| {
        let mut files = u.take();
        files.insert(path.to_string(), bytes);
        u.set(files);
    });
    Ok(())
}

/// A file the user gave, by its path in webR's file system.
pub(crate) fn uploaded(path: &str) -> Option<Rc<[u8]>> {
    UPLOADS.with(|u| {
        let files = u.take();
        let found = files.get(path).cloned();
        u.set(files);
        found
    })
}

/// Reads a file R wrote, then deletes it there.
pub(crate) async fn take_file(path: &str) -> Result<Vec<u8>, String> {
    let webr = current().ok_or("R is not running")?;
    let fs = webr.fs();
    let reading = fs.read_file(path).map_err(|e| js_text(&e))?;
    let data = JsFuture::from(reading).await.map_err(|e| js_text(&e))?;
    let bytes = Uint8Array::new(&data).to_vec();
    if let Ok(gone) = fs.unlink(path) {
        let _ = JsFuture::from(gone).await;
    }
    Ok(bytes)
}

/// Deletes a file R wrote (one that is not there is fine).
pub(crate) fn delete_file(path: &str) {
    let Some(webr) = current() else {
        return;
    };
    if let Ok(gone) = webr.fs().unlink(path) {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = JsFuture::from(gone).await;
        });
    }
}

/// Gives a new webR the files the user gave the one before.
async fn upload_again(webr: &WebR) {
    let files: Vec<(String, Rc<[u8]>)> = UPLOADS.with(|u| {
        let files = u.take();
        let list = files
            .iter()
            .map(|(p, b)| (p.clone(), Rc::clone(b)))
            .collect();
        u.set(files);
        list
    });
    for (path, bytes) in files {
        let _ = write_into(webr, &path, &bytes).await;
    }
}

/// A started webR: a handle to R's worker. Copies share the one worker.
#[derive(Clone)]
pub(crate) struct Handle {
    webr: WebR,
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

/// Whether Stop can interrupt R: only with webR's fast channel, which needs
/// the page to be cross-origin isolated (the site's two headers).
pub(crate) fn cross_origin_isolated() -> bool {
    Reflect::get(&js_sys::global(), &JsValue::from_str("crossOriginIsolated"))
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

impl Handle {
    /// Starts webR and waits until R is up.
    pub(crate) async fn start() -> Result<Handle, String> {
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
        upload_again(&webr).await;
        CURRENT.with(|c| c.set(Some(webr.clone())));
        Ok(Handle { webr })
    }

    /// Types `line` at R's console (webR adds the line break).
    pub(crate) fn type_line(&self, line: &str) -> Result<(), String> {
        self.webr.write_console(line).map_err(|e| js_text(&e))
    }

    /// The next message from R, waiting for it.
    pub(crate) async fn next(&self) -> Message {
        next_message(&self.webr).await
    }

    /// Asks R to stop what it is doing.
    pub(crate) fn interrupt(&self) -> bool {
        self.webr.interrupt().is_ok()
    }

    /// Ends R's worker.
    pub(crate) fn close(&self) {
        let _ = self.webr.close();
        CURRENT.with(|c| {
            let now = c.take();
            c.set(now.filter(|w| !Object::is(w, &self.webr)));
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
