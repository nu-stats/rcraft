//! P2B.3: Stata's data commands in R.
//!
//! A do-file read by [`crate::reader`] is translated command by command into R
//! that works on one data frame at a time, the way Stata works on the data in
//! memory: `use study.dta` makes `study`, and the commands after it change
//! `study` (dplyr for rows and columns, haven for Stata files and labels, readr
//! and readxl for text and Excel files, tidyr for `reshape`).
//!
//! As with expressions ([`crate::expr_r`]), nothing is guessed. A command (or
//! an option) that R cannot do the same way is not translated and says why;
//! where the R is right but differs in a detail, a caveat says so. The rules
//! followed are Stata's documented ones as StatCraft implements them (checked
//! there against Stata's own output), for example:
//!
//! - `generate` stores a float unless told otherwise, so `gen x = 0.1` holds
//!   0.100000001490116; the translation rounds to float the same way.
//! - Rows that an `if` leaves out get a missing value (`.` or `""`).
//! - A string variable's missing value is `""`, never `NA`.
//! - `drop if` drops rows where the condition is true, and a missing value
//!   counts as true.
//!
//! The data frame's columns are not known when translating (the file is read
//! only when the R runs), so variable types are tracked where the do-file
//! itself makes them (`generate` of text, `encode`, `tostring`) and are
//! otherwise taken as numbers. Abbreviated variable names cannot be resolved
//! without the data and are taken as written.

mod alpha;
mod anova;
mod anovaplot;
mod areg;
mod arima;
mod asdoc;
mod betareg;
mod boxcox;
mod censored;
mod center;
mod centile;
mod ci;
mod cii;
mod clogit;
mod cluster2;
mod cm;
mod codebook;
mod coefplot;
mod contract;
mod cut;
mod dates;
mod descr;
mod distinct;
mod dyndoc;
mod eclass;
mod epitab;
mod estat;
mod estpost;
mod esttab;
mod esttab_matrix;
mod esttable;
mod factor;
mod filefilter;
mod files;
mod frac;
mod framelink;
mod frames;
mod fre;
mod glm;
mod graph;
mod icc;
mod infer;
mod iv;
mod ivprobit;
mod kap;
mod lasso;
mod lpoly;
mod lroc;
mod lsfam;
mod margins;
mod matrices;
mod meanest;
mod medeff;
mod meta;
mod mexpr;
mod mhodds;
mod ml;
mod model;
mod more;
mod multi;
mod mvtest;
mod namecheck;
mod natscale;
mod nestreg;
mod nl;
mod nlcom;
mod nlsur;
mod npregress;
mod oneway;
mod outfiles;
mod outreg;
mod outreg2;
mod parmest;
mod pca;
mod pdslasso;
mod permute;
mod permute_run;
mod post;
mod postest;
mod postfile;
mod power;
mod prtest;
mod putdoc;
mod putexcel;
mod pwmean;
mod qreg;
mod random;
mod rangestat;
mod ranktests;
mod rawread;
mod reghdfe;
mod resample;
mod returned;
mod revrs;
mod robreg;
mod rotate;
mod rowcol;
mod rreg;
mod scalars;
mod sdtest;
mod sktest;
mod snapshot;
mod spatial;
mod spost;
mod sspace;
mod st;
mod stats;
mod statsby;
mod stepwise;
mod streg;
mod suest;
mod sureg;
mod survival;
mod survwgt;
mod svy;
mod svydesc;
mod svydesign;
mod table;
mod tables;
mod tabm;
mod tabpct;
mod tabstat;
mod tabsum;
mod testparm;
mod tetrachoric;
mod ts;
mod tsreg;
mod tstests;
mod ttest;
mod unique;
mod weights;
mod winsor;
mod winsor2;
mod xi;
mod xport;
mod xt;
mod xtdpd;
mod xtregar;
mod xtsum;
mod xtunitroot;
mod zcount;

use std::collections::{BTreeMap, BTreeSet};

use crate::expr_r::{self, r_name, r_number, r_text, Kind, Untranslated, Use};
use crate::lang::syntax::Opt;
use crate::reader::{Command, Item, Opener, Prefix, Program, Span};

pub use permute::plan as resample_plan;

/// How a Stata line starts in the R script, as a comment above its R.
pub const STATA_COMMENT: &str = "# Stata: ";

/// R for one Stata command.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RCode {
    /// One or more lines of R; empty when the command has nothing to do in R.
    pub code: String,
    /// Details the R does not keep, in words.
    pub caveats: Vec<String>,
    /// R packages the code calls (offered through the Packages window).
    pub packages: Vec<&'static str>,
}

/// One line of the do-file and what it became.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub span: Span,
    /// The Stata line as read.
    pub stata: String,
    pub result: Result<RCode, Untranslated>,
}

/// A whole do-file in R.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Translation {
    /// Small R functions the lines below call (defined once, first).
    pub helpers: Vec<String>,
    pub lines: Vec<Line>,
    /// The R name of the data in memory after the last line, if any.
    pub data: Option<String>,
    /// The value-label sets defined by then.
    pub value_labels: Vec<String>,
    /// The packages `ssc install` asked for, in order (P2B.11).
    pub ssc: Vec<String>,
}

impl Line {
    /// This line in the R script: the Stata as a comment, then its R and its
    /// notes (or the reason it was not translated).
    pub fn script(&self) -> String {
        let mut out = format!("{STATA_COMMENT}{}\n", self.stata.replace('\n', " "));
        match &self.result {
            Ok(r) => {
                if !r.code.is_empty() {
                    out.push_str(&r.code);
                    out.push('\n');
                }
                for c in &r.caveats {
                    out.push_str(&format!("#   note: {}\n", c.replace('\n', "\n#   ")));
                }
            }
            Err(e) => out.push_str(&format!("#   not translated: {}\n", e.reason)),
        }
        out
    }
}

impl Translation {
    /// The R script: the helpers, then each Stata line as a comment followed by
    /// its R (or the reason it was not translated).
    pub fn script(&self) -> String {
        let mut out = String::new();
        for h in &self.helpers {
            out.push_str(h);
            out.push('\n');
        }
        if !self.helpers.is_empty() {
            out.push('\n');
        }
        for l in &self.lines {
            out.push_str(&l.script());
        }
        out
    }

    /// The R packages the script needs, each once.
    pub fn packages(&self) -> Vec<&'static str> {
        let mut set = BTreeSet::new();
        for l in &self.lines {
            if let Ok(r) = &l.result {
                set.extend(r.packages.iter().copied());
            }
        }
        set.into_iter().collect()
    }
}

/// Translates every command of `program`, in order, as written: blocks
/// (`foreach`, `forvalues`, `if`, `program`, ...) and macros are not run
/// here. [`crate::dofile`] runs those and hands [`Translator`] the commands
/// one by one.
pub fn translate(program: &Program) -> Translation {
    let mut t = Translator::new();
    let mut lines = Vec::new();
    for item in &program.items {
        match item {
            Item::Command(c) => lines.push(t.command(c)),
            Item::Group(g) => lines.push(t.refused(
                g.span,
                opener_text(&g.opener),
                "loops, if blocks and programs are run by the do-file runner (crate::dofile), not here",
            )),
            Item::Problem(p) => lines.push(t.refused(
                p.span,
                String::new(),
                format!("the do-file reader could not read this line: {}", p.message),
            )),
        }
    }
    t.finish(lines)
}

/// The translator, a command at a time (P2C): what a command means depends
/// on the ones before it (the data in memory, the model that left e(), the
/// scalars), so it keeps that as it goes down the do-file.
#[derive(Clone, Default)]
pub struct Translator {
    s: Session,
}

/// R that prints the value of a Stata expression, as `local name = exp` and
/// `if exp {` need it when the do-file runs (P2C).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueCode {
    pub code: String,
    /// The value is text: what R prints is kept as it is. A number is printed
    /// in %18.0g, to be trimmed, which is how Stata keeps it in a macro.
    pub text: bool,
}

impl Translator {
    pub fn new() -> Translator {
        Translator::default()
    }

    /// A dry run: the data in memory when the do-file starts is the caller's
    /// (a do-file run from another one) or the session's, which only the run
    /// knows; lines that need it before a `use`, `import` or `clear` wait for it.
    pub fn start_data_unknown(&mut self) {
        self.s.data_lost = Some(format!(
            "the data in memory when the do-file starts (its caller's, when another do-file runs it) is {}",
            crate::dofile::KNOWN_WHEN_RUN
        ));
    }

    /// The session starts with this R data frame in memory (opened outside
    /// Stata: File > Use my file, the Data window, R code). Nothing else is
    /// known of it, so its variables are read from R when a line runs.
    pub fn start_with_data(&mut self, name: &str) {
        self.s.data = Some(r_name(name));
        self.s.data_lost = None;
    }

    /// The next command.
    pub fn command(&mut self, c: &Command) -> Line {
        let result = self.s.command(c);
        if let Err(e) = &result {
            self.s.not_translated(&c.text, &e.reason);
        }
        if c.prefixes.contains(&Prefix::Capture) {
            self.s.rc_lost = result.as_ref().err().map(|_| {
                format!(
                    "_rc is not known: the line under capture before it was not translated ({})",
                    c.text.trim()
                )
            });
        }
        Line {
            span: c.span,
            stata: c.text.clone(),
            result,
        }
    }

    /// `_rc` is no longer known, for the reason given.
    pub fn lose_rc(&mut self, why: String) {
        self.s.rc_lost = Some(why);
    }

    /// For `use file`: the R that prints the `xtset` or `tsset` settings Stata
    /// saved in the .dta (panel, time and delta, by tabs; nothing when none),
    /// when this do-file did not save the file itself. Stata puts them back
    /// when it reads the file.
    /// For `xi`: the R that prints the levels of its factor variables, which only R knows.
    pub fn xi_question(&self, c: &Command) -> Option<String> {
        self.s.xi_question(c)
    }

    /// What R printed for [`Translator::xi_question`], or None when it could not say.
    pub fn xi_answer(&mut self, text: Result<String, String>) {
        self.s.xi_plan = Some(match text {
            Ok(t) => t,
            Err(why) => format!("\u{1}{why}"),
        });
    }

    pub fn saved_ts_question(&self, c: &Command) -> Option<String> {
        // `use varlist using f` may leave the panel or time out
        if c.name != "use" || c.using.is_some() || c.parts.main.trim().is_empty() {
            return None;
        }
        let path = file_name(&c.parts.main, "dta");
        if self.s.saved.contains_key(&self.s.file_key(&path)) {
            return None;
        }
        Some(format!(
            "cat(local({{\n{}\nstata_dta_ts({})\n}}))",
            ts::DTA_TS_READER,
            r_text(&path)
        ))
    }

    /// `input`, with the data lines that follow it up to `end`.
    pub fn input(&mut self, c: &Command, lines: &[String]) -> Line {
        self.s.input_lines = Some(lines.to_vec());
        let line = self.command(c);
        self.s.input_lines = None;
        line
    }

    /// A line Stata runs that is not translated, for a reason found before
    /// the translator saw it (a macro whose value is not known, a loop over
    /// variables only the data name). What it may have changed is not known,
    /// so the data, e() and r() before it are no longer relied on; only a
    /// `display` is known to leave them alone.
    pub fn refused(&mut self, span: Span, stata: String, reason: impl Into<String>) -> Line {
        let reason = reason.into();
        let word = stata.split_whitespace().next().unwrap_or("");
        let display = word.len() >= 2 && "display".starts_with(word);
        if word.len() >= 3 && "capture".starts_with(word) {
            self.s.rc_lost = Some(format!(
                "_rc is not known: the line under capture before it was not translated ({})",
                stata.trim()
            ));
        }
        self.s.not_translated(&stata, &reason);
        if !display {
            let why = format!("a line before it was not translated: {}", stata.trim());
            self.s.rows_unknown();
            self.s.e_ret = returned::Returned::Lost(why.clone());
            self.s.r_ret = returned::Returned::Lost(why);
        }
        Line {
            span,
            stata,
            result: Err(no(reason)),
        }
    }

    /// R that prints the value of `exp` by Stata's display rules (a variable
    /// stands for its first row). Worked out on a copy, so the do-file's
    /// state is left as it was; the helpers it calls are kept.
    pub fn value_code(&mut self, exp: &str) -> Result<ValueCode, Untranslated> {
        let (code, copy, text) = match self.trial(&format!("display %18.0g ({exp})")) {
            Ok((r, copy)) => (r.code, copy, false),
            Err(first) if first.reason.contains("given text") => {
                let (r, copy) = self.trial(&format!("display ({exp})"))?;
                (r.code, copy, true)
            }
            Err(e) => return Err(e),
        };
        self.s.helpers.extend(copy.s.helpers.iter().copied());
        Ok(ValueCode { code, text })
    }

    /// R that prints what `display rest` prints, which `local x : display
    /// rest` keeps as it is.
    pub fn display_code(&mut self, rest: &str) -> Result<ValueCode, Untranslated> {
        let (r, copy) = self.trial(&format!("display {rest}"))?;
        self.s.helpers.extend(copy.s.helpers.iter().copied());
        Ok(ValueCode {
            code: r.code,
            text: true,
        })
    }

    /// A line of RCraft's own R (the pieces of a dyntext document), with
    /// the helpers and packages it calls. It changes nothing the translator
    /// follows.
    pub fn own_line(
        &mut self,
        span: Span,
        stata: String,
        code: String,
        helpers: &[&'static str],
        packages: &[&'static str],
    ) -> Line {
        self.s.helpers.extend(helpers.iter().copied());
        Line {
            span,
            stata,
            result: Ok(RCode {
                code,
                caveats: Vec::new(),
                packages: packages.to_vec(),
            }),
        }
    }

    /// A helper R needs before it is asked something that calls it.
    pub fn need_helper(&mut self, name: &'static str) {
        self.s.helpers.insert(name);
    }

    /// Whether a graph was drawn earlier in the do-file (`dd_graph` exports it).
    pub fn graph_drawn(&self) -> bool {
        self.s.graph_drawn
    }

    /// `line` translated on a copy of this translator.
    fn trial(&self, line: &str) -> Result<(RCode, Translator), Untranslated> {
        let mut copy = self.clone();
        let program = crate::reader::read(line);
        match program.items.as_slice() {
            [Item::Command(c)] => copy.s.command(c).map(|r| (r, copy)),
            _ => Err(no("Stata would not read this expression")),
        }
    }

    /// The R name of the data in memory, if there is any.
    /// The command whose results r() holds now, when the translator knows them.
    pub fn r_from(&self) -> Option<&str> {
        match &self.s.r_ret {
            returned::Returned::Kept { cmd, .. } | returned::Returned::Program { cmd, .. } => {
                Some(cmd.as_str())
            }
            _ => None,
        }
    }

    pub fn data(&self) -> Option<&str> {
        self.s.data.as_deref()
    }

    /// Why the characteristics R holds are not Stata's, if they are not (a
    /// command rebuilt the data, or a char or notes line was not translated).
    pub fn chars_unknown(&self) -> Option<&str> {
        self.s.chars_lost.as_deref()
    }

    /// Whether `tsset`, `xtset`, `stset`, `svyset` or `fvset` ran: Stata keeps
    /// characteristics of its own then (named with a leading underscore),
    /// which R does not hold.
    pub fn chars_reserved(&self) -> bool {
        self.s.chars_reserved_now()
    }

    /// The text a value label set the do-file defined gives `value`: the
    /// value itself when the set has no text for it (as `: label set #`);
    /// `None` when the do-file did not define the set.
    pub fn label_text(&self, set: &str, value: f64) -> Option<String> {
        let pairs = self.s.label_sets.get(set)?;
        Some(
            pairs
                .iter()
                .find(|(v, _)| *v == value)
                .map(|(_, t)| t.clone())
                .unwrap_or_else(|| crate::dofile::stata_g(value, 18)),
        )
    }

    /// The helpers the lines so far call: each one's name and its R.
    pub fn helpers(&self) -> Vec<(&'static str, &'static str)> {
        self.s
            .helpers
            .iter()
            .map(|h| (*h, helper_code(h)))
            .collect()
    }

    /// The R of a helper an expression asks for (`RExpr::helpers`).
    pub fn helper_r(name: &str) -> &'static str {
        helper_code(name)
    }

    /// The translation of `lines`, which this translator made, in order.
    pub fn finish(self, lines: Vec<Line>) -> Translation {
        let s = self.s;
        Translation {
            helpers: s
                .helpers
                .iter()
                .map(|h| helper_code(h).to_string())
                .collect(),
            lines,
            data: s.data.clone(),
            value_labels: s.label_sets.keys().cloned().collect(),
            ssc: s.ssc.clone(),
        }
    }
}

fn opener_text(o: &Opener) -> String {
    match o {
        Opener::Foreach { name, .. } => format!("foreach {name} ..."),
        Opener::Forvalues { name, range } => format!("forvalues {name} = {range}"),
        Opener::While { condition } => format!("while {condition}"),
        Opener::If { condition } => format!("if {condition}"),
        Opener::Prefixed => "{".into(),
        Opener::Frame { name } => format!("frame {name}"),
        Opener::Program { name, .. } => format!("program {name}"),
        Opener::Raw { kind, header, .. } => format!("{kind} {header}"),
    }
}

/// The commands a `by` prefix runs group by group (data commands have their
/// own `by`, through `dplyr::group_by`).
const BY_EACH: &[&str] = &[
    "summarize",
    "tabulate",
    "tab1",
    "tab2",
    "correlate",
    "pwcorr",
    "ttest",
    "regress",
    "logit",
    "probit",
    "poisson",
    "nbreg",
    "ologit",
    "oprobit",
    "mlogit",
    "anova",
    "xtreg",
    "ivregress",
];

/// The commands that take weights here; each reads `c.parts.weight` itself
/// (collapse refuses them in its own words).
const WEIGHTED: &[&str] = &[
    "cnsreg",
    "lpoly",
    "logistic",
    "sureg",
    "areg",
    "qreg",
    "nlsur",
    "_rcraft_nlsur_fit",
    "_rcraft_nlsur_begin",
    "tobit",
    "intreg",
    "truncreg",
    "cloglog",
    "hetprobit",
    "heckman",
    "fracreg",
    "betareg",
    "boxcox",
    "zip",
    "zinb",
    "tpoisson",
    "tnbreg",
    "ztp",
    "ztnb",
    "mvreg",
    "ltable",
    "dfuller",
    "pperron",
    "dfgls",
    "corrgram",
    "wntestq",
    "xtunitroot",
    "varsoc",
    "compare",
    "glm",
    "clonevar",
    "pctile",
    "cumul",
    "pcorr",
    "robvar",
    "bitest",
    "swilk",
    "pwmean",
    "xtdescribe",
    "xtsum",
    "xttab",
    "tsreport",
    "tsappend",
    "expandcl",
    "fillin",
    "mvdecode",
    "mvencode",
    "table",
    "center",
    "contract",
    "svyset",
    "collapse",
    "summarize",
    "ci",
    "kap",
    "icc",
    "mhodds",
    "lroc",
    "tabodds",
    "tetrachoric",
    "sktest",
    "oneway",
    "tabstat",
    "tabulate",
    "tab1",
    "tab2",
    "correlate",
    "pwcorr",
    "regress",
    "logit",
    "probit",
    "poisson",
    "nbreg",
    "ologit",
    "oprobit",
    "mlogit",
    "mean",
    "total",
    "proportion",
    "prop",
    "ratio",
];

/// Commands besides the models whose tables cut long names (to be unique among the
/// data's variables, as Stata 19 cuts them).
const NAME_TABLES: &[&str] = &[
    "summarize",
    "pwcorr",
    "matrix",
    "ereturn",
    "medeff",
    "centile",
    "ci",
    "nlcom",
    "sktest",
    "tabstat",
    "lincom",
    "mean",
    "total",
    "proportion",
    "prop",
    "ratio",
];

/// The commands that fit a model.
const MODELS: &[&str] = &[
    "areg",
    "xtregar",
    "ivprobit",
    "nlsur",
    "_rcraft_nlsur_fit",
    "npregress",
    "xtabond",
    "xtdpdsys",
    "xtdpd",
    "dsregress",
    "poregress",
    "xporegress",
    "dslogit",
    "pologit",
    "xpologit",
    "dspoisson",
    "popoisson",
    "xpopoisson",
    "lasso",
    "elasticnet",
    "sqrtlasso",
    "glm",
    "svy",
    "asclogit",
    "cluster2",
    "stcox",
    "clogit",
    "robreg",
    "reghdfe",
    "regress",
    "logit",
    "logistic",
    "probit",
    "poisson",
    "nbreg",
    "ologit",
    "oprobit",
    "mlogit",
    "anova",
    "xtreg",
    "ivregress",
    "tobit",
    "intreg",
    "truncreg",
    "cloglog",
    "hetprobit",
    "heckman",
];

/// Commands that leave the values of existing variables and the set of rows
/// as they were (a new variable, a new order or a label does not matter to
/// `margins`). Anything else may have changed the data.
/// How a line refused for a lost variable says so.
const LOST_VAR: &str = "is not known here: the line that makes it was not translated";

/// The variables a command changes in place, by its `inplace` or `replace`
/// option (`center x, inplace`, `winsor2 x, replace`): when it is not
/// translated their values are not known after it. A `replace` that
/// overwrites a file says nothing about the variables.
fn in_place_vars(c: &Command) -> Vec<String> {
    let opts = Opts(&c.options);
    let writes_file = c.using.is_some()
        || c.options.iter().any(|o| o.is("saving", 3))
        || matches!(
            c.name.as_str(),
            "save"
                | "saveold"
                | "export"
                | "outsheet"
                | "graph"
                | "esttab"
                | "estout"
                | "outreg"
                | "outreg2"
                | "putexcel"
                | "log"
                | "cmdlog"
                | "copy"
                | "estimates"
                | "eststo"
                | "estadd"
                | "label"
                | "notes"
                | "note"
                | "translate"
                | "file"
                | "postfile"
                | "parmest"
                | "coefplot"
                | "marginsplot"
        );
    let in_place = opts.has("inplace", 5) || (opts.has("replace", 7) && !writes_file);
    if !in_place {
        return Vec::new();
    }
    c.parts
        .main
        .split_whitespace()
        .filter(|w| is_name(w))
        .map(str::to_string)
        .collect()
}

/// The variables (or scalar) a generate, egen, predict, replace or scalar line
/// makes or changes.
fn new_vars(c: &Command) -> Vec<String> {
    let main = c.parts.main.split('=').next().unwrap_or("");
    let mut words: Vec<&str> = main.split_whitespace().collect();
    if words.first().is_some_and(|w| storage(w).is_some()) {
        words.remove(0);
    }
    match c.name.as_str() {
        "generate" | "egen" => words
            .first()
            .map(|w| vec![w.to_string()])
            .unwrap_or_default(),
        "clonevar" => words
            .first()
            .map(|w| vec![w.to_string()])
            .unwrap_or_default(),
        "predict" => words.iter().map(|w| w.to_string()).collect(),
        // scalar [define] name = exp
        "scalar" if c.parts.main.contains('=') => words
            .iter()
            .find(|w| !matches!(**w, "define" | "scalar"))
            .map(|w| vec![w.to_string()])
            .unwrap_or_default(),
        // its values after a replace that did not run are not known either
        "replace" => words
            .first()
            .map(|w| vec![w.to_string()])
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Commands that replace the data in memory or change its rows; when one is
/// not translated, the lines after it cannot know the data.
const REPLACE_DATA: &[&str] = &[
    "append",
    "bsample",
    "collapse",
    "contract",
    "cross",
    "cwf",
    "drop",
    "duplicates",
    "expand",
    "fillin",
    "frame",
    "frames",
    "gsort",
    "import",
    "infile",
    "infix",
    "input",
    "insheet",
    "joinby",
    "keep",
    "merge",
    "reshape",
    "restore",
    "sample",
    "set",
    "sort",
    "stack",
    "sysuse",
    "use",
    "webuse",
    "xpose",
];

/// Options of every model that change only how Stata's table looks, with the
/// shortest form Stata 19 takes of each.
const DISPLAY_OPTIONS: &[(&str, usize)] = &[
    ("baselevels", 4),
    ("allbaselevels", 7),
    ("noomitted", 6),
    ("vsquish", 7),
    ("noemptycells", 7),
    ("nofvlabel", 7),
    ("cformat", 2),
    ("pformat", 2),
    ("sformat", 2),
    ("nolstretch", 6),
    ("fvwrap", 6),
    ("fvwrapon", 8),
    ("noci", 4),
    ("nopvalues", 9),
    ("noheader", 8),
    ("notable", 7),
    ("coeflegend", 5),
];

/// And those of `margins`: `asobserved` is its default.
const MARGINS_DISPLAY: &[(&str, usize)] = &[("asobserved", 5), ("noatlegend", 10)];

/// Commands that, translated or not, change neither the data nor its rows nor
/// e(): they write a table or a file, or look something up.
const HARMLESS: &[&str] = &[
    "char",
    "notes",
    "note",
    "labelbook",
    "compare",
    "ds",
    "lookfor",
    "misstable",
    "markdown",
    "putdocx",
    "putpdf",
    "putexcel",
    "outreg",
    "frmttable",
    "which",
    "_rcraft_fail",
    "mkdir",
    "rmdir",
    "outsheet",
    "outfile",
];

const LEAVE_DATA_ALONE: &[&str] = &[
    // the command in an asdoc line is kept track of as a line of its own
    "asdoc",
    "asdocx",
    "distinct",
    "listcoef",
    "fitstat",
    "mtable",
    "mchange",
    "mgen",
    "svyset",
    "svydescribe",
    "xtunitroot",
    "varsoc",
    "dfuller",
    "pperron",
    "dfgls",
    "corrgram",
    "wntestq",
    "char",
    "notes",
    "note",
    "labelbook",
    "compare",
    "ds",
    "lookfor",
    "misstable",
    "markdown",
    "putdocx",
    "putpdf",
    "spmatrix",
    "type",
    "_rcraft_fail",
    "filefilter",
    "mkdir",
    "rmdir",
    "outsheet",
    "outfile",
    "mata",
    "outreg",
    "frmttable",
    "which",
    "query",
    "putexcel",
    "estpost",
    "codebook",
    "grstyle",
    "compress",
    "suest",
    "ereturn",
    "return",
    "display",
    "matrix",
    "parmest",
    "fre",
    "outreg2",
    "eststo",
    "estadd",
    "tsset",
    "xtset",
    "estimates",
    "assert",
    "erase",
    "rm",
    "fvset",
    "anovaplot",
    "histogram",
    "kdensity",
    "lpoly",
    "qnorm",
    "pnorm",
    "rvfplot",
    "avplot",
    "screeplot",
    "scatter",
    "line",
    "connected",
    "twoway",
    "graph",
    "summarize",
    "preserve",
    "_rcraft_program_begin",
    "_rcraft_program_end",
    "tabulate",
    "correlate",
    "tab1",
    "tab2",
    "pwcorr",
    "ttest",
    "list",
    "describe",
    "count",
    "levelsof",
    "test",
    "lincom",
    "estat",
    "lroc",
    "margins",
    "contrast",
    "hausman",
    "lrtest",
    "pwcompare",
    "predict",
    "generate",
    "sort",
    "gsort",
    "order",
    "label",
    "set",
    "version",
    "save",
    "saveold",
];

fn no(reason: impl Into<String>) -> Untranslated {
    Untranslated {
        reason: reason.into(),
        stata_rc: None,
    }
}

/// `import delimited`'s reading: a line that is empty is skipped, as in Stata, but
/// one of delimiters alone is a row of missing values (readr would skip both).
/// A column's type comes from every row, as Stata 19 scans the whole file (a
/// column of numbers with "NA" at row 6,583 is a string); readr would look at
/// the first 1,000 and make the late text missing.
const READ_DELIM_HELPER: &str = r#"stata_read_delim <- function(file, ..., guess_max = NULL) {
  lines <- readLines(file, warn = FALSE, encoding = "UTF-8")
  # without encoding(), Stata 19 takes ICU's guess (the most confident; of a tie, the
  # last ICU lists), says so, and reads the file in it; stringi has the same detector.
  # Without stringi a file that is not UTF-8 is read as Latin-1 and nothing is said.
  if (!"locale" %in% names(list(...))) {
    enc <- NULL
    if (requireNamespace("stringi", quietly = TRUE)) {
      r <- tryCatch(stringi::stri_enc_detect(readBin(file, "raw", file.size(file)))[[1]], error = function(e) NULL)
      if (!is.null(r) && NROW(r) > 0 && !anyNA(r$Confidence)) {
        enc <- utils::tail(r$Encoding[r$Confidence == max(r$Confidence)], 1)
        cat("(encoding automatically selected: ", enc, ")\n", sep = "")
      }
    }
    if (!all(validUTF8(lines)) || (!is.null(enc) && enc != "UTF-8")) {
      raw <- readLines(file, warn = FALSE)
      got <- if (!is.null(enc) && enc != "UTF-8") suppressWarnings(iconv(raw, from = enc, to = "UTF-8")) else NULL
      if (is.null(got) || anyNA(got)) got <- iconv(raw, from = "latin1", to = "UTF-8")
      lines <- got
    }
  }
  lines <- lines[nzchar(sub("\r$", "", lines))]
  if (is.null(guess_max)) guess_max <- max(1000, length(lines))
  args <- list(...)
  if (!"delim" %in% names(args)) {
    # Stata finds a comma or a tab itself; a file of one column has neither
    head <- if (length(lines)) lines[1] else ""
    tabs <- lengths(regmatches(head, gregexpr("\t", head, fixed = TRUE)))
    commas <- lengths(regmatches(head, gregexpr(",", head, fixed = TRUE)))
    args$delim <- if (tabs > commas) "\t" else ","
  }
  text <- I(paste0(lines, collapse = "\n"))
  rd <- function(a) do.call(readr::read_delim, c(list(text), a, list(guess_max = guess_max, skip_empty_rows = FALSE)))
  if (!"col_names" %in% names(args) && length(lines) > 1) {
    # without varnames(), Stata 19 takes the first row as names only when some column is
    # numeric on every later row and not on the first; else that row is data and the
    # variables are v1, v2, ... (probed)
    a <- args
    a$col_names <- FALSE
    a$col_types <- readr::cols(.default = "c")
    cells <- as.data.frame(rd(a))
    num <- function(v) grepl("^[+-]?([0-9]+[.]?[0-9]*|[.][0-9]+)([eE][+-]?[0-9]+)?$", trimws(v))
    named <- any(vapply(cells, function(v) {
      rest <- v[-1]
      rest <- rest[!is.na(rest) & nzchar(trimws(rest))]
      length(rest) > 0 && all(num(rest)) && !(is.na(v[1]) || num(v[1]))
    }, TRUE))
    if (!named) {
      args$col_names <- FALSE
      out <- rd(args)
      return(stats::setNames(out, paste0("v", seq_along(out))))
    }
  }
  rd(args)
}"#;

/// R's version of Stata's float storage: a double rounded to the nearest
/// single-precision value, missing kept as it is (`.a` to `.z` too, as a
/// copy into a float keeps them in Stata 19); too large for a float is `.`.
const FLOAT_HELPER: &str = "stata_float <- function(x) {\n  x <- as.numeric(x)\n  y <- readBin(writeBin(x, raw(), size = 4), \"double\", size = 4, n = length(x))\n  y[!is.finite(y)] <- NA\n  y[is.na(x)] <- x[is.na(x)]\n  y\n}";

/// What replace and generate say (Stata 19): `(7 real changes made)`, `(1
/// real change made, 1 to missing)` (numbers only; `.` to `.a` is a change),
/// `(6 missing values generated)`. replace counts in the mutate itself, a
/// group at a time, so a `by` that sorts the rows counts the same.
const CHANGES_HELPER: &str = r#"stata_changes <- new.env()
stata_changes$n <- 0
stata_changes$m <- 0
stata_chg <- function(old, new) {
  new <- rep_len(new, length(old))
  # the variable keeps its label and display format, as Stata's replace keeps them
  for (a in c("label", "format.stata")) {
    v <- attr(old, a, exact = TRUE)
    if (!is.null(v) && is.null(attr(new, a, exact = TRUE))) attr(new, a) <- v
  }
  if (is.character(old) || is.character(new)) {
    o <- ifelse(is.na(old), "", as.character(old))
    v <- ifelse(is.na(new), "", as.character(new))
    stata_changes$n <- stata_changes$n + sum(o != v)
    stata_changes$text <- TRUE
    return(new)
  }
  # which missing value each is (haven tags .a to .z), . for all when the tags are not there
  mvk <- function(x) if (anyNA(x) && requireNamespace("haven", quietly = TRUE)) stata_mv(x) else as.numeric(is.na(x))
  ko <- mvk(old)
  kn <- mvk(new)
  ch <- (ko != kn) | (ko == 0 & kn == 0 & as.numeric(old) != as.numeric(new))
  stata_changes$n <- stata_changes$n + sum(ch)
  stata_changes$m <- stata_changes$m + sum(ch & kn > 0)
  new
}
stata_chg_note <- function(show = TRUE) {
  n <- stata_changes$n
  m <- stata_changes$m
  text <- isTRUE(stata_changes$text)
  stata_changes$n <- 0
  stata_changes$m <- 0
  stata_changes$text <- NULL
  if (show) cat("(", format(n, big.mark = ",", scientific = FALSE), if (n == 1) " real change made" else " real changes made",
      if (!text && m > 0) paste0(", ", format(m, big.mark = ",", scientific = FALSE), " to missing"), ")\n", sep = "")
}
stata_gen_note <- function(v) {
  k <- if (is.character(v)) sum(is.na(v) | v == "") else sum(is.na(v))
  if (k > 0) cat("(", format(k, big.mark = ",", scientific = FALSE), if (k == 1) " missing value generated" else " missing values generated", ")\n", sep = "")
}"#;

/// Stata's order of missing values as a number, for comparisons with one:
/// 0 a number, 1 for `.`, 2 to 27 for `.a` to `.z` (haven's tagged NAs).
const MV_HELPER: &str = r#"stata_mv <- function(x) {
  k <- numeric(length(x))
  m <- is.na(x)
  if (!any(m)) return(k)
  tag <- if (is.double(x)) haven::na_tag(as.vector(unclass(x))[m]) else rep(NA_character_, sum(m))
  k[m] <- ifelse(is.na(tag), 1, match(tag, letters) + 1)
  k
}"#;

/// What Stata's arithmetic and functions give for a missing value: `.`,
/// where R would keep the tag of `.a` to `.z`.
const UNTAG_HELPER: &str = r#"stata_untag <- function(x) {
  if (is.double(x) && anyNA(x)) x[is.na(x)] <- NA_real_
  x
}"#;

