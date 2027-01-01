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
//! - `page.do` (P2C.17d) sets up the page in each format: landscape and
//!   portrait, `paper()`, `dfont()` and `font()`, `table_layout()`,
//!   `table_align()`, the title's bold, italics and size, `\cr`, and page
//!   breaks before and after what a line adds or adds to, under asdoc and
//!   asdocx (whose page options last); every file must equal
//!   `stata_asdoc/page/`.
//! - `num.do` (P2C.17e) shows numbers by column and format: `c#_dec()`,
//!   `c#_tzok`, `c#_disfmt()`, `format(%fmt)` and `dect()`, under asdoc and
//!   asdocx (whose rules last); every file must equal `stata_asdoc/num/`,
//!   and asdocx's numbered tables on the screen must be StatCraft's.
//! - `text2.do` (P2C.17f) styles text in each format: the document's
//!   title, headings `h1`–`h9` (and `heading1`–`heading9`) with and
//!   without `fs()`, `linebreak` after text and alone, `\super` and `\sub`
//!   in text, titles and cells, and a `text(` left open, under asdoc and
//!   asdocx; every file must equal `stata_asdoc/text2/`.
//! - `fit.do` (P2C.17h) makes tables of any model in each format: factor
//!   variables and interactions, `eform`, `level()`, the robust note,
//!   glm, tobit, ologit, `margins`, `pwcompare`, `mean`, `proportion` and
//!   `keeprow()`; every file must equal `stata_asdoc/fit/`.
//! - `graph.do` (P2C.17i) puts graphs in each format: scatter, twoway line,
//!   histogram and graph bar at the default size, with `width()` and
//!   `height()`, one of them alone, under asdoc and asdocx. R draws the
//!   pictures, so each file must equal `stata_asdoc/graph/` with the
//!   pictures' own bytes set aside, and each picture must be a whole PNG of
//!   StatCraft's pixel size.
//! - `keep.do` (P2C.17g) rules tables with `hlines()` and the rest in each
//!   format, and under asdocx keeps options for the session, saves defaults
//!   with `setdefaults`, goes back with `resetfmt` and runs quietly under
//!   `collect on`; every file must equal `stata_asdoc/keep/`. The same test
//!   runs `tables.do` as a do-file in all six formats.
//! - The writers' own table options (`tables.do`) are also checked on a
//!   document built here in R, cell by cell, and written in all six
//!   formats, which must equal `stata_asdoc/tables/`.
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
/// printed, or why a line failed. Every piece of R sent after `setwd` (the
/// helpers, the lines and the translator's questions) is added to `script`,
/// for the browser check.
fn run_dofile(
    e: &mut Engine,
    folder: &str,
    text: &str,
    script: &mut String,
) -> Result<String, String> {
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
                    script.push_str(&code);
                    script.push('\n');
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
                script.push_str(&code);
                script.push('\n');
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

/// P2C.17w: the files are the same in the browser. With
/// `RCRAFT_WEBR_ASDOC=<folder>`, each test writes `<name>.R` there: the R
/// Stata mode sent for its do-file (the helpers, every line and the
/// translator's questions, as the browser sends them too), run in a folder of
/// its own, then a check of every file against StatCraft's, copied to
/// `<root>/expected/<name>/`. `<root>` is `/home/web_user` in webR, or
/// `RCRAFT_ASDOC_ROOT` where it is set. Each line it prints is `same <file>`,
/// `differs <file>: ...` or `not written <file>`. The script needs a fresh R
/// session (it carries asdocx's session settings), so webR runs each in a new
/// one; how is in `plan/status.d/P2C.17w2.md`.
fn webr_script(name: &str, folder: &str, sent: &str, wrong: &mut Vec<String>) {
    webr_script_with(name, folder, sent, WEBR_SAME_BYTES, wrong);
}

/// The check `webr_script` ends with: every file byte for byte.
const WEBR_SAME_BYTES: &str = r#"  same <- function(f, got, want) {
    if (identical(got, want)) return(NULL)
    n <- min(length(got), length(want))
    at <- which(got[seq_len(n)] != want[seq_len(n)])[1L]
    if (is.na(at)) at <- n + 1L
    paste0(length(got), " bytes, StatCraft's ", length(want), "; first difference at byte ", at - 1L)
  }
"#;

