//! P8.7.4: Compare models against a real R (skipped with a note when none is
//! found). The numbers the window shows are R's own: the F test is `anova()`,
//! the criteria are `AIC()` and `BIC()`, and the rows used are the ones each
//! model's frame holds; the verdict's words are read from them.

use std::time::{Duration, Instant};

use rcraft_engine::compare::{self, parse_compare, Coef, CompareFacts, Pin, TestStep};
use rcraft_engine::{Engine, Item, Outcome, QueryResult, Source};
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

/// Runs `code` as a command and returns what it printed.
fn run(e: &mut Engine, code: &str) -> String {
    let id = e.submit(Source::Typed, code);
    assert!(id.is_ok(), "{id:?}");
    settle(e);
    let outcome = e.history().entries().last().and_then(|h| h.outcome);
    assert_eq!(outcome, Some(Outcome::Ok), "{code}");
    let id = id.unwrap_or_default();
    e.results()
        .blocks()
        .iter()
        .filter(|b| b.command == id)
        .flat_map(|b| b.items.iter())
        .filter_map(|i| match i {
            Item::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// An answer that never came: a test that asks for it fails.
fn none() -> QueryResult {
    QueryResult {
        ok: false,
        text: "no answer".into(),
    }
}

/// R's first F test, or numbers a comparison cannot equal.
fn the_step(f: &CompareFacts) -> TestStep {
    let step = f.steps.first().cloned();
    assert!(step.is_some(), "no F test in {f:?}");
    step.unwrap_or(TestStep {
        from: 0,
        to: 0,
        df: f64::NAN,
        df_resid: f64::NAN,
        sum_sq: None,
        f: f64::NAN,
        p: f64::NAN,
    })
}

/// What R prints for `code`, run out of sight.
fn ask(e: &mut Engine, code: &str) -> String {
    let id = e.query(code);
    let limit = Instant::now() + Duration::from_secs(60);
    while e.query_result(id).is_none() {
        e.poll(Duration::from_millis(50));
        assert!(Instant::now() < limit, "R did not answer");
    }
    let r = e.query_result(id).cloned().unwrap_or_else(none);
    assert!(r.ok, "{code}\n{}", r.text);
    r.text
}

fn number(e: &mut Engine, expr: &str) -> f64 {
    ask(e, &format!("cat(sprintf('%.15g', {expr}))"))
        .trim()
        .parse()
        .unwrap_or(f64::NAN)
}

fn near(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-9 * b.abs().max(1.0),
        "{a} is not R's {b}"
    );
}

fn pin(call: &str, data: &str, formula: &str) -> Pin {
    Pin {
        call: call.into(),
        data: data.into(),
        formula: formula.into(),
        ..Pin::default()
    }
}

fn facts(e: &mut Engine, pins: &[Pin], common: bool) -> CompareFacts {
    let code = compare::code(pins, common, false).unwrap_or_default();
    assert!(!code.is_empty(), "no code");
    let text = ask(e, &code);
    let f = parse_compare(&text);
    assert!(f.is_some(), "no facts in:\n{text}");
    f.unwrap_or_default()
}

fn words(f: &CompareFacts) -> String {
    compare::verdict(f)
        .iter()
        .map(|n| format!("{} {}", n.lead, n.text))
        .collect::<Vec<_>>()
        .join("\n")
}

const SMALL: &str = "lm(formula = mpg ~ wt + hp, data = mtcars)";
const BIG: &str = "lm(formula = mpg ~ wt + hp + drat, data = mtcars)";

#[test]
fn nested_models_on_the_same_rows_give_rs_f_test_aic_and_bic() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let pins = [
        pin(SMALL, "mtcars", "mpg ~ wt + hp"),
        pin(BIG, "mtcars", "mpg ~ wt + hp + drat"),
    ];
    let f = facts(&mut e, &pins, false);
    assert!(f.rows_same && f.response_same && !f.refit);
    assert_eq!(f.nested, [1, 2]);

    // the numbers are R's: anova(), AIC(), BIC(), summary()
    run(
        &mut e,
        &format!("m1 <- {SMALL}; m2 <- {BIG}; a <- anova(m1, m2)"),
    );
    let step = the_step(&f);
    near(step.f, number(&mut e, "a[2, 'F']"));
    near(step.p, number(&mut e, "a[2, 'Pr(>F)']"));
    near(step.df, number(&mut e, "a[2, 'Df']"));
    near(step.df_resid, number(&mut e, "a[2, 'Res.Df']"));
    for (i, name) in [(1usize, "m1"), (2, "m2")] {
        let m = f.model(i).cloned().unwrap_or_default();
        let nan = f64::NAN;
        near(
            m.aic.unwrap_or(nan),
            number(&mut e, &format!("AIC({name})")),
        );
        near(
            m.bic.unwrap_or(nan),
            number(&mut e, &format!("BIC({name})")),
        );
        near(
            m.r2.unwrap_or(nan),
            number(&mut e, &format!("summary({name})$r.squared")),
        );
        near(
            m.adj_r2.unwrap_or(nan),
            number(&mut e, &format!("summary({name})$adj.r.squared")),
        );
        near(m.n.unwrap_or(nan), number(&mut e, &format!("nobs({name})")));
    }
    let drat = f
        .model(2)
        .and_then(|m| m.coefs.iter().find(|c| c.name == "drat"))
        .cloned()
        .unwrap_or(Coef {
            name: "missing".into(),
            estimate: f64::NAN,
            se: f64::NAN,
            p: f64::NAN,
        });
    near(
        drat.estimate,
        number(&mut e, "coef(summary(m2))['drat', 1]"),
    );
    near(drat.p, number(&mut e, "coef(summary(m2))['drat', 4]"));

    // the words: same rows, the F test's exact p as the cards write it
    let text = words(&f);
    let p = rcraft_engine::explain::p_value(step.p);
    assert!(text.contains("Same rows."), "{text}");
    assert!(text.contains(&format!("p-value: {p}")), "{text}");
    assert!(text.contains("Model 2 adds drat to Model 1."), "{text}");
    assert!(text.contains("The F test prefers Model 1."), "{text}");

    // the table: R's stars after each estimate
    let t = compare::table(&f, 2);
    let wt = t.terms.iter().find(|r| r.name == "wt");
    assert_eq!(wt.map(|r| r.cells.len()), Some(2));
    assert!(
        wt.is_some_and(|r| r.cells.first().is_some_and(|c| c.ends_with("***"))),
        "{wt:?}"
    );

    // the printed version runs in plain R and shows R's own anova
    let code = compare::code(&pins, false, true).unwrap_or_default();
    let shown = run(&mut e, &code);
    assert!(shown.contains("Coefficients, with R's stars"), "{shown}");
    assert!(
        shown.contains("F test of each model against the one before it"),
        "{shown}"
    );
    assert!(shown.contains("Pr(>F)"), "{shown}");
    assert!(shown.contains("Rows used"), "{shown}");
}

#[test]
fn models_on_different_rows_are_not_compared_until_refit_on_the_common_rows() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    run(&mut e, "cars2 <- mtcars; cars2$drat[c(3, 7)] <- NA");
    let small = "lm(formula = mpg ~ wt + hp, data = cars2)";
    let big = "lm(formula = mpg ~ wt + hp + drat, data = cars2)";
    let pins = [
        pin(small, "cars2", "mpg ~ wt + hp"),
        pin(big, "cars2", "mpg ~ wt + hp + drat"),
    ];
    let f = facts(&mut e, &pins, false);
    assert!(!f.rows_same, "{f:?}");
    assert_eq!(f.rows_common, Some(30.0));
    assert_eq!(
        (f.model(1).and_then(|m| m.n), f.model(2).and_then(|m| m.n)),
        (Some(32.0), Some(30.0))
    );
    assert!(f.nested.is_empty(), "no F test on different rows");
    let text = words(&f);
    assert!(text.contains("Not the same rows."), "{text}");
    assert!(text.contains("The models used 32 and 30 rows."), "{text}");
    assert!(text.contains("not valid"), "{text}");
    assert!(!text.contains("AIC is lowest"), "{text}");
    assert!(compare::can_refit(&pins));
    assert!(compare::table(&f, 2).fit.iter().all(|r| r.best.is_none()));

    // the printed version says so in R's own words
    let shown = run(
        &mut e,
        &compare::code(&pins, false, true).unwrap_or_default(),
    );
    assert!(
        shown.contains("do not compare them. 30 rows are used by every model"),
        "{shown}"
    );

    // refit on the rows both can use: the numbers are R's on those rows
    let g = facts(&mut e, &pins, true);
    assert!(g.refit && g.rows_same);
    assert_eq!(g.nested, [1, 2]);
    run(
        &mut e,
        "ok <- complete.cases(cars2[, c('mpg', 'wt', 'hp', 'drat')]); \
         m1 <- lm(mpg ~ wt + hp, cars2[ok, ]); m2 <- lm(mpg ~ wt + hp + drat, cars2[ok, ]); \
         a <- anova(m1, m2)",
    );
    let step = the_step(&g);
    near(step.f, number(&mut e, "a[2, 'F']"));
    near(step.p, number(&mut e, "a[2, 'Pr(>F)']"));
    let nan = f64::NAN;
    near(
        g.model(1).and_then(|m| m.aic).unwrap_or(nan),
        number(&mut e, "AIC(m1)"),
    );
    near(
        g.model(2).and_then(|m| m.bic).unwrap_or(nan),
        number(&mut e, "BIC(m2)"),
    );
    let text = words(&g);
    assert!(text.contains("Fitted again on the same rows."), "{text}");
    assert!(text.contains("Every model used the same 30 rows"), "{text}");
    // the refit's printed version runs too
    let shown = run(
        &mut e,
        &compare::code(&pins, true, true).unwrap_or_default(),
    );
    assert!(
        shown.contains("F test of each model against the one before it"),
        "{shown}"
    );
}