/// `x op y` in Stata's order (numbers < `.` < `.a` < ... < `.z`), for two
/// values that may both be missing.
const COMPARE_HELPER: &str = r#"stata_compare <- function(x, op, y) {
  kx <- stata_mv(x)
  ky <- stata_mv(y)
  d <- ifelse(kx == ky, ifelse(kx == 0, sign(as.numeric(x) - as.numeric(y)), 0), kx - ky)
  match.fun(op)(d, 0)
}"#;

/// One value per row that tells apart rows whose missing values differ
/// (`.`, `.a` to `.z`): grouped on beside the columns themselves, as dplyr
/// takes every tagged NA for the same NA, so each is a group of its own as in
/// Stata 19 (`by`, `egen, by()`, `collapse, by()`, `duplicates`).
const TAG_KEY_HELPER: &str = r#"stata_tag_key <- function(d) {
  k <- lapply(Filter(function(v) is.double(v) && anyNA(v), as.list(d)), stata_mv)
  if (length(k) == 0) return(rep("", nrow(d)))
  do.call(paste, unname(k))
}"#;

/// The columns of `d` as keys in Stata's order: each number column is
/// followed by the place of its missing values (`stata_mv`), so `.` comes
/// before `.a` and `.a` before `.z` (Stata 19's sort, gsort, egen group()).
const SORT_KEYS_HELPER: &str = r#"stata_sort_keys <- function(d) {
  k <- list()
  for (v in d) {
    k[[length(k) + 1]] <- v
    if (is.double(v) && anyNA(v)) k[[length(k) + 1]] <- stata_mv(v)
  }
  names(k) <- paste0("k", seq_along(k))
  vctrs::new_data_frame(k, n = nrow(d))
}"#;

/// `strmatch(s, pattern)` as Stata 19: the whole string, `*` any characters
/// (new lines too), `?` one, every other character itself (`\` and `[` too).
const STRMATCH_HELPER: &str = r#"stata_strmatch <- function(s, p) {
  if (!is.character(s) || !is.character(p)) stop("type mismatch (Stata: r(109))", call. = FALSE)
  rx <- function(q) {
    ch <- strsplit(q, "")[[1]]
    one <- vapply(ch, function(c) if (c == "*") ".*" else if (c == "?") "." else sprintf("\\x{%x}", utf8ToInt(c)), "")
    paste0("(?s)^", paste0(one, collapse = ""), "$")
  }
  n <- max(length(s), length(p))
  s <- rep_len(s, n)
  p <- rep_len(p, n)
  as.numeric(vapply(seq_len(n), function(i) grepl(rx(p[i]), s[i], perl = TRUE), TRUE))
}"#;

/// `char(n)` as Stata 19: 1 to 127 that character (n truncated), missing or
/// outside 0 to 255 ""; 0 and 128 to 255 are single bytes R's text does not
/// hold as Stata does, so they stop.
const CHAR_HELPER: &str = r#"stata_char <- function(n) {
  vapply(trunc(n), function(k) {
    if (is.na(k) || k < 0 || k > 255) return("")
    if (k == 0 || k > 127) stop("char(", k, "): a single byte, which is not translated yet", call. = FALSE)
    intToUtf8(k)
  }, "")
}"#;

/// A column with decimals rounded to float, as `import delimited` stores it
/// (whole numbers stay as they are: Stata keeps them exactly).
const IMPORT_FLOAT_HELPER: &str = "stata_import_float <- function(d) {\n  for (n in names(d)) {\n    v <- d[[n]]\n    if (is.numeric(v) && any(!is.na(v) & v != trunc(v))) d[[n]] <- stata_float(v)\n  }\n  d\n}";

/// `levelsof`'s values as Stata 19 writes them: sorted, numbers in %18.0g
/// (missing left out, or `.` last with `missing`), text in compound quotes
/// (`""` first with `missing`; `clean` without quotes); r(r) the number of
/// values and r(N) the rows that count.
/// `list` as Stata 19 draws it. The table: each column as wide as its widest
/// value or its name, every cell right-aligned, three spaces apart, a line
/// every `sep` rows (or where a `sepby()` variable changes), the row's number
/// (at least three digits) before the box; `noobs` drops the numbers, `clean`
/// the box. Where the table is wider than the line, each row in a box of its
/// own (`display`): the variables across as many lines as they need, each
/// line after the first spread to the first one's width. A number in its
/// display format (a set one, its storage type's, or else %9.0g for a float's
/// values, %10.0g for a double's, %12.0g for whole numbers), a labelled value
/// by its label. Names are written out in full (RCraft's choice; Stata cuts
/// them to 8), or cut to `abbrev` as abbreviate() asks. A line longer than the
/// linesize breaks as Stata breaks it, the rest after `> `.
const LIST_HELPER: &str = r#"stata_list <- function(d, defaults = character(0), label = TRUE, noobs = FALSE, clean = FALSE, sep = 5,
                       abbrev = NULL, table = FALSE, display = FALSE) {
  obs <- d$stata_obs_
  d$stata_obs_ <- NULL
  sk <- if ("stata_sep_" %in% names(d)) d$stata_sep_ else NULL
  if (!is.null(sk)) d$stata_sep_ <- NULL
  if (!nrow(d) || !ncol(d)) return(invisible())
  fallback <- function() print(as.data.frame(if (label) haven::as_factor(d) else haven::zap_labels(d)))
  miss <- function(z) { t <- tryCatch(haven::na_tag(z), error = function(e) NA_character_); if (is.na(t)) "." else paste0(".", t) }
  cells <- list(); left <- logical(0)
  for (v in names(d)) {
    x <- d[[v]]
    if (is.character(x)) {
      f <- attr(x, "format.stata", exact = TRUE)
      left[[v]] <- !is.null(f) && startsWith(f, "%-")
      cells[[v]] <- ifelse(is.na(x), "", x)
      next
    }
    if (!is.numeric(x)) return(fallback())
    u <- unclass(x); attributes(u) <- NULL
    f <- attr(x, "format.stata", exact = TRUE)
    if (is.null(f) && v %in% names(defaults)) f <- defaults[[v]]
    if (is.null(f)) {
      # not known: a float's values are floats (%9.0g), a double's not (%10.0g)
      k <- u[!is.na(u)]
      f <- if (all(k == round(k))) "%12.0g" else if (all(k == stata_float(k))) "%9.0g" else "%10.0g"
    }
    # numbers (g, f, e, with commas) and dates and times; a left-justified one to the left
    if (!grepl("^%-?0?[0-9]+(\\.[0-9]+)?[gfe]c?$", f) && !grepl("^%-?(t[cCdwmqhyg]|d)", f)) return(fallback())
    left[[v]] <- startsWith(f, "%-")
    s <- vapply(u, function(z) if (is.na(z)) miss(z) else stata_fmt(z, f, trim = TRUE), "")
    vl <- attr(x, "labels", exact = TRUE)
    if (label && length(vl)) {
      m <- match(u, as.numeric(unclass(vl)))
      s[!is.na(m)] <- names(vl)[m[!is.na(m)]]
    }
    cells[[v]] <- s
  }
  vw <- vapply(cells, function(s) max(0, nchar(s)), 1)
  heads <- vapply(seq_along(cells), function(j) {
    v <- names(cells)[j]
    if (is.null(abbrev)) v else stata_tab_abbrev(v, min(nchar(v), max(abbrev, 5, vw[j])), vars = character())
  }, "")
  W <- pmax(vw, nchar(heads))
  pad <- function(s, w) paste0(strrep(" ", pmax(0, w - nchar(s))), s)
  # a cell in its column: to the right, or to the left with a left-justified format
  al <- function(s, j) ifelse(left[j], paste0(s, strrep(" ", pmax(0, W[j] - nchar(s)))), pad(s, W[j]))
  row_of <- function(i) vapply(seq_along(cells), function(j) al(cells[[j]][i], j), "")
  hd <- vapply(seq_along(heads), function(j) al(heads[j], j), "")
  lw <- max(3, nchar(format(max(obs), scientific = FALSE))) + 1
  inner <- 2 + sum(W) + 3 * (length(W) - 1)
  ls <- if (exists("stata_linesize")) stata_linesize else 79
  # a line longer than the linesize, broken as Stata breaks it
  out <- function(s) {
    while (nchar(s) > ls) {
      cat(substr(s, 1, ls), "\n", sep = "")
      s <- paste0("> ", substring(s, ls + 1))
    }
    cat(s, "\n", sep = "")
  }
  num <- function(i) paste0(pad(format(obs[i], scientific = FALSE), lw - 1), ".")
  pre <- if (noobs) "  " else strrep(" ", lw + 1)
  if (clean) {
    pc <- if (noobs) " " else strrep(" ", lw)
    cat("\n")
    out(paste0(pc, paste0("   ", hd, collapse = ""), "  "))
    for (i in seq_along(obs)) out(paste0(if (noobs) " " else num(i), paste0("   ", row_of(i), collapse = ""), "  "))
    cat("\n")
    return(invisible())
  }
  if (display || (!table && nchar(pre) + inner + 2 > ls)) {
    # each row in a box of its own: as many variables on a line as fit, the later
    # lines spread to the first's width, the spare spaces split evenly, the last
    # cells taking what is left over; + where two lines' columns meet
    base <- W + 3
    groups <- list(); cur <- integer(); s <- 0
    room <- ls - nchar(pre) - 1
    for (j in seq_along(W)) {
      if (length(cur) && s + base[j] > room) { groups[[length(groups) + 1]] <- cur; cur <- j; s <- base[j] }
      else { cur <- c(cur, j); s <- s + base[j] }
    }
    groups[[length(groups) + 1]] <- cur
    T <- sum(base[groups[[1]]])
    if (length(groups) > 1) {
      rest <- unlist(groups[-1]); groups <- groups[1]; cur <- integer(); s <- 0
      for (j in rest) {
        if (base[j] > T) return(fallback())
        if (length(cur) && s + base[j] > T) { groups[[length(groups) + 1]] <- cur; cur <- j; s <- base[j] }
        else { cur <- c(cur, j); s <- s + base[j] }
      }
      groups[[length(groups) + 1]] <- cur
    }
    extras <- lapply(groups, function(g) {
      slack <- T - sum(base[g]); n <- length(g)
      e <- rep(slack %/% n, n)
      r <- slack %% n
      if (r > 0) e[(n - r + 1):n] <- e[(n - r + 1):n] + 1
      e
    })
    line <- function(g, e, txt) paste0("|", paste0(strrep(" ", 1 + e %/% 2), vapply(seq_along(g), function(k) al(txt[k], g[k]), ""), strrep(" ", 1 + e - e %/% 2), "|", collapse = ""))
    edges <- lapply(seq_along(groups), function(k) cumsum(base[groups[[k]]] + extras[[k]]))
    for (i in seq_along(obs)) {
      cat("\n")
      out(paste0(pre, "+", strrep("-", T - 1), "+"))
      for (k in seq_along(groups)) {
        g <- groups[[k]]; e <- extras[[k]]
        out(paste0(if (k == 1 && !noobs) paste0(num(i), " ") else pre, line(g, e, heads[g])))
        out(paste0(pre, line(g, e, vapply(g, function(j) cells[[j]][i], ""))))
        if (k < length(groups)) {
          meet <- intersect(edges[[k]], edges[[k + 1]])
          ch <- rep("-", T); ch[meet] <- "+"; ch[T] <- "|"
          out(paste0(pre, "|", paste(ch, collapse = "")))
        }
      }
      out(paste0(pre, "+", strrep("-", T - 1), "+"))
    }
    cat("\n")
    return(invisible())
  }
  bar <- function(a, b) out(paste0(pre, a, strrep("-", inner), b))
  cat("\n")
  bar("+", "+")
  out(paste0(pre, "| ", paste(hd, collapse = "   "), " |"))
  bar("|", "|")
  for (i in seq_along(obs)) {
    brk <- if (!is.null(sk)) i > 1 && sk[i] != sk[i - 1] else sep > 0 && i > 1 && (i - 1) %% sep == 0
    if (brk) bar("|", "|")
    out(paste0(if (noobs) "  " else paste0(num(i), " "), "| ", paste(row_of(i), collapse = "   "), " |"))
  }
  bar("+", "+")
  cat("\n")
  invisible()
}"#;

/// `expand`: each row's copies after all the rows, in order, as Stata 19 puts
/// them; a count is rounded, and one below 1 or missing leaves the row once.
/// It says so as Stata 19 does: the noninteger, missing, negative and zero
/// counts, then the observations created.
const EXPAND_HELPER: &str = r#"stata_expand <- function(d, n, gen = NULL, show = TRUE) {
  say <- function(k, one, many) if (k > 0) cat("(", format(k, big.mark = ",", scientific = FALSE), if (k == 1) one else many, ")\n", sep = "")
  if (show) say(sum(!is.na(n) & n != floor(n)), " noninteger count rounded to integer", " noninteger counts rounded to integer")
  n <- floor(n + 0.5)
  if (show) {
    say(sum(is.na(n)), " missing count ignored; observation not deleted", " missing counts ignored; observations not deleted")
    say(sum(!is.na(n) & n < 0), " negative count ignored; observation not deleted", " negative counts ignored; observations not deleted")
    say(sum(!is.na(n) & n == 0), " zero count ignored; observation not deleted", " zero counts ignored; observations not deleted")
  }
  n[is.na(n) | n < 1] <- 1
  extra <- rep(seq_len(nrow(d)), n - 1)
  if (show) cat("(", format(length(extra), big.mark = ",", scientific = FALSE), if (length(extra) == 1) " observation created" else " observations created", ")\n", sep = "")
  out <- d[c(seq_len(nrow(d)), extra), , drop = FALSE]
  rownames(out) <- NULL
  if (!is.null(gen)) out[[gen]] <- c(rep(0, nrow(d)), rep(1, length(extra)))
  out
}"#;

/// `set obs n`: the data made longer to n rows, the new ones missing (`""`
/// in a string variable); with no data, n rows and no variables.
const SET_OBS_HELPER: &str = r#"stata_set_obs <- function(d, n, show = FALSE) {
  old <- if (is.null(d)) 0 else nrow(d)
  if (n < old) stop("observation number out of range (Stata: r(198))", call. = FALSE)
  # set obs says so, as Stata 19 does
  if (show) cat("Number of observations (_N) was ", formatC(old, format = "d", big.mark = ","), ", now ", formatC(n, format = "d", big.mark = ","), ".\n", sep = "")
  if (is.null(d)) return(structure(list(), names = character(0), row.names = c(NA, -as.integer(n)), class = "data.frame"))
  if (n == old) return(d)
  d <- d[c(seq_len(old), rep(NA_integer_, n - old)), , drop = FALSE]
  rownames(d) <- NULL
  for (v in names(d)) if (is.character(d[[v]])) d[[v]][(old + 1):n] <- ""
  d
}"#;

/// `levelsof`; with `missing` and `tags`, each of `.` and `.a` to `.z` found
/// is a level of its own, after the numbers (Stata 19: `1 . .a .d`).
const LEVELSOF_HELPER: &str = r#"stata_levelsof <- function(x, clean = FALSE, sep = " ", missing = FALSE, tags = FALSE) {
  if (is.character(x)) {
    x[is.na(x)] <- ""
    keep <- if (missing) rep(TRUE, length(x)) else x != ""
    v <- sort(unique(x[keep]), method = "radix")
    s <- if (clean) v else paste0("`\"", v, "\"'")
  } else {
    x <- as.numeric(x)
    keep <- if (missing) rep(TRUE, length(x)) else !is.na(x)
    v <- sort(unique(x[!is.na(x)]))
    s <- vapply(v, function(z) stata_fmt(z, "%18.0g", trim = TRUE), "")
    if (missing && anyNA(x)) {
      s <- c(s, if (tags) c(".", paste0(".", letters))[sort(unique(stata_mv(x[is.na(x)])))] else ".")
    }
  }
  list(levels = paste(s, collapse = sep), r = length(s), N = sum(keep))
}"#;

/// Names for Excel columns, A to Z, AA, AB ..., from the `first`-th column.
const EXCEL_NAMES_HELPER: &str = "stata_excel_names <- function(n, first = 1) {\n  vapply(seq_len(n) + first - 1, function(i) {\n    s <- \"\"\n    while (i > 0) {\n      s <- paste0(LETTERS[(i - 1) %% 26 + 1], s)\n      i <- (i - 1) %/% 26\n    }\n    s\n  }, \"\")\n}";

/// What `capture` makes of an error in R: Stata's `_rc` and, under
/// `noisily`, Stata's message. A name that is not there is `111` and "name
/// not found" in Stata, as is a helper's "... not found"; "already defined"
/// is `110`, a file not found `601`, one that already exists `602` and a
/// false assertion `9` (read off Stata 19). Any other error keeps R's
/// message and leaves `_rc` missing.
/// `type`: a text file's lines, tabs expanded to stops every 8 columns (or `<T>`).
const TYPE_HELPER: &str = r#"stata_type <- function(path, showtabs = FALSE, lines = NULL) {
  if (!file.exists(path)) stop("file ", path, " not found (Stata: r(601))", call. = FALSE)
  l <- readLines(path, warn = FALSE, encoding = "UTF-8")
  if (!is.null(lines)) l <- utils::head(l, lines)
  expand <- function(s) {
    if (!grepl("\t", s, fixed = TRUE)) return(s)
    out <- character()
    col <- 0
    for (ch in strsplit(s, "", fixed = TRUE)[[1]]) {
      if (ch == "\t") {
        k <- 8 - col %% 8
        out <- c(out, strrep(" ", k))
        col <- col + k
      } else {
        out <- c(out, ch)
        col <- col + 1
      }
    }
    paste(out, collapse = "")
  }
  l <- if (showtabs) gsub("\t", "<T>", l, fixed = TRUE) else vapply(l, expand, "", USE.NAMES = FALSE)
  if (length(l)) cat(l, "", sep = "\n")
  invisible()
}"#;

const CAPTURED_HELPER: &str = r#"stata_captured <- function(e, noisily) {
  while (inherits(e$parent, "condition")) e <- e$parent
  m <- sub("^! ", "", conditionMessage(e))
  rc <- NA_real_
  # RCraft's own messages that name Stata's return code: Stata's words alone
  code <- " \\(Stata: r\\(([0-9]+)\\)\\)$"
  if (grepl(code, m)) {
    rc <- as.numeric(sub(paste0("^.*", code), "\\1", m))
    m <- sub(code, "", m)
  } else if (grepl("^file [^\n]* not found$", m)) {
    rc <- 601
  } else if (grepl("^file [^\n]* already exists$", m)) {
    rc <- 602
  } else if (grepl("(^|\n)assertion is false$", m)) {
    rc <- 9
  } else if (m == "not sorted") {
    rc <- 5
  } else if (grepl("^after merge, not all observations matched", m)) {
    rc <- 9
  } else if (grepl("does not uniquely identify observations in the (master|using) data$", m)) {
    rc <- 459
  } else if (grepl("^(repeated time values|time variable must contain only integer|time values with period less than delta)", m)) {
    rc <- 451
  } else if (grepl("^string variables not allowed in varlist", m)) {
    rc <- 109
  } else if (m == "groups (strata) are not nested within clusters") {
    rc <- 459
  } else if (grepl("^object '[^']+' not found$", m)) {
    m <- sub("^object '([^']+)' not found$", "\\1 not found", m)
    rc <- 111
  } else if (grepl("^[^\n]* not found$", m)) {
    rc <- 111
  } else if (grepl("^variable [^\n]* already defined$", m)) {
    rc <- 110
  }
  if (noisily) cat(m, "\n", sep = "")
  rc
}
# a command that posts e() outside the models stopped in R: unless the error
# is Stata's own (RCraft's words with "(Stata: r(#))", after which Stata keeps
# the earlier results), Stata posted results R does not have, so what reads
# e() or _b[] next stops
stata_post_failed <- function(e) {
  while (inherits(e$parent, "condition")) e <- e$parent
  if (!grepl(" \\(Stata: r\\([0-9]+\\)\\)$", conditionMessage(e))) stata_fit_failed <<- TRUE
}
# a fit R stopped in: in Stata a command that fails leaves e() as it was, so the
# last model comes back (what stata_prev_fit kept before the line took it away),
# unless the stop is RCraft saying it cannot do what Stata would (its words name
# Stata or RCraft without Stata's own "(Stata: r(#))"): Stata then has results
# R does not, and what reads e() or _b[] stops
stata_fit_restore <- function(e) {
  while (inherits(e$parent, "condition")) e <- e$parent
  # a fit that posted its results on purpose before it stopped (lasso and nlsur, r(430),
  # as Stata does) cleared the flag itself: those results stay
  if (!isTRUE(get0("stata_fit_failed"))) return(invisible())
  m <- conditionMessage(e)
  if (grepl("RCraft|Stata", m) && !grepl(" \\(Stata: r\\([0-9]+\\)\\)$", m)) return(invisible())
  keep <- get0("stata_prev_fit", ifnotfound = list())
  all <- c("stata_e", "stata_b", "stata_vcov", "stata_df", "stata_estimates", "stata_esample", "stata_fit_failed")
  rm(list = intersect(all, ls(globalenv(), sorted = FALSE)), envir = globalenv())
  for (n in names(keep)) assign(n, keep[[n]], envir = globalenv())
  if (!("stata_fit_failed" %in% names(keep))) assign("stata_fit_failed", FALSE, envir = globalenv())
  invisible()
}"#;

/// `assert` on the rows it covers: `ok` is TRUE where the expression holds.
const ASSERT_HELPER: &str = r#"stata_assert <- function(ok, rc0 = FALSE) {
  n <- length(ok)
  if (n == 0) {
    cat("(null assertion)\n")
    return(invisible())
  }
  bad <- sum(is.na(ok) | !ok)
  if (bad == 0) return(invisible())
  m <- "assertion is false"
  if (n > 1) {
    m <- paste0(format(bad, big.mark = ","), if (bad == 1) " contradiction" else " contradictions",
      " in ", format(n, big.mark = ","), " observations\n", m)
  }
  if (rc0) cat(m, "\n", sep = "") else stop(m, call. = FALSE)
  invisible()
}"#;

fn helper_code(name: &str) -> &'static str {
    match name {
        "stata_captured" => CAPTURED_HELPER,
        "stata_type" => TYPE_HELPER,
        "stata_rawread" => rawread::RAWREAD_HELPER,
        "stata_assert" => ASSERT_HELPER,
        "stata_excel_names" => EXCEL_NAMES_HELPER,
        "stata_stats" => more::STAT_HELPERS,
        "stata_mv_stats" => more::MV_STAT_HELPERS,
        "stata_destring" => more::DESTRING_HELPER,
        "stata_forced" => more::FORCED_HELPER,
        "stata_same_dates" => more::SAME_DATES_HELPER,
        "stata_merge" => more::MERGE_HELPER,
        "stata_label_set" => more::DTA_LABEL_SET_HELPER,
        "stata_xpose" => more::XPOSE_HELPER,
        "stata_coefplot" => coefplot::COEFPLOT_HELPER,
        "stata_estpost" => estpost::ESTPOST_HELPER,
        "stata_revrs" => revrs::REVRS_HELPER,
        "stata_tabm" => tabm::TABM_HELPER,
        "stata_tabstat" => tabstat::TABSTAT_HELPER,
        "stata_oneway" => oneway::ONEWAY_HELPER,
        "stata_ci" => ci::CI_HELPER,
        "stata_cii" => cii::CII_HELPER,
        "stata_centile" => centile::CENTILE_HELPER,
        "stata_nlcom" => nlcom::NLCOM_HELPER,
        "stata_testnl" => nlcom::TESTNL_HELPER,
        "stata_contrast" => postest::CONTRAST_HELPER,
        "stata_hausman" => postest::HAUSMAN_HELPER,
        "stata_lrtest" => postest::LRTEST_HELPER,
        "stata_predictnl" => postest::PREDICTNL_HELPER,
        "stata_sktest" => sktest::SKTEST_HELPER,
        "stata_testparm" => testparm::TESTPARM_HELPER,
        "stata_prtest" => prtest::PRTEST_HELPER,
        "stata_lasso" => lasso::LASSO_HELPER,
        "stata_infer" => infer::INFER_HELPER,
        "stata_pdslasso" => pdslasso::PDSLASSO_HELPER,
        "stata_cm" => cm::CM_HELPER,
        "stata_rreg" => rreg::RREG_HELPER,
        "stata_medeff" => medeff::MEDEFF_HELPER,
        "stata_nl" => nl::NL_HELPER,
        "stata_nlsur" => nlsur::NLSUR_HELPER,
        "stata_lsfam" => lsfam::LSFAM_HELPER,
        "stata_sureg" => sureg::SUREG_HELPER,
        "stata_areg" => areg::AREG_HELPER,
        "stata_qreg" => qreg::QREG_HELPER,
        "stata_cx" => censored::CX_HELPER,
        "stata_tobit" => censored::TOBIT_HELPER,
        "stata_trunc" => censored::TRUNC_HELPER,
        "stata_bin" => censored::BIN_HELPER,
        "stata_heckman" => censored::HECKMAN_HELPER,
        "stata_cxm" => censored::CXM_HELPER,
        "stata_frac" => frac::FRAC_HELPER,
        "stata_betareg" => betareg::BETAREG_HELPER,
        "stata_boxcox" => boxcox::BOXCOX_HELPER,
        "stata_zcount" => zcount::ZCOUNT_HELPER,
        "stata_xi" => xi::XI_HELPER,
        "stata_est_mark" => returned::EST_MARK_HELPER,
        "stata_esttab" => esttab::ESTTAB_HELPER,
        "stata_read_delim" => READ_DELIM_HELPER,
        "stata_strmatch" => STRMATCH_HELPER,
        "stata_char" => CHAR_HELPER,
        "stata_mv" => MV_HELPER,
        "stata_chg" => CHANGES_HELPER,
        "stata_untag" => UNTAG_HELPER,
        "stata_compare" => COMPARE_HELPER,
        "stata_sort_keys" => SORT_KEYS_HELPER,
        "stata_tag_key" => TAG_KEY_HELPER,
        "stata_insheet" => more::INSHEET_HELPER,
        "stata_split" => more::SPLIT_HELPER,
        "stata_confirm" => more::CONFIRM_HELPER,
        "stata_post" => postfile::POST_HELPER,
        "stata_file" => files::FILE_HELPER,
        "stata_tostring" => more::TOSTRING_HELPER,
        "stata_concat" => more::CONCAT_HELPER,
        "stata_collapse_w" => more::COLLAPSE_W_HELPER,
        "stata_export_delim" => more::EXPORT_DELIM_HELPER,
        "stata_outfile" => outfiles::OUTFILE_HELPER,
        "stata_snapshot" => snapshot::SNAPSHOT_HELPER,
        "stata_putdoc" => putdoc::PUTDOC_HELPER,
        "stata_asdoc" => asdoc::ASDOC_HELPER,
        "stata_dyndoc" => dyndoc::DYNDOC_HELPER,
        "stata_xpt" => xport::XPORT_HELPER,
        "stata_fdasave" => xport::FDASAVE_HELPER,
        "stata_fdause" => xport::FDAUSE_HELPER,
        "stata_label_dropped" => xport::LABEL_DROPPED_HELPER,
        "stata_summarize" => stats::SUMMARIZE_HELPER,
        "stata_tab_values" => stats::TAB_VALUES_HELPER,
        "stata_tabulate" => stats::TABULATE_HELPER,
        "stata_tab_generate" => stats::TAB_GENERATE_HELPER,
        "stata_correlate" => stats::CORRELATE_HELPER,
        "stata_tab1" => stats::TAB1_HELPER,
        "stata_tab2" => stats::TAB2_HELPER,
        "stata_pwcorr" => stats::PWCORR_HELPER,
        "stata_by_groups" => stats::BY_GROUPS_HELPER,
        "stata_wrows" => weights::WROWS_HELPER,
        "stata_wcov" => weights::WCOV_HELPER,
        "stata_lm_wvcov" => weights::LM_WVCOV_HELPER,
        "stata_coefs" => model::COEFS_HELPER,
        "stata_ib" => model::IB_HELPER,
        "stata_dates" => dates::DATES_HELPER,
        "stata_dist" => crate::expr_r::dist::DIST_HELPER,
        "stata_strfn" => crate::expr_r::strfn::STRFN_HELPER,
        "stata_collinear" => model::COLLINEAR_HELPER,
        "stata_slice" => model::SLICE_HELPER,
        "stata_fit_rows" => model::FIT_ROWS_HELPER,
        "stata_glm_vcov" => ml::GLM_VCOV_HELPER,
        "stata_ml_cns" => ml::ML_CNS_HELPER,
        "stata_nbreg_vcov" => ml::NBREG_VCOV_HELPER,
        "stata_ml_header" => ml::ML_HEADER_HELPER,
        "stata_spost" => spost::SPOST_HELPER,
        "stata_spost_more" => spost::SPOST_MORE_HELPER,
        "stata_multinom_b" => ml::MULTINOM_B_HELPER,
        "stata_probit_newton" => ml::PROBIT_NEWTON_HELPER,
        "stata_perfect" => ml::PERFECT_HELPER,
        "stata_ml_sandwich" => ml::ML_SANDWICH_HELPER,
        "stata_nbreg_lr" => ml::NBREG_LR_HELPER,
        "stata_outcome_probs" => post::OUTCOME_PROBS_HELPER,
        "stata_predict_stat" => post::PREDICT_STAT_HELPER,
        "stata_predict_more" => post::PREDICT_MORE_HELPER,
        "stata_names" => post::NAMES_HELPER,
        "stata_test" => post::TEST_HELPER,
        "stata_lincom" => post::LINCOM_HELPER,
        "stata_zero_term" => post::ZERO_TERM_HELPER,
        "stata_estat" => post::ESTAT_HELPER,
        "stata_margins" => margins::MARGINS_HELPER,
        "stata_unconditional" => margins::UNCONDITIONAL_HELPER,
        "stata_anova" => anova::ANOVA_HELPER,
        "stata_clogit" => clogit::CLOGIT_HELPER,
        "stata_glm" => glm::GLM_HELPER,
        "stata_robreg" => robreg::ROBREG_HELPER,
        "stata_reghdfe" => reghdfe::REGHDFE_HELPER,
        "stata_cluster2" => cluster2::CLUSTER2_HELPER,
        "stata_asclogit" => clogit::ASCLOGIT_HELPER,
        "stata_svy" => svy::SVY_HELPER,
        "stata_svy_vlin" => svy::SVYVLIN_HELPER,
        "stata_svydescribe" => svydesc::SVYDESCRIBE_HELPER,
        "stata_survwgt" => survwgt::SURVWGT_HELPER,
        "stata_isid" => more::ISID_HELPER,
        "stata_contract" => contract::CONTRACT_HELPER,
        "stata_clone" => rowcol::CLONE_HELPER,
        "stata_char_var" => meta::CHAR_HELPER,
        "stata_dta_chars_layout" => meta::DTA_CHARS_HELPER,
        "stata_ds" => meta::DS_HELPER,
        "stata_misstable" => meta::MISSTABLE_HELPER,
        "stata_mvcode" => rowcol::MVCODE_HELPER,
        "stata_fillin" => rowcol::FILLIN_HELPER,
        "stata_expandcl" => rowcol::EXPANDCL_HELPER,
        "stata_joinby" => rowcol::JOINBY_HELPER,
        "stata_dta_types" => rowcol::DTA_TYPES_HELPER,
        "stata_recast" => contract::RECAST_HELPER,
        "stata_suest" => suest::SUEST_HELPER,
        "stata_est_table" => esttable::EST_TABLE_HELPER,
        "stata_codebook" => codebook::CODEBOOK_HELPER,
        "stata_center" => center::CENTER_HELPER,
        "stata_winsor" => winsor::WINSOR_HELPER,
        "stata_winsor2" => winsor2::WINSOR2_HELPER,
        "stata_unique" => unique::UNIQUE_HELPER,
        "stata_distinct" => distinct::DISTINCT_HELPER,
        "stata_rangestat" => rangestat::RANGESTAT_HELPER,
        "stata_nsplit" => rangestat::NSPLIT_HELPER,
        "stata_alpha" => alpha::ALPHA_HELPER,
        "stata_outreg" => outreg::OUTREG_HELPER,
        "stata_filefilter" => filefilter::FILEFILTER_HELPER,
        "stata_putexcel" => putexcel::PUTEXCEL_HELPER,
        "stata_outreg2" => outreg2::OUTREG2_HELPER,
        "stata_fre" => fre::FRE_HELPER,
        "stata_parmest" => parmest::PARMEST_HELPER,
        "stata_xtile" => more::XTILE_HELPER,
        "stata_pctile" => descr::PCTILE_HELPER,
        "stata_cumul" => descr::CUMUL_HELPER,
        "stata_pcorr" => descr::PCORR_HELPER,
        "stata_robvar" => descr::ROBVAR_HELPER,
        "stata_bitest" | "stata_bitest_data" | "stata_bitesti" => descr::BITEST_HELPER,
        "stata_swilk" => descr::SWILK_HELPER,
        "stata_inspect" => descr::INSPECT_HELPER,
        "stata_dstdize" => descr::DSTDIZE_HELPER,
        "stata_pwmean" => pwmean::PWMEAN_HELPER,
        "stata_tsset" => ts::TSSET_HELPER,
        "stata_tsfill" => ts::TSFILL_HELPER,
        "stata_xt_common" => xtsum::XT_COMMON_HELPER,
        "stata_xtdescribe" => xtsum::XTDESCRIBE_HELPER,
        "stata_xtsum" => xtsum::XTSUM_HELPER,
        "stata_xttab" => xtsum::XTTAB_HELPER,
        "stata_tsreport" => xtsum::TSREPORT_HELPER,
        "stata_tst_common" => tstests::TSTEST_COMMON_HELPER,
        "stata_dfuller" => tstests::DFULLER_HELPER,
        "stata_pperron" => tstests::PPERRON_HELPER,
        "stata_corrgram" | "stata_wntestq" => tstests::CORRGRAM_HELPER,
        "stata_dfgls" => tstests::DFGLS_HELPER,
        "stata_varsoc" => tstests::VARSOC_HELPER,
        "stata_xtunitroot" => xtunitroot::XTUNITROOT_HELPER,
        "stata_tsappend" => xtsum::TSAPPEND_HELPER,
        "stata_ts" => ts::TS_HELPER,
        "stata_rows_replace" => ts::ROWS_REPLACE_HELPER,
        "stata_xtset" => xt::XTSET_HELPER,
        "stata_xtreg" => xt::XTREG_HELPER,
        "stata_xtregar" => xtregar::XTREGAR_HELPER,
        "stata_arima" => arima::ARIMA_HELPER,
        "stata_sspace" => sspace::SSPACE_HELPER,
        "stata_xtdpd" => xtdpd::XTDPD_HELPER,
        "stata_npregress" => npregress::NPREGRESS_HELPER,
        "stata_lpoly" => lpoly::LPOLY_HELPER,
        "stata_ivprobit" => ivprobit::IVPROBIT_HELPER,
        "stata_stepwise" => stepwise::STEPWISE_HELPER,
        "stata_nestreg" => nestreg::NESTREG_HELPER,
        "stata_spatial" => spatial::SPATIAL_HELPER,
        "stata_tsreg" => tsreg::TSREG_HELPER,
        "stata_xt_predict" => xt::XT_PREDICT_HELPER,
        "stata_xt_ic" => xt::XT_IC_HELPER,
        "stata_xt_other" => xt::XT_OTHER_HELPER,
        "stata_ivregress" => iv::IV_HELPER,
        "stata_stset" => st::STSET_HELPER,
        "stata_survival" => survival::SURVIVAL_HELPER,
        "stata_stgraph" => survival::STGRAPH_HELPER,
        "stata_streg" => streg::STREG_HELPER,
        "stata_stptime" => survival::STPTIME_HELPER,
        "stata_graph" => graph::GRAPH_HELPER,
        "stata_combine" => graph::COMBINE_HELPER,
        "stata_stcox" => st::STCOX_HELPER,
        "stata_phtest" => st::PHTEST_HELPER,
        "stata_returned" => returned::RETURNED_HELPER,
        "stata_fmt" => returned::FORMAT_HELPER,
        "stata_cut" => cut::CUT_HELPER,
        "stata_frame_dir" => frames::FRAME_DIR_HELPER,
        "stata_frlink" => framelink::FRLINK_HELPER,
        "stata_frget_col" => framelink::FRGET_HELPER,
        "stata_frget_names" => framelink::FRGET_NAMES_HELPER,
        "stata_frval" => framelink::FRVAL_HELPER,
        "stata_ereturn" => returned::ERETURN_HELPER,
        "stata_eclass" => eclass::ECLASS_HELPER,
        "stata_ttest_r" => returned::TTEST_R_HELPER,
        "stata_ttest_show" => ttest::TTEST_SHOW_HELPER,
        "stata_eb" => matrices::EB_HELPER,
        "stata_scalar" => scalars::SCALAR_HELPER,
        "stata_tables" => tables::TABLES_HELPER,
        "stata_tabpct" => tabpct::TABPCT_HELPER,
        "stata_tabsum2" => tabsum::TABSUM_HELPER,
        "stata_estat_more" => estat::ESTAT_MORE_HELPER,
        "stata_meanest" => meanest::MEANEST_HELPER,
        "stata_sdtest" => sdtest::SDTEST_HELPER,
        "stata_table" => table::TABLE_HELPER,
        "stata_pca" => pca::PCA_HELPER,
        "stata_ranktests" => ranktests::RANKTESTS_HELPER,
        "stata_power" => power::POWER_HELPER,
        "stata_epitab" => epitab::EPITAB_HELPER,
        "stata_mvtest" => mvtest::MVTEST_HELPER,
        "stata_manova" => multi::MANOVA_HELPER,
        "stata_canon" => multi::CANON_HELPER,
        "stata_discrim" => multi::DISCRIM_HELPER,
        "stata_mds" => multi::MDS_HELPER,
        "stata_cluster" => multi::CLUSTER_HELPER,
        "stata_choice" => multi::CHOICE_HELPER,
        "stata_nlogit" => multi::NLOGIT_HELPER,
        "stata_factor" => factor::FACTOR_HELPER,
        "stata_rotate" => rotate::ROTATE_HELPER,
        "stata_kap" => kap::KAP_HELPER,
        "stata_mhodds" => mhodds::MHODDS_HELPER,
        "stata_lroc" => lroc::LROC_HELPER,
        "stata_icc" => icc::ICC_HELPER,
        "stata_tetrachoric" => tetrachoric::TETRACHORIC_HELPER,
        "stata_est_more" => estat::ESTIMATES_MORE_HELPER,
        "stata_replay" => estat::REPLAY_HELPER,
        "stata_tab_mats" => tabsum::TAB_MATS_HELPER,
        "stata_import_float" => IMPORT_FLOAT_HELPER,
        "stata_levelsof" => LEVELSOF_HELPER,
        "stata_set_obs" => SET_OBS_HELPER,
        "stata_expand" => EXPAND_HELPER,
        "stata_list" => LIST_HELPER,
        "stata_matrix_list" => matrices::MATRIX_LIST_HELPER,
        "stata_matrix" => mexpr::MATRIX_HELPER,
        "stata_svmat" => matrices::SVMAT_HELPER,
        "stata_rng" => random::RNG_HELPER,
        "stata_drawnorm" => random::DRAWNORM_HELPER,
        "stata_bootstrap" => random::BOOTSTRAP_HELPER,
        "stata_estat_bootstrap" => random::ESTAT_BOOTSTRAP_HELPER,
        "stata_jackknife" => resample::JACKKNIFE_HELPER,
        "stata_statsby" => statsby::STATSBY_HELPER,
        "stata_permute" => permute::PERMUTE_HELPER,
        "stata_simulate" => permute::SIMULATE_HELPER,
        _ => FLOAT_HELPER,
    }
}

