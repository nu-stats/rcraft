//! P8.7e: errors that offer the fix. When R says it could not find an object
//! or a function, or that a column is not there, the closest names are found
//! by fixed rules (edit distance and upper/lower case), the failing line is
//! rewritten with that one name changed, and the error is read in plain words.
//! No service is asked and nothing is guessed: a name is offered only when it
//! is close, and the words say what R said, the usual causes and what to check.
//!
//! R's own error text and the original line stay as they are in Results, the
//! log and the Script; a corrected line runs as a new command.
//!
//! Everything here is bounded: names, the lists of names, the line and the
//! work of comparing are capped, and odd input (empty, huge, non-ASCII) gives
//! no offer rather than a failure.

use rcraft_rcodegen::r_string;

/// Longest name (in characters) that is compared.
pub const MAX_NAME_CHARS: usize = 64;
/// Most names offered.
pub const MAX_SUGGESTIONS: usize = 3;
/// Most data frames whose columns are looked at.
pub const MAX_FRAMES: usize = 8;
/// Most columns kept for one data frame.
pub const MAX_COLUMNS: usize = 2000;
/// Most object or function names kept.
pub const MAX_POOL: usize = 20_000;
/// Most names of the line asked about.
const MAX_TOKENS: usize = 200;
/// A longer line is not rewritten.
pub const MAX_CODE_BYTES: usize = 20_000;
/// A command of more lines than this is not offered to run again.
pub const MAX_CODE_LINES: usize = 12;

/// What R could not find.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `object 'x' not found`.
    Object,
    /// `could not find function "f"`.
    Function,
    /// `undefined columns selected` (R names no column).
    Columns,
}

/// What an error message says is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub kind: Kind,
    /// The name R gave; none for [`Kind::Columns`].
    pub name: Option<String>,
}

/// Straight quotes for the curly ones some R builds print.
fn straight(text: &str) -> String {
    text.replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"")
}

/// The text between `start` and the next `end` after it.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let rest = text.get(from..)?;
    let to = rest.find(end)?;
    rest.get(..to)
}

/// A name from R's message, if it can be a name.
fn clean_name(name: Option<&str>) -> Option<String> {
    let name = name?;
    (!name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && !name.contains(['\n', '\r', '\t', '`']))
    .then(|| name.to_string())
}

/// Reads R's message: `None` when it is not about a missing name.
pub fn read_error(message: &str) -> Option<Missing> {
    let m = straight(message);
    if m.contains("object '") && m.contains("' not found") {
        return Some(Missing {
            kind: Kind::Object,
            name: clean_name(between(&m, "object '", "' not found")),
        });
    }
    if m.contains("could not find function \"") {
        return Some(Missing {
            kind: Kind::Function,
            name: clean_name(between(&m, "could not find function \"", "\"")),
        });
    }
    // dplyr and tidyselect: Column `x` doesn't exist.
    if m.contains("Column `") && m.contains("` doesn't exist") {
        return Some(Missing {
            kind: Kind::Object,
            name: clean_name(between(&m, "Column `", "`")),
        });
    }
    if m.contains("undefined columns selected") {
        return Some(Missing {
            kind: Kind::Columns,
            name: None,
        });
    }
    None
}

// ---------------------------------------------------------------- the line

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TokKind {
    Ident,
    /// A name in backticks; the token's text is what is inside them.
    Backtick,
    Str,
    Number,
    Punct,
}

#[derive(Clone, Copy, Debug)]
struct Tok<'a> {
    kind: TokKind,
    start: usize,
    end: usize,
    text: &'a str,
}

fn ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '.' || c == '_'
}

fn ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '.' || c == '_'
}

/// Where the string that opens with `quote` at `at` ends (just after its
/// closing quote, or the end of the text when it is not closed).
fn string_end(code: &str, at: usize, quote: char) -> usize {
    let mut escaped = false;
    for (i, c) in code
        .get(at + quote.len_utf8()..)
        .unwrap_or("")
        .char_indices()
    {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == quote {
            return at + quote.len_utf8() + i + c.len_utf8();
        }
    }
    code.len()
}

/// Where the raw string `r"(...)"` (any dashes and bracket) starting at `at`
/// ends, if one starts there.
fn raw_string_end(code: &str, at: usize) -> Option<usize> {
    let rest = code.get(at + 1..)?;
    let mut chars = rest.chars();
    let quote = chars.next().filter(|c| *c == '"' || *c == '\'')?;
    let after_quote = rest.get(quote.len_utf8()..)?;
    let dashes = after_quote.chars().take_while(|c| *c == '-').count();
    let open = after_quote.get(dashes..)?.chars().next()?;
    let close = match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => return None,
    };
    let body_at = at + 1 + quote.len_utf8() + dashes + open.len_utf8();
    let ending = format!("{close}{}{quote}", "-".repeat(dashes));
    match code.get(body_at..)?.find(&ending) {
        Some(i) => Some(body_at + i + ending.len()),
        None => Some(code.len()),
    }
}

const OPERATORS: &[&str] = &[
    "<<-", "->>", ":::", "<-", "->", "::", "==", "!=", "<=", ">=", "|>", "&&", "||",
];

