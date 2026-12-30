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
  files <- sort(list.files(want_dir))
  if (length(files) == 0L) cat("not written: no expected files in", want_dir, "
")
  for (f in files) {{
    want <- bytes(file.path(want_dir, f))
    if (!file.exists(f)) {{ cat("not written", f, "
"); next }}
    got <- bytes(f)
    if (identical(got, want)) {{ cat("same", f, "
"); next }}
    n <- min(length(got), length(want))
    at <- which(got[seq_len(n)] != want[seq_len(n)])[1L]
    if (is.na(at)) at <- n + 1L
    cat("differs ", f, ": ", length(got), " bytes, StatCraft's ", length(want),
        "; first difference at byte ", at - 1L, "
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
