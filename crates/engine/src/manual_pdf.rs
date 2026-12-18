//! RCraft's manuals as PDFs (P2A.10), laid out by RCraft's own writer
//! (`rcraft_report::pdf`), with no LaTeX and no other program:
//!
//! - the RCraft manual, in volumes as Stata's manuals are
//!   ([`crate::manual_ref`]): the two guides from their pages
//!   ([`crate::manual`]), and an entry for every dialog and Stata command, each
//!   from a new page under a running head of its volume and title. It has
//!   contents, bookmarks, links from each list of entries to the entries, one
//!   index of the guides' headings and bold names and every entry's title, and
//!   the pictures. The whole manual prints as one PDF, or one volume alone;
//! - a package's reference manual, from R's own help text for each topic
//!   (`rcodegen::package_manual`), with the RCraft, R and package versions on
//!   its title page, and under each function the RCraft dialogs whose code
//!   calls it (from each dialog's help page, `rcodegen::dialog_help`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use rcraft_rcodegen::dialog_help::for_spec;
use rcraft_rcodegen::package_manual::Manual;
pub use rcraft_report::pdf::Face as PdfFace;
pub use rcraft_report::pdf::Written;
use rcraft_report::pdf::{
    self, Document, Grid, Heading, Item, ManualTopic, PackageManual, Para, Picture, Run, Style,
};

use crate::manual::{self, Block, Page, Span, Target};
use crate::manual_ref::{self, Holds, Volume, VOLUMES};

/// RCraft's version, shown on the manuals' title pages.
pub const RCRAFT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The file name a manual is saved as by default.
pub fn file_name(package: Option<&str>) -> String {
    match package {
        Some(p) => format!("{p}-reference-manual.pdf"),
        None => "RCraft-manual.pdf".to_string(),
    }
}

/// A line of the manual as runs, with the words in bold as index terms.
fn runs_of(spans: &[Span], terms: &mut Vec<String>) -> Vec<Run> {
    spans
        .iter()
        .map(|s| match s {
            Span::Text(t) => Run::plain(t.clone()),
            Span::Bold(t) => {
                terms.push(t.trim_end_matches([':', '.', ',']).to_string());
                Run::bold(t.clone())
            }
            Span::Code(t) => Run::mono(t.clone()),
            Span::Link { text, target } => {
                // a link to R's help names a function: in the mono font
                if target.starts_with("help:") {
                    Run::mono(text.clone())
                } else {
                    Run::plain(text.clone())
                }
            }
        })
        .collect()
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

/// The page a line links to, when it holds exactly one link and that link is
/// to a page of the manual: a click anywhere on the line goes there.
fn page_link(spans: &[Span]) -> Option<String> {
    let mut links = spans.iter().filter_map(|s| match s {
        Span::Link { target, .. } => Some(target),
        _ => None,
    });
    let target = links.next()?;
    if links.next().is_some() {
        return None;
    }
    match manual::resolve(target)? {
        Target::Page(slug) => Some(slug.to_string()),
        Target::Help(_) | Target::Web(_) => None,
    }
}

/// Where a picture comes from when the program does not hold it: its PNG by name.
pub type Brought<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// One page of the manual as items: its title a level 2 heading under its
/// volume, from a new page, that links can go to; its sections level 3.
/// A guide's page gives the index its headings and the words in bold; an
/// entry gives only its title, so the index is not a list of "Options".
fn page_items(page: &Page, guide: bool, brought: Brought, body: &mut Vec<Item>) {
    let contents_page = page.slug == manual::CONTENTS;
    let blocks = manual::parse(page.text);
    for (k, block) in blocks.iter().cloned().enumerate() {
        let mut terms: Vec<String> = Vec::new();
        let mut bold: Vec<String> = Vec::new();
        match block {
            // on the contents page, a heading over a list of pages has nothing
            // under it once the list is left out
            Block::Heading(level, _)
                if contents_page
                    && level > 1
                    && matches!(blocks.get(k + 1), Some(Block::Item(..))) => {}
            Block::Heading(level, spans) => {
                let text = if level == 1 && contents_page {
                    "About this manual".to_string()
                } else {
                    plain_text(&spans)
                };
                if level == 1 || guide {
                    terms.push(text.trim_start_matches("The ").to_string());
                }
                body.push(Item::Heading(Heading {
                    level: (level + 1).min(3),
                    text,
                    in_contents: level == 1,
                    new_page: level == 1,
                    anchor: (level == 1).then(|| page.slug.to_string()),
                }));
            }
            // a guide's words in bold are indexed on the page each is drawn on
            Block::Paragraph(spans) => {
                let runs = runs_of(&spans, &mut bold);
                body.push(Item::Paragraph(Para {
                    link: page_link(&spans),
                    index: if guide {
                        std::mem::take(&mut bold)
                    } else {
                        Vec::new()
                    },
                    ..Para::new(runs)
                }));
            }
            // the contents page's list of pages is the PDF's own contents
            Block::Item(_, _) if contents_page => {}
            Block::Item(number, spans) => {
                let runs = runs_of(&spans, &mut bold);
                body.push(Item::Paragraph(Para {
                    bullet: Some(number.map_or("•".to_string(), |n| format!("{n}."))),
                    link: page_link(&spans),
                    index: if guide {
                        std::mem::take(&mut bold)
                    } else {
                        Vec::new()
                    },
                    ..Para::new(runs)
                }));
            }
            Block::Code(text) => body.push(Item::Code(text)),
            Block::Picture { alt, name } => body.push(Item::Picture(Picture {
                png: manual::picture(&name)
                    .map(|p| p.png.to_vec())
                    .filter(|png| !png.is_empty())
                    .or_else(|| brought(name.strip_prefix("images/").unwrap_or(&name)))
                    .unwrap_or_default(),
                caption: alt,
            })),
        }
        body.extend(
            terms
                .into_iter()
                .filter(|t| !t.trim().is_empty())
                .map(Item::IndexTerm),
        );
    }
}

/// A volume as items: its title page (what it holds, and a link to each
/// chapter or entry), then each chapter or entry from a new page, under a
/// running head of the volume and the entry.
fn volume_items(v: &Volume, brought: Brought, body: &mut Vec<Item>) {
    let pages: Vec<&'static Page> = match v.holds {
        Holds::Guide(slugs) => slugs.iter().filter_map(|s| manual::page(s)).collect(),
        _ => manual_ref::volume_pages(v.code).map_or(Vec::new(), |(_, entries)| entries),
    };
    let guide = matches!(v.holds, Holds::Guide(_));
    body.push(Item::RunningHead(String::new(), String::new()));
    // every term in the volume is listed in the index under its code: `[D]`
    body.push(Item::IndexTag {
        tag: v.code.to_string(),
        anchor: Some(v.slug()),
    });
    body.push(Item::Heading(Heading {
        level: 1,
        text: v.label(),
        in_contents: true,
        new_page: true,
        anchor: Some(v.slug()),
    }));
    body.push(Item::IndexTerm(v.title.to_string()));
    body.push(Item::Paragraph(Para::new(vec![Run::plain(v.about)])));
    // the Stata commands are too many to list twice: the contents list them
    if !matches!(v.holds, Holds::Stata) {
        for p in &pages {
            let title = if p.slug == manual::CONTENTS {
                "About this manual"
            } else {
                p.title
            };
            body.push(Item::Paragraph(Para {
                bullet: Some("•".into()),
                link: Some(p.slug.to_string()),
                ..Para::new(vec![Run::plain(title)])
            }));
        }
    } else {
        body.push(Item::Paragraph(Para::new(vec![Run::plain(format!(
            "It has {} entries, one for each command, in the order of the contents.",
            pages.len()
        ))])));
    }
    for p in pages {
        let title = if p.slug == manual::CONTENTS {
            "About this manual"
        } else {
            p.title
        };
        body.push(Item::RunningHead(v.label(), title.to_string()));
        page_items(p, guide, brought, body);
    }
}