/// R's lexical pieces, enough to find whole names outside strings and comments.
fn lex(code: &str) -> Vec<Tok<'_>> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(c) = code.get(i..).and_then(|s| s.chars().next()) {
        let n = c.len_utf8();
        let next = code.get(i + n..).and_then(|s| s.chars().next());
        if c.is_whitespace() {
            i += n;
        } else if c == '#' {
            i = code
                .get(i..)
                .and_then(|s| s.find('\n'))
                .map_or(code.len(), |j| i + j);
        } else if c == '"' || c == '\'' {
            let end = string_end(code, i, c);
            out.push(Tok {
                kind: TokKind::Str,
                start: i,
                end,
                text: code.get(i..end).unwrap_or(""),
            });
            i = end;
        } else if (c == 'r' || c == 'R') && raw_string_end(code, i).is_some() {
            let end = raw_string_end(code, i).unwrap_or(code.len());
            out.push(Tok {
                kind: TokKind::Str,
                start: i,
                end,
                text: code.get(i..end).unwrap_or(""),
            });
            i = end;
        } else if c == '`' {
            let mut end = code.len();
            let mut inner_end = code.len();
            let mut escaped = false;
            for (j, d) in code.get(i + n..).unwrap_or("").char_indices() {
                if escaped {
                    escaped = false;
                } else if d == '\\' {
                    escaped = true;
                } else if d == '`' {
                    inner_end = i + n + j;
                    end = inner_end + 1;
                    break;
                }
            }
            out.push(Tok {
                kind: TokKind::Backtick,
                start: i,
                end,
                text: code.get(i + n..inner_end).unwrap_or(""),
            });
            i = end;
        } else if c.is_ascii_digit() || (c == '.' && next.is_some_and(|d| d.is_ascii_digit())) {
            let mut end = i;
            let mut prev = ' ';
            for (j, d) in code.get(i..).unwrap_or("").char_indices() {
                let sign = (d == '+' || d == '-') && (prev == 'e' || prev == 'E');
                if !(ident_char(d) || sign) {
                    break;
                }
                prev = d;
                end = i + j + d.len_utf8();
            }
            out.push(Tok {
                kind: TokKind::Number,
                start: i,
                end,
                text: code.get(i..end).unwrap_or(""),
            });
            i = end;
        } else if ident_start(c) {
            let len: usize = code
                .get(i..)
                .unwrap_or("")
                .chars()
                .take_while(|d| ident_char(*d))
                .map(char::len_utf8)
                .sum();
            let end = i + len;
            out.push(Tok {
                kind: TokKind::Ident,
                start: i,
                end,
                text: code.get(i..end).unwrap_or(""),
            });
            i = end;
        } else {
            let rest = code.get(i..).unwrap_or("");
            let end = if c == '%' {
                // %in%, %o%, %>% ...: to the next % on the same line
                rest.get(n..)
                    .and_then(|r| r.find(['%', '\n']).map(|j| (j, r.get(j..j + 1))))
                    .filter(|(_, ch)| *ch == Some("%"))
                    .map_or(i + n, |(j, _)| i + n + j + 1)
            } else {
                OPERATORS
                    .iter()
                    .find(|op| rest.starts_with(**op))
                    .map_or(i + n, |op| i + op.len())
            };
            out.push(Tok {
                kind: TokKind::Punct,
                start: i,
                end,
                text: code.get(i..end).unwrap_or(""),
            });
            i = end;
        }
    }
    out
}

/// The names in `code` (plain and in backticks), once each, for asking R what
/// they are. Strings, comments and numbers are left out.
pub fn identifiers(code: &str) -> Vec<String> {
    if code.len() > MAX_CODE_BYTES {
        return Vec::new();
    }
    let mut seen = Vec::<String>::new();
    for t in lex(code) {
        if matches!(t.kind, TokKind::Ident | TokKind::Backtick)
            && !t.text.is_empty()
            && t.text.chars().count() <= MAX_NAME_CHARS
            && !t.text.contains(['\n', '\r', '\t'])
            && !seen.iter().any(|s| s == t.text)
        {
            seen.push(t.text.to_string());
            if seen.len() >= MAX_TOKENS {
                break;
            }
        }
    }
    seen
}

const RESERVED: &[&str] = &[
    "if",
    "else",
    "repeat",
    "while",
    "function",
    "for",
    "next",
    "break",
    "TRUE",
    "FALSE",
    "NULL",
    "Inf",
    "NaN",
    "NA",
    "NA_integer_",
    "NA_real_",
    "NA_character_",
    "in",
];

/// Whether R reads `name` as a name without backticks.
pub fn is_syntactic(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let second = chars.clone().next();
    let starts =
        first.is_alphabetic() || (first == '.' && !second.is_some_and(|c| c.is_ascii_digit()));
    starts && name.chars().all(ident_char) && !RESERVED.contains(&name)
}

