* RCraft's Stata corpus (P2C.12bc, SPost13): made-up data; Stata 19's results are in spost13_marg.recorded
* commands: mtable mchange mgen
* (SPost13 from its authors' site: mtable with at(), atmeans and ci, mchange (+1, +SD, marginal changes and p values), mgen with at() and stub(), after logit, ologit, mlogit and poisson; their r() tables and the variables mgen makes; mchange's table prints values below 1e-4 as 0, as p-values that small differ in their last digits by how the derivative is taken; the tolerance is 1e-6, as mchange p-values near 1e-3 move by about 2e-7 between platforms)
* tolerance: 1e-6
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
mtable, at(x1=(-1 0 1))
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_logit_at`i'`line'"
}
mtable
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_logit_none`i'`line'"
}
mtable, at(x1=(-1 0 1) x2=(1 2))
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_logit_two`i'`line'"
}
mtable, at(x1=(-1 0 1)) atmeans
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_logit_means`i'`line'"
}
display "@ mt_logit_atspec `r(atspec)'"
mtable, at(x1=(-1 1)) ci
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_logit_ci`i'`line'"
}
mtable, at(x1=(1 2) x2=(0.5))
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_logit_fix`i'`line'"
}
mtable, atmeans
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_logit_atm`i'`line'"
}
mchange
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(cond(abs(T[`i',`j']) < 1e-4, 0, T[`i',`j']),"%20.0g")'"
    }
    display "@ mc_logit`i'`line'"
}
matrix T = r(basepred)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mc_logit_base`i'`line'"
}
display "@ mc_logit_c `r(centering)'"
mchange x1 female
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(cond(abs(T[`i',`j']) < 1e-4, 0, T[`i',`j']),"%20.0g")'"
    }
    display "@ mc_logit_sub`i'`line'"
}
mgen, at(x1=(-2(1)2)) stub(lg)
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mg_logit`i'`line'"
}
display "@ mg_logit_names `r(newvars)'"
display "@ mg_logit_v " lgx1[1] " " lgpr1[1] " " lgll1[1] " " lgul1[1] " " lgpr1[5] " " lgx1[5] " " lgpr1[6]
quietly mgen, at(x1=(-1 0 1)) stub(mm) atmeans
summarize mmpr1
display "@ mg_logit_means " r(N) " " r(mean) " " r(min) " " r(max)
describe, short
display "@ mg_logit_vars " r(k)
quietly ologit y x1 x2 female
mtable, at(female=(0 1)) atmeans
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_ologit_means`i'`line'"
}
display "@ mt_ologit_atspec `r(atspec)'"
mtable, at(x1=(-1 0 1))
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_ologit_at`i'`line'"
}
mchange x1
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(cond(abs(T[`i',`j']) < 1e-4, 0, T[`i',`j']),"%20.0g")'"
    }
    display "@ mc_ologit`i'`line'"
}
matrix T = r(basepred)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mc_ologit_base`i'`line'"
}
mchange
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(cond(abs(T[`i',`j']) < 1e-4, 0, T[`i',`j']),"%20.0g")'"
    }
    display "@ mc_ologit_all`i'`line'"
}
mgen, at(x1=(-1 0 1)) stub(og)
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    local line2 ""
    forvalues j = 1/`=colsof(T)' {
        if `j' <= 9 local line "`line' `=string(T[`i',`j'],"%20.0g")'"
        else local line2 "`line2' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mg_ologit`i'`line'"
    display "@ mg_ologit`i'b`line2'"
}
display "@ mg_ologit_v " ogx1[1] " " ogpr1[1] " " ogll1[1] " " ogul1[1] " " ogCpr1[1] " " ogCpr4[1] " " ogCpr4[3] " " ogpr4[2]
quietly mlogit y x1 x2 female
mtable, atmeans
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_mlogit_means`i'`line'"
}
mtable, at(x1=(-1 0 1))
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_mlogit_at`i'`line'"
}
mchange x1
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(cond(abs(T[`i',`j']) < 1e-4, 0, T[`i',`j']),"%20.0g")'"
    }
    display "@ mc_mlogit`i'`line'"
}
matrix T = r(basepred)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mc_mlogit_base`i'`line'"
}
mgen, at(x1=(-1 0 1)) stub(ml)
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    local line2 ""
    forvalues j = 1/`=colsof(T)' {
        if `j' <= 9 local line "`line' `=string(T[`i',`j'],"%20.0g")'"
        else local line2 "`line2' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mg_mlogit`i'`line'"
    display "@ mg_mlogit`i'b`line2'"
}
quietly poisson count x1 x2 female
mtable, at(x1=(-1 0 1))
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_pois_at`i'`line'"
}
mtable, atmeans ci
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mt_pois_means`i'`line'"
}
mchange x1 x2
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(cond(abs(T[`i',`j']) < 1e-4, 0, T[`i',`j']),"%20.0g")'"
    }
    display "@ mc_pois`i'`line'"
}
matrix T = r(basepred)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mc_pois_base`i'`line'"
}
mgen, at(x1=(-1 0 1)) stub(pg)
matrix T = r(table)
forvalues i = 1/`=rowsof(T)' {
    local line ""
    forvalues j = 1/`=colsof(T)' {
        local line "`line' `=string(T[`i',`j'],"%20.0g")'"
    }
    display "@ mg_pois`i'`line'"
}
display "@ mg_pois_v " pgx1[1] " " pgmu[1] " " pgll[1] " " pgul[1] " " pgmu[3]
