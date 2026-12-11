#![cfg_attr(target_arch = "wasm32", allow(unused_imports))]
//! P1.2: a portable R, downloaded on first run when no R is found.
//!
//! The R version and, for each system, the file to fetch with its SHA-256
//! and size are pinned in `ENVIRONMENT` (one `PORTABLE_R_<SYSTEM>=` line
//! each), which is built into RCraft. Nothing here runs on its own: the app
//! shows [`Offer`] (the version, the size and R's licence) and calls
//! [`download`] and [`install`] only after the user's yes.
//!
//! - **Windows:** CRAN's `R-<ver>-win.exe`, run silently into RCraft's folder,
//!   for this user only, with no shortcuts and no file associations.
//! - **macOS:** CRAN's `.pkg` for the machine's architecture, expanded without
//!   admin rights (`pkgutil --expand-full`); the R home inside it is moved into
//!   RCraft's folder.
//! - **Linux:** Posit's prebuilt R for the distribution, unpacked with `tar`.
//!   A distribution with no build is told so and pointed to its own R.
//!
//! The SHA-256 is checked before anything runs; a mismatch deletes the file
//! and says so. The installed R lives in [`portable_root`]`/<version>` (`<app
//! data>/R`; on macOS `~/Library/RCraft/R`, which has no space), where
//! [`crate::find_installs`] looks. R stays a separate program run as a child
//! process (AGENTS.md section 1); nothing of it is linked into RCraft.
//!
//! On macOS and Linux R's start-up script names the folder R was built for.
//! [`install`] rewrites those paths in the script to the new folder and
//! leaves a one-line [`MARKER`] file naming the R home, which the finder and
//! the session pass to `Rscript` as `RHOME`.

use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::find::{Env, Platform, RVersion};
use crate::library::app_data_dir;

/// The pins, built in from the repository's `ENVIRONMENT` file.
pub const ENVIRONMENT: &str = include_str!("../../../ENVIRONMENT");

/// The file next to a portable R's `bin` folder that names its R home
/// (relative to that file's folder).
pub const MARKER: &str = "rcraft-portable.txt";

/// The folder inside RCraft's own folder that holds portable R versions.
const PORTABLE_FOLDER: &str = "R";

/// Bytes read per step between progress reports.
const CHUNK: usize = 256 * 1024;

/// No pinned R is larger than this; a pin claiming more is not believed.
const MAX_PIN_BYTES: u64 = 1 << 30;

/// How long an installer or unpacker may run.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// At most this much of R's start-up script is read.
const MAX_SCRIPT_BYTES: u64 = 1 << 20;

/// Folders looked through for the R home inside an unpacked archive.
const MAX_SEARCH_DIRS: usize = 2_000;

/// What R's licence is, in our words, with where its full text is published.
/// R itself installs the full texts (`COPYING` and `share/licenses`).
pub const LICENCE: &str = "R is free software from the R Foundation, licensed under the GNU \
General Public License, version 2 or version 3 (GPL-2 | GPL-3). You may use it for any purpose, \
study and change it, and share copies, under the terms of those licences. R comes with \
absolutely no warranty. RCraft is a separate program: it starts R as its own process and is not \
made or endorsed by the R Foundation. The full licence texts: https://www.r-project.org/Licenses/ \
(and, once installed, the COPYING file in R's folder).";

/// Where R's licence texts are published.
pub const LICENCE_URL: &str = "https://www.r-project.org/Licenses/";

/// Which build of R a machine needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Windows,
    MacArm64,
    MacX86_64,
    /// Posit's name for the distribution, for example `ubuntu-2404`.
    Linux(String),
}

impl Target {
    /// The `PORTABLE_R_<KEY>` name in `ENVIRONMENT`.
    pub fn key(&self) -> String {
        match self {
            Target::Windows => "WINDOWS".into(),
            Target::MacArm64 => "MACOS_ARM64".into(),
            Target::MacX86_64 => "MACOS_X86_64".into(),
            Target::Linux(distro) => format!(
                "LINUX_{}",
                distro.to_ascii_uppercase().replace(['-', '.'], "_")
            ),
        }
    }

    fn platform(&self) -> Platform {
        match self {
            Target::Windows => Platform::Windows,
            Target::MacArm64 | Target::MacX86_64 => Platform::MacOs,
            Target::Linux(_) => Platform::Linux,
        }
    }
}

/// One pinned download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    pub target: Target,
    pub version: RVersion,
    pub url: String,
    /// Lower-case hex, 64 characters.
    pub sha256: String,
    pub bytes: u64,
}

impl Pin {
    /// The file name at the end of the URL.
    pub fn file_name(&self) -> String {
        let name = self.url.rsplit('/').next().unwrap_or("");
        let clean: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .collect();
        if clean.is_empty() || clean.starts_with('.') {
            "R-download".into()
        } else {
            clean
        }
    }

    /// The host the file comes from, for the offer.
    pub fn host(&self) -> &str {
        let rest = self
            .url
            .split_once("://")
            .map_or(self.url.as_str(), |p| p.1);
        rest.split('/').next().unwrap_or(rest)
    }
}

/// What the first-run offer shows before anything is fetched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub pin: Pin,
    pub licence: &'static str,
}

impl Offer {
    /// The size for people: `84 MB`.
    pub fn size_text(&self) -> String {
        format!("{} MB", self.pin.bytes.div_ceil(1 << 20))
    }
}

/// Why a portable R could not be fetched or installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortableError {
    /// No pinned build for this machine; the text says what to do instead.
    NoBuild(String),
    /// `ENVIRONMENT` has no usable pin (a broken build of RCraft).
    BadPin(String),
    Fetch(String),
    /// The file's SHA-256 is not the pinned one; the file has been deleted.
    Checksum {
        file: String,
        expected: String,
        found: String,
    },
    Size(String),
    Cancelled,
    Io(String),
    Install(String),
}

