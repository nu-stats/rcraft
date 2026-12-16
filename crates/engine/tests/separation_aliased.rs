//! Sweep 2026-12-15, N2 and N3, checked against a real R (skipped with a
//! note when none is found): a logistic model with separation says the data
//! can't pin its odds ratios down, with no 80-digit numbers and no [NA, NA];
//! a linear model with a redundant predictor explains its NA row, and its
//! prediction code runs.

use std::time::{Duration, Instant};

use rcraft_engine::explain::{self, LmFacts, Topic};
use rcraft_engine::logit_visuals::{self, Choices};
use rcraft_engine::visuals::{self, Viz};
use rcraft_engine::{Engine, Item, Outcome, Source};
use rcraft_rhost::{find_installs, Env, SessionConfig};

fn engine() -> Option<Engine> {
    let install = find_installs(&Env::from_process())
        .into_iter()
        .find(|i| i.is_supported());
    let Some(install) = install else {
        eprintln!("skipped: no supported R on this machine");
        return None;
    };
    Engine::start(SessionConfig::new(install)).ok()
}

fn settle(e: &mut Engine) {
    let limit = Instant::now() + Duration::from_secs(60);
    loop {
        e.poll(Duration::from_millis(50));
        if !e.is_working() {
            break;
        }
        assert!(Instant::now() < limit, "the engine did not settle");
    }
}

/// Runs `code`: its outcome, its printed text and the model numbers R sent
/// with its first table.
fn run(e: &mut Engine, code: &str) -> (Option<Outcome>, String, Option<LmFacts>) {
    let id = e.submit(Source::Typed, code);
    assert!(id.is_ok(), "{id:?}");
    let id = id.unwrap_or_default();
    settle(e);
    let outcome = e.history().entries().last().and_then(|h| h.outcome);
    let mut text = String::new();
    let mut facts = None;
    for item in e
        .results()
        .blocks()
        .iter()
        .filter(|b| b.command == id)
        .flat_map(|b| b.items.iter())
    {
        match item {
            Item::Text { text: t, table, .. } => {
                text.push_str(t);
                if facts.is_none() {
                    facts = table.as_ref().and_then(|t| t.model.clone()).map(|f| *f);
                }
            }
            other => text.push_str(&format!("{other:?}")),
        }
    }
    (outcome, text, facts)
}

/// A run of more than 15 digits: a number nobody can read.
fn has_long_number(text: &str) -> bool {
    let mut run = 0;
    for c in text.chars() {
        run = if c.is_ascii_digit() { run + 1 } else { 0 };
        if run > 15 {
            return true;
        }
    }
    false
}

#[test]
fn a_separated_logistic_model_says_it_cant_pin_the_odds_down() {
    let Some(mut e) = engine() else { return };
    let (ok, _, _) = run(
        &mut e,
        "set.seed(3); sd <- data.frame(x = rnorm(80), z = rnorm(80), w = rnorm(80)); \
         sd$sep <- as.integer(sd$x > 0)",
    );
    assert_eq!(ok, Some(Outcome::Ok));
    let (_, _, f) = run(&mut e, "summary(glm(sep ~ x + z, binomial, sd))");
    let f = f.unwrap_or_default();
    let c = Choices::default();

    let reading = logit_visuals::odds_reading(&f, &c, 2);
    let all = reading.all();
    assert!(reading.lead.contains("can't pin down"), "{all}");
    assert!(!reading.lead.contains("No clear link"), "{all}");
    assert!(!has_long_number(&all), "{all}");

    let table = logit_visuals::table(&f).unwrap_or_else(|| panic!("no table"));
    for row in &table.rows {
        assert!(row.iter().skip(1).all(|c| c == "—"), "{row:?}");
    }
    assert!(table.note.contains("not estimable"), "{}", table.note);

    let card = explain::card(&f, &Topic::Term("x".into()), 2).unwrap_or_else(|| panic!("no card"));
    assert!(card.lead.contains("can't pin down"), "{}", card.lead);
    assert!(card
        .readings
        .iter()
        .any(|r| r.caption == "Not to be trusted"));
    assert!(!has_long_number(&format!("{card:?}")));

    // the R that writes the table says the same
    let code =
        logit_visuals::code(&f, Viz::OddsTable, &c).unwrap_or_else(|| panic!("no table code"));
    let (ok, text, _) = run(&mut e, &code.code);
    assert_eq!(ok, Some(Outcome::Ok), "{text}");
    assert!(
        text.contains('—') && text.contains("not estimable"),
        "{text}"
    );
    assert!(
        !text.contains("[NA, NA]") && !has_long_number(&text),
        "{text}"
    );

    // a model that is fine is untouched
    let (_, _, g) = run(&mut e, "summary(glm(sep ~ w, binomial, sd))");
    let g = g.unwrap_or_default();
    let reading = logit_visuals::odds_reading(&g, &c, 2).all();
    assert!(!reading.contains("pin down"), "{reading}");
    let table = logit_visuals::table(&g).unwrap_or_else(|| panic!("no table"));
    assert!(!table.note.contains("not estimable"));
}

