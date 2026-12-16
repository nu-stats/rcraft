//! P8.7o step 3: the Visualizations shelf of a logistic model in Results, the
//! counterpart of [`crate::model_shelf`] for `glm(..., family = binomial)`
//! with the logit link: the R each tile adds to the Script, run as a command
//! from the shelf and shown in Results with its code, so it can be copied and
//! run in plain R. All of it is base R: no package to install, except the
//! Word file of the table (`flextable` and `officer`, checked for first). The
//! model is the object `summary()` was given, or its call run again (see
//! [`crate::model_checks`]). Intervals are Wald 95% intervals, the estimate
//! plus or minus `qnorm(0.975)` standard errors, worked on the log-odds scale
//! and turned into chances or odds ratios at the end, as the window draws
//! them.

use rcraft_rcodegen::{is_syntactic, r_string};

use crate::model_checks::Fit;

/// Most predictors one picture or table names.
pub(crate) const MAX_NAMES: usize = 30;
/// Points along a curve, as in [`crate::model_shelf::CURVE_POINTS`].
pub const CURVE_POINTS: usize = crate::model_shelf::CURVE_POINTS;
/// The lines' colors in "Chance at chosen levels", in order.
pub(crate) const LINE_COLORS: &str =
    "c(\"#257de0\", \"#f47230\", \"#00a888\", \"#6a4ce2\", \"#ec4647\")";

/// A number as R code: up to six decimals, no trailing zeros.
pub(crate) fn r_num(x: f64) -> String {
    let text = format!("{x:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-" || text == "-0" {
        "0".into()
    } else {
        text.to_string()
    }
}

/// A named character vector: `c("wt" = "Weight", ...)`.
pub(crate) fn named_words(pairs: &[(&str, &str)]) -> Option<String> {
    let items: Vec<String> = pairs
        .iter()
        .take(MAX_NAMES)
        .map(|(n, l)| format!("{} = {}", r_string(n), r_string(l)))
        .collect();
    (!items.is_empty()).then(|| format!("c({})", items.join(", ")))
}

/// What one step of a predictor is, for the odds ratios.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale<'a> {
    /// One standard deviation of the predictor in the rows used.
    Sd,
    /// One unit, as R gives the odds ratio.
    Unit,
    /// A step for each predictor, by name.
    Each(&'a [(&'a str, f64)]),
}

/// The odds-ratio plot: each predictor's odds ratio for one step of it, with
/// its 95% interval, on a log scale balanced about 1 with its ticks in words
/// ("¼ the odds", "half", "same", "double", "4 times"), the line at 1 marked
/// "no change", "lower odds" to its left and "higher odds" to its right, and
/// at the right of each row the change in words with its likely range.
/// `labels` is each predictor's name and the words beside its row.
pub fn odds_plot(fit: Fit, scale: Scale, labels: &[(&str, &str)]) -> Option<String> {
    ratio_plot(
        fit,
        scale,
        labels,
        RatioWords {
            axis: "How the odds change, per step",
            noun: "odds",
            lower: "lower odds",
            higher: "higher odds",
            title: "Odds ratios with 95% intervals",
        },
    )
}

/// The words round a ratio plot: the axis, what either side of 1 means, the
/// title.
#[derive(Clone, Copy, Debug)]
pub struct RatioWords<'a> {
    pub axis: &'a str,
    /// What the ratio multiplies, in words: "odds", "count".
    pub noun: &'a str,
    pub lower: &'a str,
    pub higher: &'a str,
    pub title: &'a str,
}

