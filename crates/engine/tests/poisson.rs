//! P8.7o Poisson: a Poisson model's summary in Results brings its numbers for
//! the linked table and cards, checked against a real R (skipped with a note
//! when none is found).

use std::time::{Duration, Instant};

use rcraft_engine::explain::{self, LmFacts, Measure, Topic};
use rcraft_engine::{Engine, Item, Outcome, ResultTable, Source};
use rcraft_rhost::{find_installs, Env, SessionConfig};
use rcraft_rproto::model::ModelKind;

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

/// Runs `code`; returns its text items, each with its table if it has one.
fn run(e: &mut Engine, code: &str) -> Vec<(String, Option<ResultTable>)> {
    let id = e.submit(Source::Typed, code);
    assert!(id.is_ok(), "{id:?}");
    let id = id.unwrap_or_default();
    settle(e);
    let outcome = e.history().entries().last().and_then(|h| h.outcome);
    assert_eq!(outcome, Some(Outcome::Ok), "{code}");
    e.results()
        .blocks()
        .iter()
        .filter(|b| b.command == id)
        .flat_map(|b| b.items.iter())
        .filter_map(|i| match i {
            Item::Text { text, table, .. } => Some((text.clone(), table.as_deref().cloned())),
            _ => None,
        })
        .collect()
}

/// The model numbers R sent with the first table `code` printed.
fn facts(e: &mut Engine, code: &str) -> Option<LmFacts> {
    run(e, code)
        .into_iter()
        .find_map(|(_, t)| t.and_then(|t| t.model))
        .map(|f| *f)
}

/// The numbers R prints for `expr`, one per element.
fn numbers(e: &mut Engine, expr: &str) -> Vec<f64> {
    let items = run(
        e,
        &format!("cat(sprintf('%.15g', as.numeric({expr})), sep = '\\n')"),
    );
    items
        .iter()
        .flat_map(|(t, _)| t.lines().map(str::to_string).collect::<Vec<_>>())
        .filter_map(|l| l.trim().parse::<f64>().ok())
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1.0 + b.abs())
}

/// Checks `f`'s terms and fit against what R says about the model `fit`.
fn matches_r(e: &mut Engine, f: &LmFacts, df_null_expected: f64) {
    let cf = numbers(e, "coef(summary(fit))");
    let k = f.terms.len();
    assert_eq!(cf.len(), 4 * k);
    for (i, t) in f.terms.iter().enumerate() {
        let col = |j: usize| cf.get(j * k + i).copied().unwrap_or(f64::NAN);
        assert!(close(t.estimate, col(0)), "{t:?}");
        assert!(close(t.se, col(1)), "{t:?}");
        assert!(close(t.t, col(2)), "{t:?}");
        assert!(close(t.p, col(3)), "{t:?}");
    }
    // the Wald interval is confint.default()'s, and the rate ratios its exp()
    let ci = numbers(e, "exp(confint.default(fit))");
    for (i, t) in f.terms.iter().enumerate() {
        let (r, lo, hi) = t.rate_ratio().unwrap_or((f64::NAN, f64::NAN, f64::NAN));
        assert!(close(r, t.estimate.exp()));
        assert!(close(lo, ci.get(i).copied().unwrap_or(f64::NAN)), "{t:?}");
        assert!(
            close(hi, ci.get(i + k).copied().unwrap_or(f64::NAN)),
            "{t:?}"
        );
    }
    // the fit: deviance, null deviance, AIC, the likelihood-ratio test
    let fit = numbers(
        e,
        &format!(
            "c(deviance(fit), fit$null.deviance, AIC(fit), fit$null.deviance - deviance(fit), \
             pchisq(fit$null.deviance - deviance(fit), {}, lower.tail = FALSE), \
             sum(residuals(fit, 'pearson')^2), fit$df.residual, \
             sum(fit$y == 0), length(fit$y), mean(fit$y), max(fit$y), \
             sum(dpois(0, fitted(fit))))",
            k - 1
        ),
    );
    assert_eq!(fit.len(), 12);
    let c = f.counts.unwrap_or_default();
    let want = [
        f.deviance,
        f.null_deviance,
        f.aic,
        f.lr,
        f.lr_p,
        f.pearson,
        f.df_resid,
        Some(c.zeros),
        Some(c.rows),
        Some(c.mean),
        Some(c.max),
        c.expected_zeros,
    ];
    for (got, r) in want.iter().zip(&fit) {
        assert!(got.is_some_and(|g| close(g, *r)), "{got:?} vs {r}");
    }
    assert_eq!(f.df_null, Some(df_null_expected));
    // the dispersion tile is Pearson's chi-square over the residual df
    let at = |i: usize| fit.get(i).copied().unwrap_or(f64::NAN);
    let tile = Measure::Dispersion.value(f).unwrap_or(f64::NAN);
    assert!(close(tile, at(5) / at(6)), "{tile} vs {}", at(5) / at(6));
    assert!(f.deviance_per_df().is_some_and(|d| close(d, at(0) / at(6))));
    // every link opens a card
    for t in &f.terms {
        assert!(explain::card(f, &Topic::Term(t.name.clone()), 2).is_some());
        assert!(explain::card(f, &Topic::Stars(t.name.clone()), 2).is_some());
    }
    for m in Measure::of(f) {
        assert!(explain::card(f, &Topic::Measure(*m), 2).is_some(), "{m:?}");
    }
    // the model is found, so its object or call and its checks come too (step 2);
    // the shelf stays out by the window's own guard
}

