//! Statistics > Plan my analysis (P8.6a) end to end: for every answer to the
//! questions, with the columns of a made-up data frame filled in, the R of
//! the suggested dialog and of the simpler one runs in a real R without an
//! error, and every Stata line the plan shows is translated by Stata mode.
//! Skipped with a note when no supported R is found.

mod pinned;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use rcraft_catalog::plan::{plan, Aim, Answers, Design, Field, Groups, Outcome};
use rcraft_engine::{Engine, Item, Outcome as Ran, Source};
use rcraft_rcodegen::dialog::{ColumnInfo, Context, Style, VarKind};
use rcraft_rhost::{find_installs, Env, SessionConfig};
use rcraft_statatr::data_r::translate;
use rcraft_statatr::reader::read;

const PACKAGES: &[&str] = &[
    "MASS", "nnet", "lme4", "fixest", "survey", "survival", "urca",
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
    let limit = Instant::now() + Duration::from_secs(120);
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

/// 120 made-up students in 12 schools over 4 years.
const MAKE: &str = "set.seed(8); n <- 120; d <- data.frame(\
     school = factor(rep(sprintf('s%02d', 1:12), each = 10)), \
     year = rep(1:4, 30), \
     group = factor(rep(c('a', 'b'), 60)), \
     three = factor(rep(c('p', 'q', 'r'), 40)), \
     tutored = rep(c(0, 1), each = 60), \
     gpa = round(runif(n, 2, 4), 2)); \
     d$score <- round(50 + 5 * d$tutored + 6 * d$gpa + 0.5 * d$year + rnorm(12)[d$school] + rnorm(n, 0, 4), 1); \
     d$score2 <- d$score + rnorm(n, 1, 2); \
     d$pass <- as.numeric(d$score + rnorm(n, 0, 4) > 72); \
     d$visits <- rpois(n, exp(0.3 + 0.2 * d$tutored)); \
     d$rating <- factor(sample(c('poor', 'fair', 'good'), n, TRUE), levels = c('poor', 'fair', 'good'), ordered = TRUE); \
     d$party <- factor(sample(c('x', 'y', 'z'), n, TRUE)); \
     d$months <- round(rexp(n, 0.05) + 1, 1); \
     d$died <- rbinom(n, 1, 0.6); \
     d$w <- runif(n, 0.5, 2)";

fn context() -> Context {
    let cols = [
        ("school", VarKind::Factor),
        ("year", VarKind::Number),
        ("group", VarKind::Factor),
        ("three", VarKind::Factor),
        ("tutored", VarKind::Number),
        ("gpa", VarKind::Number),
        ("score", VarKind::Number),
        ("score2", VarKind::Number),
        ("pass", VarKind::Number),
        ("visits", VarKind::Number),
        ("rating", VarKind::Factor),
        ("party", VarKind::Factor),
        ("months", VarKind::Number),
        ("died", VarKind::Number),
        ("w", VarKind::Number),
    ];
    Context {
        dataset: "d".into(),
        frames: Vec::new(),
        columns: cols
            .into_iter()
            .map(|(name, kind)| ColumnInfo {
                name: name.into(),
                kind,
            })
            .collect(),
    }
}

/// The answers with a column chosen for every field the questions ask.
fn filled(aim: Aim, outcome: Outcome, design: Design, groups: Groups) -> Answers {
    let mut a = Answers {
        aim,
        outcome,
        design,
        groups,
        size: Some(120),
        clusters: Some(12),
        ..Answers::default()
    };
    for f in a.fields() {
        match f {
            Field::Y => {
                a.y = match outcome {
                    Outcome::Number => "score",
                    Outcome::YesNo => "pass",
                    Outcome::Categories => "party",
                    Outcome::Ordered => "rating",
                    Outcome::Count => "visits",
                    Outcome::Event => "months",
                }
                .into()
            }
            Field::Event => a.event = "died".into(),
            Field::Second => a.second = "score2".into(),
            Field::Group => {
                a.group = match (aim, groups) {
                    (Aim::Cause, _) => "tutored",
                    (_, Groups::More) => "three",
                    _ => "group",
                }
                .into()
            }
            Field::Others => a.others = vec!["gpa".into()],
            Field::Cluster => a.cluster = "school".into(),
            Field::Time => a.time = "year".into(),
            Field::Weights => a.weights = "w".into(),
        }
    }
    a
}

#[test]
fn every_plan_runs_in_r_and_its_stata_translates() {
    let ctx = context();
    let mut codes: BTreeSet<(String, String)> = BTreeSet::new();
    let mut stata: BTreeSet<String> = BTreeSet::new();
    for aim in Aim::ALL {
        for outcome in Outcome::ALL {
            for design in Design::ALL {
                for groups in [Groups::Two, Groups::More] {
                    let p = plan(&filled(aim, outcome, design, groups), Some(&ctx));
                    for s in std::iter::once(&p.main).chain(p.simpler.iter()) {
                        let code = s.code(&ctx, Style::Base);
                        assert!(code.is_ok(), "{}: {code:?}", s.spec.entry);
                        codes.insert((s.spec.menu.to_string(), code.unwrap_or_default()));
                        if let Some(line) = &s.stata {
                            stata.insert(line.clone());
                        }
                    }
                }
            }
        }
    }
    // Stata mode translates every line the plans show
    assert!(stata.len() > 20, "{} Stata lines", stata.len());
    for line in &stata {
        // in Stata mode a data frame is in memory; `use` stands for it here
        let t = translate(&read(&format!("use \"d.dta\"\n{line}\n")));
        for l in &t.lines {
            assert!(l.result.is_ok(), "not translated: {line}\n{:?}", l.result);
        }
    }

    let Some(mut e) = engine() else {
        return;
    };
    let (made, text) = run(&mut e, Source::Typed, MAKE);
    assert_eq!(made, Ran::Ok, "{text}");
    assert!(codes.len() > 30, "{} plans", codes.len());
    for (menu, code) in &codes {
        let (outcome, text) = run(&mut e, Source::Menu(menu.clone()), code);
        assert_eq!(outcome, Ran::Ok, "{menu}\n{code}\n{text}");
        // an error R reports comes as a line of its own ("Residual standard
        // error:" is not one)
        assert!(
            !text.lines().any(|l| l.starts_with("error:")),
            "{menu}\n{code}\n{text}"
        );
    }
}
