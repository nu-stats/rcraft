//! P8.7o Poisson, step 2: a Poisson model's checks come with its summary, and
//! every number equals R's own, worked out by hand here. The steps the cards
//! offer run in R. Checked against a real R (skipped with a note when none is
//! found).

use std::time::{Duration, Instant};

use rcraft_engine::checks::{self, CheckKind, CheckStatus};
use rcraft_engine::explain::{Card, Remedy, Step};
use rcraft_engine::explain::{LmFacts, Topic};
use rcraft_engine::{Engine, Item, Outcome, ResultTable, Source};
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

#[test]
fn a_poisson_models_checks_equal_rs_own_numbers_and_their_steps_run() {
    let Some(mut e) = engine() else { return };
    run(&mut e, "cars <- datasets::mtcars");
    run(
        &mut e,
        "fit <- stats::glm(carb ~ wt + hp, family = stats::poisson(), data = cars)",
    );
    let f = facts(&mut e, "summary(fit)").unwrap_or_default();
    assert_eq!(f.object, "fit");
    let kinds: Vec<CheckKind> = f.checks.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            CheckKind::Dispersion,
            CheckKind::Counts,
            CheckKind::Zeros,
            CheckKind::Influence
        ]
    );
    let check = |k| f.check(k).cloned().unwrap_or_else(|| panic!("no {k:?}"));

    // spread: Pearson's chi-square over its df, and Cameron and Trivedi's
    // regression of ((y - mu)^2 - y) / mu on a constant, one-sided
    let by_hand = numbers(
        &mut e,
        "{ mu <- fitted(fit); y <- fit$y; aux <- ((y - mu)^2 - y) / mu; \
         s <- summary(lm(aux ~ 1))$coefficients; \
         c(sum(residuals(fit, 'pearson')^2) / fit$df.residual, \
           pt(s[1, 3], length(y) - 1, lower.tail = FALSE), s[1, 1], s[1, 2], s[1, 3]) }",
    );
    let d = check(CheckKind::Dispersion);
    assert!(close(d.number, by_hand[0]), "{d:?} vs {by_hand:?}");
    assert!(d.p.is_some_and(|p| close(p, by_hand[1])), "{d:?}");
    assert_eq!(d.df1, Some(29.0));
    assert_eq!(d.cut, Some(1.5));
    let disp = f.dispersion.unwrap_or_default();
    assert!(
        close(disp.alpha, by_hand[2]) && close(disp.se, by_hand[3]) && close(disp.t, by_hand[4])
    );
    // mtcars' carb varies less than a Poisson model expects: not a flag
    assert_eq!(d.status, CheckStatus::Fine);
    assert!(d.number < 1.0);

    // fit of the counts: the deviance against a chi-square on its df
    let g = numbers(
        &mut e,
        "c(deviance(fit), pchisq(deviance(fit), fit$df.residual, lower.tail = FALSE))",
    );
    let c = check(CheckKind::Counts);
    assert!(
        close(c.number, g[0]) && c.p.is_some_and(|p| close(p, g[1])),
        "{c:?}"
    );
    assert_eq!(c.status, CheckStatus::Fine);

    // zeros: van den Broek's score test, from the scores and information
    let z = numbers(
        &mut e,
        "{ mu <- fitted(fit); p0 <- exp(-mu); y <- fit$y; \
         u <- sum((y == 0) / p0 - 1); info <- sum((1 - p0) / p0) - sum(mu); \
         c(u^2 / info, pchisq(u^2 / info, 1, lower.tail = FALSE), sum(y == 0), \
           length(y), sum(dpois(0, mu))) }",
    );
    let zeros = check(CheckKind::Zeros);
    assert!(close(zeros.number, z[0]), "{zeros:?} vs {z:?}");
    assert!(zeros.p.is_some_and(|p| close(p, z[1])));
    assert_eq!((zeros.df1, zeros.df2), (Some(z[2]), Some(z[3])));
    assert!(zeros.cut.is_some_and(|x| close(x, z[4])));
    // no zeros seen where the model expects about 3: fewer, not flagged
    assert_eq!(zeros.status, CheckStatus::Fine);
    let t = card(&f, CheckKind::Zeros);
    assert!(
        t.lead
            .starts_with("Fewer zeros than the model expects: 0 seen against about 3.0"),
        "{}",
        t.lead
    );

    // cases that pull the fit: Cook's distance over 4/n
    let cd = numbers(
        &mut e,
        "c(max(cooks.distance(fit)), sum(cooks.distance(fit) > 4 / 32))",
    );
    let inf = check(CheckKind::Influence);
    assert!(close(inf.number, cd[0]), "{inf:?} vs {cd:?}");
    assert_eq!(inf.df1, Some(cd[1]));
    assert_eq!(inf.cut, Some(0.125));

    // the pictures' numbers: groups by fitted count, counts seen and
    // expected, and each row's linear predictor, standardized Pearson
    // residual and Cook's distance
    let groups = numbers(
        &mut e,
        "{ mu <- fitted(fit); y <- fit$y; g <- ceiling(rank(mu, ties.method = 'first') * 6 / 32); \
         c(tapply(mu, g, mean), tapply((y - mu)^2, g, mean), tabulate(g)) }",
    );
    assert_eq!(f.spread.len(), 6);
    for (i, row) in f.spread.iter().enumerate() {
        assert!(close(row[0], groups[i]), "{row:?} vs {groups:?}");
        assert!(close(row[1], groups[6 + i]));
        assert!(close(row[2], groups[12 + i]));
    }
    let table = numbers(
        &mut e,
        "{ mu <- fitted(fit); y <- fit$y; v <- 0:min(10, max(y)); \
         c(sapply(v, function(k) sum(y == k)), sapply(v, function(k) sum(dpois(k, mu)))) }",
    );
    let k = table.len() / 2;
    assert_eq!(f.count_table.len(), k);
    for (i, row) in f.count_table.iter().enumerate() {
        assert_eq!(row[0] as usize, i);
        assert!(
            close(row[1], table[i]) && close(row[2], table[k + i]),
            "{row:?}"
        );
    }
    let pts = numbers(
        &mut e,
        "c(fit$linear.predictors[1:3], rstandard(fit, type = 'pearson')[1:3], cooks.distance(fit)[1:3])",
    );
    assert_eq!(f.points.len(), 32);
    for (i, p) in f.points.iter().take(3).enumerate() {
        assert_eq!(p.row, i + 1);
        // R sends six significant digits for the pictures
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-5 * (1.0 + b.abs());
        assert!(near(p.fitted, pts[i]) && near(p.resid, pts[3 + i]), "{p:?}");
        assert!(p.cooks.is_some_and(|c| near(c, pts[6 + i])));
    }
    assert!(!f.smooth.is_empty());

    // every check has a card, ending "Yours to judge", and a row in the table
    for kind in &kinds {
        let c = card(&f, *kind);
        assert!(
            c.notes.iter().any(|n| n.lead == "Yours to judge:"),
            "{kind:?}"
        );
        assert_eq!(c.read_more.slug, "u-reading-a-poisson-model");
        assert!(c.rocky.contains("Rocky"), "{kind:?}");
        assert!(
            c.picture.is_some() || *kind == CheckKind::Influence,
            "{kind:?}"
        );
        // nothing is flagged here, so no card offers a step
        assert!(c.actions.is_empty(), "{kind:?}");
    }
    assert_eq!(checks::assumptions(&f).len(), 5);
    assert_eq!(
        checks::summary(&f).as_deref(),
        Some("all 4 fine: no problem found")
    );
    let cards = [
        Topic::Check(CheckKind::Dispersion),
        Topic::Check(CheckKind::Offset),
    ];
    assert!(rcraft_engine::explain::card(&f, &cards[0], 2).is_some());
    assert!(rcraft_engine::explain::card(&f, &cards[1], 2).is_none());

    // the steps run in R, with the numbers a person would expect
    for kind in &kinds {
        for r in checks::remedies(&f, *kind) {
            let code = code_of(&r);
            assert!(!code.is_empty(), "{kind:?} {}", r.label);
            if r.label == "Negative binomial" {
                continue; // below, on data that has the spread it fits
            }
            run(&mut e, &code);
        }
    }
    let quasi = checks::remedies(&f, CheckKind::Dispersion);
    assert_eq!(
        labels(&quasi),
        ["Quasi-Poisson refit", "Robust errors", "Negative binomial"]
    );
    let q = numbers(
        &mut e,
        &format!(
            "{{ res <- {}; c(res[, 'SE (quasi)'], res[, 'SE (Poisson)'] * sqrt(sum(residuals(fit, 'pearson')^2) / fit$df.residual)) }}",
            code_of(&quasi[0])
        ),
    );
    // quasi-Poisson refits by its own iterations, so its dispersion differs from
    // the Poisson fit's Pearson ratio in the sixth digit
    let (a, b) = q.split_at(q.len() / 2);
    assert!(
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-4 * y),
        "{q:?}"
    );
    // the robust errors: the sandwich, written another way here
    let r = numbers(
        &mut e,
        &format!(
            "{{ res <- {}; X <- model.matrix(fit); mu <- fitted(fit); h <- hatvalues(fit); \
             e <- ((fit$y - mu) / (1 - h))^2; \
             bread <- solve(t(X) %*% diag(mu) %*% X); \
             V <- bread %*% (t(X) %*% diag(e) %*% X) %*% bread; \
             c(res[, 2], sqrt(diag(V))) }}",
            code_of(&quasi[1])
        ),
    );
    let (a, b) = r.split_at(r.len() / 2);
    assert_eq!(a.len(), 3);
    assert!(a.iter().zip(b).all(|(x, y)| close(*x, *y)), "{r:?}");
}

