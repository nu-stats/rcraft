//! Graphs menu dialogs (P5.3) end to end against a real R (skipped with a note
//! when none is found): each dialog's code is built from its spec, run, and must
//! draw exactly the plots it should, as real PNG files, without an error.

mod pinned;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rcraft_catalog::graphs::{
    BAR_CHART, BOX_PLOT, DENSITY, HEATMAP, HISTOGRAM, LINE_PLOT, PLOT_BUILDER, QQ_PLOT, SCATTER,
    SCATTER_MATRIX,
};
use rcraft_engine::{Engine, Item, Outcome, Source};
use rcraft_rcodegen::dialog::{ColumnInfo, Context, Spec, Style, VarKind, Widget};
use rcraft_rhost::{find_installs, Env, SessionConfig};

fn engine() -> Option<Engine> {
    let install = find_installs(&Env::from_process())
        .into_iter()
        .find(|i| i.is_supported());
    let Some(install) = install else {
        eprintln!("skipped: no supported R on this machine");
        return None;
    };
    let mut e = Engine::start(SessionConfig::new(install)).ok()?;
    pinned::record(&mut e, PACKAGES);
    Some(e)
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

/// Runs code; returns how it ended, the plots it drew and its messages.
fn run(e: &mut Engine, source: Source, code: &str) -> (Outcome, Vec<PathBuf>, String) {
    let id = e.submit(source, code);
    assert!(id.is_ok(), "{id:?}");
    let id = id.unwrap_or_default();
    settle(e);
    let outcome = e
        .history()
        .entries()
        .last()
        .and_then(|h| h.outcome)
        .unwrap_or(Outcome::Error);
    let mut plots = Vec::new();
    let mut text = String::new();
    for block in e.results().blocks().iter().filter(|b| b.command == id) {
        for item in &block.items {
            match item {
                Item::Plot { path } => plots.push(path.clone()),
                Item::Text { text: t, .. } => text.push_str(t),
                Item::Warning(w) => text.push_str(&format!("warning: {w}\n")),
                Item::Error { message, .. } => text.push_str(&format!("error: {message}\n")),
                Item::Notice(n) => text.push_str(n),
            }
        }
    }
    (outcome, plots, text)
}

const MAKE: &str = "d <- data.frame(\
     x = c(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12), \
     y = c(2.1, 3.9, 6.2, 7.8, 10.1, 12.2, 13.8, 16.1, 18.0, 20.2, 21.9, 24.1), \
     z = c(5, 3, 8, 1, 9, 4, 7, 2, 6, 10, 3, 5), \
     g = factor(rep(c('a', 'b', 'c'), 4)), \
     t = c('u', 'v', 'u', 'v', 'u', 'v', 'u', 'v', 'u', 'v', 'u', NA), \
     day = as.Date('2026-01-01') + 0:11)";

fn context() -> Context {
    Context {
        dataset: "d".into(),
        frames: Vec::new(),
        columns: [
            ("x", VarKind::Number),
            ("y", VarKind::Number),
            ("z", VarKind::Number),
            ("g", VarKind::Factor),
            ("t", VarKind::Text),
            ("day", VarKind::Date),
        ]
        .into_iter()
        .map(|(name, kind)| ColumnInfo {
            name: name.into(),
            kind,
        })
        .collect(),
    }
}

/// Builds the dialog's code with these values and runs it on made-up data.
fn draw(
    e: &mut Engine,
    spec: &Spec,
    set: &[(&str, &str)],
    lists: &[(&str, &[&str])],
    flags: &[&str],
) -> (Outcome, Vec<PathBuf>, String) {
    let (made, _, _) = run(e, Source::Typed, MAKE);
    assert_eq!(made, Outcome::Ok);
    let ctx = context();
    let mut values = spec.defaults(&ctx);
    for (id, text) in set {
        values.set_text(id, *text);
    }
    for (id, names) in lists {
        values.set_list(id, names.iter().map(|n| n.to_string()).collect());
    }
    for w in spec.widgets {
        if let Widget::Check { id, .. } = w {
            values.set_flag(id, flags.contains(id));
        }
    }
    let code = spec.generate(&ctx, &values, Style::Base);
    assert!(code.is_ok(), "{code:?}");
    let code = code.unwrap_or_default();
    let (outcome, plots, text) = run(e, Source::Menu(spec.menu.into()), &code);
    assert_eq!(outcome, Outcome::Ok, "{code}\n{text}");
    assert!(!text.contains("error:"), "{code}\n{text}");
    (outcome, plots, text)
}

fn is_png(path: &std::path::Path) -> bool {
    std::fs::read(path).is_ok_and(|b| {
        b.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) && b.len() > 2000
    })
}

/// One dialog draws exactly one plot, a real picture.
fn one_plot(
    e: &mut Engine,
    spec: &Spec,
    set: &[(&str, &str)],
    lists: &[(&str, &[&str])],
    flags: &[&str],
) {
    let (_, plots, text) = draw(e, spec, set, lists, flags);
    assert_eq!(plots.len(), 1, "{}: {plots:?}\n{text}", spec.entry);
    assert!(
        plots.first().is_some_and(|p| is_png(p)),
        "{}: {plots:?}",
        spec.entry
    );
}

