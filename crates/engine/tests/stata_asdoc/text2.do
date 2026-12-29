clear
input x y
1 2.5
2 3.75
3 1.25
4 6.5
end
label variable y "y\super2 squared"
asdoc, text(Panel Data Analysis) title replace save(t.docx)
asdoc, text(Chapter one) h1 save(t.docx)
asdoc, text(The R\super2 is 0.25 and H\sub2O) heading2 save(t.docx)
asdoc, text(Level three) h3 fs(16) save(t.docx)
asdoc, text(Level four) h4 save(t.docx)
asdoc, text(Level five \b bold \b0 and \i italic) heading5 save(t.docx)
asdoc, text(Level six & <seven> $ % _ |) h6 save(t.docx)
asdoc, text(Level seven) h7 save(t.docx)
asdoc, text(Level eight) heading8 save(t.docx)
asdoc, text(Level nine) h9 linebreak save(t.docx)
asdoc, linebreak save(t.docx)
asdoc, text(x\super10 and x\super-1 y, a\sub i \sub0 j, e\super x\nosupersub y) save(t.docx)
asdoc, row(Stat, R\super2, H\sub2O) title(Rows: R\super2) save(t.docx)
asdoc, row(Plain, a\b, 1.5) save(t.docx)
asdoc sum x y, label text(Before the table) h2 linebreak title(Means of x\sub1) save(t.docx)
local t asdoc, text(
`t' Open (bracket text
asdoc, text(Title again at 20) title fs(20)
asdoc, text(Panel Data Analysis) title replace save(t.rtf)
asdoc, text(Chapter one) h1 save(t.rtf)
asdoc, text(The R\super2 is 0.25 and H\sub2O) heading2 save(t.rtf)
asdoc, text(Level three) h3 fs(16) save(t.rtf)
asdoc, text(Level four) h4 save(t.rtf)
asdoc, text(Level five \b bold \b0 and \i italic) heading5 save(t.rtf)
asdoc, text(Level six & <seven> $ % _ |) h6 save(t.rtf)
asdoc, text(Level seven) h7 save(t.rtf)
asdoc, text(Level eight) heading8 save(t.rtf)
asdoc, text(Level nine) h9 linebreak save(t.rtf)
asdoc, linebreak save(t.rtf)
asdoc, text(x\super10 and x\super-1 y, a\sub i \sub0 j, e\super x\nosupersub y) save(t.rtf)
asdoc, row(Stat, R\super2, H\sub2O) title(Rows: R\super2) save(t.rtf)
asdoc, row(Plain, a\b, 1.5) save(t.rtf)
asdoc sum x y, label text(Before the table) h2 linebreak title(Means of x\sub1) save(t.rtf)
local t asdoc, text(
`t' Open (bracket text
asdoc, text(Title again at 20) title fs(20)
asdoc, text(Panel Data Analysis) title replace save(t.html)
asdoc, text(Chapter one) h1 save(t.html)
asdoc, text(The R\super2 is 0.25 and H\sub2O) heading2 save(t.html)
asdoc, text(Level three) h3 fs(16) save(t.html)
asdoc, text(Level four) h4 save(t.html)
asdoc, text(Level five \b bold \b0 and \i italic) heading5 save(t.html)
asdoc, text(Level six & <seven> $ % _ |) h6 save(t.html)
asdoc, text(Level seven) h7 save(t.html)
asdoc, text(Level eight) heading8 save(t.html)
asdoc, text(Level nine) h9 linebreak save(t.html)
asdoc, linebreak save(t.html)
asdoc, text(x\super10 and x\super-1 y, a\sub i \sub0 j, e\super x\nosupersub y) save(t.html)
asdoc, row(Stat, R\super2, H\sub2O) title(Rows: R\super2) save(t.html)
asdoc, row(Plain, a\b, 1.5) save(t.html)
asdoc sum x y, label text(Before the table) h2 linebreak title(Means of x\sub1) save(t.html)
local t asdoc, text(
`t' Open (bracket text
asdoc, text(Title again at 20) title fs(20)
asdoc, text(Panel Data Analysis) title replace save(t.tex)
asdoc, text(Chapter one) h1 save(t.tex)
asdoc, text(The R\super2 is 0.25 and H\sub2O) heading2 save(t.tex)
asdoc, text(Level three) h3 fs(16) save(t.tex)
asdoc, text(Level four) h4 save(t.tex)
asdoc, text(Level five \b bold \b0 and \i italic) heading5 save(t.tex)
asdoc, text(Level six & <seven> $ % _ |) h6 save(t.tex)
asdoc, text(Level seven) h7 save(t.tex)
asdoc, text(Level eight) heading8 save(t.tex)
asdoc, text(Level nine) h9 linebreak save(t.tex)
asdoc, linebreak save(t.tex)
asdoc, text(x\super10 and x\super-1 y, a\sub i \sub0 j, e\super x\nosupersub y) save(t.tex)
asdoc, row(Stat, R\super2, H\sub2O) title(Rows: R\super2) save(t.tex)
asdoc, row(Plain, a\b, 1.5) save(t.tex)
asdoc sum x y, label text(Before the table) h2 linebreak title(Means of x\sub1) save(t.tex)
local t asdoc, text(
`t' Open (bracket text
asdoc, text(Title again at 20) title fs(20)
asdoc, text(Panel Data Analysis) title replace save(t.md)
asdoc, text(Chapter one) h1 save(t.md)
asdoc, text(The R\super2 is 0.25 and H\sub2O) heading2 save(t.md)
asdoc, text(Level three) h3 fs(16) save(t.md)
asdoc, text(Level four) h4 save(t.md)
asdoc, text(Level five \b bold \b0 and \i italic) heading5 save(t.md)
asdoc, text(Level six & <seven> $ % _ |) h6 save(t.md)
asdoc, text(Level seven) h7 save(t.md)
asdoc, text(Level eight) heading8 save(t.md)
asdoc, text(Level nine) h9 linebreak save(t.md)
asdoc, linebreak save(t.md)
asdoc, text(x\super10 and x\super-1 y, a\sub i \sub0 j, e\super x\nosupersub y) save(t.md)
asdoc, row(Stat, R\super2, H\sub2O) title(Rows: R\super2) save(t.md)
asdoc, row(Plain, a\b, 1.5) save(t.md)
asdoc sum x y, label text(Before the table) h2 linebreak title(Means of x\sub1) save(t.md)
local t asdoc, text(
`t' Open (bracket text
asdoc, text(Title again at 20) title fs(20)
asdoc, text(Panel Data Analysis) title replace save(t.xlsx)
asdoc, text(Chapter one) h1 save(t.xlsx)
asdoc, text(The R\super2 is 0.25 and H\sub2O) heading2 save(t.xlsx)
asdoc, text(Level three) h3 fs(16) save(t.xlsx)
asdoc, text(Level four) h4 save(t.xlsx)
asdoc, text(Level five \b bold \b0 and \i italic) heading5 save(t.xlsx)
asdoc, text(Level six & <seven> $ % _ |) h6 save(t.xlsx)
asdoc, text(Level seven) h7 save(t.xlsx)
asdoc, text(Level eight) heading8 save(t.xlsx)
asdoc, text(Level nine) h9 linebreak save(t.xlsx)
asdoc, linebreak save(t.xlsx)
asdoc, text(x\super10 and x\super-1 y, a\sub i \sub0 j, e\super x\nosupersub y) save(t.xlsx)
asdoc, row(Stat, R\super2, H\sub2O) title(Rows: R\super2) save(t.xlsx)
asdoc, row(Plain, a\b, 1.5) save(t.xlsx)
asdoc sum x y, label text(Before the table) h2 linebreak title(Means of x\sub1) save(t.xlsx)
local t asdoc, text(
`t' Open (bracket text
asdoc, text(Title again at 20) title fs(20)
asdocx, text(asdocx Title) title replace save(u.docx)
asdocx, text(Heading one) h1 font(Arial)
asdocx, text(Heading two at 9) heading2 fs(9)
asdocx, text(Size lasts) h3
asdocx, text(B \sub 1 here) heading2 linebreak
asdocx, text("quoted (open
asdocx sum x, text(R\super2 table) h1 title(T\super2)
asdocx, text(asdocx Title) title replace save(u.rtf)
asdocx, text(Heading one) h1 font(Arial)
asdocx, text(Heading two at 9) heading2 fs(9)
asdocx, text(Size lasts) h3
asdocx, text(B \sub 1 here) heading2 linebreak
asdocx, text("quoted (open
asdocx sum x, text(R\super2 table) h1 title(T\super2)
asdocx, text(asdocx Title) title replace save(u.md)
asdocx, text(Heading one) h1 font(Arial)
asdocx, text(Heading two at 9) heading2 fs(9)
asdocx, text(Size lasts) h3
asdocx, text(B \sub 1 here) heading2 linebreak
asdocx, text("quoted (open
asdocx sum x, text(R\super2 table) h1 title(T\super2)
