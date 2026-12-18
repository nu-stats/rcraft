//! Looking up a package source beyond CRAN, on a worker thread: a GitHub
//! repository's DESCRIPTION, an r-universe's package list, or Bioconductor's
//! list for this R, the older versions in CRAN's archive, or CRAN's list of binary packages
//! for this R. Only on the user's request, through the same `Fetcher` as
//! the CRAN list (HTTPS only, capped, cancellable). Local files are read by R,
//! not here.

use rcraft_core::platform;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use crate::package_index::PageFetch;
use rcraft_rpkg::archive::{archive_folder_url, archived_versions, Archived};
use rcraft_rpkg::dcf;
use rcraft_rpkg::http::UreqFetcher;
use rcraft_rpkg::index::{Index, Package, DB_COLUMNS};
use rcraft_rpkg::provider::{
    bioc_release_for, bioc_views_url, github_description_url, universe_url, Provider,
    BIOC_CONFIG_URL,
};
use rcraft_rpkg::refresh::{url, Control, Fetcher, PACKAGES_PATH};
use rcraft_rpkg::search::Searcher;

/// Where an r-universe lists the packages it has built for webR's R 4.6 (the
/// browser edition installs these, not the source packages).
const UNIVERSE_WASM_PATH: &str = "bin/emscripten/contrib/4.6/PACKAGES.gz";

/// The address of a universe's package list: its source packages on desktop,
/// its browser builds in a browser.
fn universe_list_url(universe: &str) -> String {
    let path = if platform::IN_BROWSER {
        UNIVERSE_WASM_PATH
    } else {
        PACKAGES_PATH
    };
    url(&universe_url(universe), path)
}

/// Most bytes accepted for a DESCRIPTION.
const MAX_DESCRIPTION: u64 = 256 * 1024;
/// Most bytes accepted for Bioconductor's config.
const MAX_CONFIG: u64 = 1024 * 1024;
/// Most bytes accepted for a package list.
const MAX_LIST: u64 = 64 * 1024 * 1024;
/// Most bytes accepted for an archive folder's listing.
const MAX_ARCHIVE: u64 = 2 * 1024 * 1024;

/// What to look up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    GitHub {
        owner: String,
        repo: String,
        reference: String,
    },
    Universe(String),
    /// Bioconductor's list for the R of this version.
    Bioconductor {
        r_version: String,
    },
    /// The older versions of a CRAN package, from the mirror's archive.
    Archive {
        mirror: String,
        package: String,
    },
    /// The binary packages a mirror has for this R: the address of their
    /// `PACKAGES.gz` (see [`binary_list_address`]).
    Binaries {
        address: String,
    },
}

/// R code that prints the folder, under a mirror, of the binary packages for
/// this R (an error where CRAN has none, as on Linux).
pub const BINARY_FOLDER_CODE: &str = "cat(contrib.url(\"\", type = \"binary\"))";

/// Where a mirror lists the binary packages for this R, from the folder R
/// gives as `contrib.url("", type = "binary")` (`/bin/windows/contrib/4.4`
/// on Windows, `/bin/macosx/big-sur-arm64/contrib/4.4` on an arm Mac). `None`
/// for anything else.
pub fn binary_list_address(mirror: &str, folder: &str) -> Option<String> {
    let folder = folder.trim();
    let ok = folder.starts_with("/bin/")
        && folder.len() <= 120
        && !folder.contains("..")
        && folder
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'));
    ok.then(|| {
        format!(
            "{}{}/PACKAGES.gz",
            mirror.trim_end_matches('/'),
            folder.trim_end_matches('/')
        )
    })
}

impl Lookup {
    /// The addresses this will ask, for the window to say before it asks.
    pub fn addresses(&self) -> Vec<String> {
        match self {
            Lookup::GitHub {
                owner,
                repo,
                reference,
            } => vec![github_description_url(owner, repo, reference)],
            Lookup::Universe(u) => vec![universe_list_url(u)],
            Lookup::Bioconductor { .. } => vec![
                BIOC_CONFIG_URL.to_string(),
                "https://bioconductor.org/packages/<release>/bioc/VIEWS".to_string(),
            ],
            Lookup::Archive { mirror, package } => {
                archive_folder_url(mirror, package).into_iter().collect()
            }
            Lookup::Binaries { address } => vec![address.clone()],
        }
    }
}

