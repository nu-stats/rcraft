//! P8.7r batch 2: Stata mode's printed tables read back into parts, so
//! Results draws them as cards in the same look as R's. Stata's layout is
//! regular: a title line, figures on the right (`Number of obs   =   60`), a
//! table whose header and rows have a `|` after the row names and a rule
//! (`-----+-----`) under the header, and lines under it. Only the layout is
//! read: every cell is the text that was printed, cut out where its column
//! is. Anything that does not read cleanly gives `None`, and Results shows
//! the printout as it was.

/// Most lines read; a longer printout stays a printout.
const MAX_LINES: usize = 2000;
/// Most columns in a table.
const MAX_COLUMNS: usize = 50;

/// A table: its corner (the row variable), column titles and rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grid {
    /// The words left of `|` on the header line.
    pub corner: String,
    /// Words over the header (a two-way table's column variable).
    pub over: String,
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub cells: Vec<String>,
    /// A rule was printed above this row (a total, a difference).
    pub rule_above: bool,
}

/// One part of a printout, in the order printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// A line of words.
    Line(String),
    /// A table.
    Grid(Grid),
}

/// A printout read into its parts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub parts: Vec<Part>,
    /// `name = value` figures, in the order printed.
    pub figures: Vec<(String, String)>,
}

impl Layout {
    pub fn grids(&self) -> impl Iterator<Item = &Grid> {
        self.parts.iter().filter_map(|p| match p {
            Part::Grid(g) => Some(g),
            Part::Line(_) => None,
        })
    }
}

/// Whether `text` reads as a number Stata printed (`.5`, `-1.2e+03`, `.`).
fn is_number(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty()
        && t.len() <= 32
        && t.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        && (t == "." || t.chars().any(|c| c.is_ascii_digit()))
}

/// Byte offset of the start of the last run of two or more spaces before
/// `end`, and where the text after it starts.
fn last_gap(line: &str, end: usize) -> Option<(usize, usize)> {
    let head = line.get(..end)?;
    let trimmed = head.trim_end();
    let bytes = trimmed.as_bytes();
    let mut i = bytes.len();
    while i >= 2 {
        if bytes.get(i - 1) == Some(&b' ') && bytes.get(i - 2) == Some(&b' ') {
            let mut start = i - 2;
            while start > 0 && bytes.get(start - 1) == Some(&b' ') {
                start -= 1;
            }
            return Some((start, i));
        }
        i -= 1;
    }
    None
}

/// The last `name = number` figure on `line`, what is left of the line, and
/// whether the line must stay as printed (it holds a one-sided p, which is
/// read with its alternative above it, so the whole line stays a note). A
/// figure that shares its line with other words starts far enough right to
/// be one of Stata's figures; a name with a colon (`H0: diff`) is not one.
fn take_figure(line: &str) -> Option<(String, String, String, bool)> {
    let eq = line.rfind('=')?;
    let value = line.get(eq + 1..)?.trim();
    if !is_number(value) || value.contains(' ') {
        return None;
    }
    let before = line.get(..eq)?.trim_end();
    if before.is_empty() {
        return None;
    }
    let (rest, name) = match last_gap(before, before.len()) {
        Some((gap, after)) => (before.get(..gap)?.to_string(), before.get(after..)?.trim()),
        None => (String::new(), before.trim()),
    };
    if name.is_empty()
        || name.len() > 40
        || name.contains([':', '='])
        || has_bar(name)
        || !name.chars().next().is_some_and(char::is_alphabetic)
    {
        return None;
    }
    let one_sided = ["Pr(T < t)", "Pr(T > t)", "Pr(Z < z)", "Pr(Z > z)"];
    let keep = one_sided.contains(&name);
    // beside other words, a figure starts well right of the row names
    let at = before.len().saturating_sub(name.len());
    if !rest.trim().is_empty() && at < 24 {
        return None;
    }
    Some((rest, name.to_string(), value.to_string(), keep))
}

