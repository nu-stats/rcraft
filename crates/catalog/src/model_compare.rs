//! P8.7.4: Compare models in Results. Linear models pinned in a session are
//! put side by side: each term with its estimate and R's stars, R², adjusted
//! R², AIC, BIC and the rows used, with the test that says which fits better
//! and whether the rows are the same. This is the R each step runs: the
//! printed one is added to the Script from the Compare window, and the same
//! steps are run out of sight once to fill the window with R's numbers (see
//! [`rcraft_rproto::compare`]). All of it is base R: no package to install.
//!
//! A pinned model is its call run again (R sends the call only when that is
//! safe: `lm()` with plain arguments), else the object `summary()` was given,
//! so a name used again for another model does not change a pin.
//!
//! Models are nested when each one's columns lie inside the next larger
//! model's; then `anova()` gives the F test of each against the one before.
//! The comparison is valid only on the same rows and the same outcome. When
//! the rows differ, the models can be fitted again on the rows with every
//! variable present (`common`), which needs one plain data frame for all.

use rcraft_rcodegen::{is_syntactic, r_name, r_string};
/// Most models compared (the same count as `rcraft_rproto::compare::MAX_MODELS`).
pub const MAX_MODELS: usize = 5;

use crate::model_checks::Fit;

/// The kind of model compared; the two or more models are always of one kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Family {
    /// `lm()`: the F test, R² and adjusted R².
    #[default]
    Linear,
    /// `glm(..., family = binomial)`: the likelihood-ratio test, McFadden's R²
    /// and the deviance.
    Logistic,
    /// `glm(..., family = poisson)`: the likelihood-ratio test, the deviance
    /// and Pearson's chi-square over its degrees of freedom.
    Poisson,
    /// `pscl::zeroinfl()` (Poisson or negative binomial counts): the
    /// likelihood-ratio test worked on both parts together, the log
    /// likelihood and Pearson's chi-square over its degrees of freedom.
    ZeroInfl,
    /// `MASS::glm.nb()`: the likelihood-ratio test on the log likelihood, the
    /// log likelihood and Pearson's chi-square over its degrees of freedom.
    NegBin,
}

/// The model as R code: its call, else its object.
fn expr(fit: &Fit) -> Option<String> {
    if !fit.call.is_empty() {
        Some(fit.call.to_string())
    } else if !fit.object.is_empty() {
        Some(r_name(fit.object))
    } else {
        None
    }
}

/// The one plain data frame every model names, when they all do.
pub fn shared_data<'a>(models: &[Fit<'a>]) -> Option<&'a str> {
    let first = models.first()?.data;
    (is_syntactic(first) && models.iter().all(|m| m.data == first)).then_some(first)
}

/// Fitted again on the rows every model can use.
const COMMON: &str = "  common_rows <- @DATA@\n  \
    vars <- unique(unlist(lapply(models, function(x) all.vars(stats::formula(x)))))\n  \
    common_rows <- common_rows[stats::complete.cases(common_rows[, intersect(vars, names(common_rows)), drop = FALSE]), , drop = FALSE]\n  \
    models <- lapply(models, function(x) stats::update(x, data = common_rows))\n";

/// What both versions work out: the rows each model used, whether they are
/// the same, the outcomes, and, for nested models, R's F tests.
const WORK: &str = "  rows <- lapply(models, function(x) rownames(stats::model.frame(x)))\n  \
    same_rows <- all(vapply(rows, function(r) setequal(r, rows[[1L]]), NA))\n  \
    every <- Reduce(intersect, rows)\n  \
    response <- vapply(models, function(x) paste(deparse(stats::formula(x)[[2L]]), collapse = \"\"), \"\")\n  \
    same_response <- length(unique(response)) == 1L\n  \
    size <- vapply(models, function(x) @RANK@, 1)\n  \
    ord <- order(size)\n  \
    inside <- function(small, big) {\n    \
    @INSIDE@}\n  \
    nested <- same_rows && same_response && all(diff(size[ord]) > 0) &&\n    \
    length(unique(lapply(models, function(x) unname(stats::weights(x))))) == 1L &&\n    \
    length(unique(lapply(models, function(x) unname(x$offset)))) == 1L &&\n    \
    all(vapply(seq_len(length(ord) - 1L), function(i) inside(models[[ord[i]]], models[[ord[i + 1L]]]), NA))\n  \
    test <- if (nested) @TEST_CODE@ else NULL\n";

