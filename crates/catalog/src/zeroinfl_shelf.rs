//! P8.7o zero-inflated shelf: the Visualizations shelf of a zero-inflated
//! Poisson or negative binomial model (`pscl::zeroinfl`), the counterpart of
//! [`crate::poisson_shelf`]: the R each tile adds to the Script, run as a
//! command from the shelf and shown in Results with its code, so it can be
//! copied and run in plain R. All of it is base R, except the Word file of
//! the table (`flextable` and `officer`, checked for first).
//!
//! The expected count is the count part's mean times the chance of not being
//! an always-zero case. It is worked on the log scale from the coefficients
//! of both parts and their joint covariance, by the delta method: the log of
//! the expected count is the count part's linear predictor minus
//! `log(1 + exp(z))`, `z` the zero part's, and its gradient is `x` for each
//! count coefficient and minus the chance of a zero case times `x` for each
//! zero one. Like the other shelves, a model's offset is left out (one unit
//! of exposure, a rate), and the counts seen are each row's count over its
//! own exposure. The pictures are those of [`crate::poisson_shelf`] with
//! this expected count; the rate ratios are the count part's.

use rcraft_rcodegen::{is_syntactic, r_string};

use crate::logit_shelf::{file_parts, named_words, r_num, Scale, MAX_NAMES};
use crate::model_checks::Fit;
use crate::poisson_shelf;

/// What a count picture needs to work out an expected count at new rows (the
/// shelf's `EXPECT`, for both parts): `expect()` gives the log of the
/// expected count and its standard error, and the count part's mean and the
/// chance of an always-zero case.
const EXPECT: &str = "  b <- stats::coef(fit)\n  \
     b <- b[!is.na(b)]\n  \
     ic <- grep(\"^count_\", names(b))\n  \
     iz <- grep(\"^zero_\", names(b))\n  \
     V <- stats::vcov(fit)[names(b)[c(ic, iz)], names(b)[c(ic, iz)], drop = FALSE]\n  \
     z <- stats::qnorm(0.975)\n  \
     expect <- function(new) {\n    \
     X <- cbind(`(Intercept)` = 1, as.matrix(new))\n    \
     Xc <- X[, sub(\"^count_\", \"\", names(b)[ic]), drop = FALSE]\n    \
     Xz <- X[, sub(\"^zero_\", \"\", names(b)[iz]), drop = FALSE]\n    \
     etac <- drop(Xc %*% b[ic])\n    \
     pi <- stats::plogis(drop(Xz %*% b[iz]))\n    \
     G <- cbind(Xc, -pi * Xz)\n    \
     list(fit = etac + log1p(-pi), se = sqrt(rowSums((G %*% V) * G)), count = exp(etac), zero = pi)\n  }\n";

/// The same code as [`poisson_shelf`]'s, made to read a zero-inflated fit:
/// its `expect()`, and the counts seen from the count part's offset.
fn zero_inflated(code: String, plain_expect: &str) -> Option<String> {
    let seen = "seen <- if (is.null(fit$offset)) fit$y else fit$y / exp(fit$offset)";
    let code = if code.contains(seen) {
        code.replace(
            seen,
            "seen <- if (is.null(fit$offset$count)) fit$y else fit$y / exp(fit$offset$count)",
        )
    } else {
        code
    };
    code.contains(plain_expect)
        .then(|| code.replace(plain_expect, EXPECT))
}

/// The plain shelf's `expect` block, as [`poisson_shelf`] writes it.
const PLAIN_EXPECT: &str = "  b <- stats::coef(fit)\n  \
     b <- b[!is.na(b)]\n  \
     V <- stats::vcov(fit)[names(b), names(b), drop = FALSE]\n  \
     z <- stats::qnorm(0.975)\n  \
     expect <- function(new) {\n    \
     X <- cbind(`(Intercept)` = 1, as.matrix(new))[, names(b), drop = FALSE]\n    \
     list(fit = drop(X %*% b), se = sqrt(rowSums((X %*% V) * X)))\n  }\n";

/// The rate-ratio plot of the count part's rate ratios.
pub fn rate_plot(fit: Fit, scale: Scale, labels: &[(&str, &str)], rates: bool) -> Option<String> {
    let code = poisson_shelf::rate_plot(fit, scale, labels, rates)?;
    let coef = "s <- stats::coef(summary(fit))\n";
    let mat = "stats::model.matrix(fit)[";
    if !(code.contains(coef) && (!code.contains("stats::model.matrix") || code.contains(mat))) {
        return None;
    }
    Some(
        code.replace(
            coef,
            "s <- stats::coef(summary(fit))$count\n  s <- s[rownames(s) != \"Log(theta)\", , drop = FALSE]\n",
        )
        .replace(mat, "stats::model.matrix(fit, model = \"count\")["),
    )
}

