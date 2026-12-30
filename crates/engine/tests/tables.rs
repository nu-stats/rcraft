//! Rich tables in Results (P2.3) against a real R (skipped with a note when
//! none is found): a command whose value is a data frame, matrix or table (or a
//! named list of them) gives a table with R's own printed text, so the text,
//! the log and the script are as they were; anything else prints as before.

use std::time::{Duration, Instant};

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

// a cold Word-package load takes over a minute on the Windows runner
fn settle(e: &mut Engine) {
    let limit = Instant::now() + Duration::from_secs(240);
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

/// What R prints for `expr`, as plain text.
fn printed(e: &mut Engine, expr: &str) -> String {
    let items = run(
        e,
        &format!("cat(paste0(utils::capture.output(print({expr})), \"\\n\"), sep = \"\")"),
    );
    items.into_iter().map(|(t, _)| t).collect()
}

#[test]
fn values_that_are_tables_come_as_tables_with_rs_own_text() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);

    // a data frame
    let items = run(&mut e, "head(mtcars[1:3], 3)");
    assert_eq!(items.len(), 1, "{items:?}");
    let (text, table) = &items[0];
    assert_eq!(*text, printed(&mut e, "head(mtcars[1:3], 3)"));
    let t = table.clone().unwrap_or_default();
    assert_eq!(t.columns, vec!["mpg", "cyl", "disp"]);
    assert_eq!(t.numeric, vec![true, true, true]);
    assert_eq!(t.rows.len(), 3);
    assert_eq!(t.rows[0].0, "Mazda RX4");
    assert_eq!(t.rows[0].1, vec!["21.0", "6", "160"], "R's own formatting");

    // a one-way table: one row per value
    let items = run(&mut e, "table(g = c('a', 'b', 'a', NA), useNA = 'ifany')");
    let t = items[0].1.clone().unwrap_or_default();
    assert_eq!(t.corner, "g");
    assert_eq!(t.columns, vec!["Count"]);
    let rows: Vec<(String, String)> = t
        .rows
        .iter()
        .map(|(n, c)| (n.clone(), c.join(",")))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("a".to_string(), "2".to_string()),
            ("b".to_string(), "1".to_string()),
            ("NA".to_string(), "1".to_string())
        ]
    );

    // a two-way table names both variables in the corner
    let items = run(&mut e, "with(mtcars, table(cyl, gear))");
    let t = items[0].1.clone().unwrap_or_default();
    assert_eq!(t.corner, "cyl \\ gear");
    assert_eq!(t.columns, vec!["3", "4", "5"]);
    assert_eq!(
        t.rows[0],
        ("4".to_string(), vec!["1".into(), "8".into(), "2".into()])
    );

    // a matrix without names is labelled as R labels it
    let items = run(&mut e, "matrix(c(1.5, 2, 3, 4), 2)");
    let t = items[0].1.clone().unwrap_or_default();
    assert_eq!(t.columns, vec!["[,1]", "[,2]"]);
    assert_eq!(t.rows[1].0, "[2,]");
    assert_eq!(t.rows[0].1, vec!["1.5", "3"]);

    // a named list of tables: one table each, all of R's text on the first
    let code = "list(first = matrix(1:4, 2), second = data.frame(x = c('u', 'v')))";
    let items = run(&mut e, code);
    assert_eq!(items.len(), 2, "{items:?}");
    assert_eq!(items[0].1.as_ref().map(|t| t.title.as_str()), Some("first"));
    assert_eq!(
        items[1].1.as_ref().map(|t| t.title.as_str()),
        Some("second")
    );
    assert_eq!(
        items[1].1.as_ref().map(|t| t.numeric.clone()),
        Some(vec![false])
    );
    let all: String = items.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(all, printed(&mut e, code));
}

#[test]
fn other_values_and_large_tables_print_as_before() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    for code in [
        "1:5",
        "summary(c(1, 2, 3))",
        "list(1, 2)",
        "list(a = 1:3)",
        "array(1:8, c(2, 2, 2))",
        "data.frame(x = 1:600)",
        "invisible(mtcars)",
        "x <- mtcars",
        "print(head(mtcars, 2))",
    ] {
        let items = run(&mut e, code);
        assert!(
            items.iter().all(|(_, t)| t.is_none()),
            "{code} should not be a table: {items:?}"
        );
    }
    // turned off, a data frame prints as text
    let items = run(&mut e, "options(rcraft.tables = FALSE); head(mtcars, 2)");
    assert!(items.iter().all(|(_, t)| t.is_none()), "{items:?}");
    assert!(items.iter().any(|(t, _)| t.contains("Mazda RX4")));
    let items = run(&mut e, "options(rcraft.tables = TRUE); head(mtcars, 2)");
    assert!(items.iter().any(|(_, t)| t.is_some()), "{items:?}");
    // inside capture.output, nothing is taken away from what it captures
    let items = run(
        &mut e,
        "x <- capture.output(head(mtcars, 2)); cat(length(x), '\\n')",
    );
    assert!(items.iter().any(|(t, _)| t.trim() == "3"), "{items:?}");
}