#[test]
fn every_graph_dialog_draws_one_real_picture() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);

    one_plot(&mut e, &HISTOGRAM, &[("x", "y")], &[], &[]);
    one_plot(
        &mut e,
        &HISTOGRAM,
        &[("x", "y"), ("breaks", "FD"), ("title", "My bars")],
        &[],
        &["density"],
    );
    one_plot(&mut e, &HISTOGRAM, &[("x", "y"), ("bins", "4")], &[], &[]);
    one_plot(&mut e, &DENSITY, &[("x", "y")], &[], &[]);
    one_plot(&mut e, &DENSITY, &[("x", "y"), ("g", "g")], &[], &[]);
    one_plot(&mut e, &BOX_PLOT, &[("x", "y")], &[], &[]);
    one_plot(&mut e, &BOX_PLOT, &[("x", "y"), ("g", "g")], &[], &[]);
    one_plot(&mut e, &BAR_CHART, &[("x", "g")], &[], &[]);
    one_plot(&mut e, &BAR_CHART, &[("x", "t")], &[], &["percent"]);
    one_plot(&mut e, &QQ_PLOT, &[("x", "y")], &[], &[]);
    one_plot(&mut e, &SCATTER, &[("x", "x"), ("y", "y")], &[], &[]);
    one_plot(
        &mut e,
        &SCATTER,
        &[("x", "x"), ("y", "z"), ("g", "g")],
        &[],
        &["fit", "smooth"],
    );
    one_plot(&mut e, &LINE_PLOT, &[("x", "day"), ("y", "y")], &[], &[]);
    one_plot(
        &mut e,
        &LINE_PLOT,
        &[("x", "x"), ("y", "z")],
        &[],
        &["points"],
    );
    one_plot(
        &mut e,
        &SCATTER_MATRIX,
        &[],
        &[("vars", &["x", "y", "z"])],
        &[],
    );
}

#[test]
fn the_heatmap_draws_one_picture_each_way_and_a_constant_variable_does_not_stop_it() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let xyz: &[&str] = &["x", "y", "z"];
    one_plot(&mut e, &HEATMAP, &[], &[("vars", xyz)], &["numbers"]);
    one_plot(
        &mut e,
        &HEATMAP,
        &[("method", "kendall")],
        &[("vars", xyz)],
        &["cluster"],
    );
    one_plot(
        &mut e,
        &HEATMAP,
        &[("show", "values")],
        &[("vars", xyz)],
        &[],
    );
    one_plot(
        &mut e,
        &HEATMAP,
        &[("show", "values")],
        &[("vars", xyz)],
        &["cluster"],
    );
    // a variable that never changes has no correlation: the cells stay blank and
    // the order asked for falls back to the chosen one, with a message
    let (made, _, _) = run(&mut e, Source::Typed, "d$k <- 1; 0");
    assert_eq!(made, Outcome::Ok);
    let ctx = context();
    let mut ctx = ctx;
    ctx.columns.push(ColumnInfo {
        name: "k".into(),
        kind: VarKind::Number,
    });
    let mut values = HEATMAP.defaults(&ctx);
    values.set_list("vars", vec!["x".into(), "k".into(), "z".into()]);
    values.set_flag("cluster", true);
    let code = HEATMAP
        .generate(&ctx, &values, Style::Base)
        .unwrap_or_default();
    let (outcome, plots, text) = run(&mut e, Source::Menu(HEATMAP.menu.into()), &code);
    assert_eq!(
        outcome,
        Outcome::Ok,
        "{code}
{text}"
    );
    assert_eq!(plots.len(), 1, "{text}");
    assert!(text.contains("left in the order chosen"), "{text}");
}

#[test]
fn a_plot_dialog_run_again_draws_another_and_a_typed_command_can_add_to_it() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let (_, first, _) = draw(&mut e, &SCATTER, &[("x", "x"), ("y", "y")], &[], &[]);
    assert_eq!(first.len(), 1);
    // abline() in a typed command finds the scatter plot: the device stayed open
    let (outcome, second, text) = run(
        &mut e,
        Source::Typed,
        "abline(lm(y ~ x, data = d), col = 'red')",
    );
    assert_eq!(outcome, Outcome::Ok, "{text}");
    assert_eq!(second.len(), 1, "{second:?}");
    assert_ne!(
        std::fs::read(&first[0]).unwrap_or_default(),
        std::fs::read(&second[0]).unwrap_or_default()
    );
}

#[test]
fn missing_values_do_not_stop_a_plot() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    // t has a missing value; a bar chart and a scatter with a missing y still draw
    one_plot(&mut e, &BAR_CHART, &[("x", "t")], &[], &[]);
    let (made, _, _) = run(&mut e, Source::Typed, "d$y[3] <- NA; d$x[5] <- NA; 0");
    assert_eq!(made, Outcome::Ok);
    let ctx = context();
    let mut values = SCATTER.defaults(&ctx);
    values.set_text("x", "x");
    values.set_text("y", "y");
    values.set_flag("fit", true);
    values.set_flag("smooth", true);
    let code = SCATTER
        .generate(&ctx, &values, Style::Base)
        .unwrap_or_default();
    let (outcome, plots, text) = run(&mut e, Source::Menu(SCATTER.menu.into()), &code);
    assert_eq!(outcome, Outcome::Ok, "{text}");
    assert_eq!(plots.len(), 1);
}

