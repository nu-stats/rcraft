//! The browser edition's stand-in for [`UreqFetcher`] (P8.5.1). A browser
//! downloads through its own `fetch`, which answers later rather than at
//! once; until that lands (P8.5's package phase), every download in the
//! browser fails with a plain message instead of starting.

use crate::refresh::{Control, Fetcher};
use crate::{Error, Result};

/// Downloads nothing yet: see the module notes.
#[derive(Debug, Default)]
pub struct UreqFetcher;

impl UreqFetcher {
    pub fn new() -> UreqFetcher {
        UreqFetcher
    }
}

impl Fetcher for UreqFetcher {
    fn get(
        &self,
        url: &str,
        _max_bytes: u64,
        _progress: &mut dyn FnMut(u64, Option<u64>) -> Control,
    ) -> Result<Vec<u8>> {
        Err(Error::Fetch(format!(
            "{url}: downloads do not work in the browser edition yet"
        )))
    }
}