/// `webr_script` with its own check: R code defining `same(f, got, want)`,
/// NULL when file `f` passes, else why not.
fn webr_script_with(name: &str, folder: &str, sent: &str, check: &str, wrong: &mut Vec<String>) {
    let Some(out) = std::env::var_os("RCRAFT_WEBR_ASDOC") else {
        return;
    };
    // the script must not depend on where this test ran
    if sent.contains(folder) {
        wrong.push(format!("{name}: the R names the test's folder {folder}"));
        return;
    }
    let script = format!(
        r#"# RCraft P2C.17w: {name} as Stata mode sends it, then a check of each file
local({{
  root <- Sys.getenv("RCRAFT_ASDOC_ROOT", "/home/web_user")
  w <- file.path(root, "asdoc", "{name}")
  unlink(w, recursive = TRUE)
  dir.create(w, recursive = TRUE)
  setwd(w)
}})
{sent}
local({{
  root <- Sys.getenv("RCRAFT_ASDOC_ROOT", "/home/web_user")
  want_dir <- file.path(root, "expected", "{name}")
  bytes <- function(f) readBin(f, "raw", file.info(f)$size)
{check}  files <- sort(list.files(want_dir))
  if (length(files) == 0L) cat("not written: no expected files in", want_dir, "
")
  for (f in files) {{
    want <- bytes(file.path(want_dir, f))
    if (!file.exists(f)) {{ cat("not written", f, "
"); next }}
    why <- same(f, bytes(f), want)
    if (is.null(why)) cat("same", f, "
") else cat("differs ", f, ": ", why, "
", sep = "")
  }}
}})
"#
    );
    let path = Path::new(&out).join(format!("{name}.R"));
    if std::fs::create_dir_all(&out).is_err() || std::fs::write(&path, script).is_err() {
        wrong.push(format!("could not write {}", path.display()));
    }
}

#[test]
fn text_files_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("text.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/text.do is missing");
    let (work, folder) = work_folder("text");
    let mut wrong = Vec::new();
    let mut sent = String::new();
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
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
            webr_script("text", &folder, &sent, &mut wrong);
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
    let mut sent = String::new();
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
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
            webr_script("data", &folder, &sent, &mut wrong);
        }
    }
    // hide: the command's own output left out, the file's name still shown
    let hidden = "clear\nset obs 3\ngen x = _n\nasdoc sum x, hide save(h.md)\n";
    match run_dofile(&mut e, &folder, hidden, &mut String::new()) {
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
    let mut sent = String::new();
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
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
            webr_script("reg", &folder, &sent, &mut wrong);
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn model_tables_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("fit.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/fit.do is missing");
    let (work, folder) = work_folder("fit");
    let mut wrong = Vec::new();
    let mut sent = String::new();
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
        Err(why) => wrong.push(format!("fit.do: {why}")),
        Ok(printed) => {
            // every model made a table, and each line wrote its file
            if printed.contains("does not make a table") {
                wrong.push(format!("a model made no table:\n{printed}"));
            }
            let opened = printed
                .lines()
                .filter(|l| l.starts_with("Click to Open File:  "))
                .count();
            let lines = dofile.lines().filter(|l| l.contains("asdoc")).count();
            if opened != lines {
                wrong.push(format!(
                    "{opened} \"Click to Open File\" lines, {lines} expected:\n{printed}"
                ));
            }
            compare_folder("fit", &work, 12, &mut wrong);
            webr_script("fit", &folder, &sent, &mut wrong);
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn page_setup_is_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("page.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/page.do is missing");
    let (work, folder) = work_folder("page");
    let mut wrong = Vec::new();
    let mut sent = String::new();
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
        Err(why) => wrong.push(format!("page.do: {why}")),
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
            compare_folder("page", &work, 11, &mut wrong);
            webr_script("page", &folder, &sent, &mut wrong);
        }
    }
    // a value asdoc does not take: Stata's r(198) with StatCraft's message,
    // before the command runs and with no file written
    for (line, message) in [
        (
            "asdoc sum x, paper(a5) save(p1.md)",
            "paper(a5) not allowed; use letter, legal, A3, A4 or B4JIS",
        ),
        (
            "asdoc sum x, landscape portrait save(p2.md)",
            "options landscape and portrait may not be combined",
        ),
        (
            "asdoc, text(a) pagebreak(middle) save(p3.md)",
            "pagebreak(middle) not allowed; use before or after",
        ),
        (
            "asdocx sum x, fs_title(0) save(p4.md)",
            "fs_title(0) not allowed; use a size in points",
        ),
    ] {
        let code = format!("clear\nset obs 2\ngen x = _n\n{line}\n");
        match run_dofile(&mut e, &folder, &code, &mut String::new()) {
            Ok(printed) => wrong.push(format!("{line}: ran\n{printed}")),
            Err(why) => {
                if !why.contains(message) || !why.contains("r(198)") || why.contains("Variable |") {
                    wrong.push(format!("{line}: {why}"));
                }
            }
        }
    }
    for f in ["p1.md", "p2.md", "p3.md", "p4.md"] {
        if work.join(f).exists() {
            wrong.push(format!("{f} was written"));
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn text_options_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("text2.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/text2.do is missing");
    let (work, folder) = work_folder("text2");
    let mut wrong = Vec::new();
    let mut sent = String::new();
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
        Err(why) => wrong.push(format!("text2.do: {why}")),
        Ok(printed) => {
            // one line per asdoc line: the `local` holding an open `text(`
            // writes nothing, the line that uses it does
            let opened = printed
                .lines()
                .filter(|l| l.starts_with("Click to Open File:  "))
                .count();
            let lines = dofile.lines().filter(|l| l.contains("asdoc")).count();
            if opened != lines {
                wrong.push(format!(
                    "{opened} \"Click to Open File\" lines, {lines} expected:\n{printed}"
                ));
            }
            compare_folder("text2", &work, 9, &mut wrong);
            webr_script("text2", &folder, &sent, &mut wrong);
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Where `keep.do` keeps asdocx's saved defaults: a file in the test's own
/// folder (the R names no folder, so the webR script runs anywhere), never
/// RCraft's settings on this machine.
const KEEP_SETTINGS: &str =
    "options(rcraft.asdocx_defaults = file.path(getwd(), \"settings\", \"asdocx.txt\"))";

/// What StatCraft printed for `keep.do`'s `setdefaults`, `resetfmt` and
/// `clear` lines (its log, statcraft@17188c5).
const KEEP_SAID: [&str; 6] = [
    "(asdocx defaults saved: dec(2) hrend_width(24) fs(11) font(Arial) hlines_style(double) hlines(1) table_align(left))",
    "asdocx defaults: dec(2) hrend_width(24) fs(11) font(Arial) hlines_style(double) hlines(1) table_align(left)",
    "(asdocx defaults saved: dec(2) hrend_width(24) font(Arial) hlines_style(double) hlines(1) table_align(left) fs(9) c3_dec(1) landscape paper(letter))",
    "(asdocx defaults saved: hrend_style(triple) dfont(Cambria) table_layout(fixed) title_bold(0) title_italic fs_title(14) portrait format(%9.2f) dect(2))",
    "(asdocx defaults cleared; the built-in values apply)",
    "(asdocx options reset to the saved defaults)",
];

#[test]
fn lasting_options_and_borders_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("keep.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/keep.do is missing");
    let (work, folder) = work_folder("keep");
    let mut wrong = Vec::new();
    let mut sent = format!("{KEEP_SETTINGS}\n");
    let _ = run(&mut e, &format!("setwd(\"{folder}\")"));
    let (o, t) = run(&mut e, KEEP_SETTINGS);
    if o != Outcome::Ok {
        wrong.push(format!("settings: {t}"));
    }
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
        Err(why) => wrong.push(format!("keep.do: {why}")),
        Ok(printed) => {
            // one line per asdoc line, none for setdefaults, resetfmt and
            // collect, nor for the two lines run under `collect on`
            let opened = printed
                .lines()
                .filter(|l| l.starts_with("Click to Open File:  "))
                .count();
            let lines = dofile.lines().filter(|l| l.contains("asdoc")).count();
            let sub = dofile
                .lines()
                .filter(|l| {
                    ["setdefaults", "resetfmt", "collect"]
                        .iter()
                        .any(|w| l.contains(w))
                })
                .count();
            if opened + sub + 2 != lines {
                wrong.push(format!(
                    "{opened} \"Click to Open File\" lines, {} expected:\n{printed}",
                    lines - sub - 2
                ));
            }
            let shown = printed.lines().filter(|l| l.starts_with("Table: ")).count();
            if shown != 16 {
                wrong.push(format!("{shown} numbered tables, 16 expected:\n{printed}"));
            }
            for said in KEEP_SAID {
                if !printed.contains(said) {
                    wrong.push(format!("not said: {said}\nin:\n{printed}"));
                }
            }
            if printed.matches(KEEP_SAID[5]).count() != 4 {
                wrong.push(format!("resetfmt did not speak four times:\n{printed}"));
            }
            // `setdefaults, clear` took the saved file away
            if work.join("settings").join("asdocx.txt").exists() {
                wrong.push("settings/asdocx.txt is still there after clear".into());
            }
            compare_folder("keep", &work, 9, &mut wrong);
            webr_script("keep", &folder, &sent, &mut wrong);
        }
    }
    // a value a border option does not take, and an option that cannot be
    // saved: StatCraft's message and r(198), nothing written
    for (line, message) in [
        (
            "asdocx sum x, hrend_width(99) save(k1.md)",
            "hrend_width(99) not allowed; use a width from 4 to 75",
        ),
        (
            "asdoc sum x, hlines(0) save(k2.md)",
            "hlines(0) not allowed; use row numbers such as \"1 2\"",
        ),
        (
            "asdoc sum x, hlines_style(bogus) save(k3.md)",
            "hlines_style(bogus) not allowed; use Word border styles",
        ),
        (
            "asdoc sum x, hrend_style(wavy) save(k4.md)",
            "hrend_style(wavy) not allowed; use a Word border style",
        ),
        (
            "asdocx setdefaults, title(x)",
            "option title cannot be saved as a default; save page, text, number and border options",
        ),
        (
            "asdocx setdefaults, paper(a5)",
            "paper(a5) not allowed; use letter, legal, A3, A4 or B4JIS",
        ),
    ] {
        let code = format!("clear\nset obs 2\ngen x = _n\n{line}\n");
        match run_dofile(&mut e, &folder, &code, &mut String::new()) {
            Ok(printed) => wrong.push(format!("{line}: ran\n{printed}")),
            Err(why) => {
                if !why.contains(message) || !why.contains("r(198)") || why.contains("Variable |") {
                    wrong.push(format!("{line}: {why}"));
                }
            }
        }
    }
    for f in ["k1.md", "k2.md", "k3.md", "k4.md"] {
        if work.join(f).exists() {
            wrong.push(format!("{f} was written"));
        }
    }
    if work.join("settings").join("asdocx.txt").exists() {
        wrong.push("a refused setdefaults wrote settings/asdocx.txt".into());
    }
    // with no settings file (webR on its own) the defaults last for the session
    let (_, t) = run(&mut e, "options(rcraft.asdocx_defaults = \"\")");
    let lone = "asdocx setdefaults, fs(11)\nasdocx setdefaults, clear\n";
    match run_dofile(&mut e, &folder, lone, &mut String::new()) {
        Ok(printed) => {
            if !printed.contains(
                "(no settings folder here; asdocx defaults kept for this session: fs(11))",
            ) {
                wrong.push(format!("no settings folder: {t}{printed}"));
            }
        }
        Err(why) => wrong.push(format!("no settings folder: {why}")),
    }
    let _ = run(&mut e, "options(rcraft.asdocx_defaults = NULL)");
    // tables.do runs as a do-file now (its rules came with P2C.17g): one copy
    // per format, each file StatCraft's
    let tables = std::fs::read_to_string(here("tables.do")).unwrap_or_default();
    for ext in ["html", "docx", "rtf", "xlsx", "tex", "md"] {
        let name = format!("a.{ext}");
        let code = tables.replace("a.html", &name);
        if let Err(why) = run_dofile(&mut e, &folder, &code, &mut String::new()) {
            wrong.push(format!("tables.do ({ext}): {why}"));
            continue;
        }
        let want = std::fs::read(here(&format!("tables/{name}"))).unwrap_or_default();
        match std::fs::read(work.join(&name)) {
            Ok(got) => wrong.extend(difference(&format!("tables.do {name}"), &got, &want)),
            Err(_) => wrong.push(format!("tables.do {name}: not written")),
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Two of the tables StatCraft's asdocx showed for `num.do` with their
/// rows and columns numbered (its log, statcraft@17188c5).
const NUM_SHOWN: [&str; 2] = [
    "Table: Two-sample t test
  |  1         2     3     4       5       6       7       8        9
--+------------------------------------------------------------------------
1 |  Variable  Obs1  Obs2  Mean1   Mean2   dif     St Err  t value  p value
--+------------------------------------------------------------------------
2 |  x1        18    18    5.5162  4.5143  1.0019  0.7730  1.296    0.204
--+------------------------------------------------------------------------
",
    "Table: Descriptive Statistics
  |  1         2    3     4          5        6
--+--------------------------------------------------
1 |  Variable  Obs  Mean  Std. Dev.  Min      Max
--+--------------------------------------------------
2 |  y         36   4.86  2.953      -1.8240  13.7280
--+--------------------------------------------------
",
];

#[test]
fn number_formats_are_statcrafts_byte_for_byte() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("num.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/num.do is missing");
    let (work, folder) = work_folder("num");
    let mut wrong = Vec::new();
    let mut sent = String::new();
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
        Err(why) => wrong.push(format!("num.do: {why}")),
        Ok(printed) => {
            let opened = printed
                .lines()
                .filter(|l| l.starts_with("Click to Open File:  "))
                .count();
            let lines = dofile.lines().filter(|l| l.contains("asdoc")).count();
            if opened != lines {
                wrong.push(format!(
                    "{opened} \"Click to Open File\" lines, {lines} expected:\n{printed}"
                ));
            }
            // asdocx numbers the table each line wrote, asdoc does not; the
            // text line wrote none
            let shown = printed.lines().filter(|l| l.starts_with("Table: ")).count();
            if shown != 7 {
                wrong.push(format!("{shown} numbered tables, 7 expected:\n{printed}"));
            }
            for want in NUM_SHOWN {
                if !printed.replace("\r\n", "\n").contains(want) {
                    wrong.push(format!("not shown:\n{want}\nin:\n{printed}"));
                }
            }
            compare_folder("num", &work, 6, &mut wrong);
            webr_script("num", &folder, &sent, &mut wrong);
        }
    }
    // a format that is not a number format is r(120), a c#_dec() that is
    // not a number r(198), with StatCraft's message, before the command runs
    for (line, message, rc) in [
        (
            "asdoc sum x, format(%zz) save(n1.md)",
            "invalid %format %zz",
            "r(120)",
        ),
        (
            "asdoc sum x, c3_disfmt(%9s) save(n2.md)",
            "invalid %format %9s",
            "r(120)",
        ),
        (
            "asdocx, text(a) c2_dec(x) save(n3.md)",
            "option c2_dec() takes a whole number",
            "r(198)",
        ),
    ] {
        let code = format!("clear\nset obs 2\ngen x = _n\n{line}\n");
        match run_dofile(&mut e, &folder, &code, &mut String::new()) {
            Ok(printed) => wrong.push(format!("{line}: ran\n{printed}")),
            Err(why) => {
                if !why.contains(message) || !why.contains(rc) || why.contains("Variable |") {
                    wrong.push(format!("{line}: {why}"));
                }
            }
        }
    }
    for f in ["n1.md", "n2.md", "n3.md"] {
        if work.join(f).exists() {
            wrong.push(format!("{f} was written"));
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The document `tables.do` makes in StatCraft, built in R cell by cell
/// (its headings, superscript and rules come with later phases): four tables of `summarize` with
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
    let mut sent = String::new();
    if let Err(why) = run_dofile(&mut e, &folder, "asdoc, text(start) replace\n", &mut sent) {
        wrong.push(why);
    }
    let (o, t) = run(&mut e, TABLES_DOC);
    if o != Outcome::Ok {
        wrong.push(format!("the document could not be written: {t}"));
    }
    sent.push_str(TABLES_DOC);
    sent.push('\n');
    webr_script("tables", &folder, &sent, &mut wrong);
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

// ---- P2C.17i: graphs in the document. The picture's pixels are R's (StatCraft
// draws its graphs itself), so a file is compared with the picture's own bytes
// set aside; everything else must be StatCraft's, byte for byte.

/// A PNG's pixel size, when `b` is a whole PNG: the signature, an IHDR
/// chunk first and an IEND chunk last.
fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    let sig = [0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let u32_at = |k: usize| -> Option<u32> {
        b.get(k..k + 4)
            .and_then(|x| <[u8; 4]>::try_from(x).ok())
            .map(u32::from_be_bytes)
    };
    let iend = [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82];
    if !b.starts_with(&sig) || b.get(12..16) != Some(b"IHDR") || !b.ends_with(&iend) {
        return None;
    }
    Some((u32_at(16)?, u32_at(20)?))
}

/// What stands for a picture's bytes in a compared file: its pixel size.
fn picture_mark(png: &[u8]) -> Vec<u8> {
    match png_size(png) {
        Some((w, h)) => format!("<PNG {w}x{h}>").into_bytes(),
        None => b"<not a PNG>".to_vec(),
    }
}

fn unhex(text: &[u8]) -> Vec<u8> {
    let digits: Vec<u8> = text
        .iter()
        .filter(|c| !c.is_ascii_whitespace())
        .filter_map(|c| (*c as char).to_digit(16).and_then(|d| u8::try_from(d).ok()))
        .collect();
    digits
        .chunks(2)
        .map(|p| p.first().copied().unwrap_or(0) * 16 + p.get(1).copied().unwrap_or(0))
        .collect()
}

fn unbase64(text: &[u8]) -> Vec<u8> {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let vals: Vec<u32> = text
        .iter()
        .filter_map(|c| ABC.iter().position(|a| a == c))
        .filter_map(|k| u32::try_from(k).ok())
        .collect();
    let mut out = Vec::new();
    for q in vals.chunks(4) {
        let n = q
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, v)| n | (v << (18 - 6 * i)));
        for i in 0..q.len().saturating_sub(1) {
            out.push(((n >> (16 - 8 * i)) & 0xFF) as u8);
        }
    }
    out
}

/// `b` with each picture written as text after `start` (and, with
/// `skip`, after the next `skip` byte too, which stays compared) up to
/// `end`, decoded by `decode`, replaced by its mark.
fn mask_text(
    b: &[u8],
    start: &[u8],
    skip: Option<u8>,
    end: u8,
    decode: fn(&[u8]) -> Vec<u8>,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = b;
    while let Some(k) = rest.windows(start.len()).position(|w| w == start) {
        let mut cut = k + start.len();
        if let Some(c) = skip {
            let tail = rest.get(cut..).unwrap_or_default();
            cut += tail
                .iter()
                .position(|x| *x == c)
                .map_or(tail.len(), |p| p + 1);
        }
        let (head, tail) = rest.split_at(cut);
        out.extend_from_slice(head);
        let stop = tail.iter().position(|c| *c == end).unwrap_or(tail.len());
        let (picture, after) = tail.split_at(stop);
        out.extend(picture_mark(&decode(picture)));
        rest = after;
    }
    out.extend_from_slice(rest);
    out
}

/// Zeroes bytes `r` of `b` (those that are there).
fn zero(b: &mut [u8], r: std::ops::Range<usize>) {
    if let Some(s) = b.get_mut(r) {
        s.fill(0);
    }
}

/// A zip's entries in order, each as its header with what follows from the
/// picture's bytes (CRC, sizes, offsets) zeroed, then its data or, for a
/// picture, its mark; then the end record with its offset zeroed.
fn mask_zip(b: &[u8]) -> Result<Vec<u8>, String> {
    let u16_at = |k: usize| -> Result<usize, String> {
        b.get(k..k + 2)
            .and_then(|x| <[u8; 2]>::try_from(x).ok())
            .map(|x| usize::from(u16::from_le_bytes(x)))
            .ok_or_else(|| "a zip header is cut short".to_string())
    };
    let u32_at = |k: usize| -> Result<usize, String> {
        b.get(k..k + 4)
            .and_then(|x| <[u8; 4]>::try_from(x).ok())
            .and_then(|x| usize::try_from(u32::from_le_bytes(x)).ok())
            .ok_or_else(|| "a zip header is cut short".to_string())
    };
    let slice = |from: usize, to: usize| -> Result<&[u8], String> {
        b.get(from..to)
            .ok_or_else(|| "a zip entry is cut short".to_string())
    };
    let is_picture = |name: &[u8]| name.starts_with(b"word/media/") && name.ends_with(b".png");
    let mut out = Vec::new();
    let mut at = 0;
    // local entries: header (30 bytes and the name), then the stored data
    while u32_at(at).ok() == Some(0x0403_4b50) {
        let (size, name_len, extra) = (u32_at(at + 18)?, u16_at(at + 26)?, u16_at(at + 28)?);
        let name = slice(at + 30, at + 30 + name_len)?;
        let data = slice(
            at + 30 + name_len + extra,
            at + 30 + name_len + extra + size,
        )?;
        let mut head = slice(at, at + 30 + name_len + extra)?.to_vec();
        if is_picture(name) {
            zero(&mut head, 14..26);
            out.extend(head);
            out.extend(picture_mark(data));
        } else {
            out.extend(head);
            out.extend_from_slice(data);
        }
        at += 30 + name_len + extra + size;
    }
    // the central directory: each entry with its offset zeroed (it moves
    // with the pictures before it), a picture's CRC and sizes too
    while u32_at(at).ok() == Some(0x0201_4b50) {
        let (name_len, extra, comment) = (u16_at(at + 28)?, u16_at(at + 30)?, u16_at(at + 32)?);
        let len = 46 + name_len + extra + comment;
        let mut head = slice(at, at + len)?.to_vec();
        if is_picture(slice(at + 46, at + 46 + name_len)?) {
            zero(&mut head, 16..28);
        }
        zero(&mut head, 42..46);
        out.extend(head);
        at += len;
    }
    let mut end = slice(at, b.len())?.to_vec();
    if end.len() != 22 || !end.starts_with(&[0x50, 0x4b, 5, 6]) {
        return Err("the zip's end record is not where it should be".into());
    }
    zero(&mut end, 16..20);
    out.extend(end);
    Ok(out)
}

/// A file with its pictures' bytes set aside, by its kind.
fn masked(name: &str, b: &[u8]) -> Result<Vec<u8>, String> {
    let ext = name.rsplit('.').next().unwrap_or("");
    Ok(match ext {
        "docx" | "xlsx" => mask_zip(b)?,
        // the hex after the line \pict\pngblip\picw#\pich#\picwgoal#\pichgoal#
        "rtf" | "doc" => mask_text(b, b"\\pngblip", Some(b'\n'), b'}', unhex),
        "html" => mask_text(b, b"src=\"data:image/png;base64,", None, b'"', unbase64),
        "md" => mask_text(b, b"(data:image/png;base64,", None, b')', unbase64),
        "png" => picture_mark(b),
        _ => b.to_vec(),
    })
}

/// Every file StatCraft wrote for `graph.do` against RCraft's, pictures
/// set aside: their pixel sizes must agree, and each must be a whole PNG.
fn compare_pictures(folder: &str, work: &Path, at_least: usize, wrong: &mut Vec<String>) {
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
        let Ok(got) = std::fs::read(work.join(name)) else {
            wrong.push(format!("{name}: not written"));
            continue;
        };
        match (masked(name, &got), masked(name, &want)) {
            (Ok(g), Ok(w)) => {
                if contains(&g, b"<not a PNG>") {
                    wrong.push(format!("{name}: a picture is not a whole PNG"));
                }
                wrong.extend(difference(name, &g, &w));
            }
            (Err(why), _) => wrong.push(format!("{name}: {why}")),
            (_, Err(why)) => wrong.push(format!("{name} (StatCraft's): {why}")),
        }
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// The same check in R for the browser script: pictures set aside as above
/// (a zip's entries compared one by one, a picture by its size).
const WEBR_PICTURES: &str = r#"  png_size <- function(b) {
    sig <- as.raw(c(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a))
    if (length(b) < 36 || !identical(b[1:8], sig) || rawToChar(b[13:16]) != "IHDR" ||
        rawToChar(b[length(b) - 7:4]) != "IEND") return("<not a PNG>")
    n <- function(k) sum(as.integer(b[k + 0:3]) * 256^(3:0))
    sprintf("<PNG %.0fx%.0f>", n(17), n(21))
  }
  unb64 <- function(s) {
    v <- match(strsplit(gsub("[^A-Za-z0-9+/]", "", s), "")[[1]],
               strsplit("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/", "")[[1]]) - 1
    k <- length(v) %/% 4 * 4
    q <- matrix(v[seq_len(k)], nrow = 4)
    n <- q[1, ] * 262144 + q[2, ] * 4096 + q[3, ] * 64 + q[4, ]
    out <- as.vector(rbind(n %/% 65536, (n %/% 256) %% 256, n %% 256))
    r <- length(v) - k
    if (r > 1) {
      m <- sum(v[k + seq_len(r)] * c(262144, 4096, 64)[seq_len(r)])
      out <- c(out, (m %/% c(65536, 256)[seq_len(r - 1)]) %% 256)
    }
    as.raw(out)
  }
  unhex <- function(s) {
    h <- gsub("[^0-9a-f]", "", s)
    as.raw(strtoi(substring(h, seq(1, nchar(h) - 1, 2), seq(2, nchar(h), 2)), 16L))
  }
  mask <- function(text, pattern, decode) {
    m <- gregexpr(pattern, text, perl = TRUE)
    regmatches(text, m) <- list(vapply(regmatches(text, m)[[1]], function(x) png_size(decode(x)), ""))
    text
  }
  masked <- function(f, b) {
    ext <- tolower(sub(".*[.]", "", f))
    if (ext == "png") return(png_size(b))
    if (ext %in% c("docx", "xlsx")) {
      d <- tempfile(); dir.create(d); on.exit(unlink(d, recursive = TRUE))
      z <- file.path(d, "z.zip"); writeBin(b, z)
      names <- utils::unzip(z, list = TRUE)$Name
      utils::unzip(z, exdir = file.path(d, "x"))
      parts <- vapply(names, function(n) {
        p <- file.path(d, "x", n)
        x <- readBin(p, "raw", file.info(p)$size)
        if (grepl("^word/media/.*[.]png$", n)) png_size(x) else paste(as.character(x), collapse = "")
      }, "")
      return(paste(names, parts, sep = "=", collapse = "\n"))
    }
    text <- rawToChar(b)
    if (ext %in% c("rtf", "doc")) text <- mask(text, "\\\\pngblip[^\n]*\n\\K[0-9a-f\n]*(?=\\})", unhex)
    if (ext == "html") text <- mask(text, "(?<=src=\"data:image/png;base64,)[^\"]*", unb64)
    if (ext == "md") text <- mask(text, "(?<=[(]data:image/png;base64,)[^)]*", unb64)
    text
  }
  same <- function(f, got, want) {
    g <- masked(f, got)
    if (grepl("<not a PNG>", g, fixed = TRUE)) return("a picture is not a whole PNG")
    if (identical(g, masked(f, want))) NULL else "differs outside the pictures"
  }
"#;

#[test]
fn graphs_are_placed_and_sized_as_statcrafts() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("graph.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_asdoc/graph.do is missing");
    let (work, folder) = work_folder("graph");
    let mut wrong = Vec::new();
    let mut sent = String::new();
    match run_dofile(&mut e, &folder, &dofile, &mut sent) {
        Err(why) => wrong.push(format!("graph.do: {why}")),
        Ok(printed) => {
            // one line per asdoc line, `hide` too (asdoc's line is not hidden)
            let opened = printed
                .lines()
                .filter(|l| l.starts_with("Click to Open File:  "))
                .count();
            let lines = dofile.lines().filter(|l| l.contains("asdoc")).count();
            if opened != lines {
                wrong.push(format!(
                    "{opened} \"Click to Open File\" lines, {lines} expected:\n{printed}"
                ));
            }
            compare_pictures("graph", &work, 16, &mut wrong);
            webr_script_with("graph", &folder, &sent, WEBR_PICTURES, &mut wrong);
        }
    }
    // a size asdoc does not take: StatCraft's message and r(198), no file
    for (line, message) in [
        (
            "asdocx scatter y x, width(3) save(b1.docx)",
            "width() must be an integer between 8 and 16000",
        ),
        (
            "asdocx scatter y x, height(2.5) save(b2.docx)",
            "height() must be an integer between 8 and 16000",
        ),
    ] {
        let code = format!("clear\nset obs 3\ngen x = _n\ngen y = x^2\n{line}\n");
        match run_dofile(&mut e, &folder, &code, &mut String::new()) {
            Ok(printed) => wrong.push(format!("{line}: ran\n{printed}")),
            Err(why) => {
                if !why.contains(message) || !why.contains("r(198)") {
                    wrong.push(format!("{line}: {why}"));
                }
            }
        }
    }
    for f in ["b1.docx", "b2.docx"] {
        if work.join(f).exists() {
            wrong.push(format!("{f} was written"));
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn pictures_are_set_aside_only() {
    // a file differing inside its picture compares equal; outside, not
    let png = |w: u32, fill: u8| {
        let mut b = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13];
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&10u32.to_be_bytes());
        b.extend_from_slice(&[fill; 9]);
        b.extend_from_slice(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]);
        b
    };
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let rtf = |b: &[u8], tail: &str| {
        format!(
            "{{\\pict\\pngblip\\picw20\\pich10\n{}}}\\par}}{tail}",
            hex(b)
        )
        .into_bytes()
    };
    let a = masked("a.rtf", &rtf(&png(20, 1), "x")).unwrap_or_default();
    let b = masked("a.rtf", &rtf(&png(20, 7), "x")).unwrap_or_default();
    let c = masked("a.rtf", &rtf(&png(30, 1), "x")).unwrap_or_default();
    let d = masked("a.rtf", &rtf(&png(20, 1), "y")).unwrap_or_default();
    let goal = String::from_utf8(rtf(&png(20, 1), "x"))
        .unwrap_or_default()
        .replace("\\pich10", "\\pich11");
    let e = masked("a.rtf", goal.as_bytes()).unwrap_or_default();
    assert_eq!(a, b);
    assert_ne!(a, e);
    assert_ne!(a, c);
    assert_ne!(a, d);
    assert!(contains(&a, b"<PNG 20x10>"));
    assert_eq!(unbase64(b"TWFu"), b"Man");
    assert_eq!(unbase64(b"TWE="), b"Ma");
    assert_eq!(unbase64(b"TQ=="), b"M");
}
