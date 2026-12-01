Guide {
    command: "mtable",
    about: "SPost13's mtable after logit, ologit, mlogit and poisson (mtable [, at() atmeans ci])",
    points: &[
        p(
            "In R",
            "stata_mtable prints the predicted probabilities (the expected count after poisson), \
             averaged over the estimation sample or, with atmeans, at the means of the other \
             covariates, for each row of the at() grid (the last variable changing fastest); ci adds \
             the delta method's limits from the model's own variance. r(table) holds the table and, \
             with atmeans, r(atspec) the values used. Needs the add-on in Stata.",
        ),
        p(
            "Not yet",
            "An expression, ci after ologit and mlogit, at() of a variable outside the model, in \
             another order than the model's or with statistics such as (mean), the options atvars(), \
             dydx(), estname(), rowname(), stat(), below, right and the other layout options; weights, \
             robust or clustered errors, factor variables, if and in.",
        ),
    ],
}
