//! P8.5 phase 5a: the R helpers' workers (see `pool.rs` for the plan of it).
//!
//! The pool is extra copies of webR, each a Web Worker of its own, started
//! the first time a job asks for them and closed a minute after the last one
//! ended, or when Stop is pressed. RCraft types at their consoles and reads
//! what they print, as it does for the user's R, and copies files between
//! their file systems and the user's R's. Nothing of R crosses over but
//! files, and no helper is linked to anything.

use std::cell::Cell;
use std::rc::Rc;

use js_sys::{Array, Function, Promise, Reflect, Uint8Array};
use rcraft_rproto::{
    console_eval_lines, new_token, pool_job_file, pool_out_file, PoolRequest, POOL_HELPER_R,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{future_to_promise, JsFuture};

use crate::pool::{asked_helpers, helper_count, parse_reply, Queue, Reply};
use crate::webr::{cross_origin_isolated, Handle};
use crate::Message;

/// How long the helpers stay after the last job.
const IDLE_CLOSE_MS: f64 = 60_000.0;
/// The most data copied to the helpers for one job.
const MAX_JOB_BYTES: usize = 64 * 1024 * 1024;
/// Where a helper keeps the job it is working on, and its answers.
/// Chunks typed ahead to each helper.
const AHEAD: usize = 2;
const WORK_FILE: &str = "/tmp/rcraft-pool/work.rds";
const ANSWER_FILE: &str = "/tmp/rcraft-pool/answer.rds";

/// The helpers that are up, and the token their replies start with.
struct PoolState {
    helpers: Vec<Handle>,
    token: String,
}

thread_local! {
    static POOL: Cell<Option<Rc<PoolState>>> = const { Cell::new(None) };
    /// The job in progress: set to true to stop it.
    static ACTIVE: Cell<Option<Rc<Cell<bool>>>> = const { Cell::new(None) };
    /// Counts jobs, so an idle timer knows whether a job came after it.
    static EPOCH: Cell<u64> = const { Cell::new(0) };
}

/// Why a job did not finish.
enum Stop {
    /// Stop was pressed.
    Cancelled,
    /// The helpers could not do it (the user's R runs it in line instead).
    Failed(String),
}

fn peek_pool() -> Option<Rc<PoolState>> {
    POOL.with(|p| {
        let pool = p.take();
        p.set(pool.clone());
        pool
    })
}

fn active() -> Option<Rc<Cell<bool>>> {
    ACTIVE.with(|a| {
        let flag = a.take();
        a.set(flag.clone());
        flag
    })
}

/// A line in the browser's console, for whoever is looking at how the
/// helpers do (the page shows nothing of them).
fn note(text: &str) {
    let global = js_sys::global();
    let Ok(console) = Reflect::get(&global, &JsValue::from_str("console")) else {
        return;
    };
    if let Ok(log) = Reflect::get(&console, &JsValue::from_str("log")) {
        if let Some(log) = log.dyn_ref::<Function>() {
            let _ = log.call1(&console, &JsValue::from_str(text));
        }
    }
}

/// How many helpers this page starts (see [`helper_count`]).
fn size() -> usize {
    let global = js_sys::global();
    let cores = Reflect::get(&global, &JsValue::from_str("navigator"))
        .and_then(|n| Reflect::get(&n, &JsValue::from_str("hardwareConcurrency")))
        .ok()
        .and_then(|c| c.as_f64())
        .map(|c| c as u32);
    let search = Reflect::get(&global, &JsValue::from_str("location"))
        .and_then(|l| Reflect::get(&l, &JsValue::from_str("search")))
        .ok()
        .and_then(|s| s.as_string())
        .unwrap_or_default();
    helper_count(cores, asked_helpers(&search))
}

/// Whether the user's R should hand jobs to helpers: the page is
/// cross-origin isolated (R can then wait at its console while the page
/// works) and there is a core to spare.
pub(crate) fn enabled() -> bool {
    cross_origin_isolated() && size() > 0
}

/// Closes the helpers (their memory goes back to the browser).
fn close_pool() {
    if let Some(pool) = POOL.with(Cell::take) {
        for helper in &pool.helpers {
            helper.close();
        }
    }
}

/// Stops the job in progress, if there is one: the helpers are closed at
/// once, which ends their work. True when there was a job.
pub(crate) fn cancel() -> bool {
    match active() {
        Some(flag) => {
            flag.set(true);
            close_pool();
            true
        }
        None => false,
    }
}

/// Starts the helpers if they are not up (all at once), and gives each its
/// R code.
async fn ensure() -> Result<Rc<PoolState>, String> {
    if let Some(pool) = peek_pool() {
        return Ok(pool);
    }
    let count = size();
    if count == 0 {
        return Err("this computer has no core to spare for helpers".into());
    }
    let began = js_sys::Date::now();
    let token = new_token();
    let mut helpers = Vec::new();
    let mut why = String::new();
    for started in Handle::start_helpers(count).await {
        match started {
            Ok(helper) => {
                let typed = helper
                    .type_line(&format!(".rcraft_pool_token <- \"{token}\""))
                    .and_then(|()| {
                        console_eval_lines(POOL_HELPER_R)
                            .iter()
                            .try_for_each(|line| helper.type_line(line))
                    });
                match typed {
                    Ok(()) => helpers.push(helper),
                    Err(e) => {
                        helper.close();
                        why = e;
                    }
                }
            }
            Err(e) => why = e,
        }
    }
    if helpers.is_empty() {
        return Err(format!("no helper started: {why}"));
    }
    note(&format!(
        "RCraft helpers: {} started in {:.0} ms",
        helpers.len(),
        js_sys::Date::now() - began
    ));
    let pool = Rc::new(PoolState { helpers, token });
    POOL.with(|p| p.set(Some(Rc::clone(&pool))));
    Ok(pool)
}

/// The next reply a helper R sends, skipping what else it prints.
async fn reply(helper: &Handle, token: &str) -> Result<Reply, String> {
    loop {
        match helper.next().await {
            Message::Stdout(line) => {
                if let Some(reply) = parse_reply(token, &line) {
                    return Ok(reply);
                }
            }
            Message::Closed => return Err("a helper stopped".into()),
            Message::Stderr(_) | Message::Prompt | Message::Other => {}
        }
    }
}

/// One helper's part of a job: loads the data, runs chunks until none are
/// left, and gives back its answers as the bytes of a file.
async fn work(
    helper: Handle,
    token: String,
    data: Rc<[u8]>,
    queue: Rc<Cell<Queue>>,
    cancel: Rc<Cell<bool>>,
    failed: Rc<Cell<Option<String>>>,
) -> Result<(Vec<u8>, f64, usize), String> {
    let began = js_sys::Date::now();
    let (mut spent, mut done) = (0.0, 0usize);
    let stop = |why: String| {
        failed.set(Some(why.clone()));
        why
    };
    helper.write_bytes(WORK_FILE, &data).await.map_err(stop)?;
    helper
        .type_line(&format!(".rcraft_load(\"{WORK_FILE}\")"))
        .map_err(stop)?;
    match reply(&helper, &token).await.map_err(stop)? {
        Reply::Loaded => {}
        other => return Err(stop(format!("a helper said {other:?} to the data"))),
    }
    // Two chunks are always typed ahead, so a helper never waits for this
    // page (busy drawing the window) to send the next.
    let mut typed = std::collections::VecDeque::new();
    loop {
        let failed_elsewhere = {
            let why = failed.take();
            let any = why.is_some();
            failed.set(why);
            any
        };
        let stopping = cancel.get() || failed_elsewhere;
        while !stopping && typed.len() < AHEAD {
            let mut q = queue.take();
            let next = q.next();
            queue.set(q);
            let Some(chunk) = next else {
                break;
            };
            helper
                .type_line(&format!(".rcraft_do({chunk})"))
                .map_err(stop)?;
            typed.push_back(chunk);
        }
        let Some(&chunk) = typed.front() else {
            if stopping {
                return Ok((Vec::new(), spent, done));
            }
            break;
        };
        match reply(&helper, &token).await.map_err(stop)? {
            Reply::Done(n, secs) if n == chunk => {
                typed.pop_front();
                spent += secs;
                done += 1;
            }
            Reply::Failed(_, why) => return Err(stop(why)),
            other => return Err(stop(format!("a helper said {other:?} to chunk {chunk}"))),
        }
    }
    helper
        .type_line(&format!(".rcraft_save(\"{ANSWER_FILE}\")"))
        .map_err(stop)?;
    match reply(&helper, &token).await.map_err(stop)? {
        Reply::Saved => {}
        other => return Err(stop(format!("a helper said {other:?} to the save"))),
    }
    let answer = helper.read_bytes(ANSWER_FILE).await.map_err(stop)?;
    helper.remove(ANSWER_FILE);
    note(&format!(
        "RCraft helpers:   helper: {done} chunks, {spent:.2} s of R, {:.2} s in all",
        (js_sys::Date::now() - began) / 1000.0
    ));
    Ok((answer, spent, done))
}

/// Runs one job: copies it to the helpers, hands out the chunks, copies the
/// answers into the user's R's file system.
async fn job(main: &Handle, request: PoolRequest, cancel: &Rc<Cell<bool>>) -> Result<(), Stop> {
    let began = js_sys::Date::now();
    let data: Rc<[u8]> = main
        .read_bytes(&pool_job_file(request.job))
        .await
        .map_err(Stop::Failed)?
        .into();
    if data.len() > MAX_JOB_BYTES {
        return Err(Stop::Failed(format!(
            "the job's data ({} MB) is too big to copy to helpers",
            data.len() / (1024 * 1024)
        )));
    }
    let pool = ensure().await.map_err(Stop::Failed)?;
    if cancel.get() {
        return Err(Stop::Cancelled);
    }
    let ready = js_sys::Date::now();
    let using = pool.helpers.len().min(request.chunks);
    let queue = Rc::new(Cell::new(Queue::new(request.chunks)));
    let failed: Rc<Cell<Option<String>>> = Rc::new(Cell::new(None));
    let promises = Array::new();
    for helper in pool.helpers.iter().take(using) {
        let part = work(
            helper.clone(),
            pool.token.clone(),
            Rc::clone(&data),
            Rc::clone(&queue),
            Rc::clone(cancel),
            Rc::clone(&failed),
        );
        promises.push(&future_to_promise(async move {
            part.await
                .map(|(bytes, _, _)| JsValue::from(Uint8Array::from(bytes.as_slice())))
                .map_err(|why| JsValue::from_str(&why))
        }));
    }
    let all = JsFuture::from(Promise::all(&promises)).await;
    if cancel.get() {
        return Err(Stop::Cancelled);
    }
    let answers = all.map_err(|e| Stop::Failed(e.as_string().unwrap_or_default()))?;
    if let Some(why) = failed.take() {
        return Err(Stop::Failed(why));
    }
    let worked = js_sys::Date::now();
    for (i, answer) in Array::from(&answers).iter().enumerate() {
        let bytes = Uint8Array::new(&answer).to_vec();
        main.write_bytes(&pool_out_file(request.job, i + 1), &bytes)
            .await
            .map_err(Stop::Failed)?;
    }
    note(&format!(
        "RCraft helpers: job {}: {} chunks on {} helpers, {:.0} KB out; copy in and start {:.0} ms, run {:.0} ms, copy back {:.0} ms",
        request.job,
        request.chunks,
        using,
        data.len() as f64 / 1024.0,
        ready - began,
        worked - ready,
        js_sys::Date::now() - worked,
    ));
    Ok(())
}

/// Serves a job the user's R asked for: runs it on the helpers, then types
/// the verdict at the user's R's console, where it waits: `ok` (the answers
/// are files in its file system), `none` (the helpers could not, it runs the
/// job itself) or `cancel` (Stop was pressed).
pub(crate) async fn serve(main: Handle, request: PoolRequest) {
    let cancel = Rc::new(Cell::new(false));
    ACTIVE.with(|a| a.set(Some(Rc::clone(&cancel))));
    EPOCH.with(|e| e.set(e.get() + 1));
    let outcome = job(&main, request, &cancel).await;
    ACTIVE.with(|a| a.set(None));
    let verdict = match outcome {
        Ok(()) => "ok",
        Err(Stop::Cancelled) => {
            close_pool();
            "cancel"
        }
        Err(Stop::Failed(why)) => {
            // a helper may still be working on a chunk: start over next time
            close_pool();
            note(&format!(
                "RCraft helpers: job {} not done: {why}",
                request.job
            ));
            "none"
        }
    };
    let _ = main.type_line(verdict);
    close_when_idle();
}

/// Closes the helpers a minute after the last job, unless another came.
fn close_when_idle() {
    let epoch = EPOCH.with(|e| {
        e.set(e.get() + 1);
        e.get()
    });
    let timer = Closure::once(move || {
        if EPOCH.with(Cell::get) == epoch && active().is_none() {
            close_pool();
        }
    });
    if let Ok(set_timeout) = Reflect::get(&js_sys::global(), &JsValue::from_str("setTimeout")) {
        if let Some(set_timeout) = set_timeout.dyn_ref::<Function>() {
            let _ = set_timeout.call2(
                &JsValue::NULL,
                timer.as_ref(),
                &JsValue::from_f64(IDLE_CLOSE_MS),
            );
        }
    }
    timer.forget();
}
