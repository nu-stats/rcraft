//! Statistics menu, tests and intervals (P4.2): t-tests, a test of proportions,
//! rank tests, variance tests and exact tests. Base R only (the stats package
//! ships with R). Each prints R's own test report in the Results window and
//! changes no data. Where a test needs a variable that must have exactly two
//! groups, R is the one that checks: it refuses a grouping variable with other
//! than two levels, and its message is shown.

use rcraft_rcodegen::dialog::{no_check, Args, Opt, Problem, Spec, TextDefault, TextRule};
use rcraft_rcodegen::dialog::{VarKind, Widget};
use rcraft_rcodegen::r_string;

use crate::data::BASE;

const NUMBERS: &[VarKind] = &[VarKind::Number];
const GROUPS: &[VarKind] = &[VarKind::Factor, VarKind::Text, VarKind::Logical];

const ALTERNATIVES: &[Opt] = &[
    Opt {
        value: "two.sided",
        label: "Different (two-sided)",
    },
    Opt {
        value: "less",
        label: "Smaller (one-sided)",
    },
    Opt {
        value: "greater",
        label: "Larger (one-sided)",
    },
];

const LEVELS: &[Opt] = &[
    Opt {
        value: "0.95",
        label: "95%",
    },
    Opt {
        value: "0.9",
        label: "90%",
    },
    Opt {
        value: "0.99",
        label: "99%",
    },
];

const ALTERNATIVE: Widget = Widget::Choice {
    id: "alternative",
    label: "Alternative",
    options: ALTERNATIVES,
    default: "two.sided",
    hint: "Smaller or larger compares the mean or proportion with the value tested against, \
           the first group (in the order of its levels) with the second, or the first variable \
           with the second.",
};

const CONFIDENCE: Widget = Widget::Choice {
    id: "conf",
    label: "Confidence level",
    options: LEVELS,
    default: "0.95",
    hint: "",
};

const fn outcome(label: &'static str) -> Widget {
    Widget::Variable {
        id: "y",
        label,
        kinds: NUMBERS,
        required: true,
        hint: "",
    }
}

const GROUP: Widget = Widget::Variable {
    id: "g",
    label: "Groups",
    kinds: GROUPS,
    required: true,
    hint: "Needs exactly two groups here; R says so if there are more.",
};

const GROUPS_ANY: Widget = Widget::Variable {
    id: "g",
    label: "Groups",
    kinds: GROUPS,
    required: true,
    hint: "",
};

/// `alternative = "less", conf.level = 0.95`
fn tail(a: &Args) -> String {
    format!(
        "alternative = {}, conf.level = {}",
        r_string(a.choice("alternative")),
        a.choice("conf"),
    )
}

// ---- t-tests ----

pub const ONE_T: Spec = Spec {
    entry: "One-sample t-test",
    menu: "Statistics > Tests and intervals > One-sample t-test",
    about: "Test whether the mean of a number variable differs from a value, with a confidence \
            interval for the mean.",
    widgets: &[
        outcome("Variable"),
        Widget::Text {
            id: "mu",
            label: "Value to test against",
            default: TextDefault::Fixed("0"),
            rule: TextRule::Number,
            hint: "The value the mean is compared with.",
        },
        ALTERNATIVE,
        CONFIDENCE,
    ],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        format!(
            "stats::t.test({}[[{}]], mu = {}, {})",
            a.data(),
            a.var_string("y").unwrap_or_default(),
            a.number("mu"),
            tail(a),
        )
    },
};

const VARIANCES: &[Opt] = &[
    Opt {
        value: "welch",
        label: "Not equal (Welch, the safer default)",
    },
    Opt {
        value: "pooled",
        label: "Equal (pooled)",
    },
];

pub const TWO_T: Spec = Spec {
    entry: "Two-sample t-test",
    menu: "Statistics > Tests and intervals > Two-sample t-test",
    about: "Compare the means of a number variable between two groups.",
    widgets: &[
        outcome("Variable"),
        GROUP,
        Widget::Choice {
            id: "variance",
            label: "Group variances",
            options: VARIANCES,
            default: "welch",
            hint: "",
        },
        ALTERNATIVE,
        CONFIDENCE,
    ],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        format!(
            "stats::t.test({} ~ {}, data = {}, var.equal = {}, {})",
            a.var("y").unwrap_or_default(),
            a.var("g").unwrap_or_default(),
            a.data(),
            if a.choice("variance") == "pooled" {
                "TRUE"
            } else {
                "FALSE"
            },
            tail(a),
        )
    },
};

fn pair_check(a: &Args) -> Vec<Problem> {
    if a.var_text("x") == a.var_text("y") {
        vec![Problem::new("y", "Choose two different variables.")]
    } else {
        Vec::new()
    }
}

