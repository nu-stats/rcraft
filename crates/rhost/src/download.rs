//! P8.5.2: the portable R download's network half, one side per platform
//! (part of the platform seam, `cargo xtask platform`).
//!
//! Desktop downloads with `ureq` (HTTPS through rustls). A browser never
//! downloads R: webR brings its own, and rustls does not build there.

use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::{
    io::{Read, Write},
    time::Duration,
};

use crate::portable::{Control, Pin, PortableError};

#[cfg(target_arch = "wasm32")]
pub(crate) fn fetch_to(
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

/// Downloads `pin` into the file `part`, checking its size as it comes.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn fetch_to(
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
    let mut buf = vec![0u8; crate::portable::CHUNK];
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