/// A linear or generalized linear model's design: each model's columns lie
/// inside the next larger model's.
const INSIDE_GLM: &str = "xb <- stats::model.matrix(big)\n    \
    xs <- stats::model.matrix(small)[rownames(xb), , drop = FALSE]\n    \
    qr(cbind(xb, xs))$rank == qr(xb)$rank\n  ";

/// A zero-inflated model's design: both parts lie inside the larger model's.
const INSIDE_ZEROINFL: &str = "all(vapply(c(\"count\", \"zero\"), function(part) {\n      \
    xb <- stats::model.matrix(big, model = part)\n      \
    xs <- stats::model.matrix(small, model = part)[rownames(xb), , drop = FALSE]\n      \
    qr(cbind(xb, xs))$rank == qr(xb)$rank\n    }, NA))\n  ";

/// What a zero-inflated model needs before the tables: its coefficients of
/// both parts in one matrix (the count part's as `count: x`, the zero part's
/// as `zero: x`), and the likelihood-ratio test of each model against the one
/// before it, which has the columns of `anova(..., test = "Chisq")`.
const PRELUDE_ZEROINFL: &str = "  zi_coef <- function(x) {\n    \
    cf <- stats::coef(summary(x))\n    \
    count <- cf$count[rownames(cf$count) != \"Log(theta)\", , drop = FALSE]\n    \
    theta <- cf$count[rownames(cf$count) == \"Log(theta)\", , drop = FALSE]\n    \
    rownames(count) <- paste0(\"count: \", rownames(count))\n    \
    zero <- cf$zero\n    \
    rownames(zero) <- paste0(\"zero: \", rownames(zero))\n    \
    rbind(count, zero, theta)\n  }\n  \
    zi_lrt <- function(ms) {\n    \
    ll <- vapply(ms, function(m) as.numeric(stats::logLik(m)), 1)\n    \
    k <- vapply(ms, function(m) attr(stats::logLik(m), \"df\"), 1)\n    \
    lr <- c(NA, 2 * diff(ll))\n    \
    df <- c(NA, diff(k))\n    \
    data.frame(`Resid. Df` = ms[[1L]]$n - k, Df = df, Deviance = lr,\n      \
    `Pr(>Chi)` = stats::pchisq(lr, df, lower.tail = FALSE), check.names = FALSE)\n  }\n";

/// The printed version: tables and the test, as R prints them.
const SHOW: &str = "  stars <- function(p) trimws(as.character(stats::symnum(p, corr = FALSE, na = FALSE,\n    \
    cutpoints = c(0, 0.001, 0.01, 0.05, 0.1, 1), symbols = c(\"***\", \"**\", \"*\", \".\", \" \"))))\n  \
    cf <- lapply(models, function(x) @COEF@)\n  \
    terms <- unique(unlist(lapply(cf, rownames)))\n  \
    cell <- function(m, t) if (t %in% rownames(m)) paste0(sprintf(\"%.3f\", m[t, 1L]), stars(m[t, 4L])) else \"\"\n  \
    coefs <- data.frame(Term = terms, matrix(unlist(lapply(cf, function(m) vapply(terms, cell, m = m, \"\"))),\n    \
    nrow = length(terms), dimnames = list(NULL, names(models))), check.names = FALSE)\n  \
    cat(\"Coefficients, with R's stars: *** p < .001, ** p < .01, * p < .05, . p < .1\\n\")\n  \
    print(coefs, row.names = FALSE, right = FALSE)\n  \
    @FIT@cat(\"\\nFit\\n\")\n  \
    print(fit, row.names = FALSE, right = FALSE)\n  \
    if (!same_response) {\n    \
    cat(\"\\nThe models have different outcomes, so @R2@, AIC, BIC and the @TEST@ do not compare them.\\n\")\n  } else if (!same_rows) {\n    \
    cat(\"\\nThe models used different rows (\", paste(vapply(rows, length, 1), collapse = \", \"), \"), so AIC, BIC and the @TEST@ do not compare them. \",\n      \
    length(every), \" rows are used by every model.\\n\", sep = \"\")\n  } else if (nested) {\n    \
    cat(\"\\n@Test@ of each model against the one before it (each is nested in the next)\\n\")\n    \
    print(test)\n  } else {\n    \
    cat(\"\\nThe models are not nested, so no @TEST@ applies. Compare AIC and BIC: lower is better.\\n\")\n  }\n  \
    invisible(NULL)\n";

