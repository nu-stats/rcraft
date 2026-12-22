//! P2C.17a: the files `asdoc` and `asdocx` write are StatCraft's, byte for
//! byte (`plan/asdocx-parity.md`). The expected files in `stata_asdoc/` are
//! what StatCraft's built-in asdoc wrote for the same do-files (see
//! `stata_asdoc/README.md`): our own program's output on made-up data, so
//! they are kept whole.
//!
//! - `text.do` runs line by line through the translator and R, as the do-file
//!   window does, and every file it writes must equal `stata_asdoc/text/`.
//! - `data.do` (P2C.17b) makes tables of data in each format: summarize,
//!   tabstat, correlate and pwcorr, tabulate and tab1, ttest, list, wmat,
//!   asdoc's table and row(), under bysort and under asdocx; every file
//!   must equal `stata_asdoc/data/`.
//! - `reg.do` (P2C.17c) makes regression tables in each format: detailed,
//!   nested and wide, after regress, logit, logistic, probit, poisson and
//!   nbreg, under bysort and under asdocx; every file must equal
//!   `stata_asdoc/reg/`.
//! - The writers' own table options (`tables.do`, page setup and rules of
//!   later phases) are checked on a document built here in R, cell by
//!   cell, and written in all six formats, which must equal
//!   `stata_asdoc/tables/`.
//!
//! Skipped with a note without a supported R.

#![allow(clippy::panic)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rcraft_engine::{Engine, Item, Outcome, Source};
use rcraft_rhost::{find_installs, Env, SessionConfig};
use rcraft_statatr::dofile::{Event, Files, Options, Run};

fn engine() -> Option<Engine> {
    let install = find_installs(&Env::from_process())
        .into_iter()
        .find(|i| i.is_supported());
    let Some(install) = install else {
        eprintln!("skipped: no supported R on this machine");
        return None;
    };
    Engine::start(SessionConfig::new(install)).ok()
}

fn run(e: &mut Engine, code: &str) -> (Outcome, String) {
    let Ok(id) = e.submit(Source::Typed, code) else {
        return (Outcome::Error, String::new());
    };
    let limit = Instant::now() + Duration::from_secs(300);
    loop {
        e.poll(Duration::from_millis(50));
        if !e.is_working() || Instant::now() > limit {
            break;
        }
    }
    let outcome = e
        .history()
        .entries()
        .last()
        .and_then(|h| h.outcome)
        .unwrap_or(Outcome::Error);
    let text = e
        .results()
        .blocks()
        .iter()
        .find(|b| b.command == id)
        .map(|b| {
            b.items
                .iter()
                .map(|i| match i {
                    Item::Text { text, .. } => text.clone(),
                    Item::Warning(w) => format!("warning: {w}\n"),
                    Item::Error { message, .. } => format!("error: {message}\n"),
                    _ => String::new(),
                })
                .collect::<String>()
        })
        .unwrap_or_default();
    (outcome, text)
}

struct Disk;

impl Files for Disk {
    fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }
    fn exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }
}

/// Runs a do-file line by line in R, as the do-file window does; what R
/// printed, or why a line failed.
fn run_dofile(e: &mut Engine, folder: &str, text: &str) -> Result<String, String> {
    let (o, t) = run(e, &format!("setwd(\"{folder}\")"));
    if o != Outcome::Ok {
        return Err(t);
    }
    let opts = Options {
        name: "asdoc".into(),
        folder: folder.to_string(),
        ..Options::default()
    };
    let mut r = Run::new(text, &Disk, opts);
    let mut sent = BTreeSet::new();
    let mut handled = 0;
    let mut printed = String::new();
    loop {
        let event = r.next_event();
        let mut code = String::new();
        for (name, h) in r.helpers() {
            if sent.insert(name) {
                code.push_str(h);
                code.push('\n');
            }
        }
        match event {
            Event::Line => {
                let lines = r.lines().get(handled..).unwrap_or_default().to_vec();
                handled += lines.len();
                for line in lines {
                    if let Err(why) = &line.result {
                        return Err(format!("not translated: {}\n{why:?}", line.stata));
                    }
                    code.push_str(&line.script());
                    let (o, t) = run(e, &code);
                    printed.push_str(&t);
                    if o != Outcome::Ok {
                        return Err(format!("{}\n{code}\n{t}", line.stata));
                    }
                    code.clear();
                }
            }
            Event::Ask(v) => {
                code.push_str(&v.code);
                let (o, t) = run(e, &code);
                r.give(if o == Outcome::Ok { Ok(t) } else { Err(t) });
            }
            Event::Done => return Ok(printed),
        }
    }
}

