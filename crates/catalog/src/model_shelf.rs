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
            format!("Change in {outcome}, in standard deviations, per standard deviation of the predictor"),
        )
    } else {
        (
            "",
            format!("Change in {outcome}, in its own units, per unit of the predictor"),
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
         main = \"Coefficients with 95% intervals\")\n  \
         graphics::abline(v = 0, lty = 2)\n  \
         graphics::segments(ci[, 1], seq_along(b), ci[, 2], seq_along(b))\n}})",
        r_string(&xlab)
    ))
}

/// The predicted outcome along `var`, the other predictors held at their
/// means, with the 95% confidence band of the average.
pub fn predicted_plot(fit: Fit, var: &str, others: &[&str], outcome: &str) -> Option<String> {
    let line = line(fit)?;
    if !is_syntactic(var) || others.iter().any(|o| !is_syntactic(o)) {
        return None;
    }
    let held: String = others
        .iter()
        .take(MAX_NAMES)
        .map(|o| format!(",\n    {o} = mean(mf${o})"))
        .collect();
    Some(format!(
        "local({{\n{line}  \
         mf <- stats::model.frame(fit)\n  \
         new <- data.frame({var} = seq(min(mf${var}), max(mf${var}), length.out = {CURVE_POINTS}){held})\n  \
         p <- stats::predict(fit, new, interval = \"confidence\")\n  \
         graphics::plot(new${var}, p[, \"fit\"], type = \"l\", lwd = 2, ylim = range(p),\n    \
         xlab = {}, ylab = {}, main = \"Predicted outcome, the other predictors at their means\")\n  \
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
         graphics::plot(x, r, pch = 19, xlab = \"Fitted values\", ylab = \"Standardized residuals\",\n    \
         main = \"Residuals vs fitted\")\n  \
         graphics::abline(h = 0, lty = 2)\n  \
         graphics::lines(stats::lowess(x, r), col = \"red\")\n}})"
    ))
}

/// A table for a paper: b with stars, SE and the standardized β of each
/// slope, then the note. `labels` is each predictor's name and the words the
/// table shows for it. The words match [`rcraft_engine`]'s table text.
pub fn apa_table(fit: Fit, labels: &[(&str, &str)]) -> Option<String> {
    let line = line(fit)?;
    let names: Vec<String> = labels
        .iter()
        .take(MAX_NAMES)
        .map(|(n, l)| format!("{} = {}", r_string(n), r_string(l)))
        .collect();
    if names.is_empty() {
        return None;
    }
    Some(format!(
        "local({{\n{line}  \
         s <- summary(fit)\n  \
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
         cat(\"Table 1\\n\\n\")\n  \
         print(out, row.names = FALSE, right = FALSE)\n  \
         cat(sprintf(\"\\nNote. N = %d. R\\u00b2 = %s. * p < .05. ** p < .01. *** p < .001.\\n\",\n    \
         length(stats::residuals(fit)), sub(\"^0\\\\.\", \".\", sprintf(\"%.2f\", s$r.squared))))\n}})",
        names.join(", ")
    ))
}

/// What the model predicts at these settings: the average outcome of cars
/// like this with its 95% interval, and the interval for one car like this.
pub fn what_if(fit: Fit, values: &[(&str, f64)]) -> Option<String> {
    let line = line(fit)?;
    if values.is_empty()
        || values
            .iter()
            .any(|(n, v)| !is_syntactic(n) || !v.is_finite())
    {
        return None;
    }
    let new: Vec<String> = values
        .iter()
        .take(MAX_NAMES)
        .map(|(n, v)| format!("{n} = {}", r_num(*v)))
        .collect();
    Some(format!(
        "local({{\n{line}  \
         new <- data.frame({})\n  \
         cat(\"The average outcome at these settings, with its 95% interval\\n\")\n  \
         print(stats::predict(fit, new, interval = \"confidence\"))\n  \
         cat(\"\\nOne case at these settings, with its 95% interval\\n\")\n  \
         print(stats::predict(fit, new, interval = \"prediction\"))\n}})",
        new.join(", ")
    ))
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