/// What the translator knows while going down the do-file.
#[derive(Default, Clone)]
struct Session {
    /// The R name of the data frame "in memory".
    data: Option<String>,
    /// Why `_rc` is not known: the last line under capture was not translated.
    rc_lost: Option<String>,
    /// Why the data is not known: a line that replaces it or changes its rows
    /// was not translated.
    data_lost: Option<String>,
    /// Variables a line that was not translated would have made, and that line.
    lost_vars: BTreeMap<String, String>,
    /// The file it came from (for `save` without a name).
    file: Option<String>,
    /// A .dta file `use` read that this do-file did not save, while nothing since
    /// could have changed a variable's storage type: its header holds the types
    /// (read when the R runs), which `mvencode` needs.
    file_types: Option<String>,
    /// Variable types made by the do-file itself.
    kinds: BTreeMap<String, Kind>,
    /// The base levels `fvset base` chose: variable -> level.
    fv_base: BTreeMap<String, String>,
    /// What a file this do-file saved keeps with its data, as Stata does:
    /// the `fvset` bases and the value label sets.
    saved: BTreeMap<String, Kept>,
    /// The folder the last `cd` named, when it is known (for `saved`'s keys).
    folder: Option<String>,
    /// Scalars defined so far, number or text.
    scalars: BTreeMap<String, Kind>,
    /// The scalars the command being translated reads by their bare names.
    scalars_read: std::cell::RefCell<Vec<String>>,
    /// Value label sets defined so far: name -> (value, text).
    label_sets: BTreeMap<String, Vec<(f64, String)>>,
    /// The model last fitted, for the commands that read it afterwards.
    estimates: Option<model::Estimates>,
    /// The models `estimates store` kept, by name.
    stored_fits: BTreeMap<String, returned::StoredFit>,
    /// the models eststo stored, in order, for esttab without names
    eststo_names: Vec<String>,
    /// The matrices the do-file made (`matrix A = ...`), kept in R as stata_mat.
    user_mats: BTreeSet<String>,
    /// Matrices `capture ereturn post` may have moved into e(): R says
    /// whether they are still there.
    maybe_moved: BTreeSet<String>,
    /// Matrices a line that was not translated may have changed: name -> that line.
    lost_mats: BTreeMap<String, String>,
    /// outreg tables a line that was not translated may have stored: name -> that line.
    outreg_lost: BTreeMap<String, String>,
    /// The files `file open` opened and not closed: handle -> binary.
    file_handles: BTreeMap<String, bool>,
    /// Handles a `file open` that was not translated may have opened.
    file_lost: BTreeSet<String>,
    /// The postfiles open (`postfile h ...`).
    post_handles: BTreeSet<String>,
    /// The postfiles a declined `post` line leaves open or closed, not known which.
    post_lost: BTreeSet<String>,
    /// The postfiles known to be closed (postclose, postutil clear).
    post_closed: BTreeSet<String>,
    /// After asclogit: its variables, alternatives variable and cluster, for estat summarize.
    asclogit_vars: Option<(Vec<String>, String, Option<String>)>,
    /// svyset: the PSU variable ("" for each row its own) and the pweight variable.
    svy_design: Option<svydesign::SvyDesign>,
    /// While svy: runs its model: the design, the line as Stata keeps it, the model alone.
    svy_call: Option<svy::SvyCall>,
    /// The model in e() was fitted under svy (margins weight its rows).
    svy_fit: bool,
    /// The factor variables of the xtregar fit held (variable and the R that makes it), for contrast.
    xtregar_factors: BTreeMap<String, String>,
    /// The storage types of the numeric variables `generate` made, so a
    /// `replace` stores as Stata does (a float stays a float).
    storage: BTreeMap<String, Storage>,
    /// A line not translated may have written files (save, export, using ...):
    /// which files are there is not known after it.
    files_unknown: Option<String>,
    /// The data lines of the `input` being translated.
    input_lines: Option<Vec<String>>,
    /// The programs being run, innermost last: name, class, and the r()
    /// names an r-class one has returned so far (number, text).
    programs: Vec<returned::ProgramRun>,
    /// A line that was not translated may have stored a model too (eststo,
    /// a program), so a name missing from `stored_fits` may be in Stata.
    stores_lost: bool,
    /// Why there is no model to read: a line since the last one was not
    /// translated, and it may have fitted one in Stata.
    estimates_lost: Option<String>,
    /// A command since that model may have changed the data, so the copy of
    /// its estimation sample kept in R is no longer what Stata would use.
    changed_since_fit: bool,
    /// The model last fitted had weights (margins and estat do not take them yet).
    weighted_fit: bool,
    /// And they were frequency weights.
    fit_fweight: bool,
    /// The weight the model last fitted had, as written (lroc reads its variable).
    fit_weight: Option<crate::lang::syntax::Weight>,
    /// nlsur's function-evaluator form between its begin and fit lines (`data_r::nlsur`).
    nlsur_eval: Option<nlsur::NlEval>,
    /// The last regress was plain: no robust, clustered or weighted errors.
    plain_regress: bool,
    /// Set while the command under `stepwise:` is translated.
    sw: Option<stepwise::Sw>,
    /// `stata_esample` holds the last model's e(sample) and the rows have not
    /// moved since, so `e(sample)` can be translated.
    esample: bool,
    /// A model this command fitted left `stata_esample`.
    esample_new: bool,
    /// The last model had robust or clustered errors (Stata allows
    /// margins, vce(unconditional) only then), and which.
    fit_robust: bool,
    fit_cluster: bool,
    /// The panel variable `xtset` named.
    panel: Option<String>,
    /// What stset declared.
    stset: Option<st::StSet>,
    /// A graph was drawn, so `graph export` has one to write.
    graph_drawn: bool,
    /// an extended missing value (.a to .z) was stored (R keeps it as a
    /// tagged NA, which fre and tabulate do not tell apart yet)
    extended_missing: std::cell::Cell<bool>,
    /// The data may hold extended missing values: a `.dta` file was read or
    /// one was stored. Comparisons with a missing value then tell them apart
    /// and computed values are made `.` (`expr_r::translate_drawing`).
    tags: std::cell::Cell<bool>,
    /// the R function that maps the second y axis onto the first, per graph
    y2_fn: String,
    y2_count: usize,
    /// And its time variable.
    panel_time: Option<String>,
    /// The name the active results are stored under (`eststo`, `estimates
    /// store` or `restore`), so `estadd` changes the stored copy too.
    active_store: Option<String>,
    /// e() names `estadd local` made text.
    e_text: BTreeSet<String>,
    /// The `delta()` of `tsset` or `xtset`, as R (`None`: 1).
    ts_delta: Option<String>,
    /// The data came from a file this do-file did not save, so whether it
    /// was `tsset` is not known.
    ts_unknown: bool,
    /// Why the characteristics and notes in R are not Stata's: a command that
    /// rebuilds the data (merge, reshape, collapse) or a char or notes line
    /// that was not translated; `use` and `clear` start them over.
    chars_lost: Option<String>,
    /// `set type double`: new numeric variables are double, not float (Stata's
    /// default for generate, egen and import delimited).
    type_double: bool,
    /// The columns the last model's time-series operators added to its
    /// data (`dplyr::mutate()`'s arguments), for `predict`.
    fit_ts: Option<String>,
    /// Who left the e() and r() an expression would read (P2B.6).
    e_ret: returned::Returned,
    /// The `permute` or `simulate` line being run, replication by replication.
    resampling: Option<Box<permute_run::Loop>>,
    /// The last command that was not one of RCraft's own set e(sample).
    prev_eclass: bool,
    /// Whether Stata counts the data as saved (unchanged since `use` or `save`):
    /// `None` when RCraft does not know.
    saved_now: Option<bool>,
    r_ret: returned::Returned,
    /// This command left r(): the names it keeps, and its name.
    r_new: Option<(&'static [&'static str], String)>,
    /// This command left e() (`keep_e`).
    e_new: bool,
    /// This line stops with Stata's own error before it fits (lasso's syntax
    /// errors): Stata keeps the results it had, so e() stays as it was.
    e_kept: bool,
    helpers: BTreeSet<&'static str>,
    /// The packages `ssc install` asked for, in order.
    ssc: Vec<String>,
    /// What `preserve` kept, for `restore`.
    preserved: Option<Box<Preserved>>,
    /// What the translator followed of each snapshot's data, by its number.
    snaps: BTreeMap<u32, Box<Preserved>>,
    /// Whether Stata still holds the table the last estimation command printed (Some(true)),
    /// holds none (Some(false): quietly, or r() was replaced since) or it is not known (None).
    /// which is what `putdocx table = etable` takes the table from.
    est_shown: Option<bool>,
    /// The frames other than the current one (`frame create`), each with what
    /// the translator follows of its data, kept in R in `stata_frames`.
    frames: BTreeMap<String, Preserved>,
    /// The link variables `frlink` made, by the frame that holds one and its
    /// name, while the frame they point to is as `frlink` left it.
    links: BTreeMap<(String, String), framelink::Link>,
    /// What `preserve` kept in a frame other than the current one (preserve
    /// is a frame's own), in R in `stata_frames_preserved`.
    frame_preserved: BTreeMap<String, Box<Preserved>>,
    /// The current frame's name, `None` for `default`.
    frame: Option<String>,
    /// cmset's case and alternatives variables.
    cmset: Option<(String, String)>,
    /// Whether the last margins (not posted) is one marginsplot is translated for:
    /// one at() of lists, no terms or effects.
    mplot_ok: bool,
    /// The command being translated asked whether it is quiet, so it hides
    /// its own output.
    quiet_asked: std::cell::Cell<bool>,
    /// An `asdoc` line is being translated for each group of a `by` prefix
    /// (its table's title names the group).
    asdoc_by: bool,
    /// `asdocx collect on` (P2C.17g): the commands asdoc runs print nothing
    /// until `asdocx collect off` (R keeps the same switch for its own lines).
    asdoc_collect: bool,
    /// xi: the levels R gave for the line about to be translated, and the variables xi made.
    xi_plan: Option<String>,
    xi_made: Vec<String>,
    /// The command being translated takes Stata's random draws.
    drew: std::cell::Cell<bool>,
    /// Why the generator's state is not Stata's: a line that may have drawn
    /// was not translated (until the next `set seed`).
    rng_lost: Option<String>,
    /// Why the draws are not mt64's: a `version` before 14.
    rng_old: Option<String>,
}

/// The commands whose expression Stata's reader may refuse, which under
/// `capture` stop with the reader's return code (the others keep their refusal
/// until the way Stata reads their text is observed).
const REJECTS_EXPRESSIONS: &[&str] = &[
    "generate", "gen", "replace", "scalar", "assert", "count", "list",
];

/// What a line says when Stata rejects its expression: RCraft's own words for
/// the return code, not Stata's.
pub(crate) fn rejection_words(rc: u16) -> &'static str {
    match rc {
        101 => "weights are not allowed",
        132 => "unbalanced parentheses or brackets",
        133 => "unknown function",
        _ => "the expression is not valid",
    }
}

/// Whether a line prints nothing, as Stata decides: the innermost of
/// quietly, noisily and capture (which is quiet) wins, so capture noisily
/// prints and noisily quietly does not.
fn silent(c: &Command) -> bool {
    let mut quiet = false;
    for p in &c.prefixes {
        match p {
            Prefix::Quietly | Prefix::Capture => quiet = true,
            Prefix::Noisily => quiet = false,
            _ => {}
        }
    }
    quiet
}

/// What a saved file keeps beside its values that the translator follows.
#[derive(Default, Clone)]
struct Kept {
    fv_base: BTreeMap<String, String>,
    label_sets: BTreeMap<String, Vec<(f64, String)>>,
    panel: Option<String>,
    panel_time: Option<String>,
    ts_delta: Option<String>,
    /// the kinds and storage types of the variables the do-file made, as the .dta keeps them
    kinds: BTreeMap<String, Kind>,
    storage: BTreeMap<String, Storage>,
}

/// The data and what the translator knows of it, as `preserve` left them.
#[derive(Default, Clone)]
struct Preserved {
    data: Option<String>,
    file: Option<String>,
    kinds: BTreeMap<String, Kind>,
    storage: BTreeMap<String, Storage>,
    fv_base: BTreeMap<String, String>,
    label_sets: BTreeMap<String, Vec<(f64, String)>>,
    panel: Option<String>,
    panel_time: Option<String>,
    ts_delta: Option<String>,
    ts_unknown: bool,
    stset: Option<st::StSet>,
    saved_now: Option<bool>,
}

/// Collects one command's R.
#[derive(Default)]
struct Out {
    code: Vec<String>,
    caveats: Vec<String>,
    packages: Vec<&'static str>,
    /// R helpers the line's expressions call.
    helpers: Vec<&'static str>,
}

impl Out {
    fn line(&mut self, l: impl Into<String>) {
        self.code.push(l.into());
    }
    fn caveat(&mut self, c: impl Into<String>) {
        let c = c.into();
        if !self.caveats.contains(&c) {
            self.caveats.push(c);
        }
    }
    fn package(&mut self, p: &'static str) {
        if !self.packages.contains(&p) {
            self.packages.push(p);
        }
    }
    fn done(self) -> Result<RCode, Untranslated> {
        Ok(RCode {
            code: self.code.join("\n"),
            caveats: self.caveats,
            packages: self.packages,
        })
    }
}

/// The options of a command, found by name with Stata's shortest abbreviation.
struct Opts<'a>(&'a [Opt]);

impl Opts<'_> {
    fn has(&self, full: &str, min: usize) -> bool {
        self.0.iter().any(|o| o.is(full, min))
    }
    fn arg(&self, full: &str, min: usize) -> Option<String> {
        self.0.iter().find(|o| o.is(full, min)).map(Opt::arg)
    }
    /// The text in an option's parentheses as typed, its quotes kept.
    fn raw(&self, full: &str, min: usize) -> Option<String> {
        self.0
            .iter()
            .find(|o| o.is(full, min))
            .and_then(|o| o.raw.clone())
    }
    /// Options other than those listed (to refuse what is not translated).
    fn other(&self, known: &[(&str, usize)]) -> Option<String> {
        self.0
            .iter()
            .find(|o| !known.iter().any(|(f, m)| o.is(f, *m)))
            .map(|o| o.name.clone())
    }
}

fn first_word(s: &str) -> (&str, &str) {
    let s = s.trim();
    match s.find(char::is_whitespace) {
        Some(i) => (s.get(..i).unwrap_or(s), s.get(i..).unwrap_or("").trim()),
        None => (s, ""),
    }
}

/// A file name as written (quotes removed), with `ext` added when it has none.
/// A path from the top: `/x`, `C:/x`, `~/x`.
fn is_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    path.starts_with('/')
        || path.starts_with('~')
        || (b.len() >= 2
            && b.first().is_some_and(u8::is_ascii_alphabetic)
            && b.get(1) == Some(&b':'))
}

impl Session {
    /// The key a file has in `saved`: its path from the top when the folder
    /// `cd` named is known, so `save f` after `cd d` is the `use d/f` later.
    fn file_key(&self, path: &str) -> String {
        let p = match &self.folder {
            Some(f) if !is_absolute(path) => format!("{f}/{path}"),
            _ => path.to_string(),
        };
        // Windows and macOS do not tell case apart in a file name
        p.replace("/./", "/").replace("//", "/").to_lowercase()
    }
}

fn file_name(written: &str, ext: &str) -> String {
    // quotes, and compound quotes (`"a b.dta"') around it
    let f = written
        .trim()
        .trim_matches(|c: char| c == '"' || c == '`' || c == '\'');
    // R takes / as the folder separator everywhere; Stata on Windows takes \ too
    let f = f.trim().replace('\\', "/");
    let has_ext = std::path::Path::new(&f)
        .extension()
        .is_some_and(|e| !e.is_empty());
    if has_ext || ext.is_empty() {
        f
    } else {
        format!("{f}.{ext}")
    }
}

/// An R name for a data frame read from `file` (its name without folders and
/// extension, made syntactic).
fn frame_name(file: &str) -> String {
    let stem = std::path::Path::new(file)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("data");
    let mut n: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    // not a name R reserves (`repeat.dta` once became `repeat <- ...`), nor
    // one of the translation's own `stata_` objects
    const RESERVED: &[&str] = &[
        "if", "else", "repeat", "while", "function", "for", "in", "next", "break",
    ];
    if !n.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        || RESERVED.contains(&n.as_str())
        || n.starts_with("stata_")
    {
        n = format!("data_{n}");
    }
    n
}

/// A varlist as tidyselect: names, `a-c` ranges, `x*`/`x?`/`x~` patterns,
/// `_all` and `*`.
fn select(varlist: &str) -> Result<String, Untranslated> {
    let mut parts = Vec::new();
    for tok in varlist.split_whitespace() {
        if tok == "_all" || tok == "*" {
            parts.push("dplyr::everything()".to_string());
        } else if tok.contains(['*', '?', '~']) {
            let mut re = String::from("^");
            for c in tok.chars() {
                match c {
                    '*' | '~' => re.push_str(".*"),
                    '?' => re.push('.'),
                    c if c.is_ascii_alphanumeric() || c == '_' => re.push(c),
                    c => return Err(no(format!("the variable name pattern {tok} has a `{c}`"))),
                }
            }
            re.push('$');
            parts.push(format!("dplyr::matches({})", r_text(&re)));
        } else if let Some((a, b)) = tok.split_once('-') {
            if a.is_empty() || b.is_empty() {
                return Err(no(format!("{tok} is not a variable range")));
            }
            parts.push(format!("{}:{}", r_name(a), r_name(b)));
        } else if is_name(tok) {
            parts.push(r_name(tok));
        } else {
            return Err(no(format!("{tok} is not a variable name")));
        }
    }
    match parts.len() {
        0 => Err(no("no variables are named")),
        1 => Ok(parts.join("")),
        _ => Ok(format!("c({})", parts.join(", "))),
    }
}

/// Plain names only (no patterns), for commands that need each name.
fn names(varlist: &str) -> Result<Vec<String>, Untranslated> {
    let mut out = Vec::new();
    for tok in varlist.split_whitespace() {
        if !is_name(tok) {
            return Err(no(format!(
                "{tok}: only plain variable names are translated here, not patterns or ranges"
            )));
        }
        out.push(tok.to_string());
    }
    if out.is_empty() {
        return Err(no("no variables are named"));
    }
    Ok(out)
}