#[test]
fn a_redundant_predictor_is_explained_and_its_predictions_run() {
    let Some(mut e) = engine() else { return };
    let (ok, _, _) = run(
        &mut e,
        "set.seed(5); al <- data.frame(x = rnorm(60), z = rnorm(60)); al$x2 <- 2 * al$x; \
         al$y <- 1 + al$x - al$z + rnorm(60)",
    );
    assert_eq!(ok, Some(Outcome::Ok));
    let (_, _, f) = run(&mut e, "fit_al <- lm(y ~ x + x2 + z, al); summary(fit_al)");
    let f = f.unwrap_or_default();
    assert_eq!(f.aliased, ["x2"]);

    let card =
        explain::card(&f, &Topic::Term("x2".into()), 2).unwrap_or_else(|| panic!("no card for x2"));
    assert!(card.lead.contains("left out"), "{}", card.lead);
    let reading = visuals::coef_reading(&f, false, 2).all();
    assert!(reading.contains("x2 was left out"), "{reading}");

    // Others held at their averages, and what would it predict, run in R
    let code = visuals::code(&f, Viz::Predicted, false, "x", &[])
        .unwrap_or_else(|| panic!("no predicted code"));
    let (ok, text, _) = run(&mut e, &code.code);
    assert_eq!(ok, Some(Outcome::Ok), "{}\n{text}", code.code);
    assert!(
        !text.contains("not found") && !text.contains("rank-deficient"),
        "{text}"
    );
    let means: Vec<f64> = visuals::settings(&f).iter().map(|s| s.mean).collect();
    let code = visuals::code(&f, Viz::WhatIf, false, "", &means)
        .unwrap_or_else(|| panic!("no what-if code"));
    let (ok, text, _) = run(&mut e, &code.code);
    assert_eq!(ok, Some(Outcome::Ok), "{}\n{text}", code.code);
    assert!(
        !text.contains("not found") && !text.contains("rank-deficient"),
        "{text}"
    );
}

/// Sweep N9: a weighted linear model says why it has no Model checks.
#[test]
fn a_weighted_model_says_why_it_has_no_checks() {
    let Some(mut e) = engine() else { return };
    let (ok, _, _) = run(
        &mut e,
        "set.seed(9); wt <- data.frame(x = rnorm(50), w = runif(50, 1, 3)); \
         wt$y <- 2 + wt$x + rnorm(50)",
    );
    assert_eq!(ok, Some(Outcome::Ok));
    let (_, _, f) = run(&mut e, "summary(lm(y ~ x, wt, weights = w))");
    let f = f.unwrap_or_default();
    assert!(f.checks.is_empty());
    assert_eq!(f.checks_skipped, "weights");
    let note = rcraft_engine::checks::skipped_note(&f).unwrap_or_default();
    assert!(note.contains("weighted model"), "{note}");
    // an unweighted model still gets its checks, and no note
    let (_, _, g) = run(&mut e, "summary(lm(y ~ x, wt))");
    let g = g.unwrap_or_default();
    assert!(!g.checks.is_empty());
    assert!(rcraft_engine::checks::skipped_note(&g).is_none());
}
