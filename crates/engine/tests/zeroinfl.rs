//! P8.7o zero-inflated: the summary of `pscl::zeroinfl` brings two tables, the
//! count part and the zero part, with the numbers for their linked cards and
//! the model checks, and every number equals R's own, worked out by hand
//! here. Checked against a real R with pscl (skipped with a note when none).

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

#[allow(clippy::panic)]
fn must(c: Option<Card>) -> Card {
    c.unwrap_or_else(|| panic!("no card"))
}

#[allow(clippy::panic)]
fn card(f: &LmFacts, k: CheckKind) -> Card {
    checks::card(f, k, 2).unwrap_or_else(|| panic!("no card for {k:?}"))
}

const DATA: &str = "suppressMessages(library(pscl)); set.seed(3); n <- 300; \
    d <- data.frame(x = rnorm(n), z = rnorm(n), days = runif(n, 1, 5)); \
    attr(d$x, 'label') <- 'Age (decades)'; \
    zero <- rbinom(n, 1, plogis(-0.5 + 0.8 * d$z)); \
    d$y <- ifelse(zero == 1, 0, rnbinom(n, mu = exp(0.5 + 0.4 * d$x) * d$days, size = 2)); \
    fit <- zeroinfl(y ~ x + offset(log(days)) | z, data = d, dist = 'negbin'); \
    fitp <- zeroinfl(y ~ x | z, data = d, dist = 'poisson')";

/// The two models' numbers from the two tables `code` printed: the count
/// part and the zero part.
#[allow(clippy::panic)]
fn parts(e: &mut Engine, code: &str) -> (LmFacts, LmFacts) {
    let all: Vec<LmFacts> = run(e, code)
        .into_iter()
        .filter_map(|(_, t)| t.and_then(|t| t.model))
        .map(|f| *f)
        .collect();
    let count = all.iter().find(|f| f.is_zeroinfl()).cloned();
    let zero = all.iter().find(|f| f.is_zero_part()).cloned();
    match (count, zero) {
        (Some(c), Some(z)) => (c, z),
        _ => panic!("the two parts did not both come: {} models", all.len()),
    }
}