const fn pair_widgets(second: &'static str) -> [Widget; 2] {
    [
        Widget::Variable {
            id: "x",
            label: "First variable",
            kinds: NUMBERS,
            required: true,
            hint: "",
        },
        Widget::Variable {
            id: "y",
            label: second,
            kinds: NUMBERS,
            required: true,
            hint: "Each row's two values are paired.",
        },
    ]
}

const PAIR: [Widget; 2] = pair_widgets("Second variable");

pub const PAIRED_T: Spec = Spec {
    entry: "Paired t-test",
    menu: "Statistics > Tests and intervals > Paired t-test",
    about: "Test whether the mean difference between two measurements on the same rows is zero. \
            Rows missing either value are left out.",
    widgets: &[PAIR[0], PAIR[1], ALTERNATIVE, CONFIDENCE],
    needs: &[],
    styles: BASE,
    check: pair_check,
    code: |a, _| {
        format!(
            "stats::t.test({d}[[{x}]], {d}[[{y}]], paired = TRUE, {})",
            tail(a),
            d = a.data(),
            x = a.var_string("x").unwrap_or_default(),
            y = a.var_string("y").unwrap_or_default(),
        )
    },
};

// ---- proportions and exact tests ----

/// The outcome, the value that counts as a success, and a hint.
const SUCCESS: Widget = Widget::Text {
    id: "success",
    label: "Counts as a success",
    default: TextDefault::Empty,
    rule: TextRule::Name,
    hint: "The value of the variable to count, exactly as it appears, for example: yes or 1.",
};

const OUTCOME_ANY: Widget = Widget::Variable {
    id: "y",
    label: "Variable",
    kinds: &[],
    required: true,
    hint: "",
};

const P0: Widget = Widget::Text {
    id: "p0",
    label: "Value to test against",
    default: TextDefault::Fixed("0.5"),
    rule: TextRule::Number,
    hint: "The share the test compares with, between 0 and 1: 0.5 asks whether successes and failures are equally likely.",
};

fn p0_check(a: &Args) -> Vec<Problem> {
    match a.number("p0").parse::<f64>() {
        Ok(p) if (0.0..=1.0).contains(&p) => Vec::new(),
        _ => vec![Problem::new("p0", "Type a proportion from 0 to 1.")],
    }
}

/// `sum(x == "yes", na.rm = TRUE)` and `sum(!is.na(x))` for the chosen outcome.
fn counts(a: &Args) -> (String, String) {
    let col = format!("{}[[{}]]", a.data(), a.var_string("y").unwrap_or_default());
    (
        format!("sum({col} == {}, na.rm = TRUE)", a.name_string("success")),
        format!("sum(!is.na({col}))"),
    )
}

fn proportions_check(a: &Args) -> Vec<Problem> {
    if a.var_text("g").is_empty() {
        return p0_check(a);
    }
    if a.var_text("g") == a.var_text("y") {
        return vec![Problem::new(
            "g",
            "Choose a different variable for the groups.",
        )];
    }
    Vec::new()
}

pub const PROPORTIONS: Spec = Spec {
    entry: "Test of proportions",
    menu: "Statistics > Tests and intervals > Test of proportions",
    about: "Test one proportion against a value, or compare the proportions between groups \
            (R's prop.test, with continuity correction). Missing values are left out.",
    widgets: &[
        OUTCOME_ANY,
        SUCCESS,
        Widget::Variable {
            id: "g",
            label: "Compare groups",
            kinds: GROUPS,
            required: false,
            hint: "Optional. Leave empty to test one proportion against the value below.",
        },
        P0,
        CONFIDENCE,
    ],
    needs: &[],
    styles: BASE,
    check: proportions_check,
    code: |a, _| {
        let conf = a.choice("conf");
        if a.var_text("g").is_empty() {
            let (hits, n) = counts(a);
            return format!(
                "stats::prop.test({hits}, {n}, p = {}, conf.level = {conf})",
                a.number("p0")
            );
        }
        format!(
            "(function(x, g, s) {{\n  keep <- !is.na(x) & !is.na(g)\n  g <- droplevels(as.factor(g[keep]))\n  \
             hits <- tapply(x[keep] == s, g, sum)\n  n <- tapply(x[keep], g, length)\n  \
             stats::prop.test(as.vector(hits), as.vector(n), conf.level = {conf})\n}})\
             ({d}[[{y}]], {d}[[{g}]], {s})",
            d = a.data(),
            y = a.var_string("y").unwrap_or_default(),
            g = a.var_string("g").unwrap_or_default(),
            s = a.name_string("success"),
        )
    },
};

