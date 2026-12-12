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
    // quasi-Poisson summary prints as before (a Poisson one has its own cards: tests/poisson.rs)
    let probit = run(
        &mut e,
        "summary(glm(am ~ wt, binomial(link = 'probit'), cars))",
    );
    assert!(probit
        .first()
        .and_then(|(_, t)| t.as_ref())
        .is_some_and(|t| t.model.is_none()));
    let pois = run(&mut e, "print(summary(glm(carb ~ wt, quasipoisson, cars)))");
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

/// A CSV file's rows, each a list of cells (R's `write.csv` quoting).
fn csv_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .map(|line| {
            let mut cells = Vec::new();
            let mut cell = String::new();
            let mut quoted = false;
            let mut chars = line.chars().peekable();
            while let Some(c) = chars.next() {
                match (c, quoted) {
                    ('"', true) if chars.peek() == Some(&'"') => {
                        cell.push('"');
                        chars.next();
                    }
                    ('"', _) => quoted = !quoted,
                    (',', false) => cells.push(std::mem::take(&mut cell)),
                    _ => cell.push(c),
                }
            }
            cells.push(cell);
            cells
        })
        .collect()
}

#[test]
fn a_logistic_models_visualizations_are_rs_numbers_and_their_code_runs() {
    use rcraft_engine::logit_visuals::{self as lv, Levels, Per};
    use rcraft_engine::visuals::{self, Viz};
    let Some(mut e) = engine() else { return };
    run(
        &mut e,
        "cars <- datasets::mtcars; \
         cars$gearbox <- factor(cars$am, levels = 0:1, labels = c('automatic', 'manual')); \
         attr(cars$wt, 'label') <- 'Weight (1,000 lb)'; \
         attr(cars$hp, 'label') <- 'Horsepower (hp)'; \
         fit <- glm(gearbox ~ wt + hp, family = binomial, data = cars)",
    );
    let f = facts(&mut e, "summary(fit)").unwrap_or_else(|| panic!("no model numbers"));
    assert_eq!(visuals::offered(&f), Viz::LOGIT.to_vec(), "{f:?}");
    assert_eq!(f.yes, "manual");

    // the covariance, the ranges and the quartiles are R's
    let vc = numbers(&mut e, "vcov(fit)");
    assert_eq!(vc.len(), 9);
    for (i, a) in ["(Intercept)", "wt", "hp"].iter().enumerate() {
        for (j, b) in ["(Intercept)", "wt", "hp"].iter().enumerate() {
            let v = f.covariance(a, b).unwrap_or(f64::NAN);
            assert!(
                close(v, vc.get(j * 3 + i).copied().unwrap_or(0.0)),
                "{a} {b}"
            );
        }
    }
    assert_eq!(f.range("hp"), Some((52.0, 335.0)));
    let q = numbers(&mut e, "quantile(cars$hp, c(0.25, 0.5, 0.75))");
    assert_eq!(f.quartiles("hp").map(|q| q.to_vec()), Some(q));

    // a chance and its interval, as predict() on the log-odds scale gives them
    let r = numbers(
        &mut e,
        "local({ p <- predict(fit, data.frame(wt = 3, hp = 150), type = 'link', se.fit = TRUE); \
         z <- qnorm(0.975); plogis(c(p$fit, p$fit - z * p$se.fit, p$fit + z * p$se.fit)) })",
    );
    let c = lv::predict(&f, &[3.0, 150.0]).unwrap_or_else(|| panic!("no chance"));
    assert!(
        close(c.p, r[0]) && close(c.low, r[1]) && close(c.high, r[2]),
        "{c:?} {r:?}"
    );

    // the odds ratio per 1 SD of horsepower is 12, too big to picture, so
    // the figure and its words use 10 horsepower: as R works it out
    let mut ch = lv::choices(&f);
    let or_sd = numbers(
        &mut e,
        "local({ s <- coef(summary(fit)); k <- 10; z <- qnorm(0.975); \
         exp(c(s['hp', 1], s['hp', 1] - z * s['hp', 2], s['hp', 1] + z * s['hp', 2]) * k) })",
    );
    let hp = lv::odds_rows(&f, &ch, 2)
        .into_iter()
        .find(|r| r.name == "hp")
        .unwrap_or_else(|| panic!("no hp"));
    assert!(
        close(hp.or, or_sd[0]) && close(hp.low, or_sd[1]) && close(hp.high, or_sd[2]),
        "{hp:?}"
    );

    // the calibration groups, by the rule the shelf's R draws them with
    let cal = numbers(
        &mut e,
        "local({ p <- fitted(fit); y <- fit$y; k <- max(2L, min(10L, length(p) %/% 5L)); \
         br <- unique(quantile(p, seq(0, 1, length.out = k + 1L), names = FALSE)); \
         g <- cut(p, br, include.lowest = TRUE); c(tapply(p, g, mean), tapply(y, g, mean)) })",
    );
    assert_eq!(f.calibration.len() * 2, cal.len());
    let half = f.calibration.len();
    for (i, g) in f.calibration.iter().enumerate() {
        assert!(close(g[0], cal[i]) && close(g[1], cal[half + i]), "{g:?}");
    }
    // each group's interval is Wilson's, as prop.test() without the
    // continuity correction gives it
    let wilson = numbers(
        &mut e,
        "local({ p <- fitted(fit); y <- fit$y; k <- max(2L, min(10L, length(p) %/% 5L)); \
         br <- unique(quantile(p, seq(0, 1, length.out = k + 1L), names = FALSE)); \
         g <- cut(p, br, include.lowest = TRUE); x <- tapply(y, g, sum); s <- tabulate(g, nbins = nlevels(g)); \
         suppressWarnings(unlist(lapply(seq_along(s), function(i) prop.test(x[[i]], s[[i]], correct = FALSE)$conf.int))) })",
    );
    assert_eq!(f.calibration_ci.len() * 2, wilson.len());
    for (i, ci) in f.calibration_ci.iter().enumerate() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(
            near(ci[0], wilson[2 * i]) && near(ci[1], wilson[2 * i + 1]),
            "{ci:?} {wilson:?}"
        );
    }
    // the binned residuals (Gelman and Hill 2007): groups of nearly equal
    // size in the order of the fitted chances, each one's average miss
    let bins = numbers(
        &mut e,
        "local({ p <- fitted(fit); y <- fit$y; n <- length(p); k <- max(2L, min(20L, floor(sqrt(n)))); \
         g <- ceiling(rank(p, ties.method = 'first') * k / n); \
         c(tapply(p, g, mean), tapply(y - p, g, mean), qnorm(0.975) * sqrt(tapply(p, g, mean) * (1 - tapply(p, g, mean)) / tabulate(g))) })",
    );
    assert_eq!(f.bins.len() * 3, bins.len(), "{:?}", f.bins);
    let k = f.bins.len();
    for (i, b) in f.bins.iter().enumerate() {
        assert!(
            close(b[0], bins[i]) && close(b[1], bins[k + i]) && close(b[3], bins[2 * k + i]),
            "{b:?} {bins:?}"
        );
    }

    // every tile's code runs in R, with each control as the reader may set it
    let table = lv::table(&f).unwrap_or_else(|| panic!("no table"));
    let dir = std::env::temp_dir().join(format!("rcraft-logit-shelf-{}", std::process::id()));
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let mut settings = vec![ch.clone()];
    for per in [Per::Sd, Per::Unit, Per::Step] {
        settings.push(lv::Choices { per, ..ch.clone() });
    }
    for levels in [Levels::Quartiles, Levels::Typed] {
        settings.push(lv::Choices {
            levels,
            ..ch.clone()
        });
    }
    for (k, choices) in settings.iter().enumerate() {
        for viz in Viz::LOGIT {
            let code = lv::code(&f, viz, choices).unwrap_or_else(|| panic!("no code for {viz:?}"));
            let text: String = run(&mut e, &code.code)
                .into_iter()
                .map(|(t, _)| t)
                .collect();
            if viz == Viz::OddsTable {
                // R writes the table the way the window shows it
                for row in &table.rows {
                    for cell in row {
                        assert!(text.contains(cell.as_str()), "{cell} in {text}");
                    }
                }
                assert!(text.contains(&table.note), "{text}");
            }
            if viz == Viz::ChanceIf && k == 0 {
                let at_means = lv::predict(&f, &ch.values).unwrap_or_else(|| panic!("no chance"));
                let shown = format!("{:.1}", 100.0 * at_means.p);
                assert!(text.contains(&shown), "{shown} in {text}");
            }
            if let (Some(body), 0) = (code.body, k) {
                for ext in ["png", "pdf"] {
                    let path = dir.join(format!("{viz:?}.{ext}"));
                    let save =
                        rcraft_catalog::model_shelf::to_file(&body, &path.to_string_lossy(), ext)
                            .unwrap_or_default();
                    run(&mut e, &save);
                    assert!(
                        std::fs::metadata(&path).is_ok_and(|m| m.len() > 1000),
                        "no {ext} for {viz:?}"
                    );
                }
            }
        }
    }
    // the other way round: along horsepower, lines at weight
    ch.along = "hp".into();
    ch.by = "wt".into();
    let code = lv::code(&f, Viz::AtLevels, &ch).unwrap_or_default();
    run(&mut e, &code.code);

    // the table saved as CSV is the card's table
    let (before, after) = lv::table_file(&f, "csv").unwrap_or_else(|| panic!("no CSV code"));
    let path = dir.join("odds.csv");
    let code = rcraft_catalog::model_shelf::with_path(&before, &after, &path.to_string_lossy());
    let text: String = run(&mut e, &code).into_iter().map(|(t, _)| t).collect();
    assert!(text.contains("Wrote "), "{text}");
    let written = String::from_utf8(std::fs::read(&path).unwrap_or_default()).unwrap_or_default();
    let rows = csv_rows(&written);
    assert_eq!(
        rows.first().map(|r| r.join("|")),
        Some("Predictor|OR|z|p|95% CI".to_string()),
        "{written}"
    );
    assert_eq!(rows[1..], table.rows[..], "{written}");
    if std::env::var_os("RCRAFT_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    } else {
        eprintln!("kept {}", dir.display());
    }
}
