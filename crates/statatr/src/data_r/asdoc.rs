//! `asdoc` and `asdocx` (P2C.17, `plan/asdocx-parity.md`): a line adds to
//! a document and writes it to a file, Word (`.docx`, the default
//! `myfile.docx`), Rich Text (`.doc`, `.rtf`), Excel, HTML, LaTeX or
//! Markdown by the file's extension. The same feature as StatCraft's
//! built-in asdoc, and the same files byte for byte: the document and its
//! writers are a port of StatCraft's (statcraft@17188c5), in the R helper
//! `asdoc/asdoc.R`, and the line is read here by StatCraft's rules
//! (`crates/engine/src/commands/asdoc/mod.rs` and `text.rs`). Behavior
//! notes: `plan/stata/asdoc.md`.
//!
//! Built so far (P2C.17a): text paragraphs, `text()` with `\b`, `\i`,
//! `\par`, `\line`, `\cr`, `\tab`, `\super` and `\sub`; `fs()`, `font()`
//! (asdoc's: the document's font; asdocx's: the paragraph's), `btp`,
//! `save()` (`.docx` added to a name without an extension), `replace` and
//! adding to the file, and the defaults of the name typed: `asdocx` 12 pt
//! on A4, `asdoc` 10 pt on Letter. Under `asdocx`, `fs()` and `font()`
//! last for the session, as in StatCraft.
//!
//! P2C.17b: `asdoc` in front of a command writes its table (StatCraft's
//! `tables.rs` and `stats.rs`, ported to the helper): `summarize` (detail,
//! `stat()`, `by()`, under `bysort`), `tabstat`, `correlate` and `pwcorr`
//! (`star()`, `sig`, `nonum`), `tabulate` one- and two-way and `tab1`
//! (`nocf`), `ttest` (`rowappend`), `list`, `wmat, matrix()`, asdoc's own
//! `table` one- and two-way, and `asdoc, row()`; with `dec()`, `tzok`,
//! `label`, `abb()`, `title()`, `notes()`, `fhc()`, `fhr()`, `hide` and
//! `cmd`. The command is translated as usual and runs first; the helper
//! then makes the table from the data and from what the command left in
//! `stata_r`.
//!
//! P2C.17c: `asdoc` in front of `regress`, `logit`, `logistic`, `probit`,
//! `poisson` or `nbreg` writes its regression table (StatCraft's
//! `regress.rs` and `fit.rs`, ported to the helper): the detailed table
//! (coefficients, standard errors, t or z, p, the interval at the
//! command's `level()`, stars, and the model's statistics), `nest` (one
//! model per column, with `cnames()`, `add()`, `keep()`, `drop()`,
//! `stat()`, `rep(se|t|p|ci)`, `reset`, `notes()`, one column per group
//! under `bysort`) and `wide` (one model per row, with `t()`, `se()`,
//! `stars`, `bracket`, `notse`, `nor2`, `stat()`, `cnames()`, `add()`,
//! `newtable`, `end`); `noci`, `nostars` and `setstars()`. The numbers come
//! from `stata_e`.
//!
//! P2C.17f: text (StatCraft's `text.rs`, P5.6d): `h1`–`h9` (or
//! `heading1`–`heading9`) make the line's `text()` a heading and a bare
//! `title` the document's title; `linebreak` adds an empty paragraph after
//! it, or alone; `\super` and `\sub` raise or lower a word in text, titles
//! and cells; a `text(` left open at the end of the line is closed.
//!
//! P2C.17d: page setup (StatCraft's `Look`, P5.6b): `landscape`,
//! `portrait`, `paper()` and `dfont()` for the document; `table_layout()`,
//! `table_align()`, `title_bold()`, `title_italic()` and `fs_title()` for
//! the tables a line makes or adds to; `pagebreak()` before or after them.
//! A value asdoc does not take is Stata's r(198), with StatCraft's
//! message, before the command runs. Under asdocx all but `pagebreak()`
//! last for the session, as in StatCraft (`sticky.rs`).
//!
//! P2C.17e: numbers (StatCraft's `numfmt.rs`, P5.6c): `c#_dec()`,
//! `c#_tzok` and `c#_disfmt(%fmt)` for one column (column 1 is the row
//! names), `format(%fmt)` for every number, `dect()` for the places of t
//! values, p values and standard errors. Each number goes into its cell as
//! a mark that the helper turns into text by its column's rules when the
//! table is done. A format that is not a number format is Stata's r(120),
//! a `c#_dec()` that is not a number r(198), as in StatCraft, before the
//! command runs. Under asdocx they last for the session, and each line
//! shows the table it wrote with its rows and columns numbered.
//!
//! P2C.17h: tables of any model (StatCraft's `fit.rs`, P5.6f): any
//! estimation command, read from e(b) and e(V) with the intervals of the
//! r(table) it left; `margins` and `pwcompare` from r(b) and r(V) (and
//! their `_vs` results); `mean`, `proportion`, `ratio` and `total` as a
//! table of estimates. Factor variables under a heading row, their levels
//! by value label (`g (Reference: one)` in nested tables), interactions as
//! "g two × x", `eform` (the column named Odds ratio, IRR, RRR or exp(b)),
//! and `keeprow()`, which keeps the header and the rows named and adds the
//! rows of later lines to that table. e() is noted before the command runs:
//! a command that fitted nothing gets StatCraft's line saying so and no
//! table.
//!
//! P2C.17i: graphs (StatCraft's `graphs.rs`, P5.6g): a graph command under
//! asdoc puts the graph it drew in the document as a picture, `width()`
//! and `height()` its shown size in pixels of 1/96 inch (the other side at
//! StatCraft's 5:3 aspect; neither, 6 inches wide). R draws it with
//! `png()` at twice that size: in Word an inline drawing, in RTF
//! `\pict\pngblip`, in HTML and Markdown base64, in LaTeX a PNG beside the
//! file; Excel leaves it out. Its size and place are StatCraft's, byte for
//! byte; its pixels are R's.
//!
//! P2C.17g: what lasts and borders (StatCraft's `sticky.rs` and its border
//! options, P5.6e; owner's Q2 and Q3). `hlines()`, `hlines_style()`,
//! `hrend_style()` and `hrend_width()` rule a table's rows; under asdocx
//! they last too. `asdocx setdefaults, options` saves defaults for later
//! asdocx lines (the R helper keeps them in RCraft's own folder, or where
//! `options(rcraft.asdocx_defaults)` says: the browser edition's file, which
//! it keeps in the browser's storage); `setdefaults, clear` drops them,
//! `asdocx resetfmt` forgets the session's options and reads them again, and
//! `asdocx collect on` keeps every asdoc line quiet until `collect off`.

use super::{no, Command, Out, Session, Untranslated};
use crate::expr_r::{r_number, r_text};
use crate::lang::syntax::{options, Opt};

pub(super) const ASDOC_HELPER: &str = include_str!("asdoc/asdoc.R");

impl Session {
    pub(super) fn asdoc(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        let asdocx = c.name == "asdocx";
        let cmd = if asdocx { "asdocx" } else { "asdoc" };
        if c.prefixes
            .iter()
            .any(|p| matches!(p, crate::reader::Prefix::By { .. }))
        {
            // each group in turn, as for summarize: the first group's line
            // alone replaces the file, and each table names its group
            if self.asdoc_by {
                return Err(no(format!("by with {cmd} is not translated yet")));
            }
            self.helpers.insert("stata_asdoc");
            out.line("stata_ad_by_start()");
            self.asdoc_by = true;
            let done = self.by_each(c, out);
            self.asdoc_by = false;
            return done;
        }
        let rest = after_word(&c.text, &c.written);
        // a `text(` left open is closed, as asdocx does
        let rest = mend(rest);
        let (main, opt_text) = split_at_comma(&rest);
        let main = main.trim();
        if asdocx && is_subcommand(main) {
            return self.asdocx_subcommand(main, opt_text.as_deref().unwrap_or(""), out);
        }
        if !main.is_empty() {
            return self.asdoc_command(c, asdocx, main, opt_text.as_deref().unwrap_or(""), out);
        }
        let given = options(opt_text.as_deref().unwrap_or(""));
        let g = Given(&given);
        let common = common_args(&g, cmd)?;
        let numbers = match number_args(&g) {
            Ok(n) => n,
            Err((why, rc)) => {
                stata_error_rc(&why, rc, out);
                return Ok(());
            }
        };
        let look = match look_args(&g) {
            Ok(look) => look,
            Err(why) => {
                stata_error(&why, out);
                return Ok(());
            }
        };
        self.helpers.insert("stata_asdoc");
        // row(), or a line for each group of a by prefix: the line of tables
        if g.has("row", 3) || self.asdoc_by {
            let mut args = common.args;
            args.extend(numbers);
            if let Some(row) = g.arg("row", 3) {
                args.push(format!("row = {}", r_text(&row)));
                if let Some(title) = g.arg("title", 5) {
                    args.push(format!("row_title = {}", r_text(&title)));
                }
            }
            if self.asdoc_by {
                args.push("by = stata_g$label".into());
            }
            args.extend(look);
            out.line(format!(
                "stata_ad_cmd({}, {})",
                if asdocx { "TRUE" } else { "FALSE" },
                args.join(", ")
            ));
            return Ok(());
        }
        out.line(format!(
            "stata_ad_text_line({}, save = {}, replace = {}, text = {}, fs = {}, font = {}{}{}{})",
            if asdocx { "TRUE" } else { "FALSE" },
            common.save,
            if g.has("replace", 7) { "TRUE" } else { "FALSE" },
            common.text,
            common.fs,
            common.font,
            common.style,
            common.numbers,
            numbers
                .iter()
                .chain(&look)
                .map(|a| format!(", {a}"))
                .collect::<String>(),
        ));
        Ok(())
    }

