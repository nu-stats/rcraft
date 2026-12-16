//! Sweep 2026-12-15, N1 and N6: a category, a 0/1 variable and codes for
//! groups read as what they are in a model's cards and Visualizations, not
//! as "each 1 more gsouth", checked against a real R (skipped with a note
//! when none is found).

use std::time::{Duration, Instant};

use rcraft_engine::explain::{self, LmFacts, Part, Topic};
use rcraft_engine::logit_visuals::{self, Choices};
use rcraft_engine::{poisson_visuals, visuals, Engine, Item, Outcome};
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

/// The model numbers R sent with the first table `code` printed.
fn facts(e: &mut Engine, code: &str) -> LmFacts {
    let id = e.submit(rcraft_engine::Source::Typed, code);
    assert!(id.is_ok(), "{id:?}");
    let id = id.unwrap_or_default();
    settle(e);
    let outcome = e.history().entries().last().and_then(|h| h.outcome);
    assert_eq!(outcome, Some(Outcome::Ok), "{code}");
    let found = e
        .results()
        .blocks()
        .iter()
        .filter(|b| b.command == id)
        .flat_map(|b| b.items.iter())
        .find_map(|i| match i {
            Item::Text { table, .. } => table.as_ref().and_then(|t| t.model.clone()),
            _ => None,
        })
        .map(|f| *f);
    assert!(found.is_some(), "no model facts for {code}");
    found.unwrap_or_default()
}

fn group(this: &str, base: &str) -> Part {
    Part::Group {
        this: this.into(),
        base: base.into(),
    }
}

fn part(f: &LmFacts, name: &str) -> Part {
    f.term(name).map(|t| t.part.clone()).unwrap_or(Part::Other)
}

const DATA: &str = "set.seed(7); n <- 300
pt <- data.frame(x = rnorm(n), z = rnorm(n),
  g = factor(sample(c('east', 'north', 'south'), n, TRUE)),
  female = rbinom(n, 1, 0.5), region = sample(1:4, n, TRUE),
  smoker = runif(n) < 0.3)
pt$y <- 1 + 0.5 * pt$x + 0.8 * (pt$g == 'south') - 0.6 * pt$female + rnorm(n)
pt$yes <- as.integer(pt$y > 1.2)
pt$k <- rpois(n, exp(0.3 + 0.4 * pt$female + 0.5 * (pt$g == 'north')))";

#[test]
fn a_linear_models_groups_read_against_their_base_group() {
    let Some(mut e) = engine() else { return };
    let _ = facts(&mut e, &format!("{DATA}\nsummary(lm(mpg ~ wt, mtcars))"));
    let f = facts(
        &mut e,
        "summary(lm(y ~ x * g + female + region + smoker + I(z^2) + factor(region), pt))",
    );
    assert_eq!(part(&f, "gsouth"), group("south", "east"));
    assert_eq!(part(&f, "female"), group("female 1", "0"));
    assert_eq!(part(&f, "smokerTRUE"), group("smoker yes", "no"));
    assert_eq!(part(&f, "factor(region)3"), group("region 3", "1"));
    assert_eq!(part(&f, "x"), Part::Number);
    assert_eq!(part(&f, "I(z^2)"), Part::Other);
    let label = |n: &str| f.term(n).map(|t| t.label.clone()).unwrap_or_default();
    assert_eq!(label("x:gnorth"), "how x differs for north vs east");
    assert_eq!(label("I(z^2)"), "z squared");
    assert!(f.term("region").is_some_and(|t| t.codes));

    // the readings and cards say the groups in words
    let reading = visuals::coef_reading(&f, false, 2).all();
    for r_name in ["gsouth", "gnorth", "x:g", "I(z", "smokerTRUE", "factor("] {
        assert!(!reading.contains(r_name), "{r_name} in {reading}");
    }
    assert!(!reading.contains("1 more female"), "{reading}");
    assert!(
        reading.contains("only a few whole-number values"),
        "{reading}"
    );
    let card =
        explain::card(&f, &Topic::Term("gsouth".into()), 2).unwrap_or_else(|| panic!("no card"));
    assert!(
        card.lead.starts_with("South compared with east: "),
        "{}",
        card.lead
    );
    assert_eq!(card.title, "South vs east");
    let card =
        explain::card(&f, &Topic::Term("female".into()), 2).unwrap_or_else(|| panic!("no card"));
    assert!(
        card.lead.starts_with("Female 1 compared with 0: "),
        "{}",
        card.lead
    );
    assert!(card.readings.iter().any(|r| r.caption == "Against 0"));
}

#[test]
fn logistic_and_count_models_read_groups_the_same_way() {
    let Some(mut e) = engine() else { return };
    let _ = facts(&mut e, &format!("{DATA}\nsummary(lm(mpg ~ wt, mtcars))"));
    let f = facts(&mut e, "summary(glm(yes ~ x + g + female, binomial, pt))");
    assert_eq!(part(&f, "gsouth"), group("south", "east"));
    let c = Choices::default();
    let reading = logit_visuals::odds_reading(&f, &c, 2).all();
    assert!(
        !reading.contains("gsouth") && !reading.contains("more female"),
        "{reading}"
    );
    assert!(reading.contains("compared with east"), "{reading}");
    let rows = logit_visuals::odds_rows(&f, &c, 2);
    assert!(rows
        .iter()
        .filter(|r| r.part != Part::Number)
        .all(|r| r.step == 1.0));
    let card =
        explain::card(&f, &Topic::Term("female".into()), 2).unwrap_or_else(|| panic!("no card"));
    assert!(
        card.lead.starts_with("Female 1 compared with 0: "),
        "{}",
        card.lead
    );

    let f = facts(&mut e, "summary(glm(k ~ x + g + female, poisson, pt))");
    let reading = poisson_visuals::rate_reading(&f, &c, 2).all();
    assert!(
        !reading.contains("gnorth") && !reading.contains("more female"),
        "{reading}"
    );
    assert!(reading.contains("compared with east"), "{reading}");
}
