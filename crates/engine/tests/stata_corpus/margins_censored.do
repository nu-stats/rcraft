* RCraft's Stata corpus (P2C.12bf, margins after the censored models): made-up data; Stata 19's results are in margins_censored.recorded
* commands: cloglog heckman hetprobit intreg margins tobit truncreg
* (margins after the six: the prediction averaged over the sample, dydx(), at(), atmeans, predict(), if, level(), weights, robust, clusters, factor variables; r(table), r(b), r(V))
* tolerance: 1e-4
version 19
set linesize 255
clear
set obs 300
generate double x1 = mod(_n * 37, 101) / 25 - 2
generate double x2 = mod(_n * 29, 53) / 53
generate double z1 = invnormal((mod(_n * 41, 307) + 0.5) / 307)
generate byte z2 = mod(_n * 7, 5) < 2
generate byte g3 = 1 + mod(_n, 3)
generate byte g4 = 1 + mod(_n * 5, 4)
generate byte id = 1 + mod(_n, 15)
generate double e1 = invnormal((mod(_n * 53, 997) + 0.5) / 997)
generate double u = invnormal((mod(_n * 71, 991) + 0.5) / 991)
generate double e2 = 0.5 * e1 + sqrt(0.75) * u
generate byte s = 0.3 + 0.8 * z1 + 0.5 * z2 + 0.4 * x1 + e2 > 0
generate double ystar = 1 + 0.8 * x1 - 0.5 * x2 + e1
generate double y = max(ystar, 0)
generate double yh = 1 + 0.7 * x1 - 0.4 * x2 + e1 if s
generate double lo = floor(ystar)
generate double hi = lo + 1
replace lo = . in 1/6
generate double ys = ystar if ystar > 0
generate byte yb = (0.3 + 0.7 * x1 - 0.6 * x2 + exp(0.8 * z1) * e1) > 0
generate byte yc = (e2 + 0.5 * x1) > 0.3
generate double fw = 1 + mod(_n, 3)
generate double pw = 0.5 + mod(_n, 4) / 2
label variable x1 "the first x"
program define mgprint
    matrix TT = r(table)
    local k = colsof(TT)
    display "@ mk `k' " rowsof(TT)
    forvalues j = 1/`k' {
        display "@ t`j' " %20.12g TT[1,`j'] " " %20.12g TT[2,`j'] " " %20.12g TT[3,`j'] " " %20.12g cond(TT[4,`j'] >= 0.01, TT[4,`j'], 0) " " %20.12g (TT[5,`j'] - TT[1,`j']) " " %20.12g (TT[6,`j'] - TT[1,`j']) " " %20.12g TT[7,`j'] " " %20.12g TT[8,`j']
    }
    matrix BB = r(b)
    matrix VV = r(V)
    display "@ bk " colsof(BB) " " rowsof(VV)
    forvalues j = 1/`=colsof(BB)' {
        display "@ b`j' " %20.12g BB[1,`j'] " " %20.12g VV[`j',`j']
    }
    display "@ rN " r(N) " " r(level)
end
program define mgrun
    margins
    mgprint
    margins, dydx(*)
    mgprint
    margins, atmeans
    mgprint
    margins, at(x1=(0 1))
    mgprint
    margins, at(x1=(0 1)) atmeans
    mgprint
    margins, at(x1=1 x2=0.5)
    mgprint
    margins, dydx(x1) at(x2=0.5)
    mgprint
    margins, dydx(x2) atmeans
    mgprint
    margins, level(90)
    mgprint
    margins if x2 > 0.3
    mgprint
    margins if x1 < 1, dydx(*)
    mgprint
    margins, at((mean) x1 (p25) x2)
    mgprint
    margins, at(x1=(-1 0 1) x2=(0.2 0.8))
    mgprint
end
* tobit
quietly tobit y x1 x2, ll(0)
mgrun
margins, predict(xb)
mgprint
margins, predict(xb) dydx(*)
mgprint
margins, predict(pr(0,.))
mgprint
margins, predict(pr(.,2))
mgprint
margins, predict(pr(0,3)) dydx(*)
mgprint
margins, predict(e(0,.)) dydx(x1)
mgprint
margins, predict(e(.,2))
mgprint
margins, predict(e(0,3)) at(x1=(0 1))
mgprint
margins, predict(ystar(0,.))
mgprint
margins, predict(ystar(0,3)) dydx(*)
mgprint
margins, predict(ystar(.,2)) atmeans
mgprint
quietly tobit y x1 x2 [fweight = fw], ll(0)
mgrun
quietly tobit y x1 x2 [pweight = pw], ll(0)
mgrun
quietly tobit y x1 x2 [iweight = pw], ll(0)
mgrun
quietly tobit y x1 x2, ll(0) vce(robust)
mgrun
quietly tobit y x1 x2, ll(0) vce(cluster id)
mgrun
quietly tobit y x1 x2 [fweight = fw], ll(0) vce(cluster id)
mgrun
quietly tobit y x1 x2 if x2 > 0.2, ll(0) ul(3)
mgrun
margins, predict(pr(0,2))
mgprint
* factor variables in tobit
quietly tobit y i.g3 x1, ll(0)
margins
mgprint
margins, dydx(*)
mgprint
margins, dydx(g3)
mgprint
margins, dydx(x1)
mgprint
margins, at(x1=(0 1))
mgprint
margins, at(g3=2)
mgprint
margins, at(g3=(1 2 3) x1=0)
mgprint
margins, predict(pr(0,.)) dydx(*)
mgprint
quietly tobit y x1 i.g3 x2 [pweight = pw], ll(0)
margins, dydx(*)
mgprint
margins
mgprint
quietly tobit y i.z2 x1, ll(0)
margins, dydx(*)
mgprint
margins, at(z2=1)
mgprint
quietly tobit y i.g4 i.z2 i.g3 x1, ll(0)
margins, dydx(*)
mgprint
* intreg
quietly intreg lo hi x1 x2
mgrun
margins, predict(xb)
mgprint
quietly intreg lo hi x1 x2 [fweight = fw]
mgrun
quietly intreg lo hi x1 x2 [pweight = pw]
mgrun
quietly intreg lo hi x1 x2, vce(cluster id)
mgrun
quietly intreg lo hi i.g3 x1
margins, dydx(*)
mgprint
margins
mgprint
* truncreg
quietly truncreg ys x1 x2, ll(0)
mgrun
quietly truncreg ys x1 x2 [fweight = fw], ll(0)
mgrun
quietly truncreg ys x1 x2 [pweight = pw], ll(0) vce(cluster id)
mgrun
* cloglog
quietly cloglog yc x1 x2
mgrun
margins, predict(xb)
mgprint
margins, predict(xb) dydx(*)
mgprint
quietly cloglog yc x1 x2 [fweight = fw]
mgrun
quietly cloglog yc x1 x2, vce(robust)
mgrun
quietly cloglog yc x1 x2 [pweight = pw], vce(cluster id)
mgrun
* hetprobit
quietly hetprobit yb x1 x2, het(z1)
mgrun
margins, predict(xb)
mgprint
margins, predict(sigma)
mgprint
margins, predict(sigma) dydx(z1)
mgprint
quietly hetprobit yb x1 x2, het(z1 z2)
mgrun
quietly hetprobit yb x1 x2 [fweight = fw], het(z1)
mgrun
quietly hetprobit yb x1 x2, het(z1) vce(robust)
mgrun
quietly hetprobit yb x1 x2, het(z1) vce(cluster id)
mgrun
* heckman
quietly heckman yh x1 x2, select(s = z1 z2 x1)
mgrun
margins, predict(ycond)
mgprint
margins, predict(ycond) dydx(*)
mgprint
margins, predict(yexp)
mgprint
margins, predict(yexp) dydx(x1)
mgprint
margins, predict(psel) dydx(*)
mgprint
margins, predict(psel) at(z1=(0 1))
mgprint
margins, predict(xbsel)
mgprint
margins, predict(xbsel) dydx(z1 z2)
mgprint
margins, predict(mills)
mgprint
margins, predict(mills) atmeans
mgprint
quietly heckman yh x1 x2 [fweight = fw], select(s = z1 z2 x1)
mgrun
quietly heckman yh x1 x2 [pweight = pw], select(s = z1 z2 x1)
mgrun
quietly heckman yh x1 x2, select(s = z1 z2 x1) vce(cluster id)
mgrun