    /// `asdoc cmd ..., options`: the command translated as usual, then the
    /// helper's table of what it left (StatCraft's `run`, `mod.rs`).
    fn asdoc_command(
        &mut self,
        c: &Command,
        asdocx: bool,
        main: &str,
        opt_text: &str,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        let cmd = if asdocx { "asdocx" } else { "asdoc" };
        let word = main.split_whitespace().next().unwrap_or("");
        let name = match word {
            "wmat" | "table" => word.to_string(),
            _ => crate::reader::read(word)
                .commands()
                .first()
                .map(|k| k.name.clone())
                .unwrap_or_else(|| word.to_string()),
        };
        let regression = fits(&name);
        let graph = draws_graph(main);
        if !TABLES.contains(&name.as_str()) && !regression && !graph {
            return Err(no(format!(
                "{cmd} {name} (a table of its results) is not translated yet"
            )));
        }
        let all = options(opt_text);
        let wide = all.iter().any(|o| o.is("wide", 4));
        let (mine, mut theirs): (Vec<Opt>, Vec<Opt>) =
            all.into_iter().partition(|o| own(o, &name, wide));
        let g = Given(&mine);
        refuse_later(&g, &name, cmd)?;
        // tabstat gets its statistics too, all but asdoc's extra tstat
        let tabstat_stats = (name == "tabstat")
            .then(|| g.arg("statistics", 4))
            .flatten();
        if let Some(list) = &tabstat_stats {
            let kept: Vec<&str> = list
                .split([' ', ','])
                .filter(|w| !w.is_empty() && *w != "tstat")
                .collect();
            if !kept.is_empty() {
                theirs.push(Opt {
                    name: "statistics".into(),
                    arg: Some(kept.join(" ")),
                    raw: Some(kept.join(" ")),
                });
            }
        }
        let common = common_args(&g, cmd)?;
        // the number rules and page setup are checked before the command
        // runs, in StatCraft's order
        let numbers = match number_args(&g) {
            Ok(n) => n,
            Err((why, rc)) => {
                stata_error_rc(&why, rc, out);
                return Ok(());
            }
        };
        let look = match look_args(&g) {
            Ok(look) => look,
            Err(why) => {
                stata_error(&why, out);
                return Ok(());
            }
        };
        // the command as typed, its own options kept; `cmd` writes it
        let shown = |raw: bool| -> String {
            if theirs.is_empty() {
                return main.to_string();
            }
            let list: Vec<String> = theirs
                .iter()
                .map(|o| {
                    let a = if raw {
                        o.raw.as_ref().or(o.arg.as_ref())
                    } else {
                        o.arg.as_ref()
                    };
                    match a {
                        Some(a) => format!("{}({a})", o.name),
                        None => o.name.clone(),
                    }
                })
                .collect();
            format!("{main}, {}", list.join(" "))
        };
        // `asdocx collect on` runs the command quietly too
        let quiet = self.quiet(c) || g.has("hide", 4) || self.asdoc_collect;
        let line = format!("{}{}", if quiet { "quietly " } else { "" }, shown(true));
        let program = crate::reader::read(&line);
        let Some(inner) = program.commands().first().map(|k| (*k).clone()) else {
            return Err(no(format!("{cmd}: the command could not be read")));
        };
        if inner.parts.weight.is_some() {
            return Err(no(format!("{cmd} with weights is not translated yet")));
        }
        self.helpers.insert("stata_asdoc");
        // a file asdoc cannot write stops the line before the command runs
        if let Some(save) = g.arg("save", 4) {
            out.line(format!(
                "stata_ad_check({})",
                r_text(save.trim().trim_matches('"'))
            ));
        }
        // e() as it stood, to tell whether the command fitted a model
        if regression {
            out.line("stata_ad_before()");
        }
        // `wmat` and `table` are asdoc's own: nothing to run
        if name != "wmat" && name != "table" {
            // as a line of its own, so what it leaves (e(), r(), e(sample),
            // the rows) is kept track of as after the command typed alone;
            // a graph command must draw a graph for the picture
            let was_drawn = std::mem::replace(&mut self.graph_drawn, false);
            let code = self.command_inner(&inner);
            let drew = self.graph_drawn;
            if !drew {
                self.graph_drawn = was_drawn;
            }
            let code = code?;
            if graph && !drew {
                return Err(no(format!(
                    "{cmd} {name}: only a command that draws a graph puts it in the document"
                )));
            }
            if !code.code.is_empty() {
                out.line(code.code);
            }
            out.caveats.extend(code.caveats);
            out.packages.extend(code.packages);
        }
        let cmd_opts = Given(&theirs);
        let mut args = common.args;
        args.extend(numbers);
        if graph {
            // (P2C.17i) the graph as a picture, checked and sized by the helper
            let side = |o: &str, m: usize| {
                g.arg(o, m)
                    .map_or_else(|| "NULL".to_string(), |v| r_text(&v))
            };
            args.push(format!(
                "picture = list(width = {}, height = {})",
                side("width", 5),
                side("height", 6)
            ));
        } else if regression {
            args.push(format!(
                "fit = {}",
                self.asdoc_fit(&name, &g, &cmd_opts, wide)?
            ));
        } else {
            let build = self.asdoc_build(&name, &inner, main, &g, &cmd_opts, tabstat_stats, out)?;
            args.push(format!("build = function(cx) {build}"));
        }
        if g.has("cmd", 3) {
            args.push(format!(
                "cmd = {}",
                r_text(&format!("\\i {}", shown(false).replace('\\', "\\\\")))
            ));
        }
        if let Some(t) = g.arg("title", 5) {
            args.push(format!("title = {}", r_text(&btp(&g, t))));
        }
        if let Some(n) = g.arg("notes", 5) {
            args.push(format!("notes = {}", r_text(&n)));
        }
        if let Some(k) = g.arg("keeprow", 7) {
            args.push(format!("keeprow = {}", r_text(&k)));
        }
        for (opt, arg) in [("fhc", "fhc"), ("fhr", "fhr")] {
            if g.has(opt, 3) {
                let a = g.arg(opt, 3).unwrap_or_default();
                let on = |w: &str| a.split_whitespace().any(|x| x == w);
                args.push(format!(
                    "{arg} = c(bold = {}, italic = {})",
                    r_bool(on("\\b")),
                    r_bool(on("\\i"))
                ));
            }
        }
        if g.has("label", 5) {
            args.push("label = TRUE".into());
        }
        if let Some(n) = g.arg("abb", 3).and_then(|a| a.trim().parse::<f64>().ok()) {
            // as Rust's `as usize`: negative or NaN is 0, which shortens nothing
            let n = if n.is_finite() && n > 0.0 {
                n.trunc()
            } else {
                0.0
            };
            args.push(format!("abb = {}", r_number(n)));
        }
        if name == "ttest" && g.has("rowappend", 9) {
            args.push("rowappend = TRUE".into());
        }
        if self.asdoc_by {
            args.push("by = stata_g$label".into());
        }
        if name == "table" {
            args.push("show = TRUE".into());
        }
        if self.quiet(c) {
            args.push("quiet = TRUE".into());
        }
        args.extend(look);
        out.line(format!(
            "stata_ad_cmd({}, {})",
            r_bool(asdocx),
            args.join(", ")
        ));
        Ok(())
    }

    /// What the helper needs for a regression's table (StatCraft's
    /// `regress.rs`): detailed, nested (`nest`) or wide, and the options
    /// that shape it. The numbers come from `stata_e`.
    fn asdoc_fit(
        &mut self,
        name: &str,
        g: &Given,
        cmd_opts: &Given,
        wide: bool,
    ) -> Result<String, Untranslated> {
        let d = self.data()?;
        let mode = if g.has("nested", 4) {
            "nest"
        } else if wide {
            "wide"
        } else {
            "detail"
        };
        let mut parts = vec![
            format!("mode = {}", r_text(mode)),
            format!("name = {}", r_text(name)),
            format!("data = {d}"),
        ];
        // level(): the command's, 10 to 99.99 (StatCraft's level_option)
        if let Some(l) = cmd_opts
            .arg("level", 1)
            .and_then(|a| a.trim().parse::<f64>().ok())
            .filter(|l| (10.0..=99.99).contains(l))
        {
            parts.push(format!("level = {}", r_number(l)));
        }
        for (opt, min) in [
            ("noci", 4),
            ("nostars", 7),
            ("reset", 5),
            ("newtable", 8),
            ("end", 3),
        ] {
            if g.has(opt, min) {
                parts.push(format!("{opt} = TRUE"));
            }
        }
        for (opt, min) in [
            ("stars", 5),
            ("bracket", 7),
            ("notse", 5),
            ("nor2", 4),
            ("eform", 5),
        ] {
            if g.has(opt, min) {
                parts.push(format!("{opt} = TRUE"));
            }
        }
        let texts = [
            ("setstars", "setstars", 8),
            ("rep", "rep", 3),
            ("keep", "keep", 4),
            ("drop", "drop", 4),
            ("add", "add", 3),
            ("cnames", "cnames", 6),
        ];
        for (arg, opt, min) in texts {
            if let Some(a) = g.arg(opt, min) {
                parts.push(format!("{arg} = {}", r_text(&a)));
            }
        }
        if let Some(a) = g.stat_arg() {
            parts.push(format!("stat = {}", r_text(&a)));
        }
        // wide: `t(below)`, `se(side)`; a bare t or se is below
        if wide {
            let under = |name: &str| {
                g.0.iter()
                    .find(|o| o.name == name)
                    .map(|o| o.arg.as_deref().unwrap_or("below").trim().starts_with('s'))
            };
            let under = match (under("t"), under("se")) {
                (Some(side), _) => Some((true, side)),
                (None, Some(side)) => Some((false, side)),
                _ => None,
            };
            if let Some((t, side)) = under {
                parts.push(format!(
                    "under = c(t = {}, side = {})",
                    r_bool(t),
                    r_bool(side)
                ));
            }
        }
        Ok(format!("list({})", parts.join(", ")))
    }

