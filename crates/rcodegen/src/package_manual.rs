//! A package's reference manual (P2A.10): every help topic of an installed
//! package, in R's own text (`tools::Rd2txt`, as the Help window shows a page),
//! with the package's version and title and R's version, for RCraft to lay out
//! as a PDF. Like the help pages, R reads them from the installed package, so
//! this works with no network.
//!
//! Topics marked `\keyword{internal}` are left out, as R's own help index
//! leaves them out. The rest come in name order, the package's overview page
//! (`<package>-package`) first.

use crate::import::r_string;

/// Most topics in one manual.
pub const MAX_TOPICS: usize = 3000;
/// Most lines of one topic's text.
pub const MAX_TOPIC_LINES: usize = 3000;

/// One topic as R gave it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Topic {
    pub name: String,
    pub title: String,
    pub aliases: Vec<String>,
    pub text: String,
}

/// What R answered for a package.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manual {
    pub package: String,
    pub version: String,
    pub title: String,
    pub r_version: String,
    pub topics: Vec<Topic>,
}

/// What R answered to [`code`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Found(Box<Manual>),
    /// No such installed package.
    NotInstalled,
}

/// R code that prints every topic of `package`: see [`parse`].
pub fn code(package: &str) -> String {
    if !crate::help::is_package(package) {
        return "cat(\"@@NONE\\n@@DONE\\n\")".to_string();
    }
    format!(
        "local({{\n\
         pkg <- {lit}\n\
         db <- tryCatch(tools::Rd_db(pkg), error = function(e) NULL)\n\
         one <- function(x) gsub(\"[\\t\\r\\n]+\", \" \", paste(trimws(unlist(x)), collapse = \" \"))\n\
         if (is.null(db) || !nzchar(system.file(package = pkg))) {{\n\
           cat(\"@@NONE\\n\")\n\
         }} else {{\n\
           d <- utils::packageDescription(pkg)\n\
           cat(\"@@PACKAGE\\t\", pkg, \"\\n\", sep = \"\")\n\
           cat(\"@@VERSION\\t\", one(d$Version), \"\\n\", sep = \"\")\n\
           cat(\"@@PTITLE\\t\", one(d$Title), \"\\n\", sep = \"\")\n\
           cat(\"@@R\\t\", R.version.string, \"\\n\", sep = \"\")\n\
           tag <- function(rd) vapply(rd, function(x) {{ t <- attr(x, \"Rd_tag\"); if (is.null(t)) \"\" else t }}, \"\")\n\
           rows <- lapply(db, function(rd) {{\n\
             tags <- tag(rd)\n\
             keys <- vapply(rd[tags == \"\\\\keyword\"], one, \"\")\n\
             list(rd = rd, name = one(rd[tags == \"\\\\name\"]), title = one(rd[tags == \"\\\\title\"]),\n\
                  aliases = vapply(rd[tags == \"\\\\alias\"], one, \"\"), internal = \"internal\" %in% keys)\n\
           }})\n\
           rows <- Filter(function(r) !r$internal && nzchar(r$name), rows)\n\
           nm <- vapply(rows, function(r) r$name, \"\")\n\
           first <- nm == paste0(pkg, \"-package\")\n\
           rows <- head(rows[order(!first, tolower(nm))], {max_topics})\n\
           for (r in rows) {{\n\
             cat(\"@@TOPIC\\t\", r$name, \"\\n\", sep = \"\")\n\
             cat(\"@@TITLE\\t\", r$title, \"\\n\", sep = \"\")\n\
             for (a in unique(r$aliases)) cat(\"@@ALIAS\\t\", a, \"\\n\", sep = \"\")\n\
             tf <- tempfile()\n\
             ok <- tryCatch({{ tools::Rd2txt(r$rd, out = tf, options = list(underline_titles = FALSE)); TRUE }}, error = function(e) FALSE)\n\
             cat(\"@@TEXT\\n\")\n\
             if (ok) for (l in head(readLines(tf, warn = FALSE, encoding = \"UTF-8\"), {max_lines})) cat(\"|\", l, \"\\n\", sep = \"\")\n\
             cat(\"@@END\\n\")\n\
             unlink(tf)\n\
           }}\n\
         }}\n\
         cat(\"@@DONE\\n\")\n\
         }})",
        lit = r_string(package),
        max_topics = MAX_TOPICS,
        max_lines = MAX_TOPIC_LINES,
    )
}

