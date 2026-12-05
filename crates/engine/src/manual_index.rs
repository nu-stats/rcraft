//! The manual's index, as two pages of the Help window: by volume, each
//! volume's terms from A to Z under its code (`[D] Data`), and every term from
//! A to Z with its volume's code after it, as Stata's combined index has it.
//! Each term links to the page it is on.
//!
//! The terms are the ones the PDF's index has (`manual_pdf`): each volume's
//! title; a guide page's title, headings and words in bold; an entry's title.
//! A test checks that the two indexes hold the same terms.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::manual::{self, Block, Page, Span};
use crate::manual_ref::{self, Holds, VOLUMES};

/// The index by volume: its page's name. The contents page links to it.
pub const BY_VOLUME: &str = "manual-index";
/// The index from A to Z: its page's name.
pub const A_TO_Z: &str = "manual-index-az";

/// A line of the index: a term, the volume it is in, and the pages it is
/// on, by name, in the manual's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub term: String,
    /// The volume's code: `D` for `[D]`.
    pub volume: &'static str,
    pub pages: Vec<&'static str>,
}

/// Whether a page is one of the index's own.
pub fn is_index(slug: &str) -> bool {
    slug == BY_VOLUME || slug == A_TO_Z
}

fn plain_text(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| match s {
            Span::Text(t) | Span::Bold(t) | Span::Code(t) => t.as_str(),
            Span::Link { text, .. } => text.as_str(),
        })
        .collect()
}

/// A term as the index lists it: trimmed, and with no brackets, which a
/// link's words cannot hold.
fn cleaned(term: &str) -> Option<String> {
    let t = term.trim();
    (!t.is_empty() && !t.contains(['[', ']'])).then(|| t.to_string())
}

/// The terms of one page, as the PDF's index takes them: the title (on the
/// contents page, "About this manual"); on a guide's page every heading and
/// the words in bold too.
fn page_terms(page: &Page, guide: bool) -> Vec<String> {
    let contents_page = page.slug == manual::CONTENTS;
    let blocks = manual::parse(page.text);
    let mut terms = Vec::new();
    for (k, block) in blocks.iter().enumerate() {
        match block {
            Block::Heading(level, _)
                if contents_page
                    && *level > 1
                    && matches!(blocks.get(k + 1), Some(Block::Item(..))) => {}
            Block::Heading(level, spans) => {
                if *level == 1 || guide {
                    let text = if *level == 1 && contents_page {
                        "About this manual".to_string()
                    } else {
                        plain_text(spans)
                    };
                    terms.push(text.trim_start_matches("The ").to_string());
                }
            }
            Block::Item(_, _) if contents_page => {}
            Block::Paragraph(spans) | Block::Item(_, spans) if guide => {
                for s in spans {
                    if let Span::Bold(t) = s {
                        terms.push(t.trim_end_matches([':', '.', ',']).to_string());
                    }
                }
            }
            _ => {}
        }
    }
    terms
}

/// The key a term sorts by: from its first letter or digit, in lower case.
fn sort_key(term: &str) -> String {
    term.trim_start_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// The letter a term is listed under.
fn letter_of(term: &str) -> String {
    match term.chars().find(|c| c.is_alphanumeric()) {
        Some(c) if c.is_ascii_digit() => "0–9".into(),
        Some(c) => c.to_uppercase().collect(),
        None => "Symbols".into(),
    }
}

/// Every line of the index, from A to Z, a term in several volumes once for
/// each, in the volumes' order.
pub fn entries() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        // by (key, term, volume's place): the pages, in the manual's order
        let mut found: BTreeMap<(String, String, usize), Vec<&'static str>> = BTreeMap::new();
        let mut add = |term: &str, place: usize, slug: &'static str| {
            let Some(term) = cleaned(term) else { return };
            let pages = found.entry((sort_key(&term), term, place)).or_default();
            if !pages.contains(&slug) {
                pages.push(slug);
            }
        };
        for (place, v) in VOLUMES.iter().enumerate() {
            let Some((own, entries)) = manual_ref::volume_pages(v.code) else {
                continue;
            };
            add(v.title, place, own.slug);
            match v.holds {
                Holds::Guide(slugs) => {
                    for slug in slugs {
                        // the guides' pages, never through `manual::page`,
                        // which lists these pages too
                        if let Some(p) = manual::PAGES.iter().find(|p| p.slug == *slug) {
                            for t in page_terms(p, true) {
                                add(&t, place, p.slug);
                            }
                        }
                    }
                }
                _ => {
                    for p in entries {
                        for t in page_terms(p, false) {
                            add(&t, place, p.slug);
                        }
                    }
                }
            }
        }
        found
            .into_iter()
            .map(|((_, term, place), pages)| Entry {
                term,
                volume: VOLUMES.get(place).map_or("", |v| v.code),
                pages,
            })
            .collect()
    })
}

/// A page's title by its name, from the guides and the volumes.
fn title_of(slug: &str) -> &'static str {
    if slug == manual::CONTENTS {
        return "About this manual";
    }
    manual::PAGES
        .iter()
        .chain(manual_ref::pages())
        .find(|p| p.slug == slug)
        .map_or("", |p| p.title)
}

/// One line of the index as a list item: the term as a link when it is on
/// one page, else the term and a link to each page; `tag` adds its volume.
fn line(e: &Entry, tag: bool) -> String {
    // the tag's code is a link to its volume, inside brackets of plain text
    // (a link's words hold no brackets): `[` `D` `]`
    let tag = match manual_ref::volume(e.volume).filter(|_| tag) {
        Some(v) => format!(" [[{}]({})]", v.code, v.slug()),
        None => String::new(),
    };
    match e.pages.as_slice() {
        [one] => format!("- [{}]({one}){tag}\n", e.term),
        pages => {
            let links: Vec<String> = pages
                .iter()
                .map(|p| format!("[{}]({p})", title_of(p)))
                .collect();
            format!("- {}{tag}: {}\n", e.term, links.join(", "))
        }
    }
}