    /// The helper's call that makes the table of command `name`.
    #[allow(clippy::too_many_arguments)]
    fn asdoc_build(
        &mut self,
        name: &str,
        inner: &Command,
        main: &str,
        g: &Given,
        cmd_opts: &Given,
        tabstat_stats: Option<String>,
        out: &mut Out,
    ) -> Result<String, Untranslated> {
        let words = |list: Option<String>| -> String {
            match list {
                Some(l) => {
                    let w: Vec<String> = l
                        .split([' ', ','])
                        .filter(|w| !w.is_empty())
                        .map(|w| r_text(&w.to_lowercase()))
                        .collect();
                    format!("c({})", w.join(", "))
                }
                None => "NULL".into(),
            }
        };
        if name == "ttest" {
            // the row is named by what follows the command's word
            let label = main
                .get(main.split_whitespace().next().unwrap_or("").len()..)
                .unwrap_or("")
                .trim();
            let label = label.split(',').next().unwrap_or("").trim();
            return Ok(format!(
                "list(stata_ad_t_ttest(stata_r, {}, {}, cx))",
                r_text(label),
                words(g.stat_arg())
            ));
        }
        if name == "wmat" {
            let Some(m) = g.arg("matrix", 3) else {
                return Err(no("asdoc wmat needs the option matrix() (Stata: r(198))"));
            };
            let m = m.trim().to_string();
            let place = self.user_matrix(&m)?;
            let names = |o: &str| match g.arg(o, 6) {
                Some(a) => {
                    let v: Vec<String> = a.split_whitespace().map(r_text).collect();
                    format!("c({})", v.join(", "))
                }
                None => "NULL".into(),
            };
            return Ok(format!(
                "list(stata_ad_t_wmat({place}, {}, {}, {}, cx))",
                r_text(&m),
                names("rnames"),
                names("cnames")
            ));
        }
        let d = self.data()?;
        out.package("dplyr");
        let rows = match self.condition(inner, out)? {
            Some(cond) => {
                format!("which(dplyr::transmute({d}, stata_ad_k = {cond})$stata_ad_k)")
            }
            None => "NULL".into(),
        };
        let varlist = inner.parts.main.trim();
        let vars = if varlist.is_empty() {
            format!("names({d})")
        } else {
            format!("names(dplyr::select({d}, {}))", super::select(varlist)?)
        };
        let named = |what: &str, v: Option<String>| -> Result<String, Untranslated> {
            match v.map(|v| v.trim().to_string()) {
                Some(v) if super::is_name(&v) => Ok(r_text(&v)),
                Some(v) => Err(no(format!(
                    "asdoc with {what}({v}) is not translated yet: one variable name is"
                ))),
                None => Ok("NULL".into()),
            }
        };
        Ok(match name {
            "summarize" => format!(
                "list(stata_ad_t_summarize({d}, {rows}, {vars}, {}, {}, {}, cx))",
                words(g.stat_arg()),
                r_bool(cmd_opts.has("detail", 1)),
                named("by", g.arg("by", 2))?
            ),
            "tabstat" => {
                let stats = tabstat_stats
                    .or_else(|| cmd_opts.arg("statistics", 1))
                    .unwrap_or_else(|| "mean".into());
                let by = cmd_opts.arg("by", 2);
                format!(
                    "list(stata_ad_t_tabstat({d}, {rows}, {vars}, {}, {}, {}, cx))",
                    words(Some(stats)),
                    named("by", by.clone())?,
                    by.map_or("NULL".into(), |b| r_text(&b))
                )
            }
            "correlate" | "pwcorr" => {
                let star = match cmd_opts.arg("star", 2) {
                    Some(a) => match a.trim().parse::<f64>() {
                        Ok(v) if v.is_finite() => r_number(v),
                        _ => "NULL".into(),
                    },
                    None => "NULL".into(),
                };
                format!(
                    "list(stata_ad_t_correlate({d}, {rows}, {vars}, {}, {star}, {}, {}, cx))",
                    r_bool(name == "pwcorr"),
                    r_bool(cmd_opts.has("sig", 2)),
                    r_bool(g.has("nonum", 5))
                )
            }
            "tabulate" | "tab1" => format!(
                "stata_ad_t_tabulate({d}, {rows}, {vars}, {}, {}, {})",
                r_bool(cmd_opts.has("missing", 1)),
                r_bool(g.has("nocf", 4)),
                r_bool(name == "tab1")
            ),
            "list" => format!("list(stata_ad_t_list({d}, {rows}, {vars}, cx))"),
            "table" => {
                let names: Vec<&str> = varlist.split_whitespace().collect();
                let (rv, cv) = match names.as_slice() {
                    [r] if super::is_name(r) => (r_text(r), "NULL".to_string()),
                    [r, c] if super::is_name(r) && super::is_name(c) => (r_text(r), r_text(c)),
                    [] => return Err(no("varlist required (Stata: r(100))")),
                    _ => return Err(no(
                        "asdoc table of other than one or two variable names is not translated yet",
                    )),
                };
                let contents = g.arg("contents", 1).unwrap_or_else(|| "freq".into());
                let words: Vec<String> =
                    contents.split_whitespace().map(str::to_lowercase).collect();
                let mut items = Vec::new();
                let mut i = 0;
                while let Some(w) = words.get(i) {
                    if w == "freq" {
                        items.push("c(\"freq\", NA)".to_string());
                        i += 1;
                        continue;
                    }
                    let Some(v) = words.get(i + 1) else {
                        return Err(no(format!("{w} needs a variable (Stata: r(198))")));
                    };
                    items.push(format!("c({}, {})", r_text(w), r_text(v)));
                    i += 2;
                }
                format!(
                    "list(stata_ad_t_table({d}, {rows}, {rv}, {cv}, list({}), {}, {}, cx))",
                    items.join(", "),
                    r_bool(g.has("row", 3)),
                    r_bool(g.has("column", 3))
                )
            }
            _ => return Err(no(format!("asdoc {name} is not translated yet"))),
        })
    }
}

/// The commands asdoc makes a table of (P2C.17b).
const TABLES: &[&str] = &[
    "summarize",
    "tabstat",
    "correlate",
    "pwcorr",
    "tabulate",
    "tab1",
    "ttest",
    "list",
    "wmat",
    "table",
];

/// The commands asdoc makes a table of coefficients from (P2C.17h,
/// StatCraft's `fit.rs`): every estimation command, whose e(b) and e(V) the
/// helper reads once it ran, `mean`, `proportion`, `ratio` and `total`,
/// and `margins` and `pwcompare`, whose r(b) and r(V) it reads. A command
/// that leaves none says so and adds no table, as in StatCraft.
fn fits(name: &str) -> bool {
    super::MODELS.contains(&name)
        || matches!(
            name,
            "mean" | "proportion" | "prop" | "ratio" | "total" | "margins" | "pwcompare"
        )
}

/// Whether the command `main` begins with draws a graph (P2C.17i,
/// StatCraft's rule: any command that drew one). The translator's graph
/// commands; `graph` itself only with a subcommand that draws.
fn draws_graph(main: &str) -> bool {
    use crate::lang::syntax::abbrev;
    let mut words = main.split_whitespace();
    let word = words.next().unwrap_or("");
    let word = word.split(',').next().unwrap_or("");
    if abbrev(word, "graph", 2) {
        let sub = words.next().unwrap_or("");
        let sub = sub.split(',').next().unwrap_or("");
        return ["bar", "hbar", "box", "hbox", "pie", "matrix", "dot", "hdot"].contains(&sub)
            || abbrev(sub, "twoway", 2)
            || abbrev(sub, "combine", 3)
            || abbrev(sub, "display", 2)
            || matches!(sub, "scatter" | "line" | "connected");
    }
    if word == "sts" {
        return words
            .next()
            .is_some_and(|w| abbrev(w.split(',').next().unwrap_or(""), "graph", 1));
    }
    abbrev(word, "histogram", 4)
        || abbrev(word, "scatter", 2)
        || abbrev(word, "twoway", 2)
        || abbrev(word, "kdensity", 5)
        || abbrev(word, "connected", 3)
        || matches!(
            word,
            "line"
                | "lowess"
                | "lpoly"
                | "qnorm"
                | "pnorm"
                | "rvfplot"
                | "avplot"
                | "screeplot"
                | "coefplot"
                | "marginsplot"
                | "stcurve"
                | "anovaplot"
                | "lroc"
        )
}

/// asdoc's options for regression tables alone (nested and wide).
const REGRESSION_OWN: &[(&str, usize)] = &[
    ("nested", 4),
    ("reset", 5),
    ("rep", 3),
    ("add", 3),
    ("keep", 4),
    ("drop", 4),
    ("noci", 4),
    ("wide", 4),
    ("newtable", 8),
    ("end", 3),
    ("stars", 5),
    ("nor2", 4),
    ("notse", 5),
    ("bracket", 7),
];