/// What a lookup found.
pub enum Found {
    /// A GitHub repository's package, from its DESCRIPTION.
    Description {
        provider: Provider,
        package: Box<Package>,
    },
    /// A list of packages (an r-universe, or Bioconductor's release `release`).
    List {
        provider: Provider,
        release: Option<String>,
        index: Box<Index>,
        searcher: Box<Searcher>,
    },
    /// The older versions of a CRAN package, newest first.
    Versions {
        package: String,
        versions: Vec<Archived>,
    },
    /// The binary packages for this R: each name with its binary's version.
    Binaries { versions: Vec<(String, String)> },
}

pub enum LookupState {
    Idle,
    Running(Lookup),
    Done(Box<Found>),
    Failed(String),
}

/// A lookup in flight: where its answer comes, and the flag that cancels it.
type Job = (Receiver<Result<Found, String>>, Arc<AtomicBool>);

/// A lookup whose files the page is fetching (the browser edition).
struct Waiting {
    lookup: Lookup,
    addresses: Vec<String>,
    got: HashMap<String, Result<Vec<u8>, String>>,
}

/// Answers a lookup from files the page has already fetched.
struct Prefetched(HashMap<String, Result<Vec<u8>, String>>);

impl Fetcher for Prefetched {
    fn get(
        &self,
        url: &str,
        _max_bytes: u64,
        _progress: &mut dyn FnMut(u64, Option<u64>) -> Control,
    ) -> rcraft_rpkg::Result<Vec<u8>> {
        match self.0.get(url) {
            Some(Ok(bytes)) => Ok(bytes.clone()),
            Some(Err(why)) => Err(rcraft_rpkg::Error::Fetch(format!("{url}: {why}"))),
            None => Err(rcraft_rpkg::Error::Fetch(format!("{url}: not fetched"))),
        }
    }
}

pub struct SourceLookups {
    fetcher: Arc<dyn Fetcher + Send + Sync>,
    job: Option<Job>,
    state: LookupState,
    /// The browser edition downloads through the page, not on a thread.
    page: Option<Rc<dyn PageFetch>>,
    waiting: Option<Waiting>,
}

fn get(
    fetcher: &dyn Fetcher,
    address: &str,
    max: u64,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    fetcher
        .get(address, max, &mut |_, _| {
            if cancel.load(Ordering::Relaxed) {
                Control::Cancel
            } else {
                Control::Continue
            }
        })
        .map_err(|e| e.to_string())
}

fn list_from(bytes: &[u8]) -> Result<(Index, Searcher), String> {
    let table = dcf::read(bytes, DB_COLUMNS).map_err(|e| e.to_string())?;
    if table.rows == 0 {
        return Err("the list has no packages".into());
    }
    let index = Index::from_tables(Some(&table), None, crate::package_index::unix_now());
    let searcher = Searcher::new(&index);
    Ok((index, searcher))
}