#[test]
fn the_log_keeps_rs_text_for_a_table() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let items = run(&mut e, "head(mtcars[1:2], 2)");
    assert!(items[0].1.is_some());
    assert!(
        e.log_text().contains("Mazda RX4 Wag  21   6"),
        "{}",
        e.log_text()
    );
}

#[test]
fn the_table_inside_a_models_summary_comes_as_a_grid() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);

    // summary(lm): the coefficients as R printed them, stars and all, with
    // the Call and Residuals above and R² below
    let code = "d <- mtcars; d$z <- d$wt * 2; summary(lm(mpg ~ wt + z + factor(cyl), d))";
    let items = run(&mut e, code);
    assert_eq!(items.len(), 1, "{items:?}");
    let (text, table) = &items[0];
    assert_eq!(
        *text,
        printed(&mut e, "summary(lm(mpg ~ wt + z + factor(cyl), d))")
    );
    let t = table.clone().unwrap_or_default();
    assert_eq!(
        t.columns,
        vec!["Estimate", "Std. Error", "t value", "Pr(>|t|)", ""]
    );
    assert_eq!(t.numeric, vec![true, true, true, true, false]);
    assert_eq!(t.rows[0].0, "(Intercept)");
    assert_eq!(t.rows[0].1[3], "< 2e-16");
    assert_eq!(t.rows[0].1[4], "***");
    // the coefficient left out is a row of NAs, as R prints it
    assert_eq!(
        t.rows[2],
        (
            "z".to_string(),
            vec!["NA".into(); 4]
                .into_iter()
                .chain([String::new()])
                .collect()
        )
    );
    assert!(t.above.contains("Residuals:") && t.above.trim_end().ends_with("singularities)"));
    assert!(t.below.contains("Signif. codes") && t.below.contains("R-squared"));

    // summary(glm) and anova
    let items = run(&mut e, "summary(glm(am ~ wt, binomial, mtcars))");
    let t = items[0].1.clone().unwrap_or_default();
    assert_eq!(t.columns[3], "Pr(>|z|)");
    assert!(t.below.contains("AIC"));
    let items = run(&mut e, "anova(lm(mpg ~ wt + hp, mtcars))");
    let t = items[0].1.clone().unwrap_or_default();
    assert_eq!(t.rows[2].0, "Residuals");
    assert_eq!(t.rows[2].1[3], "", "R leaves the residuals' F blank");
    assert!(t.above.contains("Response: mpg"));

    // a console too narrow for the table on one line: text, as before
    let items = run(
        &mut e,
        "local({ old <- options(width = 30); on.exit(options(old)); print(summary(lm(mpg ~ wt, mtcars))) })",
    );
    assert!(items.iter().all(|(_, t)| t.is_none()), "{items:?}");
    let items = run(&mut e, "options(width = 30); summary(lm(mpg ~ wt, mtcars))");
    assert!(items.iter().all(|(_, t)| t.is_none()), "{items:?}");
    let items = run(&mut e, "options(width = 80); summary(lm(mpg ~ 0, mtcars))");
    assert!(items.iter().all(|(_, t)| t.is_none()), "{items:?}");
}