/// Base R graphics, and ggplot2 for the Plot builder.
const PACKAGES: &[&str] = &["ggplot2"];

/// Runs R that stops unless `exprs` holds.
fn holds(e: &mut Engine, exprs: &str) {
    let (outcome, _, text) = run(e, Source::Typed, &format!("stopifnot({exprs})"));
    assert_eq!(outcome, Outcome::Ok, "{exprs}\n{text}");
}

/// Draws the dialog's code on a recording device and keeps what it drew as
/// `s` (see `pinned::SHAPES`).
fn shapes_of(
    e: &mut Engine,
    spec: &Spec,
    set: &[(&str, &str)],
    lists: &[(&str, &[&str])],
    flags: &[&str],
) {
    let (made, _, _) = run(e, Source::Typed, MAKE);
    assert_eq!(made, Outcome::Ok);
    let ctx = context();
    let mut values = spec.defaults(&ctx);
    for (id, text) in set {
        values.set_text(id, *text);
    }
    for (id, names) in lists {
        values.set_list(id, names.iter().map(|n| n.to_string()).collect());
    }
    for w in spec.widgets {
        if let Widget::Check { id, .. } = w {
            values.set_flag(id, flags.contains(id));
        }
    }
    let code = spec
        .generate(&ctx, &values, Style::Base)
        .unwrap_or_default();
    let (outcome, _, text) = run(e, Source::Menu(spec.menu.into()), &pinned::drawn(&code));
    assert_eq!(outcome, Outcome::Ok, "{code}\n{text}");
}