pub const BINOMIAL: Spec = Spec {
    entry: "Exact binomial test",
    menu: "Statistics > Tests and intervals > Exact binomial test",
    about: "Exact test of one proportion against a value, with an exact confidence interval. \
            Missing values are left out.",
    widgets: &[OUTCOME_ANY, SUCCESS, P0, ALTERNATIVE, CONFIDENCE],
    needs: &[],
    styles: BASE,
    check: p0_check,
    code: |a, _| {
        let (hits, n) = counts(a);
        format!(
            "stats::binom.test({hits}, {n}, p = {}, {})",
            a.number("p0"),
            tail(a)
        )
    },
};

pub const FISHER: Spec = Spec {
    entry: "Fisher's exact test",
    menu: "Statistics > Tests and intervals > Fisher's exact test",
    about: "Exact test of whether two categorical variables are independent: valid at any size, \
            and the one to use when counts are small. \
            Missing values are left out.",
    widgets: &[
        Widget::Variable {
            id: "row",
            label: "Rows",
            kinds: &[],
            required: true,
            hint: "",
        },
        Widget::Variable {
            id: "col",
            label: "Columns",
            kinds: &[],
            required: true,
            hint: "",
        },
    ],
    needs: &[],
    styles: BASE,
    check: |a| {
        if a.var_text("row") == a.var_text("col") {
            vec![Problem::new(
                "col",
                "Choose a different variable for the columns.",
            )]
        } else {
            Vec::new()
        }
    },
    code: |a, _| {
        // a big table is too much to count exactly (R's "FEXACT error"):
        // then the p-value is simulated, and the output says so
        format!(
            "local({{\n  tab <- table({d}[[{r}]], {d}[[{c}]])\n  \
             tryCatch(stats::fisher.test(tab), error = function(e) {{\n    \
             if (!grepl(\"FEXACT\", conditionMessage(e))) stop(e)\n    \
             message(\"The table is too big (\", nrow(tab), \" by \", ncol(tab), \
             \") to count every possible table, so the p-value is simulated from 10,000 \
             random tables with the same totals.\")\n    \
             stats::fisher.test(tab, simulate.p.value = TRUE, B = 10000)\n  }})\n}})",
            d = a.data(),
            r = a.var_string("row").unwrap_or_default(),
            c = a.var_string("col").unwrap_or_default(),
        )
    },
};

// ---- rank tests ----

pub const MANN_WHITNEY: Spec = Spec {
    entry: "Mann-Whitney test",
    menu: "Statistics > Tests and intervals > Mann-Whitney test",
    about: "Compare a number variable between two groups by ranks, without assuming it is \
            normal (the Wilcoxon rank-sum test).",
    widgets: &[outcome("Variable"), GROUP, ALTERNATIVE],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        format!(
            "stats::wilcox.test({} ~ {}, data = {}, alternative = {})",
            a.var("y").unwrap_or_default(),
            a.var("g").unwrap_or_default(),
            a.data(),
            r_string(a.choice("alternative")),
        )
    },
};

pub const SIGNED_RANK: Spec = Spec {
    entry: "Wilcoxon signed-rank test",
    menu: "Statistics > Tests and intervals > Wilcoxon signed-rank test",
    about: "Test whether paired measurements differ, by ranks (the paired non-parametric test). \
            Rows missing either value are left out.",
    widgets: &[PAIR[0], PAIR[1], ALTERNATIVE],
    needs: &[],
    styles: BASE,
    check: pair_check,
    code: |a, _| {
        format!(
            "stats::wilcox.test({d}[[{x}]], {d}[[{y}]], paired = TRUE, alternative = {})",
            r_string(a.choice("alternative")),
            d = a.data(),
            x = a.var_string("x").unwrap_or_default(),
            y = a.var_string("y").unwrap_or_default(),
        )
    },
};

pub const KRUSKAL: Spec = Spec {
    entry: "Kruskal-Wallis test",
    menu: "Statistics > Tests and intervals > Kruskal-Wallis test",
    about: "Compare a number variable between two or more groups by ranks.",
    widgets: &[outcome("Variable"), GROUPS_ANY],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        format!(
            "stats::kruskal.test({} ~ {}, data = {})",
            a.var("y").unwrap_or_default(),
            a.var("g").unwrap_or_default(),
            a.data(),
        )
    },
};

// ---- variance tests ----

const VARIANCE_TESTS: &[Opt] = &[
    Opt {
        value: "levene",
        label: "Brown-Forsythe (Levene, centered on the median)",
    },
    Opt {
        value: "bartlett",
        label: "Bartlett (assumes normal data)",
    },
    Opt {
        value: "f",
        label: "F test (exactly two groups, assumes normal data)",
    },
];