/// `code` with the name `from` changed to `to` wherever it is a whole name that
/// R looked up: not inside a string or comment, not after `$`, `@` or `::`, not
/// the name of an argument or the target of an assignment, and for a function
/// only where it is called. The count of changes comes with it; `None` when
/// the name does not occur so (or the line is too long to look at).
pub fn rewrite(code: &str, kind: Kind, from: &str, to: &str) -> Option<(String, usize)> {
    if code.len() > MAX_CODE_BYTES || from.is_empty() || to.is_empty() || to.contains('`') {
        return None;
    }
    let toks = lex(code);
    let mut out = String::with_capacity(code.len() + to.len());
    let mut at = 0;
    let mut count = 0;
    for (i, t) in toks.iter().enumerate() {
        if !matches!(t.kind, TokKind::Ident | TokKind::Backtick) || t.text != from {
            continue;
        }
        let prev = i.checked_sub(1).and_then(|p| toks.get(p));
        let next = toks.get(i + 1);
        let is = |tok: Option<&Tok>, ops: &[&str]| {
            tok.is_some_and(|t| t.kind == TokKind::Punct && ops.contains(&t.text))
        };
        let skip = match kind {
            Kind::Function => !is(next, &["("]) || is(prev, &["$", "@", "::", ":::"]),
            _ => {
                is(prev, &["$", "@", "::", ":::", "->", "->>"])
                    || is(next, &["(", "=", "<-", "<<-", "::", ":::"])
            }
        };
        if skip {
            continue;
        }
        out.push_str(code.get(at..t.start)?);
        if t.kind == TokKind::Backtick || !is_syntactic(to) {
            out.push('`');
            out.push_str(to);
            out.push('`');
        } else {
            out.push_str(to);
        }
        at = t.end;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    out.push_str(code.get(at..)?);
    Some((out, count))
}

// ------------------------------------------------------------------ names

/// Characters, lowercased, for comparing.
fn lower(s: &str) -> Vec<char> {
    s.chars().flat_map(char::to_lowercase).collect()
}

/// Edit distance counting a swap of two neighbors as one, or `None` when it is
/// more than `limit`.
fn distance(a: &[char], b: &[char], limit: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    let width = b.len() + 1;
    let mut two: Vec<usize> = vec![0; width];
    let mut one: Vec<usize> = (0..width).collect();
    let mut now: Vec<usize> = vec![0; width];
    for i in 1..=a.len() {
        if let Some(first) = now.first_mut() {
            *first = i;
        }
        let mut row_min = i;
        for j in 1..=b.len() {
            let same = a.get(i - 1) == b.get(j - 1);
            let mut d = one
                .get(j - 1)
                .copied()
                .unwrap_or(usize::MAX)
                .saturating_add(usize::from(!same));
            d = d.min(one.get(j).copied().unwrap_or(usize::MAX).saturating_add(1));
            d = d.min(
                now.get(j - 1)
                    .copied()
                    .unwrap_or(usize::MAX)
                    .saturating_add(1),
            );
            if i > 1 && j > 1 && a.get(i - 1) == b.get(j - 2) && a.get(i - 2) == b.get(j - 1) {
                d = d.min(
                    two.get(j - 2)
                        .copied()
                        .unwrap_or(usize::MAX)
                        .saturating_add(1),
                );
            }
            if let Some(cell) = now.get_mut(j) {
                *cell = d;
            }
            row_min = row_min.min(d);
        }
        if row_min > limit {
            return None;
        }
        std::mem::swap(&mut two, &mut one);
        std::mem::swap(&mut one, &mut now);
    }
    one.get(b.len()).copied().filter(|d| *d <= limit)
}

/// How far a name may be from the one R could not find: none for a name of one
/// or two characters (a slip there cannot be told from another name), one for
/// three to five, two for six to nine, three beyond.
fn allowed(len: usize) -> usize {
    match len {
        0..=2 => 0,
        3..=5 => 1,
        6..=9 => 2,
        _ => 3,
    }
}

/// One data frame named in the line, with its columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub name: String,
    pub columns: Vec<String>,
}

/// What R said exists, from [`lookup_code`]'s answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pools {
    /// The data frames the line names, with their columns.
    pub frames: Vec<Frame>,
    /// Objects visible to the session that are not functions.
    pub objects: Vec<String>,
    /// Functions visible on the search path.
    pub functions: Vec<String>,
}

/// R code that lists, out of sight, what a name could be mistaken for: the
/// columns of the data frames `code` names and, for an object, the objects the
/// session can see, or, for a function, the functions on the search path. It
/// prints tab-separated lines: `F`, the frame, its columns; `O` or `M`, a name.
pub fn lookup_code(code: &str, kind: Kind) -> String {
    let names = identifiers(code)
        .iter()
        .map(|n| r_string(n))
        .collect::<Vec<_>>()
        .join(", ");
    let (scan, tag) = match kind {
        Kind::Object => ("TRUE", "O"),
        Kind::Function => ("TRUE", "M"),
        Kind::Columns => ("FALSE", "O"),
    };
    let functions = matches!(kind, Kind::Function);
    format!(
        r#"invisible(tryCatch(local({{
  keep <- function(x) x[!grepl("[\t\r\n]", x)]
  nf <- 0L
  for (t in unique(c({names}))) {{
    if (nf >= {MAX_FRAMES}L) break
    v <- tryCatch(get0(t, envir = globalenv(), mode = "list"), error = function(e) NULL)
    if (is.data.frame(v)) {{
      nf <- nf + 1L
      cols <- keep(names(v))
      cols <- cols[seq_len(min(length(cols), {MAX_COLUMNS}L))]
      cat(paste(c("F", t, cols), collapse = "\t"), "\n", sep = "")
    }}
  }}
  total <- 0L
  for (e in if ({scan}) search() else character()) {{
    env <- tryCatch(as.environment(e), error = function(e) NULL)
    if (is.null(env) || total >= {MAX_POOL}L) next
    nm <- keep(ls(env))
    if (!length(nm)) next
    isf <- vapply(nm, function(s) exists(s, envir = env, mode = "function", inherits = FALSE), NA)
    pick <- if ({functions}) nm[isf] else nm[!isf]
    pick <- pick[seq_len(min(length(pick), {MAX_POOL}L - total))]
    total <- total + length(pick)
    if (length(pick)) cat(paste0("{tag}", "\t", pick, "\n"), sep = "")
  }}
}}), error = function(e) NULL))"#,
        functions = if functions { "TRUE" } else { "FALSE" },
    )
}