/// [`odds_plot`] with its own words, for the rate-ratio plot of a Poisson
/// model: the same figure, the same log scale.
pub fn ratio_plot(
    fit: Fit,
    scale: Scale,
    labels: &[(&str, &str)],
    words: RatioWords,
) -> Option<String> {
    let line = fit.line()?;
    let noun = r_string(words.noun);
    let (axis, lower, higher, title) = (
        r_string(words.axis),
        r_string(&format!("{}   ", words.lower)),
        r_string(&format!("   {}", words.higher)),
        r_string(words.title),
    );
    let labels = named_words(labels)?;
    let k = match scale {
        Scale::Sd => {
            "  k <- apply(stats::model.matrix(fit)[, rownames(s), drop = FALSE], 2, stats::sd)\n"
                .to_string()
        }
        Scale::Unit => "  k <- rep(1, nrow(s))\n".to_string(),
        Scale::Each(steps) => {
            if steps.is_empty() || steps.iter().any(|(_, v)| !(v.is_finite() && *v > 0.0)) {
                return None;
            }
            let items: Vec<String> = steps
                .iter()
                .take(MAX_NAMES)
                .map(|(n, v)| format!("{} = {}", r_string(n), r_num(*v)))
                .collect();
            format!("  k <- c({})[rownames(s)]\n", items.join(", "))
        }
    };
    Some(format!(
        "local({{\n{line}  \
         s <- stats::coef(summary(fit))\n  \
         s <- s[rownames(s) != \"(Intercept)\", , drop = FALSE]\n\
         {k}  \
         z <- stats::qnorm(0.975)\n  \
         b <- s[, 1] * k\n  \
         or <- exp(b)\n  \
         ci <- pmax(exp(cbind(s[, 1] - z * s[, 2], s[, 1] + z * s[, 2]) * k), 1e-300)\n  \
         labels <- {labels}\n  \
         noun <- {noun}\n  \
         o <- order(abs(b))\n  \
         or <- or[o]\n  ci <- ci[o, , drop = FALSE]\n  \
         reach <- max(abs(log(c(ci, or))))\n  \
         ends <- c(2, 4, 10, 10^(2:12))\n  \
         end <- ends[log(ends) >= reach - log(1.1)][1]\n  \
         if (is.na(end)) end <- 1e12\n  \
         if (end <= 10) {{\n    \
         at <- c(0.1, 0.25, 0.5, 1, 2, 4, 10)\n    \
         words <- c(\"a tenth\", \"\\u00bc\", \"half\", \"same\", \"double\", \"4 times\", \"10 times\")\n    \
         keep <- at >= 1 / end - 1e-9 & at <= end + 1e-9\n    \
         at <- at[keep]\n    words <- words[keep]\n  \
         }} else {{\n    \
         e <- seq(-round(log10(end)), round(log10(end)))\n    \
         at <- 10^e\n    \
         big <- format(10^abs(e), big.mark = \",\", scientific = FALSE, trim = TRUE)\n    \
         words <- ifelse(e == 0, \"same\", ifelse(e == -1, \"a tenth\", ifelse(e < 0, paste0(\"1/\", big), paste(big, \"times\"))))\n  \
         }}\n  \
         if (words[1] %in% c(\"\\u00bc\", \"half\")) words[1] <- paste(words[1], \"the\", noun)\n  \
         pct <- function(v) {{\n    \
         v <- abs(v - 1) * 100\n    \
         if (v < 1) sub(\"\\\\.?0+$\", \"\", sprintf(\"%.1f\", v)) else sprintf(\"%.0f\", v)\n  \
         }}\n  \
         tms <- function(v) sub(\"\\\\.?0+$\", \"\", sprintf(\"%.1f\", v))\n  \
         counts <- identical(noun, \"count\")\n  \
         hg <- if (counts) \"more\" else \"higher\"\n  \
         lw <- if (counts) \"fewer\" else \"lower\"\n  \
         tail <- if (counts) \"\" else paste0(\" \", noun)\n  \
         said <- function(x) if (x >= 2) paste(tms(x), \"times the\", noun) else if (x >= 1)\n    \
         paste0(pct(x), \"% \", hg, tail) else paste0(pct(x), \"% \", lw, tail)\n  \
         likely <- function(x, lo, hi) if (hi < 1) paste0(\"likely \", pct(hi), \"% to \", pct(lo), \"% \", lw) else\n    \
         if (lo > 1 && x >= 2) paste0(\"likely \", tms(lo), \" to \", tms(hi), \" times the \", noun) else\n    \
         if (lo > 1) paste0(\"likely \", pct(lo), \"% to \", pct(hi), \"% \", hg) else\n    \
         paste0(\"likely \", pct(lo), \"% \", lw, \" to \", pct(hi), \"% \", hg)\n  \
         left <- min(30, max(6, 0.55 * max(nchar(unlist(strsplit(labels, \"\\n\", fixed = TRUE)))) + 2))\n  \
         op <- graphics::par(mar = c(5, left, 6, 14))\n  \
         on.exit(graphics::par(op), add = TRUE)\n  \
         graphics::plot(pmin(pmax(or, 1 / end), end), seq_along(or), log = \"x\", xlim = c(1 / end, end),\n    \
         ylim = c(0.5, length(or) + 0.5), pch = 19, xaxt = \"n\", yaxt = \"n\",\n    \
         xlab = {axis}, ylab = \"\")\n  \
         graphics::axis(1, at = at, labels = words)\n  \
         graphics::axis(2, at = seq_along(or), labels = labels[names(or)], las = 1, tick = FALSE)\n  \
         graphics::segments(pmax(ci[, 1], 1 / end), seq_along(or), pmin(ci[, 2], end), seq_along(or))\n  \
         graphics::abline(v = 1, lty = 2)\n  \
         graphics::mtext(\"no change\", side = 3, at = 1, line = 0.3)\n  \
         graphics::mtext({lower}, side = 3, at = 1, adj = 1, line = 1.4)\n  \
         graphics::mtext({higher}, side = 3, at = 1, adj = 0, line = 1.4)\n  \
         for (i in seq_along(or)) {{\n    \
         graphics::mtext(said(or[[i]]), side = 4, at = i + 0.12, line = 0.8, las = 1, adj = 0)\n    \
         graphics::mtext(likely(or[[i]], ci[i, 1], ci[i, 2]), side = 4, at = i - 0.18, line = 0.8,\n      \
         las = 1, adj = 0, cex = 0.75, col = \"gray40\")\n  \
         }}\n  \
         graphics::title(main = {title}, line = 3.6)\n}})"
    ))
}