#[test]
fn a_linear_models_summary_brings_its_numbers_for_the_cards() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    // P8.7.1: the numbers R holds, labels from the data frame the call names
    run(
        &mut e,
        "cars <- mtcars; attr(cars$wt, 'label') <- 'Weight (1,000 lb)'; \
         fit <- lm(mpg ~ wt + hp + drat, data = cars)",
    );
    let items = run(&mut e, "summary(fit)");
    let t = items[0].1.clone().unwrap_or_default();
    let f = t.model.as_deref().cloned().unwrap_or_default();
    assert_eq!(f.formula, "mpg ~ wt + hp + drat");
    assert_eq!(f.data, "cars");
    assert_eq!(f.n, Some(32.0));
    assert_eq!((f.df_model, f.df_resid), (Some(3.0), Some(28.0)));
    let close = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-6);
    assert!(close(f.r2, 0.836879), "{f:?}");
    assert!(close(f.t_crit, 2.048407), "{f:?}");
    // the data's rows, the outcome's range, and the misses for the cards
    assert_eq!(f.rows, Some(32.0));
    assert_eq!((f.y_min, f.y_max), (Some(10.4), Some(33.9)));
    assert!(close(f.resid_q1, -1.837433), "{f:?}");
    assert!(close(f.resid_q3, 0.968137), "{f:?}");
    assert!(close(f.biggest, 5.707833), "{f:?}");
    assert_eq!(f.biggest_row, "Toyota Corolla");
    let wt = f.term("wt").cloned().unwrap_or_default();
    assert_eq!(wt.label, "Weight (1,000 lb)");
    assert!((wt.estimate - -3.227954).abs() < 1e-6);
    assert!((wt.p - 0.000364296).abs() < 1e-9);
    assert!((wt.low - -4.859302).abs() < 1e-6, "confint(fit)");
    // the standardized slope matches lm() on scale()d variables
    assert!(close(wt.beta, -0.524049), "{wt:?}");
    assert!(f.term("drat").is_some_and(|d| d.is_null()));
    assert!(f.term("(Intercept)").is_some_and(|i| i.beta.is_none()));

    // print(summary(m)), as the Linear model dialog writes it, the same
    let items = run(&mut e, "print(summary(fit))");
    assert_eq!(items.len(), 1, "{items:?}");
    assert!(items[0].1.as_ref().is_some_and(|t| t.model.is_some()));
    assert_eq!(items[0].0, printed(&mut e, "summary(fit)"));
    // other print()s, and a quasi-Poisson glm's summary, print as before (a
    // logistic or Poisson one has its links, P8.7o: tests/logit.rs, poisson.rs)
    let items = run(
        &mut e,
        "print(summary(glm(carb ~ wt, quasipoisson, mtcars)))",
    );
    assert!(items.iter().all(|(_, t)| t.is_none()), "{items:?}");
    let items = run(&mut e, "summary(glm(carb ~ wt, quasipoisson, mtcars))");
    assert!(items[0].1.as_ref().is_some_and(|t| t.model.is_none()));
    // a factor's levels and a weighted model: no standardized slopes
    let items = run(
        &mut e,
        "summary(lm(mpg ~ factor(cyl) + wt, mtcars, weights = carb))",
    );
    let f = items[0]
        .1
        .clone()
        .unwrap_or_default()
        .model
        .unwrap_or_default();
    assert!(f.terms.iter().all(|t| t.beta.is_none()), "{f:?}");
    assert_eq!(f.data, "mtcars");
    // a data argument that is an expression is never run again
    let items = run(
        &mut e,
        "summary(lm(mpg ~ wt, data = subset(mtcars, cyl > 4)))",
    );
    let f = items[0]
        .1
        .clone()
        .unwrap_or_default()
        .model
        .unwrap_or_default();
    assert_eq!(f.data, "");
    assert_eq!(f.n, Some(21.0));
}

/// The model numbers R sent with the first table `code` printed.
fn facts(e: &mut Engine, code: &str) -> rcraft_engine::explain::LmFacts {
    let items = run(e, code);
    items
        .into_iter()
        .find_map(|(_, t)| t.and_then(|t| t.model))
        .map(|f| *f)
        .unwrap_or_default()
}

