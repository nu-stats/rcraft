//! The manual's volumes: every dialog and every Stata command Stata mode
//! translates has an entry, every link in an entry goes somewhere, and each
//! volume prints as a PDF of its own.

use rcraft_engine::manual::{self, Block, Span};
use rcraft_engine::manual_pdf::{volume_file_name, volume_manual};
use rcraft_engine::manual_ref::{
    self, dialog_slug, stata_of, stata_slug, volume_of, volume_of_menu, Holds, STATA_OF, VOLUMES,
};
use rcraft_report::pdf::inspect;
use rcraft_statatr::differences;

#[test]
fn every_dialog_has_an_entry_in_one_volume() {
    let mut homeless = Vec::new();
    for spec in rcraft_catalog::all_specs() {
        match volume_of_menu(spec.menu) {
            Some(v) => {
                let slug = dialog_slug(spec.entry);
                let page = manual::page(&slug);
                assert!(page.is_some(), "{} has no entry", spec.entry);
                assert_eq!(volume_of(&slug).map(|v| v.code), Some(v.code), "{slug}");
                let text = page.map_or("", |p| p.text);
                assert!(text.contains(spec.menu), "{slug} names its menu");
            }
            None => homeless.push(spec.menu),
        }
    }
    assert!(homeless.is_empty(), "no volume for {homeless:?}");
    // every guide page is in exactly one guide volume
    for p in manual::PAGES {
        let n = VOLUMES
            .iter()
            .filter(|v| matches!(v.holds, Holds::Guide(pages) if pages.contains(&p.slug)))
            .count();
        assert_eq!(n, 1, "{} is in {n} guide volumes", p.slug);
    }
    // every volume but the guides has entries
    for v in VOLUMES {
        if !matches!(v.holds, Holds::Guide(_)) {
            let (_, entries) = manual_ref::volume_pages(v.code).unwrap();
            assert!(!entries.is_empty(), "{} is empty", v.label());
        }
    }
}

#[test]
fn every_stata_command_has_an_entry_and_each_equivalent_is_real() {
    for g in differences::GUIDES
        .iter()
        .filter(|g| g.command != "general")
    {
        let slug = stata_slug(g.command);
        assert!(manual::page(&slug).is_some(), "{} has no entry", g.command);
        assert_eq!(volume_of(&slug).map(|v| v.code), Some("SM"));
    }
    let entries: Vec<&str> = rcraft_catalog::all_specs()
        .iter()
        .map(|s| s.entry)
        .collect();
    for (entry, commands) in STATA_OF {
        assert!(entries.contains(entry), "{entry} is not a dialog");
        for c in *commands {
            assert!(
                differences::guide(c).is_some_and(|g| g.command == *c),
                "{entry}: {c} has no page of its own in the differences guide"
            );
        }
    }
    assert_eq!(stata_of("Linear model"), ["regress"]);
    let regress = manual::page("stata-regress").unwrap().text;
    assert!(regress.contains("](ref-linear-model)"), "{regress}");
}

#[test]
fn every_link_in_an_entry_goes_somewhere() {
    for p in manual_ref::pages() {
        let blocks = manual::parse(p.text);
        assert!(
            matches!(blocks.first(), Some(Block::Heading(1, _))),
            "{} starts with its title",
            p.slug
        );
        for block in &blocks {
            let spans = match block {
                Block::Heading(_, s) | Block::Paragraph(s) | Block::Item(_, s) => s,
                _ => continue,
            };
            for span in spans {
                if let Span::Link { text, target } = span {
                    assert!(
                        manual::resolve(target).is_some(),
                        "{}: the link \"{text}\" goes to \"{target}\", which is not there",
                        p.slug
                    );
                }
            }
        }
    }
    // the search finds an entry by its title
    let hits = manual::search("hausman");
    assert!(
        hits.iter()
            .take(3)
            .any(|h| h.slug == "ref-hausman-test-fixed-or-random-effects"),
        "{hits:?}"
    );
}

#[test]
fn each_volume_prints_on_its_own() {
    for v in VOLUMES {
        let written = volume_manual(v.code).unwrap();
        let pdf = inspect(&written.bytes).unwrap();
        assert_eq!(pdf.pages, written.pages, "{}", v.code);
        let tops: Vec<&str> = written
            .contents
            .iter()
            .filter(|e| e.level == 1)
            .map(|e| e.text.as_str())
            .collect();
        assert_eq!(tops.first().copied(), Some(v.label().as_str()));
        assert_eq!(tops.last().copied(), Some("Index"));
        // the running head names the volume on the pages after its first
        let label = format!("[{}]", v.code);
        assert!(
            pdf.text.iter().skip(3).any(|t| t.contains(&label)),
            "{label} has no running head"
        );
        if let Ok(dir) = std::env::var("RCRAFT_PDF_OUT") {
            let _ = std::fs::write(
                std::path::Path::new(&dir).join(volume_file_name(v.code)),
                &written.bytes,
            );
        }
    }
    assert!(volume_manual("nothing").is_err());
}
