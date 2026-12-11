//! P8.5.2: the network [`Fetcher`](crate::refresh::Fetcher), one side per
//! platform (part of the platform seam, `cargo xtask platform`).
//!
//! Desktop downloads with `ureq` and rustls (`http_desktop.rs`). A browser
//! fetches through the page instead, which answers later rather than at
//! once, and rustls does not build there; its stand-in is `http_web.rs`.

#[cfg(not(target_arch = "wasm32"))]
#[path = "http_desktop.rs"]
mod imp;

#[cfg(target_arch = "wasm32")]
#[path = "http_web.rs"]
mod imp;

pub use imp::*;
