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
asdoc sum x1 x2, replace save(a.docx) paper(legal) title(Table 1\cr Doses (mg) [2026] {all})
asdoc sum y, save(a.docx) table_layout(fixed) table_align(left) title_bold title(Fixed left)
asdoc sum x1, save(a.docx) table_layout(auto) table_align(right) title_italic(1) fs_title(14) title(Auto right)
asdoc tab g, save(a.docx) table_layout(autofit) table_align(center) landscape pagebreak
asdoc, text(One line\cr and the next) save(a.docx) pagebreak(after)
asdoc sum x2, save(a.docx) portrait dfont(Arial) title_bold(0) title_italic(0) title(\b Plain \i title)
asdoc sum y, save(a.docx) font(Calibri) dfont(Cambria)
asdoc, save(a.docx) pagebreak
asdoc, text(After the break) save(a.docx) pagebreak
asdoc, text(Models) replace save(c.rtf) paper(a3) dfont(Arial)
asdoc reg y x1, nest save(c.rtf) table_layout(fixed) pagebreak(after)
asdoc reg y x1 x2, nest save(c.rtf) table_align(left) title_italic
asdoc sum x1, save(c.rtf)
asdoc reg y x2, nest save(c.rtf) pagebreak
asdoc reg y x1 x2, wide save(c.rtf) table_layout(auto) landscape
asdoc reg y x1, wide end save(c.rtf) pagebreak(after) fs_title(9)
asdoc ttest y, by(g) save(c.rtf) table_align(right)
asdoc ttest x1, by(g) rowappend save(c.rtf) pagebreak
asdoc, row(Name, 1, 2) title(Rows) save(c.rtf)
asdoc, row(Other, 3, 4) save(c.rtf) table_layout(fixed) pagebreak(after)
bysort g: asdoc sum y, save(c.rtf) pagebreak table_align(left)
asdoc sum x1 x2, replace save(d.html) paper(B4JIS) landscape table_layout(fixed) title(B4\cr turned)
asdoc sum y, save(d.html) table_align(left) title_italic fs_title(16) font(Arial)
asdoc sum y, save(d.html) table_align(right) table_layout(auto) pagebreak
asdoc, text(Last) save(d.html) pagebreak(before)
asdoc sum x1, replace save(e.tex) paper(a4) landscape table_layout(fixed) table_align(left) title_bold title_italic
asdoc sum x2, save(e.tex) table_layout(auto) table_align(right) pagebreak
asdoc sum y, save(e.tex) table_layout(autofit) paper(legal) portrait title(Two\cr lines)
asdoc sum y, replace save(h.tex) paper(b4jis)
asdoc sum x1, replace save(i.tex) paper(A3) fs_title(20) title_bold(1)
asdoc sum x1 x2, replace save(f.xlsx) table_layout(fixed) table_align(left) title_bold title_italic fs_title(14) landscape paper(a3) pagebreak title(Excel\cr title)
asdoc sum y, save(f.xlsx) dfont(Arial) font(Calibri) pagebreak(after)
asdoc sum x1, replace save(g.md) landscape paper(legal) table_layout(auto) title_italic title(Markdown\cr title)
asdoc, text(Text) save(g.md) pagebreak
asdoc sum y, save(g.md) pagebreak(after)
asdocx sum x1, replace save(x.docx) table_layout(fixed) table_align(left) title_bold(0) fs_title(13) dfont(Arial) landscape paper(letter)
asdocx sum x2, save(x.docx) font(Calibri)
asdocx sum y, save(x.docx) table_layout(auto) portrait title(Next\cr line) title_italic
asdocx, text(Plain text) save(x.docx) pagebreak
asdocx, save(x.docx) pagebreak
asdocx reg y x1, nest save(x.docx) title_bold(1)
asdocx reg y x1 x2, nest save(x.docx) pagebreak(after)
asdocx sum x1, replace save(y.rtf)
asdocx sum x2, replace save(y.html) dfont(Cambria) paper(a4) table_align(center)
