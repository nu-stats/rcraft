## ROADMAP

- P2C.12bc SPost13 (done 2026-11-30, in part)
  (`listcoef [varlist] [, percent]`, `fitstat`, `mtable [, at() atmeans ci]`, `mchange [varlist]` and `mgen, at() [atmeans stub()]` after `logit`, `ologit`, `mlogit` and `poisson`, with their r()) Verified (corpus `spost13_fit`, `spost13_marg`; note `plan/stata/spost13.md`).
  **On hold** (listed, to be built): weights, robust or clustered errors, factor variables, offsets, if and in; the other options of each command; `fitstat` model lists; `mtable` expressions and `ci` after ologit and mlogit; at() statistics; `mgen` without at(); probit, oprobit, nbreg and the other models.

## STATUS

## P2C.12bc: SPost13, 2026-11-30

- **Done** (checked in Stata 19 on made-up data; corpus `spost13_fit`, 41 results, and `spost13_marg`, 115 results, to 1e-7 and 1e-6): `listcoef`, `fitstat`, `mtable`, `mchange` and `mgen` after logit, ologit, mlogit and poisson, as in `plan/stata/spost13.md`. Carried over from the parked SPost13 worktree (`objective-sammet-7b5e59`) and finished: an empty at() no longer stops `mtable`, the macro r() (`atspec`, `centering`, `newvars`) are text, `r(atspec)` shows the typed values and double means.
- **Found:** `r(atspec)` lists the means in double precision though the predictions use them as floats; mchange p-values below about 1e-4 agree only in their first digits; Stata cuts a display line at 255 characters.
- **On hold, listed:** see ROADMAP P2C.12bc.