#[test]
fn models_that_are_not_nested_and_models_of_other_outcomes() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let a = pin(
        "lm(formula = mpg ~ wt, data = mtcars)",
        "mtcars",
        "mpg ~ wt",
    );
    let b = pin(
        "lm(formula = mpg ~ hp, data = mtcars)",
        "mtcars",
        "mpg ~ hp",
    );
    let f = facts(&mut e, &[a.clone(), b], false);
    assert!(f.rows_same && f.nested.is_empty(), "{f:?}");
    let text = words(&f);
    assert!(text.contains("Not nested."), "{text}");
    assert!(text.contains("AIC is lowest for Model 1"), "{text}");
    // another outcome is not compared
    let c = pin(
        "lm(formula = log(mpg) ~ wt, data = mtcars)",
        "mtcars",
        "log(mpg) ~ wt",
    );
    let f = facts(&mut e, &[a, c], false);
    assert!(!f.response_same);
    assert!(words(&f).contains("Not the same outcome."));
    // R's refusal comes back as text, not a crash
    let bad = pin(
        "lm(formula = nope ~ wt, data = mtcars)",
        "mtcars",
        "nope ~ wt",
    );
    let code = compare::code(&[bad.clone(), bad], false, false).unwrap_or_default();
    let id = e.query(&code);
    let limit = Instant::now() + Duration::from_secs(60);
    while e.query_result(id).is_none() {
        e.poll(Duration::from_millis(50));
        assert!(Instant::now() < limit, "R did not answer");
    }
    let r = e.query_result(id).cloned().unwrap_or_else(none);
    assert!(!r.ok || parse_compare(&r.text).is_none());
}

