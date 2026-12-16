//! `cargo xtask web` and `cargo xtask serve`: the browser edition's site
//! (P8.5.1), built and served on this machine.
//!
//! `web` builds `apps/web` for the browser, runs `wasm-bindgen` on it, and
//! puts webR's pinned release (`WEBR` in `ENVIRONMENT`), checked against its
//! SHA-256 and unmodified, in the site's `webr/` folder. The download is kept
//! in `target/webr/` and never committed. The site lands in `target/web/site/`.
//!
//! `serve` serves that folder on 127.0.0.1 with the two headers that make the
//! page cross-origin isolated, so webR uses its fast channel (and Stop can
//! interrupt R). Only for trying the site on this machine.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::{cargo, root, Result};

/// The browser target.
const TARGET: &str = "wasm32-unknown-unknown";

/// The page. Its one line of script is the loader `wasm-bindgen` makes; the
/// program starts itself from there (`apps/web/src/lib.rs`).
const INDEX_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>RCraft</title>
<style>html,body{margin:0;height:100%;overflow:hidden;background:#f4efe6}canvas{width:100%;height:100%;display:block}</style>
</head>
<body>
<canvas id="rcraft"></canvas>
<script type="module">import init from "./rcraft_web.js"; init();</script>
</body>
</html>
"#;

/// webR's pinned release: its address, SHA-256 and size.
struct Pin {
    url: String,
    sha256: String,
    bytes: u64,
}

/// Reads `WEBR=<url> sha256:<hex> <bytes>` from `ENVIRONMENT`.
fn pin() -> Result<Pin> {
    let path = root().join("ENVIRONMENT");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix("WEBR="))
        .ok_or("ENVIRONMENT has no WEBR= line")?;
    let mut parts = line.split_whitespace();
    let (Some(url), Some(sha), Some(bytes)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(format!(
            "ENVIRONMENT: WEBR={line}: expected <url> sha256:<hex> <bytes>"
        ));
    };
    Ok(Pin {
        url: url.to_string(),
        sha256: sha
            .strip_prefix("sha256:")
            .ok_or("ENVIRONMENT: WEBR's checksum must start with sha256:")?
            .to_string(),
        bytes: bytes
            .parse()
            .map_err(|_| format!("ENVIRONMENT: WEBR's size {bytes} is not a number"))?,
    })
}

fn sha256_of(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(buf.get(..n).unwrap_or_default());
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn run(program: &str, args: &[&str]) -> Result {
    println!("> {program} {}", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(root())
        .status()
        .map_err(|e| format!("could not run {program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} failed"))
    }
}

/// The pinned webR release, downloaded once into `target/webr/download/` and
/// checked against its SHA-256 every time.
fn webr_archive(pin: &Pin) -> Result<PathBuf> {
    let name = pin
        .url
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty())
        .ok_or("WEBR's address has no file name")?;
    let dir = target_dir().join("webr").join("download");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(name);
    if !file.is_file() {
        let out = file.to_string_lossy().into_owned();
        run(
            "curl",
            &["-fsSL", "--proto", "=https", "-o", &out, &pin.url],
        )?;
    }
    let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    let sha = sha256_of(&file)?;
    if size != pin.bytes || sha != pin.sha256 {
        let _ = std::fs::remove_file(&file);
        return Err(format!(
            "{} is {size} bytes with SHA-256 {sha}; ENVIRONMENT pins {} bytes and {}. \
             It was deleted; nothing was built.",
            file.display(),
            pin.bytes,
            pin.sha256
        ));
    }
    Ok(file)
}