/// The plain variable names a command with a simple varlist names (`i.g` and
/// `c.x` count as `g` and `x`; anything with an operator, wildcard or range is
/// left to R), for the check that each is in the data before the line runs.
fn varlist_names(c: &Command) -> Vec<String> {
    if !matches!(
        c.name.as_str(),
        "summarize"
            | "tabulate"
            | "tab1"
            | "list"
            | "regress"
            | "anova"
            | "logit"
            | "probit"
            | "poisson"
            | "nbreg"
            | "ologit"
            | "oprobit"
            | "mlogit"
            | "glm"
            | "correlate"
            | "pwcorr"
            | "ttest"
            | "oneway"
    ) {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    for t in c.parts.main.split_whitespace() {
        let t = t
            .strip_prefix("i.")
            .or_else(|| t.strip_prefix("c."))
            .unwrap_or(t);
        if is_name(t) && !out.iter().any(|o| o == t) {
            out.push(t.to_string());
        }
    }
    out
}

/// `lhs == rhs`, or `lhs = rhs` (Stata reads either where a command wants `=exp`):
/// the text either side of the first `==`, else of the first lone `=` (one that is
/// not part of `<=`, `>=`, `!=` or `~=`).
fn split_equals(s: &str) -> Option<(&str, &str)> {
    if let Some(parts) = s.split_once("==") {
        return Some(parts);
    }
    let mut before = None;
    for (at, ch) in s.char_indices() {
        if ch == '=' && !matches!(before, Some('<' | '>' | '!' | '~')) {
            return Some((s.get(..at)?, s.get(at + 1..)?));
        }
        before = Some(ch);
    }
    None
}

fn is_name(t: &str) -> bool {
    t.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `in` as a condition on the row number: `in 5`, `in 1/10`, `in -5/l`, `in f/l`.
fn in_range(text: &str) -> Result<String, Untranslated> {
    let at = |t: &str| -> Result<String, Untranslated> {
        let t = t.trim();
        match t {
            "f" | "F" => Ok("1".into()),
            "l" | "L" => Ok("dplyr::n()".into()),
            _ => match t.parse::<i64>() {
                Ok(k) if k > 0 => Ok(k.to_string()),
                Ok(k) if k < 0 => Ok(format!("(dplyr::n() - {})", -k - 1)),
                _ => Err(no(format!("`in {text}` is not a row range"))),
            },
        }
    };
    match text.split_once('/') {
        Some((a, b)) => Ok(format!(
            "dplyr::between(dplyr::row_number(), {}, {})",
            at(a)?,
            at(b)?
        )),
        None => Ok(format!("dplyr::row_number() == {}", at(text)?)),
    }
}

/// A Stata numeric literal (with `.` and `.a`-`.z` as missing).
fn number_literal(t: &str) -> Option<String> {
    let t = t.trim();
    if t == "."
        || (t.len() == 2
            && t.starts_with('.')
            && t.chars().nth(1).is_some_and(|c| c.is_ascii_lowercase()))
    {
        return Some("NA_real_".into());
    }
    t.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(r_number)
}

impl Session {
    fn kind_of(&self, name: &str) -> Option<Kind> {
        self.kinds.get(name).copied()
    }

    fn expr(&self, text: &str, use_: Use, out: &mut Out) -> Result<String, Untranslated> {
        self.esample_ok(text)?;
        self.rc_ok(text)?;
        let kinds = |n: &str| self.kind_of(n);
        let ret = |w: &str, n: &str| self.returned_value(w, n);
        let r = expr_r::translate_drawing(text, &kinds, &ret, use_, None, self.tags.get())?;
        Ok(self.took(r, out).0)
    }

    /// An expression's caveats and helpers into `out`; one that stores an
    /// extended missing value turns on the tags (haven's tagged NAs).
    fn took(&self, r: expr_r::RExpr, out: &mut Out) -> (String, Kind) {
        if r.tagged {
            self.extended_missing.set(true);
            self.tags.set(true);
        }
        if r.tagged || r.helpers.contains(&"stata_mv") {
            out.package("haven");
        }
        for c in r.caveats {
            out.caveat(c);
        }
        out.helpers.extend(r.helpers);
        (r.code, r.kind)
    }

    /// Whether the data may hold `.a` to `.z`; when it may, the R reads their
    /// places with `stata_mv` (haven's tagged NAs).
    fn mv_on(&mut self, out: &mut Out) -> bool {
        if self.tags.get() {
            self.helpers.insert("stata_mv");
            out.package("haven");
        }
        self.tags.get()
    }

    /// `_rc` only while the last line under capture was translated.
    fn rc_ok(&self, text: &str) -> Result<(), Untranslated> {
        let Some(why) = &self.rc_lost else {
            return Ok(());
        };
        let b = text.as_bytes();
        let word = |i: usize| {
            b.get(i)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        };
        let uses = text
            .match_indices("_rc")
            .any(|(i, _)| !(i > 0 && word(i - 1)) && !word(i + 3));
        if uses {
            return Err(no(why.clone()));
        }
        Ok(())
    }

    /// `e(sample)` only while `stata_esample` still lines up with the rows.
    fn esample_ok(&self, text: &str) -> Result<(), Untranslated> {
        let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        if squeezed.contains("e(sample)") && !self.esample {
            return Err(no(
                "e(sample) is translated only after regress or a likelihood model, while the \
                 data's rows are still the ones it was fitted on (not sorted, added or dropped \
                 since)",
            ));
        }
        Ok(())
    }

    fn value(&self, text: &str, out: &mut Out) -> Result<(String, Kind), Untranslated> {
        self.esample_ok(text)?;
        self.rc_ok(text)?;
        let kinds = |n: &str| self.kind_of(n);
        let ret = |w: &str, n: &str| self.returned_value(w, n);
        let r = expr_r::translate_drawing(text, &kinds, &ret, Use::Value, None, self.tags.get())?;
        Ok(self.took(r, out))
    }

    fn data(&self) -> Result<String, Untranslated> {
        if let (None, Some(why)) = (&self.data, &self.data_lost) {
            return Err(no(why.clone()));
        }
        self.data
            .clone()
            .ok_or_else(|| no("no data is in memory at this point (no use or import before it)"))
    }

    /// A line Stata runs that is not translated: if it replaces the data or
    /// changes its rows, what is in memory after it is not known.
    /// A line may have moved the rows or changed the data: the model held,
    /// and those `estimates store` kept, no longer mark Stata's e(sample).
    fn rows_unknown(&mut self) {
        self.esample = false;
        self.changed_since_fit = true;
        for f in self.stored_fits.values_mut() {
            f.esample = false;
            f.changed_since_fit = true;
        }
    }

    fn not_translated(&mut self, stata: &str, reason: &str) {
        // in a program: what it returns is no longer known
        if let Some(p) = self.programs.last_mut() {
            p.refused = true;
            // refused for good, not only waiting for a value the run gives
            if !reason.contains(crate::dofile::KNOWN_WHEN_RUN) {
                p.hard = true;
            }
        }
        // a matrix the line names may have changed: no longer known (before
        // the return below, since a matrix lost earlier can look like an error)
        let named: Vec<String> = self
            .user_mats
            .iter()
            .filter(|m| matrices::may_write(stata, m))
            .cloned()
            .collect();
        // a handle a refused file open names may be open in Stata
        if let Some(h) = files::opened(stata) {
            self.file_handles.remove(&h);
            self.file_lost.insert(h);
        }
        let mut named = named;
        named.extend(matrices::written(stata));
        for m in named {
            self.user_mats.remove(&m);
            // (the reason kept when only the run can tell)
            let why = if reason.contains(crate::dofile::KNOWN_WHEN_RUN) {
                format!("{}: {reason}", stata.trim())
            } else {
                stata.trim().to_string()
            };
            self.lost_mats.insert(m, why);
        }
        // an outreg table a refused outreg or frmttable may have stored
        {
            let word = crate::dofile::command_name(stata.trim());
            if matches!(word.as_str(), "outreg" | "frmttable") {
                if let Some(rest) = stata.split("store(").nth(1) {
                    let name = rest.split(')').next().unwrap_or("").trim();
                    if is_name(name) {
                        self.outreg_lost
                            .insert(name.to_string(), stata.trim().to_string());
                    }
                }
            }
        }
        // a line that may write a file: which files are there is not known
        {
            let word = crate::dofile::command_name(stata.trim());
            let low = stata.to_lowercase();
            let writes = matches!(
                word.as_str(),
                "save"
                    | "sa"
                    | "sav"
                    | "saveold"
                    | "export"
                    | "outsheet"
                    | "outfile"
                    | "file"
                    | "fdasave"
                    | "putexcel"
                    | "putdocx"
                    | "putpdf"
                    | "log"
                    | "cmdlog"
                    | "copy"
                    | "shell"
                    | "erase"
                    | "rm"
                    | "mkdir"
                    | "rmdir"
                    | "esttab"
                    | "estout"
                    | "outreg2"
                    | "graph"
                    | "gr"
                    | "estimates"
                    | "est"
            ) || low.contains(" using ")
                || low.contains("saving(")
                || low.starts_with('!');
            if writes && !reason.contains("Stata stops here") {
                self.files_unknown = Some(stata.trim().to_string());
            }
        }
        // a line Stata stops at with an error leaves the data as it was
        if reason.contains("Stata stops here") || reason.contains("(Stata: ") {
            return;
        }
        // it may have stored a model (eststo, a program), so a name
        // `estimates store` did not keep may be stored in Stata
        self.stores_lost = true;
        if let Some(c) = crate::reader::read(stata.trim()).commands().first() {
            let later = reason.contains(crate::dofile::KNOWN_WHEN_RUN);
            for v in new_vars(c).into_iter().chain(in_place_vars(c)) {
                let line = if later {
                    format!("{}: {reason}", stata.trim())
                } else {
                    stata.trim().to_string()
                };
                self.lost_vars.insert(v, line);
            }
        }
        let word = crate::dofile::command_name(stata.trim());
        let full = crate::reader::read(&word)
            .commands()
            .first()
            .map(|c| c.name.clone())
            .unwrap_or(word);
        // (in a dry run a line that waits for a value from R still draws when run)
        if self.rng_lost.is_none()
            && !reason.contains(crate::dofile::KNOWN_WHEN_RUN)
            && random::moves_generator(stata, &full, reason)
        {
            self.rng_lost = Some(format!(
                "the random draws here are not Stata's: a line before it that draws was not \
                 translated ({}); a set seed after it starts them again",
                stata.trim()
            ));
        }
        // a line refused for a variable that is not there changed nothing more
        if reason.contains(LOST_VAR) {
            return;
        }
        if REPLACE_DATA.contains(&full.as_str()) && self.data.is_some() {
            self.data = None;
            // (the reason kept when only the run can tell)
            self.data_lost = Some(if reason.contains(crate::dofile::KNOWN_WHEN_RUN) {
                format!(
                    "the data in memory is not known here: a line before it that changes the data waits for the run ({}: {reason})",
                    stata.trim()
                )
            } else {
                format!(
                    "the data in memory is not known here: a line before it that changes the data was not translated ({})",
                    stata.trim()
                )
            });
        }
    }

    /// Why a line cannot run: it names a variable whose making line was not
    /// translated (a name in quotes does not count).
    fn uses_lost(&self, c: &Command) -> Option<String> {
        if self.lost_vars.is_empty() {
            return None;
        }
        let mut word = String::new();
        let mut quoted = false;
        let mut found = None;
        // a scalar set again is known again: only what it is set to counts
        let text = match (c.name.as_str(), c.text.split_once('=')) {
            ("scalar", Some((_, exp))) => exp,
            _ => c.text.as_str(),
        };
        for ch in text.chars().chain(std::iter::once(' ')) {
            if ch == '"' {
                quoted = !quoted;
            }
            if !quoted && (ch.is_alphanumeric() || ch == '_') {
                word.push(ch);
                continue;
            }
            if let Some(line) = self.lost_vars.get(&word) {
                found = Some((word.clone(), line.clone()));
                break;
            }
            word.clear();
        }
        let (v, line) = found?;
        if line.contains(crate::dofile::KNOWN_WHEN_RUN) {
            return Some(format!(
                "{v} is {}: the line that makes it is ({line})",
                crate::dofile::KNOWN_WHEN_RUN
            ));
        }
        Some(format!("{v} {LOST_VAR} ({line})"))
    }

    /// The `if` and `in` of a command as one condition.
    fn condition(&self, c: &Command, out: &mut Out) -> Result<Option<String>, Untranslated> {
        let mut parts = Vec::new();
        if let Some(e) = &c.parts.if_exp {
            parts.push(self.expr(e, Use::Condition, out)?);
        }
        if let Some(r) = &c.parts.in_range {
            parts.push(in_range(r)?);
        }
        Ok(match parts.len() {
            0 => None,
            1 => parts.pop(),
            _ => Some(format!("({})", parts.join(" & "))),
        })
    }

    /// The steps a `by` prefix puts around a step: sorting for `bysort`, then
    /// grouping; `None` when there is no `by`.
    fn by(
        &mut self,
        c: &Command,
        out: &mut Out,
    ) -> Result<Option<(Option<String>, String)>, Untranslated> {
        let Some((varlist, sort)) = c.prefixes.iter().find_map(|p| match p {
            Prefix::By { varlist, sort, .. } => Some((varlist.clone(), *sort)),
            _ => None,
        }) else {
            return Ok(None);
        };
        // `bysort a (b):` sorts by a and b and groups by a
        let (group, within) = match varlist.split_once('(') {
            Some((g, w)) => (
                g.trim().to_string(),
                w.trim_end_matches(')').trim().to_string(),
            ),
            None => (varlist.trim().to_string(), String::new()),
        };
        let group_sel = select(&group)?;
        let order = |sel: String, me: &mut Self, out: &mut Out| {
            if me.mv_on(out) {
                me.helpers.insert("stata_sort_keys");
                out.package("vctrs");
                format!("dplyr::arrange(stata_sort_keys(dplyr::pick({sel})))")
            } else {
                format!("dplyr::arrange(dplyr::pick({sel}))")
            }
        };
        let arrange = if sort || !within.is_empty() {
            let all = format!("{group} {within}");
            Some(order(select(all.trim())?, self, out))
        } else {
            None
        };
        Ok(Some((arrange, self.group_by(&group_sel, out))))
    }

    /// `dplyr::group_by()` on the columns `sel`: where the data may hold `.a`
    /// to `.z`, also on `stata_tag_k` (`stata_tag_key`), so each missing value
    /// is a group of its own; [`Self::ungroup`] drops it again.
    fn group_by(&mut self, sel: &str, out: &mut Out) -> String {
        if self.mv_on(out) {
            self.helpers.insert("stata_tag_key");
            format!(
                "dplyr::group_by(dplyr::pick({sel}), stata_tag_k = stata_tag_key(dplyr::pick({sel})))"
            )
        } else {
            format!("dplyr::group_by(dplyr::pick({sel}))")
        }
    }

    /// What ends a [`Self::group_by`]: `dplyr::ungroup()`, and the key it
    /// may have added dropped.
    fn ungroup(&self) -> String {
        if self.tags.get() {
            "dplyr::ungroup() |> dplyr::select(-stata_tag_k)".into()
        } else {
            "dplyr::ungroup()".into()
        }
    }

    /// `data <- data |> step` with the `by` prefix's grouping around it.
    fn step(&mut self, c: &Command, step: String, out: &mut Out) -> Result<(), Untranslated> {
        let d = self.data()?;
        let mut steps = Vec::new();
        match self.by(c, out)? {
            Some((arrange, group)) => {
                steps.extend(arrange);
                steps.push(group);
                steps.push(step);
                steps.push(self.ungroup());
            }
            None => steps.push(step),
        }
        out.line(format!("{d} <- {d} |> {}", steps.join(" |> ")));
        Ok(())
    }

    /// `by g: command` for the statistics commands and the models: the command
    /// translated once against `stata_d`, then run on each group in turn in a
    /// loop at the top level, so that after a model `stata_b` and the rest are
    /// the last group's, which is Stata's `e()` after `by`.
    fn by_each(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        let Some((varlist, sort, options)) = c.prefixes.iter().find_map(|p| match p {
            Prefix::By {
                varlist,
                sort,
                options,
            } => Some((varlist.clone(), *sort, options.clone())),
            _ => None,
        }) else {
            return self.dispatch(c, out);
        };
        // `sort` is already in `sort`; `rc0` and the rest are not translated
        if let Some(o) = options
            .split([',', ' '])
            .map(str::trim)
            .find(|o| !o.is_empty() && *o != "sort")
        {
            return Err(no(format!("by with the option {o} is not translated yet")));
        }
        if c.parts.in_range.is_some() {
            return Err(no("'in' may not be combined with 'by'"));
        }
        let (group, within) = match varlist.split_once('(') {
            Some((g, w)) => (g.to_string(), w.trim_end_matches(')').to_string()),
            None => (varlist.clone(), String::new()),
        };
        let names = |s: &str| -> Result<Vec<String>, Untranslated> {
            s.split_whitespace()
                .map(|w| {
                    if is_name(w) {
                        Ok(w.to_string())
                    } else {
                        Err(no(format!(
                            "by {w}: only variable names written out are translated in a by prefix"
                        )))
                    }
                })
                .collect()
        };
        let (group, within) = (names(&group)?, names(&within)?);
        if group.is_empty() {
            return Err(no("by needs a variable"));
        }
        let d = self.data()?;
        let mut inner = c.clone();
        inner.prefixes.retain(|p| !matches!(p, Prefix::By { .. }));
        let saved = self.data.replace("stata_d".into());
        let mut body = Out::default();
        let done = self.dispatch(&inner, &mut body);
        self.data = saved;
        done?;
        let vector = |v: &[String]| {
            let v: Vec<String> = v.iter().map(|x| r_text(x)).collect();
            format!("c({})", v.join(", "))
        };
        // each of . and .a to .z a group of its own, in Stata's order
        let tags = self.mv_on(out);
        if sort {
            out.package("dplyr");
            let all: Vec<String> = group.iter().chain(&within).map(|v| r_name(v)).collect();
            if tags {
                self.helpers.insert("stata_sort_keys");
                out.package("vctrs");
                out.line(format!(
                    "{d} <- dplyr::arrange({d}, stata_sort_keys(dplyr::pick({})))",
                    all.join(", ")
                ));
            } else {
                out.line(format!("{d} <- dplyr::arrange({d}, {})", all.join(", ")));
            }
        }
        self.helpers.insert("stata_by_groups");
        let mut args = vec![d.clone(), vector(&group)];
        if !within.is_empty() {
            args.push(format!("within = {}", vector(&within)));
        }
        if sort {
            args.push("sorted = TRUE".into());
        }
        if tags {
            args.push("tags = TRUE".into());
        }
        out.line(format!(
            "for (stata_g in stata_by_groups({})) {{",
            args.join(", ")
        ));
        if !self.quiet(c) {
            out.line("cat(\"\\n-> \", stata_g$label, \"\\n\", sep = \"\")");
        }
        out.line(format!("stata_d <- {d}[stata_g$rows, , drop = FALSE]"));
        if body.code.iter().any(|l| l.contains("stata_perfect(")) {
            // Stata's by goes on to the next group after r(2000)
            out.line("tryCatch({");
            out.code.extend(body.code);
            out.line("}, stata_r2000 = function(e) cat(conditionMessage(e), \"\\n\", sep = \"\"))");
        } else {
            out.code.extend(body.code);
        }
        out.line("}");
        for cv in body.caveats {
            out.caveat(cv);
        }
        for p in body.packages {
            out.package(p);
        }
        out.caveat(
            "by: each group in turn, in sorted order with a missing value last, as in Stata; \
             after a model, the results kept are the last group's",
        );
        if !sort {
            out.caveat(
                "the rows must already be in order of the by variables; R checks the order \
                 itself and stops with Stata's not sorted",
            );
        }
        Ok(())
    }

    /// A command, with this: under `capture`, a line whose expression Stata
    /// itself would not read stops with Stata's return code, `_rc` says so and
    /// the do-file goes on (plan/stata/expression-errors.md). Without `capture`
    /// the line is refused as before: Stata ends the do-file there.
    fn command(&mut self, c: &Command) -> Result<RCode, Untranslated> {
        // a `[` after a blank is a weight to Stata, which generate does not take (r(101));
        // for the other commands that is not observed, so they are not converted
        let weighty = c.text.contains(" [");
        let generate = matches!(c.name.as_str(), "generate" | "gen");
        if c.prefixes.contains(&Prefix::Capture)
            && REJECTS_EXPRESSIONS.contains(&c.name.as_str())
            && (!weighty || generate)
        {
            let mut trial = self.clone();
            let done = trial.command_inner(c);
            let rc = match &done {
                Err(_) if generate && (weighty || c.parts.weight.is_some()) => Some(101),
                Err(Untranslated { stata_rc, .. }) if !weighty => stata_rc.as_ref().copied(),
                _ => None,
            };
            return match rc {
                Some(rc) => {
                    let mut fail = c.clone();
                    fail.name = "_rcraft_fail".to_string();
                    fail.parts = Default::default();
                    fail.options = Vec::new();
                    fail.parts.main = format!("{rc} {}", rejection_words(rc));
                    self.command_inner(&fail)
                }
                None => {
                    *self = trial;
                    done
                }
            };
        }
        self.command_inner(c)
    }

    fn command_inner(&mut self, c: &Command) -> Result<RCode, Untranslated> {
        // `frame name: command` and the lines of `frame name { }`: run in that frame
        if let Some(name) = c.prefixes.iter().find_map(|p| match p {
            Prefix::Frame(n) => Some(n.clone()),
            _ => None,
        }) {
            return self.in_frame(c, &name);
        }
        // a variable another command makes again: its storage is not known
        if !matches!(c.name.as_str(), "generate" | "replace") {
            for v in new_vars(c) {
                self.storage.remove(&v);
            }
        }
        if let Some(why) = self.uses_lost(c) {
            // Stata has the variable and runs the line: a model there
            // replaces e() (and r()), so neither is R's any more
            self.track_returned(c, false, why.contains(crate::dofile::KNOWN_WHEN_RUN), None);
            self.lose_estimates(c, &why);
            return Err(no(why));
        }
        if c.parts.weight.is_some() && !WEIGHTED.contains(&c.name.as_str()) {
            self.rows_unknown();
            return Err(no(format!("{} with weights is not translated yet", c.name)));
        }
        if let Some(c2) = self.restated(c) {
            return self.command(&c2);
        }
        let mut out = Out::default();
        let by = c.prefixes.iter().any(|p| matches!(p, Prefix::By { .. }));
        if MODELS.contains(&c.name.as_str()) {
            self.fit_ts = None;
        }
        // under by, each group is a slice of the data: L.x stays right only
        // when the groups are the panels
        let by_vars = c.prefixes.iter().find_map(|p| match p {
            Prefix::By { varlist, .. } => Some(varlist.trim().to_string()),
            _ => None,
        });
        if let Some(v) = by_vars {
            let text = format!(
                "{} {}",
                c.parts.main,
                c.parts.if_exp.as_deref().unwrap_or("")
            );
            if !ts::ts_words(&text).is_empty() && self.panel.as_deref() != Some(v.as_str()) {
                self.rows_unknown();
                return Err(no(
                    "by with time-series operators is translated only when by names the panel \
                     variable (Stata stops with \"not sorted\" when by's sort order is not the \
                     panel and time)",
                ));
            }
        }
        self.esample_new = false;
        self.r_new = None;
        self.e_new = false;
        self.e_kept = false;
        // what e() held before this line, to tell whether the line posted new results
        let e_before = self.e_ret.clone();
        if MODELS.contains(&c.name.as_str()) {
            self.svy_fit = false;
        }
        self.quiet_asked.set(false);
        self.drew.set(false);
        self.scalars_read.borrow_mut().clear();
        if MODELS.contains(&c.name.as_str()) {
            self.fit_robust = false;
            self.fit_cluster = false;
        }
        let done = if by && BY_EACH.contains(&c.name.as_str()) {
            self.by_each(c, &mut out)
        } else {
            self.dispatch(c, &mut out)
        };
        // a variable comes before a scalar of the same name, as in Stata
        let read = std::mem::take(&mut *self.scalars_read.borrow_mut());
        if let (Ok(()), Some(d), false) = (&done, &self.data, read.is_empty()) {
            let mut names: Vec<String> = Vec::new();
            for n in read {
                let n = r_text(&n);
                if !names.contains(&n) {
                    names.push(n);
                }
            }
            out.code.insert(
                0,
                format!("stata_scalar_clash({d}, c({}))", names.join(", ")),
            );
        }
        // who holds e() and r() now
        let r_left = self.r_new.take();
        let later = done
            .as_ref()
            .err()
            .is_some_and(|e| e.reason.contains(crate::dofile::KNOWN_WHEN_RUN));
        self.track_returned(c, done.is_ok(), later, r_left);
        self.links_after(c, done.is_ok());
        if !c.name.starts_with("_rcraft_") {
            self.saved_now = statsby::saved_after(c, done.is_ok(), self.saved_now);
            self.prev_eclass = self.e_new;
        }
        if done.is_ok() && MODELS.contains(&c.name.as_str()) {
            self.est_shown = Some(!silent(c));
        }
        if let Err(e) = &done {
            self.lose_estimates(c, &e.reason);
        }
        if done.is_ok() && MODELS.contains(&c.name.as_str()) && !self.e_new && !self.e_kept {
            self.e_ret =
                returned::Returned::Lost(format!("e() after {} is not kept in R yet", c.name));
        }
        // what rebuilds the data takes the characteristics R kept with it
        if done.is_ok()
            && self.chars_lost.is_none()
            && matches!(
                c.name.as_str(),
                "merge"
                    | "append"
                    | "reshape"
                    | "collapse"
                    | "contract"
                    | "xpose"
                    | "joinby"
                    | "expand"
                    | "expandcl"
                    | "fillin"
                    | "stack"
            )
        {
            self.chars_lost = Some(format!("{} rebuilds the data", c.name));
        }
        // a line that is not translated still runs in Stata, so it counts too
        // (putexcel only writes a spreadsheet, translated or not)
        let harmless = HARMLESS.contains(&c.name.as_str());
        if (done.is_err() && !harmless) || !LEAVE_DATA_ALONE.contains(&c.name.as_str()) {
            self.changed_since_fit = done.is_err() || !MODELS.contains(&c.name.as_str());
            if self.changed_since_fit {
                for f in self.stored_fits.values_mut() {
                    f.changed_since_fit = true;
                }
            }
        }
        // e(sample) holds while the rows stay where the model found them
        let name = c.name.as_str();
        let bysort = c
            .prefixes
            .iter()
            .any(|p| matches!(p, Prefix::By { sort: true, .. }));
        // values may change (Stata's e(sample) is a mark on the rows, so it
        // stays); rows may not be sorted, added or dropped
        let values_only = matches!(
            name,
            "replace"
                | "recode"
                | "egen"
                | "label"
                | "rename"
                | "destring"
                | "tostring"
                | "encode"
                | "decode"
                | "format"
                | "order"
                | "compress"
                | "center"
                | "winsor"
                | "winsor2"
                | "rangestat"
                | "nsplit"
                | "alpha"
                // ereturn post, esample() drops the variable it names
                | "ereturn"
                // a program's own lines are judged one by one
                | "_rcraft_program_begin"
                | "_rcraft_program_end"
        ) || (matches!(name, "drop" | "keep")
            && c.parts.if_exp.is_none()
            && c.parts.in_range.is_none());
        let rows_stay = (done.is_ok() || harmless)
            && !bysort
            && !matches!(name, "sort" | "gsort" | "tsset" | "xtset")
            && (MODELS.contains(&name) || LEAVE_DATA_ALONE.contains(&name) || values_only);
        if !rows_stay {
            for f in self.stored_fits.values_mut() {
                f.esample = false;
            }
        }
        self.esample = if MODELS.contains(&name) {
            done.is_ok() && self.esample_new && !by
        } else {
            self.esample && rows_stay
        };
        done?;
        if self.drew.get() {
            self.helpers.insert("stata_rng");
        }
        for v in new_vars(c) {
            self.lost_vars.remove(&v);
        }
        if MODELS.contains(&c.name.as_str()) {
            // new results, not stored yet
            self.active_store = None;
        }
        // eststo [name]: command, then the results are stored
        let est_prefix = c.prefixes.iter().find_map(|p| match p {
            Prefix::Eststo(n) => Some(n.clone()),
            _ => None,
        });
        if let Some(name) = est_prefix {
            let name = name.unwrap_or_else(|| format!("est{}", self.stored_fits.len() + 1));
            self.eststo_store(&name, &mut out)?;
        }
        if MODELS.contains(&c.name.as_str()) {
            self.weighted_fit = c.parts.weight.is_some();
            self.fit_fweight = matches!(&c.parts.weight, Some(w) if w.kind == crate::lang::syntax::WeightKind::Frequency);
            self.fit_weight = c.parts.weight.clone();
        }
        // a new fit: the last one's results go first, so that if R stops in this
        // one (a model RCraft declines when it sees the data), what reads e() or
        // _b[] afterwards stops too, not shows the model before
        if MODELS.contains(&c.name.as_str()) && self.e_new && !out.code.is_empty() {
            // (the last model is kept aside while the fit runs, and comes back if R
            // stops in it for a reason that is Stata's own, as Stata keeps e())
            let body = out.code.join("\n");
            out.code = vec![
                "stata_prev_fit <- mget(intersect(c(\"stata_e\", \"stata_b\", \"stata_vcov\", \"stata_df\", \"stata_estimates\", \"stata_esample\", \"stata_fit_failed\"), ls(sorted = FALSE)))\nrm(list = intersect(c(\"stata_e\", \"stata_b\", \"stata_vcov\", \"stata_df\", \"stata_estimates\"), ls(sorted = FALSE)))\nstata_fit_failed <- TRUE".to_string(),
                format!(
                    "withCallingHandlers({{\n{body}\nstata_fit_failed <- FALSE\n}}, error = stata_fit_restore)\nstata_prev_fit <- NULL"
                ),
            ];
            self.helpers.insert("stata_captured");
        } else if !out.code.is_empty()
            && self.e_ret != e_before
            && matches!(
                self.e_ret,
                returned::Returned::Kept { .. } | returned::Returned::Program { .. }
            )
        {
            // nl, suest, margins, post, estimates restore, ... posted new results:
            // once R has run them, a model that failed before them no longer
            // stands for e() (they keep the last results until then: margins
            // and nlcom, post read them); if R stops in them for a reason that is
            // not Stata's own error, what reads e() afterwards stops too
            out.code.push("stata_fit_failed <- FALSE".to_string());
            let body = out.code.join("\n");
            out.code = vec![format!(
                "withCallingHandlers({{\n{body}\n}}, error = stata_post_failed)"
            )];
            self.helpers.insert("stata_captured");
        }
        // tables cut long names to be unique among the data's variables, as Stata's do:
        // the names the line sees
        if (MODELS.contains(&c.name.as_str()) || NAME_TABLES.contains(&c.name.as_str()))
            && !out.code.is_empty()
            && self.data_lost.is_none()
        {
            if let Some(d) = self.data.clone() {
                // after a fit's clearing of the last results, which comes first
                let at = usize::from(
                    out.code
                        .first()
                        .is_some_and(|l| l.starts_with("stata_prev_fit <- mget(")),
                );
                out.code.insert(
                    at,
                    format!("stata_vars_now <- if (exists(\"{d}\")) names({d}) else character()"),
                );
            }
        }
        // a variable the line names that the data lack: Stata's own r(111) before
        // anything runs, so a model leaves the last one's results as they were
        if !out.code.is_empty() && self.data_lost.is_none() {
            if let Some(d) = self.data.clone() {
                let known = self
                    .scalars
                    .keys()
                    .chain(self.user_mats.iter())
                    .cloned()
                    .collect();
                // a number compared with a string, or a string with a number, in an if:
                // Stata's r(109), after the check that the names exist
                let kinds = namecheck::types(c, &known);
                if kinds.always {
                    out.code.insert(
                        0,
                        "stop(\"type mismatch (Stata: r(109))\", call. = FALSE)".to_string(),
                    );
                }
                if !kinds.pairs.is_empty() {
                    let list = kinds
                        .pairs
                        .iter()
                        .map(|(v, s)| {
                            format!("list({}, {})", r_text(v), if *s { "TRUE" } else { "FALSE" })
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    out.code.insert(
                        0,
                        format!(
                            "if (exists(\"{d}\") && any(vapply(list({list}), function(p) {{ v <- {d}[[p[[1]]]]; !is.null(v) && if (p[[2]]) !(is.character(v) || is.factor(v)) else is.character(v) }}, TRUE))) stop(\"type mismatch (Stata: r(109))\", call. = FALSE)"
                        ),
                    );
                }
                let names = namecheck::names(c, &known);
                if !names.is_empty() {
                    let list = names
                        .iter()
                        .map(|v| r_text(v))
                        .collect::<Vec<_>>()
                        .join(", ");
                    out.code.insert(
                        0,
                        format!(
                            "if (exists(\"{d}\") && !all(c({list}) %in% names({d}))) stop(\"variable \", setdiff(c({list}), names({d}))[1], \" not found (Stata: r(111))\", call. = FALSE)"
                        ),
                    );
                }
            }
        }
        // quietly (or capture): what the line prints is not shown
        if silent(c) && !self.quiet_asked.get() && !out.code.is_empty() {
            let body = out.code.join(
                "
",
            );
            out.code = vec![format!(
                "invisible(utils::capture.output({{
{body}
}}))"
            )];
        }
        if c.prefixes.contains(&Prefix::Capture) {
            // capture: an error is ignored and the do-file goes on; _rc says
            // whether there was one, and noisily shows Stata's message
            self.helpers.insert("stata_captured");
            let body = out.code.join("\n");
            let noisily = if silent(c) { "FALSE" } else { "TRUE" };
            out.code = vec![format!(
                "stata_rc <- tryCatch({{\n{body}\n0\n}}, error = function(e) stata_captured(e, {noisily}))"
            )];
        }
        if c.prefixes.contains(&Prefix::Replication) && !out.code.is_empty() {
            // a replication that stopped with an error runs no more of its lines
            let body = out.code.join(
                "
",
            );
            out.code = vec![format!(
                "if (!isTRUE(get0(\"stata_rep_failed\"))) tryCatch({{
{body}
}}, error = function(e) stata_rep_failed <<- TRUE)"
            )];
        }
        // the R helpers the line's expressions call
        for h in std::mem::take(&mut out.helpers) {
            self.helpers.insert(h);
        }
        out.done()
    }

    fn dispatch(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        let opts = Opts(&c.options);
        if self.sw.is_none() && c.prefixes.iter().any(|p| matches!(p, Prefix::Stepwise(_))) {
            return self.stepwise(c, out);
        }
        if self.sw.is_none() && c.prefixes.iter().any(|p| matches!(p, Prefix::Nestreg(_))) {
            return self.nestreg(c, out);
        }
        if matches!(c.name.as_str(), "regress" | "logit" | "probit")
            && resample::vce_jackknife(&opts)
        {
            return self.jackknife_vce(c, out);
        }
        // the word with no colon after it: not a prefix the reader could take
        if c.name == "stepwise" {
            return Err(no(
                "stepwise needs its command after a colon: stepwise, pr(#): regress y x1 x2",
            ));
        }
        if c.name == "nestreg" {
            return Err(no(
                "nestreg needs its command after a colon: nestreg: regress y (x1) (x2 x3)",
            ));
        }
        // only these leave the storage types of the variables `use` read as they were
        if !matches!(
            c.name.as_str(),
            "use"
                | "sort"
                | "gsort"
                | "keep"
                | "drop"
                | "summarize"
                | "sum"
                | "display"
                | "describe"
                | "list"
                | "tabulate"
                | "tab"
                | "count"
                | "assert"
                | "label"
                | "format"
                | "order"
                | "generate"
                | "gen"
                | "egen"
                | "scalar"
                | "local"
                | "global"
                | "set"
                | "mvdecode"
                | "mvencode"
        ) {
            self.file_types = None;
        }
        match c.name.as_str() {
            // a model's name alone shows its last fit again (Stata 19)
            "regress" | "logit" | "probit" | "poisson"
                if c.parts.main.trim().is_empty()
                    && c.parts.if_exp.is_none()
                    && c.parts.in_range.is_none()
                    && c.parts.weight.is_none() =>
            {
                self.model_replay(c, &opts, out)
            }
            "use" => self.use_(c, &opts, out),
            "save" | "saveold" => self.save(c, &opts, out),
            "import" => self.import(c, &opts, out),
            "insheet" => self.insheet(c, &opts, out),
            "export" => self.export(c, &opts, out),
            "split" => self.split(c, &opts, out),
            "input" => self.input(c, out),
            "confirm" => self.confirm(c, out),
            "format" => self.format(c, out),
            "postfile" | "post" | "postclose" | "postutil" => self.post_cmd(c, &opts, out),
            "file" => self.file(c, out),
            "generate" => self.generate(c, &opts, out),
            "replace" => self.replace(c, out),
            "drop" | "keep" => self.drop_keep(c, c.name == "keep", out),
            "rename" => self.rename(c, &opts, out),
            "sort" => self.sort(c, &opts, out),
            "gsort" => self.gsort(c, &opts, out),
            "order" => self.order(c, &opts, out),
            "label" => self.label(c, &opts, out),
            "count" => self.count(c, out),
            "levelsof" => self.levelsof(c, &opts, out),
            "mkmat" => self.mkmat(c, &opts, out),
            "svmat" => self.svmat(c, &opts, out),
            "_natscale" => self.natscale(c, out),
            "list" => self.list(c, &opts, out),
            "describe" => self.describe(c, out),
            "set" => self.set(c, out),
            "estimates" => self.estimates_cmd(c, out),
            "eststo" => self.eststo(c, &opts, out),
            "esttab" => self.esttab(c, &opts, out),
            "estpost" => self.estpost(c, &opts, out),
            "which" => self.which(c, &opts, out),
            "frame" | "cwf" | "pwf" => self.frame_cmd(c, &opts, out),
            "frames" => self.frames_cmd(c, &opts, out),
            "frlink" => self.frlink(c, &opts, out),
            "frget" => self.frget(c, &opts, out),
            "revrs" => self.revrs(c, &opts, out),
            "tabm" => self.tabm(c, &opts, out),
            "tabstat" => self.tabstat(c, &opts, out),
            "oneway" => self.oneway(c, &opts, out),
            "ci" => self.ci(c, &opts, out),
            "cii" => self.cii(c, &opts, out),
            "centile" => self.centile(c, &opts, out),
            "nlcom" => self.nlcom(c, &opts, out),
            "testnl" => self.testnl(c, &opts, out),
            "contrast" | "pwcompare" => self.contrast_cmd(c, &opts, out),
            "hausman" => self.hausman_cmd(c, &opts, out),
            "lrtest" => self.lrtest_cmd(c, &opts, out),
            "predictnl" => self.predictnl_cmd(c, &opts, out),
            // prop is proportion (Stata 19; propo and the like are not)
            "mean" | "total" | "proportion" | "prop" | "ratio" => {
                let kind = if c.name == "prop" {
                    "proportion".to_string()
                } else {
                    c.name.clone()
                };
                self.meanest(c, &kind, &opts, out)
            }
            "sktest" => self.sktest(c, &opts, out),
            "sdtest" => self.sdtest(c, &opts, out),
            "table" => self.table(c, &opts, out),
            "pca" => self.pca(c, &opts, out),
            "ranksum" | "signrank" | "signtest" | "kwallis" | "spearman" | "ktau" => {
                self.rank_test(c, &opts, out)
            }
            "power" => self.power(c, &opts, out),
            "cs" | "csi" | "cc" | "cci" | "ir" | "iri" => self.epitab(c, &opts, out),
            "mvtest" => self.mvtest(c, &opts, out),
            "manova" => self.manova(c, &opts, out),
            "canon" => self.canon(c, &opts, out),
            "discrim" => self.discrim(c, &opts, out),
            "mds" => self.mds(c, &opts, out),
            "cluster" => self.cluster(c, &opts, out),
            "mprobit" => self.choice_fit(c, &opts, out, "mprobit"),
            "slogit" => self.choice_fit(c, &opts, out, "slogit"),
            "nlogit" => self.nlogit(c, out),
            "nlogitgen" => self.nlogitgen(c, out),
            "nlogittree" => self.nlogittree(c, &opts, out),
            "tabodds" => self.tabodds(c, &opts, out),
            "factor" => self.factor(c, &opts, out),
            "rotate" => self.rotate(c, &opts, out),
            "kap" => self.kap(c, &opts, out),
            "icc" => self.icc(c, &opts, out),
            "mhodds" => self.mhodds(c, &opts, out),
            "lroc" => self.lroc(c, &opts, out),
            "listcoef" => self.listcoef(c, &opts, out),
            "fitstat" => self.fitstat(c, &opts, out),
            "mtable" => self.mtable(c, &opts, out),
            "mchange" => self.mchange(c, &opts, out),
            "mgen" => self.mgen(c, &opts, out),
            "tetrachoric" => self.tetrachoric(c, &opts, out),
            "sdtesti" => self.sdtesti(c, &opts, out),
            "anovaplot" => self.anovaplot(c, &opts, out),
            "prtest" => self.prtest(c, &opts, out),
            "pdslasso" => self.pdslasso(c, &opts, out),
            "lasso" | "elasticnet" | "sqrtlasso" => self.lasso(c, &opts, out),
            "lassoinfo" if self.infer_active().is_some() => self.infer_info(c, out),
            "lassoselect" | "lassoknots" | "lassocoef" | "lassoinfo" => {
                self.lasso_after(c, &opts, out)
            }
            "dsregress" | "poregress" | "xporegress" | "dslogit" | "pologit" | "xpologit"
            | "dspoisson" | "popoisson" | "xpopoisson" => self.infer(c, &opts, out),
            "cmset" => self.cmset(c, &opts, out),
            "cmclogit" => self.cmclogit(c, &opts, out),
            "rreg" => self.rreg(c, &opts, out),
            "medeff" => self.medeff(c, &opts, out),
            "nl" => self.nl(c, &opts, out),
            "nlsur" | "_rcraft_nlsur_fit" => self.nlsur(c, &opts, out),
            "_rcraft_nlsur_begin" => self.nlsur_eval_begin(c, &opts, out),
            "_rcraft_nlsur_at" => self.nlsur_eval_at(out),
            "_rcraft_nlsur_collect" => self.nlsur_eval_collect(c, out),
            "constraint" => self.constraint(c, out),
            "cnsreg" => self.cnsreg(c, &opts, out),
            "logistic" => self.logistic(c, &opts, out),
            "sureg" => self.sureg(c, &opts, out),
            "areg" => self.areg(c, &opts, out),
            "qreg" => self.qreg(c, &opts, out),
            "tobit" => self.tobit(c, &opts, out),
            "intreg" => self.intreg(c, &opts, out),
            "truncreg" => self.truncreg(c, &opts, out),
            "cloglog" => self.cloglog(c, &opts, out),
            "hetprobit" => self.hetprobit(c, &opts, out),
            "heckman" => self.heckman(c, &opts, out),
            "fracreg" => self.fracreg(c, &opts, out),
            "betareg" => self.betareg(c, &opts, out),
            "boxcox" => self.boxcox(c, &opts, out),
            "zip" | "zinb" | "tpoisson" | "tnbreg" | "ztp" | "ztnb" => self.zcount(c, &opts, out),
            "xi" => self.xi(c, out),
            "mvreg" => self.mvreg(c, &opts, out),
            "marginsplot" => self.marginsplot(c, &opts, out),
            "estadd" => self.estadd(c, &opts, out),
            "erase" | "rm" => self.erase(c, out),
            "type" => self.type_file(c, &opts, out),
            "infix" => self.infix(c, &opts, out),
            "infile" => self.infile(c, &opts, out),
            "assert" => self.assert(c, &opts, out),
            "fvset" => self.fvset(c, out),
            "compress" => {
                if let Some(o) = opts.other(&[("nocoalesce", 10)]) {
                    return Err(no(format!("compress with the option {o} is not translated")));
                }
                out.caveat(
                    "nothing to do in R: R has no storage types to make smaller (Stata lists each variable it changes and the bytes saved)",
                );
                Ok(())
            }
            "bsample" => self.bsample(c, &opts, out),
            "bootstrap" => self.bootstrap(c, out),
            "jackknife" => self.jackknife(c, out),
            // the do-file runner writes these out replication by replication
            "permute" | "simulate" => Err(no(format!(
                "{} is translated when a do-file runs it (each replication is written out as lines), not as one typed line",
                c.name
            ))),
            "statsby" => self.statsby(c, out),
            "_rcraft_pm_begin" => self.pm_begin(c, out),
            "_rcraft_pm_loop" => self.pm_loop(c, out),
            "_rcraft_sm_loop" => self.sm_loop(c, out),
            "_rcraft_pm_collect" => self.pm_collect(c, out),
            "_rcraft_pm_shuffle" => self.pm_shuffle(c, out),
            "_rcraft_pm_end" => self.pm_end(c, out),
            "_rcraft_sm_begin" => self.sm_begin(c, out),
            "_rcraft_sm_collect" => self.sm_collect(c, out),
            "_rcraft_sm_end" => self.sm_end(c, out),
            "_rcraft_rs_fail" => self.rs_fail(c, out),
            "rolling" => self.rolling(c, out),
            "clear" => {
                // clear all drops every frame but default as well
                let all = c.parts.main.split_whitespace().any(|w| w == "all" || w == "*");
                if all && (!self.frames.is_empty() || self.frame.is_some()) {
                    return self.frames_reset(out);
                }
                if let Some(d) = self.data.take() {
                    out.line(format!("rm({d})"));
                }
                self.chars_lost = None;
                self.data_lost = None;
                self.kinds.clear();
                self.storage.clear();
                self.fv_base.clear();
                self.forget_ts();
                self.label_sets.clear();
                Ok(())
            }
            "version" => {
                self.version(c);
                out.caveat("nothing to do in R: version sets how Stata reads the do-file");
                Ok(())
            }
            "preserve" => self.preserve(c, &opts, out),
            "expand" => self.expand(c, &opts, out),
            "restore" => self.restore(c, &opts, out),
            "recode" => self.recode(c, &opts, out),
            "egen" => self.egen(c, &opts, out),
            "merge" => self.merge(c, &opts, out),
            "append" => self.append(c, &opts, out),
            "reshape" => self.reshape(c, &opts, out),
            "collapse" => self.collapse(c, &opts, out),
            "xpose" => self.xpose(c, &opts, out),
            "duplicates" => self.duplicates(c, &opts, out),
            "isid" => self.isid(c, &opts, out),
            "survwgt" => self.survwgt(c, &opts, out),
            "contract" => self.contract(c, &opts, out),
            "clonevar" => self.clonevar(c, &opts, out),
            "char" => self.char_cmd(c, out),
            "notes" | "note" => self.notes_cmd(c, out),
            "labelbook" => self.labelbook(c, &opts, out),
            "compare" => self.compare(c, &opts, out),
            "ds" => self.ds(c, &opts, out),
            "lookfor" => self.lookfor(c, &opts, out),
            "misstable" => self.misstable(c, &opts, out),
            "mvdecode" | "mvencode" => self.mvcode(c, &opts, out),
            "fillin" => self.fillin(c, &opts, out),
            "expandcl" => self.expandcl(c, &opts, out),
            "joinby" => self.joinby(c, &opts, out),
            "recast" => self.recast(c, &opts, out),
            "isvar" => self.isvar(c, &opts, out),
            "suest" => self.suest(c, &opts, out),
            "codebook" => self.codebook(c, out),
            "center" => self.center(c, &opts, out),
            "winsor" => self.winsor(c, &opts, out),
            "winsor2" => self.winsor2(c, &opts, out),
            "unique" => self.unique(c, &opts, out),
            "distinct" => self.distinct(c, &opts, out),
            "rangestat" => self.rangestat(c, &opts, out),
            "nsplit" => self.nsplit(c, &opts, out),
            "alpha" => self.alpha(c, &opts, out),
            "outreg" => self.outreg(c, &opts, out),
            "frmttable" => self.frmttable(c, &opts, out),
            "mata" => self.mata_line(c, out),
            "filefilter" => self.filefilter(c, &opts, out),
            "mkdir" | "rmdir" => self.mkdir(c, &opts, out),
            "outsheet" => self.outsheet(c, &opts, out),
            "outfile" => self.outfile(c, &opts, out),
            "snapshot" => self.snapshot(c, &opts, out),
            "fdasave" => self.fdasave(c, &opts, out),
            "fdause" => self.fdause(c, &opts, out),
            "putexcel" => self.putexcel(c, &opts, out),
            "putdocx" | "putpdf" => self.putdoc(c, &opts, out),
            "asdoc" | "asdocx" => self.asdoc(c, out),
            "markdown" => self.markdown(c, &opts, out),
            // query shows Stata's settings, which R does not have
            "query" => {
                out.caveat("nothing to do in R: query only shows Stata's own settings");
                Ok(())
            }
            // grstyle (SSC) only builds a graph scheme, as set scheme chooses one
            "grstyle" => {
                out.caveat("nothing to do in R: grstyle only changes how Stata's graphs look; RCraft's graphs keep their own");
                Ok(())
            }
            "encode" => self.encode(c, &opts, out),
            "decode" => self.decode(c, &opts, out),
            "destring" => self.destring(c, &opts, out),
            "tostring" => self.tostring(c, &opts, out),
            "summarize" => self.summarize(c, &opts, out),
            "tabulate" => self.tabulate(c, &opts, out),
            "correlate" => self.correlate(c, &opts, out),
            "tab1" => self.tab1(c, &opts, out),
            "tab2" => self.tab2(c, &opts, out),
            "pwcorr" => self.pwcorr(c, &opts, out),
            "ttest" => self.ttest(c, &opts, out),
            "ttesti" => self.ttesti(c, &opts, out),
            "regress" => self.regress(c, &opts, out),
            "logit" => self.ml(c, &opts, out, model::Fit::Logit),
            "probit" => self.ml(c, &opts, out, model::Fit::Probit),
            "poisson" => self.ml(c, &opts, out, model::Fit::Poisson),
            "nbreg" => self.ml(c, &opts, out, model::Fit::Nbreg),
            "ologit" => self.ml(c, &opts, out, model::Fit::Ologit),
            "oprobit" => self.ml(c, &opts, out, model::Fit::Oprobit),
            "mlogit" => self.ml(c, &opts, out, model::Fit::Mlogit),
            "predict" => self.predict(c, &opts, out),
            "test" => self.test(c, &opts, out),
            "testparm" => self.testparm(c, &opts, out),
            "lincom" => self.lincom(c, &opts, out),
            "estat" => self.estat(c, &opts, out),
            "margins" => self.margins(c, &opts, out),
            "anova" => self.anova(c, &opts, out),
            "xtset" => self.xtset(c, &opts, out),
            "tsset" => self.tsset(c, &opts, out),
            "tsfill" => self.tsfill(c, &opts, out),
            "xtdescribe" => self.xtdescribe(c, &opts, out),
            "xtsum" => self.xtsum(c, &opts, out),
            "xttab" => self.xttab(c, &opts, out),
            "tsreport" => self.tsreport(c, &opts, out),
            "dfuller" | "pperron" | "dfgls" | "corrgram" | "wntestq" => self.tstest(c, &opts, out),
            "xtunitroot" => self.xtunitroot(c, &opts, out),
            "varsoc" => self.varsoc(c, &opts, out),
            "tsappend" => self.tsappend(c, &opts, out),
            "xtreg" => self.xtreg(c, &opts, out),
            "xtregar" => self.xtregar(c, &opts, out),
            "arima" => self.arima(c, &opts, out),
            "sspace" => self.sspace(c, &opts, out),
            "ucm" => self.ucm(c, &opts, out),
            "dfactor" => self.dfactor(c, &opts, out),
            "xtabond" | "xtdpdsys" | "xtdpd" => self.xtdpd(c, &opts, out),
            "npregress" => self.npregress(c, &opts, out),
            "lpoly" => self.lpoly(c, &opts, out),
            "ivprobit" => self.ivprobit(c, &opts, out),
            "spset" => self.spset(c, &opts, out),
            "spmatrix" => self.spmatrix(c, &opts, out),
            "spregress" => Err(no(spatial::SPREGRESS_REFUSED)),
            "prais" | "newey" => self.tsreg(c, &opts, out),
            "ivregress" => self.ivregress(c, &opts, out),
            w if crate::lang::syntax::abbrev(w, "histogram", 4) => self.histogram(c, &opts, out),
            w if crate::lang::syntax::abbrev(w, "kdensity", 5) => self.kdensity(c, &opts, out),
            w if crate::lang::syntax::abbrev(w, "scatter", 2) => {
                self.twoway(c, &opts, out, Some("scatter"))
            }
            "line" => self.twoway(c, &opts, out, Some("line")),
            w if crate::lang::syntax::abbrev(w, "connected", 4) => {
                self.twoway(c, &opts, out, Some("connected"))
            }
            w if crate::lang::syntax::abbrev(w, "twoway", 2) => self.twoway(c, &opts, out, None),
            w if crate::lang::syntax::abbrev(w, "graph", 2) => self.graph(c, &opts, out),
            "lowess" => self.lowess(c, &opts, out),
            "qnorm" => self.normal_plot(c, &opts, out, true),
            "pnorm" => self.normal_plot(c, &opts, out, false),
            "rvfplot" => self.rvfplot(c, &opts, out),
            "avplot" => self.avplot(c, &opts, out),
            "screeplot" => self.screeplot(c, &opts, out),
            "stset" => self.stset(c, &opts, out),
            "stcox" => self.stcox(c, &opts, out),
            "stdescribe" => self.stdescribe(c, &opts, out),
            "streg" => self.streg(c, &opts, out),
            "stcurve" => self.stcurve(c, &opts, out),
            "stsum" => self.stsum(c, &opts, out),
            "sts" => self.sts(c, &opts, out),
            "stptime" => self.stptime(c, &opts, out),
            "stir" => self.stir(c, &opts, out),
            "ltable" => self.ltable(c, &opts, out),
            "clogit" => self.clogit(c, &opts, out),
            "glm" => self.ml(c, &opts, out, model::Fit::Glm),
            "robreg" => self.robreg(c, &opts, out),
            "reghdfe" => self.reghdfe(c, &opts, out),
            "cluster2" => self.cluster2(c, &opts, out),
            "asclogit" => self.asclogit(c, &opts, out),
            "drawnorm" => self.drawnorm(c, &opts, out),
            "_pctile" => self.pctile_r(c, &opts, out),
            "svyset" => self.svyset(c, out),
            "svydescribe" => self.svydescribe(c, out),
            "svy" => self.svy(c, out),
            "outreg2" => self.outreg2(c, &opts, out),
            "fre" => self.fre(c, &opts, out),
            "coefplot" => self.coefplot(c, out),
            "parmest" => self.parmest(c, &opts, out),
            "xtile" => self.xtile(c, &opts, out),
            "pctile" => self.pctile(c, &opts, out),
            "cumul" => self.cumul(c, &opts, out),
            "pcorr" => self.pcorr(c, &opts, out),
            "robvar" => self.robvar(c, &opts, out),
            "bitest" => self.bitest(c, &opts, out),
            "bitesti" => self.bitesti(c, &opts, out),
            "swilk" => self.swilk(c, &opts, out),
            "inspect" => self.inspect(c, &opts, out),
            "dstdize" => self.dstdize(c, &opts, out),
            "pwmean" => self.pwmean(c, &opts, out),
            "display" => self.display(c, out),
            "return"
                if matches!(
                    c.parts.main.split_whitespace().next(),
                    Some("scalar" | "local" | "clear" | "matrix" | "add")
                ) =>
            {
                self.program_return(c, out)
            }
            "_rcraft_program_begin" => self.program_begin(c, out),
            "_rcraft_program_end" => self.program_end(c, out),
            // a line the runner knows fails in Stata, under capture: `code message`
            // error #: Stata stops with that return code (error 0 does nothing)
            "error" => match c.parts.main.trim().parse::<u32>() {
                Ok(0) => Ok(()),
                Ok(k) => {
                    out.line(format!(
                        "stop({}, call. = FALSE)",
                        r_text(&format!("error {k} (Stata: r({k}))"))
                    ));
                    Ok(())
                }
                Err(_) => Err(no("error with an expression is not translated yet")),
            },
            "_rcraft_fail" => {
                let (code, msg) = first_word(&c.parts.main);
                out.line(format!(
                    "stop({}, call. = FALSE)",
                    r_text(&format!("{msg} (Stata: r({code}))"))
                ));
                Ok(())
            }
            "ereturn" => self.ereturn(c, out),
            "return" => self.list_returned(c, out),
            "matrix" => self.matrix(c, out),
            "scalar" => self.scalar(c, out),
            "ssc" => self.ssc(c, out),
            "net" => Err(no(
                "net fetches Stata add-ons, which are out of scope; an R package can be installed with rc install (P2B.11)",
            )),
            "cd" => {
                let dir = file_name(&c.parts.main, "");
                if dir.is_empty() {
                    // `cd` and `cd ""`: Stata 19 on Windows prints the folder
                    // and stays (plan/stata/cd.md); elsewhere it goes to the
                    // home folder, which is not checked, so R stops there
                    out.line("if (.Platform$OS.type == \"windows\") cat(getwd(), \"\\n\", sep = \"\") else stop(\"cd without a folder goes to the home folder in Stata on this system, which RCraft does not translate\", call. = FALSE)");
                    return Ok(());
                }
                out.line(format!("setwd({})", r_text(&dir)));
                self.folder = if is_absolute(&dir) {
                    Some(dir.trim_end_matches('/').to_string())
                } else {
                    self.folder.as_ref().map(|f| format!("{f}/{}", dir.trim_end_matches('/')))
                };
                Ok(())
            }
            "pwd" => {
                out.line("cat(getwd(), \"\n\", sep = \"\")");
                Ok(())
            }
            "log" | "cmdlog" => {
                out.caveat(format!(
                    "nothing to do in R: RCraft keeps what runs itself (Results, and the do-file run's own log), so {} writes no file",
                    c.name
                ));
                Ok(())
            }
            "browse" | "edit" => {
                out.caveat(format!(
                    "nothing to do in R: {} opens Stata's Data Editor; in RCraft the data are in the Data view",
                    c.name
                ));
                Ok(())
            }
            "pause" | "more" | "discard" | "sleep" | "beep" => {
                out.caveat(format!(
                    "nothing to do in R: {} only changes how Stata runs",
                    c.name
                ));
                Ok(())
            }
            "sysuse" | "webuse" => Err(no(format!(
                "{} loads Stata's example datasets, which RCraft cannot ship; open your own file with use or File > Use my file",
                c.name
            ))),
            other => match crate::coverage::did_you_mean(other) {
                Some(m) => Err(no(format!(
                    "{other} is not a Stata command (Stata: unrecognized command, r(199)); did you mean {m}?"
                ))),
                None => Err(no(format!("{other} is not translated yet"))),
            },
        }
    }

    /// Whether the line prints nothing; the command then leaves its output out
    /// itself, and the line's R is not wrapped to hide it.
    fn quiet(&self, c: &Command) -> bool {
        self.quiet_asked.set(true);
        silent(c)
    }

    /// `capture which name` (or quietly): Stata prints nothing and sets _rc, 0 when
    /// the command is found and 111 when not (a program defined in the do-file is
    /// not, as which looks for files). RCraft answers for itself: found when it
    /// translates the command, the estout package for its esttab, eststo, estadd
    /// and estpost; an add-on it does not translate counts as not installed.
    fn which(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[]) {
            return Err(no(format!(
                "which with the option {o} is not translated yet"
            )));
        }
        let words: Vec<&str> = c.parts.main.split_whitespace().collect();
        let [name] = words.as_slice() else {
            return Err(no("which of other than one command is not translated yet"));
        };
        if !silent(c) {
            return Err(no(
                "which without capture or quietly is not translated (it lists the command's file)",
            ));
        }
        let found = name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            && (crate::complete::COMMANDS.contains(name) || *name == "estout");
        out.line(if found {
            "invisible(NULL)".to_string()
        } else {
            format!(
                "stop({}, call. = FALSE)",
                r_text(&format!(
                    "command {name} not found as either built-in or ado-file (Stata: r(111))"
                ))
            )
        });
        out.caveat("which: a command is found when RCraft translates it (an add-on it does not translate counts as not installed)");
        Ok(())
    }

    // ---------------- files ----------------

    fn use_(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("clear", 5), ("nolabel", 5)]) {
            return Err(no(format!("use with the option {o} is not translated yet")));
        }
        let (vars, file) = match &c.using {
            Some(f) => (
                Some(c.parts.main.clone()).filter(|v| !v.trim().is_empty()),
                f.clone(),
            ),
            None => (None, c.parts.main.clone()),
        };
        if file.trim().is_empty() {
            return Err(no("use needs a file name"));
        }
        let path = file_name(&file, "dta");
        let name = frame_name(&path);
        out.package("haven");
        let mut read = format!("haven::read_dta({}", r_text(&path));
        if let Some(v) = &vars {
            read.push_str(&format!(", col_select = {}", select(v)?));
        }
        read.push(')');
        let mut steps = vec![read];
        // the characteristics the file holds
        self.helpers.insert("stata_dta_chars_layout");
        steps.push(format!("stata_chars_read({})", r_text(&path)));
        self.chars_lost = None;
        if opts.has("nolabel", 5) {
            steps.push("haven::zap_labels()".into());
        }
        self.data = Some(name.clone());
        // the label sets and fvset bases are the file's: those it was saved
        // with when this do-file saved it, none known otherwise
        let kept = self
            .saved
            .get(&self.file_key(&path))
            .cloned()
            .unwrap_or_default();
        self.fv_base = kept.fv_base;
        self.label_sets = kept.label_sets;
        self.ts_unknown = !self.saved.contains_key(&self.file_key(&path));
        // a file this do-file did not save may hold .a to .z (tagged NAs)
        if self.ts_unknown {
            self.tags.set(true);
        }
        self.panel = kept.panel;
        self.panel_time = kept.panel_time;
        self.ts_delta = kept.ts_delta;
        // a file this do-file did not save: its header has the storage types
        self.file_types = if self.ts_unknown {
            Some(path.clone())
        } else {
            None
        };
        self.file = Some(path);
        // a file this do-file saved keeps its variables' kinds and storage types
        self.kinds = kept.kinds;
        self.storage = kept.storage;
        if let Some(cond) = self.condition(c, out)? {
            steps.push(format!("dplyr::filter({cond})"));
        }
        out.line(format!("{name} <- {}", steps.join(" |> ")));
        Ok(())
    }

    fn save(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("replace", 7), ("version", 1), ("nolabel", 5)]) {
            return Err(no(format!(
                "save with the option {o} is not translated yet"
            )));
        }
        let d = self.data()?;
        let path = if c.parts.main.trim().is_empty() {
            self.file
                .clone()
                .ok_or_else(|| no("save needs a file name here"))?
        } else {
            file_name(&c.parts.main, "dta")
        };
        out.package("haven");
        if !opts.has("replace", 7) {
            out.line(format!(
                "if (file.exists({p})) stop(\"file {e} already exists\")",
                p = r_text(&path),
                e = path.replace('\\', "/").replace('"', "")
            ));
        }
        out.line(format!("haven::write_dta({d}, {})", r_text(&path)));
        // the characteristics go into the file as Stata keeps them
        self.helpers.insert("stata_dta_chars_layout");
        out.line(format!("stata_chars_write({}, {d})", r_text(&path)));
        self.saved.insert(
            self.file_key(&path),
            Kept {
                fv_base: self.fv_base.clone(),
                label_sets: self.label_sets.clone(),
                panel: self.panel.clone(),
                panel_time: self.panel_time.clone(),
                ts_delta: self.ts_delta.clone(),
                kinds: self.kinds.clone(),
                storage: self.storage.clone(),
            },
        );
        self.file = Some(path);
        Ok(())
    }

    fn import(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        let (kind, rest) = first_word(&c.parts.main);
        let file = c
            .using
            .clone()
            .or_else(|| Some(rest.to_string()).filter(|r| !r.is_empty()))
            .ok_or_else(|| no("import needs a file name"))?;
        if c.using.is_some() && !rest.is_empty() {
            return Err(no(
                "import of chosen variables (varlist using) is not translated yet",
            ));
        }
        let path = file_name(&file, "");
        let name = frame_name(&path);
        let mut steps: Vec<String> = Vec::new();
        match kind {
            k if "delimited".starts_with(k) && k.len() >= 5 => {
                if let Some(o) = opts.other(&[
                    ("clear", 5),
                    ("delimiters", 5),
                    ("varnames", 7),
                    ("case", 4),
                    ("encoding", 8),
                    ("asdouble", 8),
                    ("asfloat", 7),
                    ("stringcols", 7),
                ]) {
                    return Err(no(format!(
                        "import delimited with the option {o} is not translated yet"
                    )));
                }
                out.package("readr");
                let mut args = vec![r_text(&path)];
                match opts.arg("delimiters", 5).as_deref() {
                    Some("tab") | Some("\\t") => args.push("delim = \"\\t\"".into()),
                    Some("whitespace") => {
                        return Err(no(
                            "import delimited with delimiters(whitespace) is not translated yet",
                        ))
                    }
                    Some(d) => args.push(format!("delim = {}", r_text(d))),
                    None => {}
                }
                match opts.arg("varnames", 7).as_deref() {
                    None | Some("1") => {}
                    Some("nonames") => args.push("col_names = FALSE".into()),
                    Some(v) => {
                        return Err(no(format!(
                            "import delimited with varnames({v}) is not translated yet"
                        )))
                    }
                }
                if let Some(e) = opts.arg("encoding", 8) {
                    args.push(format!("locale = readr::locale(encoding = {})", r_text(&e)));
                }
                // every column as text: stringcols(_all)
                let all_text = match opts.arg("stringcols", 7).as_deref().map(str::trim) {
                    None => false,
                    Some("_all" | "*") => true,
                    Some(v) => {
                        return Err(no(format!(
                            "import delimited with stringcols({v}) is not translated yet (stringcols(_all) is)"
                        )))
                    }
                };
                if all_text {
                    args.push("col_types = readr::cols(.default = \"c\")".into());
                }
                // empty cells are missing, "NA" is text, as in Stata
                args.push("na = \"\"".into());
                args.push("show_col_types = FALSE".into());
                self.helpers.insert("stata_read_delim");
                steps.push(format!("stata_read_delim({})", args.join(", ")));
                steps.push("as.data.frame()".into());
                if all_text {
                    // an empty cell of a string is "" in Stata
                    steps.push(
                        "dplyr::mutate(dplyr::across(dplyr::everything(), \\(v) dplyr::coalesce(v, \"\")))"
                            .into(),
                    );
                }
                // Stata stores a column with decimals as float, unless asdouble
                if !opts.has("asdouble", 8) && !self.type_double && !all_text {
                    self.helpers.insert("stata_float");
                    self.helpers.insert("stata_import_float");
                    steps.push("stata_import_float()".into());
                    out.caveat(
                        "numbers with decimals are stored as floats, as Stata's import delimited \
                         stores them (asdouble keeps them double)",
                    );
                }
                if opts.arg("varnames", 7).as_deref() == Some("nonames") {
                    steps.push("(\\(d) stats::setNames(d, paste0(\"v\", seq_along(d))))()".into());
                    out.caveat(
                        "columns are named v1, v2, ... as Stata does without variable names",
                    );
                }
                match opts.arg("case", 4).as_deref() {
                    None | Some("lower") => steps.push("dplyr::rename_with(tolower)".into()),
                    Some("upper") => steps.push("dplyr::rename_with(toupper)".into()),
                    Some("preserve") => {}
                    Some(v) => {
                        return Err(no(format!(
                            "import delimited with case({v}) is not translated"
                        )))
                    }
                }
                out.caveat(
                    "column names that are not valid Stata names are made valid by R's rules, \
                     which can differ from Stata's",
                );
            }
            k if "excel".starts_with(k) && k.len() >= 3 => {
                if let Some(o) = opts.other(&[
                    ("clear", 5),
                    ("sheet", 5),
                    ("firstrow", 5),
                    ("cellrange", 4),
                    ("case", 4),
                    ("allstring", 8),
                ]) {
                    return Err(no(format!(
                        "import excel with the option {o} is not translated yet"
                    )));
                }
                out.package("readxl");
                let mut args = vec![r_text(&path)];
                if let Some(s) = opts.arg("sheet", 5) {
                    args.push(format!("sheet = {}", r_text(&s)));
                }
                let first_col = match opts.arg("cellrange", 4) {
                    Some(r) => {
                        let range = if r.contains(':') {
                            r.clone()
                        } else {
                            format!("{r}:XFD1048576")
                        };
                        args.push(format!("range = {}", r_text(&range)));
                        excel_column(&r).unwrap_or(1)
                    }
                    None => 1,
                };
                let firstrow = opts.has("firstrow", 5);
                if !firstrow {
                    args.push("col_names = FALSE".into());
                    args.push(".name_repair = \"minimal\"".into());
                }
                if opts.has("allstring", 8) {
                    args.push("col_types = \"text\"".into());
                }
                steps.push(format!("readxl::read_excel({})", args.join(", ")));
                steps.push("as.data.frame()".into());
                if !firstrow {
                    self.helpers.insert("stata_excel_names");
                    steps.push(format!(
                        "(\\(x) stats::setNames(x, stata_excel_names(ncol(x), {first_col})))()"
                    ));
                }
                match opts.arg("case", 4).as_deref() {
                    None | Some("preserve") => {}
                    Some("lower") => steps.push("dplyr::rename_with(tolower)".into()),
                    Some("upper") => steps.push("dplyr::rename_with(toupper)".into()),
                    Some(v) => {
                        return Err(no(format!("import excel with case({v}) is not translated")))
                    }
                }
            }
            other => return Err(no(format!("import {other} is not translated yet"))),
        }
        // text cells that are empty are "" in Stata, not missing
        steps.push(
            "dplyr::mutate(dplyr::across(dplyr::where(is.character), \\(v) dplyr::coalesce(v, \"\")))".into(),
        );
        out.package("dplyr");
        out.line(format!("{name} <- {}", steps.join(" |> ")));
        // Stata 19's count line (import delimited's encoding line is printed as it reads)
        if ("delimited".starts_with(kind) && kind.len() >= 5)
            || ("excel".starts_with(kind) && kind.len() >= 3)
        {
            out.line(format!(
                "cat(\"(\", ncol({name}), if (ncol({name}) == 1) \" var, \" else \" vars, \", format(nrow({name}), big.mark = \",\", scientific = FALSE), \" obs)\\n\", sep = \"\")"
            ));
        }
        self.data = Some(name);
        self.file = None;
        self.kinds.clear();
        self.storage.clear();
        self.fv_base.clear();
        self.forget_ts();
        self.label_sets.clear();
        Ok(())
    }

    // ---------------- new and changed variables ----------------

    fn generate(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("before", 3), ("after", 1)]) {
            // an option generate does not have: Stata's r(198), the line changes nothing
            return Err(Untranslated {
                reason: format!("generate has no option {o} (Stata stops: r(198))"),
                stata_rc: Some(198),
            });
        }
        let (lhs, rhs) = c
            .parts
            .main
            .split_once('=')
            .ok_or_else(|| no("generate needs `newvar = exp`"))?;
        let words: Vec<&str> = lhs.split_whitespace().collect();
        let (ty, var) = match words.as_slice() {
            [v] => ("float", *v),
            [t, v] => (*t, *v),
            _ => return Err(no("generate needs one new variable name")),
        };
        if !is_name(var) {
            return Err(no(format!("{var} is not a variable name")));
        }
        if var.contains(':') {
            return Err(no(
                "generate with a value label (newvar:label) is not translated yet",
            ));
        }
        let (cond, value, kind) = self.drawing_value(c, rhs, out)?;
        let storage = storage(ty).ok_or_else(|| no(format!("{ty} is not a storage type")))?;
        // no type given: set type's (float unless set type double)
        let storage = if words.len() == 1 && self.type_double && kind != Kind::Text {
            Storage::Double
        } else {
            storage
        };
        let is_text = kind == Kind::Text;
        if is_text != (storage == Storage::Str) && ty != "float" {
            return Err(no(format!(
                "generate {ty} of a {} expression: Stata refuses this (type mismatch)",
                if is_text { "string" } else { "numeric" }
            )));
        }
        let value = if is_text {
            // a declared str# keeps that many characters (strL keeps all)
            match ty.strip_prefix("str").and_then(|w| w.parse::<usize>().ok()) {
                Some(w) => format!("substr({value}, 1, {w})"),
                None => value,
            }
        } else {
            stored(&value, storage, &mut self.helpers, out)
        };
        let value = match cond {
            Some(cond) => {
                let missing = if is_text { "\"\"" } else { "NA_real_" };
                format!("dplyr::if_else({cond}, {value}, {missing})")
            }
            None => value,
        };
        let mut step = format!("dplyr::mutate({} = {value}", r_name(var));
        if let Some(b) = opts.arg("before", 3) {
            step.push_str(&format!(", .before = {}", r_name(b.trim())));
        } else if let Some(a) = opts.arg("after", 1) {
            step.push_str(&format!(", .after = {}", r_name(a.trim())));
        }
        step.push(')');
        out.package("dplyr");
        let d = self.data()?;
        out.line(format!(
            "if ({} %in% names({d})) stop(\"variable {var} already defined\")",
            r_text(var)
        ));
        self.step(c, step, out)?;
        // a declared str# keeps its width as the display format Stata gives it, which `outfile` and `fdasave` read
        if let Some(w) = ty
            .strip_prefix("str")
            .and_then(|w| w.parse::<usize>().ok())
            .filter(|_| is_text)
        {
            out.line(format!(
                "attr({d}[[{}]], \"format.stata\") <- \"%{w}s\"",
                r_text(var)
            ));
        }
        // Stata's (6 missing values generated)
        if !self.quiet(c) {
            self.helpers.insert("stata_chg");
            self.helpers.insert("stata_mv");
            out.line(format!("stata_gen_note({d}[[{}]])", r_text(var)));
        }
        self.kinds.insert(
            var.to_string(),
            if is_text { Kind::Text } else { Kind::Number },
        );
        if !is_text {
            self.storage.insert(var.to_string(), storage);
        }
        Ok(())
    }

    fn replace(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        if !c.options.is_empty() {
            return Err(no("replace with options is not translated yet"));
        }
        let (var, rhs) = c
            .parts
            .main
            .split_once('=')
            .ok_or_else(|| no("replace needs `var = exp`"))?;
        let var = var.trim();
        if !is_name(var) {
            return Err(no(format!("{var} is not a variable name")));
        }
        // Stata replaces row by row when a row refers to the rows above it
        // (`replace x = x[_n-1] if missing(x)` carries values down a run)
        // earlier rows (`x[_n-1]`), the row itself or later ones (`x[_N]`) in the
        // value: then each row
        // depends on rows above it and doing the replace again until nothing
        // changes gives Stata's row-by-row result, as for L.x below
        let own = format!("{var}[");
        let earlier_only = !c.parts.if_exp.as_deref().is_some_and(|e| e.contains(&own))
            && own_subscripts_earlier(rhs, var);
        let own_rows = rhs.contains(&own);
        if own_rows && !earlier_only {
            return Err(no(format!(
                "replace that reads {var}'s own rows other than earlier ones ({var}[_n-1] is) runs \
                 row by row in Stata (each row sees the rows above already replaced); not translated yet"
            )));
        }
        // and so it does for L.var: each row sees the earlier times already replaced
        let read = format!("{rhs} {}", c.parts.if_exp.as_deref().unwrap_or(""));
        let own: Vec<ts::TsOps> = ts::ts_words(&read)
            .iter()
            .filter_map(|w| ts::parse_ts(w).filter(|(_, v)| *v == var).map(|(o, _)| o))
            .collect();
        // only earlier times (L.x, L2.x, LD.x): then each row depends on rows
        // before it, and doing the replace again until nothing changes gives
        // Stata's row-by-row result
        if own.iter().any(|o| o.shift < 1) {
            return Err(no(format!(
                "replace that reads {var} at this or a later time through an operator (D.{var}, \
                 F.{var}) runs row by row in Stata (each row sees the earlier rows already \
                 replaced, the later ones not); not translated yet"
            )));
        }
        let (cond, value, kind) = self.drawing_value(c, rhs, out)?;
        // a variable the do-file made keeps its storage, as in Stata: each row
        // rounded to float before the next reads it
        let value = match (self.storage.get(var).copied(), self.kinds.get(var)) {
            (Some(st), Some(Kind::Number)) if kind != Kind::Text => {
                stored(&value, st, &mut self.helpers, out)
            }
            _ => value,
        };
        let value = match cond {
            Some(cond) => format!("dplyr::if_else({cond}, {value}, {})", r_name(var)),
            None => value,
        };
        let value = if own.is_empty() && !own_rows {
            value
        } else {
            // with draws: each round draws the same numbers (the generator put
            // back before it), so the rows that run come out as Stata's, each
            // with its own draw; the rows the if picks must not move
            let drew = self.drew.get();
            let if_reads_own = c.parts.if_exp.as_deref().is_some_and(|e| {
                ts::ts_words(e)
                    .iter()
                    .any(|w| ts::parse_ts(w).is_some_and(|(_, v)| v == var))
                    || e.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                        .any(|w| w == var)
            });
            if drew && if_reads_own {
                return Err(no(format!(
                    "replace that reads L.{var} and draws random numbers, with an if that reads {var}, \
                     is not translated yet"
                )));
            }
            let helper = if drew {
                "stata_rows_replace_draws"
            } else {
                "stata_rows_replace"
            };
            self.helpers.insert("stata_rows_replace");
            let lagged = value
                .replace(
                    &format!("stata_ts({}, ", r_name(var)),
                    "stata_ts(stata_cur, ",
                )
                .replace(
                    &format!("dplyr::lag({}, ", r_name(var)),
                    "dplyr::lag(stata_cur, ",
                );
            format!("{helper}(function(stata_cur) {lagged}, {})", r_name(var))
        };
        out.package("dplyr");
        let d = self.data()?;
        out.line(format!(
            "if (!{} %in% names({d})) stop(\"variable {var} not found\")",
            r_text(var)
        ));
        // Stata's (7 real changes made), counted as the rows change
        for h in ["stata_chg", "stata_mv"] {
            self.helpers.insert(h);
        }
        self.step(
            c,
            format!("dplyr::mutate({0} = stata_chg({0}, {value}))", r_name(var)),
            out,
        )?;
        out.line(if self.quiet(c) {
            "stata_chg_note(show = FALSE)"
        } else {
            "stata_chg_note()"
        });
        if kind == Kind::Text {
            self.kinds.insert(var.to_string(), Kind::Text);
        }
        out.caveat(
            "replace keeps the variable's storage type in Stata (a float stays a float); \
             the R keeps full precision unless the do-file made the variable",
        );
        Ok(())
    }

    // ---------------- rows and columns ----------------

    fn drop_keep(&mut self, c: &Command, keep: bool, out: &mut Out) -> Result<(), Untranslated> {
        let has_rows = c.parts.if_exp.is_some() || c.parts.in_range.is_some();
        let main = c.parts.main.trim();
        out.package("dplyr");
        if has_rows {
            if !main.is_empty() {
                return Err(no(format!("{} takes variables or rows, not both", c.name)));
            }
            let cond = self
                .drawing_condition(c, out)?
                .map(|(cond, _)| cond)
                .unwrap_or_default();
            let step = if keep {
                format!("dplyr::filter({cond})")
            } else {
                format!("dplyr::filter(!{})", wrap(&cond))
            };
            return self.step(c, step, out);
        }
        if main.is_empty() {
            return Err(no(format!("{} needs variables or an if/in", c.name)));
        }
        if c.prefixes.iter().any(|p| matches!(p, Prefix::By { .. })) {
            return Err(no(format!(
                "by with {} of variables: Stata refuses this",
                c.name
            )));
        }
        let sel = select(main)?;
        // nothing to drop when there are no data (Stata does not mind)
        if !keep
            && (main == "_all" || main == "*")
            && self.data.is_none()
            && self.data_lost.is_none()
        {
            return Ok(());
        }
        let d = self.data()?;
        if !keep && (main == "_all" || main == "*") {
            out.line(format!("{d} <- {d}[0, 0]"));
            return Ok(());
        }
        // keep: the variables stay in the data's order, as in Stata
        let step = if keep {
            format!("dplyr::select(-(!{}))", wrap_sel(&sel))
        } else {
            format!("dplyr::select(-{})", wrap_sel(&sel))
        };
        out.line(format!("{d} <- {d} |> {step}"));
        if !keep {
            for n in main.split_whitespace() {
                self.kinds.remove(n);
            }
        }
        Ok(())
    }

    fn rename(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        let d = self.data()?;
        out.package("dplyr");
        let main = c.parts.main.trim();
        if opts.has("lower", 5) || opts.has("upper", 5) {
            let f = if opts.has("lower", 5) {
                "tolower"
            } else {
                "toupper"
            };
            out.line(format!(
                "{d} <- {d} |> dplyr::rename_with({f}, {})",
                select(main)?
            ));
            return Ok(());
        }
        if !c.options.is_empty() {
            return Err(no("rename with these options is not translated yet"));
        }
        // rename (a b) (c d), or rename a c
        let (olds, news): (Vec<String>, Vec<String>) = if main.starts_with('(') {
            let (a, b) = main
                .split_once(')')
                .ok_or_else(|| no("rename (old names) (new names) is not closed"))?;
            let b = b.trim().trim_start_matches('(').trim_end_matches(')');
            (
                a.trim_start_matches('(')
                    .split_whitespace()
                    .map(String::from)
                    .collect(),
                b.split_whitespace().map(String::from).collect(),
            )
        } else {
            let w: Vec<String> = main.split_whitespace().map(String::from).collect();
            match w.as_slice() {
                [a, b] => (vec![a.clone()], vec![b.clone()]),
                _ => return Err(no("rename needs an old and a new name")),
            }
        };
        if olds.len() != news.len() {
            return Err(no("rename: the old and new name lists differ in length"));
        }
        if olds.iter().chain(news.iter()).any(|n| !is_name(n)) {
            return Err(no("rename with wildcards is not translated yet"));
        }
        let pairs: Vec<String> = olds
            .iter()
            .zip(news.iter())
            .map(|(o, n)| format!("{} = {}", r_name(n), r_name(o)))
            .collect();
        out.line(format!("{d} <- {d} |> dplyr::rename({})", pairs.join(", ")));
        for (o, n) in olds.iter().zip(news.iter()) {
            if let Some(k) = self.kinds.remove(o) {
                self.kinds.insert(n.clone(), k);
            }
        }
        Ok(())
    }

    fn sort(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("stable", 6)]) {
            return Err(no(format!(
                "sort with the option {o} is not translated yet"
            )));
        }
        if c.parts.if_exp.is_some() || c.parts.in_range.is_some() {
            return Err(no("sort of part of the data (in) is not translated yet"));
        }
        let d = self.data()?;
        out.package("dplyr");
        let mut keys = format!("dplyr::pick({})", select(&c.parts.main)?);
        // . before .a before .z, as Stata sorts them
        if self.mv_on(out) {
            self.helpers.insert("stata_sort_keys");
            out.package("vctrs");
            keys = format!("stata_sort_keys({keys})");
        }
        out.line(format!("{d} <- {d} |> dplyr::arrange({keys})"));
        if !opts.has("stable", 6) {
            out.caveat(
                "Stata's sort puts rows that tie in no set order (unless stable); \
                 R keeps them in their current order",
            );
        }
        Ok(())
    }

    fn gsort(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("mfirst", 2), ("generate", 3)]) {
            return Err(no(format!(
                "gsort with the option {o} is not translated yet"
            )));
        }
        if opts.has("generate", 3) {
            return Err(no("gsort with generate() is not translated yet"));
        }
        let d = self.data()?;
        let mfirst = opts.has("mfirst", 2);
        let mut keys = Vec::new();
        let mut desc = false;
        for tok in c.parts.main.split_whitespace() {
            let (minus, name) = match tok.strip_prefix('-') {
                Some(n) => (true, n),
                None => (false, tok.strip_prefix('+').unwrap_or(tok)),
            };
            if name.is_empty() {
                desc = minus;
                continue;
            }
            if !is_name(name) {
                return Err(no(format!(
                    "gsort {tok}: only plain variable names are translated"
                )));
            }
            let n = r_name(name);
            let minus = minus || (desc && !tok.starts_with('+'));
            // the missing values among themselves: . < .a < ... < .z
            let places = self.kinds.get(name) != Some(&Kind::Text) && self.mv_on(out);
            if minus {
                // descending: missing values last unless mfirst
                if mfirst {
                    keys.push(format!("!is.na({n}) & {n} != \"\""));
                }
                keys.push(format!("dplyr::desc({n})"));
                if places {
                    keys.push(format!("dplyr::desc(stata_mv({n}))"));
                }
            } else {
                keys.push(n.clone());
                if places {
                    keys.push(format!("stata_mv({n})"));
                }
            }
        }
        if keys.is_empty() {
            return Err(no("gsort needs variables"));
        }
        out.package("dplyr");
        out.line(format!("{d} <- {d} |> dplyr::arrange({})", keys.join(", ")));
        if mfirst {
            out.caveat(
                "mfirst is translated for numbers; for text the empty string counts as missing",
            );
        }
        Ok(())
    }

    fn order(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[
            ("first", 5),
            ("last", 4),
            ("before", 3),
            ("after", 1),
            ("alphabetic", 5),
        ]) {
            return Err(no(format!(
                "order with the option {o} is not translated yet"
            )));
        }
        let d = self.data()?;
        let sel = select(&c.parts.main)?;
        out.package("dplyr");
        let mut args = vec![sel.clone()];
        if let Some(b) = opts.arg("before", 3) {
            args.push(format!(".before = {}", r_name(b.trim())));
        } else if let Some(a) = opts.arg("after", 1) {
            args.push(format!(".after = {}", r_name(a.trim())));
        } else if opts.has("last", 4) {
            args.push(".after = dplyr::last_col()".into());
        }
        if opts.has("alphabetic", 5) {
            out.line(format!(
                "{d} <- {d} |> dplyr::relocate(dplyr::all_of(sort(names(dplyr::select({d}, {sel})), method = \"radix\")){})",
                args.iter().skip(1).map(|a| format!(", {a}")).collect::<String>()
            ));
        } else {
            out.line(format!(
                "{d} <- {d} |> dplyr::relocate({})",
                args.join(", ")
            ));
        }
        Ok(())
    }

    // ---------------- labels ----------------

    fn label(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        let (sub, rest) = first_word(&c.parts.main);
        match sub {
            s if "variable".starts_with(s) && s.len() >= 3 => {
                let d = self.data()?;
                let (var, text) = first_word(rest);
                if !is_name(var) {
                    return Err(no(format!("{var} is not a variable name")));
                }
                let text = text.trim().trim_matches('"');
                // no text clears the label
                let value = if text.is_empty() {
                    "NULL".to_string()
                } else {
                    r_text(text)
                };
                out.line(format!("attr({d}${}, \"label\") <- {value}", r_name(var)));
                Ok(())
            }
            s if "define".starts_with(s) && s.len() >= 3 => {
                let (name, rest) = first_word(rest);
                if !is_name(name) {
                    return Err(no(format!("{name} is not a label name")));
                }
                let pairs = label_pairs(rest)?;
                let set = self.label_sets.entry(name.to_string()).or_default();
                let add = opts.has("add", 3);
                let modify = opts.has("modify", 6);
                if set.iter().any(|(v, _)| v.is_nan()) && (add || modify) {
                    return Err(no(format!(
                        "label define {name}: that label's values were made when the data ran (egen cut, label), so they are not known here"
                    )));
                }
                // Stata's error, as it stops there (nothing is changed)
                if !set.is_empty() && !add && !modify && !opts.has("replace", 7) {
                    out.line(format!(
                        "stop({}, call. = FALSE)",
                        r_text(&format!("label {name} already defined (Stata: r(110))"))
                    ));
                    return Ok(());
                }
                if opts.has("replace", 7) {
                    set.clear();
                }
                for (v, t) in pairs {
                    match set.iter_mut().find(|(x, _)| *x == v) {
                        Some(slot) if modify => slot.1 = t,
                        Some(_) => return Err(no(format!("label define {name}: value {} already has a label (Stata wants modify)", r_number(v)))),
                        None => set.push((v, t)),
                    }
                }
                set.sort_by(|a, b| a.0.total_cmp(&b.0));
                let body: Vec<String> = set
                    .iter()
                    .map(|(v, t)| format!("{} = {}", r_text(t), r_number(*v)))
                    .collect();
                out.line(format!("{} <- c({})", label_object(name), body.join(", ")));
                Ok(())
            }
            s if "values".starts_with(s) && s.len() >= 3 => {
                let d = self.data()?;
                let w: Vec<&str> = rest.split_whitespace().collect();
                // with two or more words the last is the label name (or `.`)
                let (vars, lbl) = match w.split_last() {
                    Some((l, v)) if !v.is_empty() => (v.join(" "), *l),
                    _ => (rest.to_string(), "."),
                };
                out.package("haven");
                out.package("dplyr");
                let sel = select(&vars)?;
                if lbl == "." {
                    out.line(format!(
                        "{d} <- {d} |> dplyr::mutate(dplyr::across({sel}, \\(v) structure(haven::zap_labels(v), label = attr(v, \"label\", exact = TRUE))))"
                    ));
                } else {
                    let labels = if self.label_sets.contains_key(lbl) {
                        label_object(lbl)
                    } else {
                        // the data file's set; none (numbers, as in Stata) if it has none
                        out.caveat(format!("the label {lbl} is not defined earlier in this do-file; it is taken from the data file, and the values show as numbers if the file has no such label"));
                        self.helpers.insert("stata_label_set");
                        format!(
                            "stata_label_set({}, {})",
                            r_text(lbl),
                            self.file
                                .as_deref()
                                .map(r_text)
                                .unwrap_or_else(|| "NULL".into())
                        )
                    };
                    // the label's name stays on the column, for fdasave
                    let name = r_text(lbl);
                    out.line(format!(
                        "{d} <- {d} |> dplyr::mutate(dplyr::across({sel}, \\(v) structure(haven::labelled(as.numeric(v), labels = {labels}, label = attr(v, \"label\", exact = TRUE)), vallab = {name})))"
                    ));
                }
                Ok(())
            }
            s if "drop".starts_with(s) && s.len() >= 4 => {
                let names: Vec<&str> = rest.split_whitespace().collect();
                if names.contains(&"_all") {
                    let all: Vec<String> =
                        self.label_sets.keys().map(|n| label_object(n)).collect();
                    let dropped: Vec<String> = self.label_sets.keys().map(|n| r_text(n)).collect();
                    self.label_sets.clear();
                    if !all.is_empty() {
                        out.line(format!("rm({})", all.join(", ")));
                        self.label_dropped(&dropped, out);
                    }
                    return Ok(());
                }
                for n in &names {
                    self.label_sets.remove(*n);
                }
                out.line(format!(
                    "rm({})",
                    names
                        .iter()
                        .map(|n| label_object(n))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                let dropped: Vec<String> = names.iter().map(|n| r_text(n)).collect();
                self.label_dropped(&dropped, out);
                Ok(())
            }
            s if !s.is_empty() && "list".starts_with(s) => {
                let names: Vec<&str> = rest.split_whitespace().collect();
                for n in names {
                    out.line(format!("print({})", label_object(n)));
                }
                Ok(())
            }
            other => Err(no(format!("label {other} is not translated yet"))),
        }
    }

    // ---------------- looking at the data ----------------

    fn count(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        let d = self.data()?;
        if c.prefixes.iter().any(|p| matches!(p, Prefix::By { .. })) {
            return Err(no("by with count is not translated yet"));
        }
        let n = match self.condition(c, out)? {
            Some(cond) => format!("nrow(dplyr::filter({d}, {cond}))"),
            None => format!("nrow({d})"),
        };
        out.package("dplyr");
        // r(N), as Stata leaves it
        out.line(format!("stata_r <- list(N = {n})"));
        self.r_new = Some((returned::R_COUNT, "count".into()));
        if !self.quiet(c) {
            out.line("cat(format(stata_r$N, big.mark = \",\"), \"\\n\")");
        }
        Ok(())
    }

    /// `levelsof`: the distinct values, printed and left in r(levels) as
    /// Stata 19 writes them (numbers in %18.0g, text in compound quotes);
    /// `local()` is set from r(levels) by the do-file runner once it has run.
    fn levelsof(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        let d = self.data()?;
        if c.prefixes.iter().any(|p| matches!(p, Prefix::By { .. })) {
            return Err(no("by with levelsof is not translated yet"));
        }
        if let Some(o) = opts.other(&[("clean", 1), ("local", 3), ("missing", 4), ("separate", 3)])
        {
            return Err(no(format!(
                "levelsof with the option {o} is not translated yet"
            )));
        }
        let vars = names(&c.parts.main)?;
        let [var] = vars.as_slice() else {
            return Err(no(
                "levelsof takes one variable (Stata: too many variables specified)",
            ));
        };
        let rows = match self.condition(c, out)? {
            Some(cond) => format!("dplyr::filter({d}, {cond})"),
            None => d.to_string(),
        };
        let sep = opts.arg("separate", 3).unwrap_or_else(|| " ".into());
        out.package("dplyr");
        self.helpers.insert("stata_fmt");
        self.helpers.insert("stata_levelsof");
        let tags = if opts.has("missing", 4) && self.mv_on(out) {
            ", tags = TRUE"
        } else {
            ""
        };
        out.line(format!(
            "stata_r <- stata_levelsof({rows}[[{}]], clean = {}, sep = {}, missing = {}{tags})",
            r_text(var),
            if opts.has("clean", 1) {
                "TRUE"
            } else {
                "FALSE"
            },
            r_text(&sep),
            if opts.has("missing", 4) {
                "TRUE"
            } else {
                "FALSE"
            },
        ));
        self.r_new = Some((returned::R_LEVELSOF, "levelsof".into()));
        if !self.quiet(c) {
            out.line("cat(stata_r$levels, \"\\n\", sep = \"\")");
        }
        Ok(())
    }

    fn list(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        let d = self.data()?;
        if self.quiet(c) {
            // a list nothing shows still reads its if: Stata stops on an expression it rejects
            let mut scratch = Out::default();
            if let Err(e) = self.condition(c, &mut scratch) {
                if e.stata_rc.is_some() {
                    return Err(e);
                }
            }
            return Ok(());
        }
        if let Some(o) = opts.other(&[
            ("clean", 1),
            ("noobs", 3),
            ("separator", 3),
            ("sepby", 5),
            ("abbreviate", 2),
            ("nolabel", 3),
            ("table", 3),
            ("display", 4),
        ]) {
            return Err(no(format!(
                "list with the option {o} is not translated yet"
            )));
        }
        let stop = |msg: &str| {
            format!(
                "stop({}, call. = FALSE)",
                r_text(&format!("{msg} (Stata: r(198))"))
            )
        };
        let sepby = opts.arg("sepby", 5);
        if sepby.is_some() && opts.has("separator", 3) {
            out.line(stop("options separator() and sepby() may not be combined"));
            return Ok(());
        }
        let sep = match opts.arg("separator", 3) {
            Some(s) => s.trim().parse::<u32>().map_err(|_| {
                no(format!(
                    "list, separator({s}): a whole number is translated"
                ))
            })?,
            None => 5,
        };
        let abbrev = match opts.arg("abbreviate", 2) {
            Some(a) => {
                let v = a.trim().parse::<i64>().map_err(|_| {
                    no(format!(
                        "list, abbreviate({a}): a whole number is translated"
                    ))
                })?;
                if !(1..=129).contains(&v) {
                    out.line(stop("abbreviate() must be between 1 and 129"));
                    return Ok(());
                }
                Some(v)
            }
            None => None,
        };
        let mut steps = vec![format!(
            "dplyr::mutate({d}, stata_obs_ = dplyr::row_number())"
        )];
        if let Some(b) = &sepby {
            let vars: Vec<&str> = b.split_whitespace().collect();
            if vars.is_empty() || vars.iter().any(|v| !is_name(v)) {
                return Err(no(
                    "list, sepby(): the variable names written out are translated",
                ));
            }
            // one key for the values of all of them: a line where it changes
            steps.push(format!(
                "dplyr::mutate(stata_sep_ = paste({}, sep = \"\\r\"))",
                vars.iter()
                    .map(|v| r_name(v))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if let Some(cond) = self.condition(c, out)? {
            steps.push(format!("dplyr::filter({cond})"));
        }
        let main = c.parts.main.trim();
        if !main.is_empty() {
            steps.push(format!(
                "dplyr::select({}, stata_obs_{})",
                select(main)?,
                if sepby.is_some() { ", stata_sep_" } else { "" }
            ));
        }
        // the display formats Stata gives the storage types generate made
        let defaults: Vec<String> = self
            .storage
            .iter()
            .filter_map(|(v, t)| Some(format!("{} = {}", r_text(v), r_text(t.default_format()?))))
            .collect();
        let mut args = String::new();
        if !defaults.is_empty() {
            args.push_str(&format!(", defaults = c({})", defaults.join(", ")));
        }
        for (flag, name, min) in [
            ("label = FALSE", "nolabel", 3),
            ("noobs = TRUE", "noobs", 3),
            ("clean = TRUE", "clean", 1),
            ("table = TRUE", "table", 3),
            ("display = TRUE", "display", 4),
        ] {
            if opts.has(name, min) {
                args.push_str(&format!(", {flag}"));
            }
        }
        if sep != 5 {
            args.push_str(&format!(", sep = {sep}"));
        }
        if let Some(a) = abbrev {
            args.push_str(&format!(", abbrev = {a}"));
        }
        for h in ["stata_list", "stata_fmt", "stata_tables", "stata_float"] {
            self.helpers.insert(h);
        }
        out.package("dplyr");
        out.package("haven");
        out.line(format!("stata_list({}{args})", steps.join(" |> ")));
        Ok(())
    }

    fn describe(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        let opts = Opts(&c.options);
        if c.using.is_some() {
            return Err(no("describe using a file is not translated yet"));
        }
        if let Some(o) = opts.other(&[("short", 1), ("simple", 2), ("varlist", 7)]) {
            return Err(no(format!(
                "describe with the option {o} is not translated yet"
            )));
        }
        let main = c.parts.main.trim();
        // no data in memory (none read, or cleared): Stata describes an empty
        // data set (0 observations, 0 variables); with names it stops, r(111)
        if self.data.is_none() && self.data_lost.is_none() && main.is_empty() {
            let varlist = opts.has("varlist", 7);
            out.line(format!(
                "stata_r <- list(k = 0L, N = 0L{})",
                if varlist { ", varlist = \"\"" } else { "" }
            ));
            self.r_new = Some((
                if varlist {
                    returned::R_DESCRIBE_VARLIST
                } else {
                    returned::R_DESCRIBE
                },
                "describe".into(),
            ));
            if !self.quiet(c) && !opts.has("simple", 2) {
                out.line("cat(\"observations:\", 0L, \" variables:\", 0L, \"\\n\")");
                out.caveat("printed in R's layout, not Stata's");
            }
            return Ok(());
        }
        let d = self.data()?;
        // the variables chosen (all without a varlist), in the data's order; a name not
        // there stops as Stata's does (probe 2026-11-15: r(k) stays the data's count)
        let chosen = if main.is_empty() {
            format!("names({d})")
        } else {
            for v in main.split_whitespace().filter(|v| is_name(v)) {
                out.line(format!(
                    "if (!{} %in% names({d})) stop(\"variable {v} not found (Stata: r(111))\", call. = FALSE)",
                    r_text(v)
                ));
            }
            out.package("dplyr");
            format!("names(dplyr::select({d}, {}))", select(main)?)
        };
        out.line(format!("stata_described <- {chosen}"));
        // Stata's r(), quietly or not; r(varlist) with varlist
        let varlist = opts.has("varlist", 7);
        out.line(format!(
            "stata_r <- list(k = ncol({d}), N = nrow({d}){})",
            if varlist {
                ", varlist = paste(stata_described, collapse = \" \")"
            } else {
                ""
            }
        ));
        self.r_new = Some((
            if varlist {
                returned::R_DESCRIBE_VARLIST
            } else {
                returned::R_DESCRIBE
            },
            "describe".into(),
        ));
        if self.quiet(c) {
            out.line("rm(stata_described)");
            return Ok(());
        }
        if opts.has("simple", 2) {
            // in columns as Stata 19 prints them: each name abbreviated to 12, the
            // columns two wider than the longest, as many as the line holds, filled down
            self.helpers.insert("stata_tables");
            out.line("local({ v <- vapply(stata_described, function(s) stata_tab_abbrev(s, 12, vars = character()), \"\"); w <- max(nchar(v)) + 2; ls <- if (exists(\"stata_linesize\")) stata_linesize else 79; nr <- ceiling(length(v) / max(1, floor(ls / w))); for (i in seq_len(nr)) { s <- v[seq(i, length(v), by = nr)]; cat(sub(\" +$\", \"\", paste0(s, strrep(\" \", w - nchar(s)), collapse = \"\")), \"\\n\", sep = \"\") } })");
            out.line("rm(stata_described)");
            return Ok(());
        }
        // short leaves the table out only for the whole data (with a varlist Stata shows it)
        if !opts.has("short", 1) || !main.is_empty() {
            out.line(format!(
                "print(data.frame(variable = stata_described, type = vapply({d}[stata_described], \\(v) class(v)[1], \"\"), label = vapply({d}[stata_described], \\(v) {{ l <- attr(v, \"label\", exact = TRUE); if (is.null(l)) \"\" else l }}, \"\")), row.names = FALSE)"
            ));
        }
        if main.is_empty() {
            out.line(format!(
                "cat(\"observations:\", nrow({d}), \" variables:\", ncol({d}), \"\\n\")"
            ));
        }
        out.line("rm(stata_described)");
        out.caveat("printed in R's layout, not Stata's");
        Ok(())
    }

    /// `ssc install name` (P2B.11): Stata's add-ons are out of scope, so
    /// nothing runs in R; the window offers the R package of the same name
    /// (`rc install`) when CRAN has one, and says so when it has none.
    fn ssc(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        let (sub, rest) = first_word(&c.parts.main);
        if sub != "install" {
            return Err(no(format!(
                "ssc {sub} is not translated: ssc's add-ons are Stata's (P2B.11)"
            )));
        }
        let name = rest.trim();
        if !is_name(name) {
            return Err(no("ssc install needs one package name"));
        }
        if let Some(o) = Opts(&c.options).other(&[("replace", 7), ("all", 3)]) {
            return Err(no(format!(
                "ssc install with the option {o} is not translated"
            )));
        }
        self.ssc.push(name.to_string());
        out.caveat(format!(
            "ssc installs Stata's add-on {name}, whose commands are not translated; RCraft offers \
             the R package of the same name instead, when CRAN has one (rc install {name})"
        ));
        Ok(())
    }

    /// `expand [=]exp [if] [in] [, generate(newvar)]`.
    fn expand(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("generate", 1)]) {
            return Err(no(format!("expand with the option {o} is not translated")));
        }
        if c.prefixes.iter().any(|p| matches!(p, Prefix::By { .. })) {
            return Err(no("expand with by: is not translated yet"));
        }
        let d = self.data()?;
        let exp = c.parts.main.trim().trim_start_matches('=').trim();
        if exp.is_empty() {
            return Err(no("expand needs a count (Stata: invalid syntax)"));
        }
        let (cond, n, _) = self.drawing_value(c, exp, out)?;
        let n = match cond {
            Some(cond) => format!("dplyr::if_else({cond}, as.numeric({n}), 1)"),
            None => n,
        };
        let gen = match opts.arg("generate", 1) {
            Some(g) => {
                let g = g.trim().to_string();
                if self.kinds.contains_key(&g) {
                    return Err(no(format!(
                        "expand: {g} already exists (Stata: variable {g} already defined)"
                    )));
                }
                out.caveat("Stata labels the new variable's 0 and 1 (original, duplicated); here it has no value labels");
                self.kinds.insert(g.clone(), Kind::Number);
                format!(", gen = {}", r_text(&g))
            }
            None => String::new(),
        };
        self.helpers.insert("stata_expand");
        out.package("dplyr");
        let show = if self.quiet(c) { ", show = FALSE" } else { "" };
        out.line(format!(
            "{d} <- stata_expand({d}, dplyr::transmute({d}, stata_n = {n})$stata_n{gen}{show})"
        ));
        Ok(())
    }

    /// `preserve`: a copy of the data in R, and of what is known of it.
    fn preserve(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[]) {
            return Err(no(format!(
                "preserve with the option {o} is not translated"
            )));
        }
        if !c.parts.main.trim().is_empty() {
            return Err(no(
                "preserve takes no words after it (Stata: invalid syntax)",
            ));
        }
        out.line(match &self.data {
            Some(d) => format!("stata_preserved <- {d}"),
            None => "stata_preserved <- NULL".into(),
        });
        out.caveat("if the do-file ends before restore, Stata puts the preserved data back; R keeps the data as it is then");
        self.preserved = Some(Box::new(self.data_state()));
        Ok(())
    }

    /// What the translator follows of the data in memory.
    fn data_state(&self) -> Preserved {
        Preserved {
            data: self.data.clone(),
            file: self.file.clone(),
            kinds: self.kinds.clone(),
            storage: self.storage.clone(),
            fv_base: self.fv_base.clone(),
            label_sets: self.label_sets.clone(),
            panel: self.panel.clone(),
            panel_time: self.panel_time.clone(),
            ts_delta: self.ts_delta.clone(),
            ts_unknown: self.ts_unknown,
            stset: self.stset.clone(),
            saved_now: self.saved_now,
        }
    }

    fn set_data_state(&mut self, p: Preserved) {
        self.data = p.data;
        self.file = p.file;
        self.kinds = p.kinds;
        self.storage = p.storage;
        self.fv_base = p.fv_base;
        self.label_sets = p.label_sets;
        self.panel = p.panel;
        self.panel_time = p.panel_time;
        self.ts_delta = p.ts_delta;
        self.ts_unknown = p.ts_unknown;
        self.stset = p.stset;
        self.saved_now = p.saved_now;
        // the rows may not be the ones the last model was fitted on
        self.esample = false;
        self.changed_since_fit = true;
    }

    /// `frame create|change|drop name` and `frame pwf`, as Stata 19 does them:
    /// each frame keeps its own data, e() stays; a frame that is there already
    /// is r(110), one that is not r(111), dropping the current one r(119). Each
    /// error stops in R, so `capture` gives Stata's _rc.
    fn frame_cmd(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        // cwf is frame change, pwf frame pwf
        let (sub, rest) = match c.name.as_str() {
            "cwf" => ("change", c.parts.main.trim()),
            "pwf" => ("pwf", c.parts.main.trim()),
            _ => first_word(&c.parts.main),
        };
        let allowed: &[(&str, usize)] = match sub {
            "copy" => &[("replace", 7)],
            "put" => &[("into", 4)],
            _ => &[],
        };
        if let Some(o) = opts.other(allowed) {
            return Err(no(format!(
                "frame with the option {o} is not translated yet"
            )));
        }
        let words: Vec<&str> = rest.split_whitespace().collect();
        let current = self.frame.clone().unwrap_or_else(|| "default".into());
        let stop = |msg: String| format!("stop({}, call. = FALSE)", r_text(&msg));
        if sub == "pwf" {
            if !words.is_empty() {
                return Err(no(
                    "frame pwf takes no words after it (Stata: invalid syntax)",
                ));
            }
            if !self.quiet(c) {
                out.line(format!(
                    "cat({})",
                    r_text(&format!("  (current frame is {current})\n"))
                ));
            }
            return Ok(());
        }
        match sub {
            "dir" if words.is_empty() => return self.frame_dir(c, out),
            "create" if words.len() > 1 => return self.frame_create_vars(&words, out),
            "copy" => return self.frame_copy(opts, &words, out),
            "rename" => return self.frame_rename(&words, out),
            "put" => return self.frame_put(c, opts, rest, out),
            _ => {}
        }
        let [name] = words.as_slice() else {
            return Err(no(format!(
                "frame {sub} with other than one frame name is not translated yet"
            )));
        };
        let name = name.to_string();
        if !is_name(&name) {
            return Err(no(format!(
                "frame {sub} {name}: {name} is not a frame name"
            )));
        }
        let exists = name == current || self.frames.contains_key(&name);
        match sub {
            "create" => {
                if exists {
                    out.line(stop(format!(
                        "frame {name} already defined (Stata: r(110))"
                    )));
                } else {
                    out.line("invisible(NULL)");
                    self.frames.insert(name, Preserved::default());
                }
            }
            "change" => {
                if !exists {
                    out.line(stop(format!("frame {name} not found (Stata: r(111))")));
                } else if name == current {
                    out.line("invisible(NULL)");
                } else {
                    let mut code =
                        vec!["if (!exists(\"stata_frames\")) stata_frames <- list()".to_string()];
                    let now = self.data_state();
                    if let Some(d) = &now.data {
                        code.push(format!("stata_frames[[{}]] <- {d}", r_text(&current)));
                        code.push(format!("rm({d})"));
                    }
                    // preserve is a frame's own (Stata 19): it goes with it
                    if let Some(p) = self.preserved.take() {
                        code.push("if (!exists(\"stata_frames_preserved\")) stata_frames_preserved <- list()".into());
                        code.push(format!(
                            "stata_frames_preserved[[{}]] <- stata_preserved",
                            r_text(&current)
                        ));
                        code.push("rm(stata_preserved)".into());
                        self.frame_preserved.insert(current.clone(), p);
                    }
                    let next = self.frames.remove(&name).unwrap_or_default();
                    if let Some(d) = &next.data {
                        code.push(format!("{d} <- stata_frames[[{}]]", r_text(&name)));
                        code.push(format!("stata_frames[[{}]] <- NULL", r_text(&name)));
                    }
                    if let Some(p) = self.frame_preserved.remove(&name) {
                        code.push(format!(
                            "stata_preserved <- stata_frames_preserved[[{}]]",
                            r_text(&name)
                        ));
                        code.push(format!(
                            "stata_frames_preserved[[{}]] <- NULL",
                            r_text(&name)
                        ));
                        self.preserved = Some(p);
                    }
                    out.line(code.join("\n"));
                    self.frames.insert(current, now);
                    self.frame = (name != "default").then_some(name);
                    self.set_data_state(next);
                }
            }
            "drop" => {
                if name == current {
                    out.line(stop(format!(
                        "frame {name} is the current frame and cannot be dropped (Stata: r(119))"
                    )));
                } else if let Some(p) = self.frames.remove(&name) {
                    let mut code = Vec::new();
                    if p.data.is_some() {
                        code.push(format!("stata_frames[[{}]] <- NULL", r_text(&name)));
                    }
                    if self.frame_preserved.remove(&name).is_some() {
                        code.push(format!(
                            "stata_frames_preserved[[{}]] <- NULL",
                            r_text(&name)
                        ));
                    }
                    out.line(if code.is_empty() {
                        "invisible(NULL)".to_string()
                    } else {
                        code.join("\n")
                    });
                } else {
                    out.line(stop(format!("frame {name} not found (Stata: r(111))")));
                }
            }
            _ => {
                return Err(no(format!("frame {sub} is not translated yet")));
            }
        }
        Ok(())
    }

    /// `restore`: the data `preserve` kept, again; with `preserve` the copy
    /// stays for another restore, with `not` it is dropped unused.
    fn restore(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("preserve", 8), ("not", 3)]) {
            return Err(no(format!("restore with the option {o} is not translated")));
        }
        if !c.parts.main.trim().is_empty() {
            return Err(no(
                "restore takes no words after it (Stata: invalid syntax)",
            ));
        }
        let Some(p) = self.preserved.clone() else {
            return Err(no(
                "restore: nothing was preserved before it (Stata: no preserve)",
            ));
        };
        if opts.has("not", 3) {
            out.line("rm(stata_preserved)");
            self.preserved = None;
            return Ok(());
        }
        if let Some(now) = self.data.as_ref().filter(|d| Some(*d) != p.data.as_ref()) {
            out.line(format!("rm({now})"));
        }
        if let Some(d) = &p.data {
            out.line(format!("{d} <- stata_preserved"));
        }
        if !opts.has("preserve", 8) {
            out.line("rm(stata_preserved)");
            self.preserved = None;
        }
        self.data = p.data;
        self.file = p.file;
        self.kinds = p.kinds;
        self.storage = p.storage;
        self.fv_base = p.fv_base;
        self.label_sets = p.label_sets;
        self.panel = p.panel;
        self.panel_time = p.panel_time;
        self.ts_delta = p.ts_delta;
        self.ts_unknown = p.ts_unknown;
        self.stset = p.stset;
        self.saved_now = p.saved_now;
        // the rows may not be the ones the last model was fitted on
        self.esample = false;
        self.changed_since_fit = true;
        Ok(())
    }

    fn set(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        let (what, rest) = first_word(&c.parts.main);
        match what {
            "seed" => self.set_seed(rest, out),
            "obs" => {
                let n: u64 = rest.trim().parse().map_err(|_| {
                    no(format!(
                        "set obs {}: only a whole number is translated",
                        rest.trim()
                    ))
                })?;
                self.helpers.insert("stata_set_obs");
                let show = if self.quiet(c) { "" } else { ", show = TRUE" };
                match self.data.clone() {
                    Some(d) => out.line(format!("{d} <- stata_set_obs({d}, {n}{show})")),
                    None => {
                        out.line(format!("data <- stata_set_obs(NULL, {n}{show})"));
                        self.data = Some("data".into());
                        self.file = None;
                        self.kinds.clear();
                        self.storage.clear();
                        self.fv_base.clear();
                        self.forget_ts();
                        self.label_sets.clear();
                    }
                }
                Ok(())
            }
            // the width matrix list wraps its columns at
            "linesize" => {
                let n: u32 = rest.trim().parse().map_err(|_| {
                    no(format!(
                        "set linesize {}: only a whole number is translated",
                        rest.trim()
                    ))
                })?;
                if !(40..=255).contains(&n) {
                    return Err(no(format!(
                        "set linesize {n} (Stata: linesize must be between 40 and 255)"
                    )));
                }
                out.line(format!("stata_linesize <- {n}"));
                Ok(())
            }
            // the storage type of new numeric variables (generate, egen, import delimited)
            "type" => {
                let t = rest.split(',').next().unwrap_or("").trim();
                match t {
                    "double" => self.type_double = true,
                    "float" => self.type_double = false,
                    _ => return Err(no(format!("set type {t} (Stata: float or double)"))),
                }
                out.caveat(format!(
                    "new numeric variables are {t} from here, as in Stata"
                ));
                Ok(())
            }
            "more" | "varabbrev" | "trace" | "rmsg" | "maxvar" | "matsize" | "niceness"
            | "processors" | "max_memory" | "min_memory" | "segmentsize" => {
                out.caveat(format!(
                    "nothing to do in R: set {what} only changes how Stata runs or prints"
                ));
                Ok(())
            }
            "scheme" => {
                out.caveat("nothing to do in R: set scheme only changes how Stata's graphs look; RCraft's graphs keep their own");
                Ok(())
            }
            // set memory, from before Stata 12: Stata 19 notes it is ignored (a
            // whole number, b k m or g after it), and r(198) for anything else
            m if m.len() >= 3 && "memory".starts_with(m) => {
                let n = rest.trim();
                let digits = n.trim_end_matches(['b', 'k', 'm', 'g', 'B', 'K', 'M', 'G']);
                let line = if n.is_empty() {
                    "stop(\"invalid syntax (Stata: r(198))\", call. = FALSE)".to_string()
                } else if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                    "cat(\"set memory ignored.\\n    Memory no longer needs to be set in modern \
                     Statas; memory adjustments are performed on the fly automatically.\\n\")"
                        .to_string()
                } else {
                    format!(
                        "stop({}, call. = FALSE)",
                        r_text(&format!(
                            "'{n}' found where integer expected (Stata: r(198))"
                        ))
                    )
                };
                out.line(line);
                Ok(())
            }
            other => Err(no(format!("set {other} is not translated yet"))),
        }
    }

    /// `type file [, showtabs lines(#)]`: the file's lines, tabs expanded to stops
    /// every 8 columns (`<T>` with showtabs), the first # with lines(#); a file not
    /// there is Stata's r(601) (observed in Stata 19, 2026-11-15).
    fn type_file(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("showtabs", 8), ("lines", 1)]) {
            return Err(no(format!(
                "type with the option {o} is not translated yet"
            )));
        }
        let main = c.parts.main.trim();
        let one = match main.strip_prefix('"') {
            Some(rest) => rest.strip_suffix('"').is_some_and(|f| !f.contains('"')),
            None => !main.is_empty() && !main.contains(char::is_whitespace),
        };
        if !one {
            return Err(no("type needs one file name"));
        }
        let lines = match opts.arg("lines", 1) {
            Some(n) => match n.trim().parse::<u64>() {
                Ok(v) => v.to_string(),
                Err(_) => return Err(no(format!("type, lines({n}) needs a whole number"))),
            },
            None => "NULL".to_string(),
        };
        let path = file_name(main, "");
        self.helpers.insert("stata_type");
        if !self.quiet(c) {
            out.line(format!(
                "stata_type({}, showtabs = {}, lines = {lines})",
                r_text(&path),
                if opts.has("showtabs", 8) {
                    "TRUE"
                } else {
                    "FALSE"
                }
            ));
        } else {
            out.line(format!(
                "if (!file.exists({0})) stop({1}, call. = FALSE)",
                r_text(&path),
                r_text(&format!("file {path} not found (Stata: r(601))"))
            ));
        }
        Ok(())
    }

    /// `erase` (and `rm`): one file deleted; one that is not there stops with
    /// Stata's message and r(601). No extension is added (Stata 19).
    fn erase(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        if !c.options.is_empty() {
            return Err(no(format!("{} takes no options", c.name)));
        }
        let main = c.parts.main.trim();
        let one = match main.strip_prefix('"') {
            Some(rest) => rest.strip_suffix('"').is_some_and(|f| !f.contains('"')),
            None => !main.is_empty() && !main.contains(char::is_whitespace),
        };
        if !one {
            return Err(no(format!("{} needs one file name", c.name)));
        }
        let path = file_name(main, "");
        let p = r_text(&path);
        out.line(format!(
            "if (!file.exists({p})) stop({})",
            r_text(&format!("file {path} not found"))
        ));
        out.line(format!("invisible(file.remove({p}))"));
        Ok(())
    }

    /// `assert`: where it is false, Stata's count of those rows (none for a
    /// single row), then `assertion is false` and r(9); `rc0` prints them
    /// and goes on, and no rows is `(null assertion)` (Stata 19).
    fn assert(&mut self, c: &Command, opts: &Opts, out: &mut Out) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("rc0", 3)]) {
            return Err(no(format!(
                "assert with the option {o} is not translated yet"
            )));
        }
        if c.prefixes.iter().any(|p| matches!(p, Prefix::By { .. })) {
            return Err(no("by with assert is not translated yet"));
        }
        if c.parts.main.trim().is_empty() {
            return Err(no("assert needs an expression (Stata: invalid syntax)"));
        }
        let d = self.data()?;
        let test = self.expr(&c.parts.main, Use::Condition, out)?;
        let rows = match self.condition(c, out)? {
            Some(cond) => format!("dplyr::filter({d}, {cond})"),
            None => d,
        };
        out.package("dplyr");
        self.helpers.insert("stata_assert");
        out.line(format!(
            "stata_assert(dplyr::pull(dplyr::mutate({rows}, stata_ok = {test}), stata_ok){})",
            if opts.has("rc0", 3) {
                ", rc0 = TRUE"
            } else {
                ""
            }
        ));
        Ok(())
    }

    /// `fvset base #` and `fvset base default`, `fvset clear`: the base level
    /// later models give `i.x`, as if they wrote `ib#.x` (Stata 19). It stays
    /// with the data, so a file the do-file saves keeps it.
    fn fvset(&mut self, c: &Command, out: &mut Out) -> Result<(), Untranslated> {
        if !c.options.is_empty() {
            return Err(no("fvset with options is not translated yet"));
        }
        let (what, rest) = first_word(&c.parts.main);
        let (base, vars) = match what {
            "base" => {
                let (b, vars) = first_word(rest);
                match b {
                    "default" => (None, vars),
                    n if !n.is_empty() && n.chars().all(|ch| ch.is_ascii_digit()) => {
                        (Some(n.to_string()), vars)
                    }
                    other => {
                        return Err(no(format!(
                            "fvset base {other} is not translated yet: only a number or default"
                        )))
                    }
                }
            }
            "clear" => (None, rest),
            other => return Err(no(format!("fvset {other} is not translated yet"))),
        };
        let vars = names(vars)?;
        if vars.is_empty() {
            return Err(no("fvset needs variable names"));
        }
        for v in vars {
            match &base {
                Some(b) => {
                    self.fv_base.insert(v, b.clone());
                }
                None => {
                    self.fv_base.remove(&v);
                }
            }
        }
        out.caveat("nothing runs in R: RCraft writes later models' i. terms with this base level (as ib#.)");
        Ok(())
    }

    /// The line as the translators read it: `cluster(v)` beside a model is the
    /// older `vce(cluster v)`, which `robust` does not change, and `i.x` takes
    /// the base `fvset` chose (both read off Stata 19). `None` when nothing
    /// changes.
    pub(super) fn restated(&self, c: &Command) -> Option<Command> {
        let margins = c.name == "margins";
        if !MODELS.contains(&c.name.as_str()) && !margins {
            return None;
        }
        // the lasso inference commands print Stata's own table, coeflegend and all
        if crate::dofile::INFER_COMMANDS.contains(&c.name.as_str()) {
            return None;
        }
        // so do xtabond, xtdpdsys and xtdpd, which read their own varlist
        // (xtdpd's outcome L(0/#).y is the outcome and its lags)
        if xtdpd::XTDPD_CMDS.contains(&c.name.as_str())
            || c.name == "npregress"
            || c.name == "ivprobit"
        {
            return None;
        }
        // margins after cmclogit prints Stata's own table, cformat() and all
        if margins
            && matches!(&self.e_ret, returned::Returned::Program { cmd, .. } if cmd == "cmclogit")
        {
            return None;
        }
        let mut c2 = c.clone();
        let mut changed = false;
        // options that change only how Stata's table looks (R prints its own),
        // in the shortest forms Stata 19 takes
        let shown = |o: &crate::lang::syntax::Opt| {
            DISPLAY_OPTIONS.iter().any(|(n, m)| o.is(n, *m))
                || (margins && MARGINS_DISPLAY.iter().any(|(n, m)| o.is(n, *m)))
        };
        if c2.options.iter().any(shown) {
            c2.options.retain(|o| !shown(o));
            c2.parts.options = c2
                .options
                .iter()
                .map(|o| match &o.raw {
                    Some(r) => format!("{}({r})", o.name),
                    None => o.name.clone(),
                })
                .collect::<Vec<_>>()
                .join(" ");
            changed = true;
        }
        if margins {
            return changed.then_some(c2);
        }
        let cluster = c.options.iter().find(|o| o.is("cluster", 2));
        if let (Some(cl), false) = (cluster, c.options.iter().any(|o| o.is("vce", 3))) {
            let v = format!("cluster {}", cl.arg().trim());
            c2.options
                .retain(|o| !o.is("cluster", 2) && !o.is("robust", 1));
            c2.options.push(crate::lang::syntax::Opt {
                name: "vce".into(),
                arg: Some(v.clone()),
                raw: Some(v),
            });
            c2.parts.options = c2
                .options
                .iter()
                .map(|o| match &o.raw {
                    Some(r) => format!("{}({r})", o.name),
                    None => o.name.clone(),
                })
                .collect::<Vec<_>>()
                .join(" ");
            changed = true;
        }
        // L(1/2).x is L.x L2.x, l.d.x is LD.x
        if let Ok(main) = ts::expand_ts(&c2.parts.main) {
            if main != c2.parts.main {
                c2.parts.main = main;
                changed = true;
            }
        }
        if !self.fv_base.is_empty() {
            let main = model::with_bases(&c2.parts.main, &self.fv_base);
            if main != c2.parts.main {
                c2.parts.main = main;
                changed = true;
            }
        }
        changed.then_some(c2)
    }
}

