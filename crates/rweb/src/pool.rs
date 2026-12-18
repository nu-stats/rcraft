#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
//! P8.5 phase 5a: the R helpers, the parts that need no browser.
//!
//! A job that splits cleanly (the replicates of a bootstrap) is handed over
//! by the user's R (`pool.R`) as a file of chunks. RCraft copies it to helper
//! Rs, which are other copies of webR, each in a Web Worker of its own, and
//! hands out the chunks one at a time to whichever helper is free, so a slow
//! chunk never holds the others up. The answer for a chunk does not depend
//! on which helper ran it, so the result is the same for any number of
//! helpers. This file holds the arithmetic and the helpers' reply lines; the
//! workers themselves are in `pool_rt.rs`.

/// Most helpers the pool starts (the plan's limit: each takes about 70 MB).
pub(crate) const MAX_HELPERS: usize = 8;

/// How many helpers to start: one fewer than the computer's cores, at most
/// [`MAX_HELPERS`]. `asked` (the page's `?helpers=` setting, for trying the
/// pool out) overrides the cores. 0 means "no pool": one core has none to
/// spare.
pub(crate) fn helper_count(cores: Option<u32>, asked: Option<usize>) -> usize {
    if let Some(n) = asked {
        return n.min(MAX_HELPERS);
    }
    let spare = cores.unwrap_or(1).saturating_sub(1) as usize;
    spare.min(MAX_HELPERS)
}

/// The `helpers` setting of a page address' query (`?helpers=4`).
pub(crate) fn asked_helpers(search: &str) -> Option<usize> {
    search
        .trim_start_matches('?')
        .split('&')
        .find_map(|pair| pair.strip_prefix("helpers="))
        .and_then(|n| n.parse().ok())
}

/// What a helper R said about its work (one line each).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reply {
    /// The job's data is in.
    Loaded,
    /// Chunk `n` is done, after so many seconds of R's own time.
    Done(usize, f64),
    /// Chunk `n` failed, and why.
    Failed(usize, String),
    /// Its answers are written.
    Saved,
}

/// Reads one line a helper R printed; `None` for anything else (R's banner,
/// printed text). Only a line that starts with the pool's `token` counts.
pub(crate) fn parse_reply(token: &str, line: &str) -> Option<Reply> {
    let rest = line.trim_end().strip_prefix(token)?.strip_prefix(' ')?;
    let (word, tail) = rest.split_once(' ').unwrap_or((rest, ""));
    match word {
        "LOADED" => Some(Reply::Loaded),
        "SAVED" => Some(Reply::Saved),
        "DONE" => {
            let (n, secs) = tail.trim().split_once(' ').unwrap_or((tail.trim(), "0"));
            Some(Reply::Done(
                n.parse().ok()?,
                secs.trim().parse().unwrap_or(0.0),
            ))
        }
        "FAIL" => {
            let (n, why) = tail.split_once(' ').unwrap_or((tail, ""));
            Some(Reply::Failed(
                n.trim().parse().ok()?,
                why.trim().to_string(),
            ))
        }
        _ => None,
    }
}

/// The chunks still to be handed out, in order.
#[derive(Debug, Default)]
pub(crate) struct Queue(std::collections::VecDeque<usize>);

impl Queue {
    /// Chunks 1 to `count`.
    pub(crate) fn new(count: usize) -> Queue {
        Queue((1..=count).collect())
    }

    /// The next chunk, if any is left.
    pub(crate) fn next(&mut self) -> Option<usize> {
        self.0.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_fewer_helper_than_the_cores_and_at_most_eight() {
        assert_eq!(helper_count(Some(24), None), 8);
        assert_eq!(helper_count(Some(9), None), 8);
        assert_eq!(helper_count(Some(8), None), 7);
        assert_eq!(helper_count(Some(4), None), 3);
        assert_eq!(helper_count(Some(2), None), 1);
        // a single core, or a browser that does not say, has none to spare
        assert_eq!(helper_count(Some(1), None), 0);
        assert_eq!(helper_count(Some(0), None), 0);
        assert_eq!(helper_count(None, None), 0);
        // the page's own setting wins, still at most eight
        assert_eq!(helper_count(Some(24), Some(1)), 1);
        assert_eq!(helper_count(Some(2), Some(4)), 4);
        assert_eq!(helper_count(Some(24), Some(40)), 8);
        assert_eq!(helper_count(Some(24), Some(0)), 0);
    }

    #[test]
    fn the_page_address_can_set_the_helpers() {
        assert_eq!(asked_helpers("?helpers=4"), Some(4));
        assert_eq!(asked_helpers("?a=1&helpers=2&b=3"), Some(2));
        assert_eq!(asked_helpers("?helpers=many"), None);
        assert_eq!(asked_helpers("?helper=2"), None);
        assert_eq!(asked_helpers(""), None);
    }

    #[test]
    fn helper_lines_are_read_only_with_the_pools_token() {
        let t = "rcraftpool";
        assert_eq!(parse_reply(t, "rcraftpool LOADED"), Some(Reply::Loaded));
        assert_eq!(parse_reply(t, "rcraftpool SAVED\r"), Some(Reply::Saved));
        assert_eq!(
            parse_reply(t, "rcraftpool DONE 7"),
            Some(Reply::Done(7, 0.0))
        );
        assert_eq!(
            parse_reply(t, "rcraftpool DONE 12 0.0425"),
            Some(Reply::Done(12, 0.0425))
        );
        assert_eq!(
            parse_reply(t, "rcraftpool FAIL 3 object 'x' not found"),
            Some(Reply::Failed(3, "object 'x' not found".into()))
        );
        assert_eq!(
            parse_reply(t, "rcraftpool FAIL 3"),
            Some(Reply::Failed(3, String::new()))
        );
        // R's banner, printed text, another token, a broken line
        assert_eq!(parse_reply(t, "R version 4.6.0"), None);
        assert_eq!(parse_reply(t, "other DONE 7"), None);
        assert_eq!(parse_reply(t, "rcraftpoolDONE 7"), None);
        assert_eq!(parse_reply(t, "rcraftpool DONE x"), None);
        assert_eq!(parse_reply(t, "rcraftpool WHAT 7"), None);
        assert_eq!(parse_reply(t, "rcraftpool FAIL x oops"), None);
        assert_eq!(parse_reply(t, ""), None);
    }

    #[test]
    fn chunks_are_handed_out_once_each_in_order() {
        let mut q = Queue::new(3);
        assert_eq!(q.next(), Some(1));
        assert_eq!(q.next(), Some(2));
        assert_eq!(q.next(), Some(3));
        assert_eq!(q.next(), None);
        assert_eq!(Queue::new(0).next(), None);
    }
}
