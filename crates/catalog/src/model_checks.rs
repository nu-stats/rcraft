//! P8.7.2: the "you could" steps of a linear model's checks in Results. Each
//! is R code, run as a command from the Results window and shown there with
//! the code it ran, so it can be copied and run in plain R. All of it is base
//! R: no package to install. The model is the object `summary()` was given,
//! or its call run again (R sends the call only when that is safe: `lm()`
//! with plain arguments).

use rcraft_rcodegen::{is_syntactic, r_name, r_string};

/// Most cases or predictors one step names.
pub(crate) const MAX_NAMES: usize = 20;

/// The model a step works on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fit<'a> {
    /// The model object (`fit`), or empty.
    pub object: &'a str,
    /// The model's call as R deparsed it, or empty.
    pub call: &'a str,
    /// The data frame the call names, when it names one plainly, or empty.
    pub data: &'a str,
}

impl Fit<'_> {
    /// `fit <- ...`: the object, else the call. `None` when there is neither.
    pub fn line(&self) -> Option<String> {
        if !self.object.is_empty() {
            Some(format!("  fit <- {}\n", r_name(self.object)))
        } else if !self.call.is_empty() {
            Some(format!("  fit <- {}\n", self.call))
        } else {
            None
        }
    }

    /// The data frame, when it is a plain name.
    pub(crate) fn data(&self) -> Option<&str> {
        is_syntactic(self.data).then_some(self.data)
    }
}

/// `c("a", "b")` of at most [`MAX_NAMES`] row names.
pub(crate) fn rows_vector(rows: &[&str]) -> Option<String> {
    if rows.is_empty() {
        return None;
    }
    let names: Vec<String> = rows.iter().take(MAX_NAMES).map(|r| r_string(r)).collect();
    Some(format!("c({})", names.join(", ")))
}

/// The coefficients with HC3 robust standard errors (MacKinnon and White,
/// 1985), written out in base R: the sandwich (X'X)⁻¹ X' diag(e²/(1−h)²) X
/// (X'X)⁻¹, the same numbers as `sandwich::vcovHC(fit, type = "HC3")`.
pub fn robust_hc3(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         X <- stats::model.matrix(fit)\n  \
         e <- stats::residuals(fit)\n  \
         h <- stats::hatvalues(fit)\n  \
         stopifnot(\"a case with leverage 1 leaves HC3 undefined\" = all(h < 1))\n  \
         b <- stats::coef(fit)\n  \
         X <- X[, !is.na(b), drop = FALSE]\n  \
         b <- b[!is.na(b)]\n  \
         bread <- solve(crossprod(X))\n  \
         V <- bread %*% crossprod(X * (e / (1 - h))) %*% bread\n  \
         se <- sqrt(diag(V))\n  \
         t <- b / se\n  \
         out <- cbind(Estimate = b, `Std. Error` = se, `t value` = t,\n    \
         `Pr(>|t|)` = 2 * stats::pt(abs(t), fit$df.residual, lower.tail = FALSE))\n  \
         cat(\"Coefficients with HC3 robust standard errors\\n\")\n  \
         stats::printCoefmat(out)\n}})"
    ))
}

/// 95% bootstrap intervals for the coefficients: 2,000 resamples of the
/// rows, percentile intervals, seed 1 so the numbers come again.
pub fn bootstrap(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         X <- stats::model.matrix(fit)\n  \
         y <- stats::model.response(stats::model.frame(fit))\n  \
         set.seed(1)\n  \
         draws <- replicate(2000, {{\n    \
         i <- sample.int(nrow(X), replace = TRUE)\n    \
         stats::lm.fit(X[i, , drop = FALSE], y[i])$coefficients\n  }})\n  \
         ci <- t(apply(draws, 1, stats::quantile, c(0.025, 0.975), na.rm = TRUE))\n  \
         cat(\"Coefficients with bootstrap 95% intervals (2,000 resamples of the rows, percentile, seed 1)\\n\")\n  \
         print(cbind(Estimate = stats::coef(fit), ci))\n}})"
    ))
}

