//! P8.7o negative binomial, step 2: the "you could" steps of a negative
//! binomial model's checks in Results, beside [`crate::poisson_checks`]. Each
//! is base R (the model itself is `MASS::glm.nb`, which comes with R), run as
//! a command and shown with the code it ran, so it can be copied and run in
//! plain R; nothing is installed. The steps that only look at the rows or
//! refit without some (`refit_without`) are the Poisson ones, which work on a
//! `glm.nb` fit too.

use rcraft_rcodegen::is_syntactic;

use crate::model_checks::{Fit, MAX_NAMES};

/// The model fitted as a Poisson model beside the negative binomial fit: the
/// coefficients with each model's standard errors, theta, the AICs and the
/// likelihood-ratio test of the extra spread, its p halved because the
/// Poisson model sits on the edge of the negative binomial one.
pub fn poisson_beside(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         cl <- fit$call\n  \
         cl[[1]] <- quote(stats::glm)\n  \
         cl$family <- quote(stats::poisson)\n  \
         cl$init.theta <- NULL\n  \
         cl$link <- NULL\n  \
         pois <- eval(cl, globalenv())\n  \
         a <- stats::coef(summary(pois))\n  \
         b <- stats::coef(summary(fit))\n  \
         out <- cbind(Estimate = b[, 1], `SE (negative binomial)` = b[, 2],\n    \
         `SE (Poisson)` = a[rownames(b), 2], `Rate ratio` = exp(b[, 1]))\n  \
         cat(\"The negative binomial model with the Poisson standard errors beside it\\n\")\n  \
         print(out, digits = 4)\n  \
         lr <- max(0, 2 * (as.numeric(stats::logLik(fit)) - as.numeric(stats::logLik(pois))))\n  \
         cat(\"\\ntheta: \", format(fit$theta, digits = 4), \" (SE \", format(fit$SE.theta, digits = 3),\n    \
         \"); a smaller theta means more spread than Poisson\\n\", sep = \"\")\n  \
         cat(\"AIC: \", format(stats::AIC(pois), digits = 5), \" Poisson, \", format(stats::AIC(fit), digits = 5),\n    \
         \" negative binomial\\n\", sep = \"\")\n  \
         cat(\"Likelihood-ratio test of the extra spread: chi-square = \", format(lr, digits = 4),\n    \
         \", p-value \", format(stats::pchisq(lr, 1, lower.tail = FALSE) / 2, digits = 3),\n    \
         \" (halved, as the Poisson model sits at the edge of the negative binomial)\\n\", sep = \"\")\n  \
         invisible(pois)\n}})"
    ))
}

/// The coefficients with robust (sandwich) standard errors of the HC3 form,
/// written out in base R, for the negative binomial fit with theta held at
/// its estimate: (X'WX)⁻¹ X' diag((s / (1 − h))²) X (X'WX)⁻¹ with
/// W = diag(μ / (1 + μ / θ)), the fit's weights, s = (y − μ) / (1 + μ / θ)
/// each row's score for the log link, and h the hat values.
pub fn robust(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         X <- stats::model.matrix(fit)\n  \
         b <- stats::coef(fit)\n  \
         X <- X[, !is.na(b), drop = FALSE]\n  \
         b <- b[!is.na(b)]\n  \
         mu <- stats::fitted(fit)\n  \
         v <- 1 + mu / fit$theta\n  \
         h <- stats::hatvalues(fit)\n  \
         stopifnot(\"a case with leverage 1 leaves the HC3 form undefined\" = all(h < 1))\n  \
         bread <- solve(crossprod(X * sqrt(mu / v)))\n  \
         V <- bread %*% crossprod(X * ((fit$y - mu) / v / (1 - h))) %*% bread\n  \
         se <- sqrt(diag(V))\n  \
         z <- b / se\n  \
         out <- cbind(Estimate = b, `Std. Error` = se, `z value` = z,\n    \
         `Pr(>|z|)` = 2 * stats::pnorm(-abs(z)), `Rate ratio` = exp(b))\n  \
         cat(\"Coefficients with robust (sandwich, HC3 form) standard errors, theta held at its estimate\\n\")\n  \
         print(out, digits = 4)\n  \
         invisible(out)\n}})"
    ))
}

/// The model with a square of each numeric predictor added, and the
/// likelihood-ratio test of the curve against the straight line in the log
/// count (the two fits' log likelihoods, each with its own theta).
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
         l0 <- stats::logLik(fit)\n  \
         l1 <- stats::logLik(curved)\n  \
         lr <- max(0, 2 * (as.numeric(l1) - as.numeric(l0)))\n  \
         df <- attr(l1, \"df\") - attr(l0, \"df\")\n  \
         cat(\"\\nLikelihood-ratio test of the curve: chi-square = \", format(lr, digits = 4), \" on \", df,\n    \
         \" df, p-value \", format(stats::pchisq(lr, df, lower.tail = FALSE), digits = 3), \"\\n\", sep = \"\")\n}})",
        squares.join(" + ")
    ))
}

/// The rows with each count (0 to 10) as the data show them and as the
/// negative binomial model expects them: the numbers behind the zeros picture.
pub fn count_table(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         y <- fit$y\n  \
         mu <- stats::fitted(fit)\n  \
         v <- 0:min(10, max(y))\n  \
         out <- data.frame(Count = v, Seen = vapply(v, function(k) sum(y == k), 0),\n    \
         Expected = round(vapply(v, function(k) sum(stats::dnbinom(k, size = fit$theta, mu = mu)), 0), 2))\n  \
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
    fn each_step_names_the_model_and_works_on_theta() {
        let code = poisson_beside(FIT).unwrap_or_default();
        assert!(code.starts_with("local({\n  fit <- fit\n"), "{code}");
        assert!(
            code.contains("cl$family <- quote(stats::poisson)"),
            "{code}"
        );
        assert!(code.contains("cl$init.theta <- NULL"), "{code}");
        assert!(
            code.contains("pchisq(lr, 1, lower.tail = FALSE) / 2"),
            "{code}"
        );
        let code = robust(FIT).unwrap_or_default();
        assert!(code.contains("v <- 1 + mu / fit$theta"), "{code}");
        assert!(code.contains("crossprod(X * sqrt(mu / v))"), "{code}");
        let code = add_squares(FIT, &["wt", "not valid"]).unwrap_or_default();
        assert!(
            code.contains("I(wt^2)") && !code.contains("not valid"),
            "{code}"
        );
        assert_eq!(add_squares(FIT, &["not valid"]), None);
        let code = count_table(FIT).unwrap_or_default();
        assert!(
            code.contains("dnbinom(k, size = fit$theta, mu = mu)"),
            "{code}"
        );
        for step in [poisson_beside, robust, count_table] {
            assert_eq!(step(Fit::default()), None);
        }
    }
}