#[test]
fn an_overdispersed_model_with_an_offset_is_flagged_and_its_steps_run() {
    let Some(mut e) = engine() else { return };
    run(
        &mut e,
        "set.seed(7); n <- 300; d <- data.frame(x = rnorm(n), years = runif(n, 0.5, 3)); \
         d$claims <- rnbinom(n, mu = exp(-0.2 + 0.5 * d$x) * d$years * 1.5, size = 0.8); \
         fit <- glm(claims ~ x + offset(log(years)), family = poisson, data = d); \
         fit2 <- glm(claims ~ x, family = poisson, data = d, offset = log(years))",
    );
    for (object, offset_word) in [("fit", "log(years)"), ("fit2", "log(years)")] {
        let f = facts(&mut e, &format!("summary({object})")).unwrap_or_default();
        assert_eq!(f.object, object);
        assert_eq!(f.offset, offset_word);
        let kinds: Vec<CheckKind> = f.checks.iter().map(|c| c.kind).collect();
        assert_eq!(
            kinds,
            [
                CheckKind::Dispersion,
                CheckKind::Counts,
                CheckKind::Zeros,
                CheckKind::Influence,
                CheckKind::Offset
            ],
            "{object}"
        );
        let dispersion = f
            .check(CheckKind::Dispersion)
            .cloned()
            .unwrap_or_else(|| panic!("no dispersion"));
        assert_eq!(dispersion.status, CheckStatus::Look);
        assert!(dispersion.number > 1.5);
        let off = f
            .check(CheckKind::Offset)
            .cloned()
            .unwrap_or_else(|| panic!("no offset"));
        assert_eq!(off.status, CheckStatus::Design);
        assert_eq!(off.word, offset_word);
        // the offset's median, smallest and largest, on the log scale
        let o = numbers(
            &mut e,
            &format!("{{ o <- {object}$offset; c(median(o), min(o), max(o)) }}"),
        );
        assert!(close(off.number, o[0]), "{off:?} vs {o:?}");
        assert!(off.df1.is_some_and(|x| close(x, o[1])) && off.df2.is_some_and(|x| close(x, o[2])));
        // Cook's distance cases, by name
        assert!(f.cases.len() <= 20);
        assert!(!f.cases.is_empty());
        let top = numbers(&mut e, &format!("max(cooks.distance({object}))"));
        assert!(close(f.cases[0].cooks, top[0]));

        // a flagged chip offers steps; each runs in R
        for kind in &kinds {
            let c = card(&f, *kind);
            let flagged = f
                .check(*kind)
                .is_some_and(|c| c.status == CheckStatus::Look);
            assert_eq!(!c.actions.is_empty(), flagged, "{kind:?}");
            for r in checks::remedies(&f, *kind) {
                run(&mut e, &code_of(&r));
            }
        }
        assert_eq!(
            labels(&checks::remedies(&f, CheckKind::Dispersion)),
            ["Quasi-Poisson refit", "Robust errors", "Negative binomial"]
        );
    }
    // the negative binomial step: MASS's own fit, its theta and the test
    let f = facts(&mut e, "summary(fit2)").unwrap_or_default();
    let nb = checks::remedies(&f, CheckKind::Dispersion)
        .into_iter()
        .find(|r| r.label == "Negative binomial")
        .unwrap_or_else(|| panic!("no negative binomial step"));
    let got = numbers(
        &mut e,
        &format!(
            "{{ res <- {}; ref <- MASS::glm.nb(claims ~ x + offset(log(years)), data = d); \
             c(res$theta, coef(res), ref$theta, coef(ref)) }}",
            code_of(&nb)
        ),
    );
    let h = got.len() / 2;
    assert!(
        got[..h]
            .iter()
            .zip(&got[h..])
            .all(|(a, b)| (a - b).abs() < 1e-4),
        "{got:?}"
    );
    // the zeros: the counts table step prints R's table
    let t = checks::remedies(&f, CheckKind::Zeros)
        .into_iter()
        .find(|r| r.label == "Counts seen and expected")
        .unwrap_or_else(|| panic!("no counts step"));
    let out = run(&mut e, &code_of(&t));
    let text: String = out.iter().map(|(t, _)| t.as_str()).collect();
    assert!(
        text.contains("Rows with each count: seen in the data"),
        "{text}"
    );
    // the refit without the cases: the same rows R would drop
    let refit = checks::remedies(&f, CheckKind::Influence)
        .into_iter()
        .find(|r| r.label == "Refit without them")
        .unwrap_or_else(|| panic!("no refit step"));
    let both = numbers(
        &mut e,
        &format!(
            "{{ res <- {}; drop <- rownames(d) %in% c({}); \
             c(coef(update(fit2, data = d[!drop, ]))) }}",
            code_of(&refit),
            f.cases
                .iter()
                .map(|c| format!("'{}'", c.row))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );
    assert_eq!(both.len(), 2);
    // Show them in Data names the rows
    let show = checks::remedies(&f, CheckKind::Influence)
        .into_iter()
        .find(|r| r.label == "Show them in Data");
    assert!(matches!(
        show.map(|r| r.step),
        Some(Step::Run { show: Some(_), .. })
    ));
}

#[test]
fn a_weighted_model_gets_no_checks_and_a_call_alone_is_checked_too() {
    let Some(mut e) = engine() else { return };
    run(
        &mut e,
        "set.seed(3); d <- data.frame(x = rnorm(60), w = runif(60, 1, 3)); \
         d$y <- rpois(60, exp(0.4 + 0.3 * d$x)); \
         fw <- glm(y ~ x, family = poisson, data = d, weights = w); \
         fit <- glm(y ~ x, family = poisson, data = d)",
    );
    let w = facts(&mut e, "summary(fw)").unwrap_or_default();
    assert!(w.checks.is_empty(), "{:?}", w.checks);
    assert_eq!(checks::summary(&w), None);
    assert!(checks::assumptions(&w).is_empty());
    // an overall check set for the same model, from its call alone
    let c = facts(&mut e, "summary(glm(y ~ x, family = poisson, data = d))").unwrap_or_default();
    assert_eq!(c.checks.len(), 4);
    assert!(c.object.is_empty() && !c.call.is_empty());
    // the steps work from the call, as for a logistic model
    for r in checks::remedies(&c, CheckKind::Dispersion) {
        if r.label != "Negative binomial" {
            run(&mut e, &code_of(&r));
        }
    }
}