const LOGIT_SMALL: &str = "glm(formula = am ~ wt, family = binomial, data = mtcars)";
const LOGIT_BIG: &str = "glm(formula = am ~ wt + hp, family = binomial, data = mtcars)";
const LOGIT_OTHER: &str = "glm(formula = am ~ hp, family = binomial, data = mtcars)";

fn logit_pin(call: &str, formula: &str) -> Pin {
    Pin {
        kind: rcraft_rproto::model::ModelKind::Logistic,
        ..pin(call, "mtcars", formula)
    }
}

/// P8.7o: logistic models get the likelihood-ratio test, checked by hand from
/// the deviances (not from `anova()`), and McFadden's R² from the log
/// likelihood of the model with the intercept alone.
#[test]
fn nested_logistic_models_give_the_likelihood_ratio_test_and_mcfadden() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let pins = [
        logit_pin(LOGIT_SMALL, "am ~ wt"),
        logit_pin(LOGIT_BIG, "am ~ wt + hp"),
    ];
    let f = facts(&mut e, &pins, false);
    assert!(f.is_logistic() && f.kind_same() && f.rows_same, "{f:?}");
    assert_eq!(f.nested, [1, 2]);
    run(
        &mut e,
        &format!("g1 <- {LOGIT_SMALL}; g2 <- {LOGIT_BIG}; g0 <- glm(am ~ 1, family = binomial, data = mtcars)"),
    );
    let step = the_step(&f);
    near(step.f, number(&mut e, "deviance(g1) - deviance(g2)"));
    near(
        step.p,
        number(
            &mut e,
            "pchisq(deviance(g1) - deviance(g2), df = 1, lower.tail = FALSE)",
        ),
    );
    near(step.df, 1.0);
    assert_eq!(step.sum_sq, None);
    for (i, name) in [(1usize, "g1"), (2, "g2")] {
        let m = f.model(i).cloned().unwrap_or_default();
        let nan = f64::NAN;
        near(
            m.r2.unwrap_or(nan),
            number(
                &mut e,
                &format!("1 - as.numeric(logLik({name})) / as.numeric(logLik(g0))"),
            ),
        );
        near(
            m.deviance.unwrap_or(nan),
            number(&mut e, &format!("deviance({name})")),
        );
        near(
            m.aic.unwrap_or(nan),
            number(&mut e, &format!("AIC({name})")),
        );
        near(
            m.bic.unwrap_or(nan),
            number(&mut e, &format!("BIC({name})")),
        );
        assert_eq!(m.adj_r2, None);
    }
    let hp = f
        .model(2)
        .and_then(|m| m.coefs.iter().find(|c| c.name == "hp"))
        .map_or(f64::NAN, |c| c.p);
    near(hp, number(&mut e, "coef(summary(g2))['hp', 4]"));

    let text = words(&f);
    let p = rcraft_engine::explain::p_value(step.p);
    assert!(
        text.contains(&format!(
            "Model 2 adds hp to Model 1. χ²(1) = 9.12, p-value: {p}."
        )),
        "{text}"
    );
    assert!(
        text.contains("The likelihood-ratio test prefers Model 2."),
        "{text}"
    );
    let t = compare::table(&f, 2);
    assert_eq!(t.fit.first().map(|r| r.name), Some("McFadden R²"));

    // the printed version runs in plain R and shows R's analysis of deviance
    let code = compare::code(&pins, false, true).unwrap_or_default();
    let shown = run(&mut e, &code);
    assert!(
        shown.contains("Likelihood-ratio test of each model"),
        "{shown}"
    );
    assert!(shown.contains("Analysis of Deviance Table"), "{shown}");
    assert!(shown.contains("McFadden R-squared"), "{shown}");

    // models that are not nested get AIC and BIC only
    let other = [
        logit_pin(LOGIT_SMALL, "am ~ wt"),
        logit_pin(LOGIT_OTHER, "am ~ hp"),
    ];
    let f = facts(&mut e, &other, false);
    assert!(f.nested.is_empty() && f.steps.is_empty());
    let text = words(&f);
    assert!(
        text.contains("so the likelihood-ratio test does not apply"),
        "{text}"
    );
    assert!(text.contains("AIC is lowest for Model 1"), "{text}");

    // a linear and a logistic model are never put together
    let mixed = [pin(SMALL, "mtcars", "mpg ~ wt + hp"), pins[1].clone()];
    assert_eq!(compare::code(&mixed, false, false), None);
}