/// The model fitted again without `rows`, beside the model with them.
pub fn refit_without(fit: Fit, rows: &[&str]) -> Option<String> {
    let line = fit.line()?;
    let data = fit.data()?;
    let without = rows_vector(rows)?;
    let n = rows.len().min(MAX_NAMES);
    Some(format!(
        "local({{\n{line}  \
         without <- {without}\n  \
         fit2 <- stats::lm(stats::formula(fit), data = {data}[!(rownames({data}) %in% without), , drop = FALSE])\n  \
         a <- stats::coef(summary(fit))\n  \
         b <- stats::coef(summary(fit2))[rownames(a), , drop = FALSE]\n  \
         out <- cbind(a[, 1:2, drop = FALSE], b[, 1:2, drop = FALSE])\n  \
         colnames(out) <- c(\"All rows\", \"Std. Error\", \"Without the {n}\", \"Std. Error\")\n  \
         cat(\"Coefficients with all rows and without the {n} that pull the line\\n\")\n  \
         print(out, digits = 4)\n  \
         cat(\"\\nR-squared: \", format(summary(fit)$r.squared, digits = 3), \" with all rows, \",\n    \
         format(summary(fit2)$r.squared, digits = 3), \" without them\\n\", sep = \"\")\n}})"
    ))
}

/// A data frame of the rows that pull the line, to look at in Data. Returns
/// the code and the new data frame's name.
pub fn show_rows(fit: Fit, rows: &[&str]) -> Option<(String, String)> {
    let data = fit.data()?;
    let rows = rows_vector(rows)?;
    let name = format!("{data}_cases");
    Some((
        format!("{name} <- {data}[rownames({data}) %in% {rows}, , drop = FALSE]\n{name}"),
        name,
    ))
}

/// The model with a square of each numeric predictor added, and the F test
/// of the curve against the straight line.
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
         cat(\"The model with a square of each predictor added, and the F test of the curve\\n\")\n  \
         print(stats::coef(summary(curved)), digits = 4)\n  \
         cat(\"\\n\")\n  \
         print(stats::anova(fit, curved))\n}})",
        squares.join(" + ")
    ))
}

/// How closely the predictors' columns move together.
pub fn correlations(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         X <- stats::model.matrix(fit)\n  \
         X <- X[, colnames(X) != \"(Intercept)\", drop = FALSE]\n  \
         cat(\"Correlations between the predictors\\n\")\n  \
         print(round(stats::cor(X), 2))\n}})"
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
    fn each_step_names_the_model_and_the_rows_safely() {
        let code = robust_hc3(FIT).unwrap_or_default();
        assert!(code.starts_with("local({\n  fit <- fit\n"), "{code}");
        assert!(code.contains("crossprod(X * (e / (1 - h)))"));
        // the call when there is no object
        let call = Fit { object: "", ..FIT };
        assert!(bootstrap(call)
            .unwrap_or_default()
            .contains("fit <- lm(formula = mpg ~ wt + hp + drat, data = mtcars)\n"));
        let odd = Fit {
            object: "my fit",
            ..FIT
        };
        assert!(correlations(odd)
            .unwrap_or_default()
            .contains("fit <- `my fit`"));
        assert_eq!(robust_hc3(Fit::default()), None);

        let code =
            refit_without(FIT, &["Chrysler Imperial", "Toyota \"Corolla\""]).unwrap_or_default();
        assert!(code.contains("without <- c(\"Chrysler Imperial\", \"Toyota \\\"Corolla\\\"\")"));
        assert!(code.contains("data = mtcars[!(rownames(mtcars) %in% without), , drop = FALSE]"));
        assert!(code.contains("Without the 2"));
        // no plain data frame, no rows: no step
        let no_data = Fit { data: "", ..FIT };
        assert_eq!(refit_without(no_data, &["a"]), None);
        assert_eq!(refit_without(FIT, &[]), None);
        let (code, name) = show_rows(FIT, &["Lotus Europa"]).unwrap_or_default();
        assert_eq!(name, "mtcars_cases");
        assert!(
            code.starts_with("mtcars_cases <- mtcars[rownames(mtcars) %in% c(\"Lotus Europa\")")
        );

        let code = add_squares(FIT, &["wt", "hp", "bad name"]).unwrap_or_default();
        assert!(
            code.contains("stats::update(fit, . ~ . + I(wt^2) + I(hp^2))"),
            "{code}"
        );
        assert_eq!(add_squares(FIT, &["bad name"]), None);
        let many: Vec<String> = (0..50).map(|i| format!("r{i}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let code = refit_without(FIT, &many).unwrap_or_default();
        assert!(code.contains("\"r19\"") && !code.contains("\"r20\""));
    }
}
