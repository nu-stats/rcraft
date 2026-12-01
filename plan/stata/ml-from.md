# from(), trace and showstep on logit, probit, poisson, nbreg and ologit (2026-11-22)

Observed on Stata 19 SE with made-up data (corpus `ml_from.do`, results to 1e-6, and the printed output compared with
Stata's log line for line). Translated in `crates/statatr/src/data_r/ml.rs` (`stata_ml_opts`, `stata_ml_from_vec`,
`stata_ml_steps`; the Newton path `stata_ml_path` now keeps each iteration's point, gradient, step and steps forward).
oprobit takes the same code as ologit (not recorded separately). The start StatCraft had decoded for iterate(#) is the
start only without from(); the notes in `ml-options.md` still hold.

## from(matrix[, copy skip])

- The path starts at the matrix instead of Stata's own start; the log's iteration 0 is the likelihood there. A start that is
  already the maximum ends at iteration 1. e(b), e(ll) and the tests are the usual ones (the path ends within 1e-9 of them);
  e(ll_0) is still the constant-only maximum for logit, probit, poisson and ologit.
- **By name** (no `copy`): a row vector is read by its column names, a column vector by its row names. A name carries an
  equation when written `eq:name`; an equation, when there is one, must be the outcome's (`/` for a cut point or `lnalpha`);
  none matches by the name alone. Parameters the matrix leaves out start at 0 (so `from(p)` with one name gives that
  slope and zeros elsewhere, the constant included). A matrix with no names has `c1, c2, ...`, which are no parameters.
- **`copy`**: the elements in the model's order (slopes, constant, then `lnalpha` or the cut points), a row or a column;
  names are not read. `copy` with `skip` is `copy`.
- **Errors** (Stata prints them without a leading message; RCraft's text says the same in its own words, with the code):
  an element no parameter has: `initial vector: extra parameter NAME found`, then `specify skip option if necessary`, r(111)
  (`skip` ignores them); a matrix of the wrong length under `copy`: `initial vector: matrix must be dimension #`, r(503);
  no such matrix: `initial vector: matrix NAME not found`, r(111); a start whose likelihood cannot be worked out (ologit's
  cut points out of order): `initial values not feasible`, r(1400).
- **nbreg** with from() skips its three stages: the log is one block with no `Fitting ...` titles, from the start with
  `lnalpha` 0 where the matrix leaves it out. There is no constant-only fit, so e(ll_0) and e(ll_c) are missing, there is
  no pseudo R2 and no `LR test of alpha=0` line, and the model test is Wald's: three header rows (`Number of obs`;
  `Dispersion: mean` beside `Wald chi2(#)`; the likelihood beside `Prob > chi2`).

## showstep and trace

Each iteration is a block between rules as wide as the line size (`set linesize`), starting with `Iteration i:`. Numbers are
`%9.0g`, the likelihood `%10.0g`. Likelihood lines are right-aligned to the line size, `Log likelihood = x` (`Log
pseudolikelihood` with robust errors).

- **showstep** adds: the iteration's likelihood, `Gradient length       = g` (Euclidean length of the gradient), then, when there is a step,
  `Step length           = s`, `Parameters + step -> new parameters`, the likelihood at the full step in lower case
  (`log likelihood = x`), `(initial step good)`; then every step forward as `(j) Stepping forward, step length = f`
  (f is 1/8, 1/4, 1/2, ... of the step's length) with the likelihood after it, the last one (the first that does not
  improve) followed by `(ignoring last step)`. The last iteration has only its gradient length.
- **trace** prints `Parameter vector:` (a one-row matrix, row `r1`, columns `outcome:name`, the constant last,
  `/:lnalpha` or `/:cut1`) and a blank line before each iteration's likelihood.
- **both**: the gradient and the step are vectors (`Gradient vector (length = g):`, `Step vector (length = s):`), the full step's
  point is printed as a vector too, each step forward reads `(j) Stepping forward (step length = f)` and `New parameter
  vector:` with its matrix, a blank line before each. Every matrix has columns as wide as its widest entry or name.
- The blank line above the first rule is the log's own, so it is missing under `nolog` (the blocks still print). nbreg
  prints `Fitting Poisson model:` and the other two titles above their blocks as without these options.
- With iterate(#) the block of the last iteration is the one at the cap, with its gradient, then `convergence not achieved`.
- Not seen and refused: a halved step (Stata prints `(initial step bad)` and `Reducing step size` lines), a region where
  -H is not concave, `showtolerance`, `gradient`, `hessian`.

## Not translated

noconstant, offset or exposure, constraints() and stepwise with these options; from() as `e(b)`-style names with factor
variables or interactions (the coefficients must be plain variables); weights with poisson and nbreg (the path is not
followed there); from(), trace and showstep on oprobit are the same code as ologit but not recorded; mlogit; iterate() on
nbreg, ologit, oprobit and mlogit; e(ic) (the number of iterations) is still not kept.
