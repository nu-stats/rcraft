//! The CRAN package index as the window uses it: loaded from the cache in the
//! background, refreshed from the mirror only when the user asks, and never
//! needing R.
//!
//! Loading and refreshing run on a worker thread so the window stays alive; the
//! window calls [`PackageIndexService::poll`] each frame to take in what the
//! worker reports. Nothing here contacts the network by itself: a refresh
//! starts only from [`PackageIndexService::refresh`] (AGENTS.md: no background
//! calls), and the index is offered as stale, never refreshed on its own.

use rcraft_core::platform;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
// std's clock on desktop; std's own panics in a browser (P8.5.1)
use rcraft_core::platform::{SystemTime, UNIX_EPOCH};

use rcraft_rhost::library::app_data_dir;
use rcraft_rhost::Env;
use rcraft_rpkg::cache::Cache;
use rcraft_rpkg::http::UreqFetcher;
use rcraft_rpkg::index::{Index, Package, DEFAULT_MAX_AGE};
use rcraft_rpkg::refresh::{
    self, validate_mirror, Control, Fetcher, Outcome, Progress, DEFAULT_MIRROR,
};
use rcraft_rpkg::search::{Filters, Hit, Searcher};
use rcraft_rpkg::views::Views;

/// What the service is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Idle,
    /// Reading the cache file.
    Loading,
    /// Downloading; `progress` is the latest report, once there is one.
    Refreshing {
        progress: Option<Progress>,
    },
    /// The last load or refresh failed, in words for the user. The index, if
    /// there was one, is still the old one.
    Failed(String),
}

enum Msg {
    Progress(Progress),
    /// The task views kept in the cache (none when there are none or they are damaged).
    Views(Option<Views>),
    Loaded(Result<Option<(Index, Searcher)>, String>),
    Refreshed(Result<(Outcome, Searcher), rcraft_rpkg::Error>),
}

struct Job {
    messages: Receiver<Msg>,
    cancel: Arc<AtomicBool>,
}

/// How the browser edition gets a file from the network: the page fetches it
/// (a browser has no threads and no blocking download), and the service takes
/// the answer on a later frame. `start` asks; `take` answers once, `None`
/// until the file has come.
pub trait PageFetch {
    fn start(&self, url: &str);
    fn take(&self, url: &str) -> Option<std::result::Result<Vec<u8>, String>>;
}

/// The dated repository a package snapshot preference points at: Posit Package
/// Manager keeps CRAN as it was on `date` (`YYYY-MM-DD`), so installs give the
/// same versions whenever they run.
pub fn snapshot_mirror(date: &str) -> Result<String, String> {
    snapshot_mirror_on(date, &today())
}

/// `snapshot_mirror` as of the day `today` (`YYYY-MM-DD`): a date after it is
/// refused, since there is no snapshot of a day that has not happened.
pub fn snapshot_mirror_on(date: &str, today: &str) -> Result<String, String> {
    let d = date.trim();
    let ok = d.len() == 10
        && d.char_indices().all(|(i, c)| match i {
            4 | 7 => c == '-',
            _ => c.is_ascii_digit(),
        });
    let part = |a: usize, b: usize| d.get(a..b).and_then(|t| t.parse::<u32>().ok());
    let (Some(y), Some(m), Some(day)) = (part(0, 4), part(5, 7), part(8, 10)) else {
        return Err(format!("\"{d}\" is not a date written YYYY-MM-DD"));
    };
    if !ok || !(2015..=2100).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return Err(format!("\"{d}\" is not a date written YYYY-MM-DD"));
    }
    // both are YYYY-MM-DD, so text order is date order
    if d > today {
        return Err(format!(
            "{d} is in the future (today is {today}); a snapshot is CRAN as it was on a day that has passed"
        ));
    }
    Ok(format!("{SNAPSHOT_HOST}/{d}"))
}

/// The snapshot service's address, before the date.
pub const SNAPSHOT_HOST: &str = "https://packagemanager.posit.co/cran";

/// Where the chosen mirror is kept on this machine.
pub fn mirror_file(env: &Env) -> Option<PathBuf> {
    app_data_dir(env).map(|d| d.join("cran-mirror.txt"))
}

/// The mirror the user chose (the default when none, or when the saved one is
/// not a valid address).
pub fn saved_mirror(env: &Env) -> String {
    mirror_file(env)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| validate_mirror(&t).ok())
        .unwrap_or_else(|| DEFAULT_MIRROR.to_string())
}

