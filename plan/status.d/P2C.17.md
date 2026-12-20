## ROADMAP

- P2C.17 `asdoc` and `asdocx` in Stata mode, desktop and browser, the same feature as StatCraft's (plan written 2026-12-19, `plan/asdocx-parity.md`; phases P2C.17a–p and P2C.17w; nothing built yet; QR1 decided: RCraft's own writers in R; waits for the owner's go and QR2–QR3).

## STATUS

## P2C.17: asdoc and asdocx plan, 2026-12-19

- **Plan written** (`plan/asdocx-parity.md`): RCraft's Stata mode runs `asdoc`/`asdocx` as StatCraft does, from StatCraft's design (its P5.6a–f merged in PR #147). The table numbers and the file both come from R (a new R helper, as `putdocx` does). Phases follow StatCraft's order: the document and writers, data tables and regressions first, then the browser, then page setup, numbers, text, options that last, tables of any model, graphs, flexmat, templates, more tables, the files kept between sessions, nested extras and the extras beyond asdocx.
- **Decided** (owner, 2026-12-19): QR1, RCraft's own writers in the R helper, not officer/flextable.
- **Waiting for the owner**: the go to build P2C.17a; QR2 (an R-mode function too, on hold unless wanted), QR3 (install the free `asdoc` from SSC in Stata 19 to compare, optional).
