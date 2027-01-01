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
            "Text",
            "h1 to h9 (or heading1 to heading9) make the line's text() a heading and a \
             bare title the document's title (title() is still a table's title); both are \
             bold and, unless fs() says, larger: the title by 10 points, h1 by 6, h2 by 4, \
             h3 by 2. Word files get Title and Heading 1 to 9 styles, so the navigation \
             pane lists them. linebreak adds an empty paragraph after the text, or alone. \
             \\super and \\sub raise or lower the next word in text, titles and table \
             cells (R\\super2); \\super0, \\sub0, \\nosupersub or a space end it. A text( \
             left open at the end of the line is closed, so a local holding asdocx, text( \
             works.",
        ),
        p(
            "Page setup",
            "landscape or portrait, paper(letter, legal, A3, A4 or B4JIS) and dfont() set \
             the document's page and font and stay for later lines that add to it; \
             table_layout(fixed, autofit or auto), table_align(left, center or right), \
             title_bold(), title_italic() and fs_title() go to the table the line makes or \
             adds to (a nested or wide table keeps them); pagebreak (before or after) puts \
             a page break before or after what the line adds, or at the end when it adds \
             nothing, never two side by side. \\cr in a title or text starts a new line. \
             A value asdoc does not take stops the line (Stata: r(198)) before the command \
             runs. Under asdocx all of these but pagebreak last for the session.",
        ),
        p(
            "Numbers",
            "Each number goes into its table as a mark and is written by its column's \
             rules when the table is done (column 1 is the row names): c#_dec() sets the \
             places of column #, c#_tzok keeps its trailing zeros, c#_disfmt(%fmt) gives it \
             a display format; format(%fmt), such as %9.3f, %12.2fc or %9.3g, sets every \
             other number (counts stay whole); dect() sets the places of t values, p values \
             and standard errors, which format() leaves alone. A nested or wide table keeps \
             the rules given with each model. A format that is not a number format stops \
             the line (Stata: r(120)), a c#_dec() that is not a number too (r(198)), before \
             the command runs. Under asdocx they last for the session, each by its own \
             name, and each line shows the table it wrote with its rows and columns \
             numbered, to pick the # of c#_dec().",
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
            "Regressions",
            "asdoc in front of any estimation command runs the model as usual, then \
             stata_ad_cmd makes StatCraft's table from e(b), e(V) and the statistics in \
             stata_e, with the intervals of the r(table) the command left. After margins \
             and pwcompare the table comes from r(b) and r(V); mean, proportion, ratio and \
             total get a table of estimates. Factor variables sit under a heading row, \
             their levels named by value label (with the reference level in nested \
             tables); eform shows exponentiated coefficients; keeprow() keeps the rows \
             named and adds those of later lines to the same table. Alone, the detailed table: coefficient, standard \
             error, t or z, p, the interval at the command's level() (noci leaves it out) \
             and stars (nostars leaves them out, setstars() sets them), then the mean and \
             standard deviation of the dependent variable, R-squared, the model test and \
             AIC and BIC. With nest, each model is a column of one table: cnames() names \
             it, add() adds rows of text, keep() and drop() pick the coefficients, stat() \
             adds statistics from e(), rep(se|t|p|ci) says what goes under each \
             coefficient, reset starts a new table, notes() adds a note; under bysort each \
             group is a column. With wide, each model is a row: t() or se() (below or \
             side) adds t values or standard errors, stars, bracket, notse and nor2 change \
             the cells, stat() adds columns, cnames() names them, add() names the row, \
             newtable starts a new table and end adds the notes. asdoc names the constant \
             Constant and asdocx Intercept.",
        ),
        p(
            "Rules and what lasts",
            "hlines(\"1 2\") puts a rule above rows 1 and 2 (counted from the top, \
             headings included) instead of asdoc's rules above and below the headings; \
             hlines_style(\"single double\") gives each of them one of Word's border \
             styles (single, double, dotted, dashed, thick, triple, wave and the rest); \
             hrend_style() and hrend_width() (4 to 75 eighths of a point) shape the rule \
             under the last row. Word, Rich Text and HTML draw the styles; Excel, LaTeX \
             and Markdown place the rules. Under asdocx every option of page setup, text, \
             numbers and rules lasts for the session. asdocx setdefaults, options saves \
             defaults for later asdocx lines (asdoc lines keep the built-in values) in \
             RCraft's own settings (asdocx.txt in RCraft's folder; in the browser, the \
             browser's storage); typed and lasting options come first; setdefaults alone \
             lists them and setdefaults, clear removes them. asdocx resetfmt forgets the \
             session's options and goes back to the saved defaults. asdocx collect on \
             keeps asdoc lines quiet (no command output, no Click to Open File) until \
             asdocx collect off, for loops.",
        ),
        p(
            "Graphs",
            "asdoc in front of a graph command (scatter, twoway, line, histogram, \
             kdensity, graph bar, box, pie, matrix or combine, coefplot, marginsplot and \
             the other graphs Stata mode draws) runs it as usual, then puts the graph in \
             the document as a picture: in Word an inline picture in its own centred \
             paragraph, in Rich Text a PNG in the file, in HTML and Markdown the PNG \
             inline, in LaTeX a PNG beside the .tex (name_fig1.png, name_fig2.png ...) \
             placed with \\includegraphics; Excel files leave it out. width() and \
             height() give its size in pixels of 1/96 inch (8 to 16000, else Stata: \
             r(198)); one given, the other follows a 5:3 shape; neither, 6 inches wide. \
             The picture is drawn by R with png() at twice that size, so it looks like \
             R's graphs, not StatCraft's; its size and place in the file are \
             StatCraft's. width() and height() are asdoc's, so histogram's own width() \
             cannot be given on an asdoc line.",
        ),
        p(
            "Not yet",
            "asdoc in front of other commands (more tables come later). A line that \
             uses them is not translated.",
        ),
    ],
}
