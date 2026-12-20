asdoc, text(\b Results \b0 for the \i first \i0 test & <checks>) replace
asdoc, text(Second paragraph \par with a break \line and \cr more) fs(14)
asdoc, text(Größe – naïve 漢字 {braces} \tab tab "quoted") font(Arial)
asdocx, text(asdocx default doc [btp]) save(x.docx) replace btp
asdocx, text(Arial here) font(Arial) fs(11.5)
asdocx, text(sticky size and font)
asdocx, text(left open (bracket
asdoc, text(no extension) save(y) replace
asdoc, text(rtf) save(z.rtf) replace
asdoc, text(R\super2 is 0.25 and H\sub2O and x\super-1 y) save(z.rtf)
asdoc, text(after the rtf: the current file)
asdoc, text(html <b>) save(z.html) replace fs(9)
asdoc, text(tex $ % _ ~ ^ # & \ { }) save(z.tex) replace
asdoc, text(md | pipe *star*) save(z.md) replace
asdoc, text(\b bold \b0 and \i italic) save(z.md)
asdoc, text(xlsx) save(z.xlsx) replace
asdoc, text(12.5) save(z.xlsx)
asdocx, text(asdocx xlsx \b bold) save(w.xlsx) replace