impl fmt::Display for PortableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PortableError::NoBuild(why) => write!(f, "{why}"),
            PortableError::BadPin(why) => write!(f, "RCraft's R download pin is unusable: {why}"),
            PortableError::Fetch(why) => write!(f, "The download failed: {why}"),
            PortableError::Checksum {
                file,
                expected,
                found,
            } => write!(
                f,
                "The downloaded file {file} is not the pinned R: its SHA-256 is {found}, not \
                 {expected}. It has been deleted and nothing was run. Try again later, or \
                 install R yourself from https://cran.r-project.org/."
            ),
            PortableError::Size(why) => write!(f, "The download is not the pinned size: {why}"),
            PortableError::Cancelled => write!(f, "The download was cancelled."),
            PortableError::Io(why) => write!(f, "Could not write the download: {why}"),
            PortableError::Install(why) => write!(f, "R could not be installed: {why}"),
        }
    }
}

impl std::error::Error for PortableError {}

/// Whether to keep going, answered by a progress callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Continue,
    Cancel,
}

/// The pinned R version (`R_VERSION=` in `ENVIRONMENT`).
pub fn pinned_version() -> Option<RVersion> {
    value_of(ENVIRONMENT, "R_VERSION").and_then(RVersion::parse)
}

fn value_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (k, v) = line.trim().split_once('=')?;
        (k.trim() == key).then_some(v.trim())
    })
}

/// Reads the pin for `target` from an `ENVIRONMENT` text: a line
/// `PORTABLE_R_<KEY>=<https url> sha256:<64 hex> <bytes>`.
pub fn pin_from(text: &str, target: &Target) -> Result<Pin, PortableError> {
    let version = value_of(text, "R_VERSION")
        .and_then(RVersion::parse)
        .ok_or_else(|| PortableError::BadPin("no R_VERSION line".into()))?;
    let key = format!("PORTABLE_R_{}", target.key());
    let Some(line) = value_of(text, &key) else {
        return Err(no_build(target));
    };
    let mut parts = line.split_whitespace();
    let url = parts.next().unwrap_or("").to_string();
    let sha = parts
        .next()
        .and_then(|s| s.strip_prefix("sha256:"))
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes: u64 = parts.next().and_then(|b| b.parse().ok()).unwrap_or(0);
    if !url.starts_with("https://") {
        return Err(PortableError::BadPin(format!(
            "{key}: the URL must be https"
        )));
    }
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(PortableError::BadPin(format!(
            "{key}: the SHA-256 must be 64 hex digits"
        )));
    }
    if bytes == 0 || bytes > MAX_PIN_BYTES {
        return Err(PortableError::BadPin(format!("{key}: the size is missing")));
    }
    Ok(Pin {
        target: target.clone(),
        version,
        url,
        sha256: sha,
        bytes,
    })
}

fn no_build(target: &Target) -> PortableError {
    match target {
        Target::Linux(distro) => PortableError::NoBuild(format!(
            "RCraft has no portable R for this Linux ({distro}). Install R from your \
             distribution (for example `sudo apt install r-base` or `sudo dnf install R`), \
             then restart RCraft."
        )),
        _ => PortableError::NoBuild(
            "RCraft has no portable R for this system. Install R from \
             https://cran.r-project.org/, then restart RCraft."
                .into(),
        ),
    }
}

/// Posit's distribution name from the text of `/etc/os-release`.
pub fn linux_distro(os_release: &str) -> Option<String> {
    let field = |name: &str| {
        value_of(os_release, name).map(|v| v.trim_matches(|c| c == '"' || c == '\'').to_string())
    };
    let id = field("ID")?.to_ascii_lowercase();
    let version = field("VERSION_ID").unwrap_or_default();
    let major = version.split('.').next().unwrap_or("").to_string();
    match id.as_str() {
        "ubuntu" => Some(format!("ubuntu-{}", version.replace('.', ""))),
        "debian" => Some(format!("debian-{major}")),
        "rhel" | "rocky" | "almalinux" | "centos" => Some(format!("rhel-{major}")),
        "opensuse-leap" => Some(format!("opensuse-{}", version.replace('.', ""))),
        _ => None,
    }
    .filter(|d| !d.ends_with('-'))
}

/// The build this machine needs.
pub fn this_target() -> Result<Target, PortableError> {
    match Platform::current() {
        Platform::Windows if cfg!(target_arch = "x86_64") || cfg!(target_arch = "aarch64") => {
            // CRAN's installer is x86_64; Windows on Arm runs it emulated.
            Ok(Target::Windows)
        }
        Platform::MacOs if cfg!(target_arch = "aarch64") => Ok(Target::MacArm64),
        Platform::MacOs if cfg!(target_arch = "x86_64") => Ok(Target::MacX86_64),
        Platform::Linux if cfg!(target_arch = "x86_64") => {
            let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
            match linux_distro(&text) {
                Some(d) => Ok(Target::Linux(d)),
                None => Err(no_build(&Target::Linux("unknown distribution".into()))),
            }
        }
        _ => Err(PortableError::NoBuild(
            "RCraft has no portable R for this kind of processor. Install R from \
             https://cran.r-project.org/, then restart RCraft."
                .into(),
        )),
    }
}

/// What to offer on this machine, or why nothing can be offered.
pub fn offer() -> Result<Offer, PortableError> {
    let pin = pin_from(ENVIRONMENT, &this_target()?)?;
    Ok(Offer {
        pin,
        licence: LICENCE,
    })
}

