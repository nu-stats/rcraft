Guide {
    command: "mgen",
    about: "SPost13's mgen after logit, ologit, mlogit and poisson (mgen, at() [atmeans stub()])",
    points: &[
        p(
            "In R",
            "stata_mgen makes the variables of predictions at the values of at() (the predicted \
             probabilities with their limits, the cumulative ones after ologit and mlogit, the \
             expected count after poisson) and the at() values themselves, named with stub(), in the \
             first rows of the data, and leaves r(table) and r(newvars). Needs the add-on in Stata.",
        ),
        p(
            "Not yet",
            "mgen without at() or with an expression, more at() values than rows, a name that already \
             exists, the options dydx(), predlabel(), replace, noci, level() and the others; weights, \
             robust or clustered errors, factor variables, if and in.",
        ),
    ],
}