/// Does a lookup (on the worker thread).
fn work(fetcher: &dyn Fetcher, lookup: &Lookup, cancel: &AtomicBool) -> Result<Found, String> {
    match lookup {
        Lookup::GitHub {
            owner,
            repo,
            reference,
        } => {
            let bytes = get(
                fetcher,
                &github_description_url(owner, repo, reference),
                MAX_DESCRIPTION,
                cancel,
            )
            .map_err(|e| format!("{e}. Check the owner, repository and branch."))?;
            let text = String::from_utf8_lossy(&bytes);
            let table = dcf::table(&text, DB_COLUMNS).map_err(|e| e.to_string())?;
            let index = Index::from_tables(Some(&table), None, 0);
            let package = index
                .packages()
                .first()
                .cloned()
                .ok_or("that repository has no R package DESCRIPTION at its top")?;
            Ok(Found::Description {
                provider: Provider::GitHub {
                    owner: owner.clone(),
                    repo: repo.clone(),
                    reference: reference.clone(),
                },
                package: Box::new(package),
            })
        }
        Lookup::Universe(u) => {
            let bytes = get(fetcher, &universe_list_url(u), MAX_LIST, cancel)?;
            let (index, searcher) = list_from(&bytes)?;
            Ok(Found::List {
                provider: Provider::Universe(u.clone()),
                release: None,
                index: Box::new(index),
                searcher: Box::new(searcher),
            })
        }
        Lookup::Bioconductor { r_version } => {
            let config = get(fetcher, BIOC_CONFIG_URL, MAX_CONFIG, cancel)?;
            let release = bioc_release_for(&String::from_utf8_lossy(&config), r_version)
                .ok_or_else(|| {
                    format!("Bioconductor has no release for R {r_version} (yet, or any more).")
                })?;
            let bytes = get(fetcher, &bioc_views_url(&release), MAX_LIST, cancel)?;
            let (index, searcher) = list_from(&bytes)?;
            Ok(Found::List {
                provider: Provider::Bioconductor,
                release: Some(release),
                index: Box::new(index),
                searcher: Box::new(searcher),
            })
        }
        Lookup::Archive { mirror, package } => {
            let address = archive_folder_url(mirror, package)
                .ok_or_else(|| format!("\"{package}\" is not a package name"))?;
            let bytes = match get(fetcher, &address, MAX_ARCHIVE, cancel) {
                Ok(b) => b,
                Err(e) if e.contains(" 404") => {
                    return Err(format!(
                        "CRAN's archive has no older version of {package}: it has had one release."
                    ))
                }
                Err(e) => return Err(e),
            };
            let versions = archived_versions(&String::from_utf8_lossy(&bytes), package);
            if versions.is_empty() {
                return Err(format!(
                    "CRAN's archive lists no older version of {package}."
                ));
            }
            Ok(Found::Versions {
                package: package.clone(),
                versions,
            })
        }
        Lookup::Binaries { address } => {
            let bytes = get(fetcher, address, MAX_LIST, cancel)?;
            let (index, _) = list_from(&bytes)?;
            Ok(Found::Binaries {
                versions: index
                    .packages()
                    .iter()
                    .map(|p| (p.name.clone(), p.version.clone()))
                    .collect(),
            })
        }
    }
}

impl SourceLookups {
    pub fn new(fetcher: Arc<dyn Fetcher + Send + Sync>) -> SourceLookups {
        SourceLookups {
            fetcher,
            job: None,
            state: LookupState::Idle,
            page: None,
            waiting: None,
        }
    }

    pub fn for_machine() -> SourceLookups {
        SourceLookups::new(Arc::new(UreqFetcher::new()))
    }

    /// Another service that fetches the same way (its own job and state).
    pub fn sibling(&self) -> SourceLookups {
        let mut s = SourceLookups::new(self.fetcher.clone());
        s.page = self.page.clone();
        s
    }

    pub fn state(&self) -> &LookupState {
        &self.state
    }

    pub fn is_busy(&self) -> bool {
        self.job.is_some() || self.waiting.is_some()
    }

    /// Has the page fetch the files (the browser edition: no threads).
    pub fn use_page_fetch(&mut self, page: Rc<dyn PageFetch>) {
        self.page = Some(page);
    }

    /// Starts a lookup, dropping what an earlier one found. Does nothing while
    /// one is running.
    pub fn start(&mut self, lookup: Lookup) {
        if self.job.is_some() || self.waiting.is_some() {
            return;
        }
        if let Some(page) = &self.page {
            // Bioconductor needs a second file whose address the first one gives
            if matches!(lookup, Lookup::Bioconductor { .. }) {
                self.state = LookupState::Failed(
                    "Bioconductor has no browser builds, so it is not offered here.".into(),
                );
                return;
            }
            let addresses = lookup.addresses();
            for a in &addresses {
                page.start(a);
            }
            self.state = LookupState::Running(lookup.clone());
            self.waiting = Some(Waiting {
                lookup,
                addresses,
                got: HashMap::new(),
            });
            return;
        }
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let fetcher = self.fetcher.clone();
        let flag = cancel.clone();
        let l = lookup.clone();
        // a thread that cannot start (a browser has none) drops `tx`, and the
        // job then ends as failed when it is polled, instead of a crash
        let _ = platform::spawn("rcraft-package-lookup", move || {
            let _ = tx.send(work(&*fetcher, &l, &flag));
        });
        self.job = Some((rx, cancel));
        self.state = LookupState::Running(lookup);
    }

