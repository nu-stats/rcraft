//! P8.7o zero-inflated shelf: the Visualizations shelf of a `pscl::zeroinfl`
//! model. Its numbers are R's and its code runs, checked against a real R
//! with pscl (skipped with a note when none is found).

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

/// The count part's numbers from the two tables `code` printed.
fn facts(e: &mut Engine, code: &str) -> Option<LmFacts> {
    run(e, code)
        .into_iter()
        .filter_map(|(_, t)| t.and_then(|t| t.model))
        .map(|f| *f)
        .find(|f| f.is_zeroinfl())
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

/// Runs every tile's code under each way the controls may be set, saving
/// each picture as PNG and PDF; returns the text the table tile printed.
#[allow(clippy::panic)]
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

const DATA: &str = "suppressMessages(library(pscl)); set.seed(21); n <- 160; \
    d <- data.frame(x = rnorm(n, 3, 1), w = rnorm(n, 140, 40), days = runif(n, 1, 9)); \
    attr(d$x, 'label') <- 'Weight (1,000 lb)'; attr(d$w, 'label') <- 'Horsepower'; \
    zero <- rbinom(n, 1, plogis(-0.6 + 0.5 * (d$x - 3))); \
    d$y <- ifelse(zero == 1, 0, rnbinom(n, mu = exp(0.1 + 0.3 * d$x + 0.004 * d$w), size = 2)); \
    d$yr <- ifelse(zero == 1, 0, rnbinom(n, mu = exp(0.1 + 0.3 * d$x) * d$days, size = 2)); \
    fit <- zeroinfl(y ~ x + w | x, data = d, dist = 'negbin'); \
    fitp <- zeroinfl(y ~ x + w | x, data = d, dist = 'poisson')";

#[test]
#[allow(clippy::panic)]
fn a_zero_inflated_models_visualizations_are_rs_numbers_and_their_code_runs() {
    let Some(mut e) = engine() else { return };
    run(&mut e, DATA);
    let f = facts(&mut e, "summary(fit)").unwrap_or_else(|| panic!("no model numbers"));
    assert!(f.is_zinb(), "{f:?}");
    assert_eq!(visuals::offered(&f), Viz::POISSON.to_vec(), "{f:?}");
    assert!(pv::gate_notes(&f).is_empty(), "{:?}", pv::gate_notes(&f));

    // the zero part's terms and the joint covariance are R's
    let zero = numbers(&mut e, "coef(fit, 'zero')");
    assert_eq!(f.zero_terms.len(), zero.len());
    assert!(f
        .zero_terms
        .iter()
        .zip(&zero)
        .all(|(t, z)| close(t.estimate, *z)));
    let vc = numbers(
        &mut e,
        "local({ n <- c(paste0('count_', c('(Intercept)', 'x', 'w')), paste0('zero_', c('(Intercept)', 'x'))); vcov(fit)[n, n] })",
    );
    assert_eq!(vc.len(), 25);
    assert_eq!(f.jcov.len(), 5);
    for (j, (_, row)) in f.jcov.iter().enumerate() {
        for (i, v) in row.iter().enumerate() {
            assert!(close(*v, vc[j * 5 + i]), "{i} {j}");
        }
    }
    let r = numbers(&mut e, "range(d$w)");
    let (lo, hi) = f.range("w").unwrap_or_default();
    assert!(close(lo, r[0]) && close(hi, r[1]));
    let q = numbers(&mut e, "quantile(d$w, c(0.25, 0.5, 0.75))");
    assert_eq!(f.quartiles("w").map(|q| q.to_vec()), Some(q));
    let y = numbers(&mut e, "fit$y");
    assert!(f.obs_y.len() == y.len() && f.obs_y.iter().zip(&y).all(|(a, b)| close(*a, *b)));

    // the expected count is predict(type = "response"); its interval is the
    // delta method's, worked here by finite differences on the log mean
    let r = numbers(
        &mut e,
        "local({ \
         new <- data.frame(x = 3.2, w = 150); \
         b <- coef(fit); b <- b[names(b) != 'Log(theta)']; \
         V <- vcov(fit)[names(b), names(b)]; \
         ic <- grep('^count_', names(b)); iz <- grep('^zero_', names(b)); \
         xc <- c(1, 3.2, 150); xz <- c(1, 3.2); \
         lm <- function(p) sum(xc * p[ic]) - log1p(exp(sum(xz * p[iz]))); \
         g <- sapply(seq_along(b), function(i) { h <- 1e-6; up <- b; dn <- b; up[i] <- up[i] + h; dn[i] <- dn[i] - h; (lm(up) - lm(dn)) / (2 * h) }); \
         se <- sqrt(drop(t(g) %*% V %*% g)); z <- qnorm(0.975); \
         c(predict(fit, new, type = 'response'), exp(lm(b) + c(-1, 1) * z * se)) })",
    );
    let c = pv::predict(&f, &[3.2, 150.0]).unwrap_or_else(|| panic!("no count"));
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * (1.0 + b.abs());
    assert!(
        near(c.mu, r[0]) && near(c.low, r[1]) && near(c.high, r[2]),
        "{c:?} {r:?}"
    );

    // the single-case range mixes the always-zero cases with the counts
    for (x, w) in [(3.2, 150.0), (1.0, 90.0), (5.0, 200.0)] {
        let q = numbers(
            &mut e,
            &format!(
                "local({{ new <- data.frame(x = {x}, w = {w}); \
                 pi <- predict(fit, new, type = 'zero'); muc <- predict(fit, new, type = 'count'); \
                 q <- function(p) {{ k <- 0; while (pi + (1 - pi) * pnbinom(k, size = fit$theta, mu = muc) < p) k <- k + 1; k }}; \
                 c(q(0.025), q(0.975)) }})"
            ),
        );
        let c = pv::predict(&f, &[x, w]).unwrap_or_else(|| panic!("no count"));
        let ours = pv::single_case_at(&f, &c).unwrap_or((u64::MAX, u64::MAX));
        assert_eq!((ours.0 as f64, ours.1 as f64), (q[0], q[1]), "{x} {w}");
    }

    // every tile's code runs, its pictures are saved
    let dir = std::env::temp_dir().join(format!("rcraft-zeroinfl-shelf-{}", std::process::id()));
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let text = run_every_tile(&mut e, &f, &dir);
    let table = pv::table(&f).unwrap_or_else(|| panic!("no table"));
    assert_eq!(
        table.rows.first().map(|r| r[0].as_str()),
        Some("Count part (rate ratios)")
    );
    for row in &table.rows {
        for cell in row.iter().filter(|c| !c.is_empty()) {
            assert!(text.contains(cell.as_str()), "{cell} in {text}");
        }
    }
    assert!(text.contains(&table.note), "{text}");
    let th = numbers(
        &mut e,
        "c(summary(fit)$theta, summary(fit)$theta * summary(fit)$SE.logtheta)",
    );
    assert!(
        table
            .note
            .contains(&format!("θ = {:.2} (SE = {:.2}).", th[0], th[1])),
        "{}",
        table.note
    );
    // the rate ratios and odds ratios in the table are exp(coef)
    let rr = numbers(&mut e, "exp(coef(fit)[c('count_x', 'count_w', 'zero_x')])");
    assert!(
        text.contains(&pv::ratio_text(rr[0], pv::ratio_places(&f)))
            && text.contains(&pv::ratio_text(rr[2], 3))
            || text.contains(&pv::ratio_text(rr[2], 2)),
        "{text}"
    );

    // what would it predict? prints R's expected count and single-case range
    let ch = pv::choices(&f);
    let at = pv::predict(&f, &ch.values).unwrap_or_else(|| panic!("no count"));
    let code = pv::code(&f, Viz::CountIf, &ch).unwrap_or_default();
    assert!(code.code.contains("qnbinom"), "{}", code.code);
    let shown: String = run(&mut e, &code.code)
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert!(shown.contains(&pv::count_text(at.mu)), "{shown}");
    let (lo, hi) = pv::single_case_at(&f, &at).unwrap_or_default();
    assert!(
        shown.contains(&lo.to_string()) && shown.contains(&hi.to_string()),
        "{shown}"
    );
    let notes = pv::count_notes(&f, &ch.values);
    assert!(
        notes
            .iter()
            .any(|n| n.text.contains("zero-inflated negative binomial")),
        "{notes:?}"
    );

    // the manual page and UCLA's example are the zero-inflated model's
    assert_eq!(pv::read_more(&f).slug, "u-reading-a-zero-inflated-model");
    assert!(pv::elsewhere(&f).url.contains("zinb"));
    let read = pv::rate_reading(&f, &ch, 2);
    assert!(read.contains("count part"), "{read}");
    let ct = pv::count_reading(&f, "x", 2);
    assert!(
        ct.contains("always have zero") || ct.contains("can only have zero"),
        "{ct}"
    );
    if std::env::var_os("RCRAFT_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    } else {
        eprintln!("kept {}", dir.display());
    }
}

#[test]
#[allow(clippy::panic)]
fn a_zero_inflated_model_with_an_offset_is_rates_and_an_odd_zero_part_is_gated() {
    let Some(mut e) = engine() else { return };
    run(&mut e, DATA);
    run(
        &mut e,
        "fito <- zeroinfl(yr ~ x + offset(log(days)) | 1, data = d, dist = 'poisson'); \
         fitg <- zeroinfl(y ~ x | w, data = d, dist = 'poisson')",
    );
    let f = facts(&mut e, "summary(fito)").unwrap_or_else(|| panic!("no model numbers"));
    assert_eq!(f.offset, "log(days)");
    // one predictor: no second one to make lines at levels of
    assert_eq!(
        visuals::offered(&f),
        vec![Viz::RateRatio, Viz::Count, Viz::RateTable, Viz::CountIf]
    );
    let rates = numbers(&mut e, "fito$y / exp(fito$offset$count)");
    assert!(f.obs_y.len() == rates.len() && f.obs_y.iter().zip(&rates).all(|(a, b)| close(*a, *b)));
    let label = pv::count_label(&f);
    assert!(
        label.contains("rate") && !label.contains("number"),
        "{label}"
    );
    // the expected rate is for one unit of exposure: the offset left out
    let r = numbers(
        &mut e,
        "local({ xc <- c(1, 0.5); b <- coef(fito); pi <- plogis(coef(fito, 'zero')[1]); \
         (1 - pi) * exp(sum(b[1:2] * xc)) })",
    );
    let c = pv::predict(&f, &[0.5]).unwrap_or_else(|| panic!("no rate"));
    assert!(close(c.mu, r[0]), "{c:?} {r:?}");
    let dir = std::env::temp_dir().join(format!("rcraft-zeroinfl-rate-{}", std::process::id()));
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let _ = run_every_tile(&mut e, &f, &dir);
    let _ = std::fs::remove_dir_all(&dir);

    // a zero part with a predictor the count part lacks: only the tiles that
    // need no setting of both parts, and a line that says why
    let g = facts(&mut e, "summary(fitg)").unwrap_or_else(|| panic!("no model numbers"));
    assert_eq!(visuals::offered(&g), vec![Viz::RateRatio, Viz::RateTable]);
    assert!(!pv::gate_notes(&g).is_empty());
    assert!(pv::predict(&g, &[3.0]).is_none());

    // the zero part's own table has no figures
    let z = run(&mut e, "summary(fitg)")
        .into_iter()
        .filter_map(|(_, t)| t.and_then(|t| t.model))
        .map(|f| *f)
        .find(|f| f.is_zero_part())
        .unwrap_or_else(|| panic!("no zero part"));
    assert!(visuals::offered(&z).is_empty());
    assert!(visuals::why_none(&z).contains("count part"));
}
