//! P8.7e: a mistyped name in a real R (4.4.3 is the pinned one) gives the
//! offer, and the corrected line runs to the right result. Skipped with a note
//! when no supported R is found.

mod pinned;

use std::time::{Duration, Instant};

use rcraft_engine::errorfix::{self, Kind, Offer};
use rcraft_engine::{Engine, Item, Outcome as Ran, Source};
use rcraft_rhost::{find_installs, Env, SessionConfig};

fn engine() -> Option<Engine> {
    let install = find_installs(&Env::from_process())
        .into_iter()
        .find(|i| i.is_supported());
    let Some(install) = install else {
        eprintln!("skipped: no supported R on this machine");
        return None;
    };
    let mut e = Engine::start(SessionConfig::new(install)).ok()?;
    pinned::record(&mut e, &[]);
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

/// Runs `code`; its outcome, its text and the first error message.
fn run(e: &mut Engine, code: &str) -> (Ran, String, Option<String>) {
    let id = e.submit(Source::Typed, code).unwrap_or_default();
    settle(e);
    let outcome = e
        .history()
        .get(id)
        .and_then(|h| h.outcome)
        .unwrap_or(Ran::Error);
    let items = e
        .results()
        .blocks()
        .iter()
        .find(|b| b.command == id)
        .map(|b| b.items.clone())
        .unwrap_or_default();
    let text = items
        .iter()
        .filter_map(|i| match i {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<String>();
    let error = items.iter().find_map(|i| match i {
        Item::Error { message, .. } => Some(message.clone()),
        _ => None,
    });
    (outcome, text, error)
}

/// What the card would offer for a command that failed.
fn offer_for(e: &mut Engine, code: &str) -> Offer {
    let (outcome, _, error) = run(e, code);
    assert_eq!(outcome, Ran::Error, "{code} should fail");
    let message = error.unwrap_or_default();
    let missing = errorfix::read_error(&message);
    assert!(missing.is_some(), "not read: {message}");
    let missing = missing.unwrap_or(errorfix::Missing {
        kind: Kind::Columns,
        name: None,
    });
    let id = e.query(&errorfix::lookup_code(code, missing.kind));
    let limit = Instant::now() + Duration::from_secs(60);
    while e.query_result(id).is_none() {
        e.poll(Duration::from_millis(20));
        assert!(Instant::now() < limit, "R did not answer");
    }
    let answer = e.query_result(id).cloned();
    let answer = answer.unwrap_or_else(|| rcraft_engine::QueryResult {
        ok: false,
        text: String::new(),
    });
    assert!(answer.ok, "{}", answer.text);
    errorfix::offer(code, &missing, &errorfix::parse_pools(&answer.text))
}

#[test]
fn a_mistyped_column_in_a_formula_offers_the_column() {
    let Some(mut e) = engine() else { return };
    let offer = offer_for(&mut e, "lm(mpg ~ wtt, data = mtcars)");
    assert_eq!(offer.question().as_deref(), Some("Did you mean `wt`?"));
    assert_eq!(
        offer.suggestions[0].origin,
        errorfix::Origin::Column("mtcars".into())
    );
    let line = offer.suggestions[0].line.clone().unwrap_or_default();
    assert_eq!(line, "lm(mpg ~ wt, data = mtcars)");
    // the corrected line runs, as a new command; the failed one stays as it was
    let (outcome, text, _) = run(&mut e, &line);
    assert_eq!(outcome, Ran::Ok, "{text}");
    assert!(text.contains("37.285") && text.contains("-5.344"), "{text}");
    let failed = e
        .history()
        .entries()
        .iter()
        .filter(|h| h.outcome == Some(Ran::Error))
        .count();
    assert_eq!(failed, 1);
    assert_eq!(e.history().entries().len(), 2);
    // the frame's columns are there for Show the variables
    assert_eq!(offer.frames.len(), 1);
    assert_eq!(offer.frames[0].name, "mtcars");
    assert!(offer.frames[0].columns.iter().any(|c| c == "mpg"));
}

#[test]
fn a_mistyped_data_frame_offers_the_data_set() {
    let Some(mut e) = engine() else { return };
    let offer = offer_for(&mut e, "summary(mtcarz)");
    assert_eq!(offer.question().as_deref(), Some("Did you mean `mtcars`?"));
    let line = offer.suggestions[0].line.clone().unwrap_or_default();
    assert_eq!(line, "summary(mtcars)");
    let (outcome, text, _) = run(&mut e, &line);
    assert_eq!(outcome, Ran::Ok, "{text}");
    assert!(text.contains("Min.") && text.contains("mpg"), "{text}");
}

#[test]
fn a_mistyped_function_offers_a_function() {
    let Some(mut e) = engine() else { return };
    let offer = offer_for(&mut e, "lmm(mpg ~ wt, data = mtcars)");
    assert!(
        offer.suggestions.iter().any(|s| s.name == "lm"),
        "{:?}",
        offer.suggestions
    );
    let line = offer
        .suggestions
        .iter()
        .find(|s| s.name == "lm")
        .and_then(|s| s.line.clone())
        .unwrap_or_default();
    assert_eq!(line, "lm(mpg ~ wt, data = mtcars)");
    let (outcome, text, _) = run(&mut e, &line);
    assert_eq!(outcome, Ran::Ok, "{text}");
}

#[test]
fn a_column_of_a_session_frame_and_a_far_name() {
    let Some(mut e) = engine() else { return };
    let (outcome, _, _) = run(
        &mut e,
        "d <- data.frame(score = c(3, 5, 9), group = c('a', 'b', 'a'))",
    );
    assert_eq!(outcome, Ran::Ok);
    let offer = offer_for(&mut e, "subset(d, scoer > 4)");
    assert_eq!(offer.question().as_deref(), Some("Did you mean `score`?"));
    let line = offer.suggestions[0].line.clone().unwrap_or_default();
    assert_eq!(line, "subset(d, score > 4)");
    let (outcome, text, _) = run(&mut e, &line);
    assert_eq!(outcome, Ran::Ok);
    assert!(text.contains('9'), "{text}");
    // nothing close: the reading only, and the frame's columns to look at
    let far = offer_for(&mut e, "subset(d, qqqqqqqq > 4)");
    assert!(far.suggestions.is_empty());
    assert_eq!(far.question(), None);
    assert_eq!(far.frames[0].columns, ["score", "group"]);
}

#[test]
fn undefined_columns_give_the_reading_and_the_frame() {
    let Some(mut e) = engine() else { return };
    let offer = offer_for(&mut e, "mtcars[, \"wtt\"]");
    assert_eq!(offer.missing.kind, Kind::Columns);
    assert!(offer.suggestions.is_empty());
    assert_eq!(offer.frames[0].name, "mtcars");
    assert!(offer
        .explanation
        .text()
        .contains("a column that the data frame does not have"));
}

#[test]
fn a_line_with_odd_text_still_gets_an_answer() {
    let Some(mut e) = engine() else { return };
    // non-ASCII names, a string and a comment that hold the slip
    let offer = offer_for(&mut e, "größe <- 1; cat('größ'); größ + 1 # größ");
    assert_eq!(offer.missing.name.as_deref(), Some("größ"));
    assert_eq!(offer.question().as_deref(), Some("Did you mean `größe`?"));
    assert_eq!(
        offer.suggestions[0].line.as_deref(),
        Some("größe <- 1; cat('größ'); größe + 1 # größ")
    );
}