fn by_volume_text() -> String {
    let mut t = format!(
        "# Index by volume\n\n\
         Every term in the manual, under the volume it is in, each volume's from A to Z. \
         Click a term to open its page. The same terms from A to Z, with their volume: \
         [Index A to Z]({A_TO_Z}). Back to the [contents]({}).\n\n",
        manual::CONTENTS
    );
    let all = entries();
    for v in VOLUMES {
        let mine: Vec<&Entry> = all.iter().filter(|e| e.volume == v.code).collect();
        if mine.is_empty() {
            continue;
        }
        t.push_str(&format!(
            "## {}\n\n[{}] [{}]({}), {} terms.\n\n",
            v.label(),
            v.code,
            v.title,
            v.slug(),
            mine.len()
        ));
        for e in mine {
            t.push_str(&line(e, false));
        }
        t.push('\n');
    }
    t
}

fn a_to_z_text() -> String {
    let mut t = format!(
        "# Index A to Z\n\n\
         Every term in the manual from A to Z, with the volume it is in, as `[D]` for \
         [D] Data. Click a term to open its page. The same terms by volume: \
         [Index by volume]({BY_VOLUME}). Back to the [contents]({}).\n\n",
        manual::CONTENTS
    );
    let mut letter = String::new();
    for e in entries() {
        let first = letter_of(&e.term);
        if first != letter {
            if !letter.is_empty() {
                t.push('\n');
            }
            t.push_str(&format!("## {first}\n\n"));
            letter = first;
        }
        t.push_str(&line(e, true));
    }
    t
}

/// The index's two pages: by volume, then A to Z.
pub fn pages() -> &'static [Page] {
    static PAGES: OnceLock<Vec<Page>> = OnceLock::new();
    PAGES.get_or_init(|| {
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        vec![
            Page {
                slug: BY_VOLUME,
                title: "Index by volume",
                text: leak(by_volume_text()),
            },
            Page {
                slug: A_TO_Z,
                title: "Index A to Z",
                text: leak(a_to_z_text()),
            },
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::{resolve, Target};

    #[test]
    fn every_line_names_a_volume_and_links_to_pages_that_exist() {
        let all = entries();
        assert!(all.len() > 200, "{}", all.len());
        for e in all {
            assert!(VOLUMES.iter().any(|v| v.code == e.volume), "{e:?}");
            assert!(!e.pages.is_empty(), "{e:?}");
            for p in &e.pages {
                assert!(manual::page(p).is_some(), "{e:?}");
            }
        }
        // every volume has terms; each volume's title is one of its terms
        for v in VOLUMES {
            assert!(
                all.iter().any(|e| e.volume == v.code && e.term == v.title),
                "{}",
                v.code
            );
        }
        // sorted from A to Z, case aside
        let keys: Vec<String> = all.iter().map(|e| sort_key(&e.term)).collect();
        assert!(keys.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn the_two_pages_link_every_term_and_each_other() {
        for p in pages() {
            assert!(manual::page(p.slug).is_some(), "{}", p.slug);
            let blocks = manual::parse(p.text);
            let mut links = 0;
            for b in &blocks {
                let spans = match b {
                    Block::Heading(_, s) | Block::Paragraph(s) | Block::Item(_, s) => s,
                    _ => continue,
                };
                for s in spans {
                    if let Span::Link { text, target } = s {
                        assert!(
                            matches!(resolve(target), Some(Target::Page(_))),
                            "{text} -> {target} on {}",
                            p.slug
                        );
                        links += 1;
                    }
                }
            }
            assert!(links >= entries().len(), "{}: {links} links", p.slug);
        }
        let by_volume = manual::page(BY_VOLUME).unwrap().text;
        let a_to_z = manual::page(A_TO_Z).unwrap().text;
        assert!(by_volume.contains(&format!("({A_TO_Z})")));
        assert!(a_to_z.contains(&format!("({BY_VOLUME})")));
        // by volume: each volume's heading, in order
        let places: Vec<usize> = VOLUMES
            .iter()
            .map(|v| by_volume.find(&format!("## {}\n", v.label())).unwrap())
            .collect();
        assert!(places.windows(2).all(|w| w[0] < w[1]));
        // A to Z: a term with its volume's code after it, as Stata's
        // combined index has it
        assert!(
            a_to_z.contains("- [Data](vol-d) [[D](vol-d)]"),
            "{a_to_z:.2000}"
        );
        // the tag reads as `[D]`, its code a link to the volume
        let line = manual::parse("- [Data](vol-d) [[D](vol-d)]");
        assert_eq!(
            line,
            vec![Block::Item(
                None,
                vec![
                    Span::Link {
                        text: "Data".into(),
                        target: "vol-d".into()
                    },
                    Span::Text(" [".into()),
                    Span::Link {
                        text: "D".into(),
                        target: "vol-d".into()
                    },
                    Span::Text("]".into()),
                ]
            )]
        );
        assert!(a_to_z.contains("## A\n"));
    }

    #[test]
    fn the_contents_page_links_to_the_index() {
        let contents = manual::page(manual::CONTENTS).unwrap().text;
        assert!(contents.contains(&format!("({BY_VOLUME})")));
        assert!(contents.contains(&format!("({A_TO_Z})")));
        // and lists every volume as the PDF's title page does, its code and
        // its title each a link to the volume
        for v in VOLUMES {
            let row = format!("- [[{}]({s})] [{}]({s})\n", v.code, v.title, s = v.slug());
            assert!(contents.contains(&row), "{row}");
        }
    }
}
