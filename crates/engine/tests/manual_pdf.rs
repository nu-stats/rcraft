//! RCraft's own PDF manuals (P2A.10): the RCraft manual saved as a PDF and
//! read back, and a package's reference manual made from a real R's help text
//! (skipped with a note when no R is found).

use std::time::{Duration, Instant};

use rcraft_engine::manual;
use rcraft_engine::manual_index;
use rcraft_engine::manual_pdf::{dialogs_for, file_name, package_manual, rcraft_manual};
use rcraft_engine::manual_ref::VOLUMES;
use rcraft_engine::Engine;
use rcraft_rcodegen::package_manual::{code, parse, Answer};
use rcraft_report::pdf::{inspect, Face};
use rcraft_rhost::{find_installs, Env, SessionConfig};

#[test]
fn the_rcraft_manual_saves_as_pdf() {
    let written = rcraft_manual().unwrap();
    let path = std::env::temp_dir().join(format!(
        "rcraft-manual-test-{}-{}",
        std::process::id(),
        file_name(None)
    ));
    std::fs::write(&path, &written.bytes).unwrap();
    // RCRAFT_PDF_OUT (a folder) keeps a copy, for looking it through by eye
    if let Ok(dir) = std::env::var("RCRAFT_PDF_OUT") {
        let _ = std::fs::write(
            std::path::Path::new(&dir).join(file_name(None)),
            &written.bytes,
        );
    }
    let bytes = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(bytes, written.bytes);

    // the PDF parses: every object at its offset, the page tree whole
    let pdf = inspect(&bytes).unwrap();
    assert_eq!(pdf.pages, written.pages);

    // every font is embedded, whole, and is one of RCraft's four faces
    assert!(!pdf.fonts.is_empty());
    for f in &pdf.fonts {
        assert_eq!(f.subtype, "Type0", "{}", f.name);
        assert!(f.embedded, "{} is not embedded", f.name);
        let face = Face::ALL.into_iter().find(|x| x.name() == f.name).unwrap();
        assert!(f.file == face.file(), "{} is not the whole file", f.name);
    }
    // the code blocks are in the mono font
    assert!(pdf.fonts.iter().any(|f| f.name == "NotoSansMono-Regular"));

    // the contents: each volume, in order, then the index; under each volume
    // its chapters or entries, each from a new page
    let tops: Vec<_> = written.contents.iter().filter(|e| e.level == 1).collect();
    assert_eq!(tops.len(), VOLUMES.len() + 1, "{tops:?}");
    for (entry, v) in tops.iter().zip(VOLUMES) {
        assert_eq!(entry.text, v.label());
    }
    assert_eq!(tops.last().unwrap().text, "Index");
    let chapters: Vec<&str> = written
        .contents
        .iter()
        .filter(|e| e.level == 2)
        .map(|e| e.text.as_str())
        .collect();
    assert_eq!(chapters.first().copied(), Some("Getting started"));
    assert!(chapters.contains(&"About this manual"));
    for p in manual::PAGES.iter().skip(1) {
        assert!(
            chapters.contains(&p.title),
            "{} is not in the contents",
            p.title
        );
    }
    let first_body = tops[0].page;
    assert!(
        first_body >= 3,
        "a title page and a contents page come first"
    );
    let pages: Vec<usize> = tops.iter().map(|e| e.page).collect();
    assert!(pages.windows(2).all(|w| w[0] < w[1]), "{pages:?}");
    // an entry for every dialog and Stata command: hundreds of pages
    assert!(
        written.pages >= chapters.len() + 3 && written.pages <= 2000,
        "{} pages",
        written.pages
    );
    // each contents entry is on the page it says
    for e in &written.contents {
        let text = &pdf.text[e.page - 1];
        let start: String = e.text.chars().take(20).collect();
        assert!(text.contains(&start), "{} not on page {}", e.text, e.page);
    }
    // the contents page lists them, with their numbers
    let contents = &pdf.text[1];
    assert!(contents.starts_with("Contents"), "{contents}");
    let getting_started = written
        .contents
        .iter()
        .find(|e| e.text == "Getting started")
        .unwrap();
    assert!(contents.lines().any(|l| l.starts_with("Getting started")
        && l.trim_end().ends_with(&getting_started.page.to_string())));

    // the index has the bold names, each with a page, and every term carries
    // its volume's code, as Stata's combined index does
    let terms: Vec<&str> = written.index.iter().map(|e| e.term.as_str()).collect();
    for t in ["Run", "Use my file", "Command window"] {
        assert!(terms.contains(&t), "{t} not in the index: {terms:?}");
    }
    assert!(written.index.iter().all(|e| !e.pages.is_empty()
        && e.pages
            .iter()
            .all(|&n| n >= first_body && n <= written.pages)));
    assert!(written
        .index
        .iter()
        .all(|e| VOLUMES.iter().any(|v| v.code == e.tag)));
    let tags: std::collections::BTreeSet<&str> =
        written.index.iter().map(|e| e.tag.as_str()).collect();
    assert!(tags.len() == VOLUMES.len(), "{tags:?}");
    // each index entry's page holds the term: its last word, as a term that
    // breaks across pages is indexed where it ends
    for e in &written.index {
        // (a sign the font has no glyph for, as ▶, is not read back)
        let last = e
            .term
            .split_whitespace()
            .rfind(|w| w.chars().any(char::is_alphanumeric))
            .unwrap_or_default()
            .trim_matches(|c: char| !c.is_alphanumeric());
        assert!(
            e.pages.iter().any(|&n| pdf.text[n - 1].contains(last)),
            "{} [{}] is on none of {:?}",
            e.term,
            e.tag,
            e.pages
        );
    }
    // the Help window's index has the same terms, each in the same volume
    let in_pdf: std::collections::BTreeSet<(String, String)> = written
        .index
        .iter()
        .filter(|e| !e.term.contains(['[', ']']))
        .map(|e| (e.term.clone(), e.tag.clone()))
        .collect();
    let in_help: std::collections::BTreeSet<(String, String)> = manual_index::entries()
        .iter()
        .map(|e| (e.term.clone(), e.volume.to_string()))
        .collect();
    assert_eq!(
        in_pdf.symmetric_difference(&in_help).collect::<Vec<_>>(),
        Vec::<&(String, String)>::new()
    );
    // the pictures are in it, and bookmarks for each page
    assert_eq!(
        bytes
            .windows(15)
            .filter(|w| w == b"/Subtype /Image")
            .count(),
        manual::PICTURES.len()
    );
    assert!(pdf.outline.iter().any(|t| t == "Getting started"));
    // and a second save is the same file
    assert_eq!(rcraft_manual().unwrap().bytes, written.bytes);
}