/// The options asdoc reads itself (StatCraft's `OWN`); everything else
/// goes to the command.
const OWN: &[(&str, usize)] = &[
    ("save", 4),
    ("replace", 7),
    ("append", 6),
    ("title", 5),
    ("fs", 2),
    ("font", 4),
    ("dec", 3),
    ("dect", 4),
    ("tzok", 4),
    ("label", 5),
    ("nested", 4),
    ("reset", 5),
    ("rep", 3),
    ("cnames", 6),
    ("rnames", 6),
    ("add", 3),
    ("keep", 4),
    ("drop", 4),
    ("setstars", 8),
    ("nostars", 7),
    ("noci", 4),
    ("hide", 4),
    ("cmd", 3),
    ("abb", 3),
    ("fhr", 3),
    ("fhc", 3),
    ("text", 4),
    ("row", 3),
    ("rowappend", 9),
    ("nonum", 5),
    ("nocf", 4),
    ("matrix", 3),
    ("btp", 3),
    ("wide", 4),
    ("newtable", 8),
    ("end", 3),
    ("stars", 5),
    ("nor2", 4),
    ("notse", 5),
    ("bracket", 7),
    ("statistics", 4),
    ("keeprow", 7),
    ("landscape", 9),
    ("portrait", 8),
    ("paper", 5),
    ("dfont", 5),
    ("table_layout", 12),
    ("table_align", 11),
    ("pagebreak", 9),
    ("title_bold", 10),
    ("title_italic", 12),
    ("fs_title", 8),
    ("hlines", 6),
    ("hlines_style", 12),
    ("hrend_style", 11),
    ("hrend_width", 11),
    // a graph's size in the document, in pixels (P2C.17i)
    ("width", 5),
    ("height", 6),
];

/// asdoc's options of later phases, with the phase that brings them.
const LATER_OWN: &[(&str, usize, &str)] = &[];

/// Whether asdoc reads option `o` itself when running command `name`:
/// `by()` is asdoc's for `summarize` (and `table`), the command's for
/// `ttest` and `tabstat`; every option of `table` is asdoc's; `t()` and
/// `se()` are asdoc's only with `wide`.
fn own(o: &Opt, name: &str, wide: bool) -> bool {
    if o.is("by", 2) {
        return name == "summarize" || name == "table";
    }
    if wide && (o.name == "t" || o.name == "se") {
        return true;
    }
    if name == "table" {
        return true;
    }
    // `notes(text)` and a bare `eform` are asdocx's
    if o.is("notes", 5) {
        return o.arg.is_some();
    }
    if o.is("eform", 5) {
        return o.arg.is_none();
    }
    if column_option(&o.name) || is_format_option(o) || is_style(o) || o.is("linebreak", 5) {
        return true;
    }
    OWN.iter().any(|(full, min)| o.is(full, *min))
}

/// `c3_dec`, `c12_tzok`, `c4_disfmt`: asdocx's options for one column.
fn column_option(name: &str) -> bool {
    let Some((n, what)) = name.strip_prefix('c').and_then(|r| r.split_once('_')) else {
        return false;
    };
    !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
        && n.parse::<usize>().is_ok_and(|n| (1..=1000).contains(&n))
        && matches!(what, "dec" | "tzok" | "disfmt")
}

/// `format(%9.3f)`: asdoc's when it names a display format.
fn is_format_option(o: &Opt) -> bool {
    o.is("format", 3) && o.arg.as_deref().is_some_and(|a| a.trim().starts_with('%'))
}

/// An option of asdoc's that a later phase builds: the line is refused.
fn refuse_later(g: &Given, name: &str, cmd: &str) -> Result<(), Untranslated> {
    for o in g.0 {
        let phase = LATER_OWN
            .iter()
            .find(|(full, min, _)| o.is(full, *min))
            .map(|(_, _, p)| *p);
        if let Some(phase) = phase {
            return Err(no(format!(
                "{cmd} with the option {} is not translated yet ({phase})",
                o.name
            )));
        }
        // a regression's options with another command, and rnames() or
        // cnames() where neither a matrix nor a regression takes them
        let regression = fits(name);
        let misplaced = (!regression && REGRESSION_OWN.iter().any(|(full, min)| o.is(full, *min)))
            || (o.is("rnames", 6) && name != "wmat")
            || (o.is("cnames", 6) && name != "wmat" && !regression);
        if misplaced {
            return Err(no(format!(
                "{cmd} {name} with the option {} is not translated",
                o.name
            )));
        }
        // table: its own options and asdoc's, nothing else
        if name == "table"
            && !o.is("contents", 1)
            && !o.is("row", 3)
            && !o.is("column", 3)
            && !column_option(&o.name)
            && !is_format_option(o)
            && (o.is("by", 2) || !OWN.iter().any(|(full, min)| o.is(full, *min)))
        {
            return Err(no(format!(
                "{cmd} table with the option {} is not translated yet",
                o.name
            )));
        }
    }
    Ok(())
}

/// Stata's error for a line, as StatCraft gives it: R stops with it.
fn stata_error(why: &str, out: &mut Out) {
    stata_error_rc(why, 198, out);
}

fn stata_error_rc(why: &str, rc: u32, out: &mut Out) {
    out.line(format!(
        "stop({}, call. = FALSE)",
        r_text(&format!("{why} (Stata: r({rc}))"))
    ));
}

/// Whether `f` is a number display format as StatCraft's
/// `Format::parse` reads one (`%9.3f`, `%-12.2fc`, `%09.0g`, `%9,2f`,
/// `%10.4e`): what `format()` and `c#_disfmt()` take.
fn number_format(f: &str) -> bool {
    let Some(body) = f.strip_prefix('%') else {
        return false;
    };
    let body = body.strip_prefix('-').unwrap_or(body);
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    let Some(width) = body.get(..digits).and_then(|w| w.parse::<usize>().ok()) else {
        return false;
    };
    if width == 0 || width > 2045 {
        return false;
    }
    let Some(rest) = body.get(digits..).and_then(|r| r.strip_prefix(['.', ','])) else {
        return false;
    };
    let places = rest.bytes().take_while(u8::is_ascii_digit).count();
    let Some(dec) = rest.get(..places).and_then(|d| d.parse::<usize>().ok()) else {
        return false;
    };
    if dec >= width.max(1) && dec > 0 {
        return false;
    }
    matches!(rest.get(places..), Some("g" | "f" | "e" | "gc" | "fc"))
}

/// Places as StatCraft reads them: `(d.max(0) as usize).min(20)`.
fn places(d: f64) -> f64 {
    if d.is_nan() {
        0.0
    } else {
        d.clamp(0.0, 20.0).trunc()
    }
}

/// The number rules of a line (P2C.17e, StatCraft's `NumFmt::from_opts`):
/// `num = list(format = "%9.2f", c3_dec = 2, c5_tzok = TRUE, c4_disfmt =
/// "%9.4e")` and `dect = 4` (NA when typed without a number, which under
/// asdocx replaces a lasting one), or Stata's error and its code.
fn number_args(g: &Given) -> Result<Vec<String>, (String, u32)> {
    let (num, dect) = number_parts(g)?;
    let mut out = Vec::new();
    if !num.is_empty() {
        out.push(format!("num = list({})", num.join(", ")));
    }
    out.extend(dect);
    Ok(out)
}

/// The number rules one by one (`format = "%9.2f"`, `c3_dec = 2`), and
/// `dect = 4` when typed.
#[allow(clippy::type_complexity)]
fn number_parts(g: &Given) -> Result<(Vec<String>, Option<String>), (String, u32)> {
    let bad_format = |f: &str| (format!("invalid %format {f}"), 120);
    let mut num = Vec::new();
    for o in g.0 {
        let arg = o.arg.as_deref().unwrap_or("").trim();
        if is_format_option(o) {
            if !number_format(arg) {
                return Err(bad_format(arg));
            }
            num.push(format!("format = {}", r_text(arg)));
            continue;
        }
        if !column_option(&o.name) {
            continue;
        }
        if o.name.ends_with("_dec") {
            let d = arg
                .parse::<f64>()
                .map_err(|_| (format!("option {}() takes a whole number", o.name), 198))?;
            num.push(format!("{} = {}", o.name, r_number(places(d))));
        } else if o.name.ends_with("_tzok") {
            num.push(format!("{} = TRUE", o.name));
        } else {
            if !number_format(arg) {
                return Err(bad_format(arg));
            }
            num.push(format!("{} = {}", o.name, r_text(arg)));
        }
    }
    let dect = g.has("dect", 4).then(|| {
        let d = g
            .arg("dect", 4)
            .and_then(|a| a.trim().parse::<f64>().ok())
            .map_or_else(|| "NA".to_string(), |d| r_number(places(d)));
        format!("dect = {d}")
    });
    Ok((num, dect))
}

/// Page setup and the look of what a line adds (P2C.17d, StatCraft's
/// `Look::read`, P5.6b): the helper's `look = list(...)`, nothing when no
/// such option is given, or StatCraft's message for a value asdoc does not
/// take, checked in StatCraft's order.
fn look_args(g: &Given) -> Result<Vec<String>, String> {
    let parts = look_parts(g)?;
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![format!("look = list({})", parts.join(", "))])
}

