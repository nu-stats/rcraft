Guide {
    command: "heckman",
    about: "Heckman selection model",
    points: &[
        p(
            "As Stata 19",
            "heckman y x..., select([s =] z...) by maximum likelihood from the two-step start, or twostep: the \
             iteration log, the equations, /athrho, /lnsigma, rho, sigma, lambda, the LR (Wald with robust) test of \
             independence, fweights, pweights, iweights, robust, clustered, replay. predict gives xb, xbsel, psel, \
             mills, ycond and yexp.",
        ),
        p("As Stata 19 (options)", "offset() in the outcome equation, iterate(), noconstant with twostep."),
        p(
            "As Stata 19 (estat)",
            "estat ic (r(S), n(), df(), fractional too), estat vce (covariance and correlation, format(), equation(), block, diag, wide tables in column chunks, factor variables, r(V)) and estat summarize (a varlist, equation, labels, noheader, the weights' row, clusters, factor variables, r(stats)) in Stata's layout; every other estat subcommand stops as Stata stops it (r(321)).",
        ),
        p(
            "As Stata 19 (margins)",
            "margins [if] [in] [, predict() dydx() at() atmeans level()]: the prediction averaged over the estimation sample (weighted with weights), dydx() of a variable or the discrete change of a factor from its base, at() settings and statistics, delta-method errors from the model's own variance (robust or clustered when the model was), t after tobit's default prediction and z otherwise, r(table), r(b) and r(V), in Stata's layout. Not yet: a marginlist, over(), post, vce(unconditional), eyex(), dyex(), eydx(), atmeans after a factor variable.",
        ),
        p(
            "Not yet",
            "factor variables (also in select()), mills() and the other options, from(), noconstant by maximum likelihood (twostep is translated; Stata's start differs), constraints().",
        ),
    ],
}
