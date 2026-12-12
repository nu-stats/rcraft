//! P8.7o Poisson, step 2: the "you could" steps of a Poisson model's checks
//! in Results, as [`crate::logit_checks`] has them for a logistic model. Each
//! is base R (the negative binomial step uses MASS, a recommended package
//! that comes with R), run as a command and shown with the code it ran, so it
//! can be copied and run in plain R; nothing is installed.

use crate::model_checks::{rows_vector, Fit, MAX_NAMES};

/// The model refit as quasi-Poisson beside the Poisson fit: the same
/// estimates, each standard error scaled by the square root of the dispersion
/// (Pearson's chi-square over the residual degrees of freedom), and the
/// p-values from t in place of z.
pub fn quasi(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         q <- stats::update(fit, family = stats::quasipoisson)\n  \
         a <- stats::coef(summary(fit))\n  \
         b <- stats::coef(summary(q))\n  \
         out <- cbind(Estimate = a[, 1], `SE (Poisson)` = a[, 2], `SE (quasi)` = b[, 2],\n    \
         `p (Poisson)` = a[, 4], `p (quasi)` = b[, 4], `Rate ratio` = exp(a[, 1]))\n  \
         cat(\"The model fitted again as quasi-Poisson: the same estimates, with each standard error multiplied by the square root of the dispersion\\n\")\n  \
         print(out, digits = 4)\n  \
         cat(\"\\nDispersion (Pearson chi-square / residual df): \", format(summary(q)$dispersion, digits = 4), \"\\n\", sep = \"\")\n  \
         invisible(out)\n}})"
    ))
}

/// The coefficients with robust (sandwich) standard errors of the HC3 form,
/// written out in base R: (X'WX)⁻¹ X' diag(((y − μ) / (1 − h))²) X (X'WX)⁻¹
/// with W = diag(μ), the Poisson fit's weights, and h the hat values.
pub fn robust(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         X <- stats::model.matrix(fit)\n  \
         b <- stats::coef(fit)\n  \
         X <- X[, !is.na(b), drop = FALSE]\n  \
         b <- b[!is.na(b)]\n  \
         mu <- stats::fitted(fit)\n  \
         h <- stats::hatvalues(fit)\n  \
         stopifnot(\"a case with leverage 1 leaves the HC3 form undefined\" = all(h < 1))\n  \
         bread <- solve(crossprod(X * sqrt(mu)))\n  \
         V <- bread %*% crossprod(X * ((fit$y - mu) / (1 - h))) %*% bread\n  \
         se <- sqrt(diag(V))\n  \
         z <- b / se\n  \
         out <- cbind(Estimate = b, `Std. Error` = se, `z value` = z,\n    \
         `Pr(>|z|)` = 2 * stats::pnorm(-abs(z)), `Rate ratio` = exp(b))\n  \
         cat(\"Coefficients with robust (sandwich, HC3 form) standard errors\\n\")\n  \
         print(out, digits = 4)\n  \
         invisible(out)\n}})"
    ))
}