#[test]
fn each_function_names_the_dialogs_that_write_it() {
    let lm = dialogs_for("stats", &["lm".to_string()]);
    assert!(lm.iter().any(|d| d.contains("Linear")), "{lm:?}");
    // a bare call is only taken as stats' when the dialog does not load a package
    assert!(dialogs_for("madeup", &["lm".to_string()]).is_empty());
    assert!(dialogs_for("stats", &["no_such_function".to_string()]).is_empty());
}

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

fn ask(e: &mut Engine, code: &str) -> String {
    let id = e.query(code);
    let limit = Instant::now() + Duration::from_secs(240);
    loop {
        e.poll(Duration::from_millis(50));
        if !e.is_working() {
            break;
        }
        assert!(Instant::now() < limit, "the engine did not settle");
    }
    match e.query_result(id) {
        Some(r) => {
            assert!(r.ok, "R said: {}", r.text);
            r.text.clone()
        }
        None => String::new(),
    }
}

#[test]
fn a_package_manual_comes_from_r_help() {
    let Some(mut e) = engine() else { return };
    let answer = ask(&mut e, &code("splines"));
    let Some(Answer::Found(m)) = parse(&answer) else {
        panic!("not read: {answer:.400}");
    };
    assert_eq!(m.package, "splines");
    assert!(m.r_version.starts_with("R version "), "{}", m.r_version);
    assert!(!m.version.is_empty());
    assert_eq!(m.topics[0].name, "splines-package");
    let bs = m.topics.iter().find(|t| t.name == "bs").unwrap();
    assert!(
        bs.text.contains("Usage:") && bs.text.contains("bs(x, df = NULL"),
        "{}",
        bs.text
    );
    let written = package_manual(&m).unwrap();
    if let Ok(dir) = std::env::var("RCRAFT_PDF_OUT") {
        let _ = std::fs::write(
            std::path::Path::new(&dir).join(file_name(Some("splines"))),
            &written.bytes,
        );
        let stats = ask(&mut e, &code("stats"));
        if let Some(Answer::Found(s)) = parse(&stats) {
            if let Ok(w) = package_manual(&s) {
                let _ = std::fs::write(
                    std::path::Path::new(&dir).join(file_name(Some("stats"))),
                    &w.bytes,
                );
            }
        }
    }
    let pdf = inspect(&written.bytes).unwrap();
    assert!(pdf.fonts.iter().all(|f| f.embedded));
    assert!(pdf.text[0].contains(&m.r_version) && pdf.text[0].contains("RCraft "));
    assert!(written.contents.iter().any(|c| c.text == "bs"));
    assert!(written.index.iter().any(|e| e.term == "bs"));
    // a name that is no installed package is said so, and never sent as code
    assert_eq!(
        parse(&ask(&mut e, &code("noSuchPackageHere"))),
        Some(Answer::NotInstalled)
    );
}