    pub fn cancel(&mut self) {
        if let Some((_, c)) = &self.job {
            c.store(true, Ordering::Relaxed);
        }
        if self.waiting.take().is_some() {
            self.state = LookupState::Idle;
        }
    }

    /// Forgets what was found.
    pub fn clear(&mut self) {
        if self.job.is_none() {
            self.state = LookupState::Idle;
        }
    }

    /// Takes in the worker's answer. Returns whether anything changed.
    pub fn poll(&mut self) -> bool {
        if let (Some(w), Some(page)) = (&mut self.waiting, &self.page) {
            for a in &w.addresses {
                if !w.got.contains_key(a) {
                    if let Some(r) = page.take(a) {
                        w.got.insert(a.clone(), r);
                    }
                }
            }
            if w.got.len() < w.addresses.len() {
                return false;
            }
            if let Some(w) = self.waiting.take() {
                let files = Prefetched(w.got);
                self.state = match work(&files, &w.lookup, &AtomicBool::new(false)) {
                    Ok(found) => LookupState::Done(Box::new(found)),
                    Err(e) => LookupState::Failed(e),
                };
            }
            return true;
        }
        let Some((rx, _)) = &self.job else {
            return false;
        };
        match rx.try_recv() {
            Ok(r) => {
                self.state = match r {
                    Ok(found) => LookupState::Done(Box::new(found)),
                    Err(e) if e.contains("cancelled") => LookupState::Idle,
                    Err(e) => LookupState::Failed(e),
                };
                self.job = None;
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.state = LookupState::Failed("The lookup stopped unexpectedly.".into());
                self.job = None;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_core::platform::Instant;
    use rcraft_rpkg::{Error, Result};
    use std::thread;
    use std::time::Duration;

    const PACKAGES_GZ: &[u8] = include_bytes!("../../rpkg/tests/fixtures/PACKAGES.gz");

    const DESCRIPTION: &str = "Package: madeup\nVersion: 0.3.0.9000\nTitle: A Made-Up Package on GitHub\nImports: fakeone,\n    stats\nLinkingTo: fakethree\nLicense: MIT\nNeedsCompilation: yes\n";

    const CONFIG: &str = "release_version: \"3.20\"\ndevel_version: \"3.21\"\nr_ver_for_bioc_ver:\n    \"3.19\": \"4.4\"\n    \"3.20\": \"4.4\"\n    \"3.21\": \"4.5\"\n";

    const VIEWS: &str = "Package: fakebioc\nVersion: 1.2.0\nTitle: Fake Bioconductor Tools\nImports: limma\n\nPackage: limma\nVersion: 3.60.0\nTitle: Linear Models for Microarray Data\n";

    struct Canned(Vec<(String, Vec<u8>)>);

    impl Fetcher for Canned {
        fn get(
            &self,
            url: &str,
            _max: u64,
            progress: &mut dyn FnMut(u64, Option<u64>) -> Control,
        ) -> Result<Vec<u8>> {
            if progress(0, None) == Control::Cancel {
                return Err(Error::Cancelled);
            }
            self.0
                .iter()
                .find(|(u, _)| u == url)
                .map(|(_, b)| b.clone())
                .ok_or_else(|| Error::Fetch(format!("{url}: the server answered 404")))
        }
    }

    fn served() -> SourceLookups {
        SourceLookups::new(Arc::new(Canned(vec![
            (
                github_description_url("me", "madeup", "HEAD"),
                DESCRIPTION.as_bytes().to_vec(),
            ),
            (
                url(&universe_url("someone"), PACKAGES_PATH),
                PACKAGES_GZ.to_vec(),
            ),
            (BIOC_CONFIG_URL.to_string(), CONFIG.as_bytes().to_vec()),
            (bioc_views_url("3.20"), VIEWS.as_bytes().to_vec()),
            (
                "https://m.org/src/contrib/Archive/fakeone/".to_string(),
                b"<a href=\"fakeone_0.9.tar.gz\">fakeone_0.9.tar.gz</a>  2020-01-02 10:00  1K\n\
                  <a href=\"fakeone_0.10.tar.gz\">fakeone_0.10.tar.gz</a>  2021-01-02 10:00  1K\n"
                    .to_vec(),
            ),
            (
                "https://m.org/src/contrib/Archive/empty/".to_string(),
                b"<html></html>".to_vec(),
            ),
        ])))
    }

    fn finish(s: &mut SourceLookups) {
        let started = Instant::now();
        while s.is_busy() {
            s.poll();
            assert!(started.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_github_description_is_read_into_a_package() {
        let mut s = served();
        s.start(Lookup::GitHub {
            owner: "me".into(),
            repo: "madeup".into(),
            reference: "HEAD".into(),
        });
        finish(&mut s);
        let LookupState::Done(found) = s.state() else {
            panic!("nothing found");
        };
        let Found::Description { provider, package } = &**found else {
            panic!("nothing found");
        };
        assert!(matches!(provider, Provider::GitHub { repo, .. } if repo == "madeup"));
        assert_eq!(package.name, "madeup");
        assert_eq!(package.version, "0.3.0.9000");
        let needs: Vec<String> = package
            .hard_dependencies()
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert_eq!(needs, vec!["fakeone", "stats", "fakethree"]);
    }

    #[test]
    fn a_universe_list_is_read_and_searchable() {
        let mut s = served();
        s.start(Lookup::Universe("someone".into()));
        finish(&mut s);
        let LookupState::Done(found) = s.state() else {
            panic!("nothing found");
        };
        let Found::List {
            index,
            searcher,
            provider,
            release,
        } = &**found
        else {
            panic!("not a list");
        };
        assert_eq!(*provider, Provider::Universe("someone".into()));
        assert_eq!(*release, None);
        assert_eq!(index.len(), 4);
        assert_eq!(searcher.len(), 4);
    }

    #[test]
    fn bioconductor_picks_the_release_for_this_r_and_reads_its_list() {
        let mut s = served();
        s.start(Lookup::Bioconductor {
            r_version: "4.4.3".into(),
        });
        finish(&mut s);
        let LookupState::Done(found) = s.state() else {
            panic!("nothing found");
        };
        let Found::List { index, release, .. } = &**found else {
            panic!("nothing found");
        };
        assert_eq!(release.as_deref(), Some("3.20"));
        assert_eq!(
            index.get("limma").map(|p| p.title.as_str()),
            Some("Linear Models for Microarray Data")
        );
        // an R that Bioconductor has no release for says so
        s.start(Lookup::Bioconductor {
            r_version: "4.9.0".into(),
        });
        finish(&mut s);
        assert!(
            matches!(s.state(), LookupState::Failed(m) if m.contains("no release for R 4.9.0"))
        );
    }

    #[test]
    fn the_archive_lists_older_versions_or_says_there_are_none() {
        let mut s = served().sibling();
        let archive = |package: &str| Lookup::Archive {
            mirror: "https://m.org/".into(),
            package: package.into(),
        };
        assert_eq!(
            archive("fakeone").addresses(),
            vec!["https://m.org/src/contrib/Archive/fakeone/"]
        );
        s.start(archive("fakeone"));
        finish(&mut s);
        let LookupState::Done(found) = s.state() else {
            panic!("nothing found");
        };
        let Found::Versions { package, versions } = &**found else {
            panic!("not versions");
        };
        assert_eq!(package, "fakeone");
        let v: Vec<(&str, Option<&str>)> = versions
            .iter()
            .map(|a| (a.version.as_str(), a.date.as_deref()))
            .collect();
        assert_eq!(
            v,
            vec![("0.10", Some("2021-01-02")), ("0.9", Some("2020-01-02"))]
        );
        s.start(archive("onlyone"));
        finish(&mut s);
        assert!(
            matches!(s.state(), LookupState::Failed(m) if m.contains("no older version of onlyone: it has had one release")),
        );
        s.start(archive("empty"));
        finish(&mut s);
        assert!(matches!(s.state(), LookupState::Failed(m) if m.contains("lists no older")));
        s.start(archive("../x"));
        finish(&mut s);
        assert!(matches!(s.state(), LookupState::Failed(m) if m.contains("not a package name")));
    }

    #[test]
    fn the_binary_list_is_read_from_the_folder_r_names() {
        let address = binary_list_address("https://m.org/", "/bin/windows/contrib/4.4");
        assert_eq!(
            address.as_deref(),
            Some("https://m.org/bin/windows/contrib/4.4/PACKAGES.gz")
        );
        assert_eq!(
            binary_list_address("https://m.org", " /bin/macosx/big-sur-arm64/contrib/4.5/\n")
                .as_deref(),
            Some("https://m.org/bin/macosx/big-sur-arm64/contrib/4.5/PACKAGES.gz")
        );
        for bad in [
            "",
            "src/contrib",
            "/bin/../x",
            "/bin/a b",
            "/bin/x?y=1",
            "http://e.org/bin",
        ] {
            assert_eq!(binary_list_address("https://m.org", bad), None, "{bad}");
        }
        let mut s = SourceLookups::new(Arc::new(Canned(vec![(
            "https://m.org/bin/windows/contrib/4.4/PACKAGES.gz".to_string(),
            PACKAGES_GZ.to_vec(),
        )])));
        s.start(Lookup::Binaries {
            address: address.unwrap_or_default(),
        });
        finish(&mut s);
        let LookupState::Done(found) = s.state() else {
            panic!("nothing found");
        };
        let Found::Binaries { versions } = &**found else {
            panic!("not binaries");
        };
        assert_eq!(versions.len(), 4);
        assert!(versions.iter().all(|(n, v)| !n.is_empty() && !v.is_empty()));
    }

    #[test]
    fn a_missing_repository_is_a_failure_in_words() {
        let mut s = served();
        s.start(Lookup::GitHub {
            owner: "me".into(),
            repo: "nothere".into(),
            reference: "HEAD".into(),
        });
        finish(&mut s);
        assert!(
            matches!(s.state(), LookupState::Failed(m) if m.contains("404") && m.contains("Check the owner")),
        );
        // the addresses are said before asking
        let a = Lookup::Universe("ropensci".into()).addresses();
        assert_eq!(
            a,
            vec!["https://ropensci.r-universe.dev/src/contrib/PACKAGES.gz"]
        );
    }

    /// The browser edition: the page fetches the file, a frame later the lookup
    /// is answered from it, with no thread.
    #[test]
    fn a_page_fetched_universe_list_is_found_without_a_thread() {
        use std::cell::RefCell;

        type Files = Rc<RefCell<HashMap<String, std::result::Result<Vec<u8>, String>>>>;
        struct Page(Files);
        impl PageFetch for Page {
            fn start(&self, _url: &str) {}
            fn take(&self, url: &str) -> Option<std::result::Result<Vec<u8>, String>> {
                self.0.borrow_mut().remove(url)
            }
        }
        let files = Rc::new(RefCell::new(HashMap::new()));
        let mut s = SourceLookups::new(Arc::new(rcraft_rpkg::refresh::Offline));
        s.use_page_fetch(Rc::new(Page(files.clone())));
        s.start(Lookup::Universe("someone".into()));
        assert!(s.is_busy());
        assert!(!s.poll());
        let address = Lookup::Universe("someone".into()).addresses().remove(0);
        files.borrow_mut().insert(address, Ok(PACKAGES_GZ.to_vec()));
        assert!(s.poll());
        assert!(!s.is_busy());
        assert!(matches!(s.state(), LookupState::Done(f) if matches!(**f, Found::List { .. })));
        // a failed file is a message
        s.clear();
        s.start(Lookup::Universe("someone".into()));
        let address = Lookup::Universe("someone".into()).addresses().remove(0);
        files.borrow_mut().insert(address, Err("blocked".into()));
        assert!(s.poll());
        assert!(matches!(s.state(), LookupState::Failed(m) if m.contains("blocked")));
        // Bioconductor is not offered
        s.clear();
        s.start(Lookup::Bioconductor {
            r_version: "4.6.0".into(),
        });
        assert!(matches!(s.state(), LookupState::Failed(_)));
    }
}