/// What each graph draws, read back from R's display list, against values
/// worked out by hand: the histogram's bars from Sturges' number of classes
/// and counts made row by row, densities from a Gaussian kernel written out
/// (density() bins first, so within 1e-3 of its largest value), Tukey's five
/// numbers in each box, the bars' counts and shares, the Q-Q points from the
/// normal scores and its line through the quartiles, the points and the
/// least-squares line of a scatter plot, a line plot in the order of x, every
/// panel of a scatter plot matrix, and a heatmap's colours and printed values
/// from correlations and standardised values computed by hand.
#[test]
fn what_each_graph_draws_is_what_the_data_give() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);

    shapes_of(&mut e, &HISTOGRAM, &[("x", "x")], &[], &[]);
    holds(
        &mut e,
        &pinned::all_of(
            "v <- d$x; k <- ceiling(log2(length(v)) + 1); br <- pretty(range(v), k); \
             n <- vapply(seq_len(length(br) - 1), function(i) \
               sum(v > br[i] & v <= br[i + 1]) + (i == 1) * sum(v == br[1]), 0); \
             r <- pick(s, 'C_rect')[[1]]",
            &[
                ("left", "same(r[[1]], head(br, -1))"),
                ("right", "same(r[[3]], br[-1])"),
                ("counts", "same(r[[4]], n)"),
            ],
        ),
    );
    shapes_of(&mut e, &HISTOGRAM, &[("x", "z")], &[], &["density"]);
    holds(
        &mut e,
        &pinned::all_of(
            "v <- d$z; k <- ceiling(log2(length(v)) + 1); br <- pretty(range(v), k); \
             n <- vapply(seq_len(length(br) - 1), function(i) \
               sum(v > br[i] & v <= br[i + 1]) + (i == 1) * sum(v == br[1]), 0); \
             r <- pick(s, 'C_rect')[[1]]; \
             curve <- Filter(function(a) length(a[[1]]$x) == 512, pick(s, 'C_plotXY'))[[1]][[1]]; \
             f <- kde(v, curve$x)",
            &[
                ("density", "same(r[[4]], n / (length(v) * diff(br)))"),
                ("curve", "max(abs(curve$y - f)) < 1e-3 * max(f)"),
            ],
        ),
    );

    shapes_of(&mut e, &DENSITY, &[("x", "y")], &[], &[]);
    holds(
        &mut e,
        &pinned::all_of(
            "p <- pick(s, 'C_polygon')[[1]]; f <- kde(d$y, p[[1]])",
            &[("curve", "max(abs(p[[2]] - f)) < 1e-3 * max(f)")],
        ),
    );
    shapes_of(&mut e, &DENSITY, &[("x", "y"), ("g", "g")], &[], &[]);
    holds(
        &mut e,
        &pinned::all_of(
            "curves <- Filter(function(a) length(a[[1]]$x) == 512, pick(s, 'C_plotXY')); \
             ok <- vapply(seq_along(levels(d$g)), function(i) { c <- curves[[i]][[1]]; \
               f <- kde(d$y[d$g == levels(d$g)[i]], c$x); max(abs(c$y - f)) < 1e-3 * max(f) }, TRUE)",
            &[("groups", "length(curves) == 3 && all(ok)")],
        ),
    );

    shapes_of(&mut e, &BOX_PLOT, &[("x", "y"), ("g", "g")], &[], &[]);
    holds(
        &mut e,
        &pinned::all_of(
            "five <- function(v) { v <- sort(v); n <- length(v); n4 <- floor((n + 3) / 2) / 2; \
               i <- c(1, n4, (n + 1) / 2, n + 1 - n4, n); 0.5 * (v[floor(i)] + v[ceiling(i)]) }; \
             want <- unlist(lapply(levels(d$g), function(l) five(d$y[d$g == l]))); \
             got <- c(unlist(lapply(pick(s, 'C_polygon'), `[[`, 2)), \
               unlist(lapply(pick(s, 'C_segments'), function(a) c(a[[2]], a[[4]])))) ",
            &[("five", "all(round(want, 10) %in% round(got, 10))")],
        ),
    );

    shapes_of(&mut e, &BAR_CHART, &[("x", "t")], &[], &[]);
    holds(
        &mut e,
        &pinned::all_of(
            "u <- sum(d$t == 'u', na.rm = TRUE); v <- sum(d$t == 'v', na.rm = TRUE)",
            &[("counts", "same(pick(s, 'C_rect')[[1]][[4]], c(u, v))")],
        ),
    );
    shapes_of(&mut e, &BAR_CHART, &[("x", "t")], &[], &["percent"]);
    holds(
        &mut e,
        &pinned::all_of(
            "u <- sum(d$t == 'u', na.rm = TRUE); v <- sum(d$t == 'v', na.rm = TRUE)",
            &[(
                "shares",
                "same(pick(s, 'C_rect')[[1]][[4]], 100 * c(u, v) / (u + v))",
            )],
        ),
    );

    shapes_of(&mut e, &QQ_PLOT, &[("x", "z")], &[], &[]);
    holds(
        &mut e,
        &pinned::all_of(
            "v <- d$z; n <- length(v); a <- if (n <= 10) 3 / 8 else 1 / 2; \
             sc <- qnorm((seq_len(n) - a) / (n + 1 - 2 * a))[rank(v, ties.method = 'first')]; \
             yq <- c(q7(v, 0.25), q7(v, 0.75)); xq <- qnorm(c(0.25, 0.75)); \
             slope <- diff(yq) / diff(xq); line <- pick(s, 'C_abline')[[1]]",
            &[
                ("points", "has_xy(s, sc, v)"),
                (
                    "line",
                    "same(c(line[[1]], line[[2]]), c(yq[1] - slope * xq[1], slope))",
                ),
            ],
        ),
    );

    shapes_of(&mut e, &SCATTER, &[("x", "x"), ("y", "y")], &[], &["fit"]);
    holds(
        &mut e,
        &pinned::all_of(
            "X <- cbind(1, d$x); b <- solve(crossprod(X), crossprod(X, d$y)); \
             line <- pick(s, 'C_abline')[[1]]",
            &[
                ("points", "has_xy(s, d$x, d$y)"),
                ("line", "same(c(line[[1]], line[[2]]), b)"),
            ],
        ),
    );

    shapes_of(&mut e, &LINE_PLOT, &[("x", "z"), ("y", "y")], &[], &[]);
    holds(
        &mut e,
        &pinned::all_of("o <- order(d$z)", &[("line", "has_xy(s, d$z[o], d$y[o])")]),
    );

    shapes_of(
        &mut e,
        &SCATTER_MATRIX,
        &[],
        &[("vars", &["x", "y", "z"])],
        &[],
    );
    holds(
        &mut e,
        &pinned::all_of(
            "v <- c('x', 'y', 'z'); \
             ok <- outer(1:3, 1:3, Vectorize(function(i, j) i == j || has_xy(s, d[[v[j]]], d[[v[i]]])))",
            &[("panels", "all(ok)")],
        ),
    );

    // correlations with their values printed, then standardised values
    let codes = "codes <- function(v, lim) { br <- seq(-lim, lim, length.out = 22); \
                 vapply(v, function(t) max(1, sum(br < t)) - 1, 0) }";
    shapes_of(
        &mut e,
        &HEATMAP,
        &[],
        &[("vars", &["x", "y", "z"])],
        &["numbers"],
    );
    holds(
        &mut e,
        &pinned::all_of(
            &format!(
                "{codes}; v <- d[c('x', 'y', 'z')]; \
                 R <- outer(1:3, 1:3, Vectorize(function(i, j) {{ a <- v[[i]] - mean(v[[i]]); \
                   b <- v[[j]] - mean(v[[j]]); sum(a * b) / sqrt(sum(a^2) * sum(b^2)) }})); \
                 img <- pick(s, 'C_image')[[1]]; txt <- pick(s, 'C_text')"
            ),
            &[
                ("colours", "same(as.vector(img[[3]]), codes(as.vector(R[, 3:1]), 1))"),
                (
                    "labels",
                    "any(vapply(txt, function(a) identical(a[[2]], sprintf('%.2f', R[, 3:1])), TRUE))",
                ),
            ],
        ),
    );
    shapes_of(
        &mut e,
        &HEATMAP,
        &[("show", "values")],
        &[("vars", &["x", "y", "z"])],
        &[],
    );
    holds(
        &mut e,
        &pinned::all_of(
            &format!(
                "{codes}; m <- sapply(d[c('x', 'y', 'z')], function(c) (c - mean(c)) / sd(c)); \
                 n <- nrow(m); lim <- max(abs(m)); img <- pick(s, 'C_image')[[1]]"
            ),
            &[(
                "colours",
                "same(as.vector(img[[3]]), codes(as.vector(t(m[n:1, ])), lim))",
            )],
        ),
    );
}