/// The expected count along `var`, the other predictors at their means.
pub fn count_plot(
    fit: Fit,
    var: &str,
    others: &[&str],
    labels: (&str, &str),
    dots: bool,
) -> Option<String> {
    zero_inflated(
        poisson_shelf::count_plot(fit, var, others, labels, dots)?,
        PLAIN_EXPECT,
    )
}

/// The expected count along `along`, one line for each of `levels` of `by`.
pub fn levels_plot(
    fit: Fit,
    along: &str,
    by: &str,
    levels: &[(f64, &str)],
    others: &[&str],
    labels: (&str, &str, &str),
) -> Option<String> {
    zero_inflated(
        poisson_shelf::levels_plot(fit, along, by, levels, others, labels)?,
        PLAIN_EXPECT,
    )
}

/// The R that builds the table for a paper: `out`, a data frame with the
/// count part's rate ratios and then the zero part's odds ratios, each under
/// its own heading row, each with z, p and 95% interval, and `note`. The
/// numbers are written by the rules the window uses (see
/// [`poisson_shelf::rate_table`]); `negbin` adds theta and its standard
/// error to the note.
fn table_build(
    count: &[(&str, &str)],
    zero: &[(&str, &str)],
    offset_note: &str,
    negbin: bool,
) -> Option<String> {
    let count_labels = named_words(count)?;
    // a zero part with only an intercept has no rows, and says so
    let zero_labels = named_words(zero).unwrap_or_else(|| "character()".to_string());
    let offset_note = r_string(offset_note);
    let theta = if negbin {
        "  theta <- sprintf(\" \\u03b8 = %.2f (SE = %.2f).\", s$theta, s$theta * s$SE.logtheta)\n"
    } else {
        "  theta <- \"\"\n"
    };
    Some(format!(
        "  s <- summary(fit)\n  \
         cc <- stats::coef(s)$count\n  \
         cc <- cc[!(rownames(cc) %in% c(\"(Intercept)\", \"Log(theta)\")), , drop = FALSE]\n  \
         zz <- stats::coef(s)$zero\n  \
         zz <- zz[rownames(zz) != \"(Intercept)\", , drop = FALSE]\n  \
         z <- stats::qnorm(0.975)\n  \
         count_labels <- {count_labels}\n  \
         zero_labels <- {zero_labels}\n  \
         pl <- if (any(abs(exp(c(cc[, 1], zz[, 1])) - 1) < 0.1)) 3L else 2L\n  \
         rrtext <- function(x) ifelse(is.finite(x) & x > 0,\n    \
         sprintf(\"%.*f\", as.integer(ifelse(x >= 1, pl, pmin(12, pmax(pl, 1 - floor(log10(x)))))), x), \"NA\")\n  \
         ptext <- function(p) ifelse(p < 0.001, \"< .001\", sub(\"^0\", \"\", sprintf(\"%.3f\", p)))\n  \
         block <- function(title, cf, labels) {{\n    \
         head <- data.frame(Predictor = title, Ratio = \"\", z = \"\", p = \"\", CI = \"\")\n    \
         if (nrow(cf) == 0) return(head)\n    \
         rbind(head, data.frame(Predictor = unname(labels[rownames(cf)]), Ratio = rrtext(exp(cf[, 1])),\n      \
         z = sub(\"-\", \"\\u2212\", sprintf(\"%.2f\", cf[, 3])), p = ptext(cf[, 4]),\n      \
         CI = paste0(\"[\", rrtext(exp(cf[, 1] - z * cf[, 2])), \", \", rrtext(exp(cf[, 1] + z * cf[, 2])), \"]\")))\n  }}\n  \
         out <- rbind(block(\"Count part (rate ratios)\", cc, count_labels),\n    \
         block(\"Zero part (odds ratios)\", zz, zero_labels))\n  \
         names(out)[5] <- \"95% CI\"\n\
{theta}  \
         note <- sprintf(\"Note. N = %d. Ratios are the exponentials of the coefficients: rate ratios for the count part, odds ratios for the chance of an always-zero case; CI = confidence interval.%s%s\",\n    \
         as.integer(s$n), theta, {offset_note})\n"
    ))
}