/// A linear model's fit measures, as printed.
const FIT_LINEAR: &str = "fit <- vapply(models, function(x) {\n    s <- summary(x)\n    \
    c(sprintf(\"%.3f\", s$r.squared), sprintf(\"%.3f\", s$adj.r.squared), sprintf(\"%.2f\", stats::AIC(x)),\n      \
    sprintf(\"%.2f\", stats::BIC(x)), sprintf(\"%d\", as.integer(stats::nobs(x))))\n  }, character(5L))\n  \
    fit <- data.frame(Measure = c(\"R-squared\", \"Adjusted R-squared\", \"AIC\", \"BIC\", \"Rows used\"), fit, check.names = FALSE)\n  ";

/// A logistic model's fit measures, as printed: McFadden's R² (one minus
/// the deviance over the deviance with the intercept alone) and the deviance
/// in place of R² and adjusted R².
const FIT_LOGISTIC: &str = "fit <- vapply(models, function(x) {\n    \
    c(sprintf(\"%.3f\", 1 - stats::deviance(x) / x$null.deviance), sprintf(\"%.2f\", stats::deviance(x)),\n      \
    sprintf(\"%.2f\", stats::AIC(x)), sprintf(\"%.2f\", stats::BIC(x)), sprintf(\"%d\", as.integer(stats::nobs(x))))\n  }, character(5L))\n  \
    fit <- data.frame(Measure = c(\"McFadden R-squared\", \"Deviance\", \"AIC\", \"BIC\", \"Rows used\"), fit, check.names = FALSE)\n  ";

/// A Poisson model's fit measures, as printed: the deviance and Pearson's
/// chi-square over its degrees of freedom (about 1 when the counts vary as
/// much as the Poisson model expects) in place of R² and adjusted R².
const FIT_POISSON: &str = "fit <- vapply(models, function(x) {\n    \
    c(sprintf(\"%.2f\", stats::deviance(x)), sprintf(\"%.2f\", sum(stats::residuals(x, \"pearson\")^2) / x$df.residual),\n      \
    sprintf(\"%.2f\", stats::AIC(x)), sprintf(\"%.2f\", stats::BIC(x)), sprintf(\"%d\", as.integer(stats::nobs(x))))\n  }, character(5L))\n  \
    fit <- data.frame(Measure = c(\"Deviance\", \"Pearson chi-squared / df\", \"AIC\", \"BIC\", \"Rows used\"), fit, check.names = FALSE)\n  ";

/// A zero-inflated model's fit measures, as printed: the log likelihood and
/// Pearson's chi-square over its degrees of freedom in place of R² and
/// adjusted R².
const FIT_ZEROINFL: &str = "fit <- vapply(models, function(x) {\n    \
    c(sprintf(\"%.2f\", as.numeric(stats::logLik(x))), sprintf(\"%.2f\", sum(stats::residuals(x, \"pearson\")^2) / x$df.residual),\n      \
    sprintf(\"%.2f\", stats::AIC(x)), sprintf(\"%.2f\", stats::BIC(x)), sprintf(\"%d\", as.integer(x$n)))\n  }, character(5L))\n  \
    fit <- data.frame(Measure = c(\"Log likelihood\", \"Pearson chi-squared / df\", \"AIC\", \"BIC\", \"Rows used\"), fit, check.names = FALSE)\n  ";

