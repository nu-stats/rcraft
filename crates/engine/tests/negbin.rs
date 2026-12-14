//! P8.7o negative binomial: the summary of `MASS::glm.nb` brings its numbers
//! for the linked table, cards and checks, and every number equals R's own,
//! worked out by hand here. The steps the cards offer run in R. Checked
//! against a real R (skipped with a note when none is found).

use std::time::{Duration, Instant};

use rcraft_engine::checks::{self, CheckKind, CheckStatus};
use rcraft_engine::explain::{self, Card, LmFacts, Measure, Remedy, Step, Topic};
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
    let limit = Instant::now() + Duration::from_secs(120);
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

/// The code a remedy runs.
fn code_of(r: &Remedy) -> String {
    match &r.step {
        Step::Run { code, .. } => code.clone(),
        _ => String::new(),
    }
}

fn labels(rs: &[Remedy]) -> Vec<&str> {
    rs.iter().map(|r| r.label.as_str()).collect()
}

#[allow(clippy::panic)]
fn card(f: &LmFacts, k: CheckKind) -> Card {
    checks::card(f, k, 2).unwrap_or_else(|| panic!("no card for {k:?}"))
}

const DATA: &str = "set.seed(11); n <- 240; \
    d <- data.frame(x = rnorm(n), g = rnorm(n), years = runif(n, 0.5, 3)); \
    attr(d$x, 'label') <- 'Age (decades)'; \
    d$claims <- rnbinom(n, mu = exp(-0.3 + 0.5 * d$x) * d$years, size = 1.5); \
    fit <- MASS::glm.nb(claims ~ x + g + offset(log(years)), data = d)";

