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

/// The code a remedy runs.
fn code_of(r: &rcraft_engine::explain::Remedy) -> String {
    match &r.step {
        rcraft_engine::explain::Step::Run { code, .. } => code.clone(),
        _ => String::new(),
    }
}

#[test]
fn a_logistic_models_checks_come_with_its_summary_and_their_steps_run() {
    use rcraft_engine::checks::{self, CheckKind, CheckStatus};
    let Some(mut e) = engine() else { return };
    run(&mut e, "cars <- datasets::mtcars");
    run(
        &mut e,
        "fit <- glm(am ~ wt + hp, family = binomial, data = cars)",
    );
    let f = facts(&mut e, "summary(fit)").unwrap_or_default();
    let kinds: Vec<CheckKind> = f.checks.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            CheckKind::Separation,
            CheckKind::Events,
            CheckKind::Tangle,
            CheckKind::Logit,
            CheckKind::Influence
        ]
    );
    let check = |k| f.check(k).cloned().unwrap_or_else(|| panic!("no {k:?}"));
    // no fitted probability at 0 or 1; R's fit settled
    let sep = check(CheckKind::Separation);
    assert_eq!(sep.status, CheckStatus::Fine);
    assert_eq!(sep.number, 0.0);
    assert_eq!(sep.df2, Some(1.0));
    // 13 manual cars for 2 coefficients
    let ev = check(CheckKind::Events);
    assert_eq!(
        (ev.status, ev.number, ev.df1, ev.df2),
        (CheckStatus::Look, 6.5, Some(13.0), Some(2.0))
    );
    // the VIF from the coefficients' correlation, 1 / (1 - r^2) for two
    let vif = numbers(
        &mut e,
        "{ r <- cov2cor(vcov(fit))['wt', 'hp']; 1 / (1 - r^2) }",
    );
    let tangle = check(CheckKind::Tangle);
    assert!(close(tangle.number, vif[0]), "{tangle:?} vs {vif:?}");
    assert_eq!(f.vifs.len(), 2);
    // Box and Tidwell: the likelihood-ratio test of x log(x) added
    let bt = numbers(
        &mut e,
        "{ w <- glm(am ~ wt + hp + I(wt * log(wt)) + I(hp * log(hp)), binomial, cars); \
         a <- anova(fit, w, test = 'Chisq'); c(a$Deviance[2], a[['Pr(>Chi)']][2]) }",
    );
    let logit = check(CheckKind::Logit);
    assert!(close(logit.number, bt[0]), "{logit:?} vs {bt:?}");
    assert!(logit.p.is_some_and(|p| close(p, bt[1])));
    assert_eq!(logit.word, "wt, hp");
    // Cook's distance over 4/n, as cooks.distance() gives it
    let cd = numbers(&mut e, "sort(cooks.distance(fit), decreasing = TRUE)[1:2]");
    let inf = check(CheckKind::Influence);
    assert_eq!(inf.df1, Some(2.0));
    assert!(close(inf.number, cd[0]));
    assert_eq!(
        f.cases.first().map(|c| c.row.as_str()),
        Some("Toyota Corona")
    );
    assert!(!f.points.is_empty() && !f.smooth.is_empty());

    // every check has a card and a row in the assumptions table
    for k in &kinds {
        let c = checks::card(&f, *k, 2).unwrap_or_else(|| panic!("no card for {k:?}"));
        assert!(c.notes.iter().any(|n| n.lead == "Yours to judge:"), "{k:?}");
        assert_eq!(c.read_more.slug, "u-reading-a-logistic-model");
    }
    assert_eq!(checks::assumptions(&f).len(), 6);
    // the steps the cards offer run in R
    for k in [
        CheckKind::Events,
        CheckKind::Influence,
        CheckKind::Tangle,
        CheckKind::Logit,
    ] {
        for r in checks::remedies(&f, k) {
            let code = code_of(&r);
            assert!(!code.is_empty(), "{k:?} {}", r.label);
            run(&mut e, &code);
        }
    }

    // separation: x splits the rows perfectly
    run(
        &mut e,
        "sep <- data.frame(x = 1:10, y = c(0, 0, 0, 0, 0, 1, 1, 1, 1, 1)); \
         fit3 <- suppressWarnings(glm(y ~ x, binomial, sep))",
    );
    let f3 = facts(&mut e, "summary(fit3)").unwrap_or_default();
    let sep = f3
        .check(CheckKind::Separation)
        .cloned()
        .unwrap_or_else(|| panic!("no separation"));
    assert_eq!(sep.status, CheckStatus::Look);
    assert_eq!(sep.number as usize, f3.edges.len());
    assert!(sep.number >= 8.0, "{sep:?}");
    assert_eq!(
        checks::verdict(&sep),
        format!("worth a look ({} rows)", f3.edges.len())
    );
    let steps = checks::remedies(&f3, CheckKind::Separation);
    assert_eq!(
        steps.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(),
        ["Firth logistic", "Show them in Data"]
    );
    for r in &steps {
        run(&mut e, &code_of(r));
    }
    // Firth's fit is finite under separation; with one 0/1 predictor its log
    // odds ratio is the table's with 1/2 added to each cell (Haldane)
    let firth = code_of(&steps[0]);
    let got = numbers(
        &mut e,
        &format!("{{ fit <- fit3; res <- {firth}; res[2, 1] }}"),
    );
    assert!(
        got.last().is_some_and(|b| b.is_finite() && *b > 0.0),
        "{got:?}"
    );
    run(
        &mut e,
        "tab <- data.frame(x = c(0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1), \
         y = c(0, 0, 0, 1, 1, 0, 1, 1, 1, 1, 1, 1)); fit4 <- glm(y ~ x, binomial, tab)",
    );
    let f4 = facts(&mut e, "summary(fit4)").unwrap_or_default();
    let firth4 = steps
        .first()
        .map(|_| {
            rcraft_catalog::logit_checks::firth(rcraft_catalog::model_checks::Fit {
                object: &f4.object,
                call: &f4.call,
                data: &f4.data,
            })
            .unwrap_or_default()
        })
        .unwrap_or_default();
    let b = numbers(&mut e, &format!("{{ res <- {firth4}; res[2, 1] }}"));
    // cells: x0: 3 no, 2 yes; x1: 1 no, 6 yes
    let haldane = ((6.5_f64 * 3.5) / (1.5 * 2.5)).ln();
    assert!(
        b.last().is_some_and(|b| (b - haldane).abs() < 1e-6),
        "{b:?} vs {haldane}"
    );
}
