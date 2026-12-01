Guide {
    command: "intreg",
    about: "Interval regression",
    points: &[
        p(
            "As Stata 19",
            "intreg lo hi x...: missing lo is left-censored, missing hi right-censored, equal values exact. Olsen's \
             parameters with both logs (constant-only and full), LR or Wald test, /lnsigma and sigma, fweights, \
             pweights, iweights, robust, clustered, factor variables, replay, predict (xb, stdp, stdf, pr, e, ystar).",
        ),
        p("As Stata 19 (options)", "noconstant (a Wald test, no constant-only fit), offset(), iterate()."),
        p(
            "As Stata 19 (estat)",
            "estat ic (r(S), n(), df(), fractional too), estat vce (covariance and correlation, format(), equation(), block, diag, wide tables in column chunks, factor variables, r(V)) and estat summarize (a varlist, equation, labels, noheader, the weights' row, clusters, factor variables, r(stats)) in Stata's layout; every other estat subcommand stops as Stata stops it (r(321)).",
        ),
        p(
            "As Stata 19 (margins)",
            "margins [if] [in] [, predict() dydx() at() atmeans level()]: the prediction averaged over the estimation sample (weighted with weights), dydx() of a variable or the discrete change of a factor from its base, at() settings and statistics, delta-method errors from the model's own variance (robust or clustered when the model was), t after tobit's default prediction and z otherwise, r(table), r(b) and r(V), in Stata's layout. Not yet: a marginlist, over(), post, vce(unconditional), eyex(), dyex(), eydx(), atmeans after a factor variable.",
        ),
        p("Not yet", "aweights, from(), constraints(), het(), interactions."),
    ],
}