/// The version run out of sight: the numbers, one line each.
const FACTS: &str = "  num <- function(x) if (length(x) == 1L && is.numeric(x) && is.finite(x)) sprintf(\"%.15g\", x) else \"NA\"\n  \
    word <- function(x) substr(gsub(\"[[:cntrl:]]\", \" \", paste(as.character(x), collapse = \" \")), 1L, 200L)\n  \
    line <- function(...) cat(paste(c(...), collapse = \"\\t\"), \"\\n\", sep = \"\")\n  \
    line(\"compare\", length(models), @REFIT@)\n  \
    line(\"rows\", if (same_rows) \"same\" else \"differ\", num(length(every)))\n  \
    line(\"response\", if (same_response) \"same\" else \"differ\")\n  \
    kind <- vapply(models, function(x) if (inherits(x, \"negbin\")) \"negbin log\" else if (inherits(x, \"glm\")) paste(x$family$family, x$family$link) else if (inherits(x, \"zeroinfl\")) paste(\"zeroinfl\", x$dist) else class(x)[1L], \"\")\n  \
    line(\"kind\", word(paste(unique(kind), collapse = \" + \")))\n  \
    for (i in seq_along(models)) {\n    \
    x <- models[[i]]\n    s <- summary(x)\n    \
    line(\"model\", i, word(names(models)[i]), word(paste(deparse(stats::formula(x), width.cutoff = 500L), collapse = \"\")),\n      \
    word(response[i]), num(@NOBS@), num(@RANK@), num(x$df.residual), num(stats::deviance(x)),\n      \
    @R2_FACTS@, num(as.numeric(stats::logLik(x))),\n      \
    num(stats::AIC(x)), num(stats::BIC(x)), @DISP@)\n    \
    cf <- @COEF@\n    \
    for (j in seq_len(min(nrow(cf), 100L))) {\n      \
    line(\"coef\", i, word(rownames(cf)[j]), num(cf[j, 1L]), num(cf[j, 2L]), num(cf[j, 4L]))\n    }\n  }\n  \
    if (is.null(test)) {\n    line(\"nested\", \"none\")\n  } else {\n    \
    line(\"nested\", paste(ord, collapse = \" \"))\n    \
    for (i in 2:nrow(test)) {\n      \
    line(\"step\", ord[i - 1L], ord[i], @STEP@)\n    }\n  }\n";

/// Each kind's pieces: the test of nested models, its name, the fit
/// measures printed and sent, and the step line's numbers.
struct Kind {
    anova: &'static str,
    test: &'static str,
    test_capital: &'static str,
    r2: &'static str,
    fit: &'static str,
    r2_facts: &'static str,
    disp: &'static str,
    step: &'static str,
    /// A model's number of parameters, the columns of its design inside the
    /// next larger model's, the test of each model against the one before, the
    /// coefficients as one matrix, and what is defined before the tables.
    rank: &'static str,
    nobs: &'static str,
    inside: &'static str,
    test_code: &'static str,
    coef: &'static str,
    prelude: &'static str,
}

const LINEAR: Kind = Kind {
    anova: "unname(models[ord])",
    test: "F test",
    test_capital: "F test",
    r2: "R-squared",
    fit: FIT_LINEAR,
    r2_facts: "num(s$r.squared), num(s$adj.r.squared), num(s$sigma)",
    disp: "\"NA\"",
    step: "num(test[i, \"Df\"]), num(test[i, \"Res.Df\"]),\n        \
           num(test[i, \"Sum of Sq\"]), num(test[i, \"F\"]), num(test[i, \"Pr(>F)\"])",
    rank: "x$rank",
    nobs: "stats::nobs(x)",
    inside: INSIDE_GLM,
    test_code: "do.call(stats::anova, unname(models[ord]))",
    coef: "stats::coef(summary(x))",
    prelude: "",
};

