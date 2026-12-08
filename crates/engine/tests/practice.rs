//! Practice data for Plan my analysis (P8.6e) in a real R: each example's
//! code, run as its dialog runs it, makes a data frame with the rows its
//! words say and every column its answers name, and the plan made from those
//! answers on that data frame runs: the suggested dialog's R and the simpler
//! one's. Skipped with a note when no supported R is found.

mod pinned;

use std::time::{Duration, Instant};

use rcraft_catalog::plan::plan;
use rcraft_catalog::practice::PRACTICE;
use rcraft_engine::{Engine, Item, Outcome as Ran, Source};
use rcraft_rcodegen::dialog::{ColumnInfo, Context, Style, VarKind};
use rcraft_rhost::{find_installs, Env, SessionConfig};

const PACKAGES: &[&str] = &[
    "MASS", "nlme", "nnet", "lme4", "fixest", "survey", "survival", "urca",
];

fn engine() -> Option<Engine> {
    let install = find_installs(&Env::from_process())
        .into_iter()
        .find(|i| i.is_supported());
    let Some(install) = install else {
        eprintln!("skipped: no supported R on this machine");
        return None;
    };
    let mut e = Engine::start(SessionConfig::new(install)).ok()?;
    pinned::record(&mut e, PACKAGES);
    Some(e)
}

fn settle(e: &mut Engine) {
    let limit = Instant::now() + Duration::from_secs(180);
    loop {
        e.poll(Duration::from_millis(50));
        if !e.is_working() {
            break;
        }
        assert!(Instant::now() < limit, "the engine did not settle");
    }
}

fn run(e: &mut Engine, source: Source, code: &str) -> (Ran, String) {
    let id = e.submit(source, code);
    assert!(id.is_ok(), "{id:?}");
    let id = id.unwrap_or_default();
    settle(e);
    let outcome = e
        .history()
        .entries()
        .last()
        .and_then(|h| h.outcome)
        .unwrap_or(Ran::Error);
    let text = e
        .results()
        .blocks()
        .iter()
        .find(|b| b.command == id)
        .map(|b| {
            b.items
                .iter()
                .map(|i| match i {
                    Item::Error { message, .. } => format!("error: {message}\n"),
                    Item::Text { text, .. } => text.clone(),
                    _ => String::new(),
                })
                .collect::<String>()
        })
        .unwrap_or_default();
    (outcome, text)
}

/// The data frame's rows and columns as R sees them: `rows 32` then
/// `name kind` lines.
fn shape(e: &mut Engine, frame: &str) -> (usize, Context) {
    let code = format!(
        "local({{ d <- {frame}; cat('rows', nrow(d), '\\n'); for (n in names(d)) {{ x <- d[[n]]; \
         k <- if (is.factor(x)) 'f' else if (inherits(x, 'Date')) 'd' else if (is.logical(x)) 'l' \
         else if (is.numeric(x)) 'n' else 't'; cat('col', n, k, '\\n') }} }})"
    );
    let (ran, text) = run(e, Source::Typed, &code);
    assert_eq!(ran, Ran::Ok, "{text}");
    let mut rows = 0;
    let mut columns = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["rows", n] => rows = n.parse().unwrap_or(0),
            ["col", name, kind] => columns.push(ColumnInfo {
                name: (*name).to_string(),
                kind: match *kind {
                    "f" => VarKind::Factor,
                    "d" => VarKind::Date,
                    "l" => VarKind::Logical,
                    "n" => VarKind::Number,
                    _ => VarKind::Text,
                },
            }),
            _ => {}
        }
    }
    let ctx = Context {
        dataset: frame.into(),
        frames: Vec::new(),
        columns,
    };
    (rows, ctx)
}

#[test]
fn every_practice_example_makes_its_data_and_its_plan_runs() {
    let Some(mut e) = engine() else {
        return;
    };
    let mut failed: Vec<String> = Vec::new();
    for p in PRACTICE {
        let step = p.step();
        let menu = format!("{} > {}", step.spec.menu, step.spec.entry);
        let (made, text) = run(&mut e, Source::Menu(menu), p.code);
        assert_eq!(made, Ran::Ok, "{}\n{text}", p.frame);
        let (rows, ctx) = shape(&mut e, p.frame);
        assert_eq!(rows, p.rows, "{}", p.frame);
        let a = p.plan_answers();
        let named = [
            &a.y, &a.event, &a.second, &a.group, &a.cluster, &a.time, &a.weights,
        ];
        for name in named.into_iter().chain(a.others.iter()) {
            assert!(
                name.is_empty() || ctx.columns.iter().any(|c| &c.name == name),
                "{}: no column {name}",
                p.kind
            );
        }
        let made = plan(&a, Some(&ctx));
        for s in std::iter::once(&made.main).chain(made.simpler.as_ref()) {
            let code = match s.code(&ctx, Style::Base) {
                Ok(c) => c,
                Err(problems) => {
                    failed.push(format!("{}: {} {problems:?}", p.kind, s.spec.entry));
                    continue;
                }
            };
            let menu = format!("{} > {}", s.spec.menu, s.spec.entry);
            let (ran, text) = run(&mut e, Source::Menu(menu.clone()), &code);
            if ran != Ran::Ok {
                failed.push(format!("{}: {menu}\n{code}\n{text}", p.kind));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}
