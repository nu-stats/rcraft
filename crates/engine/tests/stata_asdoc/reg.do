clear
input id g h x1 x2 y b k
1 1 1 8.24 5.169 4.834 1 1
2 2 2 4.937 3.405 5.991 1 6
3 1 3 8.258 4.253 6.567 0 8
4 2 1 2.573 8.473 -0.249 1 1
5 1 2 7.999 3.723 10.247 1 7
6 2 3 3.059 4.486 5.091 0 3
7 1 1 3.69 8.471 2.73 0 3
8 2 2 2.086 3.484 5.983 1 0
9 1 3 8.55 6.365 7.657 0 23
10 2 1 7.813 8.756 4.759 1 6
11 1 2 3.036 7.26 2.063 0 2
12 2 3 5.481 6.846 4.759 1 2
13 1 1 7.858 5.2 6.231 1 7
14 2 2 1.359 4.515 4.466 0 2
15 1 3 3.407 0.381 5.27 0 2
16 2 1 2.163 6.138 5.446 0 5
17 1 2 4.423 5.568 4.488 0 10
18 2 3 5.362 6.261 4.235 0 7
19 1 1 7.874 2.243 6.011 1 7
20 2 2 5.22 6.624 3.01 1 6
21 1 3 5.695 7.724 2.416 0 6
22 2 1 3.642 2.735 5.037 1 1
23 1 2 1.026 7.128 0.106 0 1
24 2 3 1.639 6.073 2.09 0 0
25 1 1 7.08 4.839 5.744 0 3
26 2 2 6.572 6.435 6.088 1 3
27 1 3 6.612 3.278 9.103 1 2
28 2 1 6.216 6.144 7.315 1 8
29 1 2 1.331 6.354 -1.824 0 1
30 2 3 5.699 4.647 5.691 1 7
31 1 1 6.411 4.446 5.421 0 8
32 2 2 4.784 4.313 4.932 1 2
33 1 3 6.527 5.966 2.478 1 6
34 2 1 6.837 1.189 13.728 0 3
35 1 2 1.275 6.301 0.324 1 0
36 2 3 5.815 2.207 6.689 0 7
end
label define gl 1 "Low" 2 "High"
label values g gl
label variable x1 "Dose"
label variable y "Outcome"
asdoc reg y x1 x2, replace save(d.docx)
asdoc reg y x1 x2, vce(robust) noci save(d.docx)
asdoc logit b x1 x2, nostars dec(4) save(d.docx)
asdoc probit b x1 x2, setstars(*@.05, **@.01) save(d.docx)
asdoc poisson k x1 x2, title(Counts) notes(Made-up data) save(d.docx)
asdoc nbreg k x1, label tzok save(d.docx)
asdoc logistic b x1, hide cmd save(d.docx)
asdoc reg y x1, nest replace save(n.rtf)
asdoc reg y x1 x2, nest cnames(Full) add(Controls, Yes) save(n.rtf)
asdoc logit b x1 x2, nest stat(ll chi2 df_m) add(Controls, Yes, Sample, All) save(n.rtf)
asdoc reg y x1 x2, save(n.rtf)
asdoc reg y x2, nest save(n.rtf)
asdoc reg y x1 x2, nest reset rep(t) keep(x1 _cons) title(Kept) save(n.rtf)
asdoc reg y x1 x2 h, nest drop(h) save(n.rtf)
asdoc reg y x1, nest reset rep(p) dec(2) save(n.rtf)
asdoc poisson k x1 x2, nest reset rep(ci) level(90) notes(Poisson) save(n.rtf)
asdoc nbreg k x1 x2, nest save(n.rtf)
asdoc reg y x1 x2, vce(robust) nest reset save(n.rtf)
asdoc reg y x2, vce(robust) nest label save(n.rtf)
bysort g: asdoc reg y x1 x2, nest replace save(b.html)
asdoc reg y x1, nest save(b.html)
asdoc reg y x1 x2, wide replace save(w.xlsx)
asdoc reg k x1 x2, wide add(Count) save(w.xlsx)
asdoc reg y x1 x2, wide newtable t(below) stars stat(N F) title(Below) save(w.xlsx)
asdoc logit b x1 x2, wide stat(N ll) end save(w.xlsx)
asdoc reg y x1 x2, wide newtable se(side) bracket nor2 cnames(Dose Other Const) save(w.xlsx)
asdoc reg y x1, wide end setstars(**@.05) save(w.xlsx)
asdoc reg y x1 x2, wide replace t(side) notse save(w.tex)
asdoc reg y x2, wide se label save(w.tex)
bysort g: asdoc reg y x1 x2, wide se stars end save(b.html)
asdoc reg y x1 x2, nest replace save(m.md)
asdoc probit b x1, nest rep(t) save(m.md)
asdoc reg y x1 x2, label save(m.md)
asdocx reg y x1 x2, replace save(x.docx)
asdocx reg y x1, nest dec(2) save(x.docx)
asdocx reg y x1 x2, nest font(Arial) save(x.docx)
asdocx logit b x1 x2, fs(9) save(x.docx)