/// Reads what [`lookup_code`]'s code printed. A line that cannot be read is
/// skipped; the lists are capped.
pub fn parse_pools(text: &str) -> Pools {
    let mut pools = Pools::default();
    for line in text.lines() {
        let mut fields = line.split('\t');
        match fields.next() {
            Some("F") if pools.frames.len() < MAX_FRAMES => {
                let Some(name) = fields.next().filter(|n| !n.is_empty()) else {
                    continue;
                };
                pools.frames.push(Frame {
                    name: name.to_string(),
                    columns: fields
                        .filter(|c| !c.is_empty())
                        .take(MAX_COLUMNS)
                        .map(str::to_string)
                        .collect(),
                });
            }
            Some("O") if pools.objects.len() < MAX_POOL => {
                if let Some(n) = fields.next().filter(|n| !n.is_empty()) {
                    pools.objects.push(n.to_string());
                }
            }
            Some("M") if pools.functions.len() < MAX_POOL => {
                if let Some(n) = fields.next().filter(|n| !n.is_empty()) {
                    pools.functions.push(n.to_string());
                }
            }
            _ => {}
        }
    }
    pools.objects.sort();
    pools.objects.dedup();
    pools.functions.sort();
    pools.functions.dedup();
    pools
}

/// Where a suggested name comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A column of this data frame.
    Column(String),
    /// An object in the session.
    Object,
    /// A function on the search path.
    Function,
}

impl Origin {
    /// In words, for under the name.
    pub fn describe(&self) -> String {
        match self {
            Origin::Column(frame) => format!("a column of {frame}"),
            Origin::Object => "an object in this session".to_string(),
            Origin::Function => "a function R can see".to_string(),
        }
    }
}

/// A name that is close to the one R could not find.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub origin: Origin,
}

/// The nearest of `names` to `missing`, all those at the least distance, as
/// far as that is within the allowance.
fn nearest<'a>(
    missing: &[char],
    limit: usize,
    names: impl Iterator<Item = (&'a str, Origin)>,
) -> Vec<Candidate> {
    let mut best = usize::MAX;
    let mut found: Vec<Candidate> = Vec::new();
    for (name, origin) in names {
        if name.chars().count() > MAX_NAME_CHARS || name.contains('`') {
            continue;
        }
        let Some(d) = distance(missing, &lower(name), limit.min(best)) else {
            continue;
        };
        if d < best {
            best = d;
            found.clear();
        }
        if d == best && !found.iter().any(|c| c.name == name) {
            found.push(Candidate {
                name: name.to_string(),
                origin,
            });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found.truncate(MAX_SUGGESTIONS);
    found
}

/// The names closest to what R could not find: the columns of the data frames
/// the line names first, then the session's objects (for an object), or the
/// functions R can see (for a function). Those at the least distance, at most
/// three; none when nothing is within the allowance.
pub fn suggest(missing: &Missing, pools: &Pools) -> Vec<Candidate> {
    let Some(name) = missing.name.as_deref().filter(|n| !n.is_empty()) else {
        return Vec::new();
    };
    let wanted = lower(name);
    let limit = allowed(wanted.len());
    match missing.kind {
        Kind::Columns => Vec::new(),
        Kind::Function => nearest(
            &wanted,
            limit,
            pools
                .functions
                .iter()
                .map(|f| (f.as_str(), Origin::Function)),
        ),
        Kind::Object => {
            let columns = pools.frames.iter().flat_map(|f| {
                f.columns
                    .iter()
                    .map(move |c| (c.as_str(), Origin::Column(f.name.clone())))
            });
            let found = nearest(&wanted, limit, columns);
            if !found.is_empty() {
                return found;
            }
            nearest(
                &wanted,
                limit,
                pools.objects.iter().map(|o| (o.as_str(), Origin::Object)),
            )
        }
    }
}

// ------------------------------------------------------------------- words

/// An error read in plain words, from fixed rules: what R said, the usual
/// causes and what to check. It names no cause beyond the usual ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explanation {
    pub what: String,
    pub cause: String,
    pub checks: Vec<String>,
}

impl Explanation {
    /// The whole reading as plain text (also what the snapshot tests keep).
    pub fn text(&self) -> String {
        let mut out = format!(
            "What R said: {}\nUsual cause: {}\nWhat to check:\n",
            self.what, self.cause
        );
        for c in &self.checks {
            out.push_str("- ");
            out.push_str(c);
            out.push('\n');
        }
        out
    }
}

/// The plain-words reading of an error about a missing name; `near` are the
/// names found close to it, if any.
pub fn explain(missing: &Missing, near: &[Candidate]) -> Explanation {
    let named = |what: &str| match &missing.name {
        Some(n) => format!("R looked for {what} named `{n}` and did not find one."),
        None => format!("R looked for {what} and did not find one."),
    };
    let mut e = match missing.kind {
        Kind::Object => Explanation {
            what: named("an object"),
            cause: "The usual cause is a spelling slip. R is exact about spelling and about \
                    upper and lower case, so Wt and wt are different names. The other common \
                    cause is a name that has not been created in this session, such as a data \
                    frame that has not been opened or a line that has not been run."
                .to_string(),
            checks: vec![
                "Compare the name with the Variables list, which shows each column's exact \
                 spelling."
                    .to_string(),
                "Open the Objects list to see what exists in this session.".to_string(),
                "If the name is a data set from a package, load the package first with \
                 library()."
                    .to_string(),
            ],
        },
        Kind::Function => Explanation {
            what: named("a function"),
            cause: "The usual cause is a spelling slip in the function's name. The other \
                    common cause is a function that lives in a package that is not loaded yet."
                .to_string(),
            checks: vec![
                "Check the spelling, including upper and lower case.".to_string(),
                "If the function comes from a package, load it with library(package) first, \
                 or write package::function."
                    .to_string(),
                "The Packages window shows which packages are installed.".to_string(),
            ],
        },
        Kind::Columns => Explanation {
            what: "You asked for a column that the data frame does not have.".to_string(),
            cause: "The usual cause is a spelling slip in the column's name, or upper and \
                    lower case that does not match. Another is working with a different data \
                    frame than you meant."
                .to_string(),
            checks: vec![
                "Compare the names you typed with the Variables list.".to_string(),
                "Check which data frame the line uses.".to_string(),
            ],
        },
    };
    if !near.is_empty() {
        let names: Vec<String> = near.iter().map(|c| format!("`{}`", c.name)).collect();
        e.checks.insert(
            0,
            format!(
                "A name spelled almost the same exists: {}.",
                join_or(&names)
            ),
        );
    }
    e
}

/// "`a`", "`a` or `b`", "`a`, `b` or `c`".
fn join_or(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} or {last}", init.join(", ")),
    }
}