/// The folder that holds portable R versions (it may not exist yet).
///
/// On macOS that is `~/Library/RCraft/R`, not inside `Application Support`:
/// R's start-up script and the makefiles that build packages from source
/// do not allow a space in R's home.
pub fn portable_root(env: &Env) -> Option<PathBuf> {
    match env.platform.unwrap_or_else(Platform::current) {
        Platform::MacOs => env
            .home
            .as_ref()
            .map(|h| h.join("Library").join("RCraft").join(PORTABLE_FOLDER)),
        _ => app_data_dir(env).map(|d| d.join(PORTABLE_FOLDER)),
    }
}

/// The R home a portable install's `Rscript` needs as `RHOME`, read from the
/// [`MARKER`] file two folders up from it; `None` for every other R.
pub fn r_home_for(rscript: &Path) -> Option<PathBuf> {
    let base = rscript.parent()?.parent()?;
    let file = std::fs::File::open(base.join(MARKER)).ok()?;
    let mut text = String::new();
    file.take(4096).read_to_string(&mut text).ok()?;
    let rel = text.lines().next()?.trim();
    if rel.is_empty() || Path::new(rel).is_absolute() || rel.split(['/', '\\']).any(|p| p == "..") {
        return None;
    }
    let home = base.join(rel);
    home.is_dir().then_some(home)
}

/// Lower-case hex of a digest.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The SHA-256 of a file, read in chunks.
pub fn sha256_of(file: &Path) -> Result<String, PortableError> {
    let mut f = std::fs::File::open(file)
        .map_err(|e| PortableError::Io(format!("{}: {e}", file.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| PortableError::Io(format!("{}: {e}", file.display())))?;
        if n == 0 {
            break;
        }
        hasher.update(buf.get(..n).unwrap_or(&[]));
    }
    Ok(hex(&hasher.finalize()))
}

/// Checks `file` against the pinned SHA-256. On a mismatch the file is
/// deleted and the error says so; nothing is ever run from it.
pub fn verify(file: &Path, expected: &str) -> Result<(), PortableError> {
    let found = match sha256_of(file) {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_file(file);
            return Err(e);
        }
    };
    if found.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        let _ = std::fs::remove_file(file);
        Err(PortableError::Checksum {
            file: file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            expected: expected.to_ascii_lowercase(),
            found,
        })
    }
}

/// Downloads the pinned file into `dir` and checks it. Returns the file's
/// path. Progress is reported as (bytes so far, total); answering
/// [`Control::Cancel`] stops and removes the partial file.
pub fn download(
    pin: &Pin,
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64) -> Control,
) -> Result<PathBuf, PortableError> {
    download_with(pin, dir, true, progress)
}

/// [`download`], with plain HTTP allowed when `https_only` is false (tests
/// against a local server only).
fn download_with(
    pin: &Pin,
    dir: &Path,
    https_only: bool,
    progress: &mut dyn FnMut(u64, u64) -> Control,
) -> Result<PathBuf, PortableError> {
    std::fs::create_dir_all(dir)
        .map_err(|e| PortableError::Io(format!("{}: {e}", dir.display())))?;
    let file = dir.join(pin.file_name());
    let part = dir.join(format!("{}.part", pin.file_name()));
    let result = fetch_to(pin, &part, https_only, progress);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    let _ = std::fs::remove_file(&file);
    if let Err(e) = std::fs::rename(&part, &file) {
        let _ = std::fs::remove_file(&part);
        return Err(PortableError::Io(format!("{}: {e}", file.display())));
    }
    verify(&file, &pin.sha256)?;
    Ok(file)
}

/// A browser does not download R: webR brings its own (P8.5.1).
#[cfg(target_arch = "wasm32")]
fn fetch_to(
    pin: &Pin,
    _part: &Path,
    _https_only: bool,
    _progress: &mut dyn FnMut(u64, u64) -> Control,
) -> Result<(), PortableError> {
    Err(PortableError::Fetch(format!(
        "{}: R is not downloaded in a browser",
        pin.url
    )))
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_to(
    pin: &Pin,
    part: &Path,
    https_only: bool,
    progress: &mut dyn FnMut(u64, u64) -> Control,
) -> Result<(), PortableError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(https_only)
        .max_redirects(5)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(60 * 60)))
        .user_agent(format!(
            "RCraft/{} (portable R; +https://github.com/nu-stats/rcraft)",
            rcraft_core::version()
        ))
        .build()
        .into();
    let mut response = agent.get(&pin.url).call().map_err(|e| match e {
        ureq::Error::StatusCode(code) => {
            PortableError::Fetch(format!("{}: the server answered {code}", pin.url))
        }
        other => PortableError::Fetch(format!("{}: {other}", pin.url)),
    })?;
    if let Some(total) = response.body().content_length() {
        if total != pin.bytes {
            return Err(PortableError::Size(format!(
                "{} is {total} bytes, the pin says {}",
                pin.url, pin.bytes
            )));
        }
    }
    if progress(0, pin.bytes) == Control::Cancel {
        return Err(PortableError::Cancelled);
    }
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(pin.bytes.saturating_add(1))
        .reader();
    let mut out = std::fs::File::create(part)
        .map_err(|e| PortableError::Io(format!("{}: {e}", part.display())))?;
    let mut buf = vec![0u8; CHUNK];
    let mut done: u64 = 0;
    loop {
        let n = reader.read(&mut buf).map_err(|e| {
            PortableError::Fetch(format!("{}: the download broke off ({e})", pin.url))
        })?;
        if n == 0 {
            break;
        }
        done = done.saturating_add(n as u64);
        if done > pin.bytes {
            return Err(PortableError::Size(format!(
                "{} is larger than the pinned {} bytes",
                pin.url, pin.bytes
            )));
        }
        out.write_all(buf.get(..n).unwrap_or(&[]))
            .map_err(|e| PortableError::Io(format!("{}: {e}", part.display())))?;
        if progress(done, pin.bytes) == Control::Cancel {
            return Err(PortableError::Cancelled);
        }
    }
    out.flush()
        .map_err(|e| PortableError::Io(format!("{}: {e}", part.display())))?;
    if done != pin.bytes {
        return Err(PortableError::Size(format!(
            "{}: the download stopped at {done} of {} bytes",
            pin.url, pin.bytes
        )));
    }
    Ok(())
}

