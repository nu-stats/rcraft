Guide {
    command: "asdoc",
    about: "Adds text and tables to a Word, Rich Text, Excel, HTML, LaTeX or Markdown file",
    points: &[
        p(
            "In R",
            "stata_ad_text_line keeps the document in R and writes the whole file again \
             after each line, the same bytes as StatCraft's built-in asdoc writes: Word and \
             Excel files are zips of stored parts dated 1 January 2026, with no author or \
             time inside. The file's extension picks the format (.docx, .doc and .rtf, \
             .xlsx, .html, .tex, .md); save() without an extension writes .docx, without \
             save() the file the last asdoc line wrote, else myfile.docx; replace starts the \
             file again, otherwise the line adds to it. text() reads asdoc's control words \
             (\\b, \\i, \\par, \\line, \\cr, \\tab, \\super, \\sub); fs() is its size; \
             font() is the document's font under asdoc and the paragraph's under asdocx; \
             btp turns brackets into parentheses. asdocx starts a document at 12 points on \
             A4, asdoc at 10 points on Letter, both in Garamond; under asdocx, fs() and \
             font() last for the session.",
        ),
        p(
            "Not yet",
            "asdoc in front of a command (its table), row(), page setup (landscape, \
             portrait, paper(), dfont(), pagebreak), headings (title, h1 to h9) and \
             linebreak, by, and asdocx setdefaults, resetfmt and collect. A line that uses \
             them is not translated.",
        ),
    ],
}
