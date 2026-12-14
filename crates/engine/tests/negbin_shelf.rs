//! P8.7o negative binomial step 3: the Visualizations shelf of a `MASS::glm.nb`
//! model. Its numbers are R's and its code runs, checked against a real R
//! (skipped with a note when none is found).

use std::time::{Duration, Instant};

use rcraft_engine::explain::LmFacts;
use rcraft_engine::logit_visuals::{Choices, Levels, Per};
use rcraft_engine::poisson_visuals as pv;
use rcraft_engine::visuals::{self, Viz};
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

fn facts(e: &mut Engine, code: &str) -> Option<LmFacts> {
    run(e, code)
        .into_iter()
        .find_map(|(_, t)| t.and_then(|t| t.model))
        .map(|f| *f)
}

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

#[allow(clippy::panic)]
/// Runs every tile's code under each way the controls may be set, saving
/// each picture as PNG and PDF; returns the text the table tile printed.
fn run_every_tile(e: &mut Engine, f: &LmFacts, dir: &std::path::Path) -> String {
    let ch = pv::choices(f);
    let mut settings = vec![ch.clone()];
    for per in [Per::Unit, Per::Step] {
        settings.push(Choices { per, ..ch.clone() });
    }
    for levels in [Levels::Quartiles, Levels::Typed] {
        settings.push(Choices {
            levels,
            ..ch.clone()
        });
    }
    let mut table_text = String::new();
    for (k, choices) in settings.iter().enumerate() {
        for viz in visuals::offered(f) {
            let code = pv::code(f, viz, choices).unwrap_or_else(|| panic!("no code for {viz:?}"));
            let text: String = run(e, &code.code).into_iter().map(|(t, _)| t).collect();
            if viz == Viz::RateTable {
                table_text = text.clone();
            }
            if let (Some(body), 0) = (code.body, k) {
                for ext in ["png", "pdf"] {
                    let path = dir.join(format!("{viz:?}.{ext}"));
                    let save =
                        rcraft_catalog::model_shelf::to_file(&body, &path.to_string_lossy(), ext)
                            .unwrap_or_default();
                    run(e, &save);
                    assert!(
                        std::fs::metadata(&path).is_ok_and(|m| m.len() > 1000),
                        "no {ext} for {viz:?}"
                    );
                }
            }
        }
    }
    table_text
}