/// `YYYY-MM-DD` (UTC) for a time in seconds since 1970.
pub fn day_of(unix: u64) -> String {
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = i64::try_from(unix / 86_400).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Today, as `YYYY-MM-DD` (UTC).
pub fn today() -> String {
    day_of(unix_now())
}

/// Seconds since 1970 now (0 if the clock is before that).
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct PackageIndexService {
    cache: Option<Cache>,
    mirror_file: Option<PathBuf>,
    mirror: String,
    /// A dated snapshot from Edit > Preferences; while set it is the repository
    /// used, whatever mirror was chosen.
    snapshot: Option<String>,
    index: Option<Index>,
    /// Prepared for `index` by the worker that read or fetched it.
    searcher: Option<Searcher>,
    /// The CRAN task views, read from the cache or the last refresh.
    views: Option<Views>,
    status: Status,
    /// A note from the last refresh (for example, that titles were missing).
    note: Option<String>,
    job: Option<Job>,
    /// Whether the cache has been looked at yet.
    loaded_once: bool,
    fetcher: Arc<dyn Fetcher + Send + Sync>,
    clock: fn() -> u64,
    /// The browser edition's way to download, and the list it asks for: its
    /// own repository replaces the mirror (see [`PackageIndexService::use_page_fetch`]).
    page: Option<(Box<dyn PageFetch>, String)>,
    /// The address a page download is waiting for.
    page_wait: Option<String>,
}

impl PackageIndexService {
    /// The service for this machine: the cache and the mirror setting live in
    /// RCraft's own folder; downloads go through HTTPS.
    pub fn for_machine(env: &Env) -> PackageIndexService {
        let dir = app_data_dir(env);
        PackageIndexService::new(
            dir.as_ref().map(|d| d.join("package-index")),
            mirror_file(env),
            Arc::new(UreqFetcher::new()),
            unix_now,
        )
    }

    /// A service with its parts chosen by the caller (tests use stand-ins).
    /// With no `cache_dir` the index lives in memory for this run only.
    pub fn new(
        cache_dir: Option<PathBuf>,
        mirror_file: Option<PathBuf>,
        fetcher: Arc<dyn Fetcher + Send + Sync>,
        clock: fn() -> u64,
    ) -> PackageIndexService {
        let mirror = mirror_file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| validate_mirror(&t).ok())
            .unwrap_or_else(|| DEFAULT_MIRROR.to_string());
        PackageIndexService {
            cache: cache_dir.map(Cache::new),
            mirror_file,
            mirror,
            snapshot: None,
            index: None,
            searcher: None,
            views: None,
            status: Status::Idle,
            note: None,
            job: None,
            loaded_once: false,
            fetcher,
            clock,
            page: None,
            page_wait: None,
        }
    }

    /// Makes this the browser edition's service: the list comes from `list_url`
    /// (webR's own repository), fetched by the page through `fetch`, and holds
    /// names, versions and dependencies only (webR's list has no titles).
    pub fn use_page_fetch(&mut self, fetch: Box<dyn PageFetch>, list_url: &str) {
        // installs say so too: webR's site is the repository
        self.mirror = "https://repo.r-wasm.org".to_string();
        self.page = Some((fetch, list_url.to_string()));
    }

    /// The address the page fetches the list from, when this is the browser
    /// edition's service.
    pub fn page_list_url(&self) -> Option<&str> {
        self.page.as_ref().map(|(_, u)| u.as_str())
    }

    /// A service that holds `index` already and cannot reach the network, with
    /// nothing read from or written to disk: for pictures and tests.
    pub fn in_memory(index: Index) -> PackageIndexService {
        let mut s = PackageIndexService::new(
            None,
            None,
            Arc::new(rcraft_rpkg::refresh::Offline),
            unix_now,
        );
        s.searcher = Some(Searcher::new(&index));
        s.index = Some(index);
        s.loaded_once = true;
        s
    }

    pub fn index(&self) -> Option<&Index> {
        self.index.as_ref()
    }

    /// The best matches for `query`, best first (see `rcraft_rpkg::search`). Empty
    /// while there is no index.
    pub fn search(&self, query: &str, filters: &Filters, limit: usize) -> Vec<(&Package, Hit)> {
        let (Some(ix), Some(s)) = (&self.index, &self.searcher) else {
            return Vec::new();
        };
        s.search(ix, query, filters, limit)
            .into_iter()
            .filter_map(|h| ix.packages().get(h.position).map(|p| (p, h)))
            .collect()
    }

    /// The CRAN task views, when they have been downloaded.
    pub fn views(&self) -> Option<&Views> {
        self.views.as_ref()
    }

    /// Sets the task views by hand: for pictures and tests.
    pub fn set_views(&mut self, views: Views) {
        self.views = Some(views);
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// The repository in use: the preferred snapshot when there is one, else
    /// the chosen mirror.
    pub fn mirror(&self) -> &str {
        self.snapshot.as_deref().unwrap_or(&self.mirror)
    }

    /// Where CRAN's Archive folder is read: the chosen mirror, never a
    /// snapshot, which may not hold it (an older version is the same whatever
    /// the date).
    pub fn archive_mirror(&self) -> &str {
        &self.mirror
    }

    /// True while a dated snapshot is the repository in use.
    pub fn has_snapshot(&self) -> bool {
        self.snapshot.is_some()
    }

    /// Uses the dated snapshot `date` (`None` goes back to the mirror). A date
    /// that is not one is refused and nothing changes.
    pub fn set_snapshot(&mut self, date: Option<&str>) -> Result<(), String> {
        self.snapshot = match date.map(str::trim).filter(|d| !d.is_empty()) {
            Some(d) => Some(snapshot_mirror(d)?),
            None => None,
        };
        Ok(())
    }

    /// Whether a worker is running (so the window should keep redrawing).
    pub fn is_busy(&self) -> bool {
        self.job.is_some() || self.page_wait.is_some()
    }

    /// Whether the index is missing or older than a week: the window offers a
    /// refresh, and does not make one.
    pub fn refresh_suggested(&self) -> bool {
        match &self.index {
            None => true,
            Some(ix) => ix.is_stale((self.clock)(), DEFAULT_MAX_AGE),
        }
    }

    /// Changes the mirror, checking it, and keeps it for next time.
    pub fn set_mirror(&mut self, text: &str) -> Result<(), String> {
        let m = validate_mirror(text)?;
        if let Some(f) = &self.mirror_file {
            if let Some(dir) = f.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| format!("could not save the mirror: {e}"))?;
            }
            std::fs::write(f, format!("{m}\n"))
                .map_err(|e| format!("could not save the mirror: {e}"))?;
        }
        self.mirror = m;
        Ok(())
    }

    /// Goes back to the default mirror.
    pub fn reset_mirror(&mut self) {
        if let Some(f) = &self.mirror_file {
            let _ = std::fs::remove_file(f);
        }
        self.mirror = DEFAULT_MIRROR.to_string();
    }

    /// Starts reading the cache, once. Call it when the package screens open.
    pub fn ensure_loaded(&mut self) {
        if self.loaded_once || self.job.is_some() {
            return;
        }
        self.loaded_once = true;
        let Some(cache) = self.cache.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            messages: rx,
            cancel,
        });
        self.status = Status::Loading;
        // a thread that cannot start (a browser has none) drops `tx`, and the
        // job then ends as failed when it is polled, instead of a crash
        let _ = platform::spawn("rcraft-package-index", move || {
            let _ = tx.send(Msg::Views(
                cache.load_views().ok().flatten().map(|(v, _)| v),
            ));
            let r = cache
                .load()
                .map(|loaded| {
                    loaded.map(|ix| {
                        let s = Searcher::new(&ix);
                        (ix, s)
                    })
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(Msg::Loaded(r));
        });
    }

    /// Starts a refresh from the mirror. Does nothing while a worker is busy.
    pub fn refresh(&mut self) {
        if self.job.is_some() || self.page_wait.is_some() {
            return;
        }
        if let Some((fetch, url)) = &self.page {
            self.loaded_once = true;
            fetch.start(url);
            self.page_wait = Some(url.clone());
            self.status = Status::Refreshing { progress: None };
            self.note = None;
            return;
        }
        self.loaded_once = true;
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            messages: rx,
            cancel: cancel.clone(),
        });
        self.status = Status::Refreshing { progress: None };
        self.note = None;
        let fetcher = self.fetcher.clone();
        let mirror = self.mirror().to_string();
        let now = (self.clock)();
        // with no folder to keep it in, the cache is a throwaway one
        let cache = self
            .cache
            .clone()
            .unwrap_or_else(|| Cache::new(crate::scratch_path("index")));
        let keep_on_disk = self.cache.is_some();
        // a thread that cannot start (a browser has none) drops `tx`, and the
        // job then ends as failed when it is polled, instead of a crash
        let _ = platform::spawn("rcraft-package-refresh", move || {
            let tx_progress = tx.clone();
            let result = refresh::refresh(&*fetcher, &mirror, &cache, now, &mut |p| {
                if cancel.load(Ordering::Relaxed) || tx_progress.send(Msg::Progress(p)).is_err() {
                    Control::Cancel
                } else {
                    Control::Continue
                }
            });
            if !keep_on_disk {
                let _ = std::fs::remove_dir_all(cache_dir_of(&cache));
            }
            let result = result.map(|out| {
                let s = Searcher::new(&out.index);
                (out, s)
            });
            let _ = tx.send(Msg::Refreshed(result));
        });
    }

    /// Asks the worker to stop; the refresh ends as cancelled and changes nothing.
    pub fn cancel(&mut self) {
        if self.page_wait.take().is_some() {
            self.status = Status::Idle;
        }
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Takes in what the worker has reported. Returns whether anything changed
    /// (so the window can redraw).
    pub fn poll(&mut self) -> bool {
        if let (Some(url), Some((fetch, _))) = (self.page_wait.clone(), &self.page) {
            if let Some(answer) = fetch.take(&url) {
                self.page_wait = None;
                let now = (self.clock)();
                match answer.map_err(|e| format!("{url}: {e}")).and_then(|bytes| {
                    refresh::index_from_names(&bytes, now).map_err(|e| e.to_string())
                }) {
                    Ok(index) => {
                        self.searcher = Some(Searcher::new(&index));
                        self.index = Some(index);
                        self.status = Status::Idle;
                        self.note = None;
                    }
                    Err(why) => self.status = Status::Failed(why),
                }
                return true;
            }
        }
        let Some(job) = &self.job else {
            return false;
        };
        let mut changed = false;
        let mut finished = false;
        loop {
            match job.messages.try_recv() {
                Ok(Msg::Progress(p)) => {
                    self.status = Status::Refreshing { progress: Some(p) };
                    changed = true;
                }
                Ok(Msg::Views(v)) => {
                    self.views = v;
                    changed = true;
                }
                Ok(Msg::Loaded(r)) => {
                    match r {
                        Ok(Some((ix, searcher))) => {
                            self.index = Some(ix);
                            self.searcher = Some(searcher);
                            self.status = Status::Idle;
                        }
                        Ok(None) => self.status = Status::Idle,
                        Err(e) => {
                            self.status = Status::Failed(format!(
                                "The saved package list could not be read ({e}). Refresh to download it again."
                            ));
                        }
                    }
                    finished = true;
                    changed = true;
                }
                Ok(Msg::Refreshed(r)) => {
                    match r {
                        Ok((out, searcher)) => {
                            self.index = Some(out.index);
                            self.searcher = Some(searcher);
                            if out.views.is_some() {
                                self.views = out.views;
                            }
                            self.note = out.note;
                            self.status = Status::Idle;
                        }
                        Err(rcraft_rpkg::Error::Cancelled) => self.status = Status::Idle,
                        Err(e) => self.status = Status::Failed(e.to_string()),
                    }
                    finished = true;
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    // the worker ended without a result (it panicked)
                    if !finished {
                        self.status =
                            Status::Failed("The package list job stopped unexpectedly.".into());
                        changed = true;
                    }
                    finished = true;
                    break;
                }
            }
            if finished {
                break;
            }
        }
        if finished {
            self.job = None;
        }
        changed
    }
}

