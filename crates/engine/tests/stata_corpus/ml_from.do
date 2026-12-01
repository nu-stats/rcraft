* RCraft's Stata corpus (P2C.12bg, batch E last piece): made-up data; Stata 19's results are in ml_from.recorded
* commands: logit probit poisson nbreg ologit
* (from() on logit, probit, poisson, nbreg and ologit: a matrix by name or in order with copy, skip, the partial vector, iterate(0) at the start; trace and showstep printed step by step; the estimates and likelihoods after them)
* tolerance: 1e-6
version 19
set linesize 120
clear
set obs 120
generate double x1 = mod(_n * 37, 101) / 20 - 2
generate double x2 = mod(_n * 13, 17) / 5
generate byte b = mod(_n * 7, 5) < 2
generate int k = mod(_n * 3, 7)
generate int o = 1 + (x1 + x2/2 + mod(_n*11,13)/6 > 2) + (x1 + x2/2 + mod(_n*11,13)/6 > 4)
program define shwit
    display "@ s " e(N) " " %24.17g e(ll) " " e(rank) " " e(df_m) " " e(converged)
    display "@ t " %24.17g round(e(chi2), 1e-9) " " %24.17g e(ll_0)
    forvalues j = 1/`=colsof(e(b))' {
        display "@ b`j' " %24.17g el(e(b), 1, `j') " " %24.17g el(e(V), `j', `j')
    }
end
* logit
quietly logit b x1 x2
matrix b0 = e(b)
logit b x1 x2, from(b0)
shwit
matrix p1 = (.5)
matrix colnames p1 = x1
logit b x1 x2, from(p1)
shwit
matrix q = (.5, .2, .1)
logit b x1 x2, from(q, copy)
shwit
matrix q2 = (.5, .2, .1)
matrix colnames q2 = a b c
logit b x1 x2, from(q2, skip)
shwit
capture logit b x1 x2, from(q2)
display "@ rc " _rc
matrix q3 = (.5, .2)
capture logit b x1 x2, from(q3, copy)
display "@ rc " _rc
capture logit b x1 x2, from(nosuch)
display "@ rc " _rc
logit b x1 x2, from(q, copy) iterate(0)
shwit
logit b x1 x2, from(q, copy) iterate(1) nolog
shwit
logit b x1 x2, from(q, copy) vce(robust)
shwit
logit b x1 x2, showstep
shwit
logit b x1 x2, trace nolog
shwit
logit b x1 x2, trace showstep
shwit
logit b x1 x2, trace showstep iterate(1)
shwit
logit b x1 x2, showstep vce(robust) iterate(1)
shwit
logit b x1 x2, trace showstep from(q, copy) nolog
shwit
* probit
quietly probit b x1 x2
matrix pb0 = e(b)
probit b x1 x2, from(pb0)
shwit
probit b x1 x2, from(q, copy) showstep
shwit
probit b x1 x2, trace
shwit
probit b x1 x2, trace showstep from(p1) iterate(2)
shwit
* poisson
quietly poisson k x1 x2
matrix pc0 = e(b)
poisson k x1 x2, from(pc0)
shwit
poisson k x1 x2, from(q, copy)
shwit
poisson k x1 x2, from(q, copy) iterate(2)
shwit
poisson k x1 x2, showstep
shwit
poisson k x1 x2, trace nolog
shwit
poisson k x1 x2, trace showstep from(q, copy)
shwit
poisson k x1 x2, from(p1) vce(robust) showstep
shwit
* ologit
quietly ologit o x1 x2
matrix oc0 = e(b)
ologit o x1 x2, from(oc0)
shwit
matrix oc = (.1, .1, 3, 4)
ologit o x1 x2, from(oc, copy)
shwit
ologit o x1 x2, showstep
shwit
ologit o x1 x2, trace showstep nolog
shwit
matrix oc2 = (.1, .1, 3, 1)
capture ologit o x1 x2, from(oc2, copy)
display "@ rc " _rc
matrix oc3 = (0, 0, 0, 0, 0)
capture ologit o x1 x2, from(oc3, copy)
display "@ rc " _rc
* nbreg
quietly nbreg k x1 x2
matrix nb0 = e(b)
nbreg k x1 x2, from(nb0)
shwit
matrix pcb = (.0186784, -.0016423, 1.09139, -1.8)
nbreg k x1 x2, from(pcb, copy)
shwit
nbreg k x1 x2, from(pc0)
shwit
nbreg k x1 x2, showstep
shwit
nbreg k x1 x2, trace
shwit
nbreg k x1 x2, from(nb0) trace showstep
shwit
nbreg k x1 x2, trace nolog
shwit
nbreg k x1 x2, showstep nolog
shwit