#[test]
fn a_poisson_models_summary_brings_its_numbers_for_the_cards() {
    let Some(mut e) = engine() else { return };
    run(&mut e, "cars <- datasets::mtcars");
    run(
        &mut e,
        "attr(cars$wt, 'label') <- 'Weight (1,000 lb)'; \
         fit <- stats::glm(carb ~ wt + hp, family = stats::poisson(), data = cars)",
    );
    // as the Poisson model dialog prints it
    let f = facts(&mut e, "print(summary(fit))").unwrap_or_else(|| panic!("no model numbers"));
    assert_eq!(f.kind, ModelKind::Poisson);
    assert!(f.is_poisson());
    assert_eq!(f.formula, "carb ~ wt + hp");
    assert_eq!(f.response, "carb");
    assert_eq!(f.data, "cars");
    assert_eq!(f.n, Some(32.0));
    assert_eq!(f.rows, Some(32.0));
    assert_eq!(f.df_model, Some(2.0));
    assert_eq!(f.df_resid, Some(29.0));
    assert_eq!(f.terms.len(), 3);
    assert_eq!(f.offset, "");
    assert_eq!(
        f.term("wt").map(|t| t.label.as_str()),
        Some("Weight (1,000 lb)")
    );
    matches_r(&mut e, &f, 31.0);
    // R's own numbers, as summary() prints them
    assert!(close(
        f.term("hp").map_or(f64::NAN, |t| t.estimate),
        0.00548724024869095
    ));
    assert!(f.lr.is_some_and(|x| (x - 14.7653186134143).abs() < 1e-6));
    assert!(f
        .pearson
        .is_some_and(|x| (x - 13.3258599892822).abs() < 1e-6));
    // wt's interval includes 1 (faded in the table); hp's does not
    assert!(f.term("wt").is_some_and(|t| t.is_null()));
    assert!(f.term("hp").is_some_and(|t| !t.is_null()));

    // typed alone: the same numbers
    let g = facts(&mut e, "summary(fit)").unwrap_or_default();
    assert_eq!(g.kind, ModelKind::Poisson);
    assert_eq!(g.terms, f.terms);

    // typed with the call: found by running the call again, so Pearson's
    // chi-square and the counts come too
    let h = facts(
        &mut e,
        "summary(stats::glm(carb ~ wt + hp, family = stats::poisson(), data = cars))",
    )
    .unwrap_or_default();
    assert_eq!(h.kind, ModelKind::Poisson);
    assert_eq!(h.pearson, f.pearson);
    assert_eq!(h.counts, f.counts);
    // family = poisson, as a name
    let h = facts(&mut e, "summary(glm(carb ~ wt, poisson, cars))").unwrap_or_default();
    assert_eq!(h.kind, ModelKind::Poisson);
    assert!(h.pearson.is_some());

    // a data argument that is an expression is never run again: the table
    // and its cards, with no Pearson number and no counts
    let h = facts(
        &mut e,
        "summary(glm(carb ~ wt, poisson, data = subset(cars, cyl > 4)))",
    )
    .unwrap_or_default();
    assert_eq!(h.kind, ModelKind::Poisson);
    assert_eq!(h.n, Some(21.0));
    assert_eq!(h.pearson, None);
    assert_eq!(h.counts, None);
    assert_eq!(h.data, "");
    // its dispersion tile falls back to the deviance over its df
    assert!(Measure::Dispersion
        .value(&h)
        .is_some_and(|d| close(d, h.deviance.unwrap_or(f64::NAN) / 19.0)));
    assert!(explain::card(&h, &Topic::Measure(Measure::Dispersion), 2).is_some());

    // quasi-Poisson and other links stay as they were: R's table, no cards
    for code in [
        "summary(glm(carb ~ wt, quasipoisson, cars))",
        "summary(glm(carb ~ wt, poisson(link = 'identity'), cars, start = c(1, 0.1)))",
        "summary(glm(carb ~ wt, poisson(link = 'sqrt'), cars))",
    ] {
        let items = run(&mut e, code);
        assert!(
            items
                .first()
                .and_then(|(_, t)| t.as_ref())
                .is_some_and(|t| t.model.is_none()),
            "{code}"
        );
    }
}

