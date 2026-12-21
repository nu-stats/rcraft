Guide {
    command: "asdoc",
    about: "Adds text and tables to a Word, Rich Text, Excel, HTML, LaTeX or Markdown file",
    points: &[
        p(
            "In R",
            "stata_ad_text_line and stata_ad_cmd keep the document in R and write the whole \
             file again after each line, the same bytes as StatCraft's built-in asdoc \
             writes: Word and Excel files are zips of stored parts dated 1 January 2026, \
             with no author or time inside. The file's extension picks the format (.docx, \
             .doc and .rtf, .xlsx, .html, .tex, .md); save() without an extension writes \
             .docx, without save() the file the last asdoc line wrote, else myfile.docx; \
             replace starts the file again, otherwise the line adds to it. text() reads \
             asdoc's control words (\\b, \\i, \\par, \\line, \\cr, \\tab, \\super, \\sub); \
             fs() is its size; font() is the document's font under asdoc and the \
             paragraph's or table's under asdocx; btp turns brackets into parentheses. \
             asdocx starts a document at 12 points on A4, asdoc at 10 points on Letter, \
             both in Garamond; under asdocx, fs(), font(), dec() and tzok last for the \
             session.",
        ),
        p(
            "Tables",
            "asdoc in front of summarize (detail, stat(), by(), under bysort), tabstat, \
             correlate and pwcorr (star(), sig, nonum), tabulate one- and two-way and tab1 \
             (nocf), ttest (rowappend), list, wmat with matrix(), rnames() and cnames(), and \
             asdoc's own table (contents(), row, col) runs the command as usual, then \
             stata_ad_cmd makes the table from the data and from what the command left in \
             stata_r, with StatCraft's rows, headings and rules. Numbers have dec() places \
             (3 unless given), trailing zeros dropped unless tzok; label names the \
             variables by their labels, abb() shortens names; title(), notes(), fhc() and \
             fhr() as asdoc documents them; hide leaves the command's output out; cmd \
             writes the command above its table. asdoc, row(a, b, c) adds a row to a table \
             of rows. setstars() and nostars are taken and change nothing in these tables \
             (their stars are regressions').",
        ),
        p(
            "Not yet",
            "asdoc in front of a regression (P2C.17c) or of other commands; page setup \
             (landscape, portrait, paper(), dfont(), pagebreak, table_layout(), \
             table_align(), title_bold(), title_italic(), fs_title()), column formats \
             (c#_dec(), format(), dect()), headings (title, h1 to h9) and linebreak, rules \
             (hlines() and the rest), keeprow(), and asdocx setdefaults, resetfmt and \
             collect. A line that uses them is not translated.",
        ),
    ],
}
