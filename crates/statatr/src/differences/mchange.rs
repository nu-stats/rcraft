Guide {
    command: "mchange",
    about: "SPost13's mchange after logit, ologit, mlogit and poisson (mchange [varlist])",
    points: &[
        p(
            "In R",
            "stata_mchange prints, for each variable, the average change in each predicted \
             probability (the expected count after poisson) for an increase of 1, of one standard \
             deviation and the marginal change, each with the delta method's p-value from the \
             model's own variance, and the average predictions. r(table), r(basepred) and \
             r(centering) are Stata's. Needs the add-on in Stata.",
        ),
        p(
            "Not yet",
            "Options (amount(), delta(), centered, uncentered, atmeans, at(), statistics(), brief, \
             decimals() and the rest); weights, robust or clustered errors, factor variables, if and \
             in. P-values below about 1e-4 agree with Stata's only in their first digits (the \
             derivative is taken differently).",
        ),
    ],
}
