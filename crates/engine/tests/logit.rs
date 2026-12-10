//! P8.7o: a logistic model's summary in Results brings its numbers for the
//! linked table and cards, checked against a real R (skipped with a note when
//! none is found).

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

#[test]
fn a_logistic_models_summary_brings_its_numbers_for_the_cards() {
    let Some(mut e) = engine() else { return };
    run(&mut e, "cars <- datasets::mtcars");
    run(
        &mut e,
        "attr(cars$wt, 'label') <- 'Weight (1,000 lb)'; \
         fit <- stats::glm(am ~ wt + hp, family = stats::binomial(link = \"logit\"), data = cars)",
    );
    // as the Logistic model dialog prints it
    let f = facts(&mut e, "print(summary(fit))");
    let f = f.unwrap_or_else(|| panic!("no model numbers"));
    assert_eq!(f.kind, ModelKind::Logistic);
    assert_eq!(f.formula, "am ~ wt + hp");
    assert_eq!(f.response, "am");
    assert_eq!(f.data, "cars");
    assert_eq!(f.object, "fit");
    assert_eq!(f.n, Some(32.0));
    assert_eq!(f.rows, Some(32.0));
    assert_eq!(f.events, Some(13.0));
    assert_eq!((f.yes.as_str(), f.no.as_str()), ("1", "0"));
    assert_eq!(f.df_model, Some(2.0));
    assert_eq!(f.df_resid, Some(29.0));
    assert_eq!(f.terms.len(), 3);
    // the estimates, SEs, z and p as summary() has them
    let cf = numbers(&mut e, "coef(summary(fit))");
    assert_eq!(cf.len(), 12);
    for (i, t) in f.terms.iter().enumerate() {
        let col = |j: usize| cf.get(j * 3 + i).copied().unwrap_or(f64::NAN);
        assert!(close(t.estimate, col(0)), "{t:?}");
        assert!(close(t.se, col(1)), "{t:?}");
        assert!(close(t.t, col(2)), "{t:?}");
        assert!(close(t.p, col(3)), "{t:?}");
    }
    // the Wald interval is confint.default()'s, and the odds ratios its exp()
    let ci = numbers(&mut e, "exp(confint.default(fit))");
    for (i, t) in f.terms.iter().enumerate() {
        let (r, lo, hi) = t.odds_ratio().unwrap_or((f64::NAN, f64::NAN, f64::NAN));
        assert!(close(r, t.estimate.exp()));
        assert!(close(lo, ci.get(i).copied().unwrap_or(f64::NAN)), "{t:?}");
        assert!(
            close(hi, ci.get(i + 3).copied().unwrap_or(f64::NAN)),
            "{t:?}"
        );
    }
    let wt = f.term("wt").cloned().unwrap_or_default();
    assert_eq!(wt.label, "Weight (1,000 lb)");
    assert!(wt.mean.is_some_and(|m| close(m, 3.21725)));
    // the fit
    let fit = numbers(
        &mut e,
        "c(deviance(fit), fit$null.deviance, AIC(fit), 1 - deviance(fit) / fit$null.deviance, \
         fit$null.deviance - deviance(fit), \
         pchisq(fit$null.deviance - deviance(fit), 2, lower.tail = FALSE))",
    );
    assert_eq!(fit.len(), 6);
    let want = [f.deviance, f.null_deviance, f.aic, f.mcfadden, f.lr, f.lr_p];
    for (got, r) in want.iter().zip(&fit) {
        assert!(got.is_some_and(|g| close(g, *r)), "{got:?} vs {r}");
    }
    assert_eq!(f.df_null, Some(31.0));

    // every link opens a card
    for t in &f.terms {
        assert!(explain::card(&f, &Topic::Term(t.name.clone()), 2).is_some());
        assert!(explain::card(&f, &Topic::Stars(t.name.clone()), 2).is_some());
    }
    for m in Measure::of(&f) {
        let c = explain::card(&f, &Topic::Measure(*m), 2);
        assert!(c.is_some(), "{m:?}");
    }
    let c = explain::card(&f, &Topic::Term("wt".into()), 2).unwrap_or_else(|| panic!("no card"));
    assert!(
        c.readings.iter().any(|r| r.caption == "Odds ratio"),
        "{c:?}"
    );

    // typed, with the dialog's call: found by running the call again
    let f2 = facts(
        &mut e,
        "summary(stats::glm(am ~ wt + hp, family = stats::binomial(link = \"logit\"), data = cars))",
    )
    .unwrap_or_default();
    assert_eq!(f2.object, "");
    assert!(f2.call.starts_with("stats::glm("), "{}", f2.call);
    assert_eq!(f2.events, Some(13.0));
    // family = binomial, as a name
    let f3 = facts(&mut e, "summary(glm(am ~ wt, binomial, cars))").unwrap_or_default();
    assert_eq!(f3.kind, ModelKind::Logistic);
    assert_eq!(f3.events, Some(13.0));

    // a factor outcome: its second level is yes
    run(
        &mut e,
        "d <- datasets::mtcars; d$gearbox <- factor(ifelse(d$am == 1, 'manual', 'automatic'))",
    );
    let f4 = facts(&mut e, "summary(glm(gearbox ~ wt, binomial, d))").unwrap_or_default();
    assert_eq!((f4.yes.as_str(), f4.no.as_str()), ("manual", "automatic"));
    assert_eq!(f4.events, Some(13.0));

    // a data argument that is an expression is never run again: no events,
    // no McFadden, but the table and its cards
    let f5 = facts(
        &mut e,
        "summary(glm(am ~ wt, binomial, data = subset(cars, cyl > 4)))",
    )
    .unwrap_or_default();
    assert_eq!(f5.kind, ModelKind::Logistic);
    assert_eq!(f5.n, Some(21.0));
    assert_eq!(f5.events, None);
    assert_eq!(f5.mcfadden, None);
    assert_eq!(f5.data, "");

    // other links and families keep R's table without the cards; a printed
    // Poisson summary prints as before
    let probit = run(
        &mut e,
        "summary(glm(am ~ wt, binomial(link = 'probit'), cars))",
    );
    assert!(probit
        .first()
        .and_then(|(_, t)| t.as_ref())
        .is_some_and(|t| t.model.is_none()));
    let pois = run(&mut e, "print(summary(glm(carb ~ wt, poisson, cars)))");
    assert!(pois.iter().all(|(_, t)| t.is_none()), "{pois:?}");
}
