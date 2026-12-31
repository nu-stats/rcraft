//! P2C.12x (batch D): the files `putdocx`, `putpdf`, `dyntext`, `dyndoc` and
//! `markdown` write, read back. The corpus files `stata_corpus/putdocx.do` and
//! `stata_corpus/dyndoc.do` compare the messages and return codes with Stata
//! 19's; this test runs the same do-files in a folder of their own (without
//! their `erase` lines) and compares the files they write with the ones Stata 19
//! wrote for them:
//!
//! - Word and PDF: what the files hold, as `stata_putdoc/dump.R` reads it
//!   (paragraph styles and alignment, runs with their bold, italic, underline and
//!   line break, tables with the text, spans and alignment of each cell, the text
//!   of each PDF page), against `stata_putdoc/*.txt`: the structure, the numbers
//!   as written, and any other text only as its length and a checksum, so that
//!   no text Stata wrote is kept (`AGENTS.md`, section 1). Made from made-up data.
//! - Text and HTML: the files exactly, by their MD5 digests (Stata's files are
//!   not kept). The text is compared without carriage returns: Stata 19 on
//!   Windows ends the lines a `dd_do` command printed with one, which RCraft
//!   writes on Windows only (Stata on Linux and macOS was not observed).
//!
//! Skipped with a note without a supported R or the zip package.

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
    let mut e = Engine::start(SessionConfig::new(install)).ok()?;
    let (have, _) = run(
        &mut e,
        "stopifnot(requireNamespace(\"dplyr\", quietly = TRUE), requireNamespace(\"haven\", quietly = TRUE), \
         requireNamespace(\"zip\", quietly = TRUE))",
    );
    if have != Outcome::Ok {
        eprintln!("skipped: this test needs dplyr, haven and zip");
        return None;
    }
    Some(e)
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

/// Runs a do-file line by line in R, as the do-file window does.
fn run_dofile(e: &mut Engine, folder: &str, text: &str) -> Result<(), String> {
    let (o, t) = run(e, &format!("setwd(\"{folder}\")"));
    if o != Outcome::Ok {
        return Err(t);
    }
    let opts = Options {
        name: "putdoc".into(),
        folder: folder.to_string(),
        ..Options::default()
    };
    let mut r = Run::new(text, &Disk, opts);
    let mut sent = BTreeSet::new();
    let mut handled = 0;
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
            Event::Done => return Ok(()),
        }
    }
}

fn here(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(name)
}

fn trimmed(text: &str) -> Vec<String> {
    text.lines().map(|l| l.trim_end().to_string()).collect()
}