/// A rule under a header: dashes, then `+` and more dashes (or `+`).
fn is_rule(line: &str) -> bool {
    let t = line.trim_end();
    let Some(plus) = t.find('+') else {
        return false;
    };
    plus > 0
        && t.get(..plus).is_some_and(|d| d.chars().all(|c| c == '-'))
        && t.chars().all(|c| c == '-' || c == '+')
}

/// A line of dashes only.
fn is_dashes(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 3 && t.chars().all(|c| c == '-')
}

/// Where `|` stands between columns: a space (or the line's end) on both
/// sides, unlike the bars inside `P>|t|` or `Pr(|T| > |t|)`.
fn bars(line: &str) -> Vec<usize> {
    let b = line.as_bytes();
    (0..b.len())
        .filter(|&i| {
            b.get(i) == Some(&b'|')
                && (i == 0 || b.get(i - 1) == Some(&b' '))
                && b.get(i + 1).map_or(true, |c| *c == b' ')
        })
        .collect()
}

/// Whether a line has a `|` between columns.
fn has_bar(line: &str) -> bool {
    !bars(line).is_empty()
}

/// The row name and the cells' text of a line with `|`: the words left of
/// the first `|`, and the rest with any later column `|` made a space.
fn split_bar(line: &str) -> Option<(String, String)> {
    let all = bars(line);
    let bar = *all.first()?;
    let name = line.get(..bar)?.trim().to_string();
    let mut body: Vec<u8> = line.get(bar + 1..)?.as_bytes().to_vec();
    for at in all.iter().skip(1) {
        if let Some(c) = body.get_mut(at - bar - 1) {
            *c = b' ';
        }
    }
    Some((name, String::from_utf8(body).ok()?))
}

/// The spans of columns: runs of positions where some row has a character.
fn column_spans(bodies: &[Vec<char>]) -> Vec<(usize, usize)> {
    let width = bodies.iter().map(Vec::len).max().unwrap_or(0);
    let mut spans = Vec::new();
    let mut start = None;
    for x in 0..=width {
        let used = bodies
            .iter()
            .any(|b| b.get(x).is_some_and(|c| !c.is_whitespace()));
        match (used, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                spans.push((s, x));
                start = None;
            }
            _ => {}
        }
    }
    spans
}

/// The words of a header body: runs separated by two or more spaces.
fn header_words(body: &[char]) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut x = 0;
    while x < body.len() {
        if body.get(x).is_some_and(|c| c.is_whitespace()) {
            x += 1;
            continue;
        }
        let start = x;
        let mut end = x;
        while end < body.len() {
            let here = body.get(end).is_some_and(|c| c.is_whitespace());
            let next = body.get(end + 1).map_or(true, |c| c.is_whitespace());
            if here && next {
                break;
            }
            end += 1;
        }
        let text: String = body.get(start..end).unwrap_or(&[]).iter().collect();
        out.push((start, end, text.trim().to_string()));
        x = end;
    }
    out
}