pub const VARIANCE: Spec = Spec {
    entry: "Variance test",
    menu: "Statistics > Tests and intervals > Variance test",
    about: "Test whether a number variable has the same spread in every group.",
    widgets: &[
        outcome("Variable"),
        GROUPS_ANY,
        Widget::Choice {
            id: "test",
            label: "Test",
            options: VARIANCE_TESTS,
            default: "levene",
            hint: "Brown-Forsythe holds up best when the data are not normal.",
        },
    ],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        let (y, g, d) = (
            a.var("y").unwrap_or_default(),
            a.var("g").unwrap_or_default(),
            a.data(),
        );
        match a.choice("test") {
            "bartlett" => format!("stats::bartlett.test({y} ~ {g}, data = {d})"),
            "f" => format!("stats::var.test({y} ~ {g}, data = {d})"),
            _ => format!(
                "(function(y, g) {{\n  g <- factor(g)\n  \
                 cat(\"Brown-Forsythe test of equal variances (Levene's test centered on the median)\\n\")\n  \
                 spread <- abs(y - stats::ave(y, g, FUN = function(v) stats::median(v, na.rm = TRUE)))\n  \
                 stats::anova(stats::lm(spread ~ g))\n}})({d}[[{ys}]], {d}[[{gs}]])",
                ys = a.var_string("y").unwrap_or_default(),
                gs = a.var_string("g").unwrap_or_default(),
            ),
        }
    },
};

const RATINGS: &[VarKind] = &[
    VarKind::Factor,
    VarKind::Text,
    VarKind::Logical,
    VarKind::Number,
];

const KAPPA_WEIGHTS: &[Opt] = &[
    Opt {
        value: "none",
        label: "None: only exact agreement counts",
    },
    Opt {
        value: "linear",
        label: "Linear: near misses count partly",
    },
    Opt {
        value: "quadratic",
        label: "Quadratic: near misses count mostly",
    },
];

/// Cohen's kappa in base R. The rows with both ratings present are used; the
/// categories are those of the factors (in their order) or the sorted values;
/// a category neither rater used is left out. The unweighted standard error is
/// Fleiss, Cohen and Everitt's (1969) large-sample one, the test of kappa = 0
/// uses the standard error under that hypothesis; a weighted kappa has neither.
const KAPPA_R: &str = r#"(function(a, b, na, nb, level, weights) {
  ok <- stats::complete.cases(a, b)
  a <- a[ok]
  b <- b[ok]
  order_of <- function(x) if (is.factor(x)) levels(x) else as.character(sort(unique(x)))
  lv <- unique(c(order_of(a), order_of(b)))
  t <- table(factor(as.character(a), levels = lv), factor(as.character(b), levels = lv), dnn = c(na, nb))
  used <- rowSums(t) + colSums(t) > 0
  t <- t[used, used, drop = FALSE]
  n <- sum(t)
  k <- nrow(t)
  if (n == 0 || k < 2) stop("There is nothing to compare: fewer than two different values are used.")
  p <- t / n
  pr <- rowSums(p)
  pc <- colSums(p)
  gap <- outer(seq_len(k), seq_len(k), "-")
  w <- switch(weights, none = diag(k), linear = 1 - abs(gap) / (k - 1), quadratic = 1 - (gap / (k - 1))^2)
  po <- sum(w * p)
  pe <- sum(w * outer(pr, pc))
  if (pe == 1) stop("Kappa is not defined: every rating falls in one category.")
  kappa <- (po - pe) / (1 - pe)
  num <- function(x) formatC(x, digits = 4, format = "f")
  line <- function(what, value) cat(sprintf("%-30s %s\n", what, value))
  cat("Agreement of ", na, " and ", nb, ": ", n, " rows with both present\n\n", sep = "")
  print(stats::addmargins(t))
  cat("\n")
  line("Observed agreement", num(po))
  line("Agreement expected by chance", num(pe))
  if (weights == "none") {
    var_k <- (sum(diag(p) * (1 - (pr + pc) * (1 - kappa))^2) +
      (1 - kappa)^2 * sum((p * outer(pc, pr, "+")^2)[row(p) != col(p)]) -
      (kappa - pe * (1 - kappa))^2) / (n * (1 - pe)^2)
    se <- sqrt(var_k)
    se0 <- sqrt((pe + pe^2 - sum(pr * pc * (pr + pc))) / (n * (1 - pe)^2))
    crit <- stats::qnorm(1 - (1 - level) / 2)
    line("Kappa", num(kappa))
    line("Standard error", num(se))
    line(paste0(format(100 * level), "% confidence interval"),
         paste0(num(kappa - crit * se), " to ", num(kappa + crit * se)))
    z <- kappa / se0
    line("z (kappa = 0)", num(z))
    line("p-value", format.pval(2 * stats::pnorm(-abs(z)), digits = 3))
  } else {
    line(paste0("Kappa (", weights, " weights)"), num(kappa))
    cat("(The standard error, interval and test are given for unweighted kappa only.)\n")
  }
  invisible(kappa)
})"#;