fn here(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("stata_asdoc")
        .join(name)
}

/// Where two files first differ, with a little of each around it.
fn difference(name: &str, got: &[u8], want: &[u8]) -> Option<String> {
    if got == want {
        return None;
    }
    let at = got
        .iter()
        .zip(want)
        .position(|(a, b)| a != b)
        .unwrap_or(got.len().min(want.len()));
    let window = |b: &[u8]| {
        let from = at.saturating_sub(40);
        let to = (at + 40).min(b.len());
        String::from_utf8_lossy(b.get(from..to).unwrap_or_default()).into_owned()
    };
    Some(format!(
        "{name}: {} bytes, StatCraft's {}; first difference at byte {at}:\n  RCraft:    {:?}\n  StatCraft: {:?}",
        got.len(),
        want.len(),
        window(got),
        window(want)
    ))
}

/// A folder of its own for one test's files.
fn work_folder(tag: &str) -> (PathBuf, String) {
    let work = std::env::temp_dir().join(format!("rcraft-asdoc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    assert!(std::fs::create_dir_all(&work).is_ok());
    let folder = work.display().to_string().replace('\\', "/");
    (work, folder)
}

/// Every file StatCraft wrote for a do-file (in `stata_asdoc/<folder>/`)
/// against the one RCraft wrote in `work`.
fn compare_folder(folder: &str, work: &Path, at_least: usize, wrong: &mut Vec<String>) {
    let mut names: Vec<String> = std::fs::read_dir(here(folder))
        .map(|d| {
            d.filter_map(|f| f.ok())
                .map(|f| f.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    assert!(
        names.len() >= at_least,
        "stata_asdoc/{folder}/ is missing its files"
    );
    for name in &names {
        let want = std::fs::read(here(&format!("{folder}/{name}"))).unwrap_or_default();
        match std::fs::read(work.join(name)) {
            Ok(got) => wrong.extend(difference(name, &got, &want)),
            Err(_) => wrong.push(format!("{name}: not written")),
        }
    }
}

#[test]
fn text_files_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("text.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/text.do is missing");
    let (work, folder) = work_folder("text");
    let mut wrong = Vec::new();
    match run_dofile(&mut e, &folder, &dofile) {
        Err(why) => wrong.push(format!("text.do: {why}")),
        Ok(printed) => {
            let opened = printed
                .lines()
                .filter(|l| l.starts_with("Click to Open File:  "))
                .count();
            if opened != dofile.lines().count() {
                wrong.push(format!(
                    "{opened} \"Click to Open File\" lines, one per line expected:\n{printed}"
                ));
            }
            compare_folder("text", &work, 9, &mut wrong);
        }
    }
    // a file asdoc cannot write: Stata's return code, nothing written
    let (o, t) = run(
        &mut e,
        "stata_ad_text_line(FALSE, save = \"z.pdf\", text = \"x\")",
    );
    if o == Outcome::Ok || !t.contains("asdoc cannot write .pdf files") || !t.contains("r(198)") {
        wrong.push(format!("save(z.pdf): {t}"));
    }
    if work.join("z.pdf").exists() {
        wrong.push("save(z.pdf) wrote a file".into());
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn data_tables_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("data.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/data.do is missing");
    let (work, folder) = work_folder("data");
    let mut wrong = Vec::new();
    match run_dofile(&mut e, &folder, &dofile) {
        Err(why) => wrong.push(format!("data.do: {why}")),
        Ok(printed) => {
            // one line per asdoc line, and one per group under bysort
            let opened = printed
                .lines()
                .filter(|l| l.starts_with("Click to Open File:  "))
                .count();
            let lines = dofile.lines().filter(|l| l.contains("asdoc")).count();
            if opened != lines + 1 {
                wrong.push(format!(
                    "{opened} \"Click to Open File\" lines, {} expected:\n{printed}",
                    lines + 1
                ));
            }
            compare_folder("data", &work, 10, &mut wrong);
        }
    }
    // hide: the command's own output left out, the file's name still shown
    let hidden = "clear\nset obs 3\ngen x = _n\nasdoc sum x, hide save(h.md)\n";
    match run_dofile(&mut e, &folder, hidden) {
        Err(why) => wrong.push(format!("hide: {why}")),
        Ok(printed) => {
            if printed.contains("Variable |") || !printed.contains("Click to Open File:  h.md") {
                wrong.push(format!("hide printed the command's table:\n{printed}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn regression_tables_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("reg.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/reg.do is missing");
    let (work, folder) = work_folder("reg");
    let mut wrong = Vec::new();
    match run_dofile(&mut e, &folder, &dofile) {
        Err(why) => wrong.push(format!("reg.do: {why}")),
        Ok(printed) => {
            // one line per asdoc line, and one more per extra group under bysort
            let opened = printed
                .lines()
                .filter(|l| l.starts_with("Click to Open File:  "))
                .count();
            let lines = dofile.lines().filter(|l| l.contains("asdoc")).count();
            let groups = dofile.lines().filter(|l| l.starts_with("bysort")).count();
            if opened != lines + groups {
                wrong.push(format!(
                    "{opened} \"Click to Open File\" lines, {} expected:\n{printed}",
                    lines + groups
                ));
            }
            compare_folder("reg", &work, 7, &mut wrong);
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The document `tables.do` makes in StatCraft, built in R cell by cell
/// (its page setup and rules come with later phases): four tables of `summarize` with
/// headings in bold and row names in italics, a note, a title with a
/// superscript, fixed, auto and autofit layouts, left and right placement,
/// rules from `hlines()`, a heading, the document's title, a page break,
/// and the page landscape on A3 in Calibri.
const TABLES_DOC: &str = r#"local({
hdr <- stata_ad_row(c(list(stata_ad_cell("Variable", "left")), lapply(c("Obs", "Mean", "Std. Dev.", "Min", "Max"), stata_ad_cell)))
named <- function(n, v) stata_ad_row(c(list(stata_ad_cell(n, "left")), lapply(v, stata_ad_cell)))
rx <- named("x", c("4", "2.5", "1.291", "1", "4"))
ry <- named("y", c("4", "3.75", "1.936", "1.5", "6"))
t1 <- stata_ad_table(stata_ad_runs("Table R\\super2 here"), 1L, list(hdr, rx, ry), "First note")
t1$heading_style[["bold"]] <- TRUE
t1$stub_style[["italic"]] <- TRUE
t2 <- stata_ad_table(stata_ad_runs("Descriptive Statistics"), 1L, list(hdr, rx, ry))
t2$layout <- "fixed"
t2$align <- "left"
t2$borders <- list(hlines = c(1, 2), styles = c("single", "double"), end_style = "dotted", end_width = 12)
t2$size <- 9
t2$title_size <- 14
t2$title_italic <- TRUE
t3 <- stata_ad_table(stata_ad_runs("Descriptive Statistics"), 1L, list(hdr, rx))
t3$layout <- "auto"
t3$align <- "right"
t4 <- stata_ad_table(stata_ad_runs("Descriptive Statistics"), 1L, list(hdr, ry))
t4$layout <- "autofit"
doc <- list(font = "Calibri", size = 10, paper = "a3", landscape = TRUE, blocks = list(
  t1, t2, stata_ad_paragraph(stata_ad_runs("Head one"), style = 1),
  stata_ad_paragraph(stata_ad_runs("Doc title"), style = 0), list(type = "pb"), t3, t4))
for (f in c("html", "docx", "rtf", "xlsx", "tex", "md")) {
  format <- c(html = "html", docx = "docx", rtf = "rtf", xlsx = "xlsx", tex = "latex", md = "markdown")[[f]]
  writeBin(stata_ad_render(doc, format), paste0("a.", f))
}
})"#;

#[test]
fn table_writers_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let (work, folder) = work_folder("tables");
    // a line of text brings the helper in
    let mut wrong = Vec::new();
    if let Err(why) = run_dofile(&mut e, &folder, "asdoc, text(start) replace\n") {
        wrong.push(why);
    }
    let (o, t) = run(&mut e, TABLES_DOC);
    if o != Outcome::Ok {
        wrong.push(format!("the document could not be written: {t}"));
    }
    for ext in ["html", "docx", "rtf", "xlsx", "tex", "md"] {
        let name = format!("a.{ext}");
        let want = std::fs::read(here(&format!("tables/{name}"))).unwrap_or_default();
        assert!(!want.is_empty(), "stata_asdoc/tables/{name} is missing");
        match std::fs::read(work.join(&name)) {
            Ok(got) => wrong.extend(difference(&name, &got, &want)),
            Err(_) => wrong.push(format!("{name}: not written")),
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