/// One name offered, with the line that uses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub name: String,
    pub origin: Origin,
    /// The command with the name changed; none when it cannot be placed or the
    /// command is too long to run again from here.
    pub line: Option<String>,
}

/// What the card under an error shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub missing: Missing,
    pub suggestions: Vec<Suggestion>,
    /// The data frames the line names, with their columns.
    pub frames: Vec<Frame>,
    pub explanation: Explanation,
}

impl Offer {
    /// "Did you mean `wt`?", or none when no name is close.
    pub fn question(&self) -> Option<String> {
        if self.suggestions.is_empty() {
            return None;
        }
        let names: Vec<String> = self
            .suggestions
            .iter()
            .map(|s| format!("`{}`", s.name))
            .collect();
        Some(format!("Did you mean {}?", join_or(&names)))
    }
}

/// The offer for a command that failed with `missing`: close names, each with
/// the corrected command, and the plain-words reading.
pub fn offer(code: &str, missing: &Missing, pools: &Pools) -> Offer {
    let near = suggest(missing, pools);
    let short = code.lines().count() <= MAX_CODE_LINES;
    let suggestions = near
        .iter()
        .map(|c| Suggestion {
            name: c.name.clone(),
            origin: c.origin.clone(),
            line: missing
                .name
                .as_deref()
                .filter(|_| short)
                .and_then(|from| rewrite(code, missing.kind, from, &c.name))
                .map(|(line, _)| line),
        })
        .collect();
    Offer {
        missing: missing.clone(),
        suggestions,
        frames: pools.frames.clone(),
        explanation: explain(missing, &near),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn missing(kind: Kind, name: &str) -> Missing {
        Missing {
            kind,
            name: Some(name.to_string()),
        }
    }

    fn pools() -> Pools {
        Pools {
            frames: vec![Frame {
                name: "mtcars".into(),
                columns: "mpg cyl disp hp drat wt qsec vs am gear carb"
                    .split(' ')
                    .map(str::to_string)
                    .collect(),
            }],
            objects: vec!["mtcars".into(), "iris".into(), "fit".into(), "Wt".into()],
            functions: vec!["lm".into(), "glm".into(), "mean".into(), "median".into()],
        }
    }

    #[test]
    fn reads_the_errors_about_a_missing_name() {
        assert_eq!(
            read_error("object 'wtt' not found"),
            Some(missing(Kind::Object, "wtt"))
        );
        assert_eq!(
            read_error("object \u{2018}wtt\u{2019} not found"),
            Some(missing(Kind::Object, "wtt"))
        );
        assert_eq!(
            read_error("could not find function \"lmm\""),
            Some(missing(Kind::Function, "lmm"))
        );
        assert_eq!(
            read_error(
                "Can't select columns that don't exist.\n\u{2716} Column `wtt` doesn't exist."
            ),
            Some(missing(Kind::Object, "wtt"))
        );
        assert_eq!(
            read_error("undefined columns selected"),
            Some(Missing {
                kind: Kind::Columns,
                name: None
            })
        );
        assert_eq!(read_error("non-numeric argument to binary operator"), None);
        assert_eq!(read_error(""), None);
        // an empty or huge name is no name, but the error is still read
        assert_eq!(
            read_error("object '' not found"),
            Some(Missing {
                kind: Kind::Object,
                name: None
            })
        );
        let huge = format!("object '{}' not found", "x".repeat(500));
        assert_eq!(read_error(&huge).and_then(|m| m.name), None);
    }

    #[test]
    fn the_nearest_column_wins_over_objects() {
        let found = suggest(&missing(Kind::Object, "wtt"), &pools());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].name, "wt");
        assert_eq!(found[0].origin, Origin::Column("mtcars".into()));
    }

    #[test]
    fn a_session_object_is_offered_when_no_column_is_close() {
        let found = suggest(&missing(Kind::Object, "mtcarz"), &pools());
        assert_eq!(
            found.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["mtcars"]
        );
        assert_eq!(found[0].origin, Origin::Object);
    }

    #[test]
    fn upper_and_lower_case_alone_is_the_closest() {
        let found = suggest(&missing(Kind::Object, "WT"), &pools());
        assert_eq!(found.first().map(|c| c.name.as_str()), Some("wt"));
        // a swap of neighbors is one slip
        let found = suggest(&missing(Kind::Object, "cly"), &pools());
        assert_eq!(found.first().map(|c| c.name.as_str()), Some("cyl"));
    }

    #[test]
    fn ties_list_the_top_few_and_far_names_give_nothing() {
        let tied = Pools {
            frames: vec![Frame {
                name: "d".into(),
                columns: vec![
                    "score1".into(),
                    "score2".into(),
                    "score3".into(),
                    "score4".into(),
                ],
            }],
            ..Pools::default()
        };
        let found = suggest(&missing(Kind::Object, "score"), &tied);
        assert_eq!(found.len(), 3);
        assert!(suggest(&missing(Kind::Object, "zzzzzz"), &pools()).is_empty());
        // one- and two-letter names are never guessed at
        assert!(suggest(&missing(Kind::Object, "xx"), &pools()).is_empty());
    }

    #[test]
    fn a_function_is_matched_among_functions_only() {
        let found = suggest(&missing(Kind::Function, "lmm"), &pools());
        assert_eq!(found.first().map(|c| c.name.as_str()), Some("lm"));
        let found = suggest(&missing(Kind::Function, "mena"), &pools());
        assert_eq!(found.first().map(|c| c.name.as_str()), Some("mean"));
        // columns and objects are not functions
        assert!(suggest(&missing(Kind::Function, "mtcarz"), &pools()).is_empty());
    }

    #[test]
    fn odd_names_do_not_fail() {
        let pools = Pools {
            frames: vec![Frame {
                name: "d".into(),
                columns: vec![
                    "größe".into(),
                    "".into(),
                    "a\u{0}b".into(),
                    "x".repeat(5000),
                ],
            }],
            objects: vec![],
            functions: vec![],
        };
        let found = suggest(&missing(Kind::Object, "grösse"), &pools);
        assert_eq!(found.first().map(|c| c.name.as_str()), Some("größe"));
        assert!(suggest(&missing(Kind::Object, ""), &pools).is_empty());
        assert!(suggest(
            &Missing {
                kind: Kind::Object,
                name: None
            },
            &pools
        )
        .is_empty());
        assert!(suggest(&missing(Kind::Object, &"y".repeat(500)), &pools).is_empty());
    }

    fn fix(code: &str, kind: Kind, from: &str, to: &str) -> Option<String> {
        rewrite(code, kind, from, to).map(|(s, _)| s)
    }

    #[test]
    fn rewrites_a_whole_name_in_a_formula() {
        assert_eq!(
            fix("lm(mpg ~ wtt, data = mtcars)", Kind::Object, "wtt", "wt").as_deref(),
            Some("lm(mpg ~ wt, data = mtcars)")
        );
        // every use of the slip, not a longer name that contains it
        assert_eq!(
            fix(
                "lm(mpg ~ wtt + wtt:hp + wttx, mtcars)",
                Kind::Object,
                "wtt",
                "wt"
            )
            .as_deref(),
            Some("lm(mpg ~ wt + wt:hp + wttx, mtcars)")
        );
        assert_eq!(
            rewrite("lm(mpg ~ wtt + wtt:hp, mtcars)", Kind::Object, "wtt", "wt").map(|r| r.1),
            Some(2)
        );
    }

    #[test]
    fn leaves_strings_comments_and_longer_names_alone() {
        assert_eq!(
            fix("x <- \"wtt\"; y <- 'wtt'", Kind::Object, "wtt", "wt"),
            None
        );
        assert_eq!(
            fix("plot(wtt) # wtt is the weight", Kind::Object, "wtt", "wt").as_deref(),
            Some("plot(wt) # wtt is the weight")
        );
        assert_eq!(
            fix("plot(wtt2, wtt_x, .wtt)", Kind::Object, "wtt", "wt"),
            None
        );
        assert_eq!(
            fix("cat(\"a \\\" wtt\"); plot(wtt)", Kind::Object, "wtt", "wt").as_deref(),
            Some("cat(\"a \\\" wtt\"); plot(wt)")
        );
        assert_eq!(
            fix("cat(r\"(wtt)\"); plot(wtt)", Kind::Object, "wtt", "wt").as_deref(),
            Some("cat(r\"(wtt)\"); plot(wt)")
        );
    }

    #[test]
    fn dollar_arguments_and_assignment_targets_are_not_looked_up_names() {
        // df$wtt is a column read, not a lookup of wtt
        assert_eq!(fix("mtcars$wtt", Kind::Object, "wtt", "wt"), None);
        assert_eq!(fix("mtcars@wtt", Kind::Object, "wtt", "wt"), None);
        assert_eq!(fix("pkg::wtt", Kind::Object, "wtt", "wt"), None);
        // an argument's name, and the name being assigned
        assert_eq!(fix("f(wtt = 3)", Kind::Object, "wtt", "wt"), None);
        assert_eq!(
            fix("wtt <- wtt * 2", Kind::Object, "wtt", "wt").as_deref(),
            Some("wtt <- wt * 2")
        );
        assert_eq!(
            fix("wtt * 2 -> wtt", Kind::Object, "wtt", "wt").as_deref(),
            Some("wt * 2 -> wtt")
        );
        // used as a value after $ of something else it is still looked up
        assert_eq!(
            fix("mean(mtcars$mpg + wtt)", Kind::Object, "wtt", "wt").as_deref(),
            Some("mean(mtcars$mpg + wt)")
        );
    }

    #[test]
    fn pipes_and_dplyr_verbs_are_rewritten() {
        assert_eq!(
            fix(
                "mtcars |> subset(wtt > 3) |> head()",
                Kind::Object,
                "wtt",
                "wt"
            )
            .as_deref(),
            Some("mtcars |> subset(wt > 3) |> head()")
        );
        assert_eq!(
            fix("mtcars %>% filter(wtt > 3)", Kind::Object, "wtt", "wt").as_deref(),
            Some("mtcars %>% filter(wt > 3)")
        );
        assert_eq!(
            fix("a %in% wtt", Kind::Object, "wtt", "wt").as_deref(),
            Some("a %in% wt")
        );
    }

    #[test]
    fn backticks_are_kept_and_added_when_needed() {
        assert_eq!(
            fix("lm(y ~ `wtt`)", Kind::Object, "wtt", "wt").as_deref(),
            Some("lm(y ~ `wt`)")
        );
        assert_eq!(
            fix("lm(y ~ wtt)", Kind::Object, "wtt", "weight (lb)").as_deref(),
            Some("lm(y ~ `weight (lb)`)")
        );
        assert_eq!(
            fix("lm(y ~ `my wtt`)", Kind::Object, "my wtt", "my wt").as_deref(),
            Some("lm(y ~ `my wt`)")
        );
        // a name with a backtick cannot be written back
        assert_eq!(fix("lm(y ~ wtt)", Kind::Object, "wtt", "a`b"), None);
        // reserved words need backticks too
        assert_eq!(
            fix("f(wtt)", Kind::Object, "wtt", "if").as_deref(),
            Some("f(`if`)")
        );
    }

    #[test]
    fn a_function_is_replaced_only_where_it_is_called() {
        assert_eq!(
            fix(
                "lmm(mpg ~ wt, mtcars) |> summary()",
                Kind::Function,
                "lmm",
                "lm"
            )
            .as_deref(),
            Some("lm(mpg ~ wt, mtcars) |> summary()")
        );
        assert_eq!(
            fix(
                "mtcars |> lmm(mpg ~ wt, data = _)",
                Kind::Function,
                "lmm",
                "lm"
            )
            .as_deref(),
            Some("mtcars |> lm(mpg ~ wt, data = _)")
        );
        assert_eq!(fix("x <- lmm", Kind::Function, "lmm", "lm"), None);
        assert_eq!(fix("stats::lmm(y ~ x)", Kind::Function, "lmm", "lm"), None);
        assert_eq!(fix("# lmm(y ~ x)", Kind::Function, "lmm", "lm"), None);
    }

    #[test]
    fn non_ascii_text_keeps_its_place() {
        assert_eq!(
            fix("# größe\nplot(grösse) # ü", Kind::Object, "grösse", "größe").as_deref(),
            Some("# größe\nplot(größe) # ü")
        );
        assert_eq!(fix("", Kind::Object, "a", "b"), None);
        assert_eq!(fix("plot(a", Kind::Object, "a", ""), None);
        assert_eq!(fix("plot('a", Kind::Object, "a", "b"), None);
        assert_eq!(fix("`a", Kind::Object, "a", "b").as_deref(), Some("`b`"));
        assert_eq!(
            fix(&"a ".repeat(MAX_CODE_BYTES), Kind::Object, "a", "b"),
            None
        );
    }

    #[test]
    fn the_names_of_a_line_leave_out_strings_and_numbers() {
        assert_eq!(
            identifiers("lm(mpg ~ wtt, data = mtcars) # note\nx <- \"str\" + 1e5 + `my var`"),
            ["lm", "mpg", "wtt", "data", "mtcars", "x", "my var"]
        );
        assert!(identifiers(&"a ".repeat(MAX_CODE_BYTES)).is_empty());
    }

    #[test]
    fn the_lookup_code_is_built_from_quoted_names() {
        let code = lookup_code("lm(mpg ~ wtt, \"x\\\"y\")", Kind::Object);
        assert!(code.contains("c(\"lm\", \"mpg\", \"wtt\")"), "{code}");
        assert!(code.contains("if (FALSE) nm[isf]"), "{code}");
        let functions = lookup_code("lmm(1)", Kind::Function);
        assert!(functions.contains("if (TRUE) nm[isf]"), "{functions}");
        let columns = lookup_code("d[, 'a']", Kind::Columns);
        assert!(columns.contains("if (FALSE) search()"), "{columns}");
    }

    #[test]
    fn reads_the_lookup_output_and_caps_it() {
        let text = "F\tmtcars\tmpg\tcyl\n\
                    O\tfit\nO\tfit\nO\t\nM\tlm\nbad line\nF\t\nF\td\n";
        let p = parse_pools(text);
        assert_eq!(p.frames.len(), 2);
        assert_eq!(p.frames[0].columns, ["mpg", "cyl"]);
        assert_eq!(p.objects, ["fit"]);
        assert_eq!(p.functions, ["lm"]);
        let many = "O\tx\n".repeat(MAX_POOL + 10);
        assert!(parse_pools(&many).objects.len() <= MAX_POOL);
        let wide = format!("F\td\t{}\n", vec!["c"; MAX_COLUMNS + 50].join("\t"));
        assert_eq!(parse_pools(&wide).frames[0].columns.len(), MAX_COLUMNS);
    }

    #[test]
    fn the_offer_carries_the_corrected_line() {
        let m = missing(Kind::Object, "wtt");
        let o = offer("lm(mpg ~ wtt, data = mtcars)", &m, &pools());
        assert_eq!(o.question().as_deref(), Some("Did you mean `wt`?"));
        assert_eq!(
            o.suggestions[0].line.as_deref(),
            Some("lm(mpg ~ wt, data = mtcars)")
        );
        assert_eq!(o.frames.len(), 1);
        // a long command is not offered to run again
        let long = format!("{}lm(mpg ~ wtt)", "x <- 1\n".repeat(MAX_CODE_LINES));
        let o = offer(&long, &m, &pools());
        assert_eq!(o.suggestions[0].line, None);
        // no close name: the reading only
        let far = offer("plot(qqqqqq)", &missing(Kind::Object, "qqqqqq"), &pools());
        assert!(far.suggestions.is_empty());
        assert_eq!(far.question(), None);
        // a name found that the line does not use as a lookup has no line
        let o = offer("mtcars$wtt", &m, &pools());
        assert_eq!(o.suggestions[0].line, None);
    }

    #[test]
    fn several_names_are_asked_about_together() {
        let tied = Pools {
            frames: vec![Frame {
                name: "d".into(),
                columns: vec!["score1".into(), "score2".into()],
            }],
            ..Pools::default()
        };
        let o = offer("mean(score)", &missing(Kind::Object, "score"), &tied);
        assert_eq!(
            o.question().as_deref(),
            Some("Did you mean `score1` or `score2`?")
        );
        assert_eq!(o.suggestions[1].line.as_deref(), Some("mean(score2)"));
    }

    #[test]
    fn the_plain_words_for_each_error() {
        let near = [Candidate {
            name: "wt".into(),
            origin: Origin::Object,
        }];
        let object = explain(&missing(Kind::Object, "wtt"), &near).text();
        assert_eq!(
            object,
            "What R said: R looked for an object named `wtt` and did not find one.\n\
             Usual cause: The usual cause is a spelling slip. R is exact about spelling and about \
             upper and lower case, so Wt and wt are different names. The other common cause is a \
             name that has not been created in this session, such as a data frame that has not \
             been opened or a line that has not been run.\n\
             What to check:\n\
             - A name spelled almost the same exists: `wt`.\n\
             - Compare the name with the Variables list, which shows each column's exact \
             spelling.\n\
             - Open the Objects list to see what exists in this session.\n\
             - If the name is a data set from a package, load the package first with library().\n"
        );
        let function = explain(&missing(Kind::Function, "lmm"), &[]).text();
        assert_eq!(
            function,
            "What R said: R looked for a function named `lmm` and did not find one.\n\
             Usual cause: The usual cause is a spelling slip in the function's name. The other \
             common cause is a function that lives in a package that is not loaded yet.\n\
             What to check:\n\
             - Check the spelling, including upper and lower case.\n\
             - If the function comes from a package, load it with library(package) first, or \
             write package::function.\n\
             - The Packages window shows which packages are installed.\n"
        );
        let columns = explain(
            &Missing {
                kind: Kind::Columns,
                name: None,
            },
            &[],
        )
        .text();
        assert_eq!(
            columns,
            "What R said: You asked for a column that the data frame does not have.\n\
             Usual cause: The usual cause is a spelling slip in the column's name, or upper and \
             lower case that does not match. Another is working with a different data frame \
             than you meant.\n\
             What to check:\n\
             - Compare the names you typed with the Variables list.\n\
             - Check which data frame the line uses.\n"
        );
        assert!(explain(
            &Missing {
                kind: Kind::Object,
                name: None
            },
            &[]
        )
        .what
        .starts_with("R looked for an object and"));
    }

    #[test]
    fn distances_count_a_swap_as_one() {
        let d = |a: &str, b: &str, l| distance(&lower(a), &lower(b), l);
        assert_eq!(d("wtt", "wt", 3), Some(1));
        assert_eq!(d("cyl", "cly", 3), Some(1));
        assert_eq!(d("abc", "abc", 0), Some(0));
        assert_eq!(d("ABC", "abc", 0), Some(0));
        assert_eq!(d("abc", "xyz", 2), None);
        assert_eq!(d("", "ab", 2), Some(2));
        assert_eq!(d("", "", 0), Some(0));
        assert_eq!(d("kitten", "sitting", 3), Some(3));
    }
}
