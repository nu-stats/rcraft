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
asdoc sum x1 x2, replace save(a.docx) hlines("1 2") hlines_style("single double") hrend_style(dotted) hrend_width(12)
asdoc sum y, save(a.docx) hlines(1,3) hlines_style(DASHED thickThinSmallGap) hrend_style(DOUBLE)
asdoc sum x1, save(a.docx) hrend_width(4) title(Thin end)
asdoc sum x2, save(a.docx) hlines(2) hrend_width(75)
asdoc tab g, save(a.docx) hlines("1 2 3") hlines_style("triple wave") hrend_style(nil)
asdoc reg y x1, nest save(a.docx) hlines("1 2") hrend_style(thick)
asdoc reg y x1 x2, nest save(a.docx) hrend_width(24)
asdoc sum y, save(a.docx)
asdoc sum x1 x2, replace save(b.rtf) hlines("1 3") hlines_style("double dotted") hrend_style(dashed) hrend_width(16)
asdoc sum y, save(b.rtf) hrend_style(thinThickSmallGap)
asdoc reg y x1, wide save(b.rtf) hlines(1) hrend_width(20)
asdoc reg y x1 x2, wide end save(b.rtf)
asdoc sum x1 x2, replace save(c.html) hlines("1 2") hlines_style("single double") hrend_style(dotted) hrend_width(12)
asdoc ttest y, by(g) save(c.html) hlines(1) hrend_style(double) hrend_width(30)
asdoc ttest x1, by(g) rowappend save(c.html) hrend_style(dashed)
asdoc, row(Name, 1, 2) title(Rows) save(c.html) hlines(1) hrend_style(dotted)
asdoc, row(Other, 3, 4) save(c.html) hrend_width(40)
asdoc sum x1 x2, replace save(d.tex) hlines("1 2") hlines_style("single double") hrend_style(dotted) hrend_width(12)
asdoc sum y, save(d.tex) hlines(2)
asdoc sum x1 x2, replace save(e.xlsx) hlines("1 2") hlines_style("single double") hrend_style(dotted) hrend_width(12)
asdoc sum y, save(e.xlsx) hlines(3)
asdoc sum x1 x2, replace save(f.md) hlines("1 2") hrend_style(double)
asdoc sum y, save(f.md) hlines(2)
asdocx sum x1, replace save(x.docx) hlines("1 2") hrend_style(double) hrend_width(16)
asdocx sum x2, save(x.docx)
asdocx sum y, save(x.docx) hlines(1)
asdoc sum y, save(x.docx)
asdocx reg y x1, nest save(x.docx)
asdocx reg y x1 x2, nest save(x.docx) hrend_width(30)
asdocx resetfmt
asdocx sum x1, save(x.docx)
asdocx setdefaults, dec(2) hrend_width(24) fs(11) font(Arial) hlines_style("double") hlines(1) table_align(left)
asdocx setdefaults
asdocx sum x1, save(x.docx)
asdocx sum x2, save(x.docx) dec(4) hrend_width(8)
asdocx sum y, save(x.docx)
asdoc sum y, save(x.docx)
asdocx setdefaults, fs(9) c3_dec(1) landscape paper(letter)
asdocx resetfmt
asdocx sum x1, save(x.docx)
asdocx, text(Text with the defaults) save(x.docx)
asdocx setdefaults, clear
asdocx sum x2, save(x.docx)
asdocx collect on
asdocx sum y, save(x.docx) hlines("1 2") hrend_style(dotted)
asdoc sum x1, save(x.docx)
asdocx collect off
asdocx sum y, save(x.docx)
asdocx sum x1, replace save(y.rtf)
asdocx setdefaults, hrend_style(triple) dfont(Cambria) table_layout(fixed) title_bold(0) title_italic fs_title(14) portrait format(%9.2f) dect(2)
asdocx resetfmt
asdocx sum x2, save(y.rtf) title(With defaults)
asdocx reg y x1, save(y.rtf)
asdocx setdefaults, clear
asdocx resetfmt
asdocx sum y, replace save(z.md)