/// The page setup and look one by one (`paper = "a4"`, `hlines = c(1, 2)`).
fn look_parts(g: &Given) -> Result<Vec<String>, String> {
    let not_allowed = |name: &str, value: &str, allowed: &str| {
        format!("{name}({value}) not allowed; use {allowed}")
    };
    let mut parts = Vec::new();
    match (g.has("landscape", 9), g.has("portrait", 8)) {
        (true, true) => return Err("options landscape and portrait may not be combined".into()),
        (true, false) => parts.push("landscape = TRUE".to_string()),
        (false, true) => parts.push("landscape = FALSE".to_string()),
        (false, false) => {}
    }
    let mut pagebreak = None;
    if g.has("pagebreak", 9) {
        let arg = g.arg("pagebreak", 9).unwrap_or_default();
        pagebreak = Some(match arg.trim().to_ascii_lowercase().as_str() {
            "" | "before" => "before",
            "after" => "after",
            _ => return Err(not_allowed("pagebreak", arg.trim(), "before or after")),
        });
    }
    // choice(): a value read by `pick`, or StatCraft's message
    let choice = |name: &str, min: usize, allowed: &str, pick: fn(&str) -> Option<String>| match g
        .arg(name, min)
    {
        None => Ok(None),
        Some(v) => pick(v.trim().to_ascii_lowercase().as_str())
            .map(Some)
            .ok_or_else(|| not_allowed(name, v.trim(), allowed)),
    };
    let paper = choice("paper", 5, "letter, legal, A3, A4 or B4JIS", |p| match p {
        "letter" | "legal" | "a3" | "a4" => Some(p.to_string()),
        "b4jis" | "b4_jis" | "jisb4" => Some("b4jis".into()),
        _ => None,
    })?;
    if let Some(p) = paper {
        parts.push(format!("paper = {}", r_text(&p)));
    }
    if let Some(f) = font_name(g.arg("dfont", 5)) {
        parts.push(format!("dfont = {}", r_text(&f)));
    }
    let layout = choice("table_layout", 12, "fixed, autofit or auto", |l| {
        matches!(l, "fixed" | "autofit" | "auto").then(|| l.to_string())
    })?;
    if let Some(l) = layout {
        parts.push(format!("layout = {}", r_text(&l)));
    }
    let align = choice("table_align", 11, "left, center or right", |a| match a {
        "left" | "right" => Some(a.to_string()),
        "center" | "centre" => Some("center".into()),
        _ => None,
    })?;
    if let Some(a) = align {
        parts.push(format!("align = {}", r_text(&a)));
    }
    // switch(): bare or 1 is on, 0 off
    for (name, min) in [("title_bold", 10), ("title_italic", 12)] {
        if g.has(name, min) {
            let arg = g.arg(name, min).unwrap_or_default();
            let on = match arg.trim() {
                "" | "1" => true,
                "0" => false,
                v => return Err(not_allowed(name, v, "0 or 1")),
            };
            parts.push(format!("{name} = {}", r_bool(on)));
        }
    }
    // fs_title(): points above 0, at most 1638, as Word takes them
    if let Some(v) = g.arg("fs_title", 8) {
        let size = v
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|s| s.is_finite() && *s > 0.0 && *s <= 1638.0)
            .ok_or_else(|| not_allowed("fs_title", v.trim(), "a size in points"))?;
        parts.push(format!("title_size = {}", r_number(size)));
    }
    // borders (P2C.17g, StatCraft's P5.6e): the rows with a rule above them,
    // the rules' styles, and the style and width of the rule under the last row
    let hlines = choice("hlines", 6, "row numbers such as \"1 2\"", |t| {
        let rows: Option<Vec<u32>> = t
            .split([' ', ','])
            .filter(|w| !w.is_empty())
            .map(|w| w.parse::<u32>().ok())
            .collect();
        let rows = rows.filter(|r| !r.is_empty() && r.iter().all(|n| (1..=10_000).contains(n)))?;
        let rows: Vec<String> = rows.iter().map(|n| n.to_string()).collect();
        Some(format!("c({})", rows.join(", ")))
    })?;
    if let Some(h) = hlines {
        parts.push(format!("hlines = {h}"));
    }
    let styles = choice("hlines_style", 12, "Word border styles", |t| {
        let s: Option<Vec<String>> = t
            .split_whitespace()
            .map(|w| border_style(w).map(r_text))
            .collect();
        s.filter(|s| !s.is_empty())
            .map(|s| format!("c({})", s.join(", ")))
    })?;
    if let Some(s) = styles {
        parts.push(format!("hlines_style = {s}"));
    }
    let end = choice("hrend_style", 11, "a Word border style", |t| {
        border_style(t).map(r_text)
    })?;
    if let Some(e) = end {
        parts.push(format!("hrend_style = {e}"));
    }
    // eighths of a point, 4 (half a point) to 75, as asdocx allows
    let width = choice("hrend_width", 11, "a width from 4 to 75", |t| {
        t.parse::<u32>()
            .ok()
            .filter(|w| (4..=75).contains(w))
            .map(|w| w.to_string())
    })?;
    if let Some(w) = width {
        parts.push(format!("hrend_width = {w}"));
    }
    if let Some(at) = pagebreak {
        parts.push(format!("pagebreak = {}", r_text(at)));
    }
    Ok(parts)
}

/// The rule styles `hlines_style()` and `hrend_style()` take: Word's border
/// styles, as asdocx lists them (StatCraft's `BORDER_STYLES`).
const BORDER_STYLES: &[&str] = &[
    "single",
    "dashDotStroked",
    "dashed",
    "dashSmallGap",
    "dotDash",
    "dotDotDash",
    "dotted",
    "double",
    "doubleWave",
    "inset",
    "nil",
    "none",
    "outset",
    "thick",
    "thickThinLargeGap",
    "thickThinMediumGap",
    "thickThinSmallGap",
    "thinThickLargeGap",
    "thinThickMediumGap",
    "thinThickSmallGap",
    "thinThickThinLargeGap",
    "thinThickThinMediumGap",
    "thinThickThinSmallGap",
    "threeDEmboss",
    "threeDEngrave",
    "triple",
    "wave",
];

/// A border style by name, case ignored, as Word spells it.
fn border_style(name: &str) -> Option<&'static str> {
    BORDER_STYLES
        .iter()
        .find(|s| s.eq_ignore_ascii_case(name.trim()))
        .copied()
}

/// The options given, read as StatCraft's `Opts` reads them.
struct Given<'a>(&'a [Opt]);

impl Given<'_> {
    fn has(&self, full: &str, min: usize) -> bool {
        self.0.iter().any(|o| o.is(full, min))
    }

    fn arg(&self, full: &str, min: usize) -> Option<String> {
        self.0
            .iter()
            .find(|o| o.is(full, min))
            .and_then(|o| o.arg.clone())
    }

    /// `stat()` as summarize and ttest take it: the word `stat` itself
    /// (StatCraft reads `o.arg("stat", 4)`).
    fn stat_arg(&self) -> Option<String> {
        self.arg("stat", 4)
    }
}

/// The R arguments every line takes: the file, and the options that last
/// under asdocx.
struct Common {
    save: String,
    text: String,
    fs: String,
    font: String,
    /// `, style = 1, linebreak = TRUE` when typed
    style: String,
    /// `, dec = 2, tzok = TRUE` when typed
    numbers: String,
    args: Vec<String>,
}

fn common_args(g: &Given, cmd: &str) -> Result<Common, Untranslated> {
    // fs(): a number in points; one that does not read is no size, as in
    // StatCraft (NA: typed, so it replaces a lasting one)
    let fs = if g.has("fs", 2) {
        match g.arg("fs", 2).and_then(|a| a.trim().parse::<f64>().ok()) {
            Some(v) if v.is_finite() => r_number(v),
            Some(_) => {
                return Err(no(format!(
                    "{cmd} with a size that is not a number is not translated"
                )))
            }
            None => "NA".to_string(),
        }
    } else {
        "NULL".to_string()
    };
    let font = if g.has("font", 4) {
        match font_name(g.arg("font", 4)) {
            Some(f) => r_text(&f),
            None => "NA".to_string(),
        }
    } else {
        "NULL".to_string()
    };
    let save = match g.arg("save", 4) {
        Some(name) => r_text(name.trim().trim_matches('"')),
        None => "NULL".to_string(),
    };
    let text = match g.arg("text", 4) {
        Some(t) => r_text(&btp(g, t)),
        None => "NULL".to_string(),
    };
    // dec(): places, 0 to 20 (StatCraft's `(d.max(0) as usize).min(20)`)
    let mut numbers = String::new();
    if let Some(a) = g.arg("dec", 3) {
        let Ok(d) = a.trim().parse::<f64>() else {
            return Err(no(format!(
                "{cmd} with dec({}) is not translated: dec() takes a number",
                a.trim()
            )));
        };
        let d = if d.is_nan() {
            0.0
        } else {
            d.clamp(0.0, 20.0).trunc()
        };
        numbers.push_str(&format!(", dec = {}", r_number(d)));
    }
    if g.has("tzok", 4) {
        numbers.push_str(", tzok = TRUE");
    }
    let mut args = vec![
        format!("save = {save}"),
        format!("replace = {}", r_bool(g.has("replace", 7))),
    ];
    if text != "NULL" {
        args.push(format!("text = {text}"));
    }
    if fs != "NULL" {
        args.push(format!("fs = {fs}"));
    }
    if font != "NULL" {
        args.push(format!("font = {font}"));
    }
    if !numbers.is_empty() {
        args.push(numbers.trim_start_matches(", ").to_string());
    }
    // the text's style: 0 the document's title, 1-9 a heading (StatCraft's
    // `text::style`: a bare `title` first, else the first heading); then
    // `linebreak`, an empty paragraph after the text
    let mut style = String::new();
    if let Some(level) = text_style(g.0) {
        args.push(format!("style = {level}"));
        style.push_str(&format!(", style = {level}"));
    }
    if g.has("linebreak", 5) {
        args.push("linebreak = TRUE".into());
        style.push_str(", linebreak = TRUE");
    }
    Ok(Common {
        save,
        text,
        fs,
        font,
        style,
        numbers,
        args,
    })
}

