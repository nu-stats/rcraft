//! P8.7.3: the Visualizations shelf of a linear model in Results: the tables
//! and figures usually shown with it, each drawn from the model. This is the R
//! each one adds to the Script, run as a command from the shelf and shown in
//! Results with its code, so it can be copied and run in plain R. All of it is
//! base R: no package to install. The model is the object `summary()` was
//! given, or its call run again (see [`crate::model_checks`]).

use rcraft_rcodegen::{is_syntactic, r_string};

use crate::model_checks::Fit;

/// Most predictors one picture or table names.
const MAX_NAMES: usize = 30;
/// Points along a predicted curve.
pub const CURVE_POINTS: usize = 50;

/// A number as R code: up to six decimals, no trailing zeros.
fn r_num(x: f64) -> String {
    let text = format!("{x:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-" || text == "-0" {
        "0".into()
    } else {
        text.to_string()
    }
}

/// `fit <- ...` or none: a step needs the model object or its call.
fn line(fit: Fit) -> Option<String> {
    fit.line()
}

/// A device that writes the picture the body draws to `path`, closed again
/// even when the picture fails. `ext` is `png` or `pdf`.
pub fn to_file(body: &str, path: &str, ext: &str) -> Option<String> {
    let path = r_string(&path.replace('\\', "/"));
    let open = match ext {
        "png" => format!("grDevices::png({path}, width = 1800, height = 1300, res = 220)"),
        "pdf" => format!("grDevices::pdf({path}, width = 8, height = 6, useDingbats = FALSE)"),
        _ => return None,
    };
    Some(format!(
        "{open}\ntryCatch({{\n{body}\n}}, finally = grDevices::dev.off())"
    ))
}

/// The coefficient plot: each slope with its 95% interval, the largest effect
/// first. Standardized, each is in standard deviations of the outcome per
/// standard deviation of the predictor.
pub fn coef_plot(fit: Fit, standardized: bool, outcome: &str) -> Option<String> {
    let line = line(fit)?;
    let (scale, xlab) = if standardized {
        (
            "  X <- stats::model.matrix(fit)[, names(b), drop = FALSE]\n  \
             y <- stats::model.response(stats::model.frame(fit))\n  \
             k <- apply(X, 2, stats::sd) / stats::sd(y)\n  \
             b <- b * k\n  ci <- ci * k\n",
            format!("Change in {outcome}, in typical changes, per typical change in each"),
        )
    } else {
        (
            "",
            format!("Change in {outcome}, in its own units, per 1 unit of each"),
        )
    };
    Some(format!(
        "local({{\n{line}  \
         b <- stats::coef(fit)\n  \
         b <- b[!is.na(b) & names(b) != \"(Intercept)\"]\n  \
         ci <- stats::confint(fit)[names(b), , drop = FALSE]\n\
         {scale}  \
         o <- order(abs(b))\n  \
         b <- b[o]\n  ci <- ci[o, , drop = FALSE]\n  \
         graphics::dotchart(b, xlim = range(ci, 0), pch = 19, xlab = {},\n    \
         main = \"Which things matter most, with likely ranges\")\n  \
         graphics::abline(v = 0, lty = 2)\n  \
         graphics::segments(ci[, 1], seq_along(b), ci[, 2], seq_along(b))\n}})",
        r_string(&xlab)
    ))
}

/// The predicted outcome along `var`, the other predictors held at their
/// means, with the 95% confidence band of the average.
pub fn predicted_plot(fit: Fit, var: &str, others: &[&str], outcome: &str) -> Option<String> {
    predicted_plot_dropped(fit, var, others, &[], outcome)
}

/// [`predicted_plot`] for a model with terms R dropped as redundant
/// (`dropped`, sweep 2026-12-15, N3): `predict()` still asks for them, so
/// they are held at their means too, and the prediction leaves them out.
pub fn predicted_plot_dropped(
    fit: Fit,
    var: &str,
    others: &[&str],
    dropped: &[&str],
    outcome: &str,
) -> Option<String> {
    let line = line(fit)?;
    if !is_syntactic(var) || others.iter().chain(dropped).any(|o| !is_syntactic(o)) {
        return None;
    }
    let held: String = others
        .iter()
        .chain(dropped)
        .take(MAX_NAMES)
        .map(|o| format!(",\n    {o} = mean(mf${o})"))
        .collect();
    let note = dropped_comment(dropped);
    let p = predict_call(dropped, "fit, new, interval = \"confidence\"");
    Some(format!(
        "local({{\n{line}  \
         mf <- stats::model.frame(fit)\n{note}  \
         new <- data.frame({var} = seq(min(mf${var}), max(mf${var}), length.out = {CURVE_POINTS}){held})\n  \
         p <- {p}\n  \
         graphics::plot(new${var}, p[, \"fit\"], type = \"l\", lwd = 2, ylim = range(p),\n    \
         xlab = {}, ylab = {}, main = \"Predicted outcome, the other things in the model at their averages\")\n  \
         graphics::lines(new${var}, p[, \"lwr\"], lty = 2)\n  \
         graphics::lines(new${var}, p[, \"upr\"], lty = 2)\n}})",
        r_string(var),
        r_string(outcome)
    ))
}

/// The residuals against the fitted values, with a smooth.
pub fn residuals_plot(fit: Fit) -> Option<String> {
    let line = line(fit)?;
    Some(format!(
        "local({{\n{line}  \
         x <- stats::fitted(fit)\n  \
         r <- stats::rstandard(fit)\n  \
         graphics::plot(x, r, pch = 19, xlab = \"What the model predicts\", ylab = \"How far off, in typical misses\",\n    \
         main = \"How far off the predictions are\")\n  \
         graphics::abline(h = 0, lty = 2)\n  \
         graphics::lines(stats::lowess(x, r), col = \"red\")\n}})"
    ))
}

/// The R that builds the table for a paper: `out`, a data frame of b with
/// stars, SE and the standardized β of each slope, and `note`. `labels` is each
/// predictor's name and the words the table shows for it. The words match
/// [`rcraft_engine`]'s table text. The lines run inside `local({ ... })`, after
/// the one that names the model.
fn apa_build(labels: &[(&str, &str)]) -> Option<String> {
    let names: Vec<String> = labels
        .iter()
        .take(MAX_NAMES)
        .map(|(n, l)| format!("{} = {}", r_string(n), r_string(l)))
        .collect();
    if names.is_empty() {
        return None;
    }
    Some(format!(
        "  s <- summary(fit)\n  \
         cf <- stats::coef(s)\n  \
         cf <- cf[rownames(cf) != \"(Intercept)\", , drop = FALSE]\n  \
         X <- stats::model.matrix(fit)[, rownames(cf), drop = FALSE]\n  \
         y <- stats::model.response(stats::model.frame(fit))\n  \
         beta <- cf[, 1] * apply(X, 2, stats::sd) / stats::sd(y)\n  \
         labels <- c({})\n  \
         fmt <- function(x) sub(\"-\", \"\\u2212\", sprintf(\"%.2f\", x))\n  \
         nolead <- function(x) sub(\"^(\\u2212?)0\\\\.\", \"\\\\1.\", fmt(x))\n  \
         stars <- ifelse(cf[, 4] < 0.001, \"***\", ifelse(cf[, 4] < 0.01, \"**\", ifelse(cf[, 4] < 0.05, \"*\", \"\")))\n  \
         out <- data.frame(Predictor = unname(labels[rownames(cf)]), b = paste0(fmt(cf[, 1]), stars),\n    \
         SE = fmt(cf[, 2]), beta = nolead(beta))\n  \
         names(out)[4] <- \"\\u03b2\"\n  \
         note <- sprintf(\"Note. N = %d. R\\u00b2 = %s. * p < .05. ** p < .01. *** p < .001.\",\n    \
         length(stats::residuals(fit)), sub(\"^0\\\\.\", \".\", sprintf(\"%.2f\", s$r.squared)))\n",
        names.join(", ")
    ))
}

/// A table for a paper: b with stars, SE and the standardized β of each
/// slope, then the note.
pub fn apa_table(fit: Fit, labels: &[(&str, &str)]) -> Option<String> {
    let line = line(fit)?;
    let build = apa_build(labels)?;
    Some(format!(
        "local({{\n{line}{build}  \
         cat(\"Table 1\\n\\n\")\n  \
         print(out, row.names = FALSE, right = FALSE)\n  \
         cat(\"\\n\", note, \"\\n\", sep = \"\")\n}})"
    ))
}

/// The R every Word table starts with: stop with a plain message unless
/// `flextable` and `officer` are installed. In a browser (the `webr` package
/// exists only there) a missing one is fetched from webR's package site first,
/// found without loading it, and `zip` and `xml2` are loaded before `officer`
/// is: in the other order webR stops while writing the file. A desktop R never
/// installs anything.
pub const WORD_PACKAGES: &str = "  if (requireNamespace(\"webr\", quietly = TRUE)) {\n    \
     for (pkg in c(\"flextable\", \"officer\")) if (!nzchar(system.file(package = pkg))) webr::install(pkg)\n    \
     for (pkg in c(\"zip\", \"xml2\")) try(loadNamespace(pkg), silent = TRUE)\n  }\n  \
     for (pkg in c(\"flextable\", \"officer\")) {\n    \
     if (!requireNamespace(pkg, quietly = TRUE)) stop(\"Saving as Word needs the R package \", pkg,\n      \
     \", which is not installed. Install it with install.packages(\\\"\", pkg, \"\\\"), then try again.\", call. = FALSE)\n  }\n";

/// The table for a paper written to `path` as `csv` or `docx`: the card's
/// table, so the same numbers. The CSV (base R's `write.csv`, in UTF-8) has a
/// fifth column, the exact p of each slope as the cards write it: a plain
/// decimal to five places, "< .00001" below that, never scientific notation.
/// The Word file (the `flextable` and `officer` packages, which the code
/// checks for first) has the title above the table and the note below it.
pub fn apa_file(fit: Fit, labels: &[(&str, &str)], path: &str, ext: &str) -> Option<String> {
    let (before, after) = apa_file_parts(fit, labels, ext)?;
    Some(with_path(&before, &after, path))
}

/// The code of [`apa_file`] before and after the file's path, which the window
/// does not know until the file is chosen.
pub fn apa_file_parts(fit: Fit, labels: &[(&str, &str)], ext: &str) -> Option<(String, String)> {
    let line = line(fit)?;
    let build = apa_build(labels)?;
    let write = match ext {
        "csv" => "  out$p <- ifelse(is.na(cf[, 4]), \"NA\",\n    \
             ifelse(cf[, 4] < 0.00001, \"< .00001\", sprintf(\"%.5f\", pmin(cf[, 4], 1))))\n  \
             utils::write.csv(out, path, row.names = FALSE, fileEncoding = \"UTF-8\")\n"
            .to_string(),
        "docx" => format!(
            "{WORD_PACKAGES}  \
             ft <- flextable::flextable(out)\n  \
             ft <- flextable::add_header_lines(ft, \"Table 1\")\n  \
             ft <- flextable::add_footer_lines(ft, note)\n  \
             ft <- flextable::autofit(ft)\n  \
             flextable::save_as_docx(ft, path = path)\n"
        ),
        _ => return None,
    };
    Some((
        format!("local({{\n{line}{build}  path <- "),
        format!(
            "\n{write}  \
             if (!isTRUE(file.size(path) > 0)) stop(\"R wrote no file; check that the folder exists and can be written to\")\n  \
             cat(\"Wrote \", path, \"\\n\", sep = \"\")\n}})"
        ),
    ))
}

/// The two halves of [`apa_file_parts`] with `path` between them, as an R string.
pub fn with_path(before: &str, after: &str, path: &str) -> String {
    format!("{before}{}{after}", r_string(&path.replace('\\', "/")))
}

/// What the model predicts at these settings: the average outcome of cars
/// like this with its 95% interval, and the interval for one car like this.
pub fn what_if(fit: Fit, values: &[(&str, f64)]) -> Option<String> {
    what_if_dropped(fit, values, &[])
}

/// [`what_if`] for a model with terms R dropped as redundant (N3): they are
/// set at their means in the rows used, and the prediction leaves them out.
pub fn what_if_dropped(fit: Fit, values: &[(&str, f64)], dropped: &[&str]) -> Option<String> {
    let line = line(fit)?;
    if values.is_empty()
        || values
            .iter()
            .any(|(n, v)| !is_syntactic(n) || !v.is_finite())
        || dropped.iter().any(|d| !is_syntactic(d))
    {
        return None;
    }
    let new: Vec<String> = values
        .iter()
        .take(MAX_NAMES)
        .map(|(n, v)| format!("{n} = {}", r_num(*v)))
        .chain(dropped.iter().map(|d| format!("{d} = mean(mf${d})")))
        .collect();
    let mf = if dropped.is_empty() {
        ""
    } else {
        "  mf <- stats::model.frame(fit)\n"
    };
    let note = dropped_comment(dropped);
    let average = predict_call(dropped, "fit, new, interval = \"confidence\"");
    let one = predict_call(dropped, "fit, new, interval = \"prediction\"");
    Some(format!(
        "local({{\n{line}{mf}{note}  \
         new <- data.frame({})\n  \
         cat(\"The average outcome at these settings, with its 95% interval\\n\")\n  \
         print({average})\n  \
         cat(\"\\nOne case at these settings, with its 95% interval\\n\")\n  \
         print({one})\n}})",
        new.join(", ")
    ))
}

/// `predict()` with the model's own call `args`; when R dropped terms as
/// redundant, without its warning about a rank-deficient fit, which says
/// nothing here: a dropped term's slope is 0, so its value changes nothing.
fn predict_call(dropped: &[&str], args: &str) -> String {
    if dropped.is_empty() {
        format!("stats::predict({args})")
    } else {
        format!("suppressWarnings(stats::predict({args}))")
    }
}

/// A comment line naming the dropped terms, or nothing.
fn dropped_comment(dropped: &[&str]) -> String {
    match dropped {
        [] => String::new(),
        [one] => {
            format!("  # {one} was dropped as redundant: held at its average, it changes nothing\n")
        }
        many => format!(
            "  # {} were dropped as redundant: held at their averages, they change nothing\n",
            many.join(", ")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIT: Fit = Fit {
        object: "fit",
        call: "lm(formula = mpg ~ wt + hp + drat, data = mtcars)",
        data: "mtcars",
    };

    #[test]
    fn each_picture_names_the_model_and_draws_with_base_r() {
        let code = coef_plot(FIT, true, "mpg").unwrap_or_default();
        assert!(code.starts_with("local({\n  fit <- fit\n"), "{code}");
        assert!(code.contains("k <- apply(X, 2, stats::sd) / stats::sd(y)"));
        assert!(code.contains("graphics::dotchart"));
        let own = coef_plot(FIT, false, "mpg").unwrap_or_default();
        assert!(!own.contains("apply(X"));
        assert!(own.contains("in its own units"));
        assert_eq!(coef_plot(Fit::default(), true, "mpg"), None);

        let code = predicted_plot(FIT, "wt", &["hp", "drat"], "mpg").unwrap_or_default();
        assert!(code.contains("data.frame(wt = seq(min(mf$wt), max(mf$wt), length.out = 50),"));
        assert!(code.contains("hp = mean(mf$hp)"), "{code}");
        assert!(code.contains("interval = \"confidence\""));
        assert_eq!(predicted_plot(FIT, "bad name", &[], "mpg"), None);
        assert_eq!(predicted_plot(FIT, "wt", &["bad name"], "mpg"), None);

        assert!(residuals_plot(FIT)
            .unwrap_or_default()
            .contains("stats::rstandard(fit)"));
    }

    #[test]
    fn the_table_and_the_prediction_are_written_out() {
        let code = apa_table(FIT, &[("wt", "Weight (1,000 lb)"), ("hp", "hp")]).unwrap_or_default();
        assert!(code.contains("labels <- c(\"wt\" = \"Weight (1,000 lb)\", \"hp\" = \"hp\")"));
        assert_eq!(apa_table(FIT, &[]), None);
        let code = what_if(FIT, &[("wt", 3.0), ("hp", 150.5), ("drat", 3.6)]).unwrap_or_default();
        assert!(code.contains("new <- data.frame(wt = 3, hp = 150.5, drat = 3.6)"));
        assert!(code.contains("interval = \"prediction\""));
        assert_eq!(what_if(FIT, &[("wt", f64::NAN)]), None);
        assert_eq!(what_if(FIT, &[("a b", 1.0)]), None);
        assert_eq!(r_num(-0.0000001), "0");
        assert_eq!(r_num(2.5), "2.5");
    }

    #[test]
    fn the_table_is_saved_as_csv_and_as_word_from_the_same_numbers() {
        let labels = [("wt", "Weight (1,000 lb)"), ("hp", "hp")];
        let table = apa_table(FIT, &labels).unwrap_or_default();
        let csv = apa_file(FIT, &labels, "C:\\Users\\me\\t.csv", "csv").unwrap_or_default();
        let docx = apa_file(FIT, &labels, "t.docx", "docx").unwrap_or_default();
        // the table is built by the same lines as the one the card prints
        let build = apa_build(&labels).unwrap_or_default();
        for code in [&table, &csv, &docx] {
            assert!(code.contains(&build), "{code}");
            assert!(code.starts_with("local({\n  fit <- fit\n"), "{code}");
        }
        assert!(csv.contains("path <- \"C:/Users/me/t.csv\"\n"), "{csv}");
        assert!(csv.contains("sprintf(\"%.5f\", pmin(cf[, 4], 1))"), "{csv}");
        assert!(csv.contains("\"< .00001\""), "{csv}");
        assert!(csv.contains("write.csv(out, path, row.names = FALSE, fileEncoding = \"UTF-8\")"));
        assert!(!csv.contains("flextable"));
        assert!(
            docx.contains("flextable::save_as_docx(ft, path = path)"),
            "{docx}"
        );
        assert!(docx.contains("requireNamespace(pkg, quietly = TRUE)"));
        assert!(docx.contains("Saving as Word needs the R package"));
        // in a browser the two packages are fetched, and zip and xml2 loaded first; a desktop R is never asked to install
        assert!(docx.contains("if (!nzchar(system.file(package = pkg))) webr::install(pkg)"));
        assert!(docx
            .contains("for (pkg in c(\"zip\", \"xml2\")) try(loadNamespace(pkg), silent = TRUE)"));
        assert!(!docx.contains("install.packages(pkg") && !csv.contains("webr"));
        assert!(docx.contains("add_footer_lines(ft, note)"));
        assert!(docx.contains("file.size(path)") && docx.ends_with("\n})"));
        assert_eq!(apa_file(FIT, &labels, "t.xlsx", "xlsx"), None);
        assert_eq!(apa_file(FIT, &[], "t.csv", "csv"), None);
        assert_eq!(apa_file(Fit::default(), &labels, "t.csv", "csv"), None);
    }

    #[test]
    fn a_picture_is_saved_through_a_device_that_always_closes() {
        let code = to_file("plot(1)", "C:\\Users\\me\\a.png", "png").unwrap_or_default();
        assert!(
            code.starts_with("grDevices::png(\"C:/Users/me/a.png\""),
            "{code}"
        );
        assert!(code.ends_with("finally = grDevices::dev.off())"));
        assert!(to_file("plot(1)", "a.pdf", "pdf")
            .unwrap_or_default()
            .contains("grDevices::pdf(\"a.pdf\""));
        assert_eq!(to_file("plot(1)", "a.svg", "svg"), None);
    }
}