fn cache_dir_of(cache: &Cache) -> PathBuf {
    cache.path().parent().map(PathBuf::from).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_core::platform::Instant;
    use rcraft_rpkg::index::Detail;
    use rcraft_rpkg::refresh::{url, DATABASE_PATH, PACKAGES_PATH};
    use rcraft_rpkg::{Error, Result};
    use std::collections::HashMap;
    use std::thread;
    use std::time::Duration;

    const PACKAGES_GZ: &[u8] = include_bytes!("../../rpkg/tests/fixtures/PACKAGES.gz");
    const DB_V3: &[u8] = include_bytes!("../../rpkg/tests/fixtures/db_matrix_v3.rds");
    const VIEWS_RDS: &[u8] = include_bytes!("../../rpkg/tests/fixtures/Views.rds");

    struct Canned {
        bodies: HashMap<String, Result<Vec<u8>>>,
        /// Wait this long inside `get`, in steps, noticing a cancel.
        slow: Duration,
    }

    impl Canned {
        fn serving(names: Result<Vec<u8>>, db: Result<Vec<u8>>) -> Canned {
            let mut bodies = HashMap::new();
            bodies.insert(url("https://mirror.test", PACKAGES_PATH), names);
            bodies.insert(url("https://mirror.test", DATABASE_PATH), db);
            bodies.insert(
                url("https://mirror.test", rcraft_rpkg::refresh::VIEWS_PATH),
                Ok(VIEWS_RDS.to_vec()),
            );
            Canned {
                bodies,
                slow: Duration::ZERO,
            }
        }
    }

    impl Fetcher for Canned {
        fn get(
            &self,
            url: &str,
            _max: u64,
            progress: &mut dyn FnMut(u64, Option<u64>) -> Control,
        ) -> Result<Vec<u8>> {
            let started = Instant::now();
            while started.elapsed() < self.slow {
                if progress(0, None) == Control::Cancel {
                    return Err(Error::Cancelled);
                }
                thread::sleep(Duration::from_millis(5));
            }
            let body = self
                .bodies
                .get(url)
                .cloned()
                .unwrap_or_else(|| Err(Error::Fetch(format!("no such file {url}"))))?;
            if progress(body.len() as u64, Some(body.len() as u64)) == Control::Cancel {
                return Err(Error::Cancelled);
            }
            Ok(body)
        }
    }

    fn temp(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("rcraft-engine-pkg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn clock_at_1000() -> u64 {
        1000
    }

    fn service(dir: &std::path::Path, f: Canned) -> PackageIndexService {
        let mut s = PackageIndexService::new(
            Some(dir.join("idx")),
            Some(dir.join("mirror.txt")),
            Arc::new(f),
            clock_at_1000,
        );
        assert_eq!(s.set_mirror("https://mirror.test/"), Ok(()));
        s
    }

    /// Polls until the worker is done (or the test times out).
    fn finish(s: &mut PackageIndexService) {
        let started = Instant::now();
        while s.is_busy() {
            s.poll();
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "worker never finished"
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn days_are_written_as_dates() {
        assert_eq!(day_of(0), "1970-01-01");
        assert_eq!(day_of(951_782_400), "2000-02-29");
        assert_eq!(day_of(1_793_187_149), "2026-10-28");
        assert_eq!(day_of(4_102_444_800), "2100-01-01");
        assert_eq!(day_of(86_399), "1970-01-01");
        assert_eq!(day_of(86_400), "1970-01-02");
        assert_eq!(today().len(), 10);
    }
    #[test]
    fn nothing_is_fetched_until_a_refresh_is_asked_for() {
        let dir = temp("idle");
        let mut s = service(
            &dir,
            Canned::serving(
                Err(Error::Fetch("boom".into())),
                Err(Error::Fetch("boom".into())),
            ),
        );
        s.ensure_loaded();
        finish(&mut s);
        assert_eq!(s.status(), &Status::Idle);
        assert!(s.index().is_none());
        assert!(s.refresh_suggested());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refresh_loads_reports_progress_and_survives_a_restart() {
        let dir = temp("refresh");
        let mut s = service(
            &dir,
            Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec())),
        );
        s.refresh();
        assert!(matches!(s.status(), Status::Refreshing { .. }));
        // a second refresh while one runs does nothing
        s.refresh();
        finish(&mut s);
        assert_eq!(s.status(), &Status::Idle);
        let ix = s.index().cloned();
        assert_eq!(ix.as_ref().map(|i| i.detail), Some(Detail::Full));
        assert_eq!(ix.as_ref().map(|i| i.fetched_at), Some(1000));
        assert!(!s.refresh_suggested());
        // a new service on the same folder reads the cache with no network
        let mut again = service(
            &dir,
            Canned::serving(
                Err(Error::Fetch("offline".into())),
                Err(Error::Fetch("offline".into())),
            ),
        );
        again.ensure_loaded();
        assert_eq!(again.status(), &Status::Loading);
        finish(&mut again);
        assert_eq!(again.index().cloned(), ix);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_refresh_is_reported_and_keeps_the_index() {
        let dir = temp("failed");
        let mut s = service(
            &dir,
            Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec())),
        );
        s.refresh();
        finish(&mut s);
        let before = s.index().cloned();
        let mut bad = service(
            &dir,
            Canned::serving(
                Err(Error::Fetch("offline".into())),
                Err(Error::Fetch("offline".into())),
            ),
        );
        bad.ensure_loaded();
        finish(&mut bad);
        bad.refresh();
        finish(&mut bad);
        assert!(matches!(bad.status(), Status::Failed(m) if m.contains("offline")));
        assert_eq!(bad.index().cloned(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_snapshot_replaces_the_mirror_until_it_is_cleared() {
        let dir = temp("snapshot");
        let mut s = service(
            &dir,
            Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec())),
        );
        let mirror = s.mirror().to_string();
        assert!(s.set_snapshot(Some("2025-03-15")).is_ok());
        assert_eq!(
            s.mirror(),
            "https://packagemanager.posit.co/cran/2025-03-15"
        );
        // not a date: refused, and the snapshot in force stays
        assert!(s.set_snapshot(Some("soon")).is_err());
        assert_eq!(
            s.mirror(),
            "https://packagemanager.posit.co/cran/2025-03-15"
        );
        // the archive folder is never read from a snapshot
        assert!(s.has_snapshot());
        assert_eq!(s.archive_mirror(), mirror);
        assert!(s.set_snapshot(None).is_ok());
        assert!(!s.has_snapshot());
        assert_eq!(s.mirror(), mirror);
        assert_eq!(s.archive_mirror(), mirror);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_snapshot_of_a_day_to_come_is_refused() {
        assert!(snapshot_mirror_on("2025-03-15", "2025-03-15").is_ok());
        assert!(snapshot_mirror_on("2025-03-14", "2025-03-15").is_ok());
        let why = snapshot_mirror_on("2025-03-16", "2025-03-15").unwrap_err();
        assert!(
            why.contains("future") && why.contains("2025-03-15"),
            "{why}"
        );
        // the real clock: far ahead is refused, a past day is not
        assert!(snapshot_mirror("2099-01-01").is_err());
        assert!(snapshot_mirror("2020-01-01").is_ok());
        let dir = temp("future-snapshot");
        let mut s = service(
            &dir,
            Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec())),
        );
        assert!(s.set_snapshot(Some("2099-01-01")).is_err());
        assert!(!s.has_snapshot());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelling_ends_quietly_and_changes_nothing() {
        let dir = temp("cancel");
        let mut f = Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec()));
        f.slow = Duration::from_secs(30);
        let mut s = service(&dir, f);
        s.refresh();
        s.cancel();
        finish(&mut s);
        assert_eq!(s.status(), &Status::Idle);
        assert!(s.index().is_none());
        assert!(!dir.join("idx").join("cran-index.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_cache_is_reported_and_a_refresh_replaces_it() {
        let dir = temp("damaged");
        let idx = dir.join("idx");
        assert!(std::fs::create_dir_all(&idx).is_ok());
        assert!(std::fs::write(idx.join("cran-index.txt"), "garbage").is_ok());
        let mut s = service(
            &dir,
            Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec())),
        );
        s.ensure_loaded();
        finish(&mut s);
        assert!(matches!(s.status(), Status::Failed(_)));
        s.refresh();
        finish(&mut s);
        assert_eq!(s.status(), &Status::Idle);
        assert_eq!(s.index().map(|i| i.len()), Some(4));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_mirror_is_checked_kept_and_can_be_reset() {
        let dir = temp("mirror");
        let mut s = service(&dir, Canned::serving(Ok(vec![]), Ok(vec![])));
        assert_eq!(s.mirror(), "https://mirror.test");
        assert!(s.set_mirror("http://insecure.test").is_err());
        assert_eq!(s.mirror(), "https://mirror.test");
        assert_eq!(s.set_mirror("https://other.test/cran/"), Ok(()));
        let again = service_without_mirror_write(&dir);
        assert_eq!(again.mirror(), "https://other.test/cran");
        s.reset_mirror();
        assert_eq!(s.mirror(), DEFAULT_MIRROR);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A service that only reads the saved mirror.
    fn service_without_mirror_write(dir: &std::path::Path) -> PackageIndexService {
        PackageIndexService::new(
            Some(dir.join("idx")),
            Some(dir.join("mirror.txt")),
            Arc::new(Canned::serving(Ok(vec![]), Ok(vec![]))),
            clock_at_1000,
        )
    }

    #[test]
    fn a_stale_index_is_offered_for_refresh_not_refreshed() {
        let dir = temp("stale");
        let mut s = service(
            &dir,
            Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec())),
        );
        s.refresh();
        finish(&mut s);
        assert!(!s.refresh_suggested());
        s.clock = || 1000 + DEFAULT_MAX_AGE + 1;
        assert!(s.refresh_suggested());
        assert_eq!(s.status(), &Status::Idle);
        assert!(!s.is_busy());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn task_views_come_with_a_refresh_and_are_read_back_from_the_cache() {
        let dir = temp("views");
        let mut s = service(
            &dir,
            Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec())),
        );
        assert!(s.views().is_none());
        s.refresh();
        finish(&mut s);
        let names: Vec<String> = s
            .views()
            .map(|v| v.views().iter().map(|t| t.name.clone()).collect())
            .unwrap_or_default();
        assert_eq!(names, vec!["FakeFields", "FakeTools"]);
        // a new service on the same folder finds them in the cache
        let offline = || Err(Error::Fetch("offline".into()));
        let mut again = service(&dir, Canned::serving(offline(), offline()));
        again.ensure_loaded();
        finish(&mut again);
        assert_eq!(again.views(), s.views());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn searching_uses_the_index_the_worker_prepared() {
        let dir = temp("search");
        let mut s = service(
            &dir,
            Canned::serving(Ok(PACKAGES_GZ.to_vec()), Ok(DB_V3.to_vec())),
        );
        assert!(s.search("made-up", &Filters::default(), 10).is_empty());
        s.refresh();
        finish(&mut s);
        let found = s.search("made-up", &Filters::default(), 10);
        assert_eq!(
            found
                .iter()
                .map(|(p, _)| p.name.as_str())
                .collect::<Vec<_>>(),
            vec!["fakeone"]
        );
        assert_eq!(s.search("", &Filters::default(), 10).len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The browser edition: the page fetches the list, a frame later the
    /// service holds it (names only), and a failed fetch is told, not stored.
    #[test]
    fn a_page_fetched_list_becomes_a_names_only_index() {
        use std::cell::RefCell;
        use std::collections::HashMap;
        use std::rc::Rc;

        type Files = Rc<RefCell<HashMap<String, std::result::Result<Vec<u8>, String>>>>;
        struct Page(Files);
        impl PageFetch for Page {
            fn start(&self, _url: &str) {}
            fn take(&self, url: &str) -> Option<std::result::Result<Vec<u8>, String>> {
                self.0.borrow_mut().remove(url)
            }
        }
        let files = Rc::new(RefCell::new(HashMap::new()));
        let mut s = PackageIndexService::new(
            None,
            None,
            Arc::new(rcraft_rpkg::refresh::Offline),
            unix_now,
        );
        s.use_page_fetch(
            Box::new(Page(files.clone())),
            "https://repo.test/PACKAGES.gz",
        );
        assert_eq!(s.page_list_url(), Some("https://repo.test/PACKAGES.gz"));
        s.refresh();
        assert!(s.is_busy());
        assert!(matches!(s.status(), Status::Refreshing { .. }));
        // nothing has come yet
        assert!(!s.poll());
        assert!(s.is_busy());
        files.borrow_mut().insert(
            "https://repo.test/PACKAGES.gz".into(),
            Ok(PACKAGES_GZ.to_vec()),
        );
        assert!(s.poll());
        assert!(!s.is_busy());
        assert_eq!(s.status(), &Status::Idle);
        assert_eq!(s.search("", &Filters::default(), 10).len(), 4);
        // a failed fetch is a message, and the list already held stays
        s.refresh();
        files.borrow_mut().insert(
            "https://repo.test/PACKAGES.gz".into(),
            Err("blocked".into()),
        );
        assert!(s.poll());
        assert!(matches!(s.status(), Status::Failed(m) if m.contains("blocked")));
        assert_eq!(s.search("", &Filters::default(), 10).len(), 4);
        // cancelling stops the wait
        s.refresh();
        s.cancel();
        assert!(!s.is_busy());
    }
}
