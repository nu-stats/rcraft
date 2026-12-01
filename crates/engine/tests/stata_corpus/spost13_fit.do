* RCraft's Stata corpus (P2C.12bc, SPost13): made-up data; Stata 19's results are in spost13_fit.recorded
* commands: listcoef fitstat
* (SPost13 from its authors' site: listcoef after logit, ologit, mlogit and poisson, a varlist and percent; fitstat after logit, ologit and poisson; their r() scalars and r(table))
* tolerance: 1e-7
version 19
set linesize 255
clear
set seed 1357
set obs 200
generate x1 = invnormal(runiform())
generate x2 = runiform() * 4
generate byte female = runiform() < 0.5
generate latent = 0.8 * x1 - 0.5 * x2 + 0.6 * female + invnormal(runiform())
generate y = 1 + (latent > -2) + (latent > -1) + (latent > 0.5)
generate byte hi = y >= 3
generate count = floor(exp(0.3 + 0.4 * x1 + 0.5 * runiform() * 3))
quietly logit hi x1 x2 female
listcoef
display "@ lc_logit " r(pvalue) " " ("`r(cmd)'" == "logit")
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    display "@ lc_logit_row`i' " %20.0g T[`i',1] " " %20.0g T[`i',2] " " %20.0g T[`i',3] " " %20.0g T[`i',4] " " %20.0g T[`i',5] " " %20.0g T[`i',6]
}
listcoef x1 female
matrix T = r(table)
display "@ lc_logit_sub " rowsof(T) " " %20.0g T[1,1] " " %20.0g T[2,5]
listcoef, percent
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    display "@ lc_logit_pct`i' " %20.0g T[`i',1] " " %20.0g T[`i',3] " " %20.0g T[`i',4] " " %20.0g T[`i',5] " " %20.0g T[`i',6]
}
fitstat
display "@ fs_logit_ll " %20.0g r(ll) " " %20.0g r(ll_0) " " %20.0g r(dev) " " %20.0g r(lrx2) " " %20.0g r(x2p) " " r(N) " " r(Nparm) " " r(x2_df) " " r(dev_df) " " r(bic_k)
display "@ fs_logit_r2 " %20.0g r(r2_mf) " " %20.0g r(r2_mfadj) " " %20.0g r(r2_mz) " " %20.0g r(r2_ml) " " %20.0g r(r2_cu) " " %20.0g r(r2_ef) " " %20.0g r(tjur) " " %20.0g r(r2_ct) " " %20.0g r(r2_ctadj) " " r(r2) " " r(r2_adj)
display "@ fs_logit_ic " %20.0g r(aic) " " %20.0g r(aicbyn) " " %20.0g r(bic) " " %20.0g r(bic_dev) " " %20.0g r(bic_p) " " %20.0g r(Verr) " " %20.0g r(Vystar)
quietly ologit y x1 x2 female
listcoef
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    display "@ lc_ologit_row`i' " %20.0g T[`i',1] " " %20.0g T[`i',2] " " %20.0g T[`i',3] " " %20.0g T[`i',4] " " %20.0g T[`i',5] " " %20.0g T[`i',6]
}
listcoef female x1
matrix T = r(table)
display "@ lc_ologit_sub " rowsof(T) " " %20.0g T[1,1] " " %20.0g T[2,1]
fitstat
display "@ fs_ologit_ll " %20.0g r(ll) " " %20.0g r(ll_0) " " %20.0g r(dev) " " %20.0g r(lrx2) " " %20.0g r(x2p) " " r(N) " " r(Nparm) " " r(x2_df) " " r(dev_df) " " r(bic_k)
display "@ fs_ologit_r2 " %20.0g r(r2_mf) " " %20.0g r(r2_mfadj) " " %20.0g r(r2_mz) " " %20.0g r(r2_ml) " " %20.0g r(r2_cu) " " %20.0g r(r2_ct) " " %20.0g r(r2_ctadj) " " r(r2) " " r(r2_adj)
display "@ fs_ologit_ic " %20.0g r(aic) " " %20.0g r(aicbyn) " " %20.0g r(bic) " " %20.0g r(bic_dev) " " %20.0g r(bic_p) " " %20.0g r(Verr) " " %20.0g r(Vystar)
quietly mlogit y x1 x2 female
listcoef x1
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    display "@ lc_mlogit_x1_`i' " %20.0g T[`i',1] " " %20.0g T[`i',2] " " %20.0g T[`i',3] " " %20.0g T[`i',4] " " %20.0g T[`i',5]
}
listcoef
matrix T = r(table)
display "@ lc_mlogit_all " rowsof(T) " " %20.0g T[13,1] " " %20.0g T[36,5]
quietly poisson count x1 x2 female
listcoef
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    display "@ lc_pois_row`i' " %20.0g T[`i',1] " " %20.0g T[`i',2] " " %20.0g T[`i',3] " " %20.0g T[`i',4] " " %20.0g T[`i',5] " " %20.0g T[`i',6]
}
listcoef x2, percent
matrix T = r(table)
display "@ lc_pois_pct " %20.0g T[1,4] " " %20.0g T[1,5]
fitstat
display "@ fs_pois_ll " %20.0g r(ll) " " %20.0g r(ll_0) " " %20.0g r(dev) " " %20.0g r(lrx2) " " %20.0g r(x2p) " " r(N) " " r(Nparm) " " r(x2_df) " " r(dev_df) " " r(bic_k)
display "@ fs_pois_r2 " %20.0g r(r2_mf) " " %20.0g r(r2_mfadj) " " %20.0g r(r2_ml) " " %20.0g r(r2_cu) " " r(r2) " " r(r2_adj)
display "@ fs_pois_ic " %20.0g r(aic) " " %20.0g r(aicbyn) " " %20.0g r(bic) " " %20.0g r(bic_dev) " " %20.0g r(bic_p)