pub const KAPPA: Spec = Spec {
    entry: "Agreement (kappa)",
    menu: "Statistics > Tests and intervals > Agreement (kappa)",
    about: "How well two raters, or two ways of measuring, agree on the same rows: Cohen's \
            kappa, which corrects the share of rows they agree on for the agreement that \
            chance alone would give.",
    widgets: &[
        Widget::Variable {
            id: "a",
            label: "First rating",
            kinds: RATINGS,
            required: true,
            hint: "A variable of categories: the first rater.",
        },
        Widget::Variable {
            id: "b",
            label: "Second rating",
            kinds: RATINGS,
            required: true,
            hint: "The second rater, using the same categories. Rows missing either rating \
                   are left out.",
        },
        Widget::Choice {
            id: "weights",
            label: "Weights",
            options: KAPPA_WEIGHTS,
            default: "none",
            hint: "For ordered categories, a near miss can count for part of an agreement. \
                   The order is the factor's own, or the sorted values.",
        },
        CONFIDENCE,
    ],
    needs: &[],
    styles: BASE,
    check: |a| {
        if a.var_text("a") == a.var_text("b") {
            vec![Problem::new("b", "Choose two different variables.")]
        } else {
            Vec::new()
        }
    },
    code: |a, _| {
        let d = a.data();
        let (va, vb) = (
            a.var_string("a").unwrap_or_default(),
            a.var_string("b").unwrap_or_default(),
        );
        format!(
            "{KAPPA_R}({d}[[{va}]], {d}[[{vb}]], {va}, {vb}, {conf}, {weights})",
            conf = a.choice("conf"),
            weights = r_string(a.choice("weights")),
        )
    },
};

/// Fleiss' kappa in base R, for the same number of ratings of every row by
/// several raters (the columns). Rows missing any rating are left out. The
/// test of kappa = 0 uses Fleiss' (1971) standard error under that hypothesis;
/// the per-category kappas are his too.
const FLEISS_R: &str = r#"(function(r) {
  r <- r[stats::complete.cases(r), , drop = FALSE]
  N <- nrow(r)
  m <- ncol(r)
  if (N < 2) stop("At least two rows with every rating present are needed.")
  order_of <- function(x) if (is.factor(x)) levels(x) else as.character(sort(unique(x)))
  lv <- unique(unlist(lapply(r, order_of)))
  ch <- as.matrix(as.data.frame(lapply(r, as.character), stringsAsFactors = FALSE))
  counts <- vapply(lv, function(l) rowSums(ch == l), numeric(N))
  counts <- matrix(counts, nrow = N, dimnames = list(NULL, lv))
  counts <- counts[, colSums(counts) > 0, drop = FALSE]
  k <- ncol(counts)
  if (k < 2) stop("Kappa is not defined: every rating falls in one category.")
  pj <- colSums(counts) / (N * m)
  Pbar <- mean((rowSums(counts^2) - m) / (m * (m - 1)))
  Pe <- sum(pj^2)
  kappa <- (Pbar - Pe) / (1 - Pe)
  qj <- 1 - pj
  kj <- 1 - colSums(counts * (m - counts)) / (N * m * (m - 1) * pj * qj)
  var0 <- 2 / (N * m * (m - 1)) * (sum(pj * qj)^2 - sum(pj * qj * (qj - pj))) / sum(pj * qj)^2
  z <- kappa / sqrt(var0)
  num <- function(x) formatC(x, digits = 4, format = "f")
  line <- function(what, value) cat(sprintf("%-30s %s\n", what, value))
  cat("Agreement of ", m, " raters on ", N, " rows with every rating present\n\n", sep = "")
  print(data.frame(Category = colnames(counts), Ratings = colSums(counts), Share = round(pj, 4),
                   Kappa = round(kj, 4), row.names = NULL))
  cat("\n")
  line("Observed agreement", num(Pbar))
  line("Agreement expected by chance", num(Pe))
  line("Fleiss' kappa", num(kappa))
  line("z (kappa = 0)", num(z))
  line("p-value", format.pval(2 * stats::pnorm(-abs(z)), digits = 3))
  invisible(kappa)
})"#;