fn cut(body: &[char], (s, e): (usize, usize)) -> String {
    let e = e.min(body.len());
    if s >= e {
        return String::new();
    }
    body.get(s..e)
        .map(|c| c.iter().collect::<String>())
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Reads one table from `header` lines (the last is the column header) and
/// its row lines (with rules among them). `None` when it does not line up.
fn read_grid(header: &[String], rows: &[(String, bool)]) -> Option<Grid> {
    let (corner, head) = split_bar(header.last()?)?;
    let mut data: Vec<(String, Vec<char>, bool)> = Vec::new();
    for (line, rule) in rows {
        let (name, body) = split_bar(line)?;
        data.push((name, body.chars().collect(), *rule));
    }
    if data.is_empty() {
        return None;
    }
    let bodies: Vec<Vec<char>> = data.iter().map(|(_, b, _)| b.clone()).collect();
    let spans = column_spans(&bodies);
    if spans.is_empty() || spans.len() > MAX_COLUMNS {
        return None;
    }
    let head: Vec<char> = head.chars().collect();
    let mut titles = vec![String::new(); spans.len()];
    // a title over two columns: Stata's confidence interval
    let mut joined: Vec<usize> = Vec::new();
    for (s, e, word) in header_words(&head) {
        let over: Vec<usize> = spans
            .iter()
            .enumerate()
            .filter(|(_, (a, b))| s < *b && *a < e)
            .map(|(j, _)| j)
            .collect();
        let j = match over.as_slice() {
            [] => {
                // right-aligned over a narrower column: the nearest end
                spans
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (_, b))| b.abs_diff(e))
                    .map(|(j, _)| j)?
            }
            [j] => *j,
            [first, second] if word.contains("interval") => {
                joined.push(*first);
                let _ = second;
                *first
            }
            many => {
                // most overlap wins
                *many.iter().max_by_key(|j| {
                    spans
                        .get(**j)
                        .map_or(0, |(a, b)| (*b).min(e).saturating_sub((*a).max(s)))
                })?
            }
        };
        let title = titles.get_mut(j)?;
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(&word);
    }
    let over = header
        .iter()
        .take(header.len().saturating_sub(1))
        .filter_map(|l| split_bar(l).map(|(_, b)| b.trim().to_string()))
        .filter(|b| !b.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    // a joined interval: its two columns read as one "low to high"
    let mut columns = Vec::new();
    let mut keep: Vec<(Vec<usize>, String)> = Vec::new();
    let mut j = 0;
    while j < spans.len() {
        if joined.contains(&j) && j + 1 < spans.len() {
            keep.push((vec![j, j + 1], titles.get(j).cloned().unwrap_or_default()));
            j += 2;
        } else {
            keep.push((vec![j], titles.get(j).cloned().unwrap_or_default()));
            j += 1;
        }
    }
    for (_, title) in &keep {
        columns.push(title.clone());
    }
    let mut out_rows = Vec::new();
    for (name, body, rule) in &data {
        let cells: Vec<String> = keep
            .iter()
            .map(|(js, _)| {
                let parts: Vec<String> = js
                    .iter()
                    .filter_map(|j| spans.get(*j).map(|sp| cut(body, *sp)))
                    .collect();
                match parts.as_slice() {
                    [lo, hi] if !lo.is_empty() && !hi.is_empty() => format!("{lo} to {hi}"),
                    [lo, hi] => format!("{lo}{hi}"),
                    _ => parts.concat(),
                }
            })
            .collect();
        if name.is_empty() && cells.iter().all(String::is_empty) {
            continue;
        }
        out_rows.push(Row {
            name: name.clone(),
            cells,
            rule_above: *rule,
        });
    }
    Some(Grid {
        corner,
        over,
        columns,
        rows: out_rows,
    })
}

/// Reads a printout. `None` when it has no table that reads cleanly.
pub fn read(text: &str) -> Option<Layout> {
    let raw: Vec<&str> = text.lines().collect();
    if raw.len() > MAX_LINES {
        return None;
    }
    let mut figures = Vec::new();
    let mut lines: Vec<String> = Vec::with_capacity(raw.len());
    for line in &raw {
        let printed = line.trim_end().to_string();
        let mut line = printed.clone();
        let mut found = Vec::new();
        let mut stays = false;
        while let Some((rest, name, value, keep)) = take_figure(&line) {
            stays |= keep;
            if !keep {
                found.push((name, value));
            }
            line = rest.trim_end().to_string();
        }
        found.reverse();
        figures.extend(found);
        lines.push(if stays { printed } else { line });
    }
    let mut parts = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines.get(i).cloned().unwrap_or_default();
        let next_is_rule = lines.get(i + 1).is_some_and(|l| is_rule(l));
        if has_bar(&line) && next_is_rule {
            // header lines: this one and any with `|` just above it, which
            // were taken as lines already
            let mut header = vec![line.clone()];
            while let Some(Part::Line(prev)) = parts.last() {
                if has_bar(prev) {
                    header.insert(0, prev.clone());
                    parts.pop();
                } else {
                    break;
                }
            }
            let mut rows = Vec::new();
            let mut rule = false;
            let mut k = i + 2;
            while let Some(l) = lines.get(k) {
                if is_rule(l) {
                    rule = true;
                } else if has_bar(l) {
                    rows.push((l.clone(), rule));
                    rule = false;
                } else {
                    break;
                }
                k += 1;
            }
            let grid = read_grid(&header, &rows)?;
            parts.push(Part::Grid(grid));
            i = k;
            continue;
        }
        if !line.trim().is_empty() && !is_dashes(&line) {
            parts.push(Part::Line(line.trim_end().to_string()));
        }
        i += 1;
    }
    if !parts.iter().any(|p| matches!(p, Part::Grid(_))) {
        return None;
    }
    // a line with `|` left over is a table that did not read
    if parts
        .iter()
        .any(|p| matches!(p, Part::Line(l) if has_bar(l)))
    {
        return None;
    }
    Some(Layout { parts, figures })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGRESS: &str = "
      Source |       SS           df       MS      Number of obs   =        60