#[test]
fn a_negative_binomial_models_visualizations_are_rs_numbers_and_their_code_runs() {
    let Some(mut e) = engine() else { return };
    run(
        &mut e,
        "set.seed(21); n <- 150; d <- data.frame(wt = rnorm(n, 3, 1), hp = rnorm(n, 140, 40)); \
         attr(d$wt, 'label') <- 'Weight (1,000 lb)'; attr(d$hp, 'label') <- 'Horsepower'; \
         d$carb <- rnbinom(n, mu = exp(0.1 + 0.25 * d$wt + 0.004 * d$hp), size = 2); \
         fit <- MASS::glm.nb(carb ~ wt + hp, data = d)",
    );
    let f = facts(&mut e, "summary(fit)").unwrap_or_else(|| panic!("no model numbers"));
    assert!(f.is_negbin(), "{f:?}");
    assert_eq!(visuals::offered(&f), Viz::POISSON.to_vec(), "{f:?}");
    assert!(pv::gate_notes(&f).is_empty(), "{:?}", pv::gate_notes(&f));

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
    let r = numbers(&mut e, "range(d$hp)");
    let (lo, hi) = f.range("hp").unwrap_or_default();
    assert!(close(lo, r[0]) && close(hi, r[1]));
    let q = numbers(&mut e, "quantile(d$hp, c(0.25, 0.5, 0.75))");
    assert_eq!(f.quartiles("hp").map(|q| q.to_vec()), Some(q));

    // the counts seen are dots: one for each row
    let y = numbers(&mut e, "fit$y");
    assert_eq!(f.obs_y.len(), y.len());
    assert!(f.obs_y.iter().zip(&y).all(|(a, b)| close(*a, *b)));

    // the rate ratios and their intervals are exp(coef) and exp(confint.default)
    let rr = numbers(&mut e, "exp(cbind(coef(fit), confint.default(fit)))");
    for (i, t) in f.terms.iter().enumerate() {
        let (r, lo, hi) = t.odds_ratio().unwrap_or((f64::NAN, f64::NAN, f64::NAN));
        assert!(close(r, rr.get(i).copied().unwrap_or(f64::NAN)), "{t:?}");
        assert!(
            close(lo, rr.get(i + 3).copied().unwrap_or(f64::NAN)),
            "{t:?}"
        );
        assert!(
            close(hi, rr.get(i + 6).copied().unwrap_or(f64::NAN)),
            "{t:?}"
        );
    }

    // an expected count and its interval, as predict() gives them
    let r = numbers(
        &mut e,
        "local({ new <- data.frame(wt = 3, hp = 150); \
         p <- predict(fit, new, type = 'link', se.fit = TRUE); z <- qnorm(0.975); \
         c(predict(fit, new, type = 'response'), exp(c(p$fit - z * p$se.fit, p$fit + z * p$se.fit))) })",
    );
    let c = pv::predict(&f, &[3.0, 150.0]).unwrap_or_else(|| panic!("no count"));
    assert!(
        close(c.mu, r[0]) && close(c.low, r[1]) && close(c.high, r[2]),
        "{c:?} {r:?}"
    );

    // the single-case range is qnbinom()'s with the model's theta
    for mu in [0.5, 2.652016, 10.0, 100.0, 1234.5] {
        let q = numbers(
            &mut e,
            &format!("c(qnbinom(0.025, size = fit$theta, mu = {mu}), qnbinom(0.975, size = fit$theta, mu = {mu}))"),
        );
        let ours = pv::single_case_of(&f, mu).unwrap_or((u64::MAX, u64::MAX));
        assert_eq!((ours.0 as f64, ours.1 as f64), (q[0], q[1]), "mu {mu}");
    }

    // every tile's code runs, its pictures are saved
    let dir = std::env::temp_dir().join(format!("rcraft-negbin-shelf-{}", std::process::id()));
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let text = run_every_tile(&mut e, &f, &dir);
    let table = pv::table(&f).unwrap_or_else(|| panic!("no table"));
    for row in &table.rows {
        for cell in row {
            assert!(text.contains(cell.as_str()), "{cell} in {text}");
        }
    }
    assert!(text.contains(&table.note), "{text}");
    // the note gives theta and its standard error as summary() does
    let th = numbers(&mut e, "c(summary(fit)$theta, summary(fit)$SE.theta)");
    assert!(
        table
            .note
            .contains(&format!("θ = {:.2} (SE = {:.2}).", th[0], th[1])),
        "{}",
        table.note
    );

    // what would it predict? prints R's expected count and single-case range
    let mut ch = pv::choices(&f);
    let at = pv::predict(&f, &ch.values).unwrap_or_else(|| panic!("no count"));
    let code = pv::code(&f, Viz::CountIf, &ch).unwrap_or_default();
    assert!(code.code.contains("qnbinom"), "{}", code.code);
    let shown: String = run(&mut e, &code.code)
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert!(shown.contains(&pv::count_text(at.mu)), "{shown}");
    let (lo, hi) = pv::single_case_of(&f, at.mu).unwrap_or_default();
    assert!(
        shown.contains(&lo.to_string()) && shown.contains(&hi.to_string()),
        "{shown}"
    );
    let said = pv::count_if_reading(&f, &ch.values)
        .map(|p| p.all())
        .unwrap_or_default();
    assert!(
        said.contains("negative binomial") && !said.contains("Poisson"),
        "{said}"
    );

    // the other way round: along horsepower, lines at weight
    ch.along = "hp".into();
    ch.by = "wt".into();
    let code = pv::code(&f, Viz::CountAtLevels, &ch).unwrap_or_default();
    run(&mut e, &code.code);

    // the manual page and UCLA's example are the negative binomial's
    assert_eq!(
        pv::read_more(&f).slug,
        "u-reading-a-negative-binomial-model"
    );
    assert!(pv::elsewhere(&f).url.contains("negative-binomial"));

    // the table saved as CSV is the card's table
    let (before, after) = pv::table_file(&f, "csv").unwrap_or_else(|| panic!("no CSV code"));
    let path = dir.join("rates.csv");
    let code = rcraft_catalog::model_shelf::with_path(&before, &after, &path.to_string_lossy());
    let text: String = run(&mut e, &code).into_iter().map(|(t, _)| t).collect();
    assert!(text.contains("Wrote "), "{text}");
    let written = String::from_utf8(std::fs::read(&path).unwrap_or_default()).unwrap_or_default();
    let rows = csv_rows(&written);
    assert_eq!(
        rows.first().map(|r| r.join("|")),
        Some("Predictor|RR|z|p|95% CI".to_string()),
        "{written}"
    );
    assert_eq!(rows[1..], table.rows[..], "{written}");
    if std::env::var_os("RCRAFT_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    } else {
        eprintln!("kept {}", dir.display());
    }
}

