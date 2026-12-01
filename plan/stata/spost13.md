# SPost13 (listcoef, fitstat, mtable, mchange, mgen) (2026-11-30, from output only)

SPost13 is J. Scott Long and Jeremy Freese's add-on (`net install spost13_ado` from its authors'
site), installed in Stata 19 with the user's OK on 2026-11-22; its program files were not read.
StatCraft's probe 158 (statcraft@b7d392e) runs all five commands. Observed on made-up data
after `logit`, `ologit`, `mlogit` and `poisson`; the corpus files `spost13_fit.do` (listcoef,
fitstat, 41 results) and `spost13_marg.do` (mtable, mchange, mgen, 115 results) keep the checks
to 1e-7 and 1e-6 (mchange p-values near 1e-3 move by about 2e-7 between platforms). The arithmetic follows the public methods in the add-on's documentation and Long and
Freese's book.

**Rule**

- `listcoef`: b, z, P>|z|, the factor change exp(b) (the percent change with `percent`), the
  change for one standard deviation of the variable (its sample SD over the estimation sample)
  and that SD. The constant row shows only with no varlist, after logit and poisson. After mlogit
  each variable has a block of every pair of outcomes. r(table) holds the columns, r(pvalue) is 1,
  r(cmd) the model.
- `fitstat`: the log-likelihoods, deviance, likelihood-ratio test, the pseudo R-squareds
  (McFadden, adjusted, McKelvey and Zavoina, Cox-Snell, Cragg-Uhler; Efron and Tjur after logit;
  count and adjusted count after logit and ologit), AIC, BIC and the variances of e and y-star,
  each model with its own rows, all left in r().
- `mtable`: the predictions averaged over the estimation sample, or with `atmeans` at the means of
  the other covariates, for each row of the at() grid, the last at() variable changing fastest.
  At the means the predictions use each mean rounded to a float. `r(atspec)` lists the values as
  typed (the first of an at() list) and the means in double precision, shown to 8 significant
  digits with the leading 0 dropped (`x1=-1 x2=1.8953714 female=.485`), followed by a space. `ci`
  adds the delta method's limits (after logit and poisson).
- `mchange`: for each variable, the average change in each prediction for +1, +SD and the marginal
  change, each with a delta-method p-value; r(basepred) the average predictions and r(centering)
  a word. P-values below about 1e-4 differ from Stata's in the late digits (how the derivative is
  taken), so the corpus prints table values below 1e-4 as 0.
- `mgen, at() stub()`: variables of the predictions at the at() values, with their limits, the
  cumulative ones after ologit and mlogit (`Cpr`), the expected count after poisson, and the at()
  values, in the first rows of the data; r(newvars) names them.

**Cases:** the corpus files above; logit, ologit and mlogit (four outcomes) and poisson on 200
made-up rows with two continuous covariates and a 0/1 one.

**Open:** what RCraft refuses: weights, robust or clustered errors, factor variables and
interactions, an offset or exposure, outcome values other than 1, 2, 3, ..., if and in;
`listcoef` options other than `percent` (and percent after mlogit); `fitstat` options and model
lists; `mtable` expressions, `ci` after ologit and mlogit, at() of another variable, in another
order or with statistics; `mchange` options; `mgen` without at(), with more at() values than rows
or a name that exists. A Stata display line longer than 255 characters is cut at the line size,
so the corpus splits long rows in two.