/// The folder a pinned version goes into: `<app data>/R/<version>`.
pub fn install_dir(env: &Env, version: RVersion) -> Option<PathBuf> {
    portable_root(env).map(|r| r.join(version.to_string()))
}

fn rscript_in(dir: &Path, platform: Platform) -> PathBuf {
    dir.join("bin").join(match platform {
        Platform::Windows => "Rscript.exe",
        _ => "Rscript",
    })
}

/// Installs a checked download into `install_dir(env, pin.version)` and
/// returns the new `Rscript`. The file is checked again first, so a file that
/// changed on disk since it was downloaded is refused. When that version is
/// already there, nothing is done.
pub fn install(pin: &Pin, file: &Path, env: &Env) -> Result<PathBuf, PortableError> {
    let dest = install_dir(env, pin.version)
        .ok_or_else(|| PortableError::Install("RCraft's folder is not known here".into()))?;
    let platform = pin.target.platform();
    let rscript = rscript_in(&dest, platform);
    if rscript.is_file() {
        return Ok(rscript);
    }
    verify(file, &pin.sha256)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| PortableError::Io(format!("{}: {e}", parent.display())))?;
    }
    match platform {
        Platform::Windows => install_windows(file, &dest)?,
        Platform::MacOs => install_macos(file, &dest)?,
        Platform::Linux => install_linux(file, &dest, &pin.target)?,
    }
    if rscript.is_file() {
        Ok(rscript)
    } else {
        Err(PortableError::Install(format!(
            "the installer finished, but {} is missing",
            rscript.display()
        )))
    }
}

/// Runs `command` to the end with a time limit; its output is kept short.
fn run(mut command: Command, what: &str) -> Result<(), PortableError> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| PortableError::Install(format!("{what} did not start: {e}")))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() >= INSTALL_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(PortableError::Install(format!("{what} took too long")));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => return Err(PortableError::Install(format!("{what}: {e}"))),
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|e| PortableError::Install(format!("{what}: {e}")))?;
    if output.status.success() {
        return Ok(());
    }
    let mut said = String::from_utf8_lossy(&output.stderr).into_owned();
    if said.len() > 600 {
        let mut end = 600;
        while end > 0 && !said.is_char_boundary(end) {
            end -= 1;
        }
        said.truncate(end);
    }
    Err(PortableError::Install(format!(
        "{what} stopped ({}){}{}",
        output.status,
        if said.trim().is_empty() { "" } else { ": " },
        said.trim()
    )))
}

fn write_marker(base: &Path, rel_home: &str) -> Result<(), PortableError> {
    std::fs::write(base.join(MARKER), format!("{rel_home}\n"))
        .map_err(|e| PortableError::Io(format!("{}: {e}", base.display())))
}

/// CRAN's Inno Setup installer, silent, for this user only, with no start-menu
/// entries, desktop icon, file associations or registry version record.
fn install_windows(file: &Path, dest: &Path) -> Result<(), PortableError> {
    let mut command = Command::new(file);
    command.args([
        "/VERYSILENT",
        "/SUPPRESSMSGBOXES",
        "/NORESTART",
        "/SP-",
        "/CURRENTUSER",
        "/NOICONS",
    ]);
    windows_args(&mut command, dest);
    run(command, "R's installer")?;
    write_marker(dest, ".")
}

#[cfg(windows)]
fn windows_args(command: &mut Command, dest: &Path) {
    use std::os::windows::process::CommandExt;
    // Inno Setup reads `/DIR="..."` itself; std's quoting would wrap the
    // whole argument instead.
    command.raw_arg("/TASKS=\"\"");
    command.raw_arg(format!("/DIR=\"{}\"", dest.display()));
}

#[cfg(not(windows))]
fn windows_args(command: &mut Command, dest: &Path) {
    command.arg("/TASKS=");
    command.arg(format!("/DIR={}", dest.display()));
}