/// A logistic model's likelihood-ratio test: `anova(..., test = "Chisq")`
/// gives the drop in deviance, which is the chi-square, in the step line's
/// F place (the sum of squares is `NA`).
const LOGISTIC: Kind = Kind {
    anova: "c(unname(models[ord]), list(test = \"Chisq\"))",
    test: "likelihood-ratio test",
    test_capital: "Likelihood-ratio test",
    r2: "McFadden R-squared",
    fit: FIT_LOGISTIC,
    r2_facts: "num(1 - stats::deviance(x) / x$null.deviance), \"NA\", \"NA\"",
    disp: "\"NA\"",
    step: "num(test[i, \"Df\"]), num(test[i, \"Resid. Df\"]),\n        \
           \"NA\", num(test[i, \"Deviance\"]), num(test[i, \"Pr(>Chi)\"])",
    rank: LINEAR.rank,
    nobs: LINEAR.nobs,
    inside: INSIDE_GLM,
    test_code: "do.call(stats::anova, c(unname(models[ord]), list(test = \"Chisq\")))",
    coef: LINEAR.coef,
    prelude: "",
};

/// A Poisson model is compared as a logistic one is, by the likelihood-ratio
/// test; it has no R², and its dispersion is sent in the model line.
const POISSON: Kind = Kind {
    anova: LOGISTIC.anova,
    test: LOGISTIC.test,
    test_capital: LOGISTIC.test_capital,
    r2: "deviance",
    fit: FIT_POISSON,
    r2_facts: "\"NA\", \"NA\", \"NA\"",
    disp: "num(sum(stats::residuals(x, \"pearson\")^2) / x$df.residual)",
    step: LOGISTIC.step,
    rank: LINEAR.rank,
    nobs: LINEAR.nobs,
    inside: INSIDE_GLM,
    test_code: LOGISTIC.test_code,
    coef: LINEAR.coef,
    prelude: "",
};

/// A zero-inflated model is compared by the likelihood-ratio test too, worked
/// on both parts together (`zi_lrt`, the columns of `anova(..., test = "Chisq")`);
/// it has no deviance, its log likelihood is sent in the model line, and its
/// dispersion is Pearson's chi-square over the residual degrees of freedom.
const ZEROINFL: Kind = Kind {
    anova: LOGISTIC.anova,
    test: LOGISTIC.test,
    test_capital: LOGISTIC.test_capital,
    r2: "log likelihood",
    fit: FIT_ZEROINFL,
    r2_facts: "\"NA\", \"NA\", \"NA\"",
    disp: POISSON.disp,
    step: LOGISTIC.step,
    rank: "attr(stats::logLik(x), \"df\")",
    nobs: "x$n",
    inside: INSIDE_ZEROINFL,
    test_code: "zi_lrt(unname(models[ord]))",
    coef: "zi_coef(x)",
    prelude: PRELUDE_ZEROINFL,
};

/// A negative binomial model's fit measures, as printed: the log likelihood
/// (the deviance changes with each model's own theta, so it does not compare)
/// and Pearson's chi-square over its degrees of freedom.
const FIT_NEGBIN: &str = "fit <- vapply(models, function(x) {\n    \
    c(sprintf(\"%.2f\", as.numeric(stats::logLik(x))), sprintf(\"%.2f\", sum(stats::residuals(x, \"pearson\")^2) / x$df.residual),\n      \
    sprintf(\"%.2f\", stats::AIC(x)), sprintf(\"%.2f\", stats::BIC(x)), sprintf(\"%d\", as.integer(stats::nobs(x))))\n  }, character(5L))\n  \
    fit <- data.frame(Measure = c(\"Log likelihood\", \"Pearson chi-squared / df\", \"AIC\", \"BIC\", \"Rows used\"), fit, check.names = FALSE)\n  ";

/// The likelihood-ratio test of each negative binomial model against the one
/// before it, from the log likelihoods (each model has its own theta, which
/// counts as a parameter in both); the columns of `anova(..., test = "Chisq")`.
const PRELUDE_NEGBIN: &str = "  nb_lrt <- function(ms) {\n    \
    ll <- vapply(ms, function(m) as.numeric(stats::logLik(m)), 1)\n    \
    k <- vapply(ms, function(m) attr(stats::logLik(m), \"df\"), 1)\n    \
    lr <- c(NA, 2 * diff(ll))\n    \
    df <- c(NA, diff(k))\n    \
    data.frame(`Resid. Df` = vapply(ms, function(m) m$df.residual, 1), Df = df, Deviance = lr,\n      \
    `Pr(>Chi)` = stats::pchisq(lr, df, lower.tail = FALSE), check.names = FALSE)\n  }\n";