-------------+----------------------------------   F(2, 57)        =     90.85
       Model |  212.401391         2  106.200695   Prob > F        =    0.0000
    Residual |  66.6323798        57  1.16898912   R-squared       =    0.7612
-------------+----------------------------------   Adj R-squared   =    0.7528
       Total |  279.033771        59  4.72938595   Root MSE        =    1.0812

------------------------------------------------------------------------------
           y | Coefficient  Std. err.      t    P>|t|     [95% conf. interval]
-------------+----------------------------------------------------------------
           x |   1.890566   .1522152    12.42   0.000      1.58576    2.195371
           g |     .83764   .2836558     2.95   0.005     .2696291    1.405651
       _cons |   1.115055   .2005242     5.56   0.000     .7135118    1.516597
------------------------------------------------------------------------------
";

    #[test]
    fn regress_reads_into_figures_and_two_tables() {
        let l = read(REGRESS);
        assert!(l.is_some());
        let Some(l) = l else { return };
        let names: Vec<&str> = l.figures.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "Number of obs",
                "F(2, 57)",
                "Prob > F",
                "R-squared",
                "Adj R-squared",
                "Root MSE"
            ]
        );
        assert_eq!(l.figures.get(3).map(|f| f.1.as_str()), Some("0.7612"));
        let grids: Vec<&Grid> = l.grids().collect();
        assert_eq!(grids.len(), 2);
        let anova = grids[0];
        assert_eq!(anova.corner, "Source");
        assert_eq!(anova.columns, ["SS", "df", "MS"]);
        assert_eq!(anova.rows.len(), 3);
        assert!(anova.rows[2].rule_above, "Total is under a rule");
        let coef = grids[1];
        assert_eq!(coef.corner, "y");
        assert_eq!(
            coef.columns,
            [
                "Coefficient",
                "Std. err.",
                "t",
                "P>|t|",
                "[95% conf. interval]"
            ]
        );
        assert_eq!(coef.rows[0].name, "x");
        assert_eq!(
            coef.rows[0].cells,
            [
                "1.890566",
                ".1522152",
                "12.42",
                "0.000",
                "1.58576 to 2.195371"
            ]
        );
        assert_eq!(coef.rows[2].name, "_cons");
    }

    const TTEST: &str = "
Two-sample t test with equal variances
------------------------------------------------------------------------------
   Group |     Obs        Mean    Std. err.   Std. dev.   [95% conf. interval]
---------+--------------------------------------------------------------------
       0 |      30    .6770459    .3876695    2.123353   -.1158273    1.469919
       1 |      30    2.139171    .3654888    2.001864    1.391662    2.886679
---------+--------------------------------------------------------------------
Combined |      60    1.408108    .2807545    2.174715    .8463198    1.969897
---------+--------------------------------------------------------------------
    diff |           -1.462125    .5327942               -2.528628   -.3956213
------------------------------------------------------------------------------
    diff = mean(0) - mean(1)                                      t =  -2.7443
H0: diff = 0                                     Degrees of freedom =       58

    Ha: diff < 0                 Ha: diff != 0                 Ha: diff > 0
 Pr(T < t) = 0.0040         Pr(|T| > |t|) = 0.0081          Pr(T > t) = 0.9960