/// A fresh, empty work folder next to `dest`.
fn work_dir(dest: &Path, what: &str) -> Result<PathBuf, PortableError> {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let work = dest.with_file_name(format!(".{name}-{what}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)
        .map_err(|e| PortableError::Io(format!("{}: {e}", work.display())))?;
    Ok(work)
}

/// The first folder under `root` (breadth first, at most
/// [`MAX_SEARCH_DIRS`] looked at) for which `is_home` holds.
fn find_dir(root: &Path, is_home: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let mut queue = std::collections::VecDeque::from([root.to_path_buf()]);
    let mut seen = 0usize;
    while let Some(dir) = queue.pop_front() {
        seen += 1;
        if seen > MAX_SEARCH_DIRS {
            return None;
        }
        if is_home(&dir) {
            return Some(dir);
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut subs: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect();
        subs.sort();
        queue.extend(subs);
    }
    None
}

/// `pkgutil --expand-full` (no admin rights needed), then the framework's R
/// home is moved to `dest`.
fn install_macos(file: &Path, dest: &Path) -> Result<(), PortableError> {
    let work = work_dir(dest, "expand")?;
    let expanded = work.join("pkg");
    let mut command = Command::new("/usr/sbin/pkgutil");
    command.arg("--expand-full").arg(file).arg(&expanded);
    let result = run(command, "pkgutil").and_then(|()| {
        let home = find_dir(&expanded, &|d| {
            d.file_name().is_some_and(|n| n == "Resources")
                && d.join("bin").join("Rscript").is_file()
                && d.join("bin").join("R").is_file()
        })
        .ok_or_else(|| PortableError::Install("no R inside the package".into()))?;
        std::fs::rename(&home, dest)
            .map_err(|e| PortableError::Io(format!("{}: {e}", dest.display())))?;
        relocate(dest, dest)?;
        write_marker(dest, ".")
    });
    let _ = std::fs::remove_dir_all(&work);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(dest);
    }
    result
}

/// `tar -xzf` into a work folder, then the R prefix (the folder holding
/// `bin/Rscript` and `lib/R`) is moved to `dest`.
fn install_linux(file: &Path, dest: &Path, target: &Target) -> Result<(), PortableError> {
    let work = work_dir(dest, "unpack")?;
    let mut command = Command::new("tar");
    command.arg("-xzf").arg(file).arg("-C").arg(&work);
    let result = run(command, "tar").and_then(|()| {
        let prefix = find_dir(&work, &|d| {
            d.join("bin").join("Rscript").is_file() && d.join("lib").join("R").is_dir()
        })
        .ok_or_else(|| PortableError::Install("no R inside the archive".into()))?;
        std::fs::rename(&prefix, dest)
            .map_err(|e| PortableError::Io(format!("{}: {e}", dest.display())))?;
        let home = dest.join("lib").join("R");
        relocate(&home, dest)?;
        let missing = missing_libraries(&home);
        if !missing.is_empty() {
            let distro = match target {
                Target::Linux(d) => d.as_str(),
                _ => "",
            };
            return Err(PortableError::Install(missing_libraries_message(
                &missing, distro,
            )));
        }
        write_marker(dest, "lib/R")
    });
    let _ = std::fs::remove_dir_all(&work);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(dest);
    }
    result
}

/// Rewrites the folder R was built for, in R's start-up scripts under
/// `home/bin/R` and `prefix/bin/R`, to where it now is.
fn relocate(home: &Path, prefix: &Path) -> Result<(), PortableError> {
    let script = home.join("bin").join("R");
    let text = read_script(&script)?;
    let old_home = built_home(&text)
        .ok_or_else(|| PortableError::Install("R's start-up script names no R home".into()))?;
    let new_home = home.to_string_lossy().into_owned();
    let new_prefix = prefix.to_string_lossy().into_owned();
    for file in [script, prefix.join("bin").join("R")] {
        if !file.is_file() {
            continue;
        }
        let text = read_script(&file)?;
        let fixed = relocate_text(&text, &old_home, &new_home, &new_prefix);
        std::fs::write(&file, fixed)
            .map_err(|e| PortableError::Io(format!("{}: {e}", file.display())))?;
    }
    Ok(())
}

fn read_script(file: &Path) -> Result<String, PortableError> {
    let f = std::fs::File::open(file)
        .map_err(|e| PortableError::Install(format!("{}: {e}", file.display())))?;
    let mut text = String::new();
    f.take(MAX_SCRIPT_BYTES)
        .read_to_string(&mut text)
        .map_err(|e| PortableError::Install(format!("{}: {e}", file.display())))?;
    Ok(text)
}

/// The `R_HOME_DIR=` value in R's start-up script.
pub fn built_home(script: &str) -> Option<String> {
    script.lines().find_map(|line| {
        let v = line.trim().strip_prefix("R_HOME_DIR=")?;
        let v = v.trim().trim_matches(|c| c == '"' || c == '\'');
        (v.starts_with('/') && v.len() > 1).then(|| v.to_string())
    })
}

/// Replaces the built-for R home (and, on macOS, its `Versions/<x>/Resources`
/// spelling; on Linux, the prefix above `lib/R`) with the new places.
pub fn relocate_text(text: &str, old_home: &str, new_home: &str, new_prefix: &str) -> String {
    let mut out = text.to_string();
    // the macOS framework names its home both through `Resources` and through
    // `Versions/<x>/Resources`
    if let Some(framework) = old_home.strip_suffix("/Resources") {
        let versions = format!("{framework}/Versions/");
        let mut fixed = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(&versions) {
            let (before, after) = rest.split_at(at);
            fixed.push_str(before);
            let tail = after.get(versions.len()..).unwrap_or("");
            match tail.split_once("/Resources") {
                Some((v, after_res)) if !v.is_empty() && !v.contains(['/', ' ', '"', '\n']) => {
                    fixed.push_str(new_home);
                    rest = after_res;
                }
                _ => {
                    fixed.push_str(&versions);
                    rest = tail;
                }
            }
        }
        fixed.push_str(rest);
        out = fixed;
    }
    let out = match old_home.strip_suffix("/lib/R") {
        Some(old_prefix) if !old_prefix.is_empty() => out.replace(old_prefix, new_prefix),
        _ => out.replace(old_home, new_home),
    };
    if new_home.contains(char::is_whitespace) || new_prefix.contains(char::is_whitespace) {
        quote_assignments(&out, &[new_home, new_prefix])
    } else {
        out
    }
}

/// Puts double quotes around plain `NAME=value` (and `export NAME=value`)
/// values that hold one of `paths`, so a folder name with a space survives.
fn quote_assignments(text: &str, paths: &[&str]) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let ending = line.get(body.len()..).unwrap_or("");
        let indent_len = body.len() - body.trim_start().len();
        let (indent, rest) = body.split_at(indent_len);
        let (export, rest) = match rest.strip_prefix("export ") {
            Some(r) => ("export ", r),
            None => ("", rest),
        };
        let quoted = rest.split_once('=').and_then(|(name, value)| {
            let is_name = !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !name.starts_with(|c: char| c.is_ascii_digit());
            let plain = !value.contains(['"', '\'', ';', '`', '\\', '#']);
            (is_name && plain && paths.iter().any(|p| value.contains(p)))
                .then(|| format!("{indent}{export}{name}=\"{}\"{ending}", value.trim_end()))
        });
        out.push_str(quoted.as_deref().unwrap_or(line));
    }
    out
}

