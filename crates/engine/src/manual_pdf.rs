//! RCraft's manuals as PDFs (P2A.10), laid out by RCraft's own writer
//! (`rcraft_report::pdf`), with no LaTeX and no other program:
//!
//! - the RCraft manual, from its pages ([`crate::manual`]), with contents,
//!   bookmarks, an index of its headings and the names in bold, and its
//!   pictures;
//! - a package's reference manual, from R's own help text for each topic
//!   (`rcodegen::package_manual`), with the RCraft, R and package versions on
//!   its title page, and under each function the RCraft dialogs whose code
//!   calls it (from each dialog's help page, `rcodegen::dialog_help`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use rcraft_rcodegen::dialog_help::for_spec;
use rcraft_rcodegen::package_manual::Manual;
pub use rcraft_report::pdf::Written;
use rcraft_report::pdf::{
    self, Document, Heading, Item, ManualTopic, PackageManual, Para, Picture, Run, Style,
};

use crate::manual::{self, Block, Span};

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

/// The RCraft manual as a document: a title page, the contents, each page of
/// the manual from a new page, and the index.
pub fn rcraft_manual_document() -> Document {
    let front = vec![
        Item::Paragraph(Para {
            style: Style::Title,
            runs: vec![Run::bold("RCraft manual")],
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
        Item::Paragraph(Para {
            style: Style::Small,
            runs: vec![Run::plain(
                "RCraft is not made or endorsed by the R Foundation or Posit. \
                 The same pages are in RCraft's Help window (Help > RCraft manual).",
            )],
            ..Para::default()
        }),
    ];
    let mut body = Vec::new();
    for page in manual::PAGES {
        let contents_page = page.slug == manual::CONTENTS;
        for block in manual::parse(page.text) {
            let mut terms: Vec<String> = Vec::new();
            match block {
                Block::Heading(level, spans) => {
                    let text = if level == 1 && contents_page {
                        "About this manual".to_string()
                    } else {
                        plain_text(&spans)
                    };
                    terms.push(text.trim_start_matches("The ").to_string());
                    body.push(Item::Heading(Heading {
                        level,
                        text,
                        in_contents: level <= 2,
                        new_page: level == 1,
                    }));
                }
                Block::Paragraph(spans) => {
                    body.push(Item::Paragraph(Para::new(runs_of(&spans, &mut terms))));
                }
                // the contents page's list of pages is the PDF's own contents
                Block::Item(_, _) if contents_page => {}
                Block::Item(number, spans) => body.push(Item::Paragraph(Para {
                    bullet: Some(number.map_or("•".to_string(), |n| format!("{n}."))),
                    ..Para::new(runs_of(&spans, &mut terms))
                })),
                Block::Code(text) => body.push(Item::Code(text)),
                Block::Picture { alt, name } => body.push(Item::Picture(Picture {
                    png: manual::picture(&name)
                        .map(|p| p.png.to_vec())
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
    Document {
        title: "RCraft manual".into(),
        front,
        body,
        contents: true,
        index: true,
    }
}

/// The RCraft manual as a PDF.
pub fn rcraft_manual() -> Result<Written, String> {
    pdf::write(&rcraft_manual_document())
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
