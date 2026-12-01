## ROADMAP

- P2C.12bd Small forms, round 2 (fix batch 4 leftovers, done 2026-11-30)
  (`frlink rebuild`, `frget _all` and patterns, frlink's r(197) and r(198) errors and abbreviated options; frame commands inside a frame prefix; several `runiform()` among the arguments of `max`, `min`, `mod`, `atan2`, `round` and `cond` (read from the last to the first) and in both the value and a `runiform() < x` condition of `generate` and `replace`) Verified (corpus `frlink`, `frames_more`, `runiform_turns`; notes `plan/stata/{frlink,frames-more,random-numbers}.md`).
  **On hold** (listed, to be built): `frlink`/`frget` under `capture`, `frlink describe`, `frlink rebuild` with options or of a link made with `generate()` before `frame()`; frame commands in a prefix that could drop the frame to change back to; draws among the arguments of other functions and other value/`if` mixes.

## STATUS

## P2C.12bd: small forms, round 2 (fix batch 4 leftovers), 2026-11-30

- **Done** (checked in Stata 19 on made-up data; the three corpus files re-run in Stata on 2026-11-30 and identical to their recordings: `frlink` 161 results, `frames_more` 37, `runiform_turns` 233, tolerance 0 for the draws): as in the ROADMAP row. Carried over from the parked worktree `fix-batch-4-small-forms-feee5e` (uncommitted there), applied to current main; one fix on top: the variable-exists check (SW6) no longer counts the variable inside `frval(link, var)`, which is the linked frame's.
- **Found:** Stata reads a function's arguments from the last to the first (max, min, mod, atan2, round, cond); with a draw in both the value and the `if`, each row draws its condition first and its value only when selected.
- **On hold, listed:** see ROADMAP P2C.12bd.