#[test]
fn the_files_hold_what_statas_hold() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("stata_corpus/putdocx.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_corpus/putdocx.do is missing");
    // the files stay for reading back
    let text: String = dofile
        .lines()
        .filter(|l| !l.starts_with("erase "))
        .map(|l| format!("{l}\n"))
        .collect();
    let work = std::env::temp_dir().join(format!("rcraft-putdoc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    assert!(std::fs::create_dir_all(&work).is_ok());
    let folder = work.display().to_string().replace('\\', "/");
    let ran = run_dofile(&mut e, &folder, &text);
    let dump = std::fs::read_to_string(here("stata_putdoc/dump.R")).unwrap_or_default();
    let mut wrong = Vec::new();
    if let Err(why) = ran {
        wrong.push(format!("putdocx.do: {why}"));
    } else {
        for (file, reader, expected) in [
            ("pdx_a.docx", "stata_dump_docx", "pdx_a.txt"),
            ("pdx_b.docx", "stata_dump_docx", "pdx_b.txt"),
            ("pdf_a.pdf", "stata_dump_pdf", "pdf_a.txt"),
        ] {
            let want = std::fs::read_to_string(here(&format!("stata_putdoc/{expected}")))
                .unwrap_or_default();
            let (o, got) = run(
                &mut e,
                &format!("{dump}\ncat({reader}(\"{folder}/{file}\"), \"\\n\", sep = \"\")"),
            );
            if o != Outcome::Ok {
                wrong.push(format!("{file}: could not be read back: {got}"));
                continue;
            }
            let (got, want) = (trimmed(&got), trimmed(&want));
            for (i, w) in want.iter().enumerate() {
                if got.get(i) != Some(w) {
                    wrong.push(format!(
                        "{file} line {}: RCraft's {:?}, Stata's {w:?}",
                        i + 1,
                        got.get(i)
                    ));
                    break;
                }
            }
            if got.len() != want.len() {
                wrong.push(format!(
                    "{file}: {} lines, Stata's {}; RCraft's end: {:?}",
                    got.len(),
                    want.len(),
                    got.get(want.len().saturating_sub(2)..)
                ));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// MD5 digests of the files Stata 19 wrote for `stata_corpus/dyndoc.do`
/// (2026-11-18), the text file without its carriage returns.
const DYNDOC_DIGESTS: &[(&str, &str)] = &[
    ("ddx_out.txt", "7631a0bf16a06f976fa0c3176cbf3d16"),
    ("ddx_out.html", "92d6ae3216c3209ccb5ae7d224255429"),
    ("ddx_md.html", "ada4c6a0d26df5224a43bf4363899998"),
];

#[test]
fn the_text_and_html_files_are_statas() {
    let Some(mut e) = engine() else { return };
    let dofile = std::fs::read_to_string(here("stata_corpus/dyndoc.do")).unwrap_or_default();
    assert!(!dofile.is_empty(), "stata_corpus/dyndoc.do is missing");
    let text: String = dofile
        .lines()
        .filter(|l| !l.starts_with("erase "))
        .map(|l| format!("{l}\n"))
        .collect();
    let work = std::env::temp_dir().join(format!("rcraft-dyndoc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    assert!(std::fs::create_dir_all(&work).is_ok());
    let folder = work.display().to_string().replace('\\', "/");
    let mut wrong = Vec::new();
    match run_dofile(&mut e, &folder, &text) {
        Err(why) => wrong.push(format!("dyndoc.do: {why}")),
        Ok(()) => {
            for (file, want) in DYNDOC_DIGESTS {
                let (o, got) = run(
                    &mut e,
                    &format!(
                        "local({{ p <- \"{folder}/{file}\"; b <- readBin(p, \"raw\", file.info(p)$size); \
                         b <- b[b != as.raw(13)]; t <- tempfile(); writeBin(b, t); \
                         cat(unname(tools::md5sum(t)), \"\\n\", sep = \"\"); unlink(t) }})"
                    ),
                );
                let got = got.trim();
                if o != Outcome::Ok || got != *want {
                    wrong.push(format!(
                        "{file}: RCraft's file has the digest {got}, Stata's {want}"
                    ));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// P2C.17i: `putdocx image` puts each picture at Stata's size, to the EMU
/// (StatCraft's probe 1350, `plan/stata/putdocx.md`): pixels at 96 to the
/// inch cut down to the 6.5-inch text width, `width()`/`height()` in inches,
/// `pt` and `cm` (5cm is 141.7 points), the other side keeping the shape;
/// `linebreak(#)`, `link`; and Stata's messages for what it refuses.
#[test]
fn putdocx_image_sizes_are_statas() {
    let Some(mut e) = engine() else { return };
    let work = std::env::temp_dir().join(format!("rcraft-putdoc-image-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    assert!(std::fs::create_dir_all(&work).is_ok());
    let folder = work.display().to_string().replace('\\', "/");
    let mut wrong = Vec::new();
    // the pictures, drawn by R: 600 by 360 and 900 by 300 PNGs, a 300 by
    // 200 JPEG, and a file that is no picture
    let (o, t) = run(
        &mut e,
        &format!(
            "local({{ setwd(\"{folder}\"); for (p in list(c(\"a.png\", 600, 360), c(\"b.png\", 900, 300))) {{ \
             grDevices::png(p[1], width = as.numeric(p[2]), height = as.numeric(p[3])); graphics::plot.new(); grDevices::dev.off() }}; \
             grDevices::jpeg(\"c.jpg\", width = 300, height = 200); graphics::plot.new(); grDevices::dev.off(); \
             writeLines(\"no picture\", \"notes.txt\") }})"
        ),
    );
    assert_eq!(o, Outcome::Ok, "{t}");
    let dofile = "putdocx clear
putdocx begin
putdocx paragraph
putdocx text (\"Before\")
putdocx image a.png
putdocx image b.png, linebreak(2)
putdocx paragraph
putdocx image a.png, width(2)
putdocx image a.png, height(144pt)
putdocx image a.png, width(5cm)
putdocx image a.png, width(1in) height(0.5)
putdocx image c.jpg
putdocx image a.png, link
putdocx save img.docx, replace
";
    if let Err(why) = run_dofile(&mut e, &folder, dofile) {
        wrong.push(format!("image do-file: {why}"));
    } else {
        let (o, parts) = run(
            &mut e,
            &format!(
                "local({{ d <- tempfile(); utils::unzip(\"{folder}/img.docx\", exdir = d); \
                 for (f in c(\"[Content_Types].xml\", \"word/_rels/document.xml.rels\", \"word/document.xml\")) \
                 cat(f, \": \", readLines(file.path(d, f), warn = FALSE), \"\\n\", sep = \"\"); \
                 cat(\"media: \", sort(list.files(file.path(d, \"word\", \"media\"))), \"\\n\"); unlink(d, recursive = TRUE) }})"
            ),
        );
        if o != Outcome::Ok {
            wrong.push(format!("img.docx could not be read back: {parts}"));
        }
        let extents: Vec<&str> = parts
            .split("<wp:extent ")
            .skip(1)
            .filter_map(|p| p.split("/>").next())
            .collect();
        let want = [
            "cx=\"5715000\" cy=\"3429000\"",
            "cx=\"5943600\" cy=\"1981200\"",
            "cx=\"1828800\" cy=\"1097280\"",
            "cx=\"3048000\" cy=\"1828800\"",
            "cx=\"1799590\" cy=\"1079754\"",
            "cx=\"914400\" cy=\"457200\"",
            "cx=\"2857500\" cy=\"1905000\"",
            "cx=\"5715000\" cy=\"3429000\"",
        ];
        if extents != want {
            wrong.push(format!("sizes {extents:?}, Stata's {want:?}"));
        }
        for needle in [
            "<w:br w:type=\"textWrapping\"/><w:br w:type=\"textWrapping\"/></w:r>",
            "<Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/>",
            "Target=\"media/image7.jpeg\"",
            "<a:blip r:link=\"rIdImg8\"/>",
            "TargetMode=\"External\"",
            "xmlns:wp=",
            "media:  image1.png image2.png image3.png image4.png image5.png image6.png image7.jpeg \n",
        ] {
            if !parts.contains(needle) {
                wrong.push(format!("img.docx lacks {needle:?}:\n{parts}"));
            }
        }
    }
    // Stata's messages, in its order of checks
    for (lines, message) in [
        ("putdocx image a.png", "document not created"),
        ("putdocx begin\nputdocx image a.png", "no active paragraph"),
        (
            "putdocx begin\nputdocx paragraph\nputdocx image zz.png",
            "file zz.png not found (Stata: r(601))",
        ),
        (
            "putdocx begin\nputdocx paragraph\nputdocx image notes.txt",
            "failed to add image (Stata: r(198))",
        ),
        (
            "putdocx begin\nputdocx paragraph\nputdocx image a.png, width(2xy)",
            "option width() specified incorrectly (Stata: r(198))",
        ),
        (
            "putdocx begin\nputdocx paragraph\nputdocx image a.png, height(-1)",
            "option height() specified incorrectly (Stata: r(198))",
        ),
        (
            "putdocx begin\nputdocx paragraph\nputdocx image a.png, foo",
            "option foo not allowed (Stata: r(198))",
        ),
    ] {
        match run_dofile(&mut e, &folder, &format!("putdocx clear\n{lines}\n")) {
            Ok(()) => wrong.push(format!("{lines}: ran")),
            Err(why) => {
                if !why.contains(message) {
                    wrong.push(format!("{lines}: {why}"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What a .docx holds, for the checks below: its content types, its
/// relationships, its document and the media parts it has; and "broken" for
/// a picture whose relationship or part is missing.
const READ_DOCX: &str = r#"stata_test_docx <- function(path) {
  d <- tempfile(); utils::unzip(path, exdir = d)
  rd <- function(f) paste(readLines(file.path(d, f), warn = FALSE), collapse = "")
  doc <- rd("word/document.xml"); rels <- rd("word/_rels/document.xml.rels")
  for (id in regmatches(doc, gregexpr("(?<=r:embed=\")[^\"]+", doc, perl = TRUE))[[1]]) {
    t <- regmatches(rels, regexpr(paste0("Id=\"", id, "\"[^>]*Target=\"[^\"]+"), rels))
    part <- sub(".*Target=\"", "", t)
    if (!length(t) || !file.exists(file.path(d, "word", part))) cat("broken ", id, "\n")
  }
  cat("types: ", rd("[Content_Types].xml"), "\n", "document: ", doc, "\n", sep = "")
  cat("media: ", sort(list.files(file.path(d, "word", "media"))), "\n")
  unlink(d, recursive = TRUE)
}"#;

/// The pictures of a run, made here (no R device needed): a 120 by 80 GIF, a
/// 400 by 300 BMP, a 400 by 300 TIFF and the header of a metafile of 384 by
/// 288 pixels, as R's `win.metafile()` wrote one of 4 by 3 inches on the
/// machine Stata 19 read it on (frame 8907 by 6699 hundredths of a
/// millimeter, a device of 3440 by 1440 pixels and 798 by 335 millimeters).
const MAKE_PICTURES: &str = r#"local({
  le <- function(x, n) as.raw((x %/% 256^(0:(n - 1))) %% 256)
  gif <- c(charToRaw("GIF89a"), le(120, 2), le(80, 2), as.raw(c(0, 0, 0, 0x2c)), le(0, 4), le(120, 2), le(80, 2),
           as.raw(c(0, 2, 2, 0x4c, 0x01, 0, 0x3b)))
  writeBin(gif, "d.gif")
  bmp <- c(charToRaw("BM"), le(54 + 1200 * 300, 4), le(0, 4), le(54, 4), le(40, 4), le(400, 4), le(300, 4), le(1, 2), le(24, 2),
           le(0, 4), le(1200 * 300, 4), le(2835, 4), le(2835, 4), le(0, 4), le(0, 4), raw(1200 * 300))
  writeBin(bmp, "e.bmp")
  tag <- function(t, v) c(le(t, 2), le(3, 2), le(1, 4), le(v, 2), le(0, 2))
  tif <- c(as.raw(c(0x49, 0x49, 0x2a, 0)), le(8, 4), le(3, 2), tag(256, 400), tag(257, 300), tag(258, 8), le(0, 4))
  writeBin(tif, "f.tif")
  emf <- c(le(1, 4), le(88, 4), le(0, 16), le(0, 4), le(0, 4), le(8907, 4), le(6699, 4), charToRaw(" EMF"), le(65536, 4),
           le(88, 4), le(1, 4), le(0, 2), le(0, 2), le(0, 4), le(0, 4), le(0, 4), le(3440, 4), le(1440, 4), le(798, 4), le(335, 4))
  writeBin(emf, "g.emf")
  grDevices::png("a.png", width = 600, height = 360); graphics::plot.new(); grDevices::dev.off()
  grDevices::jpeg("c.jpg", width = 300, height = 200); graphics::plot.new(); grDevices::dev.off()
})"#;

fn extents(parts: &str) -> Vec<&str> {
    parts
        .split("<wp:extent ")
        .skip(1)
        .filter_map(|p| p.split("/>").next())
        .collect()
}

#[test]
fn putdocx_image_formats_and_append_are_statas() {
    let Some(mut e) = engine() else { return };
    let work = std::env::temp_dir().join(format!("rcraft-putdoc-formats-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    assert!(std::fs::create_dir_all(&work).is_ok());
    let folder = work.display().to_string().replace('\\', "/");
    let mut wrong = Vec::new();
    let (o, t) = run(
        &mut e,
        &format!("setwd(\"{folder}\")\n{MAKE_PICTURES}\n{READ_DOCX}"),
    );
    assert_eq!(o, Outcome::Ok, "{t}");
    // the sizes and the docx parts Stata 19 gave the same pictures
    // (2026-12-31); its media part names are not followed
    let cases: [(&str, &str, &[&str], &[&str]); 4] = [
        (
            "putdocx clear
putdocx begin
putdocx paragraph
putdocx image d.gif
putdocx image e.bmp
putdocx image f.tif
putdocx image g.emf
putdocx image d.gif, width(2)
putdocx save p1.docx, replace
",
            "p1",
            &[
                "cx=\"1143000\" cy=\"762000\"",
                "cx=\"3810000\" cy=\"2857500\"",
                "cx=\"3810000\" cy=\"2857500\"",
                "cx=\"3657600\" cy=\"2743200\"",
                "cx=\"1828800\" cy=\"1219200\"",
            ],
            &[
                "ContentType=\"image/gif\"",
                "ContentType=\"image/bmp\"",
                "ContentType=\"image/tiff\"",
                "<Default Extension=\"emf\" ContentType=\"image/x-emf\"/>",
            ],
        ),
        (
            "putdocx clear
putdocx begin
putdocx paragraph
putdocx text (\"first\")
putdocx image a.png
putdocx save p2.docx, replace
putdocx begin
putdocx paragraph
putdocx text (\"second\")
putdocx image c.jpg
putdocx image a.png
putdocx save p2.docx, append
",
            "p2",
            &[
                "cx=\"5715000\" cy=\"3429000\"",
                "cx=\"2857500\" cy=\"1905000\"",
                "cx=\"5715000\" cy=\"3429000\"",
            ],
            &[
                ">first<",
                ">second<",
                "ContentType=\"image/jpeg\"",
                "<wp:docPr id=\"3\"",
            ],
        ),
        (
            "putdocx clear
putdocx begin
putdocx paragraph
putdocx text (\"plain\")
putdocx save p3.docx, replace
putdocx begin
putdocx paragraph
putdocx image d.gif
putdocx save p3.docx, append
",
            "p3",
            &["cx=\"1143000\" cy=\"762000\""],
            &[">plain<", "xmlns:pic=", "ContentType=\"image/gif\""],
        ),
        (
            "putdocx clear
putdocx begin
putdocx paragraph
putdocx image e.bmp
putdocx save p4.docx, replace
putdocx begin
putdocx paragraph
putdocx text (\"text only\")
putdocx save p4.docx, append
",
            "p4",
            &["cx=\"3810000\" cy=\"2857500\""],
            &[">text only<", "ContentType=\"image/bmp\""],
        ),
    ];
    for (dofile, name, want, needles) in cases {
        if let Err(why) = run_dofile(&mut e, &folder, dofile) {
            wrong.push(format!("{name}: {why}"));
            continue;
        }
        let (o, parts) = run(
            &mut e,
            &format!("stata_test_docx(\"{folder}/{name}.docx\")"),
        );
        if o != Outcome::Ok || parts.contains("broken ") {
            wrong.push(format!("{name}.docx did not read back whole: {parts}"));
        }
        if extents(&parts) != want {
            wrong.push(format!(
                "{name} sizes {:?}, Stata's {want:?}",
                extents(&parts)
            ));
        }
        for needle in needles {
            if !parts.contains(needle) {
                wrong.push(format!("{name}.docx lacks {needle:?}:\n{parts}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Where a PDF RCraft wrote has its pictures: for each page, each picture's
/// width, height and lower-left corner (points from the page's lower left),
/// from the content stream the pictures were added in; and where the text
/// "After" starts.
const READ_PDF_PICTURES: &str = r#"stata_test_pdf <- function(path) {
  b <- readBin(path, "raw", file.info(path)$size)
  txt <- iconv(rawToChar(replace(b, b == as.raw(0), as.raw(1))), "latin1", "ASCII", sub = "?")
  one <- function(pat) { m <- regmatches(txt, gregexpr(pat, txt, perl = TRUE))[[1]]; if (length(m)) m[length(m)] else "" }
  kids <- regmatches(one("(?<=/Kids \\[)[^\\]]*"), gregexpr("[0-9]+(?= 0 R)", one("(?<=/Kids \\[)[^\\]]*"), perl = TRUE))[[1]]
  for (i in seq_along(kids)) {
    pd <- one(paste0("(?s)(?<![0-9])", kids[i], " 0 obj\\s*<<.*?>>"))
    extra <- sub("^.*/Contents \\[[0-9]+ 0 R ([0-9]+) 0 R\\].*$", "\\1", pd)
    s <- if (grepl("^[0-9]+$", extra)) one(paste0("(?s)(?<![0-9])", extra, " 0 obj\\s*<<[^>]*>>\\s*stream\\n.*?endstream")) else ""
    cm <- regmatches(s, gregexpr("[-0-9. ]+(?= cm /RcIm)", s, perl = TRUE))[[1]]
    cat("page ", i, ":", sep = "")
    for (z in cm) { v <- as.numeric(strsplit(trimws(z), " +")[[1]]); cat(sprintf(" %.3f %.3f %.3f %.3f;", v[1], v[4], v[5], v[6])) }
    cat("\n")
  }
  at <- one("[-0-9. ]+(?= Tm \\(After\\) Tj)")
  if (nzchar(at)) cat("After at", sprintf("%.3f", as.numeric(strsplit(trimws(at), " +")[[1]])[5]), "\n")
  cat("images", length(gregexpr("/Subtype /Image", txt, fixed = TRUE)[[1]]), "soft masks", lengths(regmatches(txt, gregexpr("/SMask [0-9]+ 0 R", txt))), "\n")
}"#;

/// A 4 by 5 RGBA PNG made here, `t.png`, its rows filtered by each of the
/// five PNG filters in turn; and `stata_test_alpha()`, which reads the colors
/// and the soft mask of the first masked image of a PDF back and compares them
/// with its pixels.
const ALPHA_PNG: &str = r#"local({
  w <- 4; h <- 5; bpp <- 4
  px <- matrix((seq_len(w * h * 4) * 37 + 11) %% 256, nrow = h, byrow = TRUE)
  prev <- integer(w * bpp); rows <- list()
  for (r in seq_len(h)) {
    cur <- px[r, ]; f <- r - 1; out <- integer(w * bpp)
    for (i in seq_along(cur)) {
      a <- if (i > bpp) cur[i - bpp] else 0; b <- prev[i]; c <- if (i > bpp) prev[i - bpp] else 0
      pr <- switch(f + 1, 0, a, b, (a + b) %/% 2, { p <- a + b - c; pa <- abs(p - a); pb <- abs(p - b); pc <- abs(p - c)
        if (pa <= pb && pa <= pc) a else if (pb <= pc) b else c })
      out[i] <- (cur[i] - pr) %% 256
    }
    rows[[r]] <- c(f, out); prev <- cur
  }
  be32 <- function(x) as.raw((x %/% 256^(3:0)) %% 256)
  chunk <- function(type, data) c(be32(length(data)), charToRaw(type), data, raw(4))
  png <- c(as.raw(c(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a)),
           chunk("IHDR", c(be32(w), be32(h), as.raw(c(8, 6, 0, 0, 0)))),
           chunk("IDAT", memCompress(as.raw(unlist(rows)), "gzip")), chunk("IEND", raw(0)))
  writeBin(png, "t.png")
  all <- as.integer(as.vector(t(px)))
  stata_test_px <<- list(colors = all[seq_along(all) %% 4 != 0], alpha = all[seq_along(all) %% 4 == 0])
})
stata_test_alpha <- function(path) {
  b <- readBin(path, "raw", file.info(path)$size)
  txt <- iconv(rawToChar(replace(b, b == as.raw(0), as.raw(1))), "latin1", "ASCII", sub = "?")
  data <- function(num) {
    m <- regexpr(paste0("(?s)(?<![0-9])", num, " 0 obj\\s*<<[^>]*/Length ([0-9]+) >>\\s*stream\\n"), txt, perl = TRUE)
    len <- as.numeric(sub(".*/Length ([0-9]+) >>.*", "\\1", regmatches(txt, m)))
    as.integer(memDecompress(b[m + attr(m, "match.length") + seq_len(len) - 1], "gzip"))
  }
  head <- regmatches(txt, regexpr("(?s)[0-9]+ 0 obj\\s*<< /Type /XObject /Subtype /Image [^>]*/SMask [0-9]+ 0 R", txt, perl = TRUE))
  cat("colors ", if (identical(data(sub(" .*", "", head)), stata_test_px$colors)) "same" else "differ",
      ", alpha ", if (identical(data(sub(".*/SMask ([0-9]+) 0 R$", "\\1", head)), stata_test_px$alpha)) "same" else "differ", "\n", sep = "")
}"#;

/// Each picture of a page as `w h x y`, read from what `READ_PDF_PICTURES`
/// printed.
fn pdf_places(text: &str) -> Vec<(usize, Vec<f64>)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("page ") else {
            continue;
        };
        let Some((page, pics)) = rest.split_once(':') else {
            continue;
        };
        let page = page.trim().parse::<usize>().unwrap_or(0);
        for pic in pics.split(';') {
            let v: Vec<f64> = pic
                .split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect();
            if v.len() == 4 {
                out.push((page, v));
            }
        }
    }
    out
}

#[test]
fn putpdf_image_is_placed_as_statas() {
    let Some(mut e) = engine() else { return };
    let work = std::env::temp_dir().join(format!("rcraft-putpdf-image-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    assert!(std::fs::create_dir_all(&work).is_ok());
    let folder = work.display().to_string().replace('\\', "/");
    let mut wrong = Vec::new();
    let (o, t) = run(
        &mut e,
        &format!(
            "setwd(\"{folder}\")\n{MAKE_PICTURES}\nlocal({{ grDevices::png(\"b.png\", width = 900, height = 300); graphics::plot.new(); grDevices::dev.off() }})\n{READ_PDF_PICTURES}"
        ),
    );
    assert_eq!(o, Outcome::Ok, "{t}");
    // Stata 19's places (2026-12-31, RCraft's own probe, pictures R drew):
    // page, width, height, x, y. A place below a line of text may be off by
    // RCraft's taller text line (15.09 points; Stata's was 14.716 there).
    type Place = (usize, f64, f64, f64, f64, f64);
    let cases: [(&str, &str, &[Place], &str); 2] = [
        (
            "putpdf clear
putpdf begin
putpdf paragraph
putpdf text (\"A\")
putpdf image c.jpg
putpdf image c.jpg, height(1)
putpdf image c.jpg, width(1) height(1)
putpdf image a.png, width(10)
putpdf image c.jpg, width(144pt)
putpdf image c.jpg, linebreak
putpdf text (\"B\")
putpdf paragraph
putpdf image c.jpg, height(2cm)
putpdf paragraph, halign(center)
putpdf image c.jpg
putpdf save q2.pdf, replace
",
            "q2",
            &[
                (1, 300.0, 200.0, 43.337, 556.0, 0.01),
                (1, 300.0, 72.0, 36.0, 482.0, 0.01),
                (1, 72.0, 72.0, 336.0, 482.0, 0.01),
                (1, 540.0, 324.0, 36.0, 156.0, 0.01),
                (2, 144.0, 96.0, 36.0, 556.0, 0.01),
                (2, 300.0, 200.0, 180.0, 556.0, 0.01),
                (2, 300.0, 56.693, 36.0, 474.591, 0.4),
                (2, 300.0, 200.0, 156.0, 264.591, 0.4),
            ],
            "",
        ),
        (
            "putpdf clear
putpdf begin
putpdf paragraph
putpdf text (\"Before\")
putpdf image a.png
putpdf image c.jpg, width(2)
putpdf image a.png, height(1)
putpdf image a.png
putpdf image a.png, linebreak(2)
putpdf image a.png, width(5cm)
putpdf text (\"After\")
putpdf image b.png
putpdf save q1.pdf, replace
",
            "q1",
            &[
                (1, 540.0, 324.0, 36.0, 417.284, 0.4),
                (1, 144.0, 96.0, 36.0, 319.284, 0.4),
                (1, 540.0, 72.0, 36.0, 245.284, 0.4),
                (2, 540.0, 324.0, 36.0, 432.0, 0.01),
                (2, 540.0, 324.0, 36.0, 106.0, 0.01),
                (3, 141.732, 85.039, 36.0, 670.961, 0.01),
                (3, 540.0, 180.0, 36.0, 488.961, 0.01),
            ],
            "After at 177.73",
        ),
    ];
    for (dofile, name, want, needle) in cases {
        if let Err(why) = run_dofile(&mut e, &folder, dofile) {
            wrong.push(format!("{name}: {why}"));
            continue;
        }
        let (o, text) = run(&mut e, &format!("stata_test_pdf(\"{folder}/{name}.pdf\")"));
        if o != Outcome::Ok {
            wrong.push(format!("{name}.pdf could not be read back: {text}"));
        }
        let got = pdf_places(&text);
        let same = got.len() == want.len()
            && got
                .iter()
                .zip(want.iter())
                .all(|((page, v), (wp, w, h, x, y, tol))| {
                    page == wp
                        && [*w, *h, *x, *y]
                            .iter()
                            .zip(v.iter())
                            .all(|(a, b)| (a - b).abs() <= *tol)
                });
        if !same {
            wrong.push(format!("{name}: places {got:?}, Stata's {want:?}\n{text}"));
        }
        if !text.contains(needle) {
            wrong.push(format!("{name}: no {needle:?} in\n{text}"));
        }
    }
    // a PNG with an alpha channel (4 by 5 pixels, each row filtered its own
    // way: none, sub, up, average, Paeth) goes in as its colors and a soft
    // mask, which read back as the pixels
    let (o, t) = run(&mut e, ALPHA_PNG);
    assert_eq!(o, Outcome::Ok, "{t}");
    let dofile = "putpdf clear\nputpdf begin\nputpdf paragraph\nputpdf image t.png\nputpdf save t.pdf, replace\n";
    match run_dofile(&mut e, &folder, dofile) {
        Err(why) => wrong.push(format!("alpha PNG: {why}")),
        Ok(()) => {
            let (_, text) = run(
                &mut e,
                &format!(
                    "stata_test_pdf(\"{folder}/t.pdf\"); stata_test_alpha(\"{folder}/t.pdf\")"
                ),
            );
            if !text.contains("images 2 soft masks 1")
                || !text.contains("colors same, alpha same")
                || pdf_places(&text).len() != 1
            {
                wrong.push(format!("alpha PNG: {text}"));
            }
        }
    }
    // Stata's messages
    for (lines, message) in [
        ("putpdf image a.png", "document not opened (Stata: r(198))"),
        ("putpdf begin\nputpdf image a.png", "no active paragraph"),
        (
            "putpdf begin\nputpdf paragraph\nputpdf image d.gif",
            "failed to add image (Stata: r(198))",
        ),
        (
            "putpdf begin\nputpdf paragraph\nputpdf image e.bmp",
            "failed to add image (Stata: r(198))",
        ),
        (
            "putpdf begin\nputpdf paragraph\nputpdf image zz.png",
            "file zz.png not found (Stata: r(601))",
        ),
        (
            "putpdf begin\nputpdf paragraph\nputpdf image a.png, width(2xy)",
            "option width() specified incorrectly (Stata: r(198))",
        ),
        (
            "putpdf begin\nputpdf paragraph\nputpdf image a.png, link",
            "option link not allowed (Stata: r(198))",
        ),
        (
            "putpdf begin\nputpdf paragraph\nputpdf image a.png, halign(center)",
            "option halign(center) not allowed (Stata: r(198))",
        ),
    ] {
        match run_dofile(&mut e, &folder, &format!("putpdf clear\n{lines}\n")) {
            Ok(()) => wrong.push(format!("{lines}: ran")),
            Err(why) => {
                if !why.contains(message) {
                    wrong.push(format!("{lines}: {why}"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
