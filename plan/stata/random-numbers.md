# Stata's random numbers on R (P2C.11)

Written 2026-11-01. `set seed`, `runiform()`, `rnormal()` and `rgamma()` now give Stata 19's own draws when RCraft
runs Stata on R. Code: `crates/statatr/src/data_r/random.rs` (the R helper `stata_rng` and the translator's side)
and `crates/statatr/src/expr_r.rs` (`translate_drawing`). Checked by `crates/engine/tests/stata_corpus/random.do`.

## The decision: the draws come from R

Two ways were weighed.

- **(a) Stata's generator written in R**, in the helper the translated script defines once.
- **(b) The generator in Rust**, the do-file runner asking R how many rows draw (`Need`/`Ask`) and handing R the
  numbers.

(a) was chosen:

- **The R stands on its own.** Every R line RCraft shows can be copied and run in plain R (`AGENTS.md` section 3).
  With (a), a saved R script or Quarto file reproduces Stata's draws by itself. With (b), the numbers would have
  to be written into the script (megabytes for a large `set obs`) or read from a file that does not outlive
  the run.
- **The state follows the do-file by itself.** The generator's state lives in R (`stata_rng_state`), so it goes
  through every line, `preserve` and `restore`, `by` groups and typed lines without the runner keeping a copy
  in step. With (b), the runner would have to ask R for each line's selected rows, and for each row's
  arguments where they are variables (`rnormal(x, s)`, a shape that varies for `rgamma`), before it could draw.
- **Values R works out need nothing new.** `local r = runiform()`, `scalar s = rnormal()` and
  `if runiform() < .5 {` already go to R through the existing `Need::Value` path. R draws once, out of sight,
  and the run goes on with the answer.

What (a) costs:

- **No unsigned 64-bit integers in R.** Each 64-bit word is four 16-bit pieces in integer vectors.
  `bitwXor`/`bitwAnd` work on them, and shifts move bits between the pieces. The twist is done in three
  vectorised blocks (words 1–156 from the old state, 157–311 using the new 1–155, then word 312).
- **Speed.** A million uniforms take about 0.6 s on this machine, and a million normals about 3.7 s. Most
  normals take exactly three uniforms, so they are worked out for whole vectors. Only the rare wedge and tail
  draws go one at a time. `rgamma()` goes one draw at a time (a few hundred thousand a second for shape 2.5).
- **R's own exp and log.** On Windows they differ from the C runtime's (Rust's, and Stata's) in about 0.1–0.5%
  of calls, by one unit in the last place (1 million arguments compared). `sqrt` and arithmetic agree. In
  practice this did not show: all 240,000 draws of the check below matched bit for bit on Windows. A
  last-place difference could only flip a rejection test in a near-tie, or change a gamma draw in its last
  bit. The corpus file compares exactly (tolerance 0) on all three CI platforms, so a platform where it shows
  will fail there and be seen.
- **No `cumsum` or `sum`.** R adds those in long double. The G4PE areas are added one by one in double, as
  Stata does.

## How the draws follow the do-file

- `stata_rng_state` is made at Stata's starting seed (123456789) the first time it is used, as in a fresh Stata.
  A do-file run again in the same R session goes on from where the last one left off, as it would in the same
  Stata session. `set seed #` translates to `stata_set_seed(#)`, which starts again from |#|.
- In data (generate, replace, expand, keep, drop), the helper is given the rows that draw: `dplyr::n()`, or the
  `if`/`in` condition as a logical vector. It draws one value per selected row, in row order, and leaves the
  other rows missing. After `group_by` (`by`), dplyr evaluates the groups in order, so the draws go in data
  order, as Stata's do.
- In display, scalars and macro values, it draws once (`stata_runiform(1)`), even when the expression reads the
  data (`display x + runiform()`: Stata uses the first row and one draw).
- Where the translated R writes a value twice (the missing rule of a comparison, `round()`), the draw is taken
  once and named: `local({.stata_draw <- stata_runiform(dplyr::n()); (!is.na(.stata_draw) & .stata_draw < 0.5)})`.
- The variates draw a pool of uniforms ahead and put back the ones they did not use, so the next draw gets them
  in order.
- Typed Stata lines (`statatr::live`) replay only the translation, never R, so the state in R is never run
  twice. A typed `local r = runiform()` is worked out by R out of sight and takes its draw once (tested in the
  app with a real R).

## Refused, with the reason

- Two random draws in one expression other than plain `runiform()` or `uniform()` (`runiform() + rnormal()`,
  `runiform(0, 1) + runiform()`). Two among the arguments of one function are translated for `max`, `min`, `mod`,
  `atan2`, `round` and `cond` (2026-11-30, corpus `runiform_turns`): Stata reads a function's arguments from the
  last to the first, so the last argument's draws come first, as a block, then the others in turn
  (`max(runiform(), 5 * runiform())` gives the second its first draw); other functions with two draws among their
  arguments stay refused (not observed).
- A draw in both the value and the `if`: each row draws its condition first and its value only when the condition
  selects it (`gen w = 1000*runiform() if runiform() < .8`). Translated for `generate` and `replace` with a
  condition `runiform() < x` (or `<=`, `>`, `>=`) and a value of plain `runiform()` calls (corpus `runiform_turns`);
  any other mix stays refused.
- A draw in an `if` together with `in` (not observed).
- Draws anywhere else (`summarize if runiform() < .5`, `egen`, the models' `if`).
- The other random functions (`runiformint()`, `rbinomial()`, `rpoisson()`, `rt()`, `rbeta()`, ...).
- **After a line that may have drawn and was not translated**, the draws are refused until the next `set seed`.
  Such a line names a random function, is a command that draws (`bsample`, `bootstrap`, `simulate`, `permute`,
  `sample`, `splitsample`, `mi`, `lasso`, `cluster`, `mata`, ...), mentions `bootstrap` (`vce(bootstrap)`), is
  `set seed`/`set rng...` not translated, or runs a program the do-file defines.
  - Not covered: an add-on (ado) command that draws while it is refused for another reason.
- **Under `version` 13 or earlier.** Stata then draws from its older generator, KISS32. Stata 19 gives
  `uniform()` a different value after `set seed 5` under `version 13`.

## Observed in Stata 19 SE (made-up data, 2026-11-01)

Each case was followed by a `runiform()` marker, which shows how many uniforms the case used. The logs stayed
in a scratch folder and are not kept.

- A missing argument, `runiform(a, b)` with a ≥ b, `rnormal(m, s)` with s < 0, and `rgamma(a, b)` with a ≤ 0
  or b ≤ 0 give missing and use no uniform. `rnormal(m, 0)` is m and uses none. This holds row by row: a row
  whose argument is missing does not draw, and the next row takes the next draw.
- `generate ... if` and `in`, `replace ... if`, and `expand ... if` draw only for the rows selected, in order.
  `by g: ... if _n == 1` draws once per group, in data order. `by` without the data sorted stops with
  `not sorted`.
- `cond(c, runiform(), y)` draws for every row. So do `c & runiform() < x` and `c | ...`: there is no short
  cut.
- `display x + runiform()` draws once. The pieces of one `display` draw left to right. `quietly display` draws.
- `sort`, `preserve` and `restore` do not draw. `set seed -1` gives the same draws as `set seed 1`, and
  `set seed -7` the same as `set seed 7`.
- `runiform(a, b)` is a + b·u − a·u, worked left to right. All 20,000 draws of `runiform(-3, 7)` match that
  bit for bit; a + (b − a)·u differs in the last place in 13,617 of them.
- `uniform()` is `runiform()` under `version 19`.
- A G4PE left-tail point at or below 0 (`rgamma(a)`, a > 1) is turned down **before** the uniform for its
  height is drawn: the next uniform starts the next try. Found at the 18,482nd `rgamma(2.5, 1)` draw after
  seed 20261101 and the draws before it. Stata gave 2.5966848742675825, the next uniform's rectangle point.
  StatCraft's `gamma_g4pe` draws that uniform first, so StatCraft differs there (noted for StatCraft).

The check: after `set seed 20261101`, 20,000 rows each of `runiform()`, `rnormal()`, `rgamma()` with shapes .05,
.5, 1, 2.5, 30 and 700, `runiform(-3, 7)`, `rnormal(10, 3)`, a float `rnormal()` and a closing `runiform()`.
Stata's values were exported in `%21x` and compared with R's: all 240,000 are the same, bit for bit, on
Windows.

## Not done

- `runiformint()`, `rbinomial()`, `rpoisson()`, `rchi2()`, `rbeta()`, `rt()` and the others. StatCraft has
  several exactly (`plan/stata/random-numbers.md` there). `stata_rng_words()` already gives the raw 64-bit
  outputs that `runiformint()` needs.
- `c(rngstate)` and `set rngstate`, `set rng`, `set sortseed`. KISS32 under `version` 13 or earlier.
- `bsample`, `bootstrap`, `simulate`: they draw, and they are not translated.

## `bsample` (P2C.16)

The rule is StatCraft's decoding (`plan/stata/resampling.md` there, probes 177 to 191), written in R as
`stata_bsample` beside the generator (`data_r/random.rs`):
- Each of the N units draws k, then each draws v (2N uniforms). Unit i falls in bin floor(N·k), and a
  bin's whole count goes to the unit in it with the largest v.
- The units drawn come in ascending k, their extra copies after them.
- Below N (`bsample n`), a third uniform each keeps the n rows with the smallest, in that order.
- With `cluster()` the counts go elsewhere, through the clusters' ranks by (bin, v).

Two rules were observed here in Stata 19 (`q9`, 280 samples, each with the next uniform after it), and
all 280 match:
- **`if`:** with `if`, every row of the data still draws (2·_N uniforms), and the rows selected take the
  first ones in order.
- **`idcluster()`:** each cluster's copies stay together, numbered in cluster order; without it, extra
  copies follow.

`bsample.do` in the corpus checks the rows, their order and what follows (18 results, including five
draws in a `preserve`/`restore` loop). Not translated yet: `bsample` with `if` and a size or `cluster()`
(not observed), `strata()`, `weight()`, and the `bootstrap` prefix.

## `bootstrap` (P2C.16 part two)

`bootstrap [exp_list] [, reps(#) seed(#) nodots cluster(v) level(#)]: command`. The command is translated
once, quietly, and run twice: on the data, for the observed values, then once per replication in a loop.
Each replication works on `stata_bsample` of the estimation sample (`stata_bs_report`, `data_r/random.rs`).

Observed in Stata 19 (`q10`, `q11`), against made-up data. The tables and messages are the same as
Stata's, line for line:
- **Draws:** only the estimation sample is resampled, two draws a row. After three replications on 37
  rows of 40, the next draw is the 223rd, not the 241st.
- **Floats:** every replicate is kept as a float, `_b`'s included; observed values are not. Rounding the
  replicates moves standard errors in the seventh digit.
- **Variance:** over the replicates with no missing value, on R − 1. Intervals are normal-based.
- **Messages:** `(running cmd on estimation sample)` and the dots unless `nodots`. A command that sets no
  `e(sample)` gets Stata's warning even with `nodots`. A dot a replication, the count every tenth, a new
  line after each fiftieth, then ` done`.
- **Header:** after `regress`, `logit` and `probit` the model's header with Wald chi2. Otherwise
  `Bootstrap results` and the `Command:` lines. `(Replications based on # clusters in v)` with
  `cluster()`.

In `bootstrap.do` (9 results) the standard errors match to 1e-9. `logit`'s agree only to about 7 digits,
as its own coefficients do.

Not translated yet:
- `bca` and the options not below;
- `_b` after other models;
- `predict` after it;
- `vce(bootstrap)` as a model option.

## bsample and bootstrap with strata(), saving() and estat bootstrap (2026-11-05)

Read off Stata 19 with made-up data, each sample listed by an id and followed by the next uniform:
- `bsample, strata(g)` takes 3N uniforms (the 37th is the next after 12 rows), however the data are
  sorted. The rule that gives all ten samples recorded, in order: sort the data by g (rows keep their
  order within a stratum); each row draws k, then each draws v, as in plain `bsample`, but a row's bin
  is floor(N_h k) among the N_h rows of its stratum, and a bin's count goes to its largest v; the units
  drawn go in (stratum, k) order with their extra copies after them; then each of the N rows draws w,
  and the rows go in (stratum, w) order.
- `bsample n, strata(g)`: the first n rows of each stratum in that order (three samples; the stream
  moves as without n).
- `bootstrap ..., strata(g)`: replications as above on the estimation sample; the header has the title
  alone, then `Number of strata = 3` beside `Number of obs`; e(N_strata) and e(strata). `estat
  bootstrap` heads it the same way (`Number of strata   =          3`).
- `saving(f [, replace double])`: the replicates as `f.dta`, a variable each (`_bs_1`, the names given,
  or `_b_x`, `_b_cons` for `_b`), labelled with the expression (`r(mean)`, `_b[x]`), the data labelled
  `bootstrap: summarize`; floats (`%9.0g`) unless `double` (`%10.0g`), and with `double` the standard
  errors come from the doubles. `(file f.dta not found)` when replacing a file not there; a file there
  without `replace` is r(602) before anything runs, and e() is gone after it.
- `estat bootstrap`: `bc` by default, `normal`, `percentile`, `all` (N, P, BC). Observed values and
  standard errors in `%10.0g`, the bias and the interval ends in `%9.0g`; the `Key:` lines pad the
  letters to the widest shown.
- With `capture` before it, `bootstrap` took the word itself as a statistic (`bootstrap` as an
  expression); fixed.

## The other random variates (P2C.11 continued)

These are StatCraft's decoding (`plan/stata/random-numbers.md` and `random_draws.rs` there), written in R
beside the generator (`data_r/random.rs`), with Stata's argument ranges. Outside those ranges a call
gives missing and draws nothing.
- **One uniform each:** `rexponential()`, `rlogistic()` (one argument is the scale), `rweibull()`,
  `rweibullph()`, `rcauchy()`, `rlaplace()`, `rpareto()`, `rgeometric()`.
- **`rigaussian()`:** a normal, then one uniform.
- **`rchi2(df)`:** twice `rgamma(df/2)`.
- **`runiformint(a, b)`:** the top bits of a 64-bit output, drawn again while too large. `runiformint(a, a)`
  takes no draw at all (observed here).
- **`rbinomial()`, `rnbinomial()` and `rhypergeometric()`:** one uniform each, by inversion or a search
  from the mode. This holds only in the ranges whose method is known: n·p up to 120, p^n of 1e-4 or more,
  and a mean of 10 or less. Past them R stops with the reason.

The check (`q12`) took 34 cases of 1,500 draws each, every case followed by the next uniform. All match
Stata 19 bit for bit, and so do the 19 results of `variates.do`. Still not Stata's: `rpoisson()`, `rbeta()`
and `rt()`, refused.

## rt() and rbeta() (decoded here, 2026-11-05)

Read off Stata 19 with `set seed s`, one draw on one row, then `runiform()` to see how many uniforms the
draw took, against the mt64 stream RCraft already reproduces.
- `rt(df)` is a ratio of uniforms. Each try takes two uniforms, u then w: v = b (2w - 1), t = v / u, kept
  when u^2 <= (1 + t^2/df)^(-(df+1)/2). b is the half width of the region, sup |t| f(t)^(1/2): 1 at
  df = 1, else exp(0.5 (log(2df/(df-1)) + (df+1)/2 log((df-1)/(df+1)))). On 116 draws at df 1, 1.5, 2,
  3, 4, 5, 7, 10, 12.5, 30, 50, 100, 1000, 1e6 and 1e10 the next uniform is Stata's every time; the
  draw is bit for bit at 11 of the 15 df, and one ulp of b away at df 3, 4 and 1e10 (no one formula for b
  found gives all of them; Stata's maths library may differ from R's in the last bit). df below 1 gives
  missing and takes no draw (0.3, 0.5, 0.9), as do 0, -1 and `.`.
- Stata's manual (`[FN] Random-number functions`) names Kinderman and Monahan (1977, 1980) for `rt()` and
  gives its domain as 1 to 2^53 - 1: 2^53 - 1 draws and 2^53 is missing with no draw (checked). At
  2^53 - 1 Stata turns down a try the exact test keeps (u = .7497, t = -.611), so its test there is not
  (1 + t^2/df)^(-(df+1)/2) in any form tried (pow, log1p); at 1e10 it keeps it. RCraft refuses df above
  1e10.
- `rbeta(a, b)`, decoded against the methods the manual names (Johnk via Gentle 2003, Atkinson and
  Whittaker 1970 and 1976, Devroye 1986, Schmeiser and Babu 1980). Its domain is a 0.05 to 1e5 and b 0.15
  to 1e5; outside it (0.049, 0.14999, 100001, 0, -1, `.`) missing with no draw. Powers are taken as in
  `rgamma()`: a whole exponent by repeated products, else exp(e ln x).
  - A shape of 1: (1, 1) is one uniform as it is; (1, 2) the smaller of two and (2, 1) the larger; else
    one uniform, exp(log(u) * (1/a)) when b = 1 and 1 - exp(log(u) * (1/b)) when a = 1.
  - Both below 1, a + b <= 1: Johnk's method, x = u1^(1/a), y = u2^(1/b), kept when x + y <= 1, x/(x+y).
  - Both below 1, a + b > 1: the switching method split at t = 1/2: p = bt/(bt + a(1-t)); u <= p gives
    x = t (u/p)^(1/a), kept when v <= ((1-x)/(1-t))^(b-1); else x = 1 - (1-t)((1-u)/(1-p))^(1/b), kept
    when v <= (x/t)^(a-1).
  - One below 1 and one above (AS 134): a < 1 < b with t = (1-a)/(b+1-a), p = bt/(bt + a(1-t)^b), and the
    tests v <= (1-x)^(b-1) and v <= (x/t)^(a-1); with a > 1 > b, 1 - that draw for (b, a).
  - Both above 1 and unequal: a four-piece method with exponential tails laid out as Stata's G4PE for
    gammas: the mode x3 = (a-1)/((a-1)+(b-1)), the inflection points x3 -/+ d with d =
    sqrt((a-1)(b-1)/(a+b-3))/(a+b-2) (none when a + b <= 3, and a side drops out when its point is past
    0 or 1), where their tangents meet 0 x1 and x5, f(x) = (x/x3)^(a-1) ((1-x)/(1-x3))^(b-1). One
    difference from G4PE: the four rectangles are summed from the mode out (left of it, right of it, then
    the outer two). 215 of 264 draws over 19 shapes are bit for bit and all are within 1e-12, with
    Stata's stream after every one; the rest differ in the last bits (the order of operations, not found).
  - Equal shapes above 1 (2, 1.5, 3, 5, 50, 1.01) use another method: a pair (2u-1, 2v-1) drawn until it
    falls in the unit circle accounts for the uniforms taken at a = 3 and 5, then one more, but no
    formula tried gives the draws and at 1.01 and 1.5 a test that depends on a takes more. Refused.
  - In all, 556 recorded draws: 507 bit for bit, all within 1e-12 (worst 7.8e-14 relative), the next
    uniform Stata's after every one; `variates2.do` adds 1,400 more draws over the five methods.
  - The 64-fold misses first seen at (0.1, 0.3) were the probe's own: `%21x` writes its exponent in
    hexadecimal (`X-014` is 2^-20), and the scripts had read it as decimal.
- `rpoisson()`: not looked at again; StatCraft's notes above stand. The manual names Kemp and Kemp
  (1990, a composition-search algorithm for low means; 1991) and Kachitvichyanukul (1982), which fits
  StatCraft's two-stage search below a mean of about 10 and its change of method further up.

## Several `runiform()` in one expression (P2C.12ap, 2026-11-19)

Read off Stata 19 SE with made-up data (`set seed 7`, a first column of the stream to compare, 12 rows):
- **A row takes its draws in turn**, not a column at a time: with `a = runiform() + 1000*runiform()`, row 1 is draw 1 plus
  1000 times draw 2, row 2 draws 3 and 4, and so on; the next `runiform()` after 4 rows of 2 draws is the 9th.
- **Operands go left to right, as written**, for `+`, `-`, `*`, `/` and `^` (`runiform() - 1000*runiform()`,
  `1000*runiform() + runiform()`), comparisons (`(runiform() < .5) + 10*(runiform() < .5)`), nested single-argument
  functions (`invnormal(runiform())`) and three draws.
- **The arguments of a function are read from the last to the first**: `max(runiform(), 5*runiform())` gives the second
  its first draw; `cond(c, a, b)` takes all three arguments' draws, last first. Refused in RCraft when two draws sit
  among the arguments of one function.
- **The same in `generate`, `replace ... if` (only the selected rows draw), `keep if`, `drop if`, `display`, `scalar`
  and `local`.**
- `runiform(0, 1)` drew the same as `runiform()`; RCraft takes several draws in one expression only for `runiform()` and
  `uniform()` with no arguments (the others take a varying number of uniforms).
- RCraft: the R helper `stata_runiform_k(rows, k)` draws k columns for the selected rows at once, a row's k draws side
  by side; the translated expression reads column j for the j-th draw in reading order. `runiform_turns.do` in the corpus.

### A draw in both the value and the `if` (read off Stata 19, 2026-11-19; not built)

`replace v = runiform() if runiform() < .5` and `generate w = runiform() if runiform() < .5` (also with `+ 1000`):
**a row draws its condition first and, only when the row is selected, then its value.** With `set seed 7` and the stream
.754 .949 .117 .892 .141 .055 .833 .901 .257 .718 .756 ...: row 1 reads .754 (not selected), row 2 .949 (no), row 3 .117 (yes,
and takes .892 as its value), row 4 .141 (yes, value .055), rows 5 and 6 no, row 7 .257 (yes, value .718), row 8 .756 (no). The
position of each row's condition draw depends on how many earlier rows were selected, so the column-at-a-time helper
cannot do it; it needs a row-by-row loop (for a condition of the form `runiform() < p`, `p` a number or a column, the
loop runs over the stream alone). Still refused.