#[test]
fn a_linear_models_checks_come_with_its_summary_and_their_steps_run() {
    use rcraft_catalog::model_checks::{self, Fit};
    use rcraft_engine::checks::{CheckKind, CheckStatus};
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    // P8.7.2: the owner's numbers for lm(mpg ~ wt + hp + drat) on mtcars
    run(&mut e, "fit <- lm(mpg ~ wt + hp + drat, data = mtcars)");
    let f = facts(&mut e, "summary(fit)");
    assert_eq!(f.object, "fit");
    assert_eq!(f.call, "lm(formula = mpg ~ wt + hp + drat, data = mtcars)");
    let check = |k| {
        f.check(k)
            .cloned()
            .unwrap_or_else(|| panic!("no {k:?} check: {f:?}"))
    };
    let near = |a: Option<f64>, b: f64, tol: f64| a.is_some_and(|a| (a - b).abs() < tol);
    let spread = check(CheckKind::Spread);
    assert_eq!(spread.status, CheckStatus::Fine);
    assert!(
        near(spread.p, 0.659686, 1e-6),
        "lmtest::bptest's p: {spread:?}"
    );
    let normal = check(CheckKind::Normal);
    assert_eq!(normal.status, CheckStatus::Look);
    assert!(
        near(normal.p, 0.017442, 1e-6),
        "shapiro.test's p: {normal:?}"
    );
    let form = check(CheckKind::Form);
    assert_eq!(form.status, CheckStatus::Look);
    assert!(
        near(form.p, 0.0150216, 1e-6),
        "lmtest::resettest's p: {form:?}"
    );
    assert_eq!((form.df1, form.df2), (Some(2.0), Some(26.0)));
    let tangle = check(CheckKind::Tangle);
    assert_eq!(
        (tangle.status, tangle.word.as_str()),
        (CheckStatus::Fine, "wt")
    );
    assert!(
        near(Some(tangle.number), 2.869445, 1e-6),
        "car::vif's: {tangle:?}"
    );
    let pull = check(CheckKind::Pull);
    assert_eq!(pull.status, CheckStatus::Look);
    assert!(near(Some(pull.number), 0.349147, 1e-6), "{pull:?}");
    let mut rows: Vec<&str> = f.cases.iter().map(|c| c.row.as_str()).collect();
    rows.sort_unstable();
    assert_eq!(
        rows,
        [
            "Chrysler Imperial",
            "Lotus Europa",
            "Maserati Bora",
            "Toyota Corolla"
        ]
    );
    // what the cards draw, from the same fit: every row, the normal Q-Q
    // points and line, the smooth, and the residuals' shape (R 4.4.3)
    assert_eq!((f.points.len(), f.qq.len()), (32, 32));
    let chrysler = f.cases.iter().find(|c| c.row == "Chrysler Imperial");
    assert_eq!(chrysler.and_then(|c| c.index), Some(17), "{:?}", f.cases);
    assert!(
        f.qq_line
            .is_some_and(|(a, b)| (a + 0.185603).abs() < 1e-4 && (b - 0.860860).abs() < 1e-4),
        "qqline's: {:?}",
        f.qq_line
    );
    let shape = f.shape.clone().unwrap_or_else(|| panic!("no shape: {f:?}"));
    assert!((shape.skew - 0.895872).abs() < 1e-4, "{shape:?}");
    assert!(
        shape
            .spread_ratio
            .is_some_and(|r| (r - 1.559145).abs() < 1e-4),
        "{shape:?}"
    );
    assert!(
        f.smooth
            .first()
            .is_some_and(|p| (p[1] - 0.876408).abs() < 1e-4),
        "lowess's: {:?}",
        f.smooth
    );
    use rcraft_engine::checks;
    assert_eq!(checks::why(&f, CheckKind::Normal), "a long upper tail");
    assert_eq!(
        checks::why(&f, CheckKind::Form),
        "a U-shaped curve the line misses"
    );
    assert_eq!(checks::why(&f, CheckKind::Pull), "4 cases pull hard");
    assert_eq!(
        checks::why(&f, CheckKind::Spread),
        "not flagged: no clear funnel"
    );
    let qq = checks::card(&f, CheckKind::Normal, 2).and_then(|c| c.picture);
    assert!(qq.is_some_and(|p| p.points.len() == 32 && p.line.is_some()));
    let cooks = checks::card(&f, CheckKind::Pull, 2).and_then(|c| c.picture);
    assert_eq!(cooks.map(|p| p.marked.len()), Some(4));

    // summary(lm(...)) typed: the call, all plain, is run again
    let f2 = facts(&mut e, "summary(lm(mpg ~ wt + hp + drat, mtcars))");
    assert_eq!(f2.object, "");
    assert_eq!(f2.checks, f.checks);
    // a data argument that is an expression is never run again: no checks
    let f3 = facts(
        &mut e,
        "summary(lm(mpg ~ wt, data = subset(mtcars, cyl > 4)))",
    );
    assert!(f3.checks.is_empty() && f3.call.is_empty(), "{f3:?}");
    // a weighted model: no checks
    let f4 = facts(&mut e, "summary(lm(mpg ~ wt, mtcars, weights = carb))");
    assert!(f4.checks.is_empty(), "{f4:?}");
    // a square beside its variable: the tangle comes from the design
    let f5 = facts(&mut e, "summary(lm(mpg ~ wt + I(wt^2) + hp, mtcars))");
    assert_eq!(
        f5.check(CheckKind::Tangle).map(|c| c.status),
        Some(CheckStatus::Design)
    );

    // the steps run in R as written
    let fit = Fit {
        object: "fit",
        call: &f.call,
        data: "mtcars",
    };
    let hc3 = model_checks::robust_hc3(fit).unwrap_or_default();
    let text: String = run(&mut e, &hc3).into_iter().map(|(t, _)| t).collect();
    assert!(text.contains("HC3 robust standard errors"), "{text}");
    let has_sandwich = run(&mut e, "cat(requireNamespace('sandwich', quietly = TRUE))");
    if has_sandwich.first().is_some_and(|(t, _)| t == "TRUE") {
        // the same numbers as sandwich's
        let same = hc3.replace(
            "stats::printCoefmat(out)",
            "cat(isTRUE(all.equal(unname(out[, 2]), unname(sqrt(diag(sandwich::vcovHC(fit, type = \"HC3\")))))))",
        );
        let text: String = run(&mut e, &same).into_iter().map(|(t, _)| t).collect();
        assert!(text.ends_with("TRUE"), "{text}");
    }
    let rows: Vec<&str> = f.cases.iter().map(|c| c.row.as_str()).collect();
    let refit = model_checks::refit_without(fit, &rows).unwrap_or_default();
    let text: String = run(&mut e, &refit).into_iter().map(|(t, _)| t).collect();
    assert!(text.contains("Without the 4"), "{text}");
    let (show, name) = model_checks::show_rows(fit, &rows).unwrap_or_default();
    run(&mut e, &show);
    let text: String = run(&mut e, &format!("cat(nrow({name}))"))
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert_eq!(text, "4");
    for code in [
        model_checks::bootstrap(fit),
        model_checks::add_squares(fit, &["wt", "hp", "drat"]),
        model_checks::correlations(fit),
    ] {
        let code = code.unwrap_or_default();
        assert!(!code.is_empty());
        run(&mut e, &code);
    }
}