/// A negative binomial model of the same formula beside the Poisson fit
/// (`MASS::glm.nb`, which comes with R): the call with `glm.nb` in place of
/// `glm` and no family, its coefficients beside the Poisson standard errors,
/// theta (the spread) and the likelihood-ratio test of the extra spread
/// against the Poisson fit, its p halved because theta sits on a boundary
/// under the Poisson model. A call with an `offset =` argument gets the offset in
/// its formula instead, as `glm.nb` does not find a data variable there.
pub fn negative_binomial(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         stopifnot(\"this step needs the MASS package, which comes with R\" = requireNamespace(\"MASS\", quietly = TRUE))\n  \
         cl <- fit$call\n  \
         cl[[1]] <- quote(MASS::glm.nb)\n  \
         cl$family <- NULL\n  \
         if (!is.null(cl$offset)) {{\n    \
         cl$formula <- stats::update.formula(stats::formula(fit), substitute(. ~ . + offset(O), list(O = cl$offset)))\n    \
         cl$offset <- NULL\n  }}\n  \
         nb <- eval(cl, globalenv())\n  \
         a <- stats::coef(summary(fit))\n  \
         b <- stats::coef(summary(nb))\n  \
         out <- cbind(Estimate = b[, 1], `Std. Error` = b[, 2], `z value` = b[, 3],\n    \
         `Pr(>|z|)` = b[, 4], `Rate ratio` = exp(b[, 1]), `SE (Poisson)` = a[rownames(b), 2])\n  \
         cat(\"Negative binomial model (MASS::glm.nb), with the Poisson standard errors beside it\\n\")\n  \
         print(out, digits = 4)\n  \
         lr <- max(0, 2 * (as.numeric(stats::logLik(nb)) - as.numeric(stats::logLik(fit))))\n  \
         cat(\"\\ntheta (a smaller theta means more spread than Poisson): \", format(nb$theta, digits = 4),\n    \
         \" (SE \", format(nb$SE.theta, digits = 3), \")\\n\", sep = \"\")\n  \
         cat(\"AIC: \", format(stats::AIC(fit), digits = 5), \" Poisson, \", format(stats::AIC(nb), digits = 5),\n    \
         \" negative binomial\\n\", sep = \"\")\n  \
         cat(\"Likelihood-ratio test of the extra spread: chi-square = \", format(lr, digits = 4),\n    \
         \", p-value \", format(stats::pchisq(lr, 1, lower.tail = FALSE) / 2, digits = 3),\n    \
         \" (halved, as the Poisson model sits at the edge of the negative binomial)\\n\", sep = \"\")\n  \
         invisible(nb)\n}})"
    ))
}

/// The model fitted again without `rows`, beside the model with them: the
/// coefficients, their SEs and the rate ratios.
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
         out <- cbind(a[, 1:2, drop = FALSE], `Rate ratio` = exp(a[, 1]),\n    \
         b[, 1:2, drop = FALSE], `Rate ratio` = exp(b[, 1]))\n  \
         colnames(out)[c(1, 4)] <- c(\"All rows\", \"Without the {n}\")\n  \
         cat(\"Coefficients (log rates) and rate ratios with all rows and without the {n} that pull the fit\\n\")\n  \
         print(out, digits = 4)\n  \
         cat(\"\\nAIC: \", format(stats::AIC(fit), digits = 4), \" with all rows (\", stats::nobs(fit),\n    \
         \" rows), \", format(stats::AIC(fit2), digits = 4), \" without them (\", stats::nobs(fit2),\n    \
         \" rows): not comparable, as the rows differ\\n\", sep = \"\")\n}})"
    ))
}

/// The rows with each count (0 to 10) as the data show them and as the model
/// expects them: the numbers behind the zeros picture.
pub fn count_table(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         y <- fit$y\n  \
         mu <- stats::fitted(fit)\n  \
         v <- 0:min(10, max(y))\n  \
         out <- data.frame(Count = v, Seen = vapply(v, function(k) sum(y == k), 0),\n    \
         Expected = round(vapply(v, function(k) sum(stats::dpois(k, mu)), 0), 2))\n  \
         cat(\"Rows with each count: seen in the data, and expected by the model\\n\")\n  \
         print(out, row.names = FALSE)\n  \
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
        let code = quasi(FIT).unwrap_or_default();
        assert!(code.starts_with("local({\n  fit <- fit\n"), "{code}");
        assert!(code.contains("family = stats::quasipoisson"), "{code}");
        let code = robust(FIT).unwrap_or_default();
        assert!(code.contains("crossprod(X * sqrt(mu))"), "{code}");
        assert!(code.contains("(fit$y - mu) / (1 - h)"), "{code}");
        let code = negative_binomial(FIT).unwrap_or_default();
        assert!(code.contains("cl[[1]] <- quote(MASS::glm.nb)"), "{code}");
        assert!(code.contains("requireNamespace(\"MASS\""), "{code}");
        let code = refit_without(FIT, &["Fiat 128"]).unwrap_or_default();
        assert!(code.contains("without <- c(\"Fiat 128\")"), "{code}");
        assert!(code.contains("Without the 1"), "{code}");
        assert!(code.contains("`Rate ratio`"), "{code}");
        assert_eq!(refit_without(Fit { data: "", ..FIT }, &["a"]), None);
        assert_eq!(refit_without(FIT, &[]), None);
        assert!(count_table(FIT).is_some());
        // no object and no call: no step
        for step in [quasi, robust, negative_binomial, count_table] {
            assert_eq!(step(Fit::default()), None);
        }
    }
}