/// What the Plot builder's plot object holds, read back from R: `geom(i)` the
/// layer's geom, `mapped` its aesthetics, `labs` its labels, `b` what
/// ggplot_build() made of it (its panels and each layer's data).
const BUILDER_READS: &str = "same <- function(a, b, tol = 1e-8) length(a) == length(b) && \
     isTRUE(all.equal(as.numeric(a), as.numeric(b), tolerance = tol)); \
     b <- ggplot2::ggplot_build(pb); geom <- function(i) class(pb$layers[[i]]$geom)[1]; \
     mapped <- vapply(pb$mapping, function(q) rlang::as_label(q), ''); \
     labs <- tryCatch(getExportedValue('ggplot2', 'get_labs')(pb), error = function(e) pb$labels); \
     lay <- function(i) b$data[[i]]; \
     theme_is <- function(f) isTRUE(all.equal(pb$theme, f()))";

/// Fills the Plot builder with these values, runs what it writes as the
/// menu does (exactly one real picture, no error), then runs it again to keep
/// the plot object as `pb`.
fn build(e: &mut Engine, set: &[(&str, &str)], flags: &[&str]) {
    let ctx = builder_context();
    let mut values = PLOT_BUILDER.defaults(&ctx);
    for (id, text) in set {
        values.set_text(id, *text);
    }
    for w in PLOT_BUILDER.widgets {
        if let Widget::Check { id, .. } = w {
            values.set_flag(id, flags.contains(id));
        }
    }
    let code = PLOT_BUILDER.generate(&ctx, &values, Style::Base);
    assert!(code.is_ok(), "{set:?}: {code:?}");
    let code = code.unwrap_or_default();
    let (outcome, plots, text) = run(e, Source::Menu(PLOT_BUILDER.menu.into()), &code);
    assert_eq!(outcome, Outcome::Ok, "{code}\n{text}");
    assert!(!text.contains("error:"), "{code}\n{text}");
    assert_eq!(plots.len(), 1, "{code}\n{plots:?}\n{text}");
    assert!(plots.first().is_some_and(|p| is_png(p)), "{plots:?}");
    let (kept, _, text) = run(e, Source::Typed, &pinned::keep_value(&code, "pb"));
    assert_eq!(kept, Outcome::Ok, "{code}\n{text}");
}

fn builder_context() -> Context {
    let mut ctx = context();
    ctx.columns.push(ColumnInfo {
        name: "h".into(),
        kind: VarKind::Factor,
    });
    ctx
}

