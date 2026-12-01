//! P1.2: the pinned portable R, downloaded for real, checked, installed into
//! a throw-away RCraft folder, found by the finder and started.
//!
//! It downloads about 65 to 105 MB from CRAN or Posit, so it runs only when
//! `RCRAFT_LIVE_DOWNLOAD=1` is set: once on each system, by hand (the
//! `portable-r` workflow in CI), with the result recorded in
//! `plan/status.d/P1.2.md`. Without it the test says so and passes.

use std::path::PathBuf;
use std::time::Duration;

use rcraft_rhost::portable::{self, Control};
use rcraft_rhost::{find_installs, Env, Platform, RunStatus, Session, SessionConfig};

#[test]
fn the_pinned_r_downloads_verifies_and_starts() {
    if std::env::var("RCRAFT_LIVE_DOWNLOAD").ok().as_deref() != Some("1") {
        eprintln!("skipped: set RCRAFT_LIVE_DOWNLOAD=1 to download and start the pinned R");
        return;
    }
    let offer = portable::offer().unwrap_or_else(|e| panic!("no offer here: {e}"));
    let pin = offer.pin.clone();
    eprintln!(
        "downloading R {} for {:?}: {} ({}) from {}",
        pin.version,
        pin.target,
        pin.file_name(),
        offer.size_text(),
        pin.host()
    );

    // a throw-away RCraft folder: nothing of the user's is touched
    let root: PathBuf = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("portable-live");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap_or_else(|e| panic!("{e}"));
    let env = Env {
        platform: Some(Platform::current()),
        local_app_data: Some(root.clone()),
        home: Some(root.clone()),
        ..Env::default()
    };

    let mut last_tenth = u64::MAX;
    let file = portable::download(&pin, &root.join("downloads"), &mut |done, total| {
        let tenth = done.saturating_mul(10) / total.max(1);
        if tenth != last_tenth {
            eprintln!("  {done} of {total} bytes");
            last_tenth = tenth;
        }
        Control::Continue
    })
    .unwrap_or_else(|e| panic!("{e}"));
    eprintln!("the SHA-256 matches the pin");

    let rscript = portable::install(&pin, &file, &env).unwrap_or_else(|e| panic!("{e}"));
    let _ = std::fs::remove_file(&file);
    eprintln!("installed: {}", rscript.display());

    let found = find_installs(&env);
    let install = found
        .into_iter()
        .find(|i| i.rscript == rscript)
        .unwrap_or_else(|| panic!("the finder did not find {}", rscript.display()));
    assert_eq!(install.version, pin.version);

    let mut config = SessionConfig::new(install);
    config.library = None;
    let mut session = Session::start(config).unwrap_or_else(|e| panic!("R did not start: {e}"));
    let out = session
        .run_to_end(
            "cat(R.version.string, '\\n'); cat(normalizePath(R.home(), '/'), '\\n'); cat(sum(1:10))",
            Duration::from_secs(60),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(out.status, RunStatus::Ok, "{out:?}");
    eprintln!("{}", out.stdout.trim());
    assert!(
        out.stdout.contains(&format!("R version {}", pin.version)),
        "{}",
        out.stdout
    );
    assert!(out.stdout.trim_end().ends_with("55"), "{}", out.stdout);
    let root_text = std::fs::canonicalize(&root)
        .unwrap_or(root.clone())
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
    let root_text = root_text.trim_start_matches("//?/").to_string();
    assert!(
        out.stdout.to_lowercase().contains(&root_text),
        "R runs from the portable folder: {} not in {}",
        root_text,
        out.stdout
    );
    drop(session);

    // leave nothing behind: on Windows the installer's own uninstaller also
    // removes its entry in the user's list of programs
    if cfg!(windows) {
        let uninstaller = rscript
            .parent()
            .and_then(|b| b.parent())
            .map(|d| d.join("unins000.exe"));
        if let Some(u) = uninstaller.filter(|u| u.is_file()) {
            let _ = std::process::Command::new(u)
                .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
                .status();
            std::thread::sleep(Duration::from_secs(10));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}