#[test]
fn a_negative_binomial_summary_equals_rs_numbers_and_its_cards_read_them() {
    let Some(mut e) = engine() else { return };
    run(&mut e, DATA);
    for code in [
        "print(summary(fit))",
        "summary(fit)",
        "summary(MASS::glm.nb(claims ~ x + g + offset(log(years)), data = d))",
    ] {
        let f = facts(&mut e, code).unwrap_or_else(|| panic!("no model numbers for {code}"));
        assert_eq!(f.kind, ModelKind::NegBin, "{code}");
        assert!(f.is_negbin() && f.is_count() && !f.is_poisson() && !f.is_logistic());
        assert_eq!(f.offset, "log(years)");
        assert_eq!(f.terms.len(), 3);
        assert_eq!(f.data, "d");
        assert_eq!(f.n, Some(240.0));
    }
    let f = facts(&mut e, "summary(fit)").unwrap_or_default();
    assert_eq!(f.object, "fit");
    // the table, as summary() prints it
    let cf = numbers(&mut e, "coef(summary(fit))");
    let k = f.terms.len();
    assert_eq!(cf.len(), 4 * k);
    for (i, t) in f.terms.iter().enumerate() {
        let col = |j: usize| cf.get(j * k + i).copied().unwrap_or(f64::NAN);
        assert!(close(t.estimate, col(0)) && close(t.se, col(1)), "{t:?}");
        assert!(close(t.t, col(2)) && close(t.p, col(3)), "{t:?}");
    }
    let ci = numbers(&mut e, "exp(confint.default(fit))");
    for (i, t) in f.terms.iter().enumerate() {
        let (r, lo, hi) = t.rate_ratio().unwrap_or((f64::NAN, f64::NAN, f64::NAN));
        assert!(close(r, t.estimate.exp()));
        assert!(close(lo, ci.get(i).copied().unwrap_or(f64::NAN)), "{t:?}");
        assert!(
            close(hi, ci.get(i + k).copied().unwrap_or(f64::NAN)),
            "{t:?}"
        );
    }
    assert_eq!(f.term("x").map(|t| t.label.as_str()), Some("Age (decades)"));
    // theta, its SE and the likelihood-ratio test against the Poisson fit
    let th = numbers(
        &mut e,
        "{ p <- glm(claims ~ x + g + offset(log(years)), family = poisson, data = d); \
         lr <- max(0, 2 * (as.numeric(logLik(fit)) - as.numeric(logLik(p)))); \
         c(fit$theta, fit$SE.theta, lr, pchisq(lr, 1, lower.tail = FALSE) / 2) }",
    );
    let t = f.theta.unwrap_or_default();
    assert!(
        close(t.value, th[0]) && t.se.is_some_and(|s| close(s, th[1])),
        "{t:?} {th:?}"
    );
    assert!(
        t.lr.is_some_and(|x| (x - th[2]).abs() < 1e-6 * (1.0 + th[2])),
        "{t:?} {th:?}"
    );
    assert!(
        t.lr_p.is_some_and(|x| (x - th[3]).abs() < 1e-9),
        "{t:?} {th:?}"
    );
    // the fit: deviance, null deviance, AIC (theta counted), LR, Pearson, zeros
    let fit = numbers(
        &mut e,
        "c(deviance(fit), fit$null.deviance, AIC(fit), fit$null.deviance - deviance(fit), \
         sum(residuals(fit, 'pearson')^2), fit$df.residual, sum(fit$y == 0), \
         sum(dnbinom(0, size = fit$theta, mu = fitted(fit))))",
    );
    let c = f.counts.unwrap_or_default();
    let want = [
        f.deviance,
        f.null_deviance,
        f.aic,
        f.lr,
        f.pearson,
        f.df_resid,
        Some(c.zeros),
        c.expected_zeros,
    ];
    for (got, r) in want.iter().zip(&fit) {
        assert!(got.is_some_and(|g| close(g, *r)), "{got:?} vs {r}");
    }
    // the tiles: theta in the place of the dispersion
    assert_eq!(
        Measure::of(&f),
        &[
            Measure::Deviance,
            Measure::Aic,
            Measure::Lr,
            Measure::Theta,
            Measure::Rows
        ]
    );
    assert!(Measure::Theta.value(&f).is_some_and(|v| close(v, th[0])));
    for m in Measure::of(&f) {
        let card = explain::card(&f, &Topic::Measure(*m), 2)
            .unwrap_or_else(|| panic!("no card for {m:?}"));
        assert_eq!(card.read_more.slug, "u-reading-a-negative-binomial-model");
        assert!(!card.rocky.is_empty(), "{m:?}");
    }
    for t in &f.terms {
        let card = explain::card(&f, &Topic::Term(t.name.clone()), 2)
            .unwrap_or_else(|| panic!("no card for {}", t.name));
        assert_eq!(card.read_more.slug, "u-reading-a-negative-binomial-model");
        // with an offset, the words are about rates, never counts of points
        let text = format!("{} {:?}", card.lead, card.readings);
        assert!(!text.contains("number of points"), "{text}");
    }
    // quasi-Poisson, negative binomial with another link, and Poisson stay as they were
    for code in [
        "summary(glm(claims ~ x, family = quasipoisson, data = d))",
        "summary(MASS::glm.nb(claims ~ x, data = d, link = sqrt))",
    ] {
        let g = facts(&mut e, code);
        assert!(g.is_none_or(|g| g.kind != ModelKind::NegBin), "{code}");
    }
    let g = facts(
        &mut e,
        "summary(glm(claims ~ x, family = poisson, data = d))",
    )
    .unwrap_or_default();
    assert_eq!(g.kind, ModelKind::Poisson);
    assert!(g.theta.is_none());
}

