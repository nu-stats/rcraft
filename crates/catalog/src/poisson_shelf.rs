//! P8.7o Poisson step 3: the Visualizations shelf of a Poisson model in
//! Results, the counterpart of [`crate::logit_shelf`] for `glm(..., family =
//! poisson)` with the log link: the R each tile adds to the Script, run as a
//! command from the shelf and shown in Results with its code, so it can be
//! copied and run in plain R. All of it is base R: no package to install,
//! except the Word file of the table (`flextable` and `officer`, checked for
//! first). The model is the object `summary()` was given, or its call run
//! again (see [`crate::model_checks`]).
//!
//! The expected count is worked out on the log scale, from the coefficients
//! and their covariance, as `predict(fit, new, type = "link", se.fit = TRUE)`
//! gives it, and turned into counts at the end. It is not `predict()` itself
//! because `predict()` asks for the offset's variables in the new rows. A
//! model with an offset is drawn as a rate: the offset is left out, which is
//! the expected count for one unit of exposure (the offset set to 0), and
//! the counts seen are each row's count over its own exposure. A plain
//! numeric predictor's coefficient has its own name, so the design row is
//! the predictors' values after a 1.
//!
//! A negative binomial model (`MASS::glm.nb`, P8.7o negative binomial step 3)
//! has the same code: `coef()` and `vcov()` are the model's own (theta held
//! at its estimate), and only the single case's range (`qnbinom` with
//! `fit$theta`) and the table's note (theta) differ.

use rcraft_rcodegen::{is_syntactic, r_string};

use crate::logit_shelf::{
    file_parts, named_words, r_num, ratio_plot, RatioWords, Scale, CURVE_POINTS, LINE_COLORS,
    MAX_NAMES,
};
use crate::model_checks::Fit;

/// The rate-ratio plot: each predictor's rate ratio for one step of it, with
/// its likely range, on a log scale balanced about 1 with its ticks in words, the line at 1 marked
/// "no change", "fewer" to its left and "more" to its right, and at the right
/// of each row the change in words ("55% fewer") with its likely range. With an
/// offset (`rates`) the model describes rates, so the words say "rate" in
/// place of "count".
pub fn rate_plot(fit: Fit, scale: Scale, labels: &[(&str, &str)], rates: bool) -> Option<String> {
    let (axis, noun, title) = if rates {
        (
            "How the expected rate changes, per step",
            "rate",
            "How the expected rate changes, with likely ranges",
        )
    } else {
        (
            "How the expected count changes, per step",
            "count",
            "How the expected count changes, with likely ranges",
        )
    };
    ratio_plot(
        fit,
        scale,
        labels,
        RatioWords {
            axis,
            noun,
            lower: "fewer",
            higher: "more",
            title,
        },
    )
}

/// What a count picture needs to work out an expected count at new rows: the
/// coefficients and their covariance (without an aliased one), no offset (so
/// one unit of exposure, a rate, when the model has one), and a function giving the linear
/// predictor and its standard error for a data frame of the predictors.
const EXPECT: &str = "  b <- stats::coef(fit)\n  \
     b <- b[!is.na(b)]\n  \
     V <- stats::vcov(fit)[names(b), names(b), drop = FALSE]\n  \
     z <- stats::qnorm(0.975)\n  \
     expect <- function(new) {\n    \
     X <- cbind(`(Intercept)` = 1, as.matrix(new))[, names(b), drop = FALSE]\n    \
     list(fit = drop(X %*% b), se = sqrt(rowSums((X %*% V) * X)))\n  }\n";

/// The expected count (a rate per unit of exposure when the model has an
/// offset) along `var`, the other predictors held at their means, with its 95%
/// band, and the counts (or rates) seen as dots when `dots` (few rows).
pub fn count_plot(
    fit: Fit,
    var: &str,
    others: &[&str],
    labels: (&str, &str),
    dots: bool,
) -> Option<String> {
    let line = fit.line()?;
    if !is_syntactic(var) || others.iter().any(|o| !is_syntactic(o)) {
        return None;
    }
    let held: String = others
        .iter()
        .take(MAX_NAMES)
        .map(|o| format!(",\n    {o} = mean(mf${o})"))
        .collect();
    let (x_label, y_label) = labels;
    let (top, seen) = if dots {
        (
            "max(hi, seen)",
            format!("  graphics::points(mf${var}, seen, col = \"gray50\")\n"),
        )
    } else {
        ("max(hi)", String::new())
    };
    Some(format!(
        "local({{\n{line}{EXPECT}  \
         mf <- stats::model.frame(fit)\n  \
         new <- data.frame({var} = seq(min(mf${var}), max(mf${var}), length.out = {CURVE_POINTS}){held})\n  \
         p <- expect(new)\n  \
         mu <- exp(p$fit)\n  \
         lo <- exp(p$fit - z * p$se)\n  \
         hi <- exp(p$fit + z * p$se)\n  \
         seen <- if (is.null(fit$offset)) fit$y else fit$y / exp(fit$offset)\n  \
         graphics::plot(new${var}, mu, type = \"l\", lwd = 2, ylim = c(0, {top}),\n    \
         xlab = {}, ylab = {}, main = \"The expected count, the other things in the model at their averages\")\n  \
         graphics::lines(new${var}, lo, lty = 2)\n  \
         graphics::lines(new${var}, hi, lty = 2)\n\
         {seen}}})",
        r_string(x_label),
        r_string(y_label)
    ))
}