/// Where a Stata storage type puts a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Storage {
    Byte,
    Int,
    Long,
    Float,
    Double,
    Str,
}

impl Storage {
    /// The display format Stata gives a new numeric variable of this type.
    fn default_format(self) -> Option<&'static str> {
        match self {
            Storage::Byte | Storage::Int => Some("%8.0g"),
            Storage::Long => Some("%12.0g"),
            Storage::Float => Some("%9.0g"),
            Storage::Double => Some("%10.0g"),
            Storage::Str => None,
        }
    }
}

fn storage(ty: &str) -> Option<Storage> {
    Some(match ty {
        "byte" => Storage::Byte,
        "int" => Storage::Int,
        "long" => Storage::Long,
        "float" => Storage::Float,
        "double" => Storage::Double,
        t if t.starts_with("str") => Storage::Str,
        _ => return None,
    })
}

/// A numeric value as Stata stores it in a variable of `storage`.
fn stored(
    value: &str,
    storage: Storage,
    helpers: &mut BTreeSet<&'static str>,
    out: &mut Out,
) -> String {
    match storage {
        Storage::Float => {
            helpers.insert("stata_float");
            format!("stata_float({value})")
        }
        Storage::Double | Storage::Str => value.to_string(),
        Storage::Byte | Storage::Int | Storage::Long => {
            let (lo, hi) = match storage {
                Storage::Byte => (-127, 100),
                Storage::Int => (-32767, 32740),
                _ => (-2147483647, 2147483620),
            };
            out.caveat("whole-number storage types keep the whole part, and values out of range become missing");
            format!("(\\(v) {{ v <- trunc(v); v[v < {lo} | v > {hi}] <- NA; v }})({value})")
        }
    }
}