/// btp: brackets in text become parentheses.
fn btp(g: &Given, t: String) -> String {
    if g.has("btp", 3) {
        t.replace('[', "(").replace(']', ")")
    } else {
        t
    }
}

fn r_bool(b: bool) -> &'static str {
    if b {
        "TRUE"
    } else {
        "FALSE"
    }
}

/// What follows the command's word on the line (prefixes and the word
/// itself left out).
fn after_word<'a>(text: &'a str, word: &str) -> &'a str {
    let mut from = 0;
    while let Some(k) = text.get(from..).and_then(|s| s.find(word)) {
        let at = from + k;
        let end = at + word.len();
        let before = text.get(..at).and_then(|s| s.chars().last());
        let after = text.get(end..).and_then(|s| s.chars().next());
        let starts = before.is_none_or(|c| c.is_whitespace() || c == ':');
        let ends = after.is_none_or(|c| c.is_whitespace() || c == ',');
        if starts && ends {
            return text.get(end..).unwrap_or("");
        }
        from = end;
    }
    ""
}

/// `asdocx setdefaults`, `resetfmt` and `collect on|off`.
fn is_subcommand(main: &str) -> bool {
    let words: Vec<String> = main.split_whitespace().map(str::to_lowercase).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    matches!(
        words.as_slice(),
        ["resetfmt"] | ["setdefaults"] | ["collect", "on" | "off"]
    )
}

/// The options that last under `asdocx` and may be saved as defaults, by
/// full name and shortest abbreviation (StatCraft's `sticky.rs`);
/// `c#_dec()`, `c#_tzok`, `c#_disfmt()` and `format(%fmt)` too.
const LASTING: &[(&str, usize)] = &[
    ("fs", 2),
    ("font", 4),
    ("dfont", 5),
    ("dec", 3),
    ("dect", 4),
    ("tzok", 4),
    ("paper", 5),
    ("landscape", 9),
    ("portrait", 8),
    ("table_layout", 12),
    ("table_align", 11),
    ("title_bold", 10),
    ("title_italic", 12),
    ("fs_title", 8),
    ("hlines", 6),
    ("hlines_style", 12),
    ("hrend_style", 11),
    ("hrend_width", 11),
];

/// The name an option lasts under (StatCraft's `sticky::key`): its full
/// name, `orient` for `landscape` and `portrait` (one replaces the other),
/// the option's own name for `c#_` options; `None` for options that belong
/// to one line.
fn lasting_key(o: &Opt) -> Option<String> {
    if column_option(&o.name) {
        return Some(o.name.clone());
    }
    if is_format_option(o) {
        return Some("format".into());
    }
    let (full, _) = LASTING.iter().find(|(full, min)| o.is(full, *min))?;
    Some(match *full {
        "landscape" | "portrait" => "orient".to_string(),
        f => f.to_string(),
    })
}

impl Session {
    /// `asdocx setdefaults[, options | clear]`, `asdocx resetfmt` and
    /// `asdocx collect on|off` (StatCraft's `sticky::subcommand`).
    fn asdocx_subcommand(
        &mut self,
        main: &str,
        opt_text: &str,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        let words: Vec<String> = main.split_whitespace().map(str::to_lowercase).collect();
        self.helpers.insert("stata_asdoc");
        match words.first().map(String::as_str) {
            Some("resetfmt") => out.line("stata_ad_resetfmt()"),
            Some("collect") => {
                let on = words.get(1).is_some_and(|w| w == "on");
                self.asdoc_collect = on;
                out.line(format!("stata_ad_collect({})", r_bool(on)));
            }
            _ => return set_defaults(opt_text, out),
        }
        Ok(())
    }
}

/// `asdocx setdefaults, options`: each option checked as a line would check
/// it, then given to the helper with the name it lasts under, as typed (for
/// the messages) and as R values; `clear` drops the saved ones.
fn set_defaults(opt_text: &str, out: &mut Out) -> Result<(), Untranslated> {
    let given = options(opt_text);
    let g = Given(&given);
    if g.has("clear", 5) {
        out.line("stata_ad_setdefaults(clear = TRUE)");
        return Ok(());
    }
    if let Some(bad) = given.iter().find(|o| lasting_key(o).is_none()) {
        stata_error(
            &format!(
                "option {} cannot be saved as a default; save page, text, number and border options",
                bad.name
            ),
            out,
        );
        return Ok(());
    }
    // the values are checked as a line checks them, in StatCraft's order
    if let Err(why) = look_parts(&g) {
        stata_error(&why, out);
        return Ok(());
    }
    if let Err((why, rc)) = number_parts(&g) {
        stata_error_rc(&why, rc, out);
        return Ok(());
    }
    common_args(&g, "asdocx")?;
    let mut entries = Vec::new();
    for o in &given {
        let one = [o.clone()];
        let single = Given(&one);
        let mut values: Vec<String> = common_args(&single, "asdocx")?
            .args
            .into_iter()
            .filter(|a| {
                ["fs = ", "font = ", "dec = ", "tzok = "]
                    .iter()
                    .any(|p| a.starts_with(p))
            })
            .collect();
        values.extend(look_parts(&single).unwrap_or_default());
        if let Ok((num, dect)) = number_parts(&single) {
            values.extend(num);
            values.extend(dect);
        }
        let shown = match &o.arg {
            Some(a) => format!("{}({a})", o.name),
            None => o.name.clone(),
        };
        entries.push(format!(
            "list(key = {}, shown = {}, value = list({}))",
            r_text(&lasting_key(o).unwrap_or_default()),
            r_text(&shown),
            values.join(", ")
        ));
    }
    out.line(format!(
        "stata_ad_setdefaults(list({}))",
        entries.join(", ")
    ));
    Ok(())
}

/// `title` given bare (the document's title), `h1`–`h9`, `heading1`–`heading9`.
fn is_style(o: &Opt) -> bool {
    (o.arg.is_none() && o.is("title", 5)) || heading_level(o).is_some()
}

/// The heading level an option names: `h3` and `heading3` give 3.
fn heading_level(o: &Opt) -> Option<u8> {
    if o.arg.is_some() {
        return None;
    }
    let n = o
        .name
        .strip_prefix("heading")
        .or_else(|| o.name.strip_prefix('h'))?;
    match n.parse::<u8>() {
        Ok(k) if (1..=9).contains(&k) && n.len() == 1 => Some(k),
        _ => None,
    }
}

/// The style the options give the line's `text()`: 0 for the document's
/// title (a bare `title`; `title(...)` is a table's), else a heading level.
fn text_style(given: &[Opt]) -> Option<u8> {
    if given.iter().any(|o| o.arg.is_none() && o.is("title", 5)) {
        return Some(0);
    }
    given.iter().find_map(heading_level)
}

/// A font's name, quotes taken off; none when empty.
fn font_name(arg: Option<String>) -> Option<String> {
    arg.map(|f| f.trim().trim_matches('"').trim().to_string())
        .filter(|f| !f.is_empty())
}

/// Splits the arguments at the first comma outside quotes and brackets.
fn split_at_comma(text: &str) -> (String, Option<String>) {
    let mut depth = 0i32;
    let mut quote = false;
    for (i, c) in text.char_indices() {
        match c {
            '"' => quote = !quote,
            '(' | '[' if !quote => depth += 1,
            ')' | ']' if !quote => depth -= 1,
            ',' if !quote && depth == 0 => {
                return (
                    text.get(..i).unwrap_or("").to_string(),
                    Some(text.get(i + 1..).unwrap_or("").to_string()),
                )
            }
            _ => {}
        }
    }
    (text.to_string(), None)
}

