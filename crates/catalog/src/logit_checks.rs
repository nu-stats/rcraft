//! P8.7o step 2: the "you could" steps of a logistic model's checks in
//! Results, as [`crate::model_checks`] has them for a linear model. Each is
//! base R, run as a command and shown with the code it ran, so it can be
//! copied and run in plain R; nothing is installed.

use rcraft_rcodegen::is_syntactic;

use crate::model_checks::{rows_vector, Fit, MAX_NAMES};

/// The model fitted again without `rows`, beside the model with them: the
/// coefficients, their SEs and the odds ratios.
pub fn refit_without(fit: Fit, rows: &[&str]) -> Option<String> {
    let line = fit.line()?;
    let data = fit.data()?;
    let without = rows_vector(rows)?;
    let n = rows.len().min(MAX_NAMES);
    Some(format!(
        "local({{\n{line}  \
         without <- {without}\n  \
         fit2 <- stats::update(fit, data = {data}[!(rownames({data}) %in% without), , drop = FALSE])\n  \
         a <- stats::coef(summary(fit))\n  \
         b <- stats::coef(summary(fit2))[rownames(a), , drop = FALSE]\n  \
         out <- cbind(a[, 1:2, drop = FALSE], `Odds ratio` = exp(a[, 1]),\n    \
         b[, 1:2, drop = FALSE], `Odds ratio` = exp(b[, 1]))\n  \
         colnames(out)[c(1, 4)] <- c(\"All rows\", \"Without the {n}\")\n  \
         cat(\"Coefficients (log odds) and odds ratios with all rows and without the {n} that pull the fit\\n\")\n  \
         print(out, digits = 4)\n  \
         cat(\"\\nAIC: \", format(stats::AIC(fit), digits = 4), \" with all rows (\", stats::nobs(fit),\n    \
         \" rows), \", format(stats::AIC(fit2), digits = 4), \" without them (\", stats::nobs(fit2),\n    \
         \" rows): not comparable, as the rows differ\\n\", sep = \"\")\n}})"
    ))
}

/// The model with a square of each numeric predictor added, and the
/// likelihood-ratio (chi-square) test of the curve against the straight
/// line in the logit.
pub fn add_squares(fit: Fit, predictors: &[&str]) -> Option<String> {
    let line = fit.line()?;
    let squares: Vec<String> = predictors
        .iter()
        .filter(|p| is_syntactic(p))
        .take(MAX_NAMES)
        .map(|p| format!("I({p}^2)"))
        .collect();
    if squares.is_empty() {
        return None;
    }
    Some(format!(
        "local({{\n{line}  \
         curved <- stats::update(fit, . ~ . + {})\n  \
         cat(\"The model with a square of each predictor added, and the likelihood-ratio test of the curve\\n\")\n  \
         print(stats::coef(summary(curved)), digits = 4)\n  \
         cat(\"\\n\")\n  \
         print(stats::anova(fit, curved, test = \"Chisq\"))\n}})",
        squares.join(" + ")
    ))
}

/// Firth's penalized logistic regression (Firth 1993; Heinze and Schemper
/// 2002), written out in base R: Newton steps on the likelihood with
/// Jeffreys' penalty, whose score adds h (1/2 − p) to y − p, each step held
/// to ±5. It gives finite estimates under separation and less small-sample
/// bias with few events. The tests are Wald's; the logistf package gives
/// profile penalized-likelihood intervals.
pub fn firth(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         X <- stats::model.matrix(fit)\n  \
         X <- X[, !is.na(stats::coef(fit)), drop = FALSE]\n  \
         y <- fit$y\n  \
         stopifnot(\"Firth's fit needs an outcome of 0/1 rows\" = all(y %in% c(0, 1)))\n  \
         info <- function(b) {{\n    \
         p <- stats::plogis(drop(X %*% b))\n    \
         w <- p * (1 - p)\n    \
         list(p = p, w = w, inv = solve(crossprod(X * w, X)))\n  }}\n  \
         b <- rep(0, ncol(X))\n  \
         done <- FALSE\n  \
         for (i in 1:200) {{\n    \
         s <- info(b)\n    \
         h <- rowSums((X %*% s$inv) * X) * s$w\n    \
         step <- drop(s$inv %*% crossprod(X, y - s$p + h * (0.5 - s$p)))\n    \
         step <- pmax(pmin(step, 5), -5)\n    \
         b <- b + step\n    \
         if (max(abs(step)) < 1e-8) {{ done <- TRUE; break }}\n  }}\n  \
         se <- sqrt(diag(info(b)$inv))\n  \
         z <- b / se\n  \
         out <- cbind(Estimate = b, `Std. Error` = se, `z value` = z,\n    \
         `Pr(>|z|)` = 2 * stats::pnorm(-abs(z)), `Odds ratio` = exp(b),\n    \
         `2.5 %` = exp(b - stats::qnorm(0.975) * se), `97.5 %` = exp(b + stats::qnorm(0.975) * se))\n  \
         rownames(out) <- colnames(X)\n  \
         cat(\"Firth's penalized logistic regression (base R, Wald tests and intervals)\", if (!done) \" - did not settle in 200 steps\", \"\\n\", sep = \"\")\n  \
         print(out, digits = 4)\n  \
         invisible(out)\n}})"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIT: Fit = Fit {
        object: "fit",
        call: "",
        data: "cars",
    };

    #[test]
    fn each_step_names_the_model_and_the_rows_safely() {
        let code = refit_without(FIT, &["Toyota Corona"]).unwrap_or_default();
        assert!(code.starts_with("local({\n  fit <- fit\n"), "{code}");
        assert!(code.contains("without <- c(\"Toyota Corona\")"));
        assert!(code.contains(
            "stats::update(fit, data = cars[!(rownames(cars) %in% without), , drop = FALSE])"
        ));
        assert!(code.contains("Without the 1"));
        assert_eq!(refit_without(Fit { data: "", ..FIT }, &["a"]), None);
        assert_eq!(refit_without(FIT, &[]), None);

        let code = add_squares(FIT, &["wt", "hp", "bad name"]).unwrap_or_default();
        assert!(code.contains(". ~ . + I(wt^2) + I(hp^2))"), "{code}");
        assert!(code.contains("test = \"Chisq\""));
        assert_eq!(add_squares(FIT, &["bad name"]), None);

        let code = firth(FIT).unwrap_or_default();
        assert!(code.contains("h * (0.5 - s$p)"), "{code}");
        assert_eq!(firth(Fit::default()), None);
    }
}