/// A negative binomial model is compared by the likelihood-ratio test on the
/// log likelihoods (`nb_lrt`); like a zero-inflated model it has no deviance
/// to compare, and its dispersion is Pearson's chi-square over the residual
/// degrees of freedom.
const NEGBIN: Kind = Kind {
    anova: LOGISTIC.anova,
    test: LOGISTIC.test,
    test_capital: LOGISTIC.test_capital,
    r2: "log likelihood",
    fit: FIT_NEGBIN,
    r2_facts: "\"NA\", \"NA\", \"NA\"",
    disp: POISSON.disp,
    step: LOGISTIC.step,
    rank: "attr(stats::logLik(x), \"df\")",
    nobs: LINEAR.nobs,
    inside: INSIDE_GLM,
    test_code: "nb_lrt(unname(models[ord]))",
    coef: LINEAR.coef,
    prelude: PRELUDE_NEGBIN,
};

/// The R that compares `models` (two to [`MAX_MODELS`], each its call or
/// object). `show` gives the version a reader runs, printed as R prints it;
/// without it the version that prints the numbers, one line each, for the
/// window. `common` fits each model again on the rows every model can use,
/// which needs one plain data frame for all of them ([`shared_data`]).
/// `family` says what is compared: linear models, logistic models
/// (`glm(..., family = binomial)`: the likelihood-ratio test in place of the
/// F test, McFadden's R² and the deviance in place of R² and adjusted R²) or
/// Poisson models (the likelihood-ratio test, the deviance and Pearson's
/// chi-square over df).
pub fn compare(models: &[Fit], common: bool, show: bool, family: Family) -> Option<String> {
    if models.len() < 2 || models.len() > MAX_MODELS {
        return None;
    }
    let list: Option<Vec<String>> = models
        .iter()
        .enumerate()
        .map(|(i, m)| Some(format!("{} = {}", r_string(&label(i + 1)), expr(m)?)))
        .collect();
    let list = list?.join(",\n    ");
    let refit = if common {
        COMMON.replace("@DATA@", &r_name(shared_data(models)?))
    } else {
        String::new()
    };
    let k = match family {
        Family::Linear => &LINEAR,
        Family::Logistic => &LOGISTIC,
        Family::Poisson => &POISSON,
        Family::ZeroInfl => &ZEROINFL,
        Family::NegBin => &NEGBIN,
    };
    let tail = if show {
        SHOW.replace("@FIT@", k.fit)
            .replace("@R2@", k.r2)
            .replace("@TEST@", k.test)
            .replace("@Test@", k.test_capital)
    } else {
        FACTS
            .replace("@REFIT@", if common { "1" } else { "0" })
            .replace("@R2_FACTS@", k.r2_facts)
            .replace("@DISP@", k.disp)
            .replace("@STEP@", k.step)
    };
    let work = WORK
        .replace("@RANK@", k.rank)
        .replace("@INSIDE@", k.inside)
        .replace("@TEST_CODE@", k.test_code);
    let tail = tail
        .replace("@COEF@", k.coef)
        .replace("@RANK@", k.rank)
        .replace("@NOBS@", k.nobs);
    let prelude = k.prelude;
    Some(format!(
        "local({{\n  models <- list(\n    {list})\n{prelude}{refit}{work}{tail}}})"
    ))
}