/// The line that predicts the chance at `new`: `p`, on the log-odds scale
/// with its standard error.
const PREDICT: &str = "p <- stats::predict(fit, new, type = \"link\", se.fit = TRUE)";
/// A chance axis in percent, as the window draws it: up the side.
const PERCENT_Y: &str =
    "graphics::axis(2, at = seq(0, 1, 0.25), labels = paste0(seq(0, 100, 25), \"%\"), las = 1)";

/// The chance of the outcome along `var`, the other predictors held at their
/// means, with its 95% band.
pub fn chance_plot(
    fit: Fit,
    var: &str,
    others: &[&str],
    x_label: &str,
    y_label: &str,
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
    Some(format!(
        "local({{\n{line}  \
         mf <- stats::model.frame(fit)\n  \
         new <- data.frame({var} = seq(min(mf${var}), max(mf${var}), length.out = {CURVE_POINTS}){held})\n  \
         {PREDICT}\n  \
         z <- stats::qnorm(0.975)\n  \
         graphics::plot(new${var}, stats::plogis(p$fit), type = \"l\", lwd = 2, ylim = c(0, 1), yaxt = \"n\",\n    \
         xlab = {}, ylab = {}, main = \"The chance, the other things in the model at their averages\")\n  \
         graphics::lines(new${var}, stats::plogis(p$fit - z * p$se.fit), lty = 2)\n  \
         graphics::lines(new${var}, stats::plogis(p$fit + z * p$se.fit), lty = 2)\n  \
         {PERCENT_Y}\n}})",
        r_string(x_label),
        r_string(y_label)
    ))
}

/// The chance along `along`, one line for each of `levels` of `by` (its value
/// and the words in the key), the other predictors at their means, each with
/// its 95% band: the "margins" picture.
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
        "local({{\n{line}  \
         mf <- stats::model.frame(fit)\n  \
         x <- seq(min(mf${along}), max(mf${along}), length.out = {CURVE_POINTS})\n  \
         at <- c({})\n  \
         key <- c({})\n  \
         cols <- {LINE_COLORS}[seq_along(at)]\n  \
         z <- stats::qnorm(0.975)\n  \
         graphics::plot(range(x), c(0, 1), type = \"n\", yaxt = \"n\", xlab = {}, ylab = {},\n    \
         main = \"The chance at chosen levels, the other things in the model at their averages\")\n  \
         for (i in seq_along(at)) {{\n    \
         new <- data.frame({along} = x, {by} = at[i]{held})\n    \
         {PREDICT}\n    \
         band <- stats::plogis(c(p$fit - z * p$se.fit, rev(p$fit + z * p$se.fit)))\n    \
         graphics::polygon(c(x, rev(x)), band, col = grDevices::adjustcolor(cols[i], 0.15), border = NA)\n    \
         graphics::lines(x, stats::plogis(p$fit), lwd = 2, lty = i, col = cols[i])\n  \
         }}\n  \
         graphics::legend(\"topright\", legend = key, title = {}, lty = seq_along(at), lwd = 2,\n    \
         col = cols, bty = \"n\")\n  \
         {PERCENT_Y}\n}})",
        at.join(", "),
        words.join(", "),
        r_string(x_label),
        r_string(y_label),
        r_string(key)
    ))
}