const POIS_SMALL: &str = "glm(formula = carb ~ wt, family = poisson, data = mtcars)";
const POIS_BIG: &str = "glm(formula = carb ~ wt + hp, family = poisson, data = mtcars)";

fn pois_pin(call: &str, data: &str, formula: &str) -> Pin {
    Pin {
        kind: rcraft_rproto::model::ModelKind::Poisson,
        ..pin(call, data, formula)
    }
}

/// Poisson models get the likelihood-ratio test, checked by hand from the
/// deviances, the Pearson χ² over df from the residuals, and a note on the
/// spread only when a model's counts vary more than Poisson expects.
#[test]
fn nested_poisson_models_give_the_likelihood_ratio_test_and_the_dispersion() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let pins = [
        pois_pin(POIS_SMALL, "mtcars", "carb ~ wt"),
        pois_pin(POIS_BIG, "mtcars", "carb ~ wt + hp"),
    ];
    let f = facts(&mut e, &pins, false);
    assert!(f.is_poisson() && f.kind_same() && f.rows_same, "{f:?}");
    assert!(!f.is_logistic());
    assert_eq!(f.nested, [1, 2]);
    run(&mut e, &format!("g1 <- {POIS_SMALL}; g2 <- {POIS_BIG}"));
    let step = the_step(&f);
    near(step.f, number(&mut e, "deviance(g1) - deviance(g2)"));
    near(
        step.p,
        number(
            &mut e,
            "pchisq(deviance(g1) - deviance(g2), df = 1, lower.tail = FALSE)",
        ),
    );
    near(step.df, 1.0);
    assert_eq!(step.sum_sq, None);
    let nan = f64::NAN;
    for (i, name) in [(1usize, "g1"), (2, "g2")] {
        let m = f.model(i).cloned().unwrap_or_default();
        near(
            m.deviance.unwrap_or(nan),
            number(&mut e, &format!("deviance({name})")),
        );
        near(
            m.dispersion.unwrap_or(nan),
            number(
                &mut e,
                &format!("sum(residuals({name}, 'pearson')^2) / df.residual({name})"),
            ),
        );
        near(
            m.aic.unwrap_or(nan),
            number(&mut e, &format!("AIC({name})")),
        );
        near(
            m.bic.unwrap_or(nan),
            number(&mut e, &format!("BIC({name})")),
        );
        assert_eq!(m.adj_r2, None);
    }
    let wt = f
        .model(2)
        .and_then(|m| m.coefs.iter().find(|c| c.name == "wt"))
        .map_or(nan, |c| c.estimate);
    near(wt, number(&mut e, "coef(g2)[['wt']]"));

    let t = compare::table(&f, 2);
    let names: Vec<&str> = t.fit.iter().map(|r| r.name).collect();
    assert_eq!(
        names,
        ["Deviance", "Pearson χ² / df", "AIC", "BIC", "Rows used"]
    );
    assert!(t.text().contains("Estimates are log expected counts"));
    let text = words(&f);
    assert!(
        text.contains("Model 2 adds hp to Model 1. χ²(1) = "),
        "{text}"
    );
    assert!(text.contains("Likelihood-ratio test."), "{text}");
    assert!(
        !text.contains("vary more than Poisson expects"),
        "mtcars carb is not overdispersed: {text}"
    );

    // the printed version runs in plain R
    let shown = run(
        &mut e,
        &compare::code(&pins, false, true).unwrap_or_default(),
    );
    assert!(shown.contains("Analysis of Deviance Table"), "{shown}");
    assert!(shown.contains("Pearson chi-squared / df"), "{shown}");

    // a Poisson and a logistic or a linear model are never put together
    let mixed = [pins[0].clone(), logit_pin(LOGIT_SMALL, "am ~ wt")];
    assert_eq!(compare::code(&mixed, false, false), None);
    let mixed = [pins[0].clone(), pin(SMALL, "mtcars", "mpg ~ wt + hp")];
    assert_eq!(compare::code(&mixed, false, false), None);
}

