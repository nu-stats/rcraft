Guide {
    command: "listcoef",
    about: "SPost13's listcoef after logit, ologit, mlogit and poisson (listcoef [varlist] [, percent])",
    points: &[
        p(
            "In R",
            "stata_listcoef prints b, z, P>|z|, the factor change (or the percent change with percent) \
             and the change for a standard deviation of the variable (its sample standard deviation over \
             the estimation sample), with the variable's SD; the constant row comes with no varlist, \
             after logit and poisson. After mlogit each variable gets a block of every pair of outcomes. \
             r(table) holds the same columns, r(pvalue) is 1 and r(cmd) the model. Needs the add-on in \
             Stata.",
        ),
        p(
            "Not yet",
            "Weights, robust or clustered errors, factor variables, interactions and powers in the model, \
             other models (probit, oprobit, nbreg), percent after mlogit, the options help, std, reverse, \
             gt, lt, adjacent, nolabel and constantcat().",
        ),
    ],
}