/// The title page: the name, what RCraft is, its version, and the volumes.
fn front_matter(title: &str, volumes: &[&Volume]) -> Vec<Item> {
    let mut front = vec![
        Item::Paragraph(Para {
            style: Style::Title,
            runs: vec![Run::bold(title)],
            ..Para::default()
        }),
        Item::Paragraph(Para {
            style: Style::Subtitle,
            runs: vec![Run::plain(
                "Menus, dialogs and a command window for R, which RCraft runs as a separate program.",
            )],
            ..Para::default()
        }),
        Item::Paragraph(Para::new(vec![Run::italic(format!(
            "For RCraft {RCRAFT_VERSION}"
        ))])),
    ];
    // the volumes, a code and a title to a row, as a table without rules,
    // each a link to the volume
    let mut list = Grid::new(volumes.len(), 2);
    list.grid = false;
    list.widths = vec![1.0, 6.0];
    for (k, v) in volumes.iter().enumerate() {
        if let Some(c) = list.cell_mut(k, 0) {
            c.text = format!("[{}]", v.code);
            c.bold = true;
            c.link = Some(v.slug());
        }
        if let Some(c) = list.cell_mut(k, 1) {
            c.text = v.title.to_string();
            c.link = Some(v.slug());
        }
    }
    front.push(Item::Table(list));
    front.push(Item::Paragraph(Para {
        style: Style::Small,
        runs: vec![Run::plain(
            "RCraft is not made or endorsed by the R Foundation, Posit or StataCorp. \
             The volumes follow the way Stata's manuals are organised; every word is RCraft's own. \
             The same pages are in RCraft's Help window (Help > RCraft manual).",
        )],
        ..Para::default()
    }));
    front
}

/// The whole RCraft manual as a document: a title page, the contents, every
/// volume, and one index of them all.
pub fn rcraft_manual_document() -> Document {
    rcraft_manual_document_with(&|_| None)
}