#[test]
fn a_zero_inflated_summary_equals_rs_numbers_and_its_cards_read_them() {
    let Some(mut e) = engine() else { return };
    run(&mut e, DATA);
    for code in ["summary(fit)", "print(summary(fit))"] {
        let (c, z) = parts(&mut e, code);
        assert_eq!(c.kind, ModelKind::ZeroInfl, "{code}");
        assert_eq!(z.kind, ModelKind::ZeroPart, "{code}");
        assert!(c.is_count() && c.is_zinb() && !c.is_negbin() && !c.is_poisson());
        assert!(!z.is_count() && !z.is_logistic());
        assert_eq!(c.offset, "log(days)");
        assert_eq!(c.n, Some(300.0));
    }
    let (c, z) = parts(&mut e, "summary(fit)");
    assert_eq!(c.object, "fit");
    assert_eq!(c.data, "d");
    assert_eq!(c.formula, "y ~ x + offset(log(days)) | z");

    // the count part's terms (not Log(theta)) and the zero part's are R's
    let cf = numbers(&mut e, "coef(summary(fit))$count[c('(Intercept)', 'x'), ]");
    assert_eq!(c.terms.len(), 2);
    for (i, t) in c.terms.iter().enumerate() {
        let col = |j: usize| cf.get(j * 2 + i).copied().unwrap_or(f64::NAN);
        assert!(close(t.estimate, col(0)) && close(t.se, col(1)), "{t:?}");
        assert!(close(t.t, col(2)) && close(t.p, col(3)), "{t:?}");
    }
    let zf = numbers(&mut e, "coef(summary(fit))$zero");
    assert_eq!(z.terms.len(), 2);
    for (i, t) in z.terms.iter().enumerate() {
        let col = |j: usize| zf.get(j * 2 + i).copied().unwrap_or(f64::NAN);
        assert!(close(t.estimate, col(0)) && close(t.se, col(1)), "{t:?}");
        assert!(close(t.t, col(2)) && close(t.p, col(3)), "{t:?}");
        // the interval is the Wald one
        assert!(close(t.low, t.estimate - 1.959963984540054 * t.se), "{t:?}");
    }
    assert_eq!(c.term("x").map(|t| t.label.as_str()), Some("Age (decades)"));
    assert!(c.term("Log(theta)").is_none());

    // theta, its SE, and the likelihood-ratio test against the Poisson counts
    let th = numbers(
        &mut e,
        "local({ m0 <- update(fit, dist = 'poisson'); \
         lr <- max(0, 2 * (as.numeric(logLik(fit)) - as.numeric(logLik(m0)))); \
         c(fit$theta, fit$theta * fit$SE.logtheta, lr, pchisq(lr, 1, lower.tail = FALSE) / 2) })",
    );
    let t = c.theta.unwrap_or_default();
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

    // the fit: AIC and log likelihood (theta counted), Pearson, zeros, the
    // chance of an always-zero case
    let fitn = numbers(
        &mut e,
        "c(AIC(fit), as.numeric(logLik(fit)), attr(logLik(fit), 'df'), \
         sum(residuals(fit, 'pearson')^2), fit$df.residual, sum(fit$y == 0), \
         sum(predict(fit, type = 'prob')[, 1]), mean(predict(fit, type = 'zero')), \
         min(predict(fit, type = 'zero')), max(predict(fit, type = 'zero')))",
    );
    let cn = c.counts.unwrap_or_default();
    let zs = c.zero_share.unwrap_or_default();
    let want = [
        c.aic,
        c.loglik.map(|l| l.0),
        c.loglik.map(|l| l.1),
        c.pearson,
        c.df_resid,
        Some(cn.zeros),
        cn.expected_zeros,
        Some(zs.mean),
        Some(zs.min),
        Some(zs.max),
    ];
    for (i, w) in want.iter().enumerate() {
        assert!(
            w.is_some_and(|w| close(w, fitn[i])),
            "{i}: {w:?} vs {:?}",
            fitn[i]
        );
    }

    // every card reads
    for (f, t) in c
        .terms
        .iter()
        .map(|t| (&c, t))
        .chain(z.terms.iter().map(|t| (&z, t)))
    {
        for topic in [Topic::Term(t.name.clone()), Topic::Stars(t.name.clone())] {
            let card = explain::card(f, &topic, 2).unwrap_or_else(|| panic!("no card {topic:?}"));
            assert!(
                !card.lead.is_empty() || !card.readings.is_empty(),
                "{topic:?}"
            );
        }
    }
    let zx = must(explain::card(&z, &Topic::Term("z".into()), 2));
    assert!(
        zx.lead.contains("always-zero") && zx.readings[0].caption == "Odds ratio",
        "{zx:?}"
    );
    let zi = must(explain::card(&z, &Topic::Term("(Intercept)".into()), 2));
    assert!(zi.lead.contains("always-zero"), "{zi:?}");
    let cx = must(explain::card(&c, &Topic::Term("x".into()), 2));
    assert!(
        cx.notes.iter().any(|n| n.lead == "The count part:"),
        "{cx:?}"
    );
    assert!(cx.notes.iter().any(|n| n.text.contains("rate")), "{cx:?}");
    assert_eq!(cx.read_more.slug, "u-reading-a-zero-inflated-model");
    let tiles = Measure::of(&c);
    assert_eq!(tiles, &Measure::ZINB[..]);
    assert!(Measure::of(&z).is_empty());
    for m in tiles {
        let card = explain::card(&c, &Topic::Measure(*m), 2)
            .unwrap_or_else(|| panic!("no card for {m:?}"));
        assert!(!card.readings.is_empty(), "{m:?}");
    }
}

