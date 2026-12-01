Guide {
    command: "truncreg",
    about: "Truncated regression",
    points: &[
        p(
            "As Stata 19",
            "truncreg y x..., ll(#) ul(#): the rows outside the limits are dropped and counted, sigma is a parameter, \
             the Wald test, fweights, aweights (rescaled to the rows), pweights, iweights, robust, clustered, replay, \
             predict xb and stdp. Stata's derivatives are numerical and ours exact, so estimates agree to about 1e-7.",
        ),
        p("As Stata 19 (options)", "offset(), iterate() when it converges within the limit (an unconverged search differs from Stata's numerical derivatives and stops with a message)."),
        p(
            "As Stata 19 (estat)",
            "estat ic (r(S), n(), df(), fractional too), estat vce (covariance and correlation, format(), equation(), block, diag, wide tables in column chunks, factor variables, r(V)) and estat summarize (a varlist, equation, labels, noheader, the weights' row, clusters, factor variables, r(stats)) in Stata's layout; every other estat subcommand stops as Stata stops it (r(321)).",
        ),
        p(
            "As Stata 19 (margins)",
            "margins [if] [in] [, predict() dydx() at() atmeans level()]: the prediction averaged over the estimation sample (weighted with weights), dydx() of a variable or the discrete change of a factor from its base, at() settings and statistics, delta-method errors from the model's own variance (robust or clustered when the model was), t after tobit's default prediction and z otherwise, r(table), r(b) and r(V), in Stata's layout. Not yet: a marginlist, over(), post, vce(unconditional), eyex(), dyex(), eydx(), atmeans after a factor variable.",
        ),
        p("Not yet", "factor variables, noconstant (the variances differ from Stata's by about 1e-3), from(), constraints(), other predict statistics."),
    ],
}