/// Graphs > Plot builder: the ggplot2 it writes draws one picture, and the
/// plot read back from R has the layers, aesthetics, panels, theme, labels and
/// numbers the dialog asked for, the numbers against values worked out in
/// plain R (a line fitted by lm() and loess() in each panel, the quartiles of
/// each box, the bars' counts and the histogram's, a density of the same
/// kernel).
#[test]
fn plot_builder_draws_what_it_writes() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let (has, _, _) = run(
        &mut e,
        Source::Typed,
        "stopifnot(requireNamespace('ggplot2', quietly = TRUE), requireNamespace('rlang', quietly = TRUE))",
    );
    if has != Outcome::Ok {
        eprintln!("skipped: the R package ggplot2 is needed");
        return;
    }
    let (made, _, _) = run(&mut e, Source::Typed, MAKE);
    assert_eq!(made, Outcome::Ok);
    let (made, _, _) = run(
        &mut e,
        Source::Typed,
        "d$h <- factor(rep(c('p', 'q'), each = 6)); 0",
    );
    assert_eq!(made, Outcome::Ok);
    let reads = |checks: &str, list: &[(&str, &str)]| {
        pinned::all_of(&format!("{BUILDER_READS}; {checks}"), list)
    };

    // points with a straight-line smooth over them, a panel for each h
    build(
        &mut e,
        &[
            ("x", "x"),
            ("y", "z"),
            ("layer2", "smooth"),
            ("facet", "wrap"),
            ("facet_a", "h"),
            ("theme", "minimal"),
            ("title", "Z by x"),
            ("ylab", "z score"),
        ],
        &["band"],
    );
    holds(
        &mut e,
        &reads(
            "lv <- levels(d$h)",
            &[
                (
                    "layers",
                    "length(pb$layers) == 2 && geom(1) == 'GeomPoint' && geom(2) == 'GeomSmooth'",
                ),
                (
                    "aesthetics",
                    "identical(names(mapped), c('x', 'y')) && identical(unname(mapped), c('x', 'z'))",
                ),
                (
                    "panels",
                    "inherits(pb$facet, 'FacetWrap') && nrow(b$layout$layout) == 2",
                ),
                (
                    "points",
                    "all(vapply(1:2, function(k) same(sort(lay(1)$y[lay(1)$PANEL == k]), \
                       sort(d$z[d$h == lv[k]])), TRUE))",
                ),
                (
                    "fits",
                    "all(vapply(1:2, function(k) { m <- lay(2)[lay(2)$PANEL == k, ]; \
                       same(m$y, predict(lm(z ~ x, d[d$h == lv[k], ]), data.frame(x = m$x))) && \
                       all(m$ymin <= m$y & m$y <= m$ymax) }, TRUE))",
                ),
                ("theme", "theme_is(ggplot2::theme_minimal)"),
                (
                    "labels",
                    "identical(labs$title, 'Z by x') && identical(labs$y, 'z score')",
                ),
            ],
        ),
    );

    // a histogram of five bars: the counts are the rows in (left, right]
    build(
        &mut e,
        &[
            ("geom", "histogram"),
            ("x", "y"),
            ("bins", "5"),
            ("theme", "classic"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "h <- lay(1); n <- vapply(seq_len(nrow(h)), function(i) \
               sum(d$y > h$xmin[i] & d$y <= h$xmax[i]) + (i == 1) * sum(d$y == h$xmin[1]), 0)",
            &[
                (
                    "layer",
                    "length(pb$layers) == 1 && geom(1) == 'GeomBar' && \
                     class(pb$layers[[1]]$stat)[1] == 'StatBin'",
                ),
                (
                    "aesthetics",
                    "identical(unname(mapped), 'y') && identical(names(mapped), 'x')",
                ),
                (
                    "bars",
                    "nrow(h) == 5 && same(h$count, n) && sum(h$count) == nrow(d)",
                ),
                (
                    "nopanels",
                    "inherits(pb$facet, 'FacetNull') && nrow(b$layout$layout) == 1",
                ),
                ("theme", "theme_is(ggplot2::theme_classic)"),
            ],
        ),
    );

    // bars count the rows of each value, and a missing value is its own bar
    build(&mut e, &[("geom", "bar"), ("x", "t"), ("theme", "bw")], &[]);
    holds(
        &mut e,
        &reads(
            "",
            &[
                (
                    "layer",
                    "geom(1) == 'GeomBar' && class(pb$layers[[1]]$stat)[1] == 'StatCount'",
                ),
                ("counts", "same(lay(1)$count, c(6, 5, 1))"),
                ("theme", "theme_is(ggplot2::theme_bw)"),
            ],
        ),
    );

    // one box a group, filled by the group
    build(
        &mut e,
        &[("geom", "box"), ("x", "g"), ("y", "y"), ("fill", "g")],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "q <- function(p) as.vector(tapply(d$y, d$g, quantile, p))",
            &[
                ("layer", "geom(1) == 'GeomBoxplot'"),
                (
                    "aesthetics",
                    "identical(sort(names(mapped)), c('fill', 'x', 'y')) && mapped[['fill']] == 'g'",
                ),
                (
                    "boxes",
                    "nrow(lay(1)) == 3 && same(lay(1)$lower, q(0.25)) && \
                     same(lay(1)$middle, q(0.5)) && same(lay(1)$upper, q(0.75))",
                ),
            ],
        ),
    );

    // a line in a grid of g by h: one panel for each pair
    build(
        &mut e,
        &[
            ("geom", "line"),
            ("x", "x"),
            ("y", "z"),
            ("facet", "grid"),
            ("facet_a", "g"),
            ("facet_b", "h"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[
                ("layer", "geom(1) == 'GeomLine'"),
                (
                    "panels",
                    "inherits(pb$facet, 'FacetGrid') && nrow(b$layout$layout) == 6 && \
                     identical(sort(unique(b$layout$layout$ROW)), 1:3) && \
                     identical(sort(unique(b$layout$layout$COL)), 1:2)",
                ),
                (
                    "rows",
                    "nrow(lay(1)) == 12 && all(table(lay(1)$PANEL) == 2)",
                ),
            ],
        ),
    );

    // a loess smooth alone, without its band
    build(
        &mut e,
        &[
            ("geom", "smooth"),
            ("x", "x"),
            ("y", "z"),
            ("method", "loess"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[
                ("layer", "length(pb$layers) == 1 && geom(1) == 'GeomSmooth'"),
                ("noband", "!('ymin' %in% names(lay(1)))"),
                (
                    "curve",
                    "same(lay(1)$y, predict(loess(z ~ x, d), data.frame(x = lay(1)$x)))",
                ),
            ],
        ),
    );

    // columns stack what they are given, for each x
    build(&mut e, &[("geom", "column"), ("x", "g"), ("y", "z")], &[]);
    holds(
        &mut e,
        &reads(
            "",
            &[
                ("layer", "geom(1) == 'GeomCol'"),
                (
                    "heights",
                    "same(vapply(split(lay(1)$ymax, lay(1)$x), max, 0), tapply(d$z, d$g, sum))",
                ),
                ("theme", "theme_is(ggplot2::theme_grey)"),
            ],
        ),
    );

    // a density the way stats::density draws it, then one curve a colour
    build(&mut e, &[("geom", "density"), ("x", "z")], &[]);
    holds(
        &mut e,
        &reads(
            "f <- stats::density(d$z, n = 512, from = min(d$z), to = max(d$z))",
            &[
                ("layer", "geom(1) == 'GeomDensity'"),
                (
                    "curve",
                    "same(lay(1)$y, f$y, 1e-6) && same(lay(1)$x, f$x, 1e-6)",
                ),
            ],
        ),
    );
    build(
        &mut e,
        &[("geom", "density"), ("x", "z"), ("colour", "g")],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[(
                "curves",
                "length(unique(lay(1)$group)) == 3 && mapped[['colour']] == 'g'",
            )],
        ),
    );
}

