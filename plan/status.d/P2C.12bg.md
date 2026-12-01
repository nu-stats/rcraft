## ROADMAP

- P2C.12bg Maximize options, second piece: from(), trace and showstep (batch E follow-on, done 2026-11-30, in part)
  (`from(matrix [, copy skip])`, `trace` and `showstep` on `logit`, `probit`, `poisson`, `nbreg` and `ologit`: the path from the matrix (by name or in order), Stata's errors r(111), r(503) and r(1400), nbreg in one block with a Wald test, the step-by-step blocks of trace and showstep, with iterate(#) and robust errors) Verified (corpus `ml_from`; note `plan/stata/ml-from.md`).
  **On hold** (listed, to be built): these options with noconstant, an offset or exposure, constraints(), weights for poisson and nbreg, factor variables or interactions; oprobit (same code as ologit, not recorded) and mlogit; a halved step, showtolerance, gradient and hessian; iterate() on nbreg, ologit, oprobit and mlogit; e(ic).

## STATUS

## P2C.12bg: from(), trace and showstep, 2026-11-30

- **Done** (checked in Stata 19 on made-up data; corpus `ml_from`, 197 results to 1e-6, re-run in Stata on 2026-11-30 and identical to its recording): as in the ROADMAP row and `plan/stata/ml-from.md`. Built 2026-11-22 on branch `claude/batch-e-from-b221af` (left as WIP, never opened as a PR) and carried onto current main here, with its Tab-completion options and differences paragraph added.
- **Found:** see `plan/stata/ml-from.md` (by-name and copy reading of from(), the parameters left at 0, nbreg's single block and Wald header, the layout of trace and showstep).
- **On hold, listed:** see ROADMAP P2C.12bg.