/// The whole manual as a document, its pictures taken from `brought` when the
/// program does not hold them (the browser edition fetches them).
pub fn rcraft_manual_document_with(brought: Brought) -> Document {
    let volumes: Vec<&Volume> = VOLUMES.iter().collect();
    let mut body = Vec::new();
    for v in &volumes {
        volume_items(v, brought, &mut body);
    }
    Document {
        title: "RCraft manual".into(),
        front: front_matter("RCraft manual", &volumes),
        body,
        contents: true,
        index: true,
    }
}

/// One volume of the manual as a document, with its own contents and index;
/// `None` for a code that names no volume. Links to other volumes are left
/// as plain text.
pub fn volume_document(code: &str) -> Option<Document> {
    volume_document_with(code, &|_| None)
}

/// One volume as a document, with pictures from `brought` (see
/// [`rcraft_manual_document_with`]).
pub fn volume_document_with(code: &str, brought: Brought) -> Option<Document> {
    let v = manual_ref::volume(code)?;
    let mut body = Vec::new();
    volume_items(v, brought, &mut body);
    let title = format!("RCraft manual {}", v.label());
    Some(Document {
        front: front_matter(&title, &[v]),
        title,
        body,
        contents: true,
        index: true,
    })
}

/// The whole RCraft manual as a PDF.
pub fn rcraft_manual() -> Result<Written, String> {
    pdf::write(&rcraft_manual_document())
}

/// The whole RCraft manual as a PDF, with pictures from `brought`.
pub fn rcraft_manual_with(brought: Brought) -> Result<Written, String> {
    pdf::write(&rcraft_manual_document_with(brought))
}

/// One volume of the manual as a PDF.
pub fn volume_manual(code: &str) -> Result<Written, String> {
    volume_manual_with(code, &|_| None)
}

/// One volume as a PDF, with pictures from `brought`.
pub fn volume_manual_with(code: &str, brought: Brought) -> Result<Written, String> {
    let doc = volume_document_with(code, brought)
        .ok_or_else(|| format!("The manual has no volume [{code}]."))?;
    pdf::write(&doc)
}

/// The file name one volume is saved as by default (`RCraft-manual-D.pdf`).
pub fn volume_file_name(code: &str) -> String {
    format!("RCraft-manual-{code}.pdf")
}

/// Packages every R session has attached, whose functions the dialogs call
/// without `package::`.
const ATTACHED: &[&str] = &[
    "base",
    "stats",
    "utils",
    "graphics",
    "grDevices",
    "methods",
    "datasets",
];

/// Which dialogs call each function: by `(package, name)` for a call written
/// `package::name`, by `("", name)` for a bare call, each with the dialog's
/// menu path and the packages it needs.
type CallMap = BTreeMap<(String, String), Vec<(String, Vec<String>)>>;

fn calls() -> &'static CallMap {
    static CALLS: OnceLock<CallMap> = OnceLock::new();
    CALLS.get_or_init(|| {
        let mut map: CallMap = BTreeMap::new();
        for spec in rcraft_catalog::all_specs() {
            let help = for_spec(spec);
            let mut needs = help.needs.clone();
            if let Some((_, more)) = &help.other_style {
                needs.extend(more.iter().cloned());
            }
            for f in &help.functions {
                let key = match f.split_once("::") {
                    Some((p, n)) => (p.to_string(), n.trim_start_matches(':').to_string()),
                    None => (String::new(), f.clone()),
                };
                map.entry(key)
                    .or_default()
                    .push((help.menu.clone(), needs.clone()));
            }
        }
        map
    })
}

/// The RCraft dialogs whose code calls a topic of `package` (any of its
/// names), as menu paths, sorted.
pub fn dialogs_for(package: &str, names: &[String]) -> Vec<String> {
    let map = calls();
    let mut out = BTreeSet::new();
    for name in names {
        if let Some(found) = map.get(&(package.to_string(), name.clone())) {
            out.extend(found.iter().map(|(menu, _)| menu.clone()));
        }
        if let Some(found) = map.get(&(String::new(), name.clone())) {
            for (menu, needs) in found {
                if ATTACHED.contains(&package) || needs.iter().any(|n| n == package) {
                    out.insert(menu.clone());
                }
            }
        }
    }
    out.into_iter().collect()
}

/// A package's manual as R gave it, with each topic's dialogs.
pub fn package_manual_of(m: &Manual) -> PackageManual {
    PackageManual {
        package: m.package.clone(),
        version: m.version.clone(),
        title: m.title.clone(),
        r_version: m.r_version.clone(),
        rcraft_version: RCRAFT_VERSION.to_string(),
        topics: m
            .topics
            .iter()
            .map(|t| {
                let mut names = vec![t.name.clone()];
                names.extend(t.aliases.iter().cloned());
                ManualTopic {
                    name: t.name.clone(),
                    title: t.title.clone(),
                    aliases: t.aliases.clone(),
                    text: t.text.clone(),
                    dialogs: dialogs_for(&m.package, &names),
                }
            })
            .collect(),
    }
}

/// A package's reference manual as a PDF.
pub fn package_manual(m: &Manual) -> Result<Written, String> {
    pdf::package_manual(&package_manual_of(m))
}
