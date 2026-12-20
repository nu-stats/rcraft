clear
set obs 4
gen x = _n
gen y = x*1.5
asdoc sum x y, replace save(a.html) title(Table R\super2 here) fhc(\b) fhr(\i) notes(First note)
asdoc sum x y, save(a.html) table_layout(fixed) table_align(left) hlines("1 2") hlines_style("single double") hrend_style(dotted) hrend_width(12) font(Arial) fs(9) fs_title(14) title_italic(1)
asdoc, text(Head one) h1 save(a.html)
asdoc, text(Doc title) title save(a.html)
asdoc sum x, save(a.html) table_layout(auto) table_align(right) pagebreak
asdoc sum y, save(a.html) table_layout(autofit) landscape paper(a3) dfont(Calibri)
