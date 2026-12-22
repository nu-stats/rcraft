clear
input id g h x y z
1 1 1 2.1523 12.2812 3.979
2 2 2 5.8131 14.0067 4.433
3 1 3 5.2095 13.7468 .
4 2 1 4.8226 12.3768 7.782
5 1 2 6.7504 15.7233 3.296
6 2 3 4.4788 12.7688 6.518
7 1 1 2.9155 11.7838 3.403
8 2 2 2.1757 12.1967 7.125
9 1 3 3.7723 14.1779 6.435
10 2 1 5.4737 13.5064 6.741
11 1 2 2.1961 10.491 7.302
12 2 3 5.4766 13.1871 8.172
end
label define gl 1 "Low" 2 "High"
label values g gl
label variable x "Weight (kg)"
label variable y "Height"
asdoc sum x y z, replace save(d.docx)
asdoc sum x y, detail save(d.docx)
asdoc sum x y, stat(mean sd p50 n) dec(2) save(d.docx)
asdoc sum x y, by(g) save(d.docx)
asdoc sum x y if h < 3, label tzok dec(2) title(Labelled) save(d.docx)
bysort g: asdoc sum x z, save(s.docx) replace
asdoc tabstat x y z, stat(mean sd n) replace save(t.html)
asdoc tabstat x y, stat(mean sd min max p50) save(t.html)
asdoc tabstat x y, by(g) stat(mean sd) save(t.html)
asdoc tabstat x y z, by(h) stat(mean) save(t.html)
asdoc cor x y z, replace save(c.md)
asdoc pwcorr x y z, star(0.05) sig save(c.md)
asdoc pwcorr x y, nonum label setstars(**@.05) nostars save(c.md)
asdoc tab g, replace save(f.rtf)
asdoc tab h, nocf save(f.rtf)
asdoc tab g h, save(f.rtf)
asdoc tab1 g h, save(f.rtf)
asdoc ttest x == 3, replace save(v.xlsx)
asdoc ttest x, by(g) save(v.xlsx)
asdoc ttest y, by(g) rowappend save(v.xlsx)
asdoc list id x g in 1/5, replace save(l.tex)
asdoc list id y if g == 2, save(l.tex)
matrix A = (1.5, 2.26 \ 3.125, 4)
asdoc wmat, matrix(A) replace save(m.docx)
asdoc wmat, matrix(A) rnames(first second) cnames(left right) dec(1) save(m.docx)
asdoc table g, replace save(b.docx)
asdoc table g h, save(b.docx)
asdoc table g h, c(mean x sd x) row col save(b.docx)
asdoc table h, c(freq mean y) col save(b.docx)
asdoc, row(Group, Mean, SD) title(Custom rows) save(b.docx)
asdoc, row(A, 1.2345, 2.5) dec(2) save(b.docx)
asdoc, row(B, 3, 4.56789) save(b.docx)
asdoc sum x, hide cmd fs(9) save(b.docx)
asdocx sum x y, replace save(k.docx) dec(2)
asdocx tab g, save(k.docx)
asdocx sum y, save(k.docx) tzok