#[test]
fn a_negative_binomial_models_checks_equal_rs_numbers_and_their_steps_run() {
    let Some(mut e) = engine() else { return };
    run(&mut e, DATA);
    let f = facts(&mut e, "summary(fit)").unwrap_or_default();
    let kinds: Vec<CheckKind> = f.checks.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            CheckKind::Dispersion,
            CheckKind::Theta,
            CheckKind::Counts,
            CheckKind::Zeros,
            CheckKind::Influence,
            CheckKind::Offset
        ]
    );
    let check = |k| f.check(k).cloned().unwrap_or_else(|| panic!("no {k:?}"));
    let by_hand = numbers(
        &mut e,
        "{ mu <- fitted(fit); y <- fit$y; p0 <- dnbinom(0, size = fit$theta, mu = mu); \
         p <- glm(claims ~ x + g + offset(log(years)), family = poisson, data = d); \
         lr <- max(0, 2 * (as.numeric(logLik(fit)) - as.numeric(logLik(p)))); \
         s <- (sum(y == 0) - sum(p0))^2 / sum(p0 * (1 - p0)); \
         c(sum(residuals(fit, 'pearson')^2) / fit$df.residual, lr, \
           pchisq(lr, 1, lower.tail = FALSE) / 2, deviance(fit), \
           pchisq(deviance(fit), fit$df.residual, lower.tail = FALSE), \
           s, pchisq(s, 1, lower.tail = FALSE), sum(y == 0), sum(p0), \
           max(cooks.distance(fit)), sum(cooks.distance(fit) > 4 / length(y))) }",
    );
    let d = check(CheckKind::Dispersion);
    assert!(close(d.number, by_hand[0]), "{d:?} vs {by_hand:?}");
    assert_eq!((d.p, d.cut), (None, Some(1.5)));
    assert!(f.dispersion.is_none());
    let t = check(CheckKind::Theta);
    assert!(
        (t.number - by_hand[1]).abs() < 1e-6 * (1.0 + by_hand[1]),
        "{t:?}"
    );
    assert!(t.p.is_some_and(|p| (p - by_hand[2]).abs() < 1e-9), "{t:?}");
    assert!(t
        .cut
        .is_some_and(|x| close(x, f.theta.unwrap_or_default().value)));
    // plainly more spread than Poisson here: not flagged
    assert_eq!(t.status, CheckStatus::Fine);
    let c = check(CheckKind::Counts);
    assert!(close(c.number, by_hand[3]) && c.p.is_some_and(|p| close(p, by_hand[4])));
    let z = check(CheckKind::Zeros);
    assert!(close(z.number, by_hand[5]), "{z:?}");
    assert!(z.p.is_some_and(|p| close(p, by_hand[6])));
    assert_eq!(z.df1, Some(by_hand[7]));
    assert!(z.cut.is_some_and(|x| close(x, by_hand[8])));
    let inf = check(CheckKind::Influence);
    assert!(close(inf.number, by_hand[9]) && inf.df1 == Some(by_hand[10]));
    assert_eq!(check(CheckKind::Offset).word, "log(years)");
    // the counts seen and expected come from the negative binomial
    let table = numbers(
        &mut e,
        "{ mu <- fitted(fit); y <- fit$y; v <- 0:min(10, max(y)); \
         c(sapply(v, function(k) sum(y == k)), \
           sapply(v, function(k) sum(dnbinom(k, size = fit$theta, mu = mu)))) }",
    );
    let k = table.len() / 2;
    assert_eq!(f.count_table.len(), k);
    for (i, row) in f.count_table.iter().enumerate() {
        assert!(
            close(row[1], table[i]) && close(row[2], table[k + i]),
            "{row:?}"
        );
    }
    assert_eq!(f.spread.len(), 8);

    // every check has a card and a row, in the negative binomial's words
    for kind in &kinds {
        let c = card(&f, *kind);
        assert!(
            c.notes.iter().any(|n| n.lead == "Yours to judge:"),
            "{kind:?}"
        );
        assert_eq!(c.read_more.slug, "u-reading-a-negative-binomial-model");
        assert!(c.rocky.contains("Rocky"), "{kind:?}");
        let text = format!("{} {:?} {:?}", c.lead, c.readings, c.notes);
        assert!(!text.contains("Cameron and Trivedi's test"), "{kind:?}");
        assert!(
            *kind == CheckKind::Theta || !text.contains("a Poisson model expects"),
            "{kind:?} {text}"
        );
    }
    assert!(card(&f, CheckKind::Dispersion)
        .picture
        .is_some_and(|p| !p.curve.is_empty() && p.line.is_none()));
    let rows = checks::assumptions(&f);
    assert_eq!(rows.len(), 7);
    assert_eq!(rows.first().map(|r| r.kind), Some(Some(CheckKind::Theta)));

    // each step offered for a check runs in R; the Poisson step, the curve
    // and the robust errors are checked below
    for kind in &kinds {
        for r in checks::remedies(&f, *kind) {
            let code = code_of(&r);
            assert!(!code.is_empty(), "{kind:?} {}", r.label);
            run(&mut e, &code);
        }
    }
    let beside = checks::remedies(&f, CheckKind::Theta);
    assert_eq!(labels(&beside), ["Poisson beside it"]);
    let got = numbers(
        &mut e,
        &format!(
            "{{ res <- {}; ref <- glm(claims ~ x + g + offset(log(years)), family = poisson, data = d); \
             c(coef(res), coef(ref)) }}",
            code_of(&beside[0])
        ),
    );
    let h = got.len() / 2;
    assert_eq!(h, 3);
    assert!(
        got[..h]
            .iter()
            .zip(&got[h..])
            .all(|(a, b)| (a - b).abs() < 1e-5),
        "{got:?}"
    );
    let r = checks::remedies(&f, CheckKind::Counts);
    assert_eq!(labels(&r), ["Try a curve", "Robust errors"]);
    // the robust errors: the sandwich, written another way here
    let sand = numbers(
        &mut e,
        &format!(
            "{{ res <- {}; X <- model.matrix(fit); mu <- fitted(fit); v <- 1 + mu / fit$theta; \
             h <- hatvalues(fit); \
             bread <- solve(t(X) %*% diag(mu / v) %*% X); \
             V <- bread %*% (t(X) %*% diag(((fit$y - mu) / v / (1 - h))^2) %*% X) %*% bread; \
             c(res[, 2], sqrt(diag(V))) }}",
            code_of(&r[1])
        ),
    );
    let (a, b) = sand.split_at(sand.len() / 2);
    assert_eq!(a.len(), 3);
    assert!(a.iter().zip(b).all(|(x, y)| close(*x, *y)), "{sand:?}");
    // the curve's likelihood-ratio test
    let curve = numbers(
        &mut e,
        &format!(
            "{{ {}; c2 <- update(fit, . ~ . + I(x^2) + I(g^2)); \
             2 * (as.numeric(logLik(c2)) - as.numeric(logLik(fit))) }}",
            code_of(&r[0])
        ),
    );
    assert_eq!(curve.len(), 1);
}

