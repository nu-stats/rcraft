* RCraft's Stata corpus (P2C.12ao): made-up data; Stata 19's results are in runiform_turns.recorded
* (several runiform() in one expression: a row takes its draws in turn, the operands read left to right; in generate, replace, keep, drop, display, scalars and macros)
* tolerance: 0
version 19
clear
set obs 8
set seed 7
generate id = _n
generate double a = runiform() + 1000 * runiform()
generate double b = (runiform() < .5) + 10 * (runiform() < .5)
generate double c = 1 + (runiform() < .5) + (runiform() < invlogit(.3 * a))
generate double d = floor(exp(.5) * 3 * runiform() * (runiform() < .6))
generate double e = runiform() - 1000 * runiform() + 1000000 * runiform()
generate double f = invnormal(runiform()) + 10 * invnormal(runiform())
generate double g = runiform() / (1000 + runiform())
generate double h = runiform() ^ 2 + 1000 * runiform() ^ 2
forvalues i = 1/8 {
    display "@ a`i' " %24.17g a[`i']
    display "@ b`i' " %24.17g b[`i']
    display "@ c`i' " %24.17g c[`i']
    display "@ d`i' " %24.17g d[`i']
    display "@ e`i' " %24.17g e[`i']
    display "@ f`i' " %24.17g f[`i']
    display "@ g`i' " %24.17g g[`i']
    display "@ h`i' " %24.17g h[`i']
}
display "@ next " %24.17g runiform()
* only the selected rows draw
generate double v = 0
replace v = runiform() + 1000 * runiform() if id > 2
forvalues i = 1/8 {
    display "@ v`i' " %24.17g v[`i']
}
display "@ next_v " %24.17g runiform()
* a larger data set: the first, middle and last rows, and the draw after
clear
set obs 500
set seed 20261119
generate double w = runiform() + 1000 * runiform()
display "@ w1 " %24.17g w[1]
display "@ w250 " %24.17g w[250]
display "@ w500 " %24.17g w[500]
display "@ next_w " %24.17g runiform()
* keep and drop
clear
set obs 12
generate id = _n
set seed 7
keep if runiform() + 1000 * runiform() > 500
display "@ keep_n " _N
forvalues i = 1/`=_N' {
    display "@ keep`i' " id[`i']
}
display "@ next_keep " %24.17g runiform()
clear
set obs 12
generate id = _n
set seed 7
drop if runiform() + 1000 * runiform() > 500
display "@ drop_n " _N
forvalues i = 1/`=_N' {
    display "@ drop`i' " id[`i']
}
* display, scalars and macros
set seed 11
display "@ disp " %24.17g runiform() + 1000 * runiform()
set seed 11
scalar s = runiform() - 1000 * runiform()
display "@ scal " %24.17g s
set seed 11
local l = runiform() * 1000 + runiform()
display "@ loc " %24.17g `l'
display "@ next_loc " %24.17g runiform()
* the arguments of a function are read from the last to the first (max, min, mod, atan2, round, cond)
clear
set obs 6
set seed 7
generate double m1 = max(runiform(), 2 * runiform())
set seed 7
generate double m2 = min(runiform(), 2 * runiform())
set seed 7
generate double m3 = mod(runiform(), .3 + .1 * runiform())
set seed 7
generate double m4 = atan2(runiform(), .3 + runiform())
set seed 7
generate double m5 = round(runiform(), .01 + .1 * runiform())
set seed 7
generate double m6 = cond(runiform() < .5, 10 + runiform(), 20 + 2 * runiform())
set seed 7
generate double m7 = max(runiform(), max(runiform(), 3 * runiform()))
set seed 7
generate double m8 = runiform() + max(runiform(), 2 * runiform())
set seed 7
generate double m9 = max(runiform(), 2 * runiform()) - min(runiform(), 2 * runiform())
forvalues i = 1/6 {
    display "@ m1_`i' " %24.17g m1[`i']
    display "@ m2_`i' " %24.17g m2[`i']
    display "@ m3_`i' " %24.17g m3[`i']
    display "@ m4_`i' " %24.17g m4[`i']
    display "@ m5_`i' " %24.17g m5[`i']
    display "@ m6_`i' " %24.17g m6[`i']
    display "@ m7_`i' " %24.17g m7[`i']
    display "@ m8_`i' " %24.17g m8[`i']
    display "@ m9_`i' " %24.17g m9[`i']
}
set seed 7
scalar sm = max(runiform(), 2 * runiform())
display "@ sm " %24.17g sm
display "@ next_sm " %24.17g runiform()
* a draw in both the value and the if: a row draws its condition, then its value only when it is selected
clear
set obs 10
generate double thr = cond(_n == 3, ., _n / 10)
set seed 7
generate double v = .
replace v = runiform() if runiform() < .5
display "@ next_v " %24.17g runiform()
set seed 7
generate double w = runiform() if runiform() < .5
display "@ next_w " %24.17g runiform()
set seed 7
generate double z = .
replace z = runiform() + 1000 * runiform() if runiform() < .5
display "@ next_z " %24.17g runiform()
set seed 7
generate double y = runiform() if .5 > runiform()
display "@ next_y " %24.17g runiform()
set seed 7
generate double x = 2 * runiform() if runiform() >= .3
display "@ next_x " %24.17g runiform()
set seed 7
generate double t = runiform() if runiform() < thr
display "@ next_t " %24.17g runiform()
set seed 7
generate double s = runiform() if thr > runiform()
display "@ next_s " %24.17g runiform()
forvalues i = 1/10 {
    display "@ v`i' " %24.17g cond(missing(v[`i']), -1, v[`i'])
    display "@ w`i' " %24.17g cond(missing(w[`i']), -1, w[`i'])
    display "@ z`i' " %24.17g cond(missing(z[`i']), -1, z[`i'])
    display "@ y`i' " %24.17g cond(missing(y[`i']), -1, y[`i'])
    display "@ x`i' " %24.17g cond(missing(x[`i']), -1, x[`i'])
    display "@ t`i' " %24.17g cond(missing(t[`i']), -1, t[`i'])
    display "@ s`i' " %24.17g cond(missing(s[`i']), -1, s[`i'])
}
* a larger data set, the selected rows and the draw after
clear
set obs 400
set seed 20261120
generate double big = .
replace big = runiform() if runiform() < .3
count if !missing(big)
display "@ big_n " r(N)
summarize big
* the sum to 12 digits: R on macOS sums without extended precision, so its last bit can differ
display "@ big_sum " %20.12g r(sum)
display "@ next_big " %24.17g runiform()