/// The expected count along `along`, one line for each of `levels` of `by`
/// (its value and the words in the key), the other predictors at their means
/// (a rate per unit of exposure when the model has an offset), each with its
/// 95% band.
pub fn levels_plot(
    fit: Fit,
    along: &str,
    by: &str,
    levels: &[(f64, &str)],
    others: &[&str],
    labels: (&str, &str, &str),
) -> Option<String> {
    let line = fit.line()?;
    if !is_syntactic(along)
        || !is_syntactic(by)
        || along == by
        || others.iter().any(|o| !is_syntactic(o))
        || levels.is_empty()
        || levels.len() > 5
        || levels.iter().any(|(v, _)| !v.is_finite())
    {
        return None;
    }
    let (x_label, y_label, key) = labels;
    let at: Vec<String> = levels.iter().map(|(v, _)| r_num(*v)).collect();
    let words: Vec<String> = levels.iter().map(|(_, w)| r_string(w)).collect();
    let held: String = others
        .iter()
        .take(MAX_NAMES)
        .map(|o| format!(", {o} = mean(mf${o})"))
        .collect();
    Some(format!(
        "local({{\n{line}{EXPECT}  \
         mf <- stats::model.frame(fit)\n  \
         x <- seq(min(mf${along}), max(mf${along}), length.out = {CURVE_POINTS})\n  \
         at <- c({})\n  \
         key <- c({})\n  \
         cols <- {LINE_COLORS}[seq_along(at)]\n  \
         lines <- lapply(at, function(v) {{\n    \
         p <- expect(data.frame({along} = x, {by} = v{held}))\n    \
         list(mu = exp(p$fit), lo = exp(p$fit - z * p$se), hi = exp(p$fit + z * p$se))\n  }})\n  \
         graphics::plot(range(x), c(0, max(vapply(lines, function(l) max(l$hi), 0))), type = \"n\",\n    \
         xlab = {}, ylab = {}, main = \"The expected count at chosen levels, the other things in the model at their averages\")\n  \
         for (i in seq_along(at)) {{\n    \
         l <- lines[[i]]\n    \
         graphics::polygon(c(x, rev(x)), c(l$lo, rev(l$hi)), col = grDevices::adjustcolor(cols[i], 0.15), border = NA)\n    \
         graphics::lines(x, l$mu, lwd = 2, lty = i, col = cols[i])\n  \
         }}\n  \
         graphics::legend(\"topleft\", legend = key, title = {}, lty = seq_along(at), lwd = 2,\n    \
         col = cols, bty = \"n\")\n}})",
        at.join(", "),
        words.join(", "),
        r_string(x_label),
        r_string(y_label),
        r_string(key)
    ))
}

