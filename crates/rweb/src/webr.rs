//! P8.5.1: webR's loader, declared for Rust.
//!
//! webR runs R (compiled to WebAssembly, GPL like R) in a Web Worker: a
//! separate process of the browser with its own memory. RCraft never links
//! it. It loads webR's own loader (`webr.mjs`, MIT, served unmodified from the
//! site's `webr/` folder) and uses only these of its calls: start, type a line
//! at R's console, read the next message R sent, stop, and (P8.5.3, the
//! owner's yes of 2026-12-12) make a folder and write, read and delete a file
//! in webR's own file system, and mount a picked file there in place. No R objects cross over, and there is no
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

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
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

    #[wasm_bindgen(method, catch)]
    fn mount(
        this: &WebrFs,
        kind: &str,
        options: &JsValue,
        mountpoint: &str,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn unmount(this: &WebrFs, mountpoint: &str) -> Result<Promise, JsValue>;
}

thread_local! {
    /// The webR R runs in now (a restart starts a new one).
    static CURRENT: Cell<Option<WebR>> = const { Cell::new(None) };
    /// The files the user gave R (picked or dropped), by their path in
    /// webR's file system, so a restarted R has them again.
    static UPLOADS: Cell<BTreeMap<String, Rc<[u8]>>> = const { Cell::new(BTreeMap::new()) };
    /// The big files the user gave R, mounted in place (path in webR's file
    /// system, the browser's `File`, its size), so a restarted R has them again.
    static MOUNTS: Cell<Vec<(String, JsValue, f64)>> = const { Cell::new(Vec::new()) };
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

/// Makes the browser's `file` (a `File` of `size` bytes) readable by R at
/// `path`, without copying it: webR mounts it as a one-file package (its
/// `WORKERFS`), so R reads the bytes where the browser keeps them. webR's
/// `writeFile` turns every byte into a JavaScript array element and fails
/// past about 100 MB; a mounted 500 MB file works. The file has a folder
/// of its own, which an earlier mount there gives way to.
async fn mount_into(webr: &WebR, path: &str, file: &JsValue, size: f64) -> Result<(), String> {
    let (folder, name) = path
        .rsplit_once('/')
        .filter(|(folder, name)| !folder.is_empty() && !name.is_empty())
        .ok_or_else(|| format!("\"{path}\" is not a path RCraft can use in R"))?;
    let fs = webr.fs();
    make_folders(&fs, folder).await;
    if let Ok(gone) = fs.unmount(folder) {
        let _ = JsFuture::from(gone).await;
    }
    let set = |object: &Object, key: &str, value: &JsValue| {
        Reflect::set(object, &JsValue::from_str(key), value)
            .map(|_| ())
            .map_err(|e| js_text(&e))
    };
    let entry = Object::new();
    set(&entry, "filename", &JsValue::from_str(&format!("/{name}")))?;
    set(&entry, "start", &JsValue::from_f64(0.0))?;
    set(&entry, "end", &JsValue::from_f64(size))?;
    let metadata = Object::new();
    set(&metadata, "files", &Array::of1(&entry))?;
    set(&metadata, "remote_package_size", &JsValue::from_f64(size))?;
    let package = Object::new();
    set(&package, "blob", file)?;
    set(&package, "metadata", &metadata)?;
    let options = Object::new();
    set(&options, "packages", &Array::of1(&package))?;
    let mounted = fs
        .mount("WORKERFS", &options, folder)
        .map_err(|e| js_text(&e))?;
    JsFuture::from(mounted).await.map_err(|e| js_text(&e))?;
    Ok(())
}

/// Gives R a big file the user picked, in place (see [`mount_into`]), and
/// keeps it for a restarted R.
pub(crate) async fn mount_file(path: &str, file: &JsValue, size: f64) -> Result<(), String> {
    let webr = current().ok_or("R has not started yet")?;
    mount_into(&webr, path, file, size).await?;
    MOUNTS.with(|m| {
        let mut mounts = m.take();
        mounts.retain(|(p, _, _)| p != path);
        mounts.push((path.to_string(), file.clone(), size));
        m.set(mounts);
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

/// Whether the user gave R files in `folder` (or in folders under it).
pub(crate) fn has_folder(folder: &str) -> bool {
    let under = format!("{}/", folder.trim_end_matches('/'));
    let files = UPLOADS.with(|u| {
        let files = u.take();
        let any = files.keys().any(|p| p.starts_with(&under));
        u.set(files);
        any
    });
    files
        || MOUNTS.with(|m| {
            let mounts = m.take();
            let any = mounts.iter().any(|(p, _, _)| p.starts_with(&under));
            m.set(mounts);
            any
        })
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
    let mounts = MOUNTS.with(|m| {
        let mounts = m.take();
        m.set(mounts.clone());
        mounts
    });
    for (path, file, size) in mounts {
        let _ = mount_into(webr, &path, &file, size).await;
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

/// webR's address named by the page itself, in
/// `<meta name="rcraft-webr" content="https://...">`: the site published on
/// GitHub Pages loads webR from webR's own public site, so none of R's files
/// are copied into it (P8.5.15). `None` when the page has no such tag.
fn configured_base() -> Option<String> {
    let global = js_sys::global();
    let document = Reflect::get(&global, &JsValue::from_str("document")).ok()?;
    let query: Function = Reflect::get(&document, &JsValue::from_str("querySelector"))
        .ok()?
        .dyn_into()
        .ok()?;
    let tag = query
        .call1(&document, &JsValue::from_str("meta[name=rcraft-webr]"))
        .ok()?;
    let content = Reflect::get(&tag, &JsValue::from_str("content"))
        .ok()?
        .as_string()?;
    let content = content.trim();
    (content.starts_with("https://") && content.ends_with('/')).then(|| content.to_string())
}

/// Where webR's files are: the address the page names, else the `webr/`
/// folder next to the page, as a full address (webR's worker resolves its own
/// files against it).
fn base_url() -> String {
    if let Some(base) = configured_base() {
        return base;
    }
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

/// How many threads this computer runs at once, as the browser says
/// (`navigator.hardwareConcurrency`); R cannot ask the system in a browser.
pub(crate) fn hardware_threads() -> Option<u32> {
    let navigator = Reflect::get(&js_sys::global(), &JsValue::from_str("navigator")).ok()?;
    let n = Reflect::get(&navigator, &JsValue::from_str("hardwareConcurrency"))
        .ok()?
        .as_f64()?;
    (1.0..4096.0).contains(&n).then_some(n as u32)
}

/// Whether Stop can interrupt R: only with webR's fast channel, which needs
/// the page to be cross-origin isolated (the site's two headers).
pub(crate) fn cross_origin_isolated() -> bool {
    Reflect::get(&js_sys::global(), &JsValue::from_str("crossOriginIsolated"))
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Reads `path` (one or two property names) from the page's global object.
fn global_path(names: &[&str]) -> Option<JsValue> {
    let mut at = js_sys::global().into();
    for name in names {
        at = Reflect::get(&at, &JsValue::from_str(name)).ok()?;
        if at.is_undefined() || at.is_null() {
            return None;
        }
    }
    Some(at)
}

/// The header helper (a service worker, P8.5.15) takes control of the page
/// only after its first visit has finished installing it, and the one reload
/// it asks for can come too early. If the page is not isolated, no worker
/// controls it, and one is installed and active, reload once so it does:
/// Stop then works on the first visit too. The tab remembers it did this, so
/// a browser that never isolates the page is not reloaded again.
async fn reload_for_headers() -> bool {
    const FLAG: &str = "rcraft-header-reload";
    if cross_origin_isolated() {
        return false;
    }
    let Some(workers) = global_path(&["navigator", "serviceWorker"]) else {
        return false;
    };
    if global_path(&["navigator", "serviceWorker", "controller"]).is_some() {
        return false;
    }
    let Some(storage) = global_path(&["sessionStorage"]) else {
        return false;
    };
    let call = |target: &JsValue, name: &str, args: &[JsValue]| -> Option<JsValue> {
        let f: Function = Reflect::get(target, &JsValue::from_str(name))
            .ok()?
            .dyn_into()
            .ok()?;
        match args {
            [] => f.call0(target).ok(),
            [a] => f.call1(target, a).ok(),
            [a, b] => f.call2(target, a, b).ok(),
            _ => None,
        }
    };
    let seen = call(&storage, "getItem", &[JsValue::from_str(FLAG)]);
    if seen.is_some_and(|v| !v.is_null()) {
        return false;
    }
    let Some(promise) = call(&workers, "getRegistration", &[]) else {
        return false;
    };
    let Ok(registration) = JsFuture::from(Promise::from(promise)).await else {
        return false;
    };
    let active = Reflect::get(&registration, &JsValue::from_str("active"))
        .ok()
        .is_some_and(|a| !a.is_undefined() && !a.is_null());
    if !active {
        return false;
    }
    let _ = call(
        &storage,
        "setItem",
        &[JsValue::from_str(FLAG), JsValue::from_str("1")],
    );
    let Some(location) = global_path(&["location"]) else {
        return false;
    };
    call(&location, "reload", &[]).is_some()
}

/// A new webR, and the promise that it has started.
fn create() -> Result<(WebR, Promise), String> {
    let options = Object::new();
    Reflect::set(
        &options,
        &JsValue::from_str("baseUrl"),
        &JsValue::from_str(&base_url()),
    )
    .map_err(|e| js_text(&e))?;
    let webr = WebR::new(&options).map_err(|e| format!("webR did not load: {}", js_text(&e)))?;
    let started = webr.init().map_err(|e| js_text(&e))?;
    Ok((webr, started))
}

async fn started(promise: Promise) -> Result<(), String> {
    JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|e| format!("R did not start in the browser: {}", js_text(&e)))
}

impl Handle {
    /// Starts webR and waits until R is up. This is the user's R: the files
    /// the user gave are put in it, and file calls of the page go to it.
    pub(crate) async fn start() -> Result<Handle, String> {
        if reload_for_headers().await {
            // the page is reloading: nothing more to start in this one
            std::future::pending::<()>().await;
        }
        let (webr, promise) = create()?;
        started(promise).await?;
        upload_again(&webr).await;
        CURRENT.with(|c| c.set(Some(webr.clone())));
        Ok(Handle { webr })
    }

    /// Starts another webR for RCraft's own use (P8.5 phase 5a): it is not
    /// the user's R and gets none of the user's files.
    pub(crate) async fn start_helper() -> Result<Handle, String> {
        let (webr, promise) = create()?;
        started(promise).await?;
        Ok(Handle { webr })
    }

    /// Starts `count` helper webRs at once (each is a Web Worker of its own,
    /// so they start side by side); the ones that did not start are errors.
    pub(crate) async fn start_helpers(count: usize) -> Vec<Result<Handle, String>> {
        let pending: Vec<Result<(WebR, Promise), String>> = (0..count).map(|_| create()).collect();
        let mut out = Vec::with_capacity(pending.len());
        for one in pending {
            out.push(match one {
                Ok((webr, promise)) => started(promise).await.map(|()| Handle { webr }),
                Err(why) => Err(why),
            });
        }
        out
    }

    /// Reads a file in this webR's file system and leaves it there.
    pub(crate) async fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let reading = self.webr.fs().read_file(path).map_err(|e| js_text(&e))?;
        let data = JsFuture::from(reading).await.map_err(|e| js_text(&e))?;
        Ok(Uint8Array::new(&data).to_vec())
    }

    /// Writes a file in this webR's file system (making its folders).
    pub(crate) async fn write_bytes(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        write_into(&self.webr, path, bytes).await
    }

    /// Deletes a file in this webR's file system (one that is not there is
    /// fine), without waiting for it.
    pub(crate) fn remove(&self, path: &str) {
        if let Ok(gone) = self.webr.fs().unlink(path) {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = JsFuture::from(gone).await;
            });
        }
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