/// Closes a `text(` left open at the end of the line (a quote, then the
/// brackets), as asdocx does, so `local t asdocx, text(` works.
fn mend(rest: &str) -> String {
    let Some(at) = text_option_at(rest) else {
        return rest.to_string();
    };
    let mut depth = 0usize;
    let mut quote = false;
    for c in rest.get(at..).unwrap_or("").chars() {
        match c {
            '"' => quote = !quote,
            '(' if !quote => depth += 1,
            ')' if !quote => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if depth == 0 {
        return rest.to_string();
    }
    let mut out = rest.trim_end().to_string();
    if quote {
        out.push('"');
    }
    for _ in 0..depth {
        out.push(')');
    }
    out
}

/// Where `text(` starts among the options, if it is there.
fn text_option_at(rest: &str) -> Option<usize> {
    let comma = rest.find(',')?;
    let opts = rest.get(comma..)?;
    let mut search = 0;
    while let Some(k) = opts.get(search..).and_then(|s| s.find("text")) {
        let start = search + k;
        let before = opts.get(..start).and_then(|s| s.chars().last());
        let after = opts.get(start + 4..).unwrap_or("").trim_start();
        let word_start = before.is_none_or(|c| c == ',' || c.is_whitespace());
        if word_start && after.starts_with('(') {
            return Some(comma + start);
        }
        search = start + 4;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_r::translate;
    use crate::reader::read;

    fn r(source: &str) -> Vec<String> {
        translate(&read(source))
            .lines
            .into_iter()
            .map(|l| match l.result {
                Ok(r) => r.code,
                Err(e) => format!("NOT: {}", e.reason),
            })
            .collect()
    }

    /// The command runs as typed (asdoc's options taken off), then the
    /// helper makes its table; options of later phases are refused.
    #[test]
    fn tables_run_the_command_then_the_helper() {
        let out = r("use d
asdoc sum x y if h < 3, detail stat(mean sd) by(g) dec(2) tzok label save(a.docx) replace
asdoc tabstat x y, stat(mean tstat) by(g) hide cmd
bysort g: asdoc sum x, save(s.md)
asdoc pwcorr x y, star(.05) sig nonum setstars(**@.05) nostars
asdoc ttest x, by(g) rowappend
asdoc table g h, c(mean x) row col
asdoc wmat, matrix(A)
asdoc, row(A, 1.5, x) title(Rows)
asdoc reg y x, nest
asdoc sum x, landscape
asdoc sum x, c3_dec(2)
asdoc sum x, h2
asdoc table g, by(h)
asdocx sum x, keeprow(2)");
        let at = |k: usize| out.get(k).cloned().unwrap_or_default();
        assert!(
            at(1).contains("stata_ad_check(\"a.docx\")")
                && at(1).contains("stata_summarize(")
                && at(1).contains("detail = TRUE")
                && at(1)
                    .contains("stata_ad_t_summarize(d, which(dplyr::transmute(d, stata_ad_k = ")
                && at(1).contains("c(\"mean\", \"sd\"), TRUE, \"g\", cx)")
                && at(1).contains("dec = 2, tzok = TRUE")
                && at(1).contains("label = TRUE"),
            "{out:?}"
        );
        // stat() goes to tabstat too, without tstat; hide runs it quietly
        assert!(
            at(2).contains("c(\"mean\", \"tstat\"), \"g\", \"g\", cx)")
                && at(2).contains("cmd = \"\\\\i tabstat x y, by(g) statistics(mean)\""),
            "{out:?}"
        );
        assert!(
            at(3).contains("stata_ad_by_start()")
                && at(3).contains("for (stata_g in stata_by_groups(")
                && at(3).contains("by = stata_g$label"),
            "{out:?}"
        );
        assert!(
            at(4).contains("stata_ad_t_correlate(")
                && at(4).contains("TRUE, 0.05, TRUE, TRUE, cx)"),
            "{out:?}"
        );
        assert!(
            at(5).contains("stata_ad_t_ttest(stata_r, \"x\", NULL, cx)")
                && at(5).contains("rowappend = TRUE"),
            "{out:?}"
        );
        assert!(
            at(6).contains("list(c(\"mean\", \"x\")), TRUE, TRUE, cx)")
                && at(6).contains("show = TRUE")
                && !at(6).contains("stata_table"),
            "{out:?}"
        );
        // a matrix never made: Stata stops (r(111)), as R does
        assert!(at(7).contains("stata_ad_t_wmat("), "{out:?}");
        assert!(
            at(8).contains("row = \"A, 1.5, x\", row_title = \"Rows\""),
            "{out:?}"
        );
        assert!(
            at(9).contains("stata_regress(") || at(9).contains("lm("),
            "{out:?}"
        );
        assert!(
            at(9).contains("fit = list(mode = \"nest\", name = \"regress\", data = d)"),
            "{out:?}"
        );
        assert!(at(10).contains("look = list(landscape = TRUE)"), "{out:?}");
        assert!(at(11).contains("num = list(c3_dec = 2)"), "{out:?}");
        assert!(at(12).contains("style = 2"), "{out:?}");
        assert!(at(13).starts_with("NOT: "), "{out:?}");
        assert!(at(14).contains("keeprow = \"2\""), "{out:?}");
    }

    /// A regression runs as typed, then the helper reads `stata_e`: the
    /// detailed, nested or wide table with its options; factor variables,
    /// any model, `eform` and `keeprow()` (P2C.17h). e() is noted first,
    /// to tell whether the command fitted a model.
    #[test]
    fn regressions_go_to_the_helper() {
        let out = r("use d
asdoc reg y x1 x2, vce(robust) noci nostars setstars(*@.05) level(90) dec(2) save(r.docx) replace
asdoc logit b x1, nest reset rep(ci) keep(x1 _cons) drop(x2) stat(ll df_m) add(A, Yes) cnames(M1) title(T) notes(N)
asdoc reg y x1, wide newtable t(side) stars bracket notse nor2 end cnames(a b) add(Row)
asdoc reg y x1, wide se
bysort g: asdoc poisson k x1, nest
asdoc reg y i.g x1
asdoc reg y x1, eform
asdoc sum x1, nest
asdoc reg y x1, rnames(a)
asdoc ologit y x1
asdoc reg y x1, nest keeprow(2)");
        let at = |k: usize| out.get(k).cloned().unwrap_or_default();
        assert!(
            at(1).contains("vce = \"robust\"") || at(1).contains("robust"),
            "{out:?}"
        );
        assert!(
            at(1).contains(
                "fit = list(mode = \"detail\", name = \"regress\", data = d, level = 90, noci = TRUE, nostars = TRUE, setstars = \"*@.05\")"
            ) && at(1).contains("dec = 2"),
            "{out:?}"
        );
        assert!(
            at(2).contains(
                "fit = list(mode = \"nest\", name = \"logit\", data = d, reset = TRUE, rep = \"ci\", keep = \"x1 _cons\", drop = \"x2\", add = \"A, Yes\", cnames = \"M1\", stat = \"ll df_m\")"
            ) && at(2).contains("title = \"T\"")
                && at(2).contains("notes = \"N\""),
            "{out:?}"
        );
        // t() and se() are asdoc's with wide, not the command's
        assert!(
            at(3).contains("mode = \"wide\"")
                && at(3).contains("newtable = TRUE, end = TRUE, stars = TRUE, bracket = TRUE, notse = TRUE, nor2 = TRUE")
                && at(3).contains("under = c(t = TRUE, side = TRUE)")
                && at(3).contains("add = \"Row\", cnames = \"a b\""),
            "{out:?}"
        );
        assert!(
            at(4).contains("under = c(t = FALSE, side = FALSE)"),
            "{out:?}"
        );
        assert!(
            at(5).contains("stata_ad_by_start()") && at(5).contains("by = stata_g$label"),
            "{out:?}"
        );
        assert!(
            at(6).contains("stata_ad_before()") && at(6).contains("mode = \"detail\""),
            "{out:?}"
        );
        assert!(at(7).contains("eform = TRUE"), "{out:?}");
        assert!(
            at(8).starts_with("NOT: ") && at(8).contains("option nest"),
            "{out:?}"
        );
        assert!(
            at(9).starts_with("NOT: ") && at(9).contains("option rnames"),
            "{out:?}"
        );
        assert!(at(10).contains("name = \"ologit\""), "{out:?}");
        assert!(
            at(11).contains("mode = \"nest\"") && at(11).contains("keeprow = \"2\""),
            "{out:?}"
        );
    }

    /// Page setup (P2C.17d): the helper's `look`, in StatCraft's names, and
    /// Stata's r(198) with StatCraft's message for a value asdoc does not
    /// take, before the command runs.
    #[test]
    fn page_setup_goes_to_the_helper() {
        let out = r("use d
asdoc sum x, landscape paper(B4_JIS) dfont(\"Arial\") table_layout(Fixed) table_align(centre) title_bold title_italic(0) fs_title(14) pagebreak
asdoc, text(a\\cr b) portrait pagebreak(after) save(a.rtf)
asdocx, row(A, 1) table_align(right)
bysort g: asdoc sum x, pagebreak(before)
asdoc reg y x, nest table_layout(autofit)
asdoc sum x, paper(a5)
asdoc sum x, landscape portrait
asdoc, text(a) pagebreak(now)
asdoc sum x, table_layout(wide)
asdoc sum x, table_align(middle)
asdoc sum x, title_bold(2)
asdoc sum x, fs_title(1639)
asdoc sum x, fs_title(big)
asdoc sum x");
        let at = |k: usize| out.get(k).cloned().unwrap_or_default();
        assert!(
            at(1).contains(
                "look = list(landscape = TRUE, paper = \"b4jis\", dfont = \"Arial\", layout = \"fixed\", align = \"center\", title_bold = TRUE, title_italic = FALSE, title_size = 14, pagebreak = \"before\")"
            ) && at(1).contains("stata_summarize("),
            "{out:?}"
        );
        assert!(
            at(2).contains("stata_ad_text_line(FALSE, ")
                && at(2).contains(", look = list(landscape = FALSE, pagebreak = \"after\"))"),
            "{out:?}"
        );
        assert!(
            at(3).contains("row = \"A, 1\"") && at(3).contains("look = list(align = \"right\")"),
            "{out:?}"
        );
        assert!(
            at(4).contains("by = stata_g$label, look = list(pagebreak = \"before\")"),
            "{out:?}"
        );
        assert!(
            at(5).contains("mode = \"nest\"")
                && at(5).contains("look = list(layout = \"autofit\")"),
            "{out:?}"
        );
        let stops = [
            "paper(a5) not allowed; use letter, legal, A3, A4 or B4JIS",
            "options landscape and portrait may not be combined",
            "pagebreak(now) not allowed; use before or after",
            "table_layout(wide) not allowed; use fixed, autofit or auto",
            "table_align(middle) not allowed; use left, center or right",
            "title_bold(2) not allowed; use 0 or 1",
            "fs_title(1639) not allowed; use a size in points",
            "fs_title(big) not allowed; use a size in points",
        ];
        for (k, why) in stops.iter().enumerate() {
            let line = at(6 + k);
            assert!(
                line.starts_with("stop(\"")
                    && line.contains(why)
                    && line.contains("(Stata: r(198))")
                    && !line.contains("stata_summarize"),
                "{why}: {out:?}"
            );
        }
        assert!(!at(14).contains("look"), "{out:?}");
    }

    /// Rules, saved defaults, resetfmt and collect (P2C.17g): the helper's
    /// `look` and calls, and StatCraft's messages for what it refuses.
    #[test]
    fn rules_and_saved_defaults_go_to_the_helper() {
        let out = r("use d
asdoc sum x, hlines(\"1, 3\") hlines_style(DOUBLE dotted) hrend_style(Thick) hrend_width(12)
asdocx resetfmt
asdocx collect on
asdocx sum x
asdocx collect off
asdocx sum x
asdocx setdefaults, fs(11) landscape c3_dec(2) hlines(1 2) format(%9.2f) dect
asdocx setdefaults
asdocx setdefaults, clear
asdocx setdefaults, title(x)
asdocx setdefaults, hrend_width(3)
asdoc sum x, hrend_width(76)
asdoc sum x, hlines(0)
asdoc sum x, hlines_style(single bogus)");
        let at = |k: usize| out.get(k).cloned().unwrap_or_default();
        assert!(
            at(1).contains(
                "look = list(hlines = c(1, 3), hlines_style = c(\"double\", \"dotted\"), hrend_style = \"thick\", hrend_width = 12)"
            ),
            "{out:?}"
        );
        assert!(at(2).contains("stata_ad_resetfmt()"), "{out:?}");
        assert!(at(3).contains("stata_ad_collect(TRUE)"), "{out:?}");
        assert!(at(5).contains("stata_ad_collect(FALSE)"), "{out:?}");
        // under collect the command runs quietly
        assert!(
            at(4) != at(6) && at(6).contains("stata_ad_cmd(TRUE"),
            "{out:?}"
        );
        assert!(
            at(7).contains(
                "stata_ad_setdefaults(list(list(key = \"fs\", shown = \"fs(11)\", value = list(fs = 11)), \
                 list(key = \"orient\", shown = \"landscape\", value = list(landscape = TRUE)), \
                 list(key = \"c3_dec\", shown = \"c3_dec(2)\", value = list(c3_dec = 2)), \
                 list(key = \"hlines\", shown = \"hlines(1 2)\", value = list(hlines = c(1, 2))), \
                 list(key = \"format\", shown = \"format(%9.2f)\", value = list(format = \"%9.2f\")), \
                 list(key = \"dect\", shown = \"dect\", value = list(dect = NA))))"
            ),
            "{out:?}"
        );
        assert!(at(8).contains("stata_ad_setdefaults(list())"), "{out:?}");
        assert!(
            at(9).contains("stata_ad_setdefaults(clear = TRUE)"),
            "{out:?}"
        );
        let stops = [
            "option title cannot be saved as a default; save page, text, number and border options",
            "hrend_width(3) not allowed; use a width from 4 to 75",
            "hrend_width(76) not allowed; use a width from 4 to 75",
            "hlines(0) not allowed; use row numbers such as \\\"1 2\\\"",
            "hlines_style(single bogus) not allowed; use Word border styles",
        ];
        for (k, why) in stops.iter().enumerate() {
            let line = at(10 + k);
            assert!(
                line.starts_with("stop(\"")
                    && line.contains(why)
                    && line.contains("(Stata: r(198))")
                    && !line.contains("stata_summarize")
                    && !line.contains("stata_ad_setdefaults"),
                "{why}: {out:?}"
            );
        }
    }

    /// Number rules (P2C.17e): `num` and `dect` for the helper, StatCraft's
    /// r(120) and r(198) before the command runs.
    #[test]
    fn number_rules_go_to_the_helper() {
        let out = r("use d
asdoc sum x, c3_dec(2.7) c4_tzok c2_disfmt(%9.4e) format( %12.2fc ) c5_dec(-1) c6_dec(99)
asdocx, text(a) format(%-9,3f) dect
asdoc reg y x, nest dect(4)
asdoc table g, c(mean x) format(%9.1f)
asdoc sum x, format(%9s)
asdoc sum x, c2_disfmt(%td)
asdoc sum x, c2_dec(two)
asdoc sum x, format(%0.2f)
asdoc sum x, format(%3.3f) c2_dec");
        let at = |k: usize| out.get(k).cloned().unwrap_or_default();
        assert!(
            at(1).contains(
                "num = list(c3_dec = 2, c4_tzok = TRUE, c2_disfmt = \"%9.4e\", format = \"%12.2fc\", c5_dec = 0, c6_dec = 20)"
            ) && at(1).contains("stata_summarize("),
            "{out:?}"
        );
        assert!(
            at(2).contains("stata_ad_text_line(TRUE, ")
                && at(2).contains(", num = list(format = \"%-9,3f\"), dect = NA)"),
            "{out:?}"
        );
        assert!(
            at(3).contains("mode = \"nest\"") && at(3).contains("dect = 4"),
            "{out:?}"
        );
        assert!(
            at(4).contains("stata_ad_t_table(") && at(4).contains("num = list(format = \"%9.1f\")"),
            "{out:?}"
        );
        let stops = [
            ("invalid %format %9s", "r(120)"),
            ("invalid %format %td", "r(120)"),
            ("option c2_dec() takes a whole number", "r(198)"),
            ("invalid %format %0.2f", "r(120)"),
            ("invalid %format %3.3f", "r(120)"),
        ];
        for (k, (why, rc)) in stops.iter().enumerate() {
            let line = at(5 + k);
            assert!(
                line.starts_with("stop(\"")
                    && line.contains(why)
                    && line.contains(&format!("(Stata: {rc})"))
                    && !line.contains("stata_summarize"),
                "{why}: {out:?}"
            );
        }
        for (f, ok) in [
            ("%9.3f", true),
            ("%-12.2fc", true),
            ("%09.0g", true),
            ("%9,2f", true),
            ("%10.4e", true),
            ("%12.3gc", true),
            ("%9.3ec", false),
            ("%~9.2f", false),
            ("%9f", false),
            ("%9.f", false),
            ("%2046.2f", false),
            ("%9.9f", false),
            ("%1.0f", true),
            ("9.2f", false),
            ("%9s", false),
        ] {
            assert_eq!(number_format(f), ok, "{f}");
        }
    }

    #[test]
    fn reads_options_as_statcraft_does() {
        let o = options("by(g) save(a) stat(mean) star(.05) sig notes(n) eform eform(OR) c3_dec(2) format(%9.2f) format");
        let summarize: Vec<bool> = o.iter().map(|x| own(x, "summarize", false)).collect();
        assert_eq!(
            summarize,
            vec![true, true, true, false, false, true, true, false, true, true, false]
        );
        assert!(!own(&o[0], "ttest", false));
        assert!(o.iter().all(|x| own(x, "table", false)));
        assert!(column_option("c12_tzok") && !column_option("c0_dec") && !column_option("cnames"));
    }

    #[test]
    fn reads_the_line_as_statcraft_does() {
        assert_eq!(after_word("asdoc, text(a)", "asdoc"), ", text(a)");
        assert_eq!(
            after_word("quietly asdocx , text(a)", "asdocx"),
            " , text(a)"
        );
        assert_eq!(mend(", text(Results (n"), ", text(Results (n))");
        assert_eq!(mend(", text(\"a b"), ", text(\"a b\")");
        assert_eq!(mend(", text(done) fs(3)"), ", text(done) fs(3)");
        let (main, opts) = split_at_comma(" , text(a, b) save(x.docx)");
        assert_eq!(main.trim(), "");
        assert_eq!(opts.as_deref(), Some(" text(a, b) save(x.docx)"));
        assert!(is_subcommand("setdefaults"));
        assert!(is_subcommand("collect ON"));
        assert!(!is_subcommand("sum x"));
        let o = options("title h3 heading9 h10 title(x) h");
        let styles: Vec<bool> = o.iter().map(is_style).collect();
        assert_eq!(styles, vec![true, true, true, false, false, false]);
        assert_eq!(
            font_name(Some(" \"Arial\" ".into())).as_deref(),
            Some("Arial")
        );
        assert_eq!(font_name(Some("\"\"".into())), None);
    }

    /// P2C.17i: a graph command draws its graph, then the helper puts it in
    /// the document; `width()` and `height()` are asdoc's; a command that
    /// draws nothing is refused.
    #[test]
    fn graphs_go_to_the_helper() {
        let out = r("use d
asdocx scatter y x, width(400) height(300) save(g.docx)
asdoc histogram y, width(300) cmd
asdoc graph bar y, over(g)
asdoc graph export a.png
asdoc tw line y x, hide");
        let at = |k: usize| out.get(k).cloned().unwrap_or_default();
        assert!(at(1).contains("stata_graph <-"), "{out:?}");
        assert!(
            at(1).contains("picture = list(width = \"400\", height = \"300\")"),
            "{out:?}"
        );
        // histogram's own width() is not given: the size is asdoc's
        assert!(!at(2).contains("width = 300"), "{out:?}");
        assert!(
            at(2).contains("picture = list(width = \"300\", height = NULL)")
                && at(2).contains("cmd = "),
            "{out:?}"
        );
        assert!(
            at(3).contains("picture = list(width = NULL, height = NULL)"),
            "{out:?}"
        );
        assert!(at(4).starts_with("NOT: "), "{out:?}");
        // hide: drawn quietly, still put in the document
        assert!(
            at(5).contains("picture = ") && !at(5).contains("print(stata_graph)"),
            "{out:?}"
        );
        assert!(draws_graph("graph twoway scatter y x"));
        assert!(draws_graph("sts graph, by(g)"));
        assert!(!draws_graph("graph export a.png"));
        assert!(!draws_graph("summarize x"));
    }
}