/// "Model 1": a pinned model's name, from 1.
pub fn label(i: usize) -> String {
    format!("Model {i}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit<'a>(call: &'a str) -> Fit<'a> {
        Fit {
            object: "",
            call,
            data: "mtcars",
        }
    }

    const SMALL: &str = "lm(formula = mpg ~ wt + hp, data = mtcars)";
    const BIG: &str = "lm(formula = mpg ~ wt + hp + drat, data = mtcars)";

    #[test]
    fn the_printed_code_names_each_model_by_its_call() {
        let code =
            compare(&[fit(SMALL), fit(BIG)], false, true, Family::Linear).unwrap_or_default();
        assert!(
            code.starts_with(&format!(
                "local({{\n  models <- list(\n    \"Model 1\" = {SMALL},\n    \"Model 2\" = {BIG})\n  rows <- "
            )),
            "{code}"
        );
        assert!(code.contains("do.call(stats::anova, unname(models[ord]))"));
        assert!(code.contains("stats::symnum(p, corr = FALSE"));
        assert!(code.ends_with("  invisible(NULL)\n})"));
        assert!(!code.contains("common_rows"), "{code}");
        assert!(
            !code.contains("line(\"model\""),
            "the printed version prints no data lines"
        );
    }

    #[test]
    fn the_numbers_version_prints_a_line_for_each_fact() {
        let code =
            compare(&[fit(SMALL), fit(BIG)], false, false, Family::Linear).unwrap_or_default();
        assert!(code.contains("line(\"compare\", length(models), 0)"));
        assert!(code.contains("line(\"step\", ord[i - 1L], ord[i]"));
        assert!(!code.contains("print(coefs"));
        assert!(!code.contains('@'), "every placeholder is filled: {code}");
    }

    #[test]
    fn rows_in_common_are_fitted_again_when_one_data_frame_is_named() {
        let code = compare(&[fit(SMALL), fit(BIG)], true, true, Family::Linear).unwrap_or_default();
        assert!(code.contains("common_rows <- mtcars\n"), "{code}");
        assert!(code.contains("stats::update(x, data = common_rows)"));
        assert!(!code.contains("line(\"compare\""));
        let facts =
            compare(&[fit(SMALL), fit(BIG)], true, false, Family::Linear).unwrap_or_default();
        assert!(facts.contains("line(\"compare\", length(models), 1)"));
        // models from different data frames, or none named, are not refit
        let other = Fit {
            data: "cars",
            ..fit(BIG)
        };
        assert_eq!(
            compare(&[fit(SMALL), other], true, true, Family::Linear),
            None
        );
        let none = Fit {
            data: "",
            ..fit(SMALL)
        };
        assert_eq!(shared_data(&[none, none]), None);
        assert_eq!(shared_data(&[fit(SMALL), fit(BIG)]), Some("mtcars"));
    }

    const LOGIT_SMALL: &str = "glm(formula = am ~ wt, family = binomial, data = mtcars)";
    const LOGIT_BIG: &str = "glm(formula = am ~ wt + hp, family = binomial, data = mtcars)";

    #[test]
    fn logistic_models_get_the_likelihood_ratio_test_and_mcfadden() {
        let models = [fit(LOGIT_SMALL), fit(LOGIT_BIG)];
        let show = compare(&models, false, true, Family::Logistic).unwrap_or_default();
        assert!(show.contains("list(test = \"Chisq\")"), "{show}");
        assert!(show.contains("\"McFadden R-squared\", \"Deviance\""));
        assert!(show.contains("Likelihood-ratio test of each model"));
        assert!(!show.contains("F test") && !show.contains('@'), "{show}");
        let facts = compare(&models, false, false, Family::Logistic).unwrap_or_default();
        assert!(facts.contains("Pr(>Chi)") && facts.contains("x$null.deviance"));
        assert!(!facts.contains('@'), "{facts}");
        if std::env::var("RCRAFT_PRINT_COMPARE").is_ok() {
            println!("{show}\n#----\n{facts}");
        }
        // the linear version is as it was
        let linear =
            compare(&[fit(SMALL), fit(BIG)], false, true, Family::Linear).unwrap_or_default();
        assert!(linear.contains("F test of each model") && !linear.contains("Chisq"));
    }

    const POIS_SMALL: &str = "glm(formula = carb ~ wt, family = poisson, data = mtcars)";
    const POIS_BIG: &str = "glm(formula = carb ~ wt + hp, family = poisson, data = mtcars)";

    #[test]
    fn poisson_models_get_the_likelihood_ratio_test_the_deviance_and_the_dispersion() {
        let models = [fit(POIS_SMALL), fit(POIS_BIG)];
        let show = compare(&models, false, true, Family::Poisson).unwrap_or_default();
        assert!(show.contains("list(test = \"Chisq\")"), "{show}");
        assert!(
            show.contains("\"Deviance\", \"Pearson chi-squared / df\", \"AIC\""),
            "{show}"
        );
        assert!(show.contains("Likelihood-ratio test of each model"));
        assert!(!show.contains("McFadden") && !show.contains('@'), "{show}");
        let facts = compare(&models, false, false, Family::Poisson).unwrap_or_default();
        assert!(facts.contains("Pr(>Chi)") && facts.contains("\"pearson\""));
        assert!(
            !facts.contains("null.deviance") && !facts.contains('@'),
            "{facts}"
        );
        // the models are nested only when they share one offset
        assert!(show.contains("unname(x$offset)"));
    }

    #[test]
    fn a_model_is_its_call_else_its_object_and_the_count_is_bounded() {
        let object = Fit {
            object: "my fit",
            call: "",
            data: "",
        };
        let code = compare(&[object, fit(BIG)], false, true, Family::Linear).unwrap_or_default();
        assert!(code.contains("\"Model 1\" = `my fit`"), "{code}");
        // the call wins when both are there
        let both = Fit {
            object: "fit",
            ..fit(SMALL)
        };
        let code = compare(&[both, fit(BIG)], false, true, Family::Linear).unwrap_or_default();
        assert!(code.contains(&format!("\"Model 1\" = {SMALL}")));
        assert_eq!(compare(&[fit(SMALL)], false, true, Family::Linear), None);
        assert_eq!(compare(&[], false, true, Family::Linear), None);
        assert_eq!(
            compare(&[Fit::default(), fit(BIG)], false, true, Family::Linear),
            None
        );
        let six = vec![fit(SMALL); MAX_MODELS + 1];
        assert_eq!(compare(&six, false, true, Family::Linear), None);
        assert!(compare(&six[..MAX_MODELS], false, true, Family::Linear).is_some());
    }

    #[test]
    fn zero_inflated_models_are_tested_on_both_parts_together() {
        let zi = "zeroinfl(formula = art ~ fem | ment, data = bio, dist = \"negbin\")";
        let big = "zeroinfl(formula = art ~ fem + ment | ment, data = bio, dist = \"negbin\")";
        let models = [fit(zi), fit(big)];
        let show = compare(&models, false, true, Family::ZeroInfl).unwrap_or_default();
        assert!(show.contains("zi_lrt(unname(models[ord]))"), "{show}");
        assert!(show.contains("model = part") && show.contains("Log likelihood"));
        assert!(show.contains("cf <- lapply(models, function(x) zi_coef(x))"));
        assert!(!show.contains("x$rank") && !show.contains("stats::nobs"));
        let facts = compare(&models, true, false, Family::ZeroInfl).unwrap_or_default();
        assert!(facts.contains("paste(\"zeroinfl\", x$dist)") && facts.contains("common_rows"));
        assert!(
            facts.contains("num(x$n)") && !facts.contains("@"),
            "{facts}"
        );
        // the other families keep their own tests
        let lm = compare(&models, false, true, Family::Linear).unwrap_or_default();
        assert!(lm.contains("do.call(stats::anova, unname(models[ord]))"));
    }

    #[test]
    fn negative_binomial_models_are_tested_on_their_log_likelihoods() {
        let nb = "glm.nb(formula = art ~ fem, data = bio)";
        let big = "glm.nb(formula = art ~ fem + ment, data = bio)";
        let models = [fit(nb), fit(big)];
        let show = compare(&models, false, true, Family::NegBin).unwrap_or_default();
        assert!(show.contains("nb_lrt(unname(models[ord]))"), "{show}");
        assert!(show.contains("Log likelihood") && show.contains("stats::nobs"));
        assert!(!show.contains("x$deviance") && !show.contains("zi_"));
        let facts = compare(&models, true, false, Family::NegBin).unwrap_or_default();
        assert!(facts.contains("negbin log"), "{facts}");
        assert!(
            facts.contains("common_rows") && !facts.contains("@"),
            "{facts}"
        );
    }
}