/// The R that builds the table for a paper of a logistic model: `out`, a data
/// frame of each slope's odds ratio, its 95% interval, z and p, and `note`.
/// The numbers are written by the rules the window uses
/// ([`rcraft_engine`]'s table text): an odds ratio of 1 or more to two
/// decimals, a smaller one to two significant digits; z to two decimals with a
/// true minus sign; p to three decimals without the leading zero, "< .001"
/// below that.
fn table_build(labels: &[(&str, &str)]) -> Option<String> {
    let labels = named_words(labels)?;
    Some(format!(
        "  s <- summary(fit)\n  \
         cf <- stats::coef(s)\n  \
         cf <- cf[rownames(cf) != \"(Intercept)\", , drop = FALSE]\n  \
         z <- stats::qnorm(0.975)\n  \
         labels <- {labels}\n  \
         ortext <- function(x) ifelse(is.finite(x) & x > 0,\n    \
         sprintf(\"%.*f\", as.integer(ifelse(x >= 1, 2, pmin(12, 1 - floor(log10(x))))), x), \"NA\")\n  \
         ptext <- function(p) ifelse(p < 0.001, \"< .001\", sub(\"^0\", \"\", sprintf(\"%.3f\", p)))\n  \
         out <- data.frame(Predictor = unname(labels[rownames(cf)]), OR = ortext(exp(cf[, 1])),\n    \
         z = sub(\"-\", \"\\u2212\", sprintf(\"%.2f\", cf[, 3])), p = ptext(cf[, 4]),\n    \
         CI = paste0(\"[\", ortext(exp(cf[, 1] - z * cf[, 2])), \", \", ortext(exp(cf[, 1] + z * cf[, 2])), \"]\"))\n  \
         names(out)[5] <- \"95% CI\"\n  \
         lr <- s$null.deviance - s$deviance\n  \
         lrdf <- s$df.null - s$df.residual\n  \
         lrp <- stats::pchisq(lr, lrdf, lower.tail = FALSE)\n  \
         note <- sprintf(\"Note. N = %d. McFadden R\\u00b2 = %s. \\u03c7\\u00b2(%d) = %.2f, p %s. OR = odds ratio for one unit more of the predictor; CI = confidence interval.\",\n    \
         length(s$deviance.resid), sub(\"^0\", \"\", sprintf(\"%.2f\", 1 - s$deviance / s$null.deviance)),\n    \
         as.integer(lrdf), lr, ifelse(lrp < 0.001, \"< .001\", paste(\"=\", sub(\"^0\", \"\", sprintf(\"%.3f\", lrp)))))\n\
         {NOT_ESTIMABLE}"
    ))
}

/// The R that marks the rows of `out` whose estimate runs off toward
/// infinity (sweep 2026-12-15, N2) with a dash and says so in `note`: R's
/// numbers are not finite, or the standard error is over 5 for a typical
/// change (an SD of a numeric predictor, a step of 1 otherwise), as the
/// window's cards judge it. Separation, or a group with all zeros, does
/// this.
pub(crate) const NOT_ESTIMABLE: &str = "  mm <- tryCatch(stats::model.matrix(fit), error = function(e) NULL)\n  \
     cls <- attr(stats::terms(fit), \"dataClasses\")\n  \
     sdx <- vapply(rownames(cf), function(n) {\n    \
     if (is.matrix(mm) && n %in% colnames(mm) && n %in% names(cls) && identical(unname(cls[n]), \"numeric\")) stats::sd(mm[, n]) else 1\n  \
     }, 0)\n  \
     lost <- !is.finite(cf[, 1]) | !is.finite(cf[, 2]) | cf[, 2] * sdx > 5\n  \
     if (any(lost)) {\n    \
     out[lost, -1] <- \"\\u2014\"\n    \
     note <- paste(note, \"\\u2014 = not estimable: the estimate runs off toward infinity (separation, or a group with only one outcome).\")\n  \
     }\n";