/// The R that builds the table for a paper of a Poisson model: `out`, a data
/// frame of each slope's rate ratio, z, p and 95% interval, and `note`. The
/// numbers are written by the rules the window uses: a rate ratio of 1 or
/// more to two decimals (three when any slope's is within a tenth of 1), a
/// smaller one to two significant digits and at least as many decimals; z to
/// two decimals with a true minus sign; p to three decimals without the
/// leading zero, "< .001" below that. `offset_note` is the sentence the note
/// ends with when the model has an offset (or empty). `negbin` adds theta and
/// its standard error to the note, as `summary()` of a `glm.nb` model gives
/// them.
fn table_build(labels: &[(&str, &str)], offset_note: &str, negbin: bool) -> Option<String> {
    let labels = named_words(labels)?;
    let offset_note = r_string(offset_note);
    let theta = if negbin {
        "  theta <- if (is.finite(s$SE.theta)) sprintf(\" \\u03b8 = %.2f (SE = %.2f).\", s$theta, s$SE.theta) else sprintf(\" \\u03b8 = %.2f.\", s$theta)\n"
    } else {
        "  theta <- \"\"\n"
    };
    Some(format!(
        "  s <- summary(fit)\n  \
         cf <- stats::coef(s)\n  \
         cf <- cf[rownames(cf) != \"(Intercept)\", , drop = FALSE]\n  \
         z <- stats::qnorm(0.975)\n  \
         labels <- {labels}\n  \
         pl <- if (any(abs(exp(cf[, 1]) - 1) < 0.1)) 3L else 2L\n  \
         rrtext <- function(x) ifelse(is.finite(x) & x > 0,\n    \
         sprintf(\"%.*f\", as.integer(ifelse(x >= 1, pl, pmin(12, pmax(pl, 1 - floor(log10(x)))))), x), \"NA\")\n  \
         ptext <- function(p) ifelse(p < 0.001, \"< .001\", sub(\"^0\", \"\", sprintf(\"%.3f\", p)))\n  \
         out <- data.frame(Predictor = unname(labels[rownames(cf)]), RR = rrtext(exp(cf[, 1])),\n    \
         z = sub(\"-\", \"\\u2212\", sprintf(\"%.2f\", cf[, 3])), p = ptext(cf[, 4]),\n    \
         CI = paste0(\"[\", rrtext(exp(cf[, 1] - z * cf[, 2])), \", \", rrtext(exp(cf[, 1] + z * cf[, 2])), \"]\"))\n  \
         names(out)[5] <- \"95% CI\"\n  \
{theta}  \
         lr <- s$null.deviance - s$deviance\n  \
         lrdf <- s$df.null - s$df.residual\n  \
         lrp <- stats::pchisq(lr, lrdf, lower.tail = FALSE)\n  \
         note <- sprintf(\"Note. N = %d. \\u03c7\\u00b2(%d) = %.2f, p %s. RR = rate ratio for one unit more of the predictor; CI = confidence interval.%s%s\",\n    \
         length(s$deviance.resid), as.integer(lrdf), lr,\n    \
         ifelse(lrp < 0.001, \"< .001\", paste(\"=\", sub(\"^0\", \"\", sprintf(\"%.3f\", lrp)))), theta, {offset_note})\n\
         {lost}",
        lost = crate::logit_shelf::NOT_ESTIMABLE
    ))
}

/// A table for a paper: the rate ratio, z, p and 95% interval of each slope,
/// then the note.
pub fn rate_table(
    fit: Fit,
    labels: &[(&str, &str)],
    offset_note: &str,
    negbin: bool,
) -> Option<String> {
    let line = fit.line()?;
    let build = table_build(labels, offset_note, negbin)?;
    Some(format!(
        "local({{\n{line}{build}  \
         cat(\"Table 1\\n\\n\")\n  \
         print(out, row.names = FALSE, right = FALSE)\n  \
         cat(\"\\n\", note, \"\\n\", sep = \"\")\n}})"
    ))
}

/// The code of [`rate_table`] written to a `csv` or `docx` file, before and
/// after the file's path (see [`crate::model_shelf::with_path`]).
pub fn rate_file_parts(
    fit: Fit,
    labels: &[(&str, &str)],
    offset_note: &str,
    negbin: bool,
    ext: &str,
) -> Option<(String, String)> {
    file_parts(fit, &table_build(labels, offset_note, negbin)?, ext)
}

