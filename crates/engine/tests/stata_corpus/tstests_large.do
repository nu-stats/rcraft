* RCraft's Stata corpus (small fix): made-up data; Stata 19's results are in tstests_large.recorded
* commands: dfuller pperron
* (Fuller's critical values above 500 observations: Stata takes the last, infinite-size row; at 500 it takes the 500 row; dfuller with a constant, trend and noconstant, pperron's cvalues)
* tolerance: 1e-8
version 19
set linesize 255
clear
set obs 700
generate int t = _n
tsset t
generate double e = sin(_n * 12.9898) * 3.7 + cos(_n * 78.233) * 2.1 + sin(_n * _n / 91)
generate double w = sum(e)
dfuller w
display "@ a1 " r(N) " " %24.17g r(Zt) " " %24.17g r(p) " " r(cv_1) " " r(cv_5) " " r(cv_10)
dfuller w, trend
display "@ a2 " r(N) " " %24.17g r(Zt) " " %24.17g r(p) " " r(cv_1) " " r(cv_5) " " r(cv_10)
dfuller w, noconstant
display "@ a3 " r(N) " " %24.17g r(Zt) " " r(cv_1) " " r(cv_5) " " r(cv_10)
dfuller w if t <= 501
display "@ a4 " r(N) " " r(cv_1) " " r(cv_5) " " r(cv_10)
dfuller w if t <= 502, trend
display "@ a5 " r(N) " " r(cv_1) " " r(cv_5) " " r(cv_10)
dfuller w if t <= 560, lags(2)
display "@ a6 " r(N) " " r(cv_1) " " r(cv_5) " " r(cv_10)
dfuller w if t <= 400
display "@ a7 " r(N) " " r(cv_1) " " r(cv_5) " " r(cv_10)
pperron w
display "@ b1 " r(N) " " r(lags) " " %24.17g r(Zrho) " " %24.17g r(Zt) " " %24.17g r(pval)
matrix C = r(cvalues)
display "@ b1c " C[1, 2] " " C[1, 3] " " C[1, 4] " " C[2, 2] " " C[2, 3] " " C[2, 4]
pperron w, trend
matrix C = r(cvalues)
display "@ b2c " C[1, 2] " " C[1, 3] " " C[1, 4] " " C[2, 2] " " C[2, 3] " " C[2, 4]
pperron w, noconstant
matrix C = r(cvalues)
display "@ b3c " C[1, 2] " " C[1, 3] " " C[1, 4] " " C[2, 2] " " C[2, 3] " " C[2, 4]
pperron w if t <= 501
matrix C = r(cvalues)
display "@ b4c " r(N) " " C[1, 2] " " C[1, 3] " " C[1, 4] " " C[2, 2] " " C[2, 3] " " C[2, 4]