pub const FLEISS: Spec = Spec {
    entry: "Agreement of several raters (Fleiss' kappa)",
    menu: "Statistics > Tests and intervals > Agreement of several raters",
    about: "How well two or more raters agree on the same rows: Fleiss' kappa, with the \
            kappa of each category. One column for each rater; every rater uses the same \
            categories.",
    widgets: &[Widget::Variables {
        id: "raters",
        label: "Raters",
        kinds: RATINGS,
        min: 2,
        hint: "One variable per rater, all of categories. Rows missing any rating are left \
               out.",
    }],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        let cols: Vec<String> = a.vars("raters").iter().map(|v| r_string(v)).collect();
        format!(
            "{FLEISS_R}({d}[c({cols})])",
            d = a.data(),
            cols = cols.join(", ")
        )
    },
};

/// The six intraclass correlations of Shrout and Fleiss (1979) in base R, from
/// the two-way analysis of variance of subjects (rows) by raters (columns):
/// mean squares for subjects (BMS), raters (JMS), residual (EMS) and within
/// subjects (WMS). Intervals are the F-based ones of Shrout and Fleiss and
/// McGraw and Wong (1996), the same as the `psych` package gives.
const ICC_R: &str = r#"(function(r, level) {
  r <- as.matrix(r[stats::complete.cases(r), , drop = FALSE])
  n <- nrow(r)
  k <- ncol(r)
  if (n < 3) stop("At least three rows with every rating present are needed.")
  grand <- mean(r)
  ss_total <- sum((r - grand)^2)
  ss_rows <- k * sum((rowMeans(r) - grand)^2)
  ss_cols <- n * sum((colMeans(r) - grand)^2)
  ss_err <- ss_total - ss_rows - ss_cols
  bms <- ss_rows / (n - 1)
  jms <- ss_cols / (k - 1)
  ems <- ss_err / ((n - 1) * (k - 1))
  wms <- (ss_cols + ss_err) / (n * (k - 1))
  a <- 1 - level
  fq <- function(p, d1, d2) stats::qf(p, d1, d2)
  # one-way random effects
  f1 <- bms / wms
  d2_1 <- n * (k - 1)
  f1l <- f1 / fq(1 - a / 2, n - 1, d2_1)
  f1u <- f1 * fq(1 - a / 2, d2_1, n - 1)
  # two-way, consistency (ICC3) and absolute agreement (ICC2)
  f3 <- bms / ems
  d2_3 <- (n - 1) * (k - 1)
  f3l <- f3 / fq(1 - a / 2, n - 1, d2_3)
  f3u <- f3 * fq(1 - a / 2, d2_3, n - 1)
  icc1 <- (bms - wms) / (bms + (k - 1) * wms)
  icc2 <- (bms - ems) / (bms + (k - 1) * ems + k * (jms - ems) / n)
  icc3 <- (bms - ems) / (bms + (k - 1) * ems)
  fj <- jms / ems
  vn <- (k - 1) * (n - 1) * (k * icc2 * fj + n * (1 + (k - 1) * icc2) - k * icc2)^2
  vd <- (n - 1) * k^2 * icc2^2 * fj^2 + (n * (1 + (k - 1) * icc2) - k * icc2)^2
  v <- vn / vd
  f2u <- fq(1 - a / 2, n - 1, v)
  f2l <- fq(1 - a / 2, v, n - 1)
  low2 <- n * (bms - f2u * ems) / (f2u * (k * jms + (k * n - k - n) * ems) + n * bms)
  up2 <- n * (f2l * bms - ems) / (k * jms + (k * n - k - n) * ems + n * f2l * bms)
  avg <- function(x) k * x / (1 + (k - 1) * x)
  tab <- data.frame(
    Type = c("ICC(1,1)", "ICC(2,1)", "ICC(3,1)", "ICC(1,k)", "ICC(2,k)", "ICC(3,k)"),
    ICC = c(icc1, icc2, icc3, 1 - 1 / f1, avg(icc2), 1 - 1 / f3),
    F = c(f1, f3, f3, f1, f3, f3),
    df1 = n - 1,
    df2 = c(d2_1, d2_3, d2_3, d2_1, d2_3, d2_3),
    p = NA_real_,
    lower = c((f1l - 1) / (f1l + k - 1), low2, (f3l - 1) / (f3l + k - 1), 1 - 1 / f1l, avg(low2), 1 - 1 / f3l),
    upper = c((f1u - 1) / (f1u + k - 1), up2, (f3u - 1) / (f3u + k - 1), 1 - 1 / f1u, avg(up2), 1 - 1 / f3u))
  tab$p <- stats::pf(tab$F, tab$df1, tab$df2, lower.tail = FALSE)
  names(tab)[7:8] <- paste0(c("lower ", "upper "), format(100 * level), "%")
  cat("Intraclass correlation of ", k, " raters on ", n, " rows with every rating present\n\n", sep = "")
  cat("Mean squares: subjects ", format(bms, digits = 4), ", raters ", format(jms, digits = 4),
      ", residual ", format(ems, digits = 4), ", within subjects ", format(wms, digits = 4), "\n\n", sep = "")
  print(tab, digits = 3, row.names = FALSE)
  cat("
ICC(1,.): each subject rated by a different set of raters (one-way random effects)
",
      "ICC(2,.): the same raters for every subject, chosen at random: absolute agreement
",
      "ICC(3,.): the same raters for every subject, the only ones of interest: consistency
",
      "ICC(.,1): the reliability of a single rater; ICC(.,k): of the mean of the k raters
", sep = "")
  invisible(tab)
})"#;