/// The expected count at these settings (for one unit of exposure when the
/// model has an offset), with the 95% interval of the average count and the
/// range 95% of single cases fall in, from a Poisson distribution with the
/// expected count as its mean (`qpois`). `note` is words for the heading about
/// the exposure (or empty). With `negbin` the range comes from a negative
/// binomial distribution with the model's theta (`qnbinom`), as R draws it.
pub fn count_if(fit: Fit, values: &[(&str, f64)], note: &str, negbin: bool) -> Option<String> {
    let line = fit.line()?;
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
    let head = r_string(&format!(
        "The expected count at these settings{note}, with the 95% interval of the average and the range of counts 95% of single cases fall in (if the counts spread {})",
        if negbin {
            "as a negative binomial model says, with its theta"
        } else {
            "as a Poisson model says"
        }
    ));
    let (lo, hi) = if negbin {
        (
            "stats::qnbinom(0.025, size = fit$theta, mu = mu)",
            "stats::qnbinom(0.975, size = fit$theta, mu = mu)",
        )
    } else {
        ("stats::qpois(0.025, mu)", "stats::qpois(0.975, mu)")
    };
    Some(format!(
        "local({{\n{line}{EXPECT}  \
         new <- data.frame({})\n  \
         p <- expect(new)\n  \
         mu <- exp(unname(p$fit))\n  \
         out <- c(mu, exp(unname(p$fit - z * p$se)), exp(unname(p$fit + z * p$se)),\n    \
         {lo}, {hi})\n  \
         names(out) <- c(\"expected count\", \"average, lower 95%\", \"average, upper 95%\",\n    \
         \"single case, fewest\", \"single case, most\")\n  \
         cat({head}, \"\\n\", sep = \"\")\n  \
         print(round(out, 2))\n}})",
        new.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIT: Fit = Fit {
        object: "fit",
        call: "glm(formula = carb ~ wt + hp, family = poisson, data = mtcars)",
        data: "mtcars",
    };
    const LABELS: [(&str, &str); 2] = [("wt", "Weight (1,000 lb)"), ("hp", "Horsepower")];

    #[test]
    fn the_rate_ratios_are_drawn_per_step_on_a_log_scale() {
        let sd = rate_plot(FIT, Scale::Sd, &LABELS, false).unwrap_or_default();
        assert!(sd.starts_with("local({\n  fit <- fit\n"), "{sd}");
        assert!(sd.contains("xlab = \"How the expected count changes, per step\""));
        assert!(sd.contains("fewer   ") && sd.contains("   more"));
        assert!(sd.contains("log = \"x\"") && sd.contains("\"no change\""));
        assert!(sd.contains("How the expected count changes, with likely ranges"));
        let rates = rate_plot(FIT, Scale::Sd, &LABELS, true).unwrap_or_default();
        assert!(
            rates.contains("How the expected rate changes, per step") && rates.contains("fewer   ")
        );
        assert_eq!(rate_plot(FIT, Scale::Sd, &[], false), None);
        assert_eq!(rate_plot(Fit::default(), Scale::Unit, &LABELS, false), None);
    }

    #[test]
    fn the_count_is_worked_out_from_the_coefficients_with_the_offset_fixed() {
        let code =
            count_plot(FIT, "wt", &["hp"], ("Weight", "Expected count"), true).unwrap_or_default();
        assert!(
            !code.contains("median(fit$offset)") && code.contains("list(fit = drop(X %*% b), se")
        );
        assert!(
            code.contains("seen <- if (is.null(fit$offset)) fit$y else fit$y / exp(fit$offset)")
        );
        assert!(code.contains("data.frame(wt = seq(min(mf$wt), max(mf$wt), length.out = 50),\n    hp = mean(mf$hp))"), "{code}");
        assert!(code.contains("ylim = c(0, max(hi, seen))"));
        assert!(code.contains("graphics::points(mf$wt, seen"));
        let bare =
            count_plot(FIT, "wt", &["hp"], ("Weight", "Expected count"), false).unwrap_or_default();
        assert!(!bare.contains("graphics::points") && bare.contains("ylim = c(0, max(hi))"));
        assert_eq!(count_plot(FIT, "a b", &[], ("", ""), false), None);
        let lv = levels_plot(
            FIT,
            "wt",
            "hp",
            &[(78.1, "low 78"), (146.7, "mean 147")],
            &[],
            ("Weight", "Count", "Horsepower"),
        )
        .unwrap_or_default();
        assert!(lv.contains("at <- c(78.1, 146.7)"), "{lv}");
        assert!(lv.contains("expect(data.frame(wt = x, hp = v))"), "{lv}");
        assert_eq!(
            levels_plot(FIT, "wt", "wt", &[(1.0, "a")], &[], ("", "", "")),
            None
        );
    }

    #[test]
    fn the_table_and_the_prediction_are_written_out() {
        let t = rate_table(FIT, &LABELS, "", false).unwrap_or_default();
        assert!(t.contains("names(out)[5] <- \"95% CI\""));
        assert!(t.contains("RR = rate ratio for one unit more of the predictor"));
        let (before, after) = rate_file_parts(FIT, &LABELS, "", false, "csv").unwrap_or_default();
        assert!(before.ends_with("path <- ") && after.contains("write.csv"));
        assert_eq!(rate_file_parts(FIT, &LABELS, "", false, "xlsx"), None);
        let c = count_if(FIT, &[("wt", 3.0), ("hp", 150.0)], "", false).unwrap_or_default();
        assert!(c.contains("new <- data.frame(wt = 3, hp = 150)"));
        assert!(c.contains("stats::qpois(0.025, mu)"));
        assert_eq!(count_if(FIT, &[("wt", f64::NAN)], "", false), None);
        assert_eq!(count_if(FIT, &[], "", false), None);
    }

    #[test]
    fn a_negative_binomial_models_range_uses_its_theta_and_its_note_says_theta() {
        let c = count_if(FIT, &[("wt", 3.0)], "", true).unwrap_or_default();
        assert!(
            c.contains("stats::qnbinom(0.025, size = fit$theta, mu = mu)"),
            "{c}"
        );
        assert!(c.contains("stats::qnbinom(0.975, size = fit$theta, mu = mu)"));
        assert!(
            !c.contains("qpois") && c.contains("a negative binomial model says, with its theta")
        );
        let t = rate_table(FIT, &LABELS, "", true).unwrap_or_default();
        assert!(t.contains("s$theta, s$SE.theta"), "{t}");
        let p = rate_table(FIT, &LABELS, "", false).unwrap_or_default();
        assert!(p.contains("theta <- \"\"") && !p.contains("s$SE.theta"));
    }
}