fn wrap(code: &str) -> String {
    if code.starts_with('(') && code.ends_with(')') {
        code.to_string()
    } else {
        format!("({code})")
    }
}

fn wrap_sel(sel: &str) -> String {
    if sel.starts_with("c(") || !sel.contains([' ', ':', '(']) {
        sel.to_string()
    } else {
        format!("({sel})")
    }
}

fn label_object(name: &str) -> String {
    format!("label_{name}")
}

/// `1 "Yes" 2 "No"` as (value, text) pairs.
fn label_pairs(text: &str) -> Result<Vec<(f64, String)>, Untranslated> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let (num, after) = first_word(rest);
        let v: f64 = num
            .parse()
            .map_err(|_| no(format!("label define: {num} is not a whole number")))?;
        let after = after.trim_start();
        let (t, next) = if let Some(q) = after.strip_prefix('"') {
            let end = q
                .find('"')
                .ok_or_else(|| no("label define: a label's quotes are not closed"))?;
            (q.get(..end).unwrap_or(""), q.get(end + 1..).unwrap_or(""))
        } else {
            first_word(after)
        };
        out.push((v, t.to_string()));
        rest = next.trim();
    }
    Ok(out)
}

/// The 1-based column of an Excel cell reference like `B3` or `AA1:C9`.
fn excel_column(cell: &str) -> Option<usize> {
    let letters: String = cell
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if letters.is_empty() {
        return None;
    }
    Some(
        letters
            .to_ascii_uppercase()
            .bytes()
            .fold(0usize, |n, b| n * 26 + usize::from(b - b'A' + 1)),
    )
}