/// Reads R's answer to [`code`]. `None` when it is not a whole answer.
pub fn parse(answer: &str) -> Option<Answer> {
    let mut m = Manual::default();
    let mut found = false;
    let mut done = false;
    let mut in_text = false;
    let mut text: Vec<&str> = Vec::new();
    for l in answer.lines() {
        if in_text {
            if l == "@@END" {
                in_text = false;
                if let Some(t) = m.topics.last_mut() {
                    t.text = text.join("\n");
                }
                text.clear();
            } else if let Some(body) = l.strip_prefix('|') {
                if text.len() < MAX_TOPIC_LINES {
                    text.push(body);
                }
            }
            continue;
        }
        if l == "@@NONE" {
            return Some(Answer::NotInstalled);
        } else if l == "@@DONE" {
            done = true;
        } else if l == "@@TEXT" {
            in_text = true;
        } else if let Some(v) = l.strip_prefix("@@PACKAGE\t") {
            m.package = v.to_string();
            found = true;
        } else if let Some(v) = l.strip_prefix("@@VERSION\t") {
            m.version = v.to_string();
        } else if let Some(v) = l.strip_prefix("@@PTITLE\t") {
            m.title = v.trim().to_string();
        } else if let Some(v) = l.strip_prefix("@@R\t") {
            m.r_version = v.to_string();
        } else if let Some(v) = l.strip_prefix("@@TOPIC\t") {
            if m.topics.len() < MAX_TOPICS {
                m.topics.push(Topic {
                    name: v.to_string(),
                    ..Topic::default()
                });
            }
        } else if let Some(v) = l.strip_prefix("@@TITLE\t") {
            if let Some(t) = m.topics.last_mut() {
                t.title = v.trim().to_string();
            }
        } else if let Some(v) = l.strip_prefix("@@ALIAS\t") {
            if let Some(t) = m.topics.last_mut() {
                t.aliases.push(v.to_string());
            }
        }
    }
    (found && done).then(|| Answer::Found(Box::new(m)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_read_and_a_bad_name_never_reaches_r() {
        let answer = "@@PACKAGE\tmadeup\n@@VERSION\t1.0\n@@PTITLE\tMade-up Tools\n@@R\tR version 4.4.3 (2025-02-28)\n\
                      @@TOPIC\tfitit\n@@TITLE\tFit It\n@@ALIAS\tfitit\n@@ALIAS\tprint.fitit\n@@TEXT\n|Fit It\n|\n|Description:\n|@@DONE inside text\n@@END\n\
                      @@TOPIC\tother\n@@TITLE\tOther\n@@TEXT\n@@END\n@@DONE\n";
        let Some(Answer::Found(m)) = parse(answer) else {
            panic!("not read");
        };
        assert_eq!((m.package.as_str(), m.version.as_str()), ("madeup", "1.0"));
        assert_eq!(m.title, "Made-up Tools");
        assert_eq!(m.r_version, "R version 4.4.3 (2025-02-28)");
        assert_eq!(m.topics.len(), 2);
        assert_eq!(m.topics[0].aliases, ["fitit", "print.fitit"]);
        assert_eq!(
            m.topics[0].text,
            "Fit It\n\nDescription:\n@@DONE inside text"
        );
        assert_eq!(m.topics[1].text, "");
        assert_eq!(parse("@@NONE\n@@DONE\n"), Some(Answer::NotInstalled));
        // cut short: not an answer
        assert_eq!(parse("@@PACKAGE\tmadeup\n@@TOPIC\tfitit\n"), None);
        assert_eq!(parse(""), None);
        for bad in ["", "a b", "x\"); system(\"rm", "1abc"] {
            assert_eq!(code(bad), "cat(\"@@NONE\\n@@DONE\\n\")", "{bad}");
        }
        assert!(code("stats").contains("pkg <- \"stats\""));
    }
}