pub const ICC: Spec = Spec {
    entry: "Reliability (intraclass correlation)",
    menu: "Statistics > Tests and intervals > Reliability (intraclass correlation)",
    about: "How consistent number ratings of the same rows are across raters, or across \
            repeated measurements: the six intraclass correlations of Shrout and Fleiss, \
            with F tests and confidence intervals. One column for each rater.",
    widgets: &[
        Widget::Variables {
            id: "raters",
            label: "Raters",
            kinds: NUMBERS,
            min: 2,
            hint: "One number variable per rater or measurement. Rows missing any rating are \
                   left out.",
        },
        CONFIDENCE,
    ],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        let cols: Vec<String> = a.vars("raters").iter().map(|v| r_string(v)).collect();
        format!(
            "{ICC_R}({d}[c({cols})], {conf})",
            d = a.data(),
            cols = cols.join(", "),
            conf = a.choice("conf"),
        )
    },
};

/// The dialogs of this module, in menu order.
pub const SPECS: &[&Spec] = &[
    &ONE_T,
    &TWO_T,
    &PAIRED_T,
    &PROPORTIONS,
    &BINOMIAL,
    &FISHER,
    &MANN_WHITNEY,
    &SIGNED_RANK,
    &KRUSKAL,
    &VARIANCE,
    &KAPPA,
    &FLEISS,
    &ICC,
];

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rcodegen::dialog::{ColumnInfo, Context, Style, Values};

    fn ctx() -> Context {
        let col = |name: &str, kind| ColumnInfo {
            name: name.into(),
            kind,
        };
        Context {
            dataset: "my data".into(),
            frames: Vec::new(),
            columns: vec![
                col("blood pressure", VarKind::Number),
                col("after", VarKind::Number),
                col("arm", VarKind::Factor),
                col("smoker", VarKind::Text),
                col("born", VarKind::Date),
            ],
        }
    }

    fn make(spec: &Spec, set: &[(&str, &str)]) -> Result<String, Vec<Problem>> {
        let c = ctx();
        let mut v: Values = spec.defaults(&c);
        for (id, text) in set {
            v.set_text(id, *text);
        }
        spec.generate(&c, &v, Style::Base)
    }

    fn code(spec: &Spec, set: &[(&str, &str)]) -> String {
        match make(spec, set) {
            Ok(code) => code,
            Err(p) => format!("problems: {p:?}"),
        }
    }

    fn message(spec: &Spec, set: &[(&str, &str)]) -> String {
        match make(spec, set) {
            Ok(code) => format!("no problem: {code}"),
            Err(p) => p
                .iter()
                .map(|p| p.message.clone())
                .collect::<Vec<_>>()
                .join(" "),
        }
    }

    #[test]
    fn t_tests_write_the_chosen_options() {
        assert_eq!(
            code(&ONE_T, &[("y", "blood pressure"), ("mu", " 120 ")]),
            "stats::t.test(`my data`[[\"blood pressure\"]], mu = 120, \
             alternative = \"two.sided\", conf.level = 0.95)"
        );
        assert_eq!(
            code(
                &TWO_T,
                &[
                    ("y", "blood pressure"),
                    ("g", "arm"),
                    ("variance", "pooled"),
                    ("alternative", "less"),
                    ("conf", "0.99")
                ]
            ),
            "stats::t.test(`blood pressure` ~ arm, data = `my data`, var.equal = TRUE, \
             alternative = \"less\", conf.level = 0.99)"
        );
        assert_eq!(
            code(&PAIRED_T, &[("x", "blood pressure"), ("y", "after")]),
            "stats::t.test(`my data`[[\"blood pressure\"]], `my data`[[\"after\"]], paired = TRUE, \
             alternative = \"two.sided\", conf.level = 0.95)"
        );
    }

    #[test]
    fn numbers_and_pairs_are_checked() {
        assert!(message(&ONE_T, &[("y", "after"), ("mu", "")]).contains("Type"));
        assert!(message(&ONE_T, &[("y", "after"), ("mu", "inf")]).contains("not a number"));
        assert!(message(&ONE_T, &[("y", "after"), ("mu", "abc")]).contains("not a number"));
        assert!(message(&ONE_T, &[("y", "after"), ("mu", "1e2")]).starts_with("no problem"));
        assert!(message(&ONE_T, &[("y", "arm")]).contains("needs number"));
        assert!(message(&PAIRED_T, &[("x", "after"), ("y", "after")]).contains("two different"));
        assert!(message(&TWO_T, &[("y", "after"), ("g", "born")]).contains("needs"));
        assert!(message(&TWO_T, &[("y", "after"), ("g", "after")]).contains("needs"));
        assert!(message(
            &TWO_T,
            &[("y", "after"), ("g", "arm"), ("alternative", "x")]
        )
        .contains("Pick one"));
    }

    #[test]
    fn proportions_count_a_success_value_with_or_without_groups() {
        let one = code(
            &PROPORTIONS,
            &[("y", "smoker"), ("success", "yes"), ("p0", "0.3")],
        );
        assert_eq!(
            one,
            "stats::prop.test(sum(`my data`[[\"smoker\"]] == \"yes\", na.rm = TRUE), \
             sum(!is.na(`my data`[[\"smoker\"]])), p = 0.3, conf.level = 0.95)"
        );
        let grouped = code(
            &PROPORTIONS,
            &[("y", "smoker"), ("success", "yes"), ("g", "arm")],
        );
        assert!(
            grouped.contains("tapply(x[keep] == s, g, sum)"),
            "{grouped}"
        );
        assert!(
            grouped.ends_with("(`my data`[[\"smoker\"]], `my data`[[\"arm\"]], \"yes\")"),
            "{grouped}"
        );
        assert!(
            !grouped.contains("p ="),
            "p0 is for the one-sample test only"
        );
        // p0 is checked only when it is used
        assert!(message(
            &PROPORTIONS,
            &[("y", "smoker"), ("success", "yes"), ("p0", "1.5")]
        )
        .contains("from 0 to 1"));
        assert!(message(
            &PROPORTIONS,
            &[
                ("y", "smoker"),
                ("success", "yes"),
                ("g", "arm"),
                ("p0", "1.5")
            ]
        )
        .starts_with("no problem"));
        assert!(message(&PROPORTIONS, &[("y", "smoker"), ("success", "")]).contains("success"));
        assert!(message(
            &PROPORTIONS,
            &[("y", "smoker"), ("success", "yes"), ("g", "smoker")]
        )
        .contains("different"));
        assert!(message(
            &BINOMIAL,
            &[("y", "smoker"), ("success", "yes"), ("p0", "-1")]
        )
        .contains("from 0 to 1"));
    }

    #[test]
    fn rank_variance_and_exact_tests_write_their_calls() {
        assert_eq!(
            code(&MANN_WHITNEY, &[("y", "after"), ("g", "arm")]),
            "stats::wilcox.test(after ~ arm, data = `my data`, alternative = \"two.sided\")"
        );
        assert_eq!(
            code(&KRUSKAL, &[("y", "after"), ("g", "smoker")]),
            "stats::kruskal.test(after ~ smoker, data = `my data`)"
        );
        assert!(
            code(&SIGNED_RANK, &[("x", "after"), ("y", "blood pressure")])
                .contains("paired = TRUE")
        );
        assert!(
            code(&VARIANCE, &[("y", "after"), ("g", "arm"), ("test", "f")])
                .starts_with("stats::var.test(after ~ arm")
        );
        assert!(
            code(&VARIANCE, &[("y", "after"), ("g", "arm")]).contains("Brown-Forsythe"),
            "the default is Brown-Forsythe"
        );
        let fisher = code(&FISHER, &[("row", "smoker"), ("col", "arm")]);
        assert!(fisher.contains("tab <- table(`my data`[[\"smoker\"]], `my data`[[\"arm\"]])"));
        assert!(fisher.contains("tryCatch(stats::fisher.test(tab)"));
        assert!(fisher.contains("simulate.p.value = TRUE"));
        assert!(message(&FISHER, &[("row", "arm"), ("col", "arm")]).contains("different"));
    }

    #[test]
    fn every_dialog_is_a_catalog_entry_and_in_the_statistics_menu() {
        for spec in SPECS {
            assert!(
                crate::ENTRIES
                    .iter()
                    .any(|e| e.name == spec.entry && e.area == crate::Area::Statistics),
                "{} has no Statistics catalog entry",
                spec.entry
            );
            assert!(spec.menu.starts_with("Statistics > Tests and intervals > "));
            assert!(
                crate::stats::SPECS.iter().any(|s| s.menu == spec.menu),
                "{} is not in the menu",
                spec.entry
            );
        }
    }
}