";

    #[test]
    fn a_t_test_reads_with_its_title_lines_and_figures() {
        let Some(l) = read(TTEST) else {
            panic!("did not read");
        };
        assert_eq!(
            l.parts.first(),
            Some(&Part::Line("Two-sample t test with equal variances".into()))
        );
        let names: Vec<&str> = l.figures.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["t", "Degrees of freedom", "Pr(|T| > |t|)"]);
        let g = l.grids().next().cloned().unwrap_or_default();
        assert_eq!(
            g.columns,
            [
                "Obs",
                "Mean",
                "Std. err.",
                "Std. dev.",
                "[95% conf. interval]"
            ]
        );
        assert_eq!(g.rows.len(), 4);
        assert_eq!(g.rows[3].name, "diff");
        assert_eq!(
            g.rows[3].cells,
            ["", "-1.462125", ".5327942", "", "-2.528628 to -.3956213"]
        );
        assert!(g.rows[2].rule_above && g.rows[3].rule_above && !g.rows[1].rule_above);
        let lines: Vec<&String> = l
            .parts
            .iter()
            .filter_map(|p| match p {
                Part::Line(t) => Some(t),
                Part::Grid(_) => None,
            })
            .collect();
        assert!(lines.iter().any(|t| t.contains("H0: diff = 0")));
        assert!(lines.iter().any(|t| t.contains("Pr(T < t) = 0.0040")));
    }

    #[test]
    fn summarize_tabulate_and_correlate_read() {
        let s = "
    Variable |        Obs        Mean    Std. dev.       Min        Max
-------------+---------------------------------------------------------
           y |         60    1.408108    2.174715  -2.946225   6.415346
           x |         60   -.0665231    .9396224  -1.961305   2.076229
";
        let g = read(s).and_then(|l| l.grids().next().cloned());
        assert_eq!(
            g.as_ref().map(|g| g.columns.clone()),
            Some(vec![
                "Obs".into(),
                "Mean".into(),
                "Std. dev.".into(),
                "Min".into(),
                "Max".into()
            ])
        );
        let t = "
          g |      Freq.     Percent        Cum.
------------+-----------------------------------
          0 |         30       50.00       50.00
          1 |         30       50.00      100.00
------------+-----------------------------------
      Total |         60      100.00
";
        let g = read(t)
            .and_then(|l| l.grids().next().cloned())
            .unwrap_or_default();
        assert_eq!(g.columns, ["Freq.", "Percent", "Cum."]);
        assert_eq!(g.rows[2].cells, ["60", "100.00", ""]);
        assert!(g.rows[2].rule_above);
        let c = "(obs=60)

             |        y        x        g
-------------+---------------------------
           y |   1.0000
           x |   0.8513   1.0000
           g |   0.3390   0.1773   1.0000
";
        let l = read(c).unwrap_or_default();
        assert_eq!(l.parts.first(), Some(&Part::Line("(obs=60)".into())));
        let g = l.grids().next().cloned().unwrap_or_default();
        assert_eq!(g.columns, ["y", "x", "g"]);
        assert_eq!(g.rows[0].cells, ["1.0000", "", ""]);
    }

    #[test]
    fn a_two_way_table_keeps_its_column_variable() {
        let t = "
           |         gear
       cyl |         3          4          5 |     Total
-----------+---------------------------------+----------
         4 |         1          8          2 |        11
         6 |         2          4          1 |         7
         8 |        12          0          2 |        14
-----------+---------------------------------+----------
     Total |        15         12          5 |        32
";
        let g = read(t)
            .and_then(|l| l.grids().next().cloned())
            .unwrap_or_default();
        assert_eq!(g.corner, "cyl");
        assert_eq!(g.over, "gear");
        assert_eq!(g.columns, ["3", "4", "5", "Total"]);
        assert_eq!(g.rows[3].name, "Total");
        assert!(g.rows[3].rule_above);
    }

    #[test]
    fn what_is_not_a_table_stays_a_printout() {
        assert_eq!(read("4\n"), None);
        assert_eq!(read(""), None);
        let list = "
     +---+
     | x |
     |---|
  1. | 1 |
  2. | 2 |
     +---+
";
        assert_eq!(read(list), None, "a list stays as printed");
        assert_eq!(read("a | b\nno rule\n"), None);
    }
}