fn copy_dir(from: &Path, to: &Path) -> Result {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let entries = std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let dest = to.join(entry.file_name());
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            copy_dir(&path, &dest)?;
        } else if kind.is_file() {
            std::fs::copy(&path, &dest).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Whether this toolchain can build for browsers
/// (`rustup target add wasm32-unknown-unknown`).
fn target_installed() -> bool {
    Command::new("rustc")
        .args(["--print", "target-libdir", "--target", TARGET])
        .current_dir(root())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .is_some_and(|dir| Path::new(dir.trim()).is_dir())
}

/// `cargo xtask web-clippy [--if-installed]`: clippy, warnings as errors, on
/// the browser edition and every workspace crate it uses, as built for
/// browsers, where some lints differ from desktop's (P8.5.2). Without the
/// wasm32 target it fails, or with `--if-installed` (`ci`) says it skipped.
pub fn clippy(args: &[String]) -> Result {
    if !target_installed() {
        if args.iter().any(|a| a == "--if-installed") {
            println!(
                "web-clippy: skipped, the {TARGET} target is not installed (the web CI job runs it)"
            );
            return Ok(());
        }
        return Err(format!(
            "the {TARGET} target is not installed: rustup target add {TARGET}"
        ));
    }
    cargo(&[
        "clippy",
        "-p",
        "rcraft-web",
        "--target",
        TARGET,
        "--",
        "-D",
        "warnings",
    ])
}

/// The most RCraft's program may weigh compressed (`plan/web-edition.md`,
/// section 2): 8 MB, measured as brotli at its best setting, which is how
/// the hosts the plan names send it.
const PROGRAM_LIMIT_BYTES: u64 = 8_000_000;

/// `cargo xtask web [--debug] [--program-only]`: builds the site into
/// `target/web/site/`, then checks the program's compressed size against
/// [`PROGRAM_LIMIT_BYTES`] (not for `--debug`). `--program-only` leaves
/// webR out (no download), for the CI job: the program and its size only.
pub fn build(args: &[String]) -> Result {
    let debug = args.iter().any(|a| a == "--debug");
    let program_only = args.iter().any(|a| a == "--program-only");
    let archive = if program_only {
        None
    } else {
        Some(webr_archive(&pin()?)?)
    };

    // the program every visitor downloads is built for size (Cargo.toml's
    // `web` profile, P8.5.2)
    let profile = if debug { "dev" } else { "web" };
    cargo(&[
        "build",
        "-p",
        "rcraft-web",
        "--target",
        TARGET,
        "--profile",
        profile,
    ])?;
    let out_dir = if debug { "debug" } else { "web" };
    let wasm = target_dir()
        .join(TARGET)
        .join(out_dir)
        .join("rcraft_web.wasm");

    let site = target_dir().join("web").join("site");
    if site.exists() {
        std::fs::remove_dir_all(&site).map_err(|e| format!("{}: {e}", site.display()))?;
    }
    std::fs::create_dir_all(&site).map_err(|e| format!("{}: {e}", site.display()))?;
    let site_text = site.to_string_lossy().into_owned();
    let wasm_text = wasm.to_string_lossy().into_owned();
    run(
        "wasm-bindgen",
        &[
            "--target",
            "web",
            "--no-typescript",
            "--out-dir",
            &site_text,
            &wasm_text,
        ],
    )?;

    if let Some(archive) = archive {
        // webR, unpacked as released into its own folder, then copied whole
        let unpacked = target_dir().join("webr").join("unpacked");
        if unpacked.exists() {
            std::fs::remove_dir_all(&unpacked)
                .map_err(|e| format!("{}: {e}", unpacked.display()))?;
        }
        std::fs::create_dir_all(&unpacked).map_err(|e| format!("{}: {e}", unpacked.display()))?;
        let archive_text = archive.to_string_lossy().into_owned();
        let unpacked_text = unpacked.to_string_lossy().into_owned();
        run("tar", &["-xzf", &archive_text, "-C", &unpacked_text])?;
        let top = std::fs::read_dir(&unpacked)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .find(|p| p.is_dir())
            .ok_or("the webR archive has no folder in it")?;
        copy_dir(&top, &site.join("webr"))?;
    }

    // the manual's pictures stay out of the program (the `lazy-pictures`
    // feature) and are fetched from here when a page shows one (P8.5.4c)
    copy_dir(
        &root().join("docs").join("manual").join("images"),
        &site.join("manual"),
    )?;

    // the PDF writer's fonts stay out of the program too (the `lazy-fonts`
    // feature) and are fetched from here when a PDF is asked for (P8.5.4d)
    let fonts = site.join("fonts");
    std::fs::create_dir_all(&fonts).map_err(|e| format!("{}: {e}", fonts.display()))?;
    for name in [
        "NotoSans-Regular.ttf",
        "NotoSans-Bold.ttf",
        "NotoSans-Italic.ttf",
        "NotoSansMono-Regular.ttf",
    ] {
        let from = root().join("assets").join("fonts").join("noto").join(name);
        std::fs::copy(&from, fonts.join(name)).map_err(|e| format!("{}: {e}", from.display()))?;
    }

    let index = site.join("index.html");
    std::fs::write(&index, INDEX_HTML).map_err(|e| format!("{}: {e}", index.display()))?;
    let program = site.join("rcraft_web_bg.wasm");
    let size = std::fs::metadata(&program).map(|m| m.len()).unwrap_or(0);
    println!(
        "web: the site is in {}{}; try it with cargo xtask serve",
        site.display(),
        if program_only { " (without webR)" } else { "" }
    );
    println!("web: RCraft's program is {} raw", mb(size));
    if debug {
        return Ok(());
    }
    let packed = brotli_size(&program)?;
    println!(
        "web: {} compressed (brotli); the limit is {}",
        mb(packed),
        mb(PROGRAM_LIMIT_BYTES)
    );
    if packed > PROGRAM_LIMIT_BYTES {
        return Err(format!(
            "RCraft's program is {} compressed, over the {} limit (plan/web-edition.md, section 2)",
            mb(packed),
            mb(PROGRAM_LIMIT_BYTES)
        ));
    }
    Ok(())
}

fn mb(bytes: u64) -> String {
    format!("{:.2} MB", bytes as f64 / 1e6)
}

/// The size of `file` compressed by the `brotli` program at its best
/// setting (on CI's Ubuntu runner it comes with the image).
fn brotli_size(file: &Path) -> Result<u64> {
    let out = Command::new("brotli")
        .args(["-q", "11", "-c"])
        .arg(file)
        .output()
        .map_err(|e| format!("could not run brotli, needed for the size check: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "brotli failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout.len() as u64)
}

/// `cargo xtask serve [port]`: serves `target/web/site/` on 127.0.0.1.
pub fn serve(args: &[String]) -> Result {
    let port: u16 = match args.first() {
        Some(p) => p.parse().map_err(|_| format!("{p} is not a port number"))?,
        None => 8080,
    };
    let site = target_dir().join("web").join("site");
    if !site.join("index.html").is_file() {
        return Err("there is no site yet: run cargo xtask web first".into());
    }
    let listener =
        TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("port {port}: {e}"))?;
    println!("serve: http://127.0.0.1:{port}/ (cross-origin isolated); Ctrl+C stops it");
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let site = site.clone();
        // one thread per connection, so a slow download does not hold others
        let _ = std::thread::Builder::new().spawn(move || {
            if let Err(e) = answer(stream, &site) {
                eprintln!("serve: {e}");
            }
        });
    }
    Ok(())
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "css" => "text/css; charset=utf-8",
        "json" | "metadata" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// A tag for the file's version (its size and time), so a repeat visit is
/// answered "not modified" as a real host does, and the browser's copy used.
fn etag(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let at = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(format!("\"{:x}-{:x}\"", meta.len(), at.as_nanos()))
}

/// Answers one GET (keep-alive, so the browser's many small requests reuse
/// the connection).
fn answer(stream: TcpStream, site: &Path) -> Result {
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut out = stream;
    loop {
        let mut request = String::new();
        if reader.read_line(&mut request).map_err(|e| e.to_string())? == 0 {
            return Ok(());
        }
        let mut seen_tag = None;
        loop {
            let mut line = String::new();
            let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
            if n == 0 || line == "\r\n" || line == "\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.trim().eq_ignore_ascii_case("if-none-match") {
                    seen_tag = Some(value.trim().to_string());
                }
            }
        }
        let target = request.split_whitespace().nth(1).unwrap_or("/");
        let target = target.split(['?', '#']).next().unwrap_or("/");
        let mut path = site.to_path_buf();
        let mut safe = true;
        for part in Path::new(target.trim_start_matches('/')).components() {
            match part {
                Component::Normal(p) => path.push(p),
                Component::CurDir => {}
                _ => safe = false,
            }
        }
        if path.is_dir() {
            path.push("index.html");
        }
        let tag = etag(&path).filter(|_| safe);
        let unchanged = tag.is_some() && tag == seen_tag;
        let (status, body, kind) = if unchanged {
            ("304 Not Modified", Vec::new(), content_type(&path))
        } else {
            match std::fs::read(&path) {
                Ok(body) if safe => ("200 OK", body, content_type(&path)),
                _ => (
                    "404 Not Found",
                    b"not found".to_vec(),
                    "text/plain; charset=utf-8",
                ),
            }
        };
        let tag_line = tag.map(|t| format!("ETag: {t}\r\n")).unwrap_or_default();
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{tag_line}\
             Cross-Origin-Opener-Policy: same-origin\r\n\
             Cross-Origin-Embedder-Policy: require-corp\r\n\
             Cross-Origin-Resource-Policy: same-origin\r\n\
             Cache-Control: no-cache\r\nConnection: keep-alive\r\n\r\n",
            body.len()
        );
        out.write_all(head.as_bytes())
            .and_then(|()| out.write_all(&body))
            .and_then(|()| out.flush())
            .map_err(|e| e.to_string())?;
    }
}

/// The build folder: `CARGO_TARGET_DIR` when set (inside the checkout, as
/// AGENTS.md asks, e.g. `target-msvc` for a second toolchain), else `target`.
fn target_dir() -> PathBuf {
    match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) if !dir.is_empty() => root().join(dir),
        _ => root().join("target"),
    }
}