/// A table for a paper: the odds ratio, its 95% interval, z and p of each
/// slope, then the note.
pub fn odds_table(fit: Fit, labels: &[(&str, &str)]) -> Option<String> {
    let line = fit.line()?;
    let build = table_build(labels)?;
    Some(format!(
        "local({{\n{line}{build}  \
         cat(\"Table 1\\n\\n\")\n  \
         print(out, row.names = FALSE, right = FALSE)\n  \
         cat(\"\\n\", note, \"\\n\", sep = \"\")\n}})"
    ))
}

/// The code of [`odds_table`] written to a `csv` or `docx` file, before and
/// after the file's path, which the window does not know until the file is
/// chosen (see [`crate::model_shelf::with_path`]).
pub fn odds_file_parts(fit: Fit, labels: &[(&str, &str)], ext: &str) -> Option<(String, String)> {
    file_parts(fit, &table_build(labels)?, ext)
}

/// The R of a table written to a `csv` or `docx` file, in two halves with the
/// file's path between them: `build` makes `out` (a data frame) and `note`,
/// as [`odds_table`]'s does. A Poisson model's table writes its file the
/// same way.
pub fn file_parts(fit: Fit, build: &str, ext: &str) -> Option<(String, String)> {
    let line = fit.line()?;
    let write = match ext {
        "csv" => "  utils::write.csv(out, path, row.names = FALSE, fileEncoding = \"UTF-8\")\n",
        "docx" => {
            "  for (pkg in c(\"flextable\", \"officer\")) {\n    \
             if (!requireNamespace(pkg, quietly = TRUE)) stop(\"Saving as Word needs the R package \", pkg,\n      \
             \", which is not installed. Install it with install.packages(\\\"\", pkg, \"\\\"), then try again.\", call. = FALSE)\n  }\n  \
             ft <- flextable::flextable(out)\n  \
             ft <- flextable::add_header_lines(ft, \"Table 1\")\n  \
             ft <- flextable::add_footer_lines(ft, note)\n  \
             ft <- flextable::autofit(ft)\n  \
             flextable::save_as_docx(ft, path = path)\n"
        }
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

/// The chance the model gives at these settings, with its 95% interval, in
/// percent.
pub fn chance_if(fit: Fit, values: &[(&str, f64)]) -> Option<String> {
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
    Some(format!(
        "local({{\n{line}  \
         new <- data.frame({})\n  \
         {PREDICT}\n  \
         z <- stats::qnorm(0.975)\n  \
         chance <- stats::plogis(unname(c(p$fit, p$fit - z * p$se.fit, p$fit + z * p$se.fit)))\n  \
         names(chance) <- c(\"chance\", \"lower 95%\", \"upper 95%\")\n  \
         cat(\"The chance at these settings, in percent, with its 95% interval\\n\")\n  \
         print(round(100 * chance, 1))\n}})",
        new.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIT: Fit = Fit {
        object: "fit",
        call: "glm(formula = am ~ wt + hp, family = binomial, data = mtcars)",
        data: "mtcars",
    };
    const LABELS: [(&str, &str); 2] = [("wt", "Weight (1,000 lb)"), ("hp", "Horsepower (hp)")];

    #[test]
    fn the_odds_ratios_are_drawn_per_step_on_a_log_scale() {
        let sd = odds_plot(FIT, Scale::Sd, &LABELS).unwrap_or_default();
        assert!(sd.starts_with("local({\n  fit <- fit\n"), "{sd}");
        assert!(sd.contains("apply(stats::model.matrix(fit)"), "{sd}");
        assert!(sd.contains("log = \"x\""));
        assert!(sd.contains("xlab = \"How the odds change, per step\""));
        assert!(
            sd.contains("\"half\", \"same\", \"double\", \"4 times\""),
            "{sd}"
        );
        assert!(
            sd.contains("noun <- \"odds\"")
                && sd.contains("lw <- if (counts) \"fewer\" else \"lower\"")
                && sd.contains("\"likely \""),
            "{sd}"
        );
        assert!(
            sd.contains("\"no change\"") && sd.contains("lower odds") && sd.contains("higher odds")
        );
        assert!(sd.contains("scientific = FALSE"));
        let unit = odds_plot(FIT, Scale::Unit, &LABELS).unwrap_or_default();
        assert!(unit.contains("k <- rep(1, nrow(s))"));
        let steps = [("wt", 0.5), ("hp", 10.0)];
        let each = odds_plot(FIT, Scale::Each(&steps), &LABELS).unwrap_or_default();
        assert!(
            each.contains("k <- c(\"wt\" = 0.5, \"hp\" = 10)[rownames(s)]"),
            "{each}"
        );
        assert_eq!(odds_plot(FIT, Scale::Each(&[("wt", 0.0)]), &LABELS), None);
        assert_eq!(odds_plot(FIT, Scale::Each(&[]), &LABELS), None);
        assert_eq!(odds_plot(FIT, Scale::Sd, &[]), None);
        assert_eq!(odds_plot(Fit::default(), Scale::Sd, &LABELS), None);
    }

    #[test]
    fn the_chance_is_drawn_from_the_log_odds_and_their_errors() {
        let code =
            chance_plot(FIT, "wt", &["hp"], "Weight", "Chance that am is 1").unwrap_or_default();
        assert!(code.contains("data.frame(wt = seq(min(mf$wt), max(mf$wt), length.out = 50),\n    hp = mean(mf$hp))"), "{code}");
        assert!(code.contains("type = \"link\", se.fit = TRUE"));
        assert!(code.contains("stats::plogis(p$fit - z * p$se.fit)"));
        assert!(code.contains("ylim = c(0, 1)"));
        assert_eq!(chance_plot(FIT, "a b", &[], "", ""), None);
        let lv = levels_plot(
            FIT,
            "wt",
            "hp",
            &[(78.1, "low 78"), (146.7, "mean 147"), (215.2, "high 215")],
            &[],
            ("Weight", "Chance", "Horsepower"),
        )
        .unwrap_or_default();
        assert!(lv.contains("at <- c(78.1, 146.7, 215.2)"), "{lv}");
        assert!(lv.contains("key <- c(\"low 78\", \"mean 147\", \"high 215\")"));
        assert!(lv.contains("new <- data.frame(wt = x, hp = at[i])"), "{lv}");
        assert!(lv.contains("graphics::polygon"));
        assert_eq!(
            levels_plot(FIT, "wt", "wt", &[(1.0, "a")], &[], ("", "", "")),
            None
        );
        assert_eq!(levels_plot(FIT, "wt", "hp", &[], &[], ("", "", "")), None);
    }

    #[test]
    fn the_table_and_the_chance_are_written_out() {
        let t = odds_table(FIT, &LABELS).unwrap_or_default();
        assert!(
            t.contains("labels <- c(\"wt\" = \"Weight (1,000 lb)\", \"hp\" = \"Horsepower (hp)\")")
        );
        assert!(t.contains("names(out)[5] <- \"95% CI\""));
        assert!(t.contains("McFadden R\\u00b2"));
        let (before, after) = odds_file_parts(FIT, &LABELS, "csv").unwrap_or_default();
        assert!(before.ends_with("path <- ") && after.contains("write.csv"));
        assert!(t.contains(&table_build(&LABELS).unwrap_or_default()));
        let (_, word) = odds_file_parts(FIT, &LABELS, "docx").unwrap_or_default();
        assert!(word.contains("Saving as Word needs the R package"));
        assert_eq!(odds_file_parts(FIT, &LABELS, "xlsx"), None);
        let c = chance_if(FIT, &[("wt", 3.0), ("hp", 150.0)]).unwrap_or_default();
        assert!(c.contains("new <- data.frame(wt = 3, hp = 150)"));
        assert!(c.contains("round(100 * chance, 1)"));
        assert_eq!(chance_if(FIT, &[("wt", f64::NAN)]), None);
        assert_eq!(chance_if(FIT, &[]), None);
    }
}