/// The shared libraries R's own program and core modules need that this
/// computer lacks (`ldd` says "not found"), with R's own `lib` folder on
/// the search path as R's start-up script sets it. Empty when all are
/// there, or when `ldd` cannot be run.
fn missing_libraries(home: &Path) -> Vec<String> {
    let lib = home.join("lib");
    let mut files = vec![home.join("bin").join("exec").join("R")];
    if let Ok(entries) = std::fs::read_dir(&lib) {
        let mut libs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "so"))
            .collect();
        libs.sort();
        files.extend(libs);
    }
    for module in ["lapack.so", "internet.so"] {
        files.push(home.join("modules").join(module));
    }
    let mut missing = Vec::new();
    for file in files.iter().filter(|f| f.is_file()) {
        let Ok(output) = Command::new("ldd")
            .arg(file)
            .env("LD_LIBRARY_PATH", &lib)
            .stdin(Stdio::null())
            .output()
        else {
            return Vec::new();
        };
        missing.extend(not_found(&String::from_utf8_lossy(&output.stdout)));
    }
    missing.sort();
    missing.dedup();
    missing
}

/// The library names `ldd` printed as "=> not found".
pub fn not_found(ldd: &str) -> Vec<String> {
    ldd.lines()
        .filter_map(|line| {
            let (name, rest) = line.trim().split_once("=>")?;
            (rest.trim() == "not found").then(|| name.trim().to_string())
        })
        .filter(|n| !n.is_empty())
        .collect()
}

/// The Debian or Ubuntu package that holds a library, by Debian's naming
/// rule (`libblas.so.3` is in `libblas3`, `libpcre2-8.so.0` in
/// `libpcre2-8-0`); ICU's libraries are all in `libicu<N>`.
pub fn debian_package(soname: &str) -> Option<String> {
    let (name, version) = soname.split_once(".so.")?;
    let version = version.split('.').next().filter(|v| !v.is_empty())?;
    let name = name.to_ascii_lowercase();
    if name.starts_with("libicu") {
        return Some(format!("libicu{version}"));
    }
    let dash = if name.ends_with(|c: char| c.is_ascii_digit()) {
        "-"
    } else {
        ""
    };
    Some(format!("{name}{dash}{version}"))
}

