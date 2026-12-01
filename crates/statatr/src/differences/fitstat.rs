Guide {
    command: "fitstat",
    about: "SPost13's fitstat after logit, ologit and poisson (fitstat, no options)",
    points: &[
        p(
            "In R",
            "stata_fitstat prints the log-likelihoods, the deviance, the likelihood-ratio test, the \
             pseudo R-squareds (McFadden, adjusted, McKelvey and Zavoina, Cox-Snell, Cragg-Uhler, \
             Efron and Tjur after logit, the count and adjusted count after logit and ologit), AIC, \
             BIC and the variances of e and y-star, with Stata's rows for each model, and leaves \
             them in r(). Needs the add-on in Stata.",
        ),
        p(
            "Not yet",
            "The options save, using, diff, force, ic, bic and saving(); a list of models; probit, \
             oprobit, mlogit, nbreg and the other models; weights, robust or clustered errors, \
             factor variables.",
        ),
    ],
}