/// A table for a paper: the count part's rate ratios and the zero part's odds
/// ratios, then the note.
pub fn rate_table(
    fit: Fit,
    count: &[(&str, &str)],
    zero: &[(&str, &str)],
    offset_note: &str,
    negbin: bool,
) -> Option<String> {
    let line = fit.line()?;
    let build = table_build(count, zero, offset_note, negbin)?;
    Some(format!(
        "local({{\n{line}{build}  \
         cat(\"Table 1\\n\\n\")\n  \
         print(out, row.names = FALSE, right = FALSE)\n  \
         cat(\"\\n\", note, \"\\n\", sep = \"\")\n}})"
    ))
}

/// The code of [`rate_table`] written to a `csv` or `docx` file, before and
/// after the file's path.
pub fn rate_file_parts(
    fit: Fit,
    count: &[(&str, &str)],
    zero: &[(&str, &str)],
    offset_note: &str,
    negbin: bool,
    ext: &str,
) -> Option<(String, String)> {
    file_parts(fit, &table_build(count, zero, offset_note, negbin)?, ext)
}

/// The expected count at these settings (for one unit of exposure when the
/// model has an offset), with the 95% interval of the average count and the
/// range 95% of single cases fall in: the middle 95% of a mix of
/// always-zero cases and a Poisson (`qpois`) or, with `negbin`, a negative
/// binomial (`qnbinom` with the model's theta) count.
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
            "as a zero-inflated negative binomial model says, with its theta"
        } else {
            "as a zero-inflated Poisson model says"
        }
    ));
    let base = if negbin {
        "stats::qnbinom(q, size = fit$theta, mu = p$count)"
    } else {
        "stats::qpois(q, p$count)"
    };
    Some(format!(
        "local({{\n{line}{EXPECT}  \
         new <- data.frame({})\n  \
         p <- expect(new)\n  \
         mu <- exp(unname(p$fit))\n  \
         single <- function(p0) {{\n    \
         q <- (p0 - p$zero) / (1 - p$zero)\n    \
         if (q <= 0) 0 else {base}\n  }}\n  \
         out <- c(mu, exp(unname(p$fit - z * p$se)), exp(unname(p$fit + z * p$se)),\n    \
         single(0.025), single(0.975))\n  \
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
        call: "pscl::zeroinfl(formula = art ~ fem + ment | ment, data = bioChemists)",
        data: "bioChemists",
    };
    const LABELS: [(&str, &str); 2] = [("fem", "Female"), ("ment", "Mentor's papers")];

    #[test]
    fn the_expected_count_uses_both_parts_and_their_joint_covariance() {
        let c = count_plot(FIT, "ment", &["fem"], ("Papers", "Expected count"), true)
            .unwrap_or_default();
        assert!(c.contains("ic <- grep(\"^count_\", names(b))"), "{c}");
        assert!(c.contains("G <- cbind(Xc, -pi * Xz)"), "{c}");
        assert!(c.contains("seen <- if (is.null(fit$offset$count))"), "{c}");
        assert!(!c.contains("list(fit = drop(X %*% b), se"), "{c}");
        let l = levels_plot(
            FIT,
            "ment",
            "fem",
            &[(0.0, "no"), (1.0, "yes")],
            &[],
            ("Papers", "Count", "Female"),
        )
        .unwrap_or_default();
        assert!(l.contains("G <- cbind(Xc, -pi * Xz)"), "{l}");
    }

    #[test]
    fn the_rate_ratios_are_the_count_parts() {
        let r = rate_plot(FIT, Scale::Unit, &LABELS, false).unwrap_or_default();
        assert!(r.contains("stats::coef(summary(fit))$count"), "{r}");
        assert!(r.contains("\"Log(theta)\""), "{r}");
    }

    #[test]
    fn the_table_has_a_block_for_each_part_and_the_range_mixes_the_zero_cases_in() {
        let t =
            rate_table(FIT, &LABELS, &[("ment", "Mentor's papers")], "", true).unwrap_or_default();
        assert!(t.contains("Count part (rate ratios)") && t.contains("Zero part (odds ratios)"));
        assert!(t.contains("s$theta, s$theta * s$SE.logtheta"), "{t}");
        let (before, after) =
            rate_file_parts(FIT, &LABELS, &[], "", false, "csv").unwrap_or_default();
        assert!(before.ends_with("path <- ") && after.contains("write.csv"));
        let p = count_if(FIT, &[("ment", 3.0)], "", false).unwrap_or_default();
        assert!(
            p.contains("stats::qpois(q, p$count)") && p.contains("if (q <= 0) 0"),
            "{p}"
        );
        let n = count_if(FIT, &[("ment", 3.0)], "", true).unwrap_or_default();
        assert!(
            n.contains("stats::qnbinom(q, size = fit$theta, mu = p$count)"),
            "{n}"
        );
        assert_eq!(count_if(FIT, &[], "", false), None);
    }
}