/// Whether every `var[...]` in `exp` is an earlier row (`_n-k`, k a whole
/// number of 1 or more) or the row itself or a later one, so the replace can
/// be done again until it settles.
fn own_subscripts_earlier(exp: &str, var: &str) -> bool {
    use crate::lang::expr::{BinaryOp, Expr};
    fn walk(e: &Expr, var: &str) -> bool {
        match e {
            // an earlier row (`_n-k`, done again until it settles), or the row
            // itself or a later one (`_n`, `_n+k`, `_N`), which Stata reads
            // before replacing it, as R does
            Expr::Subscript(n, i) if n == var => match i.as_ref() {
                Expr::Name(m) => m == "_n" || m == "_N",
                Expr::Binary(op @ (BinaryOp::Sub | BinaryOp::Add), l, r) => {
                    matches!(l.as_ref(), Expr::Name(m) if m == "_n")
                        && matches!(r.as_ref(), Expr::Number(k)
                            if k.fract() == 0.0 && (*k >= 1.0 || (*op == BinaryOp::Add && *k >= 0.0)))
                }
                _ => false,
            },
            Expr::Subscript(_, i) => walk(i, var),
            Expr::Unary(_, a) => walk(a, var),
            Expr::Binary(_, a, b) => walk(a, var) && walk(b, var),
            Expr::Call(_, args) => args.iter().all(|a| walk(a, var)),
            _ => true,
        }
    }
    // `x = x[1]` alone: row 1 takes its own value, so every row gets the
    // first row's value as it was
    let first_alone = |e: &Expr| matches!(e, Expr::Subscript(n, i) if n == var && matches!(i.as_ref(), Expr::Number(k) if *k == 1.0));
    crate::lang::expr::parse(exp).is_ok_and(|e| first_alone(&e) || walk(&e, var))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::read;

    #[test]
    fn extended_missing_values_in_commands_go_by_their_places() {
        // a .dta may hold .a to .z (Stata 19, plan/stata/extended-missing.md)
        let out = r("use s
egen m = rowmax(a b)
egen n = rowmin(a b)
egen f = rowfirst(a b)
egen tg = tag(a), missing
recode a (1/.b = 9) (.d/1 = 4)
collapse (max) x = a (firstnm) y = a, by(g)");
        assert!(out[1].contains("r[a] <- m[[ncol(m)]][a]"), "{out:?}");
        assert!(out[2].contains("stata_untag(do.call(pmin"), "{out:?}");
        assert!(
            out[3].contains(
                r"Reduce(\(r, v) ifelse(is.na(v), r, v), rev(as.list(dplyr::pick(c(a, b)))))"
            ),
            "{out:?}"
        );
        assert!(
            out[4].contains("(stata_sort_keys(dplyr::pick(a)), TRUE)")
                && out[4].contains("& (rep(TRUE, nrow(k)))[s]"),
            "{out:?}"
        );
        assert!(
            out[5].contains(
                "((!is.na(a) & a >= 1) | (stata_mv(a) >= 1 & stata_mv(a) <= 3)) ~ 9, rep_len(FALSE, length(a)) ~ 4"
            ),
            "{out:?}"
        );
        assert!(
            out[6].contains("stata_mv_max(a)") && out[6].contains("stata_mv_firstnm(a)"),
            "{out:?}"
        );
        // without a .dta or a stored .a to .z the R is as before
        let out = r("clear
set obs 3
generate a = _n
generate b = .
egen m = rowmax(a b)
recode a (1/. = 9)
sort a");
        assert!(out.iter().all(|l| !l.contains("stata_mv")), "{out:?}");
        assert!(
            out.iter()
                .any(|l| l.contains("((!is.na(a) & a >= 1) | is.na(a)) ~ 9")),
            "{out:?}"
        );
    }

    #[test]
    fn a_file_name_becomes_a_name_r_can_assign_to() {
        assert_eq!(frame_name("study.dta"), "study");
        assert_eq!(frame_name("C:/data/My Study.dta"), "my_study");
        assert_eq!(frame_name("2024.dta"), "data_2024");
        // reserved in R, and the translation's own objects
        assert_eq!(frame_name("repeat.dta"), "data_repeat");
        assert_eq!(frame_name("function.dta"), "data_function");
        assert_eq!(frame_name("stata_b.dta"), "data_stata_b");
    }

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

    #[test]
    fn results_posted_outside_the_models_clear_a_failed_fit() {
        // a model R stopped in leaves stata_fit_failed TRUE; nl's results
        // replace it, so what reads e() or _b[] after nl must not stop
        let out = r("use d
capture logit y x
nl (y = {a = 1} * exp({b = 0.1} * x))
display _b[/a]");
        assert!(out[1].contains("stata_fit_failed <- TRUE"), "{out:?}");
        // nl's results clear the flag once R has run it; if R stops in nl for
        // a reason that is not Stata's own error, the flag goes up instead
        assert!(
            out[2].starts_with("withCallingHandlers(")
                && out[2].contains("stata_fit_failed <- FALSE\n}, error = stata_post_failed)"),
            "{out:?}"
        );
        // nl keeps no rm(): nothing before it is taken away
        assert!(!out[2].contains("rm(list = intersect("), "{out:?}");
        // a line that leaves e() as it was does not touch the flag
        let out = r("use d\nlogit y x\nsummarize x");
        assert!(!out[2].contains("stata_fit_failed"), "{out:?}");
    }

    #[test]
    fn a_variable_named_twice_in_a_model_is_declined() {
        let out = r("use auto\nregress price mpg mpg weight");
        assert!(out[1].contains("NOT: mpg named twice"), "{out:?}");
        // a new fit takes the last one's results away first
        let out = r("use auto\nregress price mpg");
        assert!(
            out[1].contains(
                "
rm(list = intersect("
            ),
            "{out:?}"
        );
        // the last model is kept aside, and comes back if R stops in the fit
        assert!(out[1].contains("stata_prev_fit <- mget("), "{out:?}");
        assert!(
            out[1].contains(
                "stata_fit_failed <- FALSE
}, error = stata_fit_restore)"
            ),
            "{out:?}"
        );
        assert!(
            out[1].trim_end().ends_with("stata_prev_fit <- NULL"),
            "{out:?}"
        );
    }
    #[test]
    fn a_variable_the_data_lack_stops_the_line_before_a_fit_takes_the_last_one_away() {
        let out = r("use d\nregress y x z\nregress y nosuchvar\ntab g\nlist x");
        for i in [1, 2, 3] {
            let first = out[i].lines().next().unwrap_or("");
            assert!(first.starts_with("if (exists(\"d\") && !all(c("), "{out:?}");
            assert!(first.contains("(Stata: r(111))"), "{out:?}");
        }
        // the check comes before the line takes the last model away
        assert!(
            out[2].find("stop(\"variable").unwrap_or(usize::MAX)
                < out[2].find("rm(list").unwrap_or(0)
        );
        assert!(out[2].contains("c(\"y\", \"nosuchvar\")"), "{out:?}");
    }

    #[test]
    fn variables_in_by_keep_drop_collapse_egen_and_expressions_are_checked_before_the_line() {
        let out = r("use d
egen m = mean(x), by(g)
bysort h: summarize x
keep x nosuch
drop if z > 0
collapse (mean) y (sd) w, by(g)
generate q = w if p > 1
count if k > 1 & _n < 5 & s == \"a b\"
drop _all");
        let check = |i: usize| out[i].lines().next().unwrap_or("").to_string();
        assert!(check(1).contains("c(\"x\", \"g\")"), "{out:?}");
        assert!(
            check(2).contains("c(\"x\", \"h\")") || check(2).contains("c(\"h\", \"x\")"),
            "{out:?}"
        );
        assert!(check(3).contains("c(\"x\", \"nosuch\")"), "{out:?}");
        assert!(check(4).contains("c(\"z\")"), "{out:?}");
        assert!(check(5).contains("c(\"y\", \"w\", \"g\")"), "{out:?}");
        assert!(check(6).contains("c(\"w\", \"p\")"), "{out:?}");
        assert!(check(7).contains("c(\"k\", \"s\")"), "{out:?}");
        for i in 1..=7 {
            assert!(check(i).contains("(Stata: r(111))"), "{out:?}");
        }
        // drop _all names no variable
        assert!(!check(8).contains("stop(\"variable"), "{out:?}");
        // a scalar is not a variable
        let out = r("use d
scalar cut = 3
generate q = w if x > cut");
        assert!(
            out[2]
                .lines()
                .next()
                .unwrap_or("")
                .contains("c(\"w\", \"x\")")
                && !out[2].lines().next().unwrap_or("").contains("\"cut\""),
            "{out:?}"
        );
    }

    #[test]
    fn sysuse_and_an_unknown_command_say_why() {
        let out = r("sysuse auto\nsummary x\ngobbledygook x");
        assert!(
            out[0].contains("NOT: sysuse loads Stata's example datasets"),
            "{out:?}"
        );
        assert!(out[0].contains("File > Use my file"), "{out:?}");
        assert!(out[1].contains("summary is not a Stata command"), "{out:?}");
        assert!(out[1].contains("did you mean summarize?"), "{out:?}");
        assert!(
            out[2].contains("gobbledygook is not translated yet"),
            "{out:?}"
        );
    }

    #[test]
    fn list_reads_the_separator_column_only_when_it_is_there() {
        assert!(LIST_HELPER.contains("if (\"stata_sep_\" %in% names(d)) d$stata_sep_ else NULL"));
    }

    #[test]
    fn files_make_and_keep_the_data_frame() {
        let out = r("use \"study hours.dta\", clear\nsave results, replace\nsave results");
        assert_eq!(
            out[0],
            "study_hours <- haven::read_dta(\"study hours.dta\") |> stata_chars_read(\"study hours.dta\")"
        );
        assert_eq!(
            out[1],
            "haven::write_dta(study_hours, \"results.dta\")
stata_chars_write(\"results.dta\", study_hours)"
        );
        assert!(out[2].starts_with("if (file.exists(\"results.dta\")) stop("));
        let out = r("use id score using panel, clear");
        assert_eq!(
            out[0],
            "panel <- haven::read_dta(\"panel.dta\", col_select = c(id, score)) |> stata_chars_read(\"panel.dta\")"
        );
        let out = r("import delimited using data.csv, clear\nimport excel survey.xlsx, sheet(\"Wave 2\") firstrow clear");
        assert!(out[0].starts_with(
            "data <- stata_read_delim(\"data.csv\", na = \"\", show_col_types = FALSE)"
        ));
        assert!(out[0].contains("dplyr::rename_with(tolower)"));
        assert!(
            out[1].starts_with("survey <- readxl::read_excel(\"survey.xlsx\", sheet = \"Wave 2\")")
        );
        assert!(r("gen x = 1")[0].starts_with("NOT: no data is in memory"));
    }

    #[test]
    fn ssc_install_asks_for_a_package_and_the_other_add_on_commands_are_refused() {
        let t = translate(&read(
            "ssc install estout, replace\nssc describe estout\nnet install x, from(y)\n",
        ));
        assert_eq!(t.ssc, ["estout".to_string()]);
        let first = t.lines.first().map(|l| l.result.clone());
        assert!(
            matches!(&first, Some(Ok(r)) if r.code.is_empty() && r.caveats.iter().any(|c| c.contains("rc install estout"))),
            "{first:?}"
        );
        let why: Vec<String> = t
            .lines
            .iter()
            .skip(1)
            .map(|l| l.result.clone().err().map(|e| e.reason).unwrap_or_default())
            .collect();
        assert!(
            why.first().is_some_and(|w| w.contains("add-ons are Stata")),
            "{why:?}"
        );
        assert!(
            why.get(1).is_some_and(|w| w.contains("out of scope")),
            "{why:?}"
        );
    }

    #[test]
    fn what_reads_r_back_comes_with_the_command_that_leaves_it() {
        // no model before it: summarize alone must bring stata_rget
        let t = translate(&read("use s\nsummarize y\ndisplay r(mean)\n"));
        assert!(t
            .helpers
            .iter()
            .any(|h| h.contains("stata_rget <- function")));
    }

    #[test]
    fn generate_and_replace_follow_statas_rules() {
        let all = r("use s\ngen y = x * 2 if g == 1\ngen double z = 0.1\ngen str5 t = \"a\" + s if x > 1\nreplace y = 0 if y == .\nbysort g: gen n = _n\nreplace x = x[_n-1] if missing(x)");
        // the last line of each is the change; the first checks the name
        assert_eq!(
            all[1].lines().find(|l| l.contains("already defined")),
            Some("if (\"y\" %in% names(s)) stop(\"variable y already defined\")")
        );
        // (the notes Stata prints, after it, are left aside)
        let out: Vec<&str> = all
            .iter()
            .map(|s| {
                s.lines()
                    .rfind(|l| {
                        !l.starts_with("stata_gen_note")
                            && !l.starts_with("stata_chg_note")
                            && !l.starts_with("attr(")
                    })
                    .unwrap_or("")
            })
            .collect();
        // the data was read from a file, so .a to .z may be in x: x * 2 is `.` there
        assert_eq!(out[1], "s <- s |> dplyr::mutate(y = dplyr::if_else((!is.na(g) & g == 1), stata_float(stata_untag((x * 2))), NA_real_))");
        assert_eq!(out[2], "s <- s |> dplyr::mutate(z = 0.1)");
        // missing x counts as larger than 1; str5 keeps 5 characters
        assert_eq!(out[3], "s <- s |> dplyr::mutate(t = dplyr::if_else((is.na(x) | x > 1), substr(paste0(\"a\", s), 1, 5), \"\"))");
        assert_eq!(
            out[4],
            "s <- s |> dplyr::mutate(y = stata_chg(y, dplyr::if_else((stata_mv(y) == 1), stata_float(0), y)))"
        );
        // a .dta may hold .a to .z: each is a group of its own
        assert_eq!(out[5], "s <- s |> dplyr::arrange(stata_sort_keys(dplyr::pick(g))) |> dplyr::group_by(dplyr::pick(g), stata_tag_k = stata_tag_key(dplyr::pick(g))) |> dplyr::mutate(n = stata_float(dplyr::row_number())) |> dplyr::ungroup() |> dplyr::select(-stata_tag_k)");
        // carried down row by row: each missing row takes the row above, already filled
        assert!(
            out[6].contains("stata_rows_replace(function(stata_cur)")
                && out[6].contains("dplyr::lag(stata_cur, 1)"),
            "{}",
            out[6]
        );
    }

    #[test]
    fn rows_and_columns() {
        let out = r("use s\ndrop if x > 5\nkeep in 1/10\ndrop a b*\nkeep c-e id\nrename (a b) (c d)\nsort g x\ngsort -x g\norder id, first");
        // (the check that the names are in the data comes first, tested on its own)
        let out: Vec<String> = out
            .iter()
            .map(|l| {
                l.lines()
                    .filter(|x| !x.contains("not found (Stata: r(111))"))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect();
        assert_eq!(
            out[1].lines().last(),
            Some("s <- s |> dplyr::filter(!(is.na(x) | x > 5))")
        );
        assert_eq!(
            out[2],
            "s <- s |> dplyr::filter(dplyr::between(dplyr::row_number(), 1, 10))"
        );
        assert_eq!(
            out[3],
            "s <- s |> dplyr::select(-c(a, dplyr::matches(\"^b.*$\")))"
        );
        assert_eq!(out[4], "s <- s |> dplyr::select(-(!c(c:e, id)))");
        assert_eq!(out[5], "s <- s |> dplyr::rename(c = a, d = b)");
        // a .dta may hold .a to .z: they sort by their places
        assert_eq!(
            out[6],
            "s <- s |> dplyr::arrange(stata_sort_keys(dplyr::pick(c(g, x))))"
        );
        assert_eq!(
            out[7],
            "s <- s |> dplyr::arrange(dplyr::desc(x), dplyr::desc(stata_mv(x)), g, stata_mv(g))"
        );
        assert_eq!(out[8], "s <- s |> dplyr::relocate(id)");
    }

    #[test]
    fn labels_are_kept_as_labelled_columns() {
        let out = r("use s\nlabel define yn 0 \"No\" 1 \"Yes\"\nlabel values smoker yn\nlabel variable smoker \"Smokes daily\"\nlabel define yn 2 \"Maybe\", add");
        assert_eq!(out[1], "label_yn <- c(\"No\" = 0, \"Yes\" = 1)");
        assert!(out[2].contains("haven::labelled(as.numeric(v), labels = label_yn"));
        assert_eq!(out[3], "attr(s$smoker, \"label\") <- \"Smokes daily\"");
        assert_eq!(
            out[4],
            "label_yn <- c(\"No\" = 0, \"Yes\" = 1, \"Maybe\" = 2)"
        );
        // a set that exists: Stata's error, as it stops there
        assert!(r("label define a 1 \"x\"\nlabel define a 2 \"y\"")[1]
            .contains("label a already defined (Stata: r(110))"));
    }

    #[test]
    fn what_is_not_translated_says_why() {
        for (src, why) in [
            (
                "use s\nstset t\nstreg x, dist(ggamma)",
                "is not translated yet (exponential",
            ),
            (
                "use s\nforeach v of varlist x y {\nsum `v'\n}",
                "do-file runner",
            ),
            ("use s\nanova y g [aw = w]", "with weights"),
            ("use s\nset seed abc", "only a number"),
            ("use s\ngen x", "newvar = exp"),
        ] {
            let out = r(src);
            assert!(out.iter().any(|l| l.contains(why)), "{src}: {out:?}");
        }
        let t = translate(&read("use s\nset seed 42\nset more off"));
        let script = t.script();
        assert!(script.contains("stata_set_seed(42)"), "{script}");
        assert!(!script.contains("set.seed("), "{script}");
    }

    #[test]
    fn bsample_draws_stata_s_sample_in_r() {
        let out = r("use s\nset seed 1\nbsample\nbsample 5\nbsample if x > 1\n\
                     bsample, cluster(g) idcluster(nc)\nsummarize nc");
        assert_eq!(out[2], "s <- stata_bsample(s)");
        assert_eq!(out[3], "s <- stata_bsample(s, n = 5)");
        assert!(
            out[4].starts_with("s <- stata_bsample(s, sel = dplyr::transmute(s, stata_sel = "),
            "{out:?}"
        );
        assert_eq!(
            out[5],
            "s <- stata_bsample(s, cluster = \"g\", idcluster = \"nc\")"
        );
        assert!(!out[6].starts_with("NOT: "), "{out:?}");
        // shapes not observed in Stata, and the draws' state, say why
        for (src, why) in [
            ("use s\nbsample 3 if x > 1", "if or in and a sample size"),
            ("use s\nbsample, strata(g)", "strata"),
            ("use s\nbsample n", "not a number written out"),
            ("use s\nbsample, idcluster(k)", "needs cluster()"),
            ("use s\nversion 13\nbsample", "KISS32"),
        ] {
            let out = r(src);
            assert!(out.iter().any(|l| l.contains(why)), "{src}: {out:?}");
        }
    }

    #[test]
    fn bootstrap_runs_the_command_on_stata_s_samples() {
        let out = r("use s\nbootstrap m=r(mean), reps(5) seed(3): summarize y\ndisplay _se[m]");
        let b = &out[1];
        assert!(b.contains("stata_set_seed(3)"), "{b}");
        assert!(
            b.contains("stata_bs_begin(\"summarize\", FALSE, 5, FALSE)"),
            "{b}"
        );
        assert!(
            b.contains("stata_bsample(stata_bs_full[stata_bs_rows, , drop = FALSE])"),
            "{b}"
        );
        assert!(b.contains("stata_float(stats::setNames(c("), "{b}");
        assert!(!out[2].starts_with("NOT: "), "{out:?}");
        let out = r("use s\nbootstrap _b, reps(4) nodots: regress y x");
        assert!(out[1].contains("stata_bs_rows <- stata_esample"), "{out:?}");
        for (src, why) in [
            (
                "use s\nbootstrap, reps(5): summarize y",
                "expression list required",
            ),
            ("use s\nbootstrap r(mean), saving(f): summarize y", "saving"),
            (
                "use s\nbootstrap _b: anova y g",
                "after regress, logit and probit",
            ),
            ("use s\nbootstrap r(mean)", "a command after a colon"),
        ] {
            let out = r(src);
            assert!(out.iter().any(|l| l.contains(why)), "{src}: {out:?}");
        }
    }

    #[test]
    fn an_if_with_one_value_for_the_data_is_given_each_row() {
        let out = r(
            "use s\ngenerate z = x if _N > 5\nreplace z = 1 if x[1] == 2\ngenerate w = x if x > 1",
        );
        assert!(out[1].contains("dplyr::if_else(rep_len("), "{out:?}");
        assert!(out[2].contains("dplyr::if_else(rep_len("), "{out:?}");
        assert!(!out[3].contains("rep_len("), "{out:?}");
    }

    #[test]
    fn random_draws_are_statas_own() {
        let out = r("set obs 6\nset seed 11\ngenerate g = mod(_n, 2)\n\
                     generate double x = runiform() if g == 1\n\
                     replace x = rnormal(10, 2) in 2/3\n\
                     bysort g: generate y = rgamma(2.5, 1)\n\
                     keep if runiform() < .9\n\
                     display runiform(2, 5)\n\
                     expand 1 + (runiform() < .5) if g == 1");
        assert_eq!(out[1], "stata_set_seed(11)");
        // the rows the if selects draw, one each, in order
        assert!(
            out[3].contains("data <- data |> dplyr::mutate(x = dplyr::if_else(rep_len((!is.na(g) & g == 1), dplyr::n()), stata_runiform(rep_len((!is.na(g) & g == 1), dplyr::n())), NA_real_))"),
            "{out:?}"
        );
        assert!(
            out[4].contains("stata_rnormal(rep_len(dplyr::between(dplyr::row_number(), 2, 3), dplyr::n()), 10, 2)"),
            "{out:?}"
        );
        assert!(out[5].contains("dplyr::group_by(dplyr::pick(g)) |> dplyr::mutate(y = stata_float(stata_rgamma(dplyr::n(), 2.5, 1)))"), "{out:?}");
        // the missing rule writes the value twice, so the draw is named once
        assert!(
            out[6].contains("dplyr::filter(local({.stata_draw <- stata_runiform(dplyr::n()); (!is.na(.stata_draw) & .stata_draw < 0.9)}))"),
            "{out:?}"
        );
        assert!(out[7].contains("stata_runiform(1, 2, 5)"), "{out:?}");
        assert!(
            out[8].contains("stata_runiform(rep_len((!is.na(g) & g == 1), dplyr::n()))"),
            "{out:?}"
        );
        assert!(out.iter().all(|l| !l.starts_with("NOT")), "{out:?}");
        // several plain runiform() in one expression: a row takes its draws in turn, the
        // operands read left to right (Stata 19)
        let out = r("set obs 4\ngenerate yo = 1 + (runiform() < .5) + (runiform() < invlogit(2))\ngenerate z = runiform() - 1000 * runiform()\nkeep if runiform() + runiform() > 1");
        assert!(
            out[1].contains("local({.stata_draw <- stata_runiform_k(dplyr::n(), 2);"),
            "{out:?}"
        );
        assert!(
            out[1].contains(".stata_draw[, 1]") && out[1].contains(".stata_draw[, 2]"),
            "{out:?}"
        );
        assert!(
            out[2].contains("stata_runiform_k(dplyr::n(), 2)"),
            "{out:?}"
        );
        assert!(
            out[3].contains("stata_runiform_k(dplyr::n(), 2)"),
            "{out:?}"
        );
        assert!(out.iter().all(|l| !l.starts_with("NOT")), "{out:?}");
        // what is not translated says why
        for (src, why) in [
            (
                "set obs 2\ngenerate x = runiform() + rnormal()",
                "second random draw",
            ),
            (
                "set obs 2\ngenerate x = rnormal() if runiform() < .5",
                "both the value and the if",
            ),
            (
                "set obs 2\ngenerate x = inrange(runiform(), 0, runiform())",
                "from the last to the first",
            ),
            (
                "set obs 2\ngenerate x = runiform() + runiform(0, 1)",
                "second random draw",
            ),
            ("set obs 2\nsummarize if runiform() < .5", "not here yet"),
            ("set obs 2\ngenerate x = rgamma(2)", "with 1 arguments"),
            (
                "set obs 2\nkeep if runiform() < .5 in 1",
                "together with in",
            ),
            ("set seed 2147483648", "(Stata: '2147483648' found"),
            (
                "version 13\nset obs 2\ngenerate x = uniform()",
                "older generator (KISS32)",
            ),
        ] {
            let out = r(src);
            assert!(out.iter().any(|l| l.contains(why)), "{src}: {out:?}");
        }
        // after a line that drew and was not translated, draws wait for a set seed
        let out = r("set obs 2\ngenerate a = rpoisson(2)\ngenerate b = runiform()\nset seed 3\ngenerate c = runiform()");
        assert!(out[2].contains("not Stata's: a line before it that draws was not translated (generate a = rpoisson(2))"), "{out:?}");
        assert!(!out[4].starts_with("NOT"), "{out:?}");
    }

    /// `egen cut()` with at() and group() (P2C.12ao).
    #[test]
    fn egen_cut_bins_by_edges_and_by_counts() {
        let out = r("set obs 5\ngenerate x = _n\negen a = cut(x), at(1 3 5)\negen double d = cut(x), at(1(2)5) icodes\negen g = cut(x), group(2) label\negen if_ = cut(x) if x > 1, group(2)\ncapture egen q = cut(x)\ncapture egen b = cut(x), at(5 3)\ncapture egen byte c = cut(x), at(1 3)");
        assert!(
            out[2].contains("stata_cut(x, TRUE, at = c(1, 3, 5), icodes = FALSE)")
                && out[2].contains("stata_float(")
                && out[2].contains("stata_gen_note("),
            "{out:?}"
        );
        assert!(
            out[3].contains("as.numeric(stata_cut(x, TRUE, at = c(1, 3, 5), icodes = TRUE))"),
            "{out:?}"
        );
        assert!(
            out[4].contains("stata_cut(x, TRUE, group = 2)")
                && out[4].contains("label_g <- stata_cut_labels(")
                && out[4].contains("vallab = \"g\""),
            "{out:?}"
        );
        assert!(out[5].contains("stata_cut(x, "), "{out:?}");
        assert!(out[5].contains("x > 1"), "{out:?}");
        assert!(out[6].contains("(Stata: r(198))"), "{out:?}");
        assert!(out[7].contains("(Stata: r(124))"), "{out:?}");
        // a byte holds the values when they fit: translated as a float's values
        assert!(
            out[8].contains("stata_float(stata_cut(x, TRUE, at = c(1, 3)"),
            "{out:?}"
        );
        // by stops with r(190) after the name and the order of at() are checked
        let out = r("set obs 5\ngenerate x = _n\ngenerate g = 1\nbysort g: egen a = cut(x), at(1 3)\negen b = cut(x), group(2) by(g)\nbysort g: egen c = cut(x), at(3 1)");
        assert!(out[3].contains("(Stata: r(190))"), "{out:?}");
        assert!(out[4].contains("(Stata: r(190))"), "{out:?}");
        assert!(out[5].contains("(Stata: r(124))"), "{out:?}");
        // a label made when the data run cannot be added to here
        let out = r("set obs 5\ngenerate x = _n\negen g = cut(x), group(2) label\nlabel define g 9 \"nine\", add");
        assert!(out[3].starts_with("NOT: label define g"), "{out:?}");
    }

    /// `frame dir`, copy, rename, put, a command in another frame, `frames reset` (P2C.12ao).
    #[test]
    fn frames_list_copy_rename_and_run_commands_in_turn() {
        let out = r("clear\nset obs 3\ngenerate x = _n\nframe create b\nframe b: set obs 2\nframe b: generate y = 1\nframe dir\nframe copy default c\nframe rename c d\nframe put x if x > 1, into(p)\nframe dir\ndisplay c(frame)\nframe nosuch: list\ncapture frame copy default b\nframes reset\nframe dir");
        assert!(out.iter().all(|l| !l.starts_with("NOT")), "{out:?}");
        // b is changed to, the command runs, default is changed back to
        assert!(
            out[4].contains("stata_frames[[\"default\"]] <- data")
                && out[4].contains("stata_set_obs")
                && out[4].contains("data <- stata_frames[[\"default\"]]"),
            "{out:?}"
        );
        // default and b, unsaved data both: stars, no files, rows and columns from R
        assert!(
            out[6].contains(
                "stata_frame_dir(c(\"default\", \"b\"), c(\"*\", \"*\"), c(\"\", \"\"), c(nrow(data), nrow(stata_frames[[\"b\"]])), c(ncol(data), ncol(stata_frames[[\"b\"]])))"
            ),
            "{out:?}"
        );
        assert!(out[7].contains("stata_frames[[\"c\"]] <- data"), "{out:?}");
        assert!(
            out[8].contains("stata_frames[[\"d\"]] <- stata_frames[[\"c\"]]"),
            "{out:?}"
        );
        assert!(
            out[9].contains("dplyr::filter(") && out[9].contains("stata_frames[[\"p\"]]"),
            "{out:?}"
        );
        assert!(
            out[10].contains("c(\"default\", \"b\", \"d\", \"p\")"),
            "{out:?}"
        );
        assert!(out[11].contains("\"default\""), "{out:?}");
        assert!(
            out[12].contains("frame nosuch not found (Stata: r(111))"),
            "{out:?}"
        );
        assert!(
            out[13].contains("frame b already defined (Stata: r(110))"),
            "{out:?}"
        );
        assert!(out[14].contains("rm(stata_frames)"), "{out:?}");
        assert!(
            out[15].contains("c(\"default\"), c(\" \"), c(\"\"), c(0), c(0)"),
            "{out:?}"
        );
        // a line that changes the data in a way not followed: whether the frame is unsaved is not known
        let out = r("clear\nset obs 3\ngenerate x = _n\nreplace x = 2\nframe dir");
        assert!(
            out[4].starts_with("NOT: frame dir marks the frames"),
            "{out:?}"
        );
    }

    #[test]
    fn frlink_frget_and_frval_follow_the_link_while_the_linked_frame_is_as_left() {
        let head = "clear\nset obs 4\ngenerate k = _n\nframe create t\nframe t: set obs 3\nframe t: generate k = _n\nframe t: generate v = 10 * k\n";
        let out = r(&format!(
            "{head}frlink m:1 k, frame(t)\nfrget v, from(t) prefix(a_)\ngenerate w = frval(t, v, -1)\nframe dir"
        ));
        assert!(out.iter().all(|l| !l.starts_with("NOT")), "{out:?}");
        // the link is made by one helper call, which sorts the linked frame and makes the column
        assert!(
            out[7].contains("stata_fl <- stata_frlink(data, stata_frames[[\"t\"]], c(\"k\"), c(\"k\"), FALSE, \"default\", FALSE)")
                && out[7].contains("stata_frames[[\"t\"]] <- stata_fl$there")
                && out[7].contains("data[[\"t\"]] <- stata_fl$link"),
            "{out:?}"
        );
        assert!(
            out[8].contains(
                "data[[\"a_v\"]] <- stata_frget_col(stata_frames[[\"t\"]][[\"v\"]], data[[\"t\"]])"
            ) && out[8].contains("copied from linked frame"),
            "{out:?}"
        );
        assert!(
            out[9].contains("stata_frval(t, stata_frames[[\"t\"]][[\"v\"]], -1)"),
            "{out:?}"
        );
        // frlink and frget unsave the data, so the star of frame dir is known
        assert!(
            out[10].contains("c(\"*\", \"*\")") || out[10].contains("c(\"*\", \" \")"),
            "{out:?}"
        );
        // a line that may have changed the linked frame: the link is not trusted
        let out = r(&format!(
            "{head}frlink m:1 k, frame(t)\nframe t: replace v = 0\nfrget v, from(t) prefix(a_)\ngenerate w = frval(t, v)"
        ));
        assert!(out[9].starts_with("NOT: frget from(t)"), "{out:?}");
        assert!(out[10].starts_with("NOT: frval(t, v)"), "{out:?}");
        // read-only commands and a change of this frame's rows leave it
        let out = r(&format!(
            "{head}frlink m:1 k, frame(t)\nframe t: summarize v\nsort k\ndrop if k == 2\nfrget v, from(t)"
        ));
        assert!(out.iter().all(|l| !l.starts_with("NOT")), "{out:?}");
        // another frlink to the frame on other keys makes the first link stale
        let out = r(&format!(
            "{head}frame t: generate w = k\nfrlink m:1 k, frame(t)\nfrlink m:1 k, frame(t w) generate(l2)\nfrget v, from(t)\nfrget v, from(l2)"
        ));
        assert!(out[10].starts_with("NOT: frget from(t)"), "{out:?}");
        assert!(!out[11].starts_with("NOT"), "{out:?}");
        // under capture, and a frame that is not there
        let out = r(&format!("{head}capture frlink m:1 k, frame(t)"));
        assert!(out[7].starts_with("NOT: frlink under capture"), "{out:?}");
        let out = r(&format!("{head}frlink m:1 k, frame(nosuch)"));
        assert!(
            out[7].contains("frame nosuch not found (Stata: r(111))"),
            "{out:?}"
        );
    }

    #[test]
    fn describe_with_no_data_describes_an_empty_data_set() {
        let out = r("clear\ndescribe, short\ndisplay r(N)");
        assert!(
            out[1].contains("stata_r <- list(k = 0L, N = 0L)"),
            "{out:?}"
        );
        assert!(!out[1].starts_with("NOT"), "{out:?}");
        let out = r("describe x");
        assert!(out[0].starts_with("NOT: no data is in memory"), "{out:?}");
    }

    /// Forms found in published replication packages (P2C.9).
    #[test]
    fn forms_from_replication_packages() {
        let out = r("erase \"a b.dta\"
rm x.dta
erase two words
compress
set niceness 6");
        assert_eq!(
            out[0],
            "if (!file.exists(\"a b.dta\")) stop(\"file a b.dta not found\")\ninvisible(file.remove(\"a b.dta\"))"
        );
        assert!(out[1].contains("file.remove(\"x.dta\")"), "{out:?}");
        assert!(
            out[2].starts_with("NOT: erase needs one file name"),
            "{out:?}"
        );
        assert!(!out[3].starts_with("NOT"), "{out:?}");
        assert!(!out[4].starts_with("NOT"), "{out:?}");
        // cluster() and cl() are vce(cluster); robust beside them goes
        let out = r("use s
regress y x, robust cl(g)
regress y x, vce(cluster g)");
        // the same R but e(cmdline), which is the line as typed
        assert_eq!(out[1].replace("robust cl(g)", "vce(cluster g)"), out[2]);
        // fvset base: later models write i.x as ib#.x, until default or clear
        let out = r("use s
fvset base 3 g
regress y i.g
regress y g#h
fvset base default g
regress y i.g");
        assert!(out[2].contains("stata_ib(g, \"3\")"), "{out:?}");
        assert!(out[3].contains("stata_cells(g, h, \"3\", \"\")"), "{out:?}");
        assert!(!out[5].contains("stata_ib"), "{out:?}");
        assert!(r("use s\nfvset base frequent g")[1].starts_with("NOT"));
        // and the data keeps it: save and use bring it back, import drops it
        let out = r("use s
fvset base 2 g
save t, replace
import delimited c.csv, clear
regress y i.g
use t, clear
regress y i.g");
        assert!(!out[4].contains("stata_ib"), "{out:?}");
        assert!(out[6].contains("stata_ib(g, \"2\")"), "{out:?}");
        // a label set goes with the data it was defined in
        let out = r("import delimited c.csv, clear
label define yes 1 \"yes\"
import delimited c.csv, clear
label define yes 1 \"yes\"
label define yes 1 \"no\"");
        assert!(!out[3].starts_with("NOT"), "{out:?}");
        assert!(
            out[4].contains("label yes already defined (Stata: r(110))"),
            "{out:?}"
        );
        // reshape long without j() makes _j; append with force
        let out = r("use s
reshape long v, i(id)
append using t, force");
        assert!(out[1].contains("\"_j\""), "{out:?}");
        assert!(
            out[2].contains("stata_forced(s, stata_same_dates(s, haven::read_dta(\"t.dta\")))"),
            "{out:?}"
        );
    }

    #[test]
    fn assert_and_tabulate_generate() {
        let out = r("use s
assert x > 2 if g == 1, rc0
assert x > 2, fast
tabulate g if x > 0, generate(d) missing
tabulate g h, generate(d)");
        assert_eq!(
            out[1],
            "stata_assert(dplyr::pull(dplyr::mutate(dplyr::filter(s, (!is.na(g) & g == 1)), stata_ok = (is.na(x) | x > 2)), stata_ok), rc0 = TRUE)"
        );
        assert!(
            out[2].starts_with("NOT: assert with the option fast"),
            "{out:?}"
        );
        assert!(
            out[3].ends_with("s <- stata_tab_generate(s, \"g\", \"d\", sel = dplyr::pull(dplyr::mutate(s, stata_sel = (is.na(x) | x > 0)), stata_sel), missing = TRUE, tags = TRUE)"),
            "{out:?}"
        );
        assert!(out[4].starts_with("NOT"), "{out:?}");
    }

    #[test]
    fn panel_and_time_series_summaries() {
        let out = r("clear
set obs 6
generate int id = 1 + floor((_n - 1) / 3)
generate int t = mod(_n - 1, 3)
xtdescribe
xtset id
xtdescribe
xtsum t
xtset id t
xtdescribe, patterns(2) width(5)
xtdescribe x
xtsum t if id > 1, i(id)
xttab t
xttab t id
xtsum t [fweight = id]
tsreport id, detail
tsreport id t, casewise
tsreport t, nosuch
tsappend, add(2)
tsappend, last(25jun1965) tsfmt(td)
tsappend
tsappend, add(0)
xtset, clear
tsreport
xtsum t");
        // no xtset, then only a panel: Stata's own stops, the return codes in the text
        assert!(
            out[4].contains("stop(") && out[4].contains("must specify panelvar and timevar"),
            "{out:?}"
        );
        assert!(out[6].contains("must specify timevar"), "{out:?}");
        assert!(
            out[7].contains("stata_xtsum(") && out[7].contains("\"id\""),
            "{out:?}"
        );
        assert!(
            out[9].contains("stata_xtdescribe(")
                && out[9].contains("patterns = 2, width = 5")
                && out[9].contains("fmts = c("),
            "{out:?}"
        );
        assert!(out[10].contains("varlist not allowed"), "{out:?}");
        assert!(
            out[11].contains("stata_xtsum(") && out[11].contains("id > 1"),
            "{out:?}"
        );
        assert!(out[12].contains("stata_xttab("), "{out:?}");
        assert!(out[13].contains("too many variables"), "{out:?}");
        assert!(out[14].contains("weights not allowed"), "{out:?}");
        assert!(
            out[15].contains("stata_obs_ = dplyr::row_number()")
                && out[15].contains("detail = TRUE"),
            "{out:?}"
        );
        assert!(out[16].contains("casewise = TRUE"), "{out:?}");
        assert!(out[17].contains("option nosuch not allowed"), "{out:?}");
        assert!(
            out[18].contains("stata_tsappend(") && out[18].contains("add = 2"),
            "{out:?}"
        );
        assert!(out[19].contains("last = "), "{out:?}");
        assert!(
            out[20].contains("you must specify either add() or last()"),
            "{out:?}"
        );
        assert!(out[21].contains("positive integer"), "{out:?}");
        assert!(out[23].contains("time variable not set"), "{out:?}");
        assert!(out[24].contains("must specify panelvar"), "{out:?}");
    }

    #[test]
    fn time_series_operators() {
        let out = r("clear
set obs 5
generate t = _n
generate x = _n
generate L1 = L.x
tsset t
generate a = L.x + D2.x
regress x l.d.x L(1/2).t
predict p
by t: generate b = L.x
replace t = L.x
xtset t
generate c = L.x
tsset t
tsset, clear
generate d = F.x
tsset t
replace x = L.x + 1 if x > 2
replace t = D.t");
        assert!(out[4].contains("time variable not set"), "{out:?}");
        assert!(out[5].contains("stata_tsset(data, \"t\")"), "{out:?}");
        assert!(
            out[6].contains("stata_ts(x, 1, 0, 0, t, NULL, 1)")
                && out[6].contains("stata_ts(x, 0, 2, 0, t, NULL, 1)"),
            "{out:?}"
        );
        assert!(
            out[7].contains("LD.x = stata_ts(x, 1, 1, 0, t, NULL, 1)")
                && out[7].contains("L2.t = stata_ts(t, 2, 0, 0, t, NULL, 1)")
                && out[7].contains("~ LD.x + L.t + L2.t"),
            "{out:?}"
        );
        assert!(out[8].contains("dplyr::mutate(data, LD.x = "), "{out:?}");
        assert!(
            out[9].starts_with("NOT: by with time-series operators"),
            "{out:?}"
        );
        assert!(!out[10].starts_with("NOT"), "{out:?}");
        // xtset with only a panel leaves no time
        assert!(out[12].contains("time variable not set"), "{out:?}");
        assert!(out[15].contains("time variable not set"), "{out:?}");
        assert!(
            out[17].contains("stata_rows_replace(function(stata_cur) dplyr::if_else("),
            "{out:?}"
        );
        assert!(
            out[17].contains("stata_ts(stata_cur, 1, 0, 0, t, NULL, 1)"),
            "{out:?}"
        );
        assert!(
            out[18].starts_with("NOT: replace that reads t at this or a later time"),
            "{out:?}"
        );
    }

    #[test]
    fn bs_and_bstrap_are_bootstrap_and_in_picks_the_sample() {
        let out = r("use d
bs r(mean), reps(5) seed(1): summarize y in 10/40
bstrap r(mean), reps(5): summarize y if g == 1
bst r(mean), reps(5): summarize y
bs _b, reps(5): regress y x in 10/40");
        // in: the rows picked once, the command run on them without it
        assert!(
            out[1].contains("stata_bs_rows <- dplyr::pull(")
                && out[1].contains("d <- stata_bs_full[stata_bs_rows, , drop = FALSE]"),
            "{out:?}"
        );
        assert!(out[2].contains("stata_bs_rows <- dplyr::pull("), "{out:?}");
        assert!(out[3].starts_with("NOT"), "{out:?}");
        assert!(
            out[4].contains("estimation command with in is not translated"),
            "{out:?}"
        );
    }

    #[test]
    fn outreg2_onecol_is_taken_after_models_of_one_equation_only() {
        let out = r("use d
regress y x
outreg2 using t.xls, tstat bdec(3) tdec(2) replace onecol
logit b x
outreg2 using t.xls, tstat bdec(3) tdec(2) onecol");
        assert!(!out[2].starts_with("NOT"), "{out:?}");
        assert!(
            out[4].contains("onecol after logit is not translated yet"),
            "{out:?}"
        );
    }

    #[test]
    fn cd_without_a_folder_prints_it_on_windows_and_stays() {
        // Stata 19 on Windows: cd and cd "" print the folder, c(pwd) unchanged
        let out = r("cd \"C:/work/data\"
cd \"\"
cd
clear
set obs 3
generate t = _n
tsset t
save FOMC, replace
use \"C:/work/data/fomc.dta\", clear
generate l = L.t");
        for line in &out[1..3] {
            assert!(
                line.starts_with("if (.Platform$OS.type == \"windows\") cat(getwd()")
                    && line.contains("stop(\"cd without a folder goes to the home folder"),
                "{out:?}"
            );
        }
        // the folder is still C:/work/data, so the file saved there is known
        assert!(
            out[9].contains("stata_ts(t, 1, 0, 0, t, NULL, 1)"),
            "{out:?}"
        );
    }

    #[test]
    fn a_file_saved_after_cd_keeps_its_settings_when_read_by_its_full_path() {
        let out = r("clear
set obs 3
generate t = _n
generate x = _n
cd \"C:/work/data\"
tsset t
save FOMC, replace
use \"C:/Work/Data/fomc.dta\", clear
generate l = L.x
cd sub
use \"C:/work/data/other\", clear
generate m = L.x");
        assert!(!out[8].starts_with("NOT"), "{out:?}");
        assert!(
            out[8].contains("stata_ts(x, 1, 0, 0, t, NULL, 1)"),
            "{out:?}"
        );
        assert!(out[11].contains("not known here"), "{out:?}");
    }

    #[test]
    fn display_options_change_only_the_table() {
        let out = r("use s
regress y x, base cf(%5.3f) noomit vsquish
xtset id t
xtreg y x, fe vce(robust) baselevel
margins, dydx(x) asobserved cformat(%5.3f)
margins, dydx(x) aso
regress y x, vsq");
        assert!(out[1].contains("stats::lm(y ~ x"), "{out:?}");
        assert!(!out[3].starts_with("NOT"), "{out:?}");
        assert!(!out[4].starts_with("NOT"), "{out:?}");
        // shorter than Stata takes: refused as Stata refuses them
        assert!(
            out[5].starts_with("NOT: margins with the option aso"),
            "{out:?}"
        );
        assert!(
            out[6].starts_with("NOT: regress with the option vsq"),
            "{out:?}"
        );
    }

    #[test]
    fn estimates_store_and_restore() {
        let out = r("use s
estimates store a
regress y x
est sto a
logit d x
est res a
predict p
estimates drop a
estimates restore a
estimates restore zz");
        assert!(
            out[1].starts_with("NOT: estimates store: no model"),
            "{out:?}"
        );
        assert!(out[3].contains("stata_stored[[\"a\"]] <- mget("), "{out:?}");
        assert!(out[5].contains("list2env(stata_stored[[\"a\"]]"), "{out:?}");
        assert!(out[5].contains("(results a are active now)"), "{out:?}");
        // predict reads the model restored: regress's linear prediction
        assert!(!out[6].starts_with("NOT"), "{out:?}");
        assert!(!out[6].contains("type = \"response\""), "{out:?}");
        // a name no longer stored is Stata's error, r(111)
        assert_eq!(out[8], "stop(\"estimation result a not found\")");
        assert_eq!(out[9], "stop(\"estimation result zz not found\")");
        // after a line that was not translated it may be stored in Stata
        let out = r("use s
regress y x
frobnicate m
estimates restore m
predict p");
        assert!(out[3].starts_with("NOT: estimates restore m"), "{out:?}");
        assert!(out[4].starts_with("NOT"), "{out:?}");
    }

    #[test]
    fn set_obs_and_capture_and_rc() {
        let out = r("clear
set obs 3
generate x = _n
set obs 5");
        assert_eq!(out[1], "data <- stata_set_obs(NULL, 3, show = TRUE)");
        assert_eq!(out[3], "data <- stata_set_obs(data, 5, show = TRUE)");
        assert!(r("set obs many")[0].starts_with("NOT: set obs many"));
        let out = r("use s
capture drop nosuch
display _rc");
        assert!(out[1].starts_with("stata_rc <- tryCatch("), "{out:?}");
        assert!(out[1].ends_with("stata_captured(e, FALSE))"), "{out:?}");
        assert!(out[2].contains("stata_rc"), "{out:?}");
        // capture noisily shows Stata's message for the error
        let out = r("use s
capture noisily display nosuch");
        assert!(out[1].ends_with("stata_captured(e, TRUE))"), "{out:?}");
        // a line under capture that is not translated leaves _rc unknown
        let out = r("use s
capture frobnicate
display _rc
capture drop x
display _rc");
        assert!(out[2].starts_with("NOT: _rc is not known"), "{out:?}");
        assert!(out[4].contains("stata_rc"), "{out:?}");
    }

    #[test]
    fn an_expression_stata_rejects_stops_with_its_code_under_capture() {
        let out = r("use s
capture noisily generate y = x +
display _rc
capture generate z = (x
capture noisily display \"a\" 4 \\ 5
capture noisily display 5-
capture display +x
display _rc");
        // the stop carries Stata's return code, in RCraft's own words
        assert!(out[1].contains("stop("), "{out:?}");
        assert!(out[1].contains("(Stata: r(198))"), "{out:?}");
        assert!(out[1].ends_with("stata_captured(e, TRUE))"), "{out:?}");
        assert!(out[2].contains("stata_rc"), "{out:?}");
        assert!(out[3].contains("(Stata: r(132))"), "{out:?}");
        // the items before the bad one are shown first
        assert!(
            out[4].contains("stata_display(list(\"text\", \"a\")"),
            "{out:?}"
        );
        assert!(out[4].contains("(Stata: r(198))"), "{out:?}");
        assert!(out[5].contains("(Stata: r(198))"), "{out:?}");
        assert!(out[6].contains("(Stata: r(198))"), "{out:?}");
        // not under capture the line is refused: Stata ends the do-file there
        let out = r("use s
generate y = x +");
        assert!(
            out[1].starts_with("NOT: Stata would not read it"),
            "{out:?}"
        );
        // a form Stata reads (the = before an expression is dropped) is not an error
        let out = r("use s
capture display 3 = 4");
        assert!(!out[1].contains("stop("), "{out:?}");
    }

    #[test]
    fn a_model_that_is_not_translated_hides_the_one_before() {
        let out = r("use s
regress y x
mixed y x
estat ic
predict yh
display _b[x]
regress y x
estat ic");
        assert!(out[2].starts_with("NOT: mixed"), "{out:?}");
        assert!(
            out[3].starts_with("NOT: estat: the model Stata holds here is not known: mixed y x"),
            "{out:?}"
        );
        assert!(out[4].starts_with("NOT: predict: the model"), "{out:?}");
        assert!(out[5].starts_with("NOT: "), "{out:?}");
        assert!(!out[7].starts_with("NOT: "), "{out:?}");
        // a line that only fails to translate for a display reason keeps it
        let out = r("use s
regress y x
list frobnicate in 1/3
estat ic");
        assert!(!out[3].starts_with("NOT: "), "{out:?}");
        // so do the commands that only read the model, unless they post
        let out = r("use s
regress y x
lsens
lincom x
estimates store m1
lincom x
margins, dydx(x) post
lincom x");
        assert!(out[2].starts_with("NOT: "), "{out:?}");
        assert!(!out[3].starts_with("NOT: "), "{out:?}");
        assert!(!out[5].starts_with("NOT: "), "{out:?}");
        assert!(out[7].starts_with("NOT: "), "{out:?}");
        // (after a line that was not translated, m1 may have been stored in Stata)
        let out = r("use s
frobnicate
regress y x
estimates restore m1
lincom x");
        assert!(out[3].starts_with("NOT: estimates restore m1"), "{out:?}");
        assert!(out[4].starts_with("NOT: lincom: the model"), "{out:?}");
    }

    #[test]
    fn a_later_fit_gives_back_the_model_a_lost_line_took() {
        // regress, then a line that is not translated (it may have refitted),
        // then regress again: the replay and the estat after it work again
        let out = r("use s
regress y x
mixed y x
regress y x
regress
estat ic");
        assert!(out[2].starts_with("NOT: mixed"), "{out:?}");
        assert!(!out[4].starts_with("NOT: "), "{out:?}");
        assert!(!out[5].starts_with("NOT: "), "{out:?}");
        // before the second fit, the replay is still refused
        let out = r("use s
regress y x
mixed y x
regress");
        assert!(
            out[3].starts_with("NOT: regress: the model Stata holds"),
            "{out:?}"
        );
    }

    #[test]
    fn a_single_equals_works_where_stata_reads_one_in_bitest_and_ttest() {
        // `=` for `==`: the same R, and no "=exp required" or "not a variable name"
        for (single, double) in [
            ("bitest y = 0.5", "bitest y == 0.5"),
            ("ttest x = 0", "ttest x == 0"),
            ("ttest x = y", "ttest x == y"),
            ("ttest x=0", "ttest x==0"),
        ] {
            let a = r(&format!("use s\n{single}"));
            let b = r(&format!("use s\n{double}"));
            assert_eq!(a, b, "{single}");
            assert!(!a[1].starts_with("NOT: "), "{single}: {a:?}");
            assert!(!a[1].contains("=exp required"), "{single}: {a:?}");
        }
        // a lone comparison is still not a test value
        let out = r("use s\nbitest y >= 0.5");
        assert!(out[1].contains("=exp required"), "{out:?}");
    }

    #[test]
    fn preserve_and_restore_bring_the_data_back() {
        let out = r("use a
preserve
use b
restore
summarize x
restore");
        assert_eq!(out[1], "stata_preserved <- a");
        assert_eq!(
            out[3],
            "rm(b)
a <- stata_preserved
rm(stata_preserved)"
        );
        assert!(out[4].contains("a"), "{out:?}");
        assert!(
            out[5].starts_with("NOT: restore: nothing was preserved"),
            "{out:?}"
        );
        let out = r("use a
preserve
keep if x > 1
restore, preserve
restore, not");
        assert_eq!(out[3], "a <- stata_preserved");
        assert_eq!(out[4], "rm(stata_preserved)");
    }

    #[test]
    fn quietly_and_capture_hide_what_a_line_prints() {
        let out = r(concat!(
            "use s\nquietly display \"hidden\"\ncapture display \"hidden\"\n",
            "capture noisily display \"shown\"\nnoisily quietly display \"hidden\"\n",
            "quietly noisily display \"shown\"\ndisplay \"shown\"\n",
        ));
        let hidden: Vec<bool> = out
            .iter()
            .skip(1)
            .map(|c| c.contains("capture.output("))
            .collect();
        assert_eq!(hidden, [true, true, false, true, false, false], "{out:?}");
        // a line that changes the data and is not translated: the data after it is not known
        let out = r("use a\ncross using other\ndisplay _N\nuse b\ndisplay _N");
        assert!(
            out[2].starts_with("NOT: the data in memory is not known here"),
            "{out:?}"
        );
        assert!(!out[4].starts_with("NOT"), "{out:?}");
        let out = r("use a\nkeep if rpoisson(1) < .5\nsummarize x\nlabel variable x \"X\"");
        assert!(
            out[2].starts_with("NOT: the data in memory is not known here"),
            "{out:?}"
        );
        // .a to .z compare by their place in Stata's order
        let out = r("display . < .a
display . == .");
        assert!(out[0].contains("as.numeric(TRUE)"), "{out:?}");
        assert!(!out[1].starts_with("NOT"), "{out:?}");
        // a recode by a missing value takes that one only (Stata 19)
        let out = r("use s\nrecode x (.d = 9) (.w = .) (1 = .a) (.a/.w = 5)");
        assert!(
            out[1].contains("stata_mv(x) %in% c(5) ~ 9")
                && out[1].contains("stata_mv(x) %in% c(24) ~ NA_real_")
                && out[1].contains("x %in% c(1) ~ haven::tagged_na(\"a\")")
                && out[1].contains("(stata_mv(x) >= 2 & stata_mv(x) <= 24) ~ 5"),
            "{out:?}"
        );
        // a variable whose line was not translated: the lines that use it say so
        let out = r(concat!(
            "use a\ngenerate double y = rpoisson(2)\ngenerate z = y * 2\nregress z x\n",
            "display \"y is fine in text\"\ngenerate y = 1\nsummarize y\ngenerate w = L.x\n",
        ));
        assert!(
            out[2].starts_with("NOT: y is not known here: the line that makes it"),
            "{out:?}"
        );
        assert!(out[3].starts_with("NOT: z is not known here"), "{out:?}");
        assert!(!out[4].starts_with("NOT"), "{out:?}");
        assert!(out[6].starts_with("NOT: y is not known"), "{out:?}");
        assert!(out[7].contains("time-series operators"), "{out:?}");
        let out = r("use a
scalar s = r(nope)
generate z = x * s
scalar s = 2
generate w = x * s");
        assert!(out[2].starts_with("NOT: s is not known here"), "{out:?}");
        assert!(!out[4].starts_with("NOT"), "{out:?}");
        // a command that hides its own output is not wrapped again
        let out = r("use s\nquietly summarize x");
        assert!(!out[1].contains("capture.output("), "{out:?}");
    }
}