#[test]
fn a_negative_binomial_model_with_an_offset_is_drawn_as_rates_and_a_factor_is_gated() {
    let Some(mut e) = engine() else { return };
    run(
        &mut e,
        "set.seed(11); n <- 90; d <- data.frame(x = rnorm(n), z = runif(n), days = runif(n, 1, 9)); \
         d$grp <- factor(sample(c('a', 'b', 'c'), n, TRUE)); \
         d$y <- rnbinom(n, mu = exp(0.2 + 0.4 * d$x - 0.3 * d$z) * d$days, size = 1.5); \
         fit <- MASS::glm.nb(y ~ x + z + offset(log(days)), data = d); \
         fit3 <- MASS::glm.nb(y ~ x + grp, data = d)",
    );
    let dir = std::env::temp_dir().join(format!("rcraft-negbin-rate-{}", std::process::id()));
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let f = facts(&mut e, "summary(fit)").unwrap_or_else(|| panic!("no model numbers"));
    assert_eq!(f.offset, "log(days)");
    assert_eq!(visuals::offered(&f), Viz::POISSON.to_vec());
    // the dots are rates: each count over its own exposure
    let rates = numbers(&mut e, "fit$y / exp(fit$offset)");
    assert_eq!(f.obs_y.len(), rates.len());
    assert!(f.obs_y.iter().zip(&rates).all(|(a, b)| close(*a, *b)));
    let label = pv::count_label(&f);
    assert!(
        label.contains("rate") && !label.contains("number"),
        "{label}"
    );
    assert!(!pv::offset_note(&f).is_empty());
    // the expected count is for one unit of exposure (offset left out)
    let r = numbers(&mut e, "exp(sum(coef(fit) * c(1, 0.5, 0.25)))");
    let c = pv::predict(&f, &[0.5, 0.25]).unwrap_or_else(|| panic!("no rate"));
    assert!(close(c.mu, r[0]), "{c:?} {r:?}");
    let text = run_every_tile(&mut e, &f, &dir);
    let table = pv::table(&f).unwrap_or_else(|| panic!("no table"));
    assert!(text.contains(&table.note), "{text}");
    assert!(
        table.note.contains("compare rates") && table.note.contains('θ'),
        "{}",
        table.note
    );
    // every reading speaks of rates, never of numbers of cases
    let ch = pv::choices(&f);
    let readings = [
        pv::rate_reading(&f, &ch, 2).all(),
        pv::count_reading(&f, "x", 2).all(),
        pv::levels_reading(&f, &ch).all(),
    ];
    for r in &readings {
        assert!(
            r.contains("rate") && !r.contains("number of cases") && !r.contains("number of points"),
            "{r}"
        );
    }

    // a factor predictor: the tiles that need plain numbers are on hold, with
    // the reason said, and the rest run
    let f = facts(&mut e, "summary(fit3)").unwrap_or_else(|| panic!("no model numbers"));
    let tiles = visuals::offered(&f);
    assert!(
        tiles.contains(&Viz::RateRatio) && tiles.contains(&Viz::RateTable),
        "{tiles:?}"
    );
    assert!(!tiles.contains(&Viz::CountAtLevels));
    assert!(!pv::gate_notes(&f).is_empty(), "{tiles:?}");
    let _ = run_every_tile(&mut e, &f, &dir);

    // a weighted model gets no shelf, and says why
    run(
        &mut e,
        "d$w <- runif(90, 1, 2); fitw <- MASS::glm.nb(y ~ x, data = d, weights = w)",
    );
    let f = facts(&mut e, "summary(fitw)").unwrap_or_else(|| panic!("no model numbers"));
    assert!(visuals::offered(&f).is_empty());
    assert!(visuals::why_none(&f).contains("negative binomial"));
    if std::env::var_os("RCRAFT_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}