#[test]
fn a_zero_inflated_models_checks_are_rs_numbers() {
    let Some(mut e) = engine() else { return };
    run(&mut e, DATA);
    let (c, _) = parts(&mut e, "summary(fit)");
    let check = |k: CheckKind| {
        c.check(k)
            .cloned()
            .unwrap_or_else(|| panic!("no {k:?} check"))
    };
    // Vuong's test against the same counts without a zero part: pscl's own
    // AIC-corrected statistic
    let v = numbers(
        &mut e,
        "local({ std <- MASS::glm.nb(y ~ x + offset(log(days)), data = d); \
         o <- capture.output(pscl::vuong(std, fit)); \
         row <- strsplit(trimws(o[grep('AIC-corrected', o)]), ' +')[[1]]; \
         raw <- strsplit(trimws(o[grep('^Raw', o)]), ' +')[[1]]; \
         as.numeric(c(row[2], row[6], raw[2])) })",
    );
    let i = check(CheckKind::Inflation);
    assert!(
        (i.number - v[0]).abs() < 1e-5 * (1.0 + v[0].abs()),
        "{i:?} {v:?}"
    );
    assert!(
        i.p.is_some_and(|p| (p - v[1]).abs() < 1e-3 * v[1].max(1e-12) + 1e-9),
        "{i:?} {v:?}"
    );
    assert!(
        i.cut
            .is_some_and(|r| (r - v[2]).abs() < 1e-5 * (1.0 + v[2].abs())),
        "{i:?} {v:?}"
    );
    assert_eq!(
        i.status,
        if v[1] >= 0.05 {
            CheckStatus::Look
        } else {
            CheckStatus::Fine
        }
    );
    // the spread, the zeros, theta and the offset
    let n = numbers(
        &mut e,
        "local({ p <- predict(fit, type = 'prob'); p0 <- p[, 1]; zeros <- sum(fit$y == 0); \
         s <- (zeros - sum(p0))^2 / sum(p0 * (1 - p0)); m0 <- update(fit, dist = 'poisson'); \
         lr <- max(0, 2 * (as.numeric(logLik(fit)) - as.numeric(logLik(m0)))); \
         c(sum(residuals(fit, 'pearson')^2) / fit$df.residual, s, pchisq(s, 1, lower.tail = FALSE), \
         zeros, sum(p0), lr, pchisq(lr, 1, lower.tail = FALSE) / 2, median(fit$offset$count)) })",
    );
    let d = check(CheckKind::Dispersion);
    assert!(
        close(d.number, n[0])
            && d.status
                == if n[0] > 1.5 {
                    CheckStatus::Look
                } else {
                    CheckStatus::Fine
                }
    );
    let zc = check(CheckKind::Zeros);
    assert!(
        close(zc.number, n[1]) && zc.p.is_some_and(|p| close(p, n[2])),
        "{zc:?} {n:?}"
    );
    assert!(
        zc.df1.is_some_and(|x| close(x, n[3])) && zc.cut.is_some_and(|x| close(x, n[4])),
        "{zc:?}"
    );
    let th = check(CheckKind::Theta);
    assert!(
        close(th.number, n[5]) && th.p.is_some_and(|p| close(p, n[6])),
        "{th:?} {n:?}"
    );
    let o = check(CheckKind::Offset);
    assert!(
        close(o.number, n[7]) && o.status == CheckStatus::Design && o.word == "log(days)",
        "{o:?}"
    );
    // no check from the linear or logistic models
    assert!(c.check(CheckKind::Spread).is_none() && c.check(CheckKind::Influence).is_none());

    // each check has a card, and the assumptions table lists them
    for k in [
        CheckKind::Inflation,
        CheckKind::Theta,
        CheckKind::Dispersion,
        CheckKind::Zeros,
        CheckKind::Offset,
    ] {
        let cd = card(&c, k);
        assert!(!cd.lead.is_empty() && !cd.readings.is_empty(), "{k:?}");
        assert_eq!(cd.read_more.slug, "u-reading-a-zero-inflated-model");
    }
    let rows = checks::assumptions(&c);
    assert_eq!(
        rows.first().map(|r| r.kind),
        Some(Some(CheckKind::Inflation))
    );
    assert!(rows.len() >= 5 && rows.last().is_some_and(|r| r.kind.is_none()));

    // the steps run in R, whatever the verdict: the same counts without a zero
    // part with Vuong's test, and the counts seen and expected
    for k in [CheckKind::Inflation, CheckKind::Zeros] {
        let cd = card(&c, k);
        let steps = checks::remedies(&c, k);
        assert!(!steps.is_empty(), "{k:?}");
        let _ = cd;
        for r in &steps {
            let out: String = run(&mut e, &code_of(r))
                .into_iter()
                .map(|(t, _)| t)
                .collect();
            assert!(!out.is_empty(), "{}", r.label);
            if r.label == "Without a zero part" {
                assert!(
                    out.contains("Vuong") && out.contains("AIC-corrected"),
                    "{out}"
                );
            }
            if r.label == "Counts seen and expected" {
                assert!(out.contains("expected"), "{out}");
            }
        }
    }
}

#[test]
fn a_zero_inflated_poisson_model_has_no_theta_and_a_zero_part_without_figures() {
    let Some(mut e) = engine() else { return };
    run(&mut e, DATA);
    let (c, z) = parts(&mut e, "summary(fitp)");
    assert!(c.is_zeroinfl() && !c.is_zinb() && c.theta.is_none());
    assert_eq!(c.offset, "");
    assert_eq!(Measure::of(&c), &Measure::ZEROINFL[..]);
    assert!(c.check(CheckKind::Theta).is_none());
    assert!(c.check(CheckKind::Inflation).is_some());
    let cn = c.counts.unwrap_or_default();
    let want = numbers(
        &mut e,
        "c(sum(fitp$y == 0), sum(predict(fitp, type = 'prob')[, 1]))",
    );
    assert!(close(cn.zeros, want[0]) && cn.expected_zeros.is_some_and(|x| close(x, want[1])));
    // the extra-zero tile and its card
    let card = must(explain::card(&c, &Topic::Measure(Measure::ZeroShare), 2));
    assert!(card.lead.contains("always-zero"), "{card:?}");
    // the two tables' cards name the Poisson model
    let t = must(explain::card(&z, &Topic::Term("z".into()), 2));
    assert!(
        t.notes
            .iter()
            .any(|n| n.text.contains("zero-inflated Poisson")),
        "{t:?}"
    );
    // the zero part has a predictor the count part lacks, so the shelf has
    // the two tiles that need no setting of both parts; the zero part has none
    assert_eq!(
        rcraft_engine::visuals::offered(&c),
        vec![
            rcraft_engine::visuals::Viz::RateRatio,
            rcraft_engine::visuals::Viz::RateTable
        ]
    );
    assert!(rcraft_engine::visuals::offered(&z).is_empty());
    assert!(rcraft_engine::visuals::why_none(&z).contains("count part"));
}
