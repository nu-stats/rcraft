## ROADMAP

- P2C.12bf estat round 2 and margins after tobit, intreg, truncreg, cloglog, hetprobit and heckman (done 2026-11-22)
  (`estat vce` with equation(), block, diag and wide tables in column chunks, factor variables in `estat vce` and `estat summarize`, fractional n() and df(), `estat summarize` with a varlist and equation, fweights with clusters; `margins [if] [in] [, predict() dydx() at() atmeans level()]` with Stata's layout, r(table), r(b), r(V), weights, robust, clusters and factor variables) Verified (corpus `estat_censored`, `margins_censored`; note `plan/stata/censored.md`).
  **On hold** (listed, to be built): a margins marginlist, over(), post, vce(unconditional), eyex(), dyex(), eydx(), dydx() with several at() settings, atmeans after a factor variable, factor-variable interactions and `ib.` bases in estat vce and summarize, estat and margins after `heckman, twostep`, predict stdp and stdf in margins.

## STATUS

## P2C.12bf: estat round 2 and margins after the censored and selection models, 2026-11-22

- **Done** (checked in Stata 19 on made-up data; corpus `estat_censored` 2,221 values at 1e-5 and `margins_censored` 2,679 values at 1e-4; every printed table compared line by line with Stata's log, apart from the last digit where truncreg's and hetprobit's own estimates differ by about 1e-7): estat vce with equation(), block, diag (the cross blocks, the lower-case diag titles), wide tables in chunks, factor variables (base levels dropped, the level header), fractional n() and df(), estat summarize with factor blocks, a varlist with equation, fweights with clusters; margins for the default prediction and predict(xb, pr(a,b), e(a,b), ystar(a,b), sigma, xbsel, psel, mills, ycond, yexp), dydx() (five-point difference; the discrete change for factors with the base level a zero in r()), at() settings and statistics (weighted with weights), atmeans, if, level(), weights, robust and clustered variances, t after tobit's default prediction and z otherwise.
- **Found:** margins' Delta-method table is z after every model but tobit's default xb prediction; an effect that cannot move the prediction (heckman's selection variables under xb) prints `0  (omitted)`; a one-level factor shows as its row in dydx and estat summarize; `Adjusted predictions` when every covariate is fixed, `Conditional marginal effects` for dydx with atmeans; a program call line (and its end) no longer marks the data as changed (margins right after a user program call used to stop).
- **On hold, listed:** see ROADMAP P2C.12bf.
