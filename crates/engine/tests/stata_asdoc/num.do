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
asdoc sum x1 x2 y, c3_dec(2) c4_dec(4) c5_tzok replace save(a.docx)
asdoc sum x1 x2 y, c5_tzok c5_dec(1) save(a.docx)
asdoc sum x1 x2, format(%9.2f) save(a.docx)
asdoc sum x1 x2, format(%9.2f) c3_dec(5) c6_tzok save(a.docx)
asdoc sum x1 y, format(%9.3g) c2_disfmt(%9.1e) save(a.docx)
asdoc tabstat x1 x2 y, stat(mean sd n) format(%10.3f) save(a.docx)
asdoc tabstat x1 x2, stat(mean sd) c2_dec(1) c3_tzok save(a.docx)
asdoc tab h, format(%9.1f) save(a.docx)
asdoc tab g, c3_dec(4) c4_dec(0) save(a.docx)
matrix A = (1234.5678, 0.0000123456, -2.71828 \ 98765.4321, 0.000987654, 3.14159 \ -0.0371, 456789.123, 0)
asdoc wmat, matrix(A) replace save(m.tex)
asdoc wmat, matrix(A) format(%12.2fc) save(m.tex)
asdoc wmat, matrix(A) format(%9.3g) save(m.tex)
asdoc wmat, matrix(A) format(%10.0g) save(m.tex)
asdoc wmat, matrix(A) format(%9.2e) save(m.tex)
asdoc wmat, matrix(A) format(%-9.1f) c3_disfmt(%9.4e) save(m.tex)
asdoc wmat, matrix(A) format(%09.2f) c2_dec(1) c4_tzok save(m.tex)
asdoc wmat, matrix(A) format(%9,2f) save(m.tex)
asdoc wmat, matrix(A) format(%12.3gc) c2_disfmt(%7.2f) save(m.tex)
asdoc reg y x1 x2, dect(4) replace save(r.rtf)
asdoc reg y x1 x2, noci format(%9.2f) save(r.rtf)
asdoc reg y x1 x2, nest dect(4) save(r.rtf)
asdoc reg y x1, nest c2_dec(2) save(r.rtf)
asdoc reg y x1 x2, nest reset rep(t) dect(1) format(%9.2f) save(r.rtf)
asdoc reg y x2, nest c3_disfmt(%9.1e) save(r.rtf)
asdoc reg y x1 x2, nest reset rep(ci) c2_dec(1) save(r.rtf)
asdoc reg y x1 x2, wide dect(2) replace save(w.html)
asdoc reg y x2, wide c3_dec(4) save(w.html)
asdoc reg y x1 x2, wide newtable t(side) dect(3) format(%9.1f) save(w.html)
asdoc ttest x1, by(g) dect(5) replace save(t.md)
asdoc ttest x2 == 4, c2_dec(1) save(t.md)
asdoc pwcorr x1 x2 y, sig dect(2) c2_dec(4) save(t.md)
asdoc cor x1 x2 y, format(%9.4f) save(t.md)
asdoc, row(Row, 1.23456, 7.891011) c2_dec(4) save(t.md)
asdocx sum x1 x2 y, c3_dec(1) replace save(x.xlsx)
asdocx tabstat x1 x2, stat(mean sd) save(x.xlsx)
asdocx sum x1, format(%9.4f) save(x.xlsx)
asdocx sum x2, c3_dec(2) save(x.xlsx)
asdocx reg y x1 x2, dect(3) save(x.xlsx)
asdocx ttest x1, by(g) save(x.xlsx)
asdocx, text(Text lines keep the rules) c4_tzok save(x.xlsx)
asdocx sum y, save(x.xlsx)
