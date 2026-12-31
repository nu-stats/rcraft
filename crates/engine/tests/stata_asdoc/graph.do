clear
input x y g
1 2.5 1
2 3.75 1
3 1.25 2
4 6.5 2
5 4.25 1
6 5.5 2
7 3 1
8 7.25 2
end
asdocx sum x y, replace save(g.docx)
asdocx scatter y x, save(g.docx)
asdocx twoway line y x, width(400) height(300) save(g.docx)
asdocx histogram y, width(300) text(A histogram) save(g.docx)
asdocx graph bar y, over(g) height(250) hide save(g.docx)
asdocx, text(After the graphs) save(g.docx)
asdocx sum x y, replace save(g.rtf)
asdocx scatter y x, save(g.rtf)
asdocx twoway line y x, width(400) height(300) save(g.rtf)
asdocx histogram y, width(300) text(A histogram) save(g.rtf)
asdocx graph bar y, over(g) height(250) hide save(g.rtf)
asdocx, text(After the graphs) save(g.rtf)
asdocx sum x y, replace save(g.html)
asdocx scatter y x, save(g.html)
asdocx twoway line y x, width(400) height(300) save(g.html)
asdocx histogram y, width(300) text(A histogram) save(g.html)
asdocx graph bar y, over(g) height(250) hide save(g.html)
asdocx, text(After the graphs) save(g.html)
asdocx sum x y, replace save(g.tex)
asdocx scatter y x, save(g.tex)
asdocx twoway line y x, width(400) height(300) save(g.tex)
asdocx histogram y, width(300) text(A histogram) save(g.tex)
asdocx graph bar y, over(g) height(250) hide save(g.tex)
asdocx, text(After the graphs) save(g.tex)
asdocx sum x y, replace save(g.md)
asdocx scatter y x, save(g.md)
asdocx twoway line y x, width(400) height(300) save(g.md)
asdocx histogram y, width(300) text(A histogram) save(g.md)
asdocx graph bar y, over(g) height(250) hide save(g.md)
asdocx, text(After the graphs) save(g.md)
asdocx sum x y, replace save(g.xlsx)
asdocx scatter y x, save(g.xlsx)
asdocx twoway line y x, width(400) height(300) save(g.xlsx)
asdocx histogram y, width(300) text(A histogram) save(g.xlsx)
asdocx graph bar y, over(g) height(250) hide save(g.xlsx)
asdocx, text(After the graphs) save(g.xlsx)
asdoc scatter y x, replace cmd save(h.docx)
asdoc tab g, save(h.docx)
asdoc scatter y x, replace cmd save(h.rtf)
asdoc tab g, save(h.rtf)
asdoc scatter y x, replace cmd save(h.html)
asdoc tab g, save(h.html)
asdoc scatter y x, replace cmd save(h.tex)
asdoc tab g, save(h.tex)
asdoc scatter y x, replace cmd save(h.md)
asdoc tab g, save(h.md)
