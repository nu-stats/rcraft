clear
set obs 60
generate x = mod(_n*7, 23) + _n/10
generate g = 1 + mod(_n, 3)
label define gl 1 "one" 2 "two" 3 "three"
label values g gl
generate h = 1 + mod(_n*5, 4)
generate y = 2*x + 3*g + mod(_n*7, 5) + h/6
generate z = mod(_n*3, 7) > 2
generate k = mod(_n*11, 9)
asdocx reg y x i.g, replace save(d.docx)
asdocx reg y x i.g i.h, nest rep(ci) level(99) notes(Own note.) replace save(n.rtf)
asdocx reg y x, nest
asdocx logit z x i.h, nest
asdocx reg y x i.g, vce(robust) nest replace save(r.html)
asdocx logit z x, eform replace save(e.docx)
asdocx logit z x i.g, eform nest rep(ci) level(90)
asdocx logit z x i.g, eform wide replace save(w.xlsx)
asdocx reg y x i.g, wide
asdocx mean x y, replace save(m.tex)
asdocx glm y x, replace save(glm.md)
asdocx tobit y x, ll(10)
asdocx ologit h x
quietly reg y x i.g
asdocx margins g, replace save(mg.docx)
asdocx pwcompare g
asdocx reg y x i.g, keeprow(2-4) replace save(k.docx)
asdocx reg y x, keeprow(2)
asdocx sum x y, keeprow(3) replace save(ks.docx)
asdoc reg y c.x##i.g, replace save(i.docx)
asdoc reg y x i.g, nest
asdoc reg y x i.g, wide
asdocx poisson k x i.g, eform replace save(p.docx)