/// What to tell someone whose system lacks libraries R needs.
pub fn missing_libraries_message(missing: &[String], distro: &str) -> String {
    let list = missing.join(", ");
    let how = if distro.starts_with("ubuntu") || distro.starts_with("debian") {
        let packages: Vec<String> = missing.iter().filter_map(|m| debian_package(m)).collect();
        format!("sudo apt install {}", packages.join(" "))
    } else {
        let wanted: Vec<String> = missing.iter().map(|m| format!("'{m}()(64bit)'")).collect();
        format!("sudo dnf install {}", wanted.join(" "))
    };
    format!(
        "R needs system libraries this computer does not have: {list}. Install them \
         (for example: {how}), then try again. Nothing was left installed."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rcraft-portable-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::create_dir_all(&d);
        d
    }

    fn sha(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    fn pin(url: &str, body: &[u8], sha256: String) -> Pin {
        Pin {
            target: Target::Windows,
            version: RVersion {
                major: 4,
                minor: 4,
                patch: 3,
            },
            url: url.into(),
            sha256,
            bytes: body.len() as u64,
        }
    }

    /// Serves `body` to each of `times` connections. Returns the base URL.
    fn serve(body: Vec<u8>, times: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        std::thread::spawn(move || {
            for _ in 0..times {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut head = [0u8; 2048];
                let _ = stream.read(&mut head);
                let mut r = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .into_bytes();
                r.extend_from_slice(&body);
                let _ = stream.write_all(&r);
                let _ = stream.flush();
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    fn go(_: u64, _: u64) -> Control {
        Control::Continue
    }

    #[test]
    fn a_wrong_checksum_is_refused() {
        // a local file that is not what the pin says
        let dir = temp("wrong");
        let file = dir.join("R-4.4.3-win.exe");
        std::fs::write(&file, b"not R at all").unwrap_or_else(|e| panic!("{e}"));
        let wrong = sha(b"the real installer");
        let got = verify(&file, &wrong);
        let Err(err) = got else {
            panic!("a wrong checksum was accepted")
        };
        assert!(matches!(err, PortableError::Checksum { .. }), "{err:?}");
        let said = err.to_string();
        assert!(said.contains("not the pinned R"), "{said}");
        assert!(said.contains("deleted"), "{said}");
        assert!(said.contains(&sha(b"not R at all")), "{said}");
        assert!(!file.exists(), "the refused file is deleted");

        // install checks again and runs nothing from a bad file
        std::fs::write(&file, b"not R at all").unwrap_or_else(|e| panic!("{e}"));
        let env = Env {
            platform: Some(Platform::Windows),
            local_app_data: Some(dir.join("app")),
            ..Env::default()
        };
        let p = pin("https://example.invalid/R-4.4.3-win.exe", b"x", wrong);
        let got = install(&p, &file, &env);
        assert!(
            matches!(got, Err(PortableError::Checksum { .. })),
            "{got:?}"
        );
        assert!(!file.exists());
        assert!(!dir.join("app").join("RCraft").join("R").exists());

        // and over the network: the download is refused and nothing is kept
        let body = b"pretend installer".to_vec();
        let base = serve(body.clone(), 1);
        let p = pin(&format!("{base}/R-4.4.3-win.exe"), &body, sha(b"other"));
        let got = download_with(&p, &dir.join("dl"), false, &mut go);
        assert!(
            matches!(got, Err(PortableError::Checksum { .. })),
            "{got:?}"
        );
        let left: Vec<_> = std::fs::read_dir(dir.join("dl"))
            .map(|r| r.flatten().collect())
            .unwrap_or_default();
        assert!(left.is_empty(), "nothing is left behind: {left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_right_checksum_is_kept_with_progress_to_the_end() {
        let dir = temp("right");
        let body: Vec<u8> = (0..700_000u32).map(|i| (i % 251) as u8).collect();
        let base = serve(body.clone(), 1);
        let p = pin(&format!("{base}/R-4.4.3-win.exe"), &body, sha(&body));
        let mut seen = Vec::new();
        let got = download_with(&p, &dir, false, &mut |d, t| {
            seen.push((d, t));
            Control::Continue
        });
        let file = got.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(std::fs::read(&file).ok(), Some(body.clone()));
        assert_eq!(seen.first(), Some(&(0, 700_000)));
        assert_eq!(seen.last(), Some(&(700_000, 700_000)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_a_wrong_size_and_plain_http_leave_nothing() {
        let dir = temp("cancel");
        let body = vec![3u8; 600_000];
        let base = serve(body.clone(), 2);
        let p = pin(&format!("{base}/R.exe"), &body, sha(&body));
        let got = download_with(&p, &dir, false, &mut |d, _| {
            if d > 0 {
                Control::Cancel
            } else {
                Control::Continue
            }
        });
        assert_eq!(got, Err(PortableError::Cancelled));
        let mut short = p.clone();
        short.bytes = 10;
        let got = download_with(&short, &dir, false, &mut go);
        assert!(matches!(got, Err(PortableError::Size(_))), "{got:?}");
        let got = download(&p, &dir, &mut go);
        assert!(matches!(got, Err(PortableError::Fetch(_))), "{got:?}");
        let left: Vec<_> = std::fs::read_dir(&dir)
            .map(|r| r.flatten().collect())
            .unwrap_or_default();
        assert!(left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pins_are_read_and_bad_ones_refused() {
        let good = format!(
            "R_VERSION=4.4.3\nPORTABLE_R_WINDOWS=https://cloud.r-project.org/x/R-4.4.3-win.exe sha256:{} 88321384\n\
             PORTABLE_R_LINUX_UBUNTU_2404=https://cdn.posit.co/r/ubuntu-2404/R-4.4.3-ubuntu-2404.tar.gz sha256:{} 5\n",
            "AB".repeat(32),
            "0".repeat(64)
        );
        let p = pin_from(&good, &Target::Windows).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(p.version.to_string(), "4.4.3");
        assert_eq!(p.sha256, "ab".repeat(32));
        assert_eq!(p.bytes, 88_321_384);
        assert_eq!(p.file_name(), "R-4.4.3-win.exe");
        assert_eq!(p.host(), "cloud.r-project.org");
        let l = pin_from(&good, &Target::Linux("ubuntu-2404".into()));
        assert!(l.is_ok(), "{l:?}");
        let none = pin_from(&good, &Target::Linux("arch".into()));
        assert!(
            matches!(none, Err(PortableError::NoBuild(ref m)) if m.contains("distribution")),
            "{none:?}"
        );
        for bad in [
            "R_VERSION=4.4.3\nPORTABLE_R_WINDOWS=http://x/R.exe sha256:".to_string()
                + &"a".repeat(64)
                + " 9",
            "R_VERSION=4.4.3\nPORTABLE_R_WINDOWS=https://x/R.exe sha256:abc 9".to_string(),
            "R_VERSION=4.4.3\nPORTABLE_R_WINDOWS=https://x/R.exe sha256:".to_string()
                + &"a".repeat(64),
            "PORTABLE_R_WINDOWS=https://x/R.exe sha256:".to_string() + &"a".repeat(64) + " 9",
        ] {
            assert!(
                matches!(
                    pin_from(&bad, &Target::Windows),
                    Err(PortableError::BadPin(_))
                ),
                "{bad}"
            );
        }
        // the built-in pins are whole for every system RCraft offers
        for t in [
            Target::Windows,
            Target::MacArm64,
            Target::MacX86_64,
            Target::Linux("ubuntu-2204".into()),
            Target::Linux("ubuntu-2404".into()),
            Target::Linux("ubuntu-2604".into()),
            Target::Linux("debian-12".into()),
            Target::Linux("debian-13".into()),
            Target::Linux("rhel-9".into()),
        ] {
            let p = pin_from(ENVIRONMENT, &t).unwrap_or_else(|e| panic!("{t:?}: {e}"));
            assert_eq!(Some(p.version), pinned_version());
            assert!(p.url.contains(&p.version.to_string()), "{}", p.url);
        }
    }

    #[test]
    fn linux_distributions_get_posit_names() {
        let ubuntu = "NAME=\"Ubuntu\"\nID=ubuntu\nVERSION_ID=\"24.04\"\n";
        assert_eq!(linux_distro(ubuntu).as_deref(), Some("ubuntu-2404"));
        let debian = "ID=debian\nVERSION_ID=\"12\"\n";
        assert_eq!(linux_distro(debian).as_deref(), Some("debian-12"));
        let rocky = "ID=\"rocky\"\nVERSION_ID=\"9.4\"\n";
        assert_eq!(linux_distro(rocky).as_deref(), Some("rhel-9"));
        assert_eq!(linux_distro("ID=arch\n"), None);
        assert_eq!(linux_distro("ID=debian\n"), None);
        assert_eq!(linux_distro(""), None);
        assert_eq!(
            Target::Linux("ubuntu-2404".into()).key(),
            "LINUX_UBUNTU_2404"
        );
    }

    #[test]
    fn start_up_scripts_are_moved_to_the_new_folder() {
        let linux = "#!/bin/bash\nR_HOME_DIR=/opt/R/4.4.3/lib/R\nif test \"${R_HOME_DIR}\" = \"/opt/R/4.4.3/lib/R\"; then\n:\nfi\nR_SHARE_DIR=/opt/R/4.4.3/lib/R/share\nexport R_DOC_DIR=/opt/R/4.4.3/lib/R/doc\n";
        assert_eq!(built_home(linux).as_deref(), Some("/opt/R/4.4.3/lib/R"));
        let moved = relocate_text(linux, "/opt/R/4.4.3/lib/R", "/h/x/lib/R", "/h/x");
        assert!(!moved.contains("/opt/R"), "{moved}");
        assert!(moved.contains("R_HOME_DIR=/h/x/lib/R\n"));
        assert!(moved.contains("R_SHARE_DIR=/h/x/lib/R/share"));

        let mac = "R_HOME_DIR=/Library/Frameworks/R.framework/Resources\nR_SHARE_DIR=/Library/Frameworks/R.framework/Resources/share\nX=/Library/Frameworks/R.framework/Versions/4.4-arm64/Resources/lib\nY=/Library/Frameworks/R.framework/Versions/\n";
        let home = built_home(mac).unwrap_or_default();
        let moved = relocate_text(mac, &home, "/u/R/4.4.3", "/u/R/4.4.3");
        assert!(moved.contains("R_HOME_DIR=/u/R/4.4.3\n"), "{moved}");
        assert!(moved.contains("X=/u/R/4.4.3/lib\n"), "{moved}");
        assert!(
            moved.contains("Y=/Library/Frameworks/R.framework/Versions/\n"),
            "{moved}"
        );
        assert_eq!(built_home("R_HOME_DIR=\nfoo"), None);
        assert_eq!(built_home("R_HOME_DIR=relative"), None);

        // a folder with a space: plain assignments are quoted, the rest kept
        let spaced = "/Users/a b/R/4.4.3";
        let moved = relocate_text(mac, &home, spaced, spaced);
        assert!(
            moved.contains("R_HOME_DIR=\"/Users/a b/R/4.4.3\"\n"),
            "{moved}"
        );
        assert!(
            moved.contains("R_SHARE_DIR=\"/Users/a b/R/4.4.3/share\"\n"),
            "{moved}"
        );
        assert!(moved.contains("Y=/Library/Frameworks/R.framework/Versions/\n"));
        let moved = relocate_text(linux, "/opt/R/4.4.3/lib/R", "/h/a b/lib/R", "/h/a b");
        assert!(
            moved.contains("export R_DOC_DIR=\"/h/a b/lib/R/doc\"\n"),
            "{moved}"
        );
        assert!(moved.contains("if test \"${R_HOME_DIR}\" = \"/h/a b/lib/R\"; then\n"));
    }

    #[test]
    fn macos_keeps_portable_r_out_of_application_support() {
        let env = Env {
            platform: Some(Platform::MacOs),
            home: Some(PathBuf::from("/Users/a")),
            ..Env::default()
        };
        let root = portable_root(&env).unwrap_or_default();
        assert_eq!(root, PathBuf::from("/Users/a/Library/RCraft/R"));
        assert!(!root.to_string_lossy().contains(' '));
    }

    #[test]
    fn missing_system_libraries_are_named_with_how_to_get_them() {
        let ldd = "\tlinux-vdso.so.1 (0x00007ffd)\n\tlibblas.so.3 => not found\n\
                   \tlibR.so => /x/lib/libR.so (0x1)\n\tlibpcre2-8.so.0 => not found\n";
        let missing = not_found(ldd);
        assert_eq!(missing, ["libblas.so.3", "libpcre2-8.so.0"]);
        assert_eq!(debian_package("libblas.so.3").as_deref(), Some("libblas3"));
        assert_eq!(
            debian_package("libpcre2-8.so.0").as_deref(),
            Some("libpcre2-8-0")
        );
        assert_eq!(debian_package("libX11.so.6").as_deref(), Some("libx11-6"));
        assert_eq!(
            debian_package("libicuuc.so.74").as_deref(),
            Some("libicu74")
        );
        assert_eq!(debian_package("libR.so"), None);
        let say = missing_libraries_message(&missing, "ubuntu-2404");
        assert!(say.contains("libblas.so.3, libpcre2-8.so.0"), "{say}");
        assert!(
            say.contains("sudo apt install libblas3 libpcre2-8-0"),
            "{say}"
        );
        let say = missing_libraries_message(&missing, "rhel-9");
        assert!(
            say.contains("sudo dnf install 'libblas.so.3()(64bit)'"),
            "{say}"
        );
    }

    #[test]
    fn the_marker_names_the_home_and_nothing_outside() {
        let dir = temp("marker");
        let bin = dir.join("bin");
        let _ = std::fs::create_dir_all(bin.join("x"));
        let _ = std::fs::create_dir_all(dir.join("lib").join("R"));
        let rscript = bin.join("Rscript");
        assert_eq!(r_home_for(&rscript), None, "an ordinary R has none");
        let _ = std::fs::write(dir.join(MARKER), "lib/R\n");
        assert_eq!(r_home_for(&rscript), Some(dir.join("lib/R")));
        for bad in ["../etc\n", "/etc\n", "\n", "missing\n"] {
            let _ = std::fs::write(dir.join(MARKER), bad);
            assert_eq!(r_home_for(&rscript), None, "{bad:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_offer_shows_size_and_licence() {
        let o = Offer {
            pin: pin(
                "https://cloud.r-project.org/R.exe",
                &[0u8; 3],
                "0".repeat(64),
            ),
            licence: LICENCE,
        };
        assert_eq!(o.size_text(), "1 MB");
        assert!(o.licence.contains("GPL-2 | GPL-3"));
        assert!(o.licence.contains(LICENCE_URL));
    }
}
