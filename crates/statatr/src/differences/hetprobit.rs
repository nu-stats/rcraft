Guide {
    command: "hetprobit",
    about: "Heteroskedastic probit",
    points: &[
        p(
            "As Stata 19",
            "hetprobit y x..., het(z...): its probit fit first (Fitting probit model), then the full model from it, \
             the Wald test of the slopes and the LR (Wald with robust) test of lnsigma = 0, fweights, pweights, \
             iweights, robust, clustered, replay, predict pr, xb, stdp and sigma.",
        ),
        p("As Stata 19 (options)", "noconstant, offset(), iterate() (the probit fit always runs to convergence)."),
        p(
            "As Stata 19 (estat)",
            "estat ic (r(S), n(), df(), fractional too), estat vce (covariance and correlation, format(), equation(), block, diag, wide tables in column chunks, factor variables, r(V)) and estat summarize (a varlist, equation, labels, noheader, the weights' row, clusters, factor variables, r(stats)) in Stata's layout; every other estat subcommand stops as Stata stops it (r(321)).",
        ),
        p(
            "As Stata 19 (margins)",
            "margins [if] [in] [, predict() dydx() at() atmeans level()]: the prediction averaged over the estimation sample (weighted with weights), dydx() of a variable or the discrete change of a factor from its base, at() settings and statistics, delta-method errors from the model's own variance (robust or clustered when the model was), t after tobit's default prediction and z otherwise, r(table), r(b) and r(V), in Stata's layout. Not yet: a marginlist, over(), post, vce(unconditional), eyex(), dyex(), eydx(), atmeans after a factor variable.",
        ),
        p("Not yet", "factor variables, from(), constraints()."),
    ],
}