/// Counts with more spread than Poisson, over unequal exposures: the models
/// are compared with the same offset (nested, tested), the dispersion note
/// is there, and a model with another offset is not tested against them.
#[test]
fn poisson_models_with_an_offset_and_too_much_spread_say_so() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    run(
        &mut e,
        "set.seed(3); d <- data.frame(x = rnorm(80), z = rnorm(80), expo = runif(80, 1, 5)); \
         d$y <- rpois(80, d$expo * exp(0.5 + 0.6 * d$x) * rgamma(80, 1, 1))",
    );
    let a = "glm(formula = y ~ x, family = poisson, data = d, offset = log(expo))";
    let b = "glm(formula = y ~ x + z, family = poisson, data = d, offset = log(expo))";
    let c = "glm(formula = y ~ x + z, family = poisson, data = d)";
    let pins = [pois_pin(a, "d", "y ~ x"), pois_pin(b, "d", "y ~ x + z")];
    let f = facts(&mut e, &pins, false);
    assert_eq!(f.nested, [1, 2], "{f:?}");
    run(&mut e, &format!("g1 <- {a}; g2 <- {b}"));
    near(
        the_step(&f).f,
        number(&mut e, "deviance(g1) - deviance(g2)"),
    );
    let m1 = f.model(1).cloned().unwrap_or_default();
    let disp = m1.dispersion.unwrap_or(f64::NAN);
    near(
        disp,
        number(&mut e, "sum(residuals(g1, 'pearson')^2) / df.residual(g1)"),
    );
    assert!(disp > 1.5, "the simulated counts are overdispersed: {disp}");
    let text = words(&f);
    assert!(
        text.contains(
            "The counts vary more than Poisson expects. Pearson χ² / df is over 1.5 for Model 1"
        ),
        "{text}"
    );
    // the same terms with another offset are not a nested pair
    let other = [pois_pin(a, "d", "y ~ x"), pois_pin(c, "d", "y ~ x + z")];
    let f = facts(&mut e, &other, false);
    assert!(f.nested.is_empty() && f.steps.is_empty(), "{f:?}");
}