/// The Plot builder's extras, each read back from R against plain R: a jitter
/// kept inside its limits and the same each time, log and square-root
/// scales on the plotted numbers, a swapped axis, a free-text layer and
/// theme setting, the colours of each palette, and a column's height as the
/// mean, median, sum, smallest or largest of its group.
#[test]
fn plot_builder_extras_draw_what_they_write() {
    let Some(mut e) = engine() else { return };
    settle(&mut e);
    let (has, _, _) = run(
        &mut e,
        Source::Typed,
        "stopifnot(requireNamespace('ggplot2', quietly = TRUE), requireNamespace('rlang', quietly = TRUE), \
         requireNamespace('scales', quietly = TRUE))",
    );
    if has != Outcome::Ok {
        eprintln!("skipped: the R package ggplot2 is needed");
        return;
    }
    let (made, _, _) = run(&mut e, Source::Typed, MAKE);
    assert_eq!(made, Outcome::Ok);
    let reads = |checks: &str, list: &[(&str, &str)]| {
        pinned::all_of(&format!("{BUILDER_READS}; {checks}"), list)
    };

    // jitter: every point within 40% of the data's resolution of its value, some
    // moved, and the same moves when the plot is built again
    build(&mut e, &[("x", "x"), ("y", "z")], &["jitter"]);
    holds(
        &mut e,
        &reads(
            "p <- lay(1)",
            &[
                ("layer", "length(pb$layers) == 1 && geom(1) == 'GeomPoint'"),
                (
                    "inside",
                    "all(abs(p$x - d$x) <= 0.4 + 1e-9) && all(abs(p$y - d$z) <= 0.4 + 1e-9)",
                ),
                ("moved", "any(p$x != d$x) && any(p$y != d$z)"),
                (
                    "steady",
                    "identical(p$x, ggplot2::layer_data(pb, 1)$x) && \
                     identical(p$y, ggplot2::layer_data(pb, 1)$y)",
                ),
            ],
        ),
    );
    // without it the points are where the data put them
    build(&mut e, &[("x", "x"), ("y", "z")], &[]);
    holds(
        &mut e,
        &reads(
            "p <- lay(1)",
            &[("exact", "same(p$x, d$x) && same(p$y, d$z)")],
        ),
    );

    // scales act on the numbers drawn
    build(
        &mut e,
        &[
            ("x", "x"),
            ("y", "z"),
            ("xscale", "log10"),
            ("yscale", "sqrt"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "p <- lay(1)",
            &[(
                "transformed",
                "same(p$x, log10(d$x)) && same(p$y, sqrt(d$z))",
            )],
        ),
    );

    // swapped axes: the same boxes, drawn the other way round
    build(
        &mut e,
        &[("geom", "box"), ("x", "g"), ("y", "y")],
        &["flip"],
    );
    holds(
        &mut e,
        &reads(
            "q <- function(p) as.vector(tapply(d$y, d$g, quantile, p))",
            &[
                ("flipped", "inherits(pb$coordinates, 'CoordFlip')"),
                (
                    "boxes",
                    "same(lay(1)$middle, q(0.5)) && same(lay(1)$lower, q(0.25))",
                ),
            ],
        ),
    );
    build(&mut e, &[("geom", "box"), ("x", "g"), ("y", "y")], &[]);
    holds(
        &mut e,
        &reads(
            "",
            &[("not_flipped", "!inherits(pb$coordinates, 'CoordFlip')")],
        ),
    );

    // a free-text layer, written without ggplot2:: and drawn over the first
    build(
        &mut e,
        &[
            ("x", "x"),
            ("y", "z"),
            ("extra", "geom_hline(yintercept = 3)"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[
                (
                    "layers",
                    "length(pb$layers) == 2 && geom(1) == 'GeomPoint' && geom(2) == 'GeomHline'",
                ),
                ("line", "same(lay(2)$yintercept, 3)"),
            ],
        ),
    );
    // and a theme setting is kept, not undone by the theme chosen before it
    build(
        &mut e,
        &[
            ("x", "x"),
            ("y", "z"),
            ("colour", "g"),
            ("theme", "minimal"),
            ("extra", "theme(legend.position = \"top\")"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[
                ("top", "identical(pb$theme$legend.position, 'top')"),
                (
                    "base",
                    "identical(pb$theme$panel.background, ggplot2::theme_minimal()$panel.background)",
                ),
            ],
        ),
    );

    // palettes: the colours each one gives the three groups of g
    build(
        &mut e,
        &[
            ("x", "x"),
            ("y", "z"),
            ("colour", "g"),
            ("palette", "viridis"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[(
                "viridis",
                "identical(sort(unique(toupper(lay(1)$colour))), sort(toupper(scales::viridis_pal()(3))))",
            )],
        ),
    );
    build(
        &mut e,
        &[("x", "x"), ("y", "z"), ("colour", "g"), ("palette", "set1")],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[(
                "set1",
                "identical(toupper(lay(1)$colour), \
                 toupper(c('#E41A1C', '#377EB8', '#4DAF4A'))[as.integer(d$g)])",
            )],
        ),
    );
    build(
        &mut e,
        &[
            ("geom", "box"),
            ("x", "g"),
            ("y", "y"),
            ("fill", "g"),
            ("palette", "dark2"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[(
                "dark2",
                "identical(toupper(lay(1)$fill), toupper(c('#1B9E77', '#D95F02', '#7570B3')))",
            )],
        ),
    );
    build(
        &mut e,
        &[("x", "x"), ("y", "z"), ("colour", "g"), ("palette", "grey")],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[(
                "grey",
                "identical(toupper(lay(1)$colour), \
                 toupper(grDevices::grey.colors(3, 0.2, 0.8))[as.integer(d$g)])",
            )],
        ),
    );
    // a number on colour with viridis is a continuous scale
    build(
        &mut e,
        &[
            ("x", "x"),
            ("y", "y"),
            ("colour", "z"),
            ("palette", "viridis"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "",
            &[(
                "continuous",
                "inherits(b$plot$scales$get_scales('colour'), 'ScaleContinuous') && \
                 length(unique(lay(1)$colour)) > 3",
            )],
        ),
    );

    // the other Brewer palettes, each against scales' own colours for three groups
    for (value, name) in [
        ("set2", "Set2"),
        ("set3", "Set3"),
        ("paired", "Paired"),
        ("pastel1", "Pastel1"),
        ("pastel2", "Pastel2"),
        ("accent", "Accent"),
        ("greens", "Greens"),
    ] {
        build(
            &mut e,
            &[("x", "x"), ("y", "z"), ("colour", "g"), ("palette", value)],
            &[],
        );
        holds(
            &mut e,
            &reads(
                "",
                &[(
                    name,
                    &format!(
                        "identical(toupper(lay(1)$colour), \
                         toupper(scales::brewer_pal(palette = '{name}')(3))[as.integer(d$g)])"
                    ),
                )],
            ),
        );
    }
    // a sequential palette on a number is a continuous scale, lightest at the
    // smallest value and darkest at the largest
    build(
        &mut e,
        &[
            ("x", "y"),
            ("y", "z"),
            ("colour", "x"),
            ("palette", "blues"),
        ],
        &[],
    );
    holds(
        &mut e,
        &reads(
            "pal <- toupper(scales::brewer_pal('seq', 'Blues', direction = 1)(7)); \
             cols <- toupper(lay(1)$colour)",
            &[
                (
                    "continuous",
                    "inherits(b$plot$scales$get_scales('colour'), 'ScaleContinuous')",
                ),
                (
                    "ends",
                    "identical(cols[which.min(d$x)], pal[1]) && identical(cols[which.max(d$x)], pal[7])",
                ),
            ],
        ),
    );

    // error bars: a layer of the mean and its bar for each group, against the
    // numbers worked out in plain R, for points and for columns of means
    for (choice, half) in [("se", "se"), ("ci", "qt(0.975, 3) * se"), ("sd", "sdv")] {
        for geom in ["point", "column"] {
            let mut set = vec![("geom", geom), ("x", "g"), ("y", "z"), ("errorbar", choice)];
            if geom == "column" {
                set.push(("stat", "mean"));
            }
            build(&mut e, &set, &[]);
            holds(
                &mut e,
                &reads(
                    &format!(
                        "m <- as.vector(tapply(d$z, d$g, mean)); \
                         sdv <- as.vector(tapply(d$z, d$g, sd)); se <- sdv / sqrt(4); h <- {half}"
                    ),
                    &[
                        (
                            "layers",
                            &format!(
                                "length(pb$layers) == 2 && geom(1) == 'Geom{}' && \
                                 geom(2) == 'GeomErrorbar' && \
                                 class(pb$layers[[2]]$stat)[1] == 'StatSummary'",
                                if geom == "point" { "Point" } else { "Bar" }
                            ),
                        ),
                        (
                            "bars",
                            "same(lay(2)$y, m) && same(lay(2)$ymin, m - h) && \
                             same(lay(2)$ymax, m + h)",
                        ),
                    ],
                ),
            );
        }
    }
    // with no error bars there is a single layer
    build(&mut e, &[("x", "g"), ("y", "z")], &[]);
    holds(
        &mut e,
        &reads("", &[("one_layer", "length(pb$layers) == 1")]),
    );

    // a column's height: the statistic of each group, in x order
    for stat in ["mean", "median", "sum", "min", "max"] {
        build(
            &mut e,
            &[("geom", "column"), ("x", "g"), ("y", "z"), ("stat", stat)],
            &[],
        );
        holds(
            &mut e,
            &reads(
                &format!("want <- as.vector(tapply(d$z, d$g, {stat}))"),
                &[
                    (
                        "layer",
                        "geom(1) == 'GeomBar' && class(pb$layers[[1]]$stat)[1] == 'StatSummary'",
                    ),
                    (
                        "heights",
                        "same(lay(1)$ymax, want) && all(lay(1)$ymin == 0)",
                    ),
                ],
            ),
        );
    }
}
