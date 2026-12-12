//! One small file per data format (P8.5.3 step 2), read with the very code
//! "Use my file" writes, against a real R. The text each read gives is kept in
//! `crates/rdata/fixtures/formats/expected.txt`; the browser edition's R
//! (webR) is checked against the same text with the script that
//! `webr_check_script` writes. Skipped with a note when R or readxl, haven or
//! arrow is missing.
//!
//! To write `expected.txt` again after changing the fixtures, run this test
//! with `RCRAFT_WRITE_EXPECTED=1`.

mod pinned;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rcraft_engine::Engine;
use rcraft_rcodegen::{
    package_check_code, ArrowFormat, ArrowImport, CsvImport, ExcelImport, HavenImport, HavenKind,
    Import, RObjectImport,
};
use rcraft_rhost::{find_installs, Env, SessionConfig};

const PACKAGES: &[&str] = &["readxl", "haven", "arrow"];

/// The fingerprint function, shared with the browser check.
const FINGERPRINT: &str = include_str!("../../rdata/fixtures/formats/fingerprint.R");

/// The fixtures, in the order `expected.txt` lists them.
const FILES: &[&str] = &[
    "people.csv",
    "people.tsv",
    "people.xlsx",
    "people.xls",
    "people.dta",
    "people.sav",
    "people.zsav",
    "people.xpt",
    "people.sas7bdat",
    "people.rds",
    "people.RData",
    "people.parquet",
    "people.feather",
];

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rdata/fixtures/formats")
}

/// The import "Use my file" makes for `file` in folder `dir` (an R path).
fn import_for(dir: &str, file: &str) -> Option<Import> {
    let path = format!("{dir}/{file}");
    let ending = file.rsplit('.').next()?.to_ascii_lowercase();
    Some(match ending.as_str() {
        "csv" | "tsv" => {
            let head = std::fs::read(fixtures().join(file)).ok()?;
            let sniffed = rcraft_rdata::sniff::sniff_bytes(&head, head.len() as u64).ok()?;
            Import::Csv(CsvImport::from_sniffed(&path, &sniffed))
        }
        "xlsx" | "xls" => Import::Excel(ExcelImport::new(&path)),
        "dta" => Import::Haven(HavenImport::new(&path, HavenKind::Stata)),
        "sav" | "zsav" => Import::Haven(HavenImport::new(&path, HavenKind::Spss)),
        "xpt" => Import::Haven(HavenImport::new(&path, HavenKind::SasTransport)),
        "sas7bdat" => Import::Haven(HavenImport::new(&path, HavenKind::Sas)),
        "rds" => Import::RObject(RObjectImport::new(&path, false)),
        "rdata" => Import::RObject(RObjectImport::new(&path, true)),
        "parquet" => Import::Arrow(ArrowImport::new(&path, ArrowFormat::Parquet)),
        "feather" => Import::Arrow(ArrowImport::new(&path, ArrowFormat::Feather)),
        _ => return None,
    })
}

/// R code that reads `file` as "Use my file" does and prints its fingerprint.
fn read_and_print(dir: &str, file: &str) -> Option<String> {
    let import = import_for(dir, file)?;
    // a saved workspace makes the objects it holds: the fixture holds `people`
    let name = import.result_name().unwrap_or("people").to_string();
    Some(format!(
        "local({{\n{FINGERPRINT}\n{code}\ncat(rcraft_fingerprint({name}))\n}})",
        code = import.code()
    ))
}

fn engine() -> Option<Engine> {
    let install = find_installs(&Env::from_process())
        .into_iter()
        .find(|i| i.is_supported());
    let Some(install) = install else {
        eprintln!("skipped: no supported R on this machine");
        return None;
    };
    let mut e = Engine::start(SessionConfig::new(install)).ok()?;
    pinned::record(&mut e, PACKAGES);
    for p in PACKAGES {
        let (_, answer) = ask(&mut e, &package_check_code(p));
        if answer.trim() != "yes" {
            eprintln!("skipped: the R package {p} is not installed");
            return None;
        }
    }
    Some(e)
}

fn ask(e: &mut Engine, code: &str) -> (bool, String) {
    let id = e.query(code);
    let limit = Instant::now() + Duration::from_secs(120);
    while e.is_working() || e.query_result(id).is_none() {
        e.poll(Duration::from_millis(20));
        assert!(Instant::now() < limit, "R did not answer");
    }
    e.query_result(id)
        .map(|r| (r.ok, r.text.clone()))
        .unwrap_or((false, String::new()))
}

/// Every fixture's fingerprint, as `expected.txt` holds them.
fn fingerprints(e: &mut Engine) -> String {
    let dir = fixtures().to_string_lossy().replace('\\', "/");
    let mut all = String::new();
    for file in FILES {
        let code = read_and_print(&dir, file).unwrap_or_default();
        assert!(!code.is_empty(), "no import for {file}");
        let (ok, text) = ask(e, &code);
        assert!(ok, "reading {file} failed: {text}");
        all.push_str(&format!("== {file}\n{}\n", text.trim_end()));
    }
    all
}

#[test]
fn every_format_fixture_reads_as_expected_text_says() {
    let Some(mut e) = engine() else { return };
    let got = fingerprints(&mut e);
    let expected_path = fixtures().join("expected.txt");
    if std::env::var_os("RCRAFT_WRITE_EXPECTED").is_some() {
        let written = std::fs::write(&expected_path, &got);
        assert!(written.is_ok(), "could not write {expected_path:?}");
        return;
    }
    let expected = std::fs::read_to_string(&expected_path).unwrap_or_default();
    // git may give the file Windows line endings
    assert_eq!(got, expected.replace("\r\n", "\n"));
}

/// The R script the browser check runs in webR: the same reading code, for
/// the fixtures copied to `/home/web_user/fixtures`, printing the same
/// fingerprints. Parquet is read with `nanoparquet` there (`arrow` is not
/// built for webR; the owner's decision of 2026-12-12); Feather stays a
/// desktop format. Run with `RCRAFT_WEBR_SCRIPT=<file>` to write it.
#[test]
fn webr_check_script() {
    let Some(out) = std::env::var_os("RCRAFT_WEBR_SCRIPT") else {
        return;
    };
    let dir = "/home/web_user/fixtures";
    let mut script = String::new();
    for file in FILES {
        if file.ends_with(".feather") {
            continue;
        }
        let code = read_and_print(dir, file).unwrap_or_default();
        assert!(!code.is_empty(), "no import for {file}");
        let code = code.replace(
            "as.data.frame(arrow::read_parquet(",
            "as.data.frame(nanoparquet::read_parquet(",
        );
        script.push_str(&format!("cat(\"== {file}\\n\")\n{code}\ncat(\"\\n\")\n"));
    }
    assert!(std::fs::write(out, script).is_ok());
}
