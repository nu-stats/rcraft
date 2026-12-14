//! P8.7o zero-inflated: the "you could" steps of a zero-inflated model's
//! checks in Results. Each is R run as a command and shown with the code it
//! ran, so it can be copied and run in plain R. The model is `pscl::zeroinfl`
//! (the pscl package, which RCraft installs only on the user's yes; the model
//! is already fitted when these steps are offered, so it is loaded).

use crate::model_checks::Fit;

/// The counts fitted without a zero part (a Poisson or negative binomial
/// model of the same count formula) beside the zero-inflated fit: the count
/// coefficients of both, the AICs and Vuong's test of the two.
pub fn without_zero_part(fit: Fit, negbin: bool) -> Option<String> {
    let line = fit.line()?;
    let (fitter, name) = if negbin {
        ("MASS::glm.nb(fml, data = dat)", "negative binomial")
    } else {
        (
            "stats::glm(fml, family = stats::poisson(), data = dat)",
            "Poisson",
        )
    };
    Some(format!(
        "local({{\n{line}  \
         fml <- stats::formula(fit$terms$count)\n  \
         environment(fml) <- globalenv()\n  \
         dat <- eval(fit$call$data, globalenv())\n  \
         plain <- {fitter}\n  \
         a <- stats::coef(summary(plain))\n  \
         b <- stats::coef(fit, model = \"count\")\n  \
         b <- b[names(b) != \"Log(theta)\"]\n  \
         out <- cbind(`Without a zero part` = a[names(b), 1], `With the zero part` = b)\n  \
         cat(\"The count coefficients of the {name} model without a zero part, beside the zero-inflated model's\\n\")\n  \
         print(out, digits = 4)\n  \
         cat(\"\\nAIC: \", format(stats::AIC(plain), digits = 6), \" without a zero part, \",\n    \
         format(stats::AIC(fit), digits = 6), \" with it\\n\\n\", sep = \"\")\n  \
         invisible(pscl::vuong(plain, fit))\n  \
         invisible(plain)\n}})"
    ))
}

/// The rows with each count, as the data show them and as the zero-inflated
/// model expects them (`predict(type = \"prob\")`), for 0 up to 10.
pub fn count_table(fit: Fit) -> Option<String> {
    let line = fit.line()?;
    Some(format!(
        "local({{\n{line}  \
         y <- fit$y\n  \
         p <- stats::predict(fit, type = \"prob\")\n  \
         top <- min(10, max(y))\n  \
         out <- data.frame(count = 0:top, seen = vapply(0:top, function(v) sum(y == v), 0),\n    \
         expected = round(colSums(p)[1:(top + 1)], 1))\n  \
         cat(\"Rows with each count: seen, and expected by the zero-inflated model\\n\")\n  \
         print(out, row.names = FALSE)\n}})"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIT: Fit = Fit {
        object: "fit",
        call: "pscl::zeroinfl(formula = y ~ x | z, data = d, dist = \"negbin\")",
        data: "d",
    };

    #[test]
    fn the_steps_are_written_out_for_both_distributions() {
        let nb = without_zero_part(FIT, true).unwrap_or_default();
        assert!(nb.contains("MASS::glm.nb(fml, data = dat)"), "{nb}");
        assert!(nb.contains("invisible(pscl::vuong(plain, fit))"));
        let p = without_zero_part(FIT, false).unwrap_or_default();
        assert!(
            p.contains("stats::glm(fml, family = stats::poisson()"),
            "{p}"
        );
        let t = count_table(FIT).unwrap_or_default();
        assert!(t.contains("type = \"prob\""), "{t}");
        assert_eq!(count_table(Fit::default()), None);
        assert_eq!(without_zero_part(Fit::default(), false), None);
    }
}
