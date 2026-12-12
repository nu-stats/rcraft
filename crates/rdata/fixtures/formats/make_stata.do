* Writes people.xls and people.dta from people.csv (P8.5.3 step 2): no R
* package here writes the old Excel format, and a .dta that Stata itself
* wrote is the truer test. Run once with Stata 19 from this folder, after
* make.R:
*
*   StataSE-64.exe /e do make_stata.do

import delimited using people.csv, encoding(utf-8) varnames(1) stringcols(3 5) numericcols(2 4) clear
generate double day = date(when, "YMD")
format day %tdCCYY-NN-DD
drop when
rename day when
export excel using people.xls, firstrow(variables) replace

label define grouplab 1 "control" 2 "treated"
label values group grouplab
label variable score "Test score"
save people.dta, replace