#[test]
fn a_negative_binomial_fit_with_no_extra_spread_flags_theta() {
    let Some(mut e) = engine() else { return };
    run(
        &mut e,
        "set.seed(5); n <- 150; d <- data.frame(x = rnorm(n)); \
         d$y <- rpois(n, exp(0.5 + 0.3 * d$x)); \
         fit <- suppressWarnings(MASS::glm.nb(y ~ x, data = d))",
    );
    let f = facts(&mut e, "summary(fit)").unwrap_or_default();
    assert!(f.is_negbin());
    let t = f.check(CheckKind::Theta).cloned();
    assert!(
        t.as_ref().is_some_and(|t| t.status == CheckStatus::Look),
        "{t:?}"
    );
    let c = card(&f, CheckKind::Theta);
    assert!(
        c.lead
            .starts_with("The data show no clear extra spread over Poisson"),
        "{}",
        c.lead
    );
    // nothing is wrong with the model, so no other way to fit it is offered
    assert!(c.actions.is_empty());
    assert!(c
        .notes
        .iter()
        .any(|n| n.lead == "How much it matters:" && n.text.contains("Nothing is wrong")));
    // a weighted fit gets no checks
    run(&mut e, "d$w <- runif(150, 1, 3); fw <- suppressWarnings(MASS::glm.nb(y ~ x, data = d, weights = w))");
    let w = facts(&mut e, "summary(fw)").unwrap_or_default();
    assert!(w.checks.is_empty(), "{:?}", w.checks);
}