#[test]
fn an_offset_is_read_from_the_call_or_the_formula() {
    let Some(mut e) = engine() else { return };
    run(
        &mut e,
        "cars <- datasets::mtcars; cars$days <- cars$disp / 10",
    );
    // the Poisson dialog's code with an exposure: offset = log(exposure)
    run(
        &mut e,
        "fit <- stats::glm(carb ~ wt + hp, family = stats::poisson(), data = cars, offset = log(days))",
    );
    let f = facts(&mut e, "print(summary(fit))").unwrap_or_default();
    assert_eq!(f.kind, ModelKind::Poisson);
    assert_eq!(f.offset, "log(days)");
    assert_eq!(
        rcraft_engine::poisson::exposure(&f),
        Some("days".to_string())
    );
    matches_r(&mut e, &f, 31.0);
    let t = explain::card(&f, &Topic::Term("hp".into()), 2).unwrap_or_else(|| panic!("no card"));
    assert!(t.notes.iter().any(|n| n.lead == "Offset:"), "{t:?}");

    // typed with the call: run again, offset included
    let g = facts(
        &mut e,
        "summary(stats::glm(carb ~ wt + hp, family = stats::poisson(), data = cars, offset = log(days)))",
    )
    .unwrap_or_default();
    assert_eq!(g.offset, "log(days)");
    assert_eq!(g.pearson, f.pearson);

    // offset() in the formula
    run(
        &mut e,
        "fit <- glm(carb ~ wt + offset(log(days)), poisson, cars)",
    );
    let f = facts(&mut e, "summary(fit)").unwrap_or_default();
    assert_eq!(f.offset, "log(days)");
    assert!(f.pearson.is_some());
    matches_r(&mut e, &f, 31.0);
    // both
    run(
        &mut e,
        "fit <- glm(carb ~ wt + offset(log(days)), poisson, cars, offset = log(drat))",
    );
    let f = facts(&mut e, "summary(fit)").unwrap_or_default();
    assert_eq!(f.offset, "log(days) + log(drat)");
    matches_r(&mut e, &f, 31.0);
}

#[test]
fn a_factor_predictor_gets_a_card_per_level() {
    let Some(mut e) = engine() else { return };
    run(&mut e, "cars <- datasets::mtcars");
    run(
        &mut e,
        "cars$cylinders <- factor(cars$cyl); \
         fit <- stats::glm(carb ~ cylinders + wt, family = stats::poisson(), data = cars)",
    );
    let f = facts(&mut e, "print(summary(fit))").unwrap_or_default();
    assert_eq!(f.kind, ModelKind::Poisson);
    let names: Vec<&str> = f.terms.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["(Intercept)", "cylinders6", "cylinders8", "wt"]);
    // a factor's level has no mean or SD; a number has
    assert!(f.term("cylinders6").is_some_and(|t| t.sd.is_none()));
    assert!(f.term("wt").is_some_and(|t| t.sd.is_some()));
    matches_r(&mut e, &f, 31.0);
    // cylinders6 is a group against the first (4 cylinders): its card says
    // so in words, never R's name (sweep 2026-12-15, N1 and N6)
    let c = explain::card(&f, &Topic::Term("cylinders6".into()), 2)
        .unwrap_or_else(|| panic!("no card"));
    let rr = c.readings.iter().find(|r| r.caption == "Rate ratio");
    assert!(rr.is_some(), "{c:?}");
    let t = c.lead.clone() + &rr.map_or(String::new(), |r| r.text.clone());
    assert!(!t.contains("cylinders6"), "{t}");
    assert!(
        t.contains("ylinders 6 compared with 4") || t.contains("1 would mean no change"),
        "{t}"
    );
}