#[test]
fn the_visualizations_shelf_is_drawn_from_rs_numbers_and_its_code_runs() {
    use rcraft_engine::visuals::{self, Viz};
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    // P8.7.3: lm(mpg ~ wt + hp + drat) on mtcars, the owner's pictures
    // (the data frame is looked for in the workspace, where RCraft puts a loaded one)
    run(&mut e, "mtcars <- datasets::mtcars");
    run(&mut e, "fit <- lm(mpg ~ wt + hp + drat, data = mtcars)");
    let f = facts(&mut e, "summary(fit)");
    assert_eq!(visuals::offered(&f), Viz::ALL.to_vec(), "{f:?}");
    assert_eq!(f.cov.len(), 4, "the covariance matrix");
    assert_eq!(f.range("wt"), Some((1.513, 5.424)));
    assert_eq!(f.range("hp"), Some((52.0, 335.0)));
    // the prediction at 3,000 lb, 150 hp, axle ratio 3.6, as predict() gives it
    let p = visuals::predict(&f, &[3.0, 150.0, 3.6]).unwrap_or_else(|| panic!("no prediction"));
    let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
    assert!(near(p.fit, 20.69069), "{p:?}");
    assert!(
        near(p.average.0, 19.68625) && near(p.average.1, 21.69513),
        "{p:?}"
    );
    assert!(near(p.one.0, 15.34889) && near(p.one.1, 26.03248), "{p:?}");
    let mut r = |expr: &str| -> String { printed(&mut e, expr) };
    let from_r =
        r("predict(fit, data.frame(wt = 3, hp = 150, drat = 3.6), interval = 'prediction')");
    assert!(
        from_r.contains("15.34889") && from_r.contains("26.03248"),
        "{from_r}"
    );
    // the standardized slopes and their intervals are the ones the plot draws
    let std = visuals::coef_rows(&f, true);
    let from_r = r(
        "round(coef(lm(scale(mpg) ~ scale(wt) + scale(hp) + scale(drat), data = mtcars))[-1], 4)",
    );
    assert!(
        from_r.contains("-0.5240") || from_r.contains("-0.524"),
        "{from_r}"
    );
    assert!(std
        .iter()
        .any(|row| row.name == "wt" && (row.est + 0.524049).abs() < 1e-5));

    // every tile's code runs in R
    let table = visuals::apa(&f).unwrap_or_else(|| panic!("no table"));
    let dir = std::env::temp_dir().join(format!("rcraft-shelf-{}", std::process::id()));
    assert!(std::fs::create_dir_all(&dir).is_ok());
    for viz in Viz::ALL {
        let c = visuals::code(&f, viz, true, "wt", &[3.0, 150.0, 3.6])
            .unwrap_or_else(|| panic!("no code for {viz:?}"));
        let text: String = run(&mut e, &c.code).into_iter().map(|(t, _)| t).collect();
        if viz == Viz::Table {
            // R writes the table the way the window shows it
            for row in &table.rows {
                assert!(text.contains(&row[1]) && text.contains(&row[3]), "{text}");
            }
            assert!(text.contains(&table.note), "{text}");
        }
        if viz == Viz::WhatIf {
            assert!(
                text.contains("15.34889") && text.contains("19.68625"),
                "{text}"
            );
        }
        // a plot saves to a PNG and a PDF, and the device is closed again
        if let Some(body) = c.body {
            for ext in ["png", "pdf"] {
                let path = dir.join(format!("{viz:?}.{ext}"));
                let code =
                    rcraft_catalog::model_shelf::to_file(&body, &path.to_string_lossy(), ext)
                        .unwrap_or_default();
                run(&mut e, &code);
                assert!(
                    std::fs::metadata(&path).is_ok_and(|m| m.len() > 1000),
                    "{viz:?} {ext}"
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    // a model with a factor: the plot of its own units, no table, no prediction
    let f2 = facts(&mut e, "summary(lm(mpg ~ wt + factor(cyl), mtcars))");
    let tiles = visuals::offered(&f2);
    assert!(
        tiles.contains(&Viz::Coef) && !tiles.contains(&Viz::Table),
        "{tiles:?}"
    );
    assert!(!tiles.contains(&Viz::WhatIf), "{tiles:?}");
}

/// The CSV's cells: a small reader for what R's `write.csv` writes (every text
/// field in double quotes, a quote inside doubled).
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
fn the_table_for_a_paper_saves_as_csv_and_as_word() {
    use rcraft_engine::explain::p_value;
    use rcraft_engine::visuals;
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    // P8.7.3b: the owner's model (keep drat), and one with a very small p
    run(&mut e, "mtcars <- datasets::mtcars");
    let dir = std::env::temp_dir().join(format!("rcraft-apa-{}", std::process::id()));
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let word_ready = ["flextable", "officer"].iter().all(|p| {
        let items = run(
            &mut e,
            &format!("cat(requireNamespace('{p}', quietly = TRUE))"),
        );
        items.first().is_some_and(|(t, _)| t == "TRUE")
    });
    for (i, model) in [
        "lm(mpg ~ wt + hp + drat, data = mtcars)",
        "lm(mpg ~ wt + hp, data = mtcars)",
    ]
    .iter()
    .enumerate()
    {
        run(&mut e, &format!("fit <- {model}"));
        let f = facts(&mut e, "summary(fit)");
        let table = visuals::apa(&f).unwrap_or_else(|| panic!("no table"));

        // the CSV is the card's table, with the exact p as the cards write it
        let (before, after) =
            visuals::table_file(&f, "csv").unwrap_or_else(|| panic!("no CSV code"));
        let path = dir.join(format!("t{i}.csv"));
        let code = rcraft_catalog::model_shelf::with_path(&before, &after, &path.to_string_lossy());
        let text: String = run(&mut e, &code).into_iter().map(|(t, _)| t).collect();
        assert!(text.contains("Wrote "), "{text}");
        let written = std::fs::read(&path).unwrap_or_default();
        let written = String::from_utf8(written).unwrap_or_default();
        let rows = csv_rows(&written);
        assert_eq!(
            rows.first().map(|r| r.join("|")),
            Some("Predictor|b|SE|β|p".to_string()),
            "{written}"
        );
        assert_eq!(rows.len(), table.rows.len() + 1, "{written}");
        for (row, (card, term)) in rows[1..].iter().zip(table.rows.iter().zip(f.slopes())) {
            assert_eq!(row[..4], card[..], "{written}");
            assert_eq!(row[4], p_value(term.p), "{written}");
            assert!(!row[4].contains('e'), "{written}");
        }
        if i == 0 {
            // the owner's example: wt's p is a plain decimal
            let wt = f.slopes().find(|t| t.name == "wt").map(|t| p_value(t.p));
            assert!(wt.is_some_and(|p| p.starts_with("0.000")), "{written}");
        } else {
            assert!(written.contains("\"< .00001\""), "{written}");
        }

        // the Word file is written, is not empty, and holds the card's table
        let (before, after) =
            visuals::table_file(&f, "docx").unwrap_or_else(|| panic!("no Word code"));
        let path = dir.join(format!("t{i}.docx"));
        let docx = rcraft_catalog::model_shelf::with_path(&before, &after, &path.to_string_lossy());
        if word_ready {
            run(&mut e, &docx);
            assert!(
                std::fs::metadata(&path).is_ok_and(|m| m.len() > 1000),
                "no Word file"
            );
            let p = path.to_string_lossy().replace('\\', "/");
            let check = run(
                &mut e,
                &format!(
                    "local({{ s <- officer::docx_summary(officer::read_docx('{p}')); \
                     x <- s$text[!is.na(s$text)]; cat(paste(x, collapse = '\\n')) }})"
                ),
            );
            let words: String = check.into_iter().map(|(t, _)| t).collect();
            assert!(
                words.contains("Table 1") && words.contains(&table.note),
                "{words}"
            );
            for row in &table.rows {
                for cell in row {
                    assert!(words.contains(cell.as_str()), "{cell} in {words}");
                }
            }
        } else {
            eprintln!("skipped the Word file: flextable and officer are not installed");
        }
        if i == 0 {
            // without the packages the code stops with a plain message, not a crash
            let missing = docx.replace(
                "c(\"flextable\", \"officer\")",
                "c(\"notAnInstalledPackage\")",
            );
            let text: String = run(
                &mut e,
                &format!(
                    "tryCatch({missing}, error = function(e) cat('CAUGHT:', conditionMessage(e)))"
                ),
            )
            .into_iter()
            .map(|(t, _)| t)
            .collect();
            assert!(
                text.contains("CAUGHT: Saving as Word needs the R package notAnInstalledPackage, which is not installed")
                    && text.contains("install.packages(\"notAnInstalledPackage\")"),
                "{text}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hypothesis_test_comes_as_a_one_row_table_with_rs_own_text() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);

    // Welch's t test: the statistic, df, p-value, both means and the interval
    let code = "t.test(mpg ~ am, data = mtcars)";
    let items = run(&mut e, code);
    assert_eq!(items.len(), 1, "{items:?}");
    let (text, table) = &items[0];
    assert_eq!(*text, printed(&mut e, code));
    let t = table.clone().unwrap_or_default();
    assert_eq!(t.title, "Welch Two Sample t-test");
    assert_eq!(
        t.columns,
        vec![
            "t",
            "df",
            "p-value",
            "mean in group 0",
            "mean in group 1",
            "95% CI"
        ]
    );
    assert_eq!(t.rows.len(), 1, "{t:?}");
    let cells = t.rows.first().map(|r| r.1.clone()).unwrap_or_default();
    assert_eq!(
        cells,
        vec![
            "-3.767",
            "18.33",
            "0.00137",
            "17.15",
            "24.39",
            "-11.28 to -3.21"
        ]
    );
    assert!(t.above.starts_with("data:  mpg by am"), "{}", t.above);
    assert!(
        t.below.starts_with("alternative hypothesis:"),
        "{}",
        t.below
    );
    // the log keeps what R printed
    assert!(e.log_text().contains("Welch Two Sample t-test"));

    // a tiny p-value keeps R's "<" form, and a test with no estimate has no such columns
    let items = run(&mut e, "shapiro.test(mtcars$mpg)");
    let t = items.first().and_then(|i| i.1.clone()).unwrap_or_default();
    assert_eq!(t.columns, vec!["W", "p-value"], "{items:?}");
    let items = run(&mut e, "t.test(mtcars$mpg[1:16], mtcars$mpg[17:32] + 100)");
    let t = items.first().and_then(|i| i.1.clone()).unwrap_or_default();
    let p = t
        .rows
        .first()
        .and_then(|r| r.1.get(2).cloned())
        .unwrap_or_default();
    assert!(p.starts_with('<'), "{p}");

    // a chi-squared test (R warns about small counts; the table is still made)
    let items = run(&mut e, "chisq.test(table(mtcars$cyl, mtcars$am))");
    let t = items.first().and_then(|i| i.1.clone()).unwrap_or_default();
    assert_eq!(t.columns, vec!["chi-squared", "df", "p-value"], "{items:?}");
    assert_eq!(t.title, "Pearson's Chi-squared test");

    // an assignment shows nothing, and turned off the test prints as text
    let items = run(&mut e, "r <- t.test(mpg ~ am, data = mtcars)");
    assert!(items.iter().all(|(_, t)| t.is_none()), "{items:?}");
    let items = run(
        &mut e,
        "options(rcraft.tables = FALSE); t.test(mpg ~ am, data = mtcars)",
    );
    assert!(items.iter().all(|(_, t)| t.is_none()), "{items:?}");
    assert!(items.iter().any(|(t, _)| t.contains("Welch")));
    let _ = run(&mut e, "options(rcraft.tables = TRUE)");
}

/// What R says `code` gives, as the text `cat` writes.
fn r_says(e: &mut Engine, code: &str) -> String {
    run(e, &format!("cat({code})"))
        .into_iter()
        .map(|(t, _)| t)
        .collect::<String>()
        .trim()
        .to_string()
}

#[test]
fn the_tests_the_catalog_runs_are_tables_with_the_numbers_r_gives() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    // (the test as the dialogs write it, whether it has a statistic, the columns it starts with)
    let tests: [(&str, bool, &[&str]); 11] = [
        (
            "stats::t.test(mtcars$mpg, mu = 20)",
            true,
            &["t", "df", "p-value", "mean of x", "95% CI"],
        ),
        (
            "stats::wilcox.test(mpg ~ am, data = mtcars, exact = FALSE)",
            true,
            &["W", "p-value"],
        ),
        (
            "stats::prop.test(15, 40)",
            true,
            &["chi-squared", "df", "p-value", "proportion", "95% CI"],
        ),
        (
            "stats::fisher.test(table(mtcars$am, mtcars$vs))",
            false,
            &["p-value", "odds ratio", "95% CI"],
        ),
        (
            "stats::cor.test(mtcars$mpg, mtcars$wt)",
            true,
            &["t", "df", "p-value", "correlation", "95% CI"],
        ),
        (
            "stats::var.test(mpg ~ am, data = mtcars)",
            true,
            &[
                "F",
                "df (numerator)",
                "df (denominator)",
                "p-value",
                "ratio of variances",
            ],
        ),
        (
            "stats::kruskal.test(mpg ~ cyl, data = mtcars)",
            true,
            &["Kruskal-Wallis chi-squared", "df", "p-value"],
        ),
        (
            "stats::binom.test(7, 20)",
            true,
            &[
                "number of successes",
                "number of trials",
                "p-value",
                "probability of success",
            ],
        ),
        (
            "stats::bartlett.test(mpg ~ cyl, data = mtcars)",
            true,
            &["Bartlett's K-squared", "df", "p-value"],
        ),
        (
            "stats::Box.test(lh, lag = 5)",
            true,
            &["chi-squared", "df", "p-value"],
        ),
        (
            "stats::t.test(sleep$extra[1:10], sleep$extra[11:20], paired = TRUE)",
            true,
            &["t", "df", "p-value"],
        ),
    ];
    for (code, has_statistic, columns) in tests {
        let items = run(&mut e, code);
        let t = items
            .first()
            .and_then(|i| i.1.clone())
            .unwrap_or_else(|| panic!("{code} should be a table: {items:?}"));
        assert!(
            t.columns
                .iter()
                .map(String::as_str)
                .take(columns.len())
                .eq(columns.iter().copied()),
            "{code}: {:?}",
            t.columns
        );
        assert_eq!(t.rows.len(), 1, "{code}");
        assert!(!t.title.is_empty(), "{code}");
        let cells = t.rows.first().map(|r| r.1.clone()).unwrap_or_default();
        assert_eq!(cells.len(), t.columns.len(), "{code}");
        // R's own text is what the log and "R's printout" keep
        assert_eq!(items[0].0, printed(&mut e, code), "{code}");
        // the p-value and the statistic are R's, to the digits the table shows
        let p_at = t
            .columns
            .iter()
            .position(|c| c == "p-value")
            .unwrap_or(usize::MAX);
        let p_cell = cells.get(p_at).cloned().unwrap_or_default();
        assert_eq!(
            p_cell,
            r_says(
                &mut e,
                &format!("format.pval(({code})$p.value, digits = 3)")
            ),
            "{code}"
        );
        if has_statistic {
            assert_eq!(
                cells.first().cloned().unwrap_or_default(),
                r_says(
                    &mut e,
                    &format!("format(signif(unname(({code})$statistic[[1]]), 4))")
                ),
                "{code}"
            );
        }
    }
}

/// P8.7r: each table says what it is, so Results gives it a title.
#[test]
fn each_table_says_what_it_is() {
    let Some(mut e) = engine() else { return };
    let kind = |e: &mut Engine, code: &str| -> String {
        let items = run(e, code);
        let table = items.into_iter().find_map(|(_, t)| t);
        assert!(table.is_some(), "{code} gave no table");
        table.map(|t| t.kind).unwrap_or_default()
    };
    assert_eq!(kind(&mut e, "t.test(mpg ~ am, data = mtcars)"), "test");
    assert_eq!(kind(&mut e, "table(mtcars$cyl)"), "freq");
    assert_eq!(kind(&mut e, "table(mtcars$cyl, mtcars$gear)"), "cross");
    assert_eq!(kind(&mut e, "summary(mtcars[, 1:3])"), "summary");
    assert_eq!(kind(&mut e, "cor(mtcars[, 1:3])"), "cor");
    assert_eq!(kind(&mut e, "matrix(1:4, 2)"), "matrix");
    assert_eq!(kind(&mut e, "head(mtcars, 3)"), "frame");
    assert_eq!(kind(&mut e, "anova(lm(mpg ~ wt, data = mtcars))"), "anova");
    assert_eq!(
        kind(
            &mut e,
            "AIC(lm(mpg ~ wt, data = mtcars), lm(mpg ~ hp, data = mtcars))"
        ),
        "fit"
    );
    assert_eq!(
        kind(&mut e, "summary(aov(mpg ~ factor(cyl), data = mtcars))"),
        "anova"
    );
    assert_eq!(
        kind(&mut e, "summary(lm(mpg ~ wt, data = mtcars))"),
        "model"
    );
    // a matrix with ones down its diagonal that is not symmetric is no correlation
    assert_eq!(
        kind(
            &mut e,
            "m <- diag(2); m[1, 2] <- 0.5; dimnames(m) <- list(c('a', 'b'), c('a', 'b')); m"
        ),
        "matrix"
    );
}

#[test]
fn other_model_summaries_come_as_model_cards() {
    let Some(mut e) = engine() else { return };
    let card = |e: &mut Engine, code: &str| -> Option<ResultTable> {
        run(e, code).into_iter().find_map(|(_, t)| t)
    };
    // survival comes with R
    let cox = card(
        &mut e,
        "summary(survival::coxph(survival::Surv(time, status) ~ age + sex, data = survival::lung))",
    );
    assert!(cox.is_some(), "coxph gave no table");
    let cox = cox.unwrap_or_default();
    assert_eq!(cox.kind, "model");
    assert_eq!(cox.title, "Cox model");
    assert_eq!(cox.corner, "survival::Surv(time, status)");
    assert_eq!(
        cox.rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
        ["age", "sex"]
    );
    assert_eq!(cox.columns.first().map(String::as_str), Some("coef"));
    // the hazard ratios' intervals stay under the grid, as R printed them
    assert!(cox.below.contains("lower .95"), "{}", cox.below);
    let sr = card(
        &mut e,
        "summary(survival::survreg(survival::Surv(time, status) ~ age, data = survival::lung))",
    )
    .unwrap_or_default();
    assert_eq!(sr.title, "Parametric survival model");
    assert_eq!(sr.columns.last().map(String::as_str), Some("p"));
    // MASS comes with R too: the cut points stay under the grid
    let polr = card(
        &mut e,
        "summary(MASS::polr(Sat ~ Infl + Type, data = MASS::housing, weights = Freq, Hess = TRUE))",
    )
    .unwrap_or_default();
    assert_eq!(polr.title, "Ordinal model");
    assert_eq!(polr.rows.len(), 5);
    assert!(polr.below.contains("Low|Medium"), "{}", polr.below);
    let lmer = run(
        &mut e,
        "if (requireNamespace('lme4', quietly = TRUE)) summary(lme4::lmer(Reaction ~ Days + (1 | Subject), data = lme4::sleepstudy)) else invisible()",
    )
    .into_iter()
    .find_map(|(_, t)| t);
    if let Some(lmer) = lmer {
        assert_eq!(lmer.title, "Mixed model");
        assert_eq!(lmer.corner, "Reaction");
        assert_eq!(
            lmer.rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
            ["(Intercept)", "Days"]
        );
        assert!(lmer.above.contains("Random effects:"), "{}", lmer.above);
    } else {
        eprintln!("skipped lmer: lme4 is not installed");
    }
}
