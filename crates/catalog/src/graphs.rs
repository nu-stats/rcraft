//! Graphs menu (P5.3): the common plots, in base R graphics (no package needed).
//! Each draws on the live graphics device, so the Graph tab shows it and a later
//! command can add to it. None changes the data. A title is optional: left empty,
//! the plot gets a plain one naming its variables.

use rcraft_rcodegen::dialog::{
    expression_problem, no_check, Args, Opt, Problem, Spec, TextDefault, TextRule,
};
use rcraft_rcodegen::dialog::{VarKind, Widget};
use rcraft_rcodegen::r_string;

use crate::data::BASE;

const NUMBERS: &[VarKind] = &[VarKind::Number];
const GROUPS: &[VarKind] = &[VarKind::Factor, VarKind::Text, VarKind::Logical];
const CATEGORIES: &[VarKind] = &[
    VarKind::Factor,
    VarKind::Text,
    VarKind::Logical,
    VarKind::Number,
];
const BLUE: &str = "#8fb4e6";

const TITLE: Widget = Widget::Text {
    id: "title",
    label: "Title",
    default: TextDefault::Empty,
    rule: TextRule::Any,
    hint: "Optional. If left empty, the title names the variables.",
};

const fn number_var(label: &'static str, required: bool, hint: &'static str) -> Widget {
    Widget::Variable {
        id: "x",
        label,
        kinds: NUMBERS,
        required,
        hint,
    }
}

const GROUP: Widget = Widget::Variable {
    id: "g",
    label: "Colour or split by",
    kinds: GROUPS,
    required: false,
    hint: "Optional: one group per colour.",
};

/// The title in R, or `fallback` when none was typed.
fn title(a: &Args, fallback: &str) -> String {
    let typed = a.values.text("title").trim();
    r_string(if typed.is_empty() { fallback } else { typed })
}

/// `data[["name"]]` for a chosen column.
fn col(a: &Args, id: &str) -> String {
    format!("{}[[{}]]", a.data(), a.var_string(id).unwrap_or_default())
}

// ---- Histogram ----

const BREAKS: &[Opt] = &[
    Opt {
        value: "Sturges",
        label: "R's default (Sturges)",
    },
    Opt {
        value: "Scott",
        label: "Scott",
    },
    Opt {
        value: "FD",
        label: "Freedman-Diaconis",
    },
];

fn histogram_check(a: &Args) -> Vec<Problem> {
    let bins = a.values.text("bins").trim();
    if bins.is_empty() || bins.parse::<u32>().is_ok_and(|n| (1..=1000).contains(&n)) {
        Vec::new()
    } else {
        vec![Problem::new(
            "bins",
            "Type a whole number of bars from 1 to 1000, or leave it empty.",
        )]
    }
}

pub const HISTOGRAM: Spec = Spec {
    entry: "Histogram",
    menu: "Graphs > One variable > Histogram",
    about: "Bars showing how many rows fall in each range of a number variable.",
    widgets: &[
        number_var("Variable", true, ""),
        Widget::Choice {
            id: "breaks",
            label: "How to choose the bars",
            options: BREAKS,
            default: "Sturges",
            hint: "",
        },
        Widget::Text {
            id: "bins",
            label: "Number of bars",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "Optional. Used instead of the choice above; R may adjust it to round limits.",
        },
        Widget::Check {
            id: "density",
            label: "Draw the density curve over the bars",
            default: false,
            hint: "The bars then show density, not counts.",
        },
        TITLE,
    ],
    needs: &[],
    styles: BASE,
    check: histogram_check,
    code: |a, _| {
        let name = a.var_text("x");
        let breaks = a.values.text("bins").trim();
        let breaks = if breaks.is_empty() {
            r_string(a.choice("breaks"))
        } else {
            breaks.to_string()
        };
        let x = col(a, "x");
        let density = a.flag("density");
        let mut code = format!(
            "graphics::hist({x}, breaks = {breaks}{}, main = {}, xlab = {}, col = \"{BLUE}\", border = \"white\")",
            if density { ", freq = FALSE" } else { "" },
            title(a, &format!("Histogram of {name}")),
            r_string(name),
        );
        if density {
            code.push_str(&format!(
                "\ngraphics::lines(stats::density({x}, na.rm = TRUE), lwd = 2)"
            ));
        }
        code
    },
};

// ---- Density ----

pub const DENSITY: Spec = Spec {
    entry: "Density plot",
    menu: "Graphs > One variable > Density plot",
    about: "A smooth curve of how the values of a number variable are spread, one curve per \
            group if you choose one.",
    widgets: &[number_var("Variable", true, ""), GROUP, TITLE],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        let name = a.var_text("x");
        let (x, ttl) = (col(a, "x"), title(a, &format!("Density of {name}")));
        let Some(g) = a.var_string("g") else {
            return format!(
                "(function(d) {{\n  plot(d, main = {ttl}, xlab = {})\n  \
                 graphics::polygon(d, col = \"{BLUE}\", border = \"#2465b8\")\n}})\
                 (stats::density({x}, na.rm = TRUE))",
                r_string(name)
            );
        };
        format!(
            "(function(x, g) {{\n  g <- factor(g)\n  \
             cols <- grDevices::hcl.colors(nlevels(g), \"Dark 3\")\n  \
             dens <- lapply(levels(g), function(l) stats::density(x[!is.na(g) & g == l], na.rm = TRUE))\n  \
             plot(range(sapply(dens, function(d) range(d$x))), range(sapply(dens, function(d) range(d$y))), \
             type = \"n\", main = {ttl}, xlab = {}, ylab = \"Density\")\n  \
             for (i in seq_along(dens)) graphics::lines(dens[[i]], col = cols[i], lwd = 2)\n  \
             graphics::legend(\"topright\", legend = levels(g), col = cols, lwd = 2, bty = \"n\")\n}})\
             ({x}, {}[[{g}]])",
            r_string(name),
            a.data(),
        )
    },
};

// ---- Box plot ----

pub const BOX_PLOT: Spec = Spec {
    entry: "Box plot",
    menu: "Graphs > One variable > Box plot",
    about: "The median, quartiles and outliers of a number variable, with one box per group if \
            you choose one.",
    widgets: &[number_var("Variable", true, ""), GROUP, TITLE],
    needs: &[],
    styles: BASE,
    check: |a| {
        if !a.var_text("g").is_empty() && a.var_text("g") == a.var_text("x") {
            vec![Problem::new(
                "g",
                "Choose a different variable for the groups.",
            )]
        } else {
            Vec::new()
        }
    },
    code: |a, _| {
        let name = a.var_text("x");
        let ttl = title(a, &format!("Box plot of {name}"));
        match a.var("g") {
            Some(g) => format!(
                "graphics::boxplot({} ~ {g}, data = {}, main = {ttl}, xlab = {}, ylab = {}, col = \"{BLUE}\")",
                a.var("x").unwrap_or_default(),
                a.data(),
                r_string(a.var_text("g")),
                r_string(name),
            ),
            None => format!(
                "graphics::boxplot({}, main = {ttl}, ylab = {}, col = \"{BLUE}\")",
                col(a, "x"),
                r_string(name),
            ),
        }
    },
};

// ---- Bar chart ----

pub const BAR_CHART: Spec = Spec {
    entry: "Bar chart",
    menu: "Graphs > One variable > Bar chart",
    about: "A bar for each value of a categorical variable: how many rows have it, or what \
            percent of the rows. Missing values are left out.",
    widgets: &[
        Widget::Variable {
            id: "x",
            label: "Variable",
            kinds: CATEGORIES,
            required: true,
            hint: "A number variable is treated as categories, one bar per distinct value.",
        },
        Widget::Check {
            id: "percent",
            label: "Show percentages instead of counts",
            default: false,
            hint: "",
        },
        TITLE,
    ],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        let name = a.var_text("x");
        let t = format!("table({})", col(a, "x"));
        let (height, ylab) = if a.flag("percent") {
            (format!("100 * prop.table({t})"), "Percent")
        } else {
            (t, "Count")
        };
        format!(
            "graphics::barplot({height}, main = {}, xlab = {}, ylab = \"{ylab}\", col = \"{BLUE}\", border = \"white\")",
            title(a, &format!("Bar chart of {name}")),
            r_string(name),
        )
    },
};

// ---- Normal Q-Q plot ----

pub const QQ_PLOT: Spec = Spec {
    entry: "Normal Q-Q plot",
    menu: "Graphs > One variable > Normal Q-Q plot",
    about: "Compare a number variable with a normal distribution: points near the line mean the \
            values look normal. The Shapiro-Wilk test is under Statistics.",
    widgets: &[number_var("Variable", true, ""), TITLE],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        let name = a.var_text("x");
        let x = col(a, "x");
        format!(
            "stats::qqnorm({x}, main = {}, pch = 19, col = \"#2465b8\")\nstats::qqline({x}, lwd = 2)",
            title(a, &format!("Normal Q-Q plot of {name}")),
        )
    },
};

// ---- Scatter plot ----

pub const SCATTER: Spec = Spec {
    entry: "Scatter plot",
    menu: "Graphs > Two variables > Scatter plot",
    about: "One point per row, a number variable against another, with a straight-line fit or \
            a smooth curve if you want them. Rows missing either value are left out.",
    widgets: &[
        Widget::Variable {
            id: "x",
            label: "Horizontal axis",
            kinds: NUMBERS,
            required: true,
            hint: "",
        },
        Widget::Variable {
            id: "y",
            label: "Vertical axis",
            kinds: NUMBERS,
            required: true,
            hint: "",
        },
        GROUP,
        Widget::Check {
            id: "fit",
            label: "Add the straight-line (least squares) fit",
            default: false,
            hint: "",
        },
        Widget::Check {
            id: "smooth",
            label: "Add a smooth curve (lowess)",
            default: false,
            hint: "A curve that follows the points without assuming a straight line, drawn dashed.",
        },
        TITLE,
    ],
    needs: &[],
    styles: BASE,
    check: |a| {
        if a.var_text("x") == a.var_text("y") {
            vec![Problem::new(
                "y",
                "Choose a different variable for the vertical axis.",
            )]
        } else {
            Vec::new()
        }
    },
    code: |a, _| {
        let (xn, yn) = (a.var_text("x"), a.var_text("y"));
        let group = a
            .var_string("g")
            .map_or_else(|| "NULL".to_string(), |g| format!("{}[[{g}]]", a.data()));
        let mut body = format!(
            "  ok <- stats::complete.cases(x, y)\n  \
             cols <- if (is.null(g)) \"#2465b8\" else grDevices::hcl.colors(nlevels(factor(g)), \"Dark 3\")[factor(g)]\n  \
             plot(x, y, xlab = {}, ylab = {}, main = {}, pch = 19, col = cols)\n",
            r_string(xn),
            r_string(yn),
            title(a, &format!("{yn} against {xn}")),
        );
        if a.flag("fit") {
            body.push_str("  graphics::abline(stats::lm(y ~ x), lwd = 2)\n");
        }
        if a.flag("smooth") {
            body.push_str("  graphics::lines(stats::lowess(x[ok], y[ok]), lwd = 2, lty = 2)\n");
        }
        body.push_str(
            "  if (!is.null(g)) graphics::legend(\"topright\", legend = levels(factor(g)), \
             col = grDevices::hcl.colors(nlevels(factor(g)), \"Dark 3\"), pch = 19, bty = \"n\")\n",
        );
        format!(
            "(function(x, y, g) {{\n{body}}})({}, {}, {group})",
            col(a, "x"),
            col(a, "y"),
        )
    },
};

// ---- Line plot ----

pub const LINE_PLOT: Spec = Spec {
    entry: "Line plot",
    menu: "Graphs > Two variables > Line plot",
    about: "A number variable joined by a line, in the order of the horizontal variable (a \
            time, say). Rows missing either value are left out.",
    widgets: &[
        Widget::Variable {
            id: "x",
            label: "Horizontal axis",
            kinds: &[VarKind::Number, VarKind::Date],
            required: true,
            hint: "Usually time or an order.",
        },
        Widget::Variable {
            id: "y",
            label: "Vertical axis",
            kinds: NUMBERS,
            required: true,
            hint: "",
        },
        Widget::Check {
            id: "points",
            label: "Mark each row with a point",
            default: false,
            hint: "Draws a point at each value as well as the line.",
        },
        TITLE,
    ],
    needs: &[],
    styles: BASE,
    check: |a| {
        if a.var_text("x") == a.var_text("y") {
            vec![Problem::new(
                "y",
                "Choose a different variable for the vertical axis.",
            )]
        } else {
            Vec::new()
        }
    },
    code: |a, _| {
        let (xn, yn) = (a.var_text("x"), a.var_text("y"));
        format!(
            "(function(x, y) {{\n  ok <- !is.na(x) & !is.na(y)\n  o <- order(x[ok])\n  \
             plot(x[ok][o], y[ok][o], type = \"{}\", xlab = {}, ylab = {}, main = {}, \
             col = \"#2465b8\", lwd = 2)\n}})({}, {})",
            if a.flag("points") { "b" } else { "l" },
            r_string(xn),
            r_string(yn),
            title(a, &format!("{yn} by {xn}")),
            col(a, "x"),
            col(a, "y"),
        )
    },
};

// ---- Scatter plot matrix ----

pub const SCATTER_MATRIX: Spec = Spec {
    entry: "Scatter plot matrix",
    menu: "Graphs > Several variables > Scatter plot matrix",
    about: "Every pair of the chosen number variables plotted against each other, in one grid.",
    widgets: &[
        Widget::Variables {
            id: "vars",
            label: "Variables",
            kinds: NUMBERS,
            min: 2,
            hint: "",
        },
        TITLE,
    ],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: |a, _| {
        let vars = a.vars("vars");
        let names: Vec<String> = vars.iter().map(|v| r_string(v)).collect();
        let main = a.values.text("title").trim();
        let main = if main.is_empty() {
            String::new()
        } else {
            format!(", main = {}", r_string(main))
        };
        format!(
            "graphics::pairs({}[c({})], pch = 19, col = \"#2465b8\"{main})",
            a.data(),
            names.join(", ")
        )
    },
};

// ---- Heatmap ----

const HEAT_SHOWS: &[Opt] = &[
    Opt {
        value: "cor",
        label: "Correlations between the variables",
    },
    Opt {
        value: "values",
        label: "The values, row by row (each variable standardised)",
    },
];

const COR_METHODS: &[Opt] = &[
    Opt {
        value: "pearson",
        label: "Pearson",
    },
    Opt {
        value: "spearman",
        label: "Spearman (ranks)",
    },
    Opt {
        value: "kendall",
        label: "Kendall",
    },
];

/// The colours of a heatmap: blue for low, white for the middle, red for high.
const HEAT_COLOURS: &str = "grDevices::hcl.colors(21, \"Blue-Red 3\")";

pub const HEATMAP: Spec = Spec {
    entry: "Heatmap",
    menu: "Graphs > Several variables > Heatmap",
    about: "A grid of coloured cells: the correlation of each pair of the chosen number \
            variables, or each row's values with every variable standardised (blue below its \
            mean, red above). Variables can be put in order of how alike they are.",
    widgets: &[
        Widget::Variables {
            id: "vars",
            label: "Variables",
            kinds: NUMBERS,
            min: 2,
            hint: "",
        },
        Widget::Choice {
            id: "show",
            label: "Show",
            options: HEAT_SHOWS,
            default: "cor",
            hint: "",
        },
        Widget::Choice {
            id: "method",
            label: "Correlation",
            options: COR_METHODS,
            default: "pearson",
            hint: "For correlations: each pair uses the rows where both are present.",
        },
        Widget::Check {
            id: "numbers",
            label: "Write the correlation in each cell",
            default: true,
            hint: "For correlations.",
        },
        Widget::Check {
            id: "cluster",
            label: "Put alike variables next to each other",
            default: false,
            hint: "Orders the variables by a cluster analysis (hclust) instead of as chosen.",
        },
        TITLE,
    ],
    needs: &[],
    styles: BASE,
    check: no_check,
    code: heatmap_code,
};

fn heatmap_code(a: &Args, _: rcraft_rcodegen::dialog::Style) -> String {
    let names: Vec<String> = a.vars("vars").iter().map(|v| r_string(v)).collect();
    let data = format!("{}[c({})]", a.data(), names.join(", "));
    let cluster = a.flag("cluster");
    // the margins fit the longest name; restored when the plot is drawn
    let margins = "  w <- max(4, 0.6 * max(nchar(colnames(m)))) + 1\n  \
                   op <- graphics::par(mar = c(w, w, 4, 2)); on.exit(graphics::par(op))\n";
    if a.choice("show") == "values" {
        let order = if cluster {
            "  o <- tryCatch(stats::hclust(stats::dist(t(m)))$order, error = function(e) {\n    \
             message(\"The variables are left in the order chosen: \", conditionMessage(e))\n    \
             seq_len(ncol(m))\n  })\n  m <- m[, o, drop = FALSE]\n"
        } else {
            ""
        };
        format!(
            "(function(d) {{\n  \
             m <- scale(as.matrix(d))\n{order}  \
             n <- nrow(m); k <- ncol(m)\n  \
             lim <- suppressWarnings(max(abs(m), na.rm = TRUE)); if (!is.finite(lim)) lim <- 1\n\
             {margins}  \
             graphics::image(seq_len(k), seq_len(n), t(m[n:1, , drop = FALSE]), \
             zlim = c(-lim, lim), col = {HEAT_COLOURS}, axes = FALSE, xlab = \"\", ylab = \"\", \
             main = {})\n  \
             graphics::axis(1, seq_len(k), colnames(m), las = 2, tick = FALSE)\n  \
             if (n <= 60) graphics::axis(2, seq_len(n), rev(rownames(d)), las = 1, tick = FALSE, \
             cex.axis = 0.8)\n  \
             invisible(m)\n}})({data})",
            title(a, "Standardised values (blue below the mean, red above)"),
        )
    } else {
        let method = a.choice("method");
        let order = if cluster {
            "  o <- tryCatch(stats::hclust(stats::as.dist(1 - abs(r)))$order, error = function(e) {\n    \
             message(\"The variables are left in the order chosen: \", conditionMessage(e))\n    \
             seq_len(ncol(r))\n  })\n  r <- r[o, o]\n"
        } else {
            ""
        };
        let numbers = if a.flag("numbers") {
            "  graphics::text(rep(seq_len(k), times = k), rep(seq_len(k), each = k), \
             sprintf(\"%.2f\", r[, k:1]), cex = if (k > 8) 0.7 else 0.9, \
             col = ifelse(abs(r[, k:1]) > 0.6, \"white\", \"black\"))\n"
        } else {
            ""
        };
        let word = match method {
            "spearman" => "Spearman correlations",
            "kendall" => "Kendall correlations",
            _ => "Correlations",
        };
        format!(
            "(function(d) {{\n  \
             r <- stats::cor(d, use = \"pairwise.complete.obs\", method = \"{method}\")\n{order}  \
             k <- ncol(r); m <- r\n\
             {margins}  \
             graphics::image(seq_len(k), seq_len(k), r[, k:1], zlim = c(-1, 1), \
             col = {HEAT_COLOURS}, axes = FALSE, xlab = \"\", ylab = \"\", main = {})\n  \
             graphics::axis(1, seq_len(k), colnames(r), las = 2, tick = FALSE)\n  \
             graphics::axis(2, seq_len(k), rev(colnames(r)), las = 1, tick = FALSE)\n\
             {numbers}  \
             invisible(r)\n}})({data})",
            title(a, word),
        )
    }
}

// ---- Plot builder (ggplot2) ----

const GEOMS: &[Opt] = &[
    Opt {
        value: "point",
        label: "Points",
    },
    Opt {
        value: "line",
        label: "Line",
    },
    Opt {
        value: "bar",
        label: "Bars (count the rows)",
    },
    Opt {
        value: "column",
        label: "Columns (bar height from a variable)",
    },
    Opt {
        value: "histogram",
        label: "Histogram",
    },
    Opt {
        value: "density",
        label: "Density",
    },
    Opt {
        value: "box",
        label: "Box plot",
    },
    Opt {
        value: "smooth",
        label: "Smooth (a fitted line or curve)",
    },
];

const SMOOTHS: &[Opt] = &[
    Opt {
        value: "lm",
        label: "Straight line (lm)",
    },
    Opt {
        value: "loess",
        label: "Local curve (loess)",
    },
];

const LAYER2: &[Opt] = &[
    Opt {
        value: "none",
        label: "None",
    },
    Opt {
        value: "smooth",
        label: "A smooth over the first layer (method above)",
    },
    Opt {
        value: "point",
        label: "Points",
    },
    Opt {
        value: "line",
        label: "Line",
    },
];

const FACETS: &[Opt] = &[
    Opt {
        value: "none",
        label: "None",
    },
    Opt {
        value: "wrap",
        label: "Wrap by one variable",
    },
    Opt {
        value: "grid",
        label: "Grid of two variables",
    },
];

const THEMES: &[Opt] = &[
    Opt {
        value: "grey",
        label: "Grey (ggplot2's default)",
    },
    Opt {
        value: "minimal",
        label: "Minimal",
    },
    Opt {
        value: "classic",
        label: "Classic",
    },
    Opt {
        value: "bw",
        label: "Black and white",
    },
];

/// What a column bar stands for (`none`: the values stacked, as `geom_col`).
const STATS: &[Opt] = &[
    Opt {
        value: "none",
        label: "The values themselves (stacked)",
    },
    Opt {
        value: "mean",
        label: "Mean",
    },
    Opt {
        value: "median",
        label: "Median",
    },
    Opt {
        value: "sum",
        label: "Sum",
    },
    Opt {
        value: "min",
        label: "Smallest",
    },
    Opt {
        value: "max",
        label: "Largest",
    },
];

const PALETTES: &[Opt] = &[
    Opt {
        value: "none",
        label: "ggplot2's own colours",
    },
    Opt {
        value: "viridis",
        label: "Viridis (colour-blind friendly; any variable)",
    },
    Opt {
        value: "set1",
        label: "Brewer Set1 (a category variable)",
    },
    Opt {
        value: "dark2",
        label: "Brewer Dark2 (a category variable)",
    },
    Opt {
        value: "set2",
        label: "Brewer Set2 (a category variable)",
    },
    Opt {
        value: "set3",
        label: "Brewer Set3 (a category variable)",
    },
    Opt {
        value: "paired",
        label: "Brewer Paired (a category variable)",
    },
    Opt {
        value: "pastel1",
        label: "Brewer Pastel1 (a category variable)",
    },
    Opt {
        value: "pastel2",
        label: "Brewer Pastel2 (a category variable)",
    },
    Opt {
        value: "accent",
        label: "Brewer Accent (a category variable)",
    },
    Opt {
        value: "blues",
        label: "Brewer Blues (a number, or ordered categories)",
    },
    Opt {
        value: "greens",
        label: "Brewer Greens (a number, or ordered categories)",
    },
    Opt {
        value: "oranges",
        label: "Brewer Oranges (a number, or ordered categories)",
    },
    Opt {
        value: "purples",
        label: "Brewer Purples (a number, or ordered categories)",
    },
    Opt {
        value: "reds",
        label: "Brewer Reds (a number, or ordered categories)",
    },
    Opt {
        value: "grey",
        label: "Greys (a category variable)",
    },
];

/// The Brewer palettes of `PALETTES`: the value, ColorBrewer's name for it, and
/// whether it is qualitative (for categories only) rather than sequential (a
/// number, or categories in order).
const BREWER: &[(&str, &str, bool)] = &[
    ("set1", "Set1", true),
    ("dark2", "Dark2", true),
    ("set2", "Set2", true),
    ("set3", "Set3", true),
    ("paired", "Paired", true),
    ("pastel1", "Pastel1", true),
    ("pastel2", "Pastel2", true),
    ("accent", "Accent", true),
    ("blues", "Blues", false),
    ("greens", "Greens", false),
    ("oranges", "Oranges", false),
    ("purples", "Purples", false),
    ("reds", "Reds", false),
];

/// ColorBrewer's name for a palette value, and whether it is qualitative.
fn brewer_of(palette: &str) -> Option<(&'static str, bool)> {
    BREWER
        .iter()
        .find(|(value, _, _)| *value == palette)
        .map(|(_, name, qualitative)| (*name, *qualitative))
}

/// What the bars at the end of a point, line or column stand for (`none`: no
/// bars).
const ERROR_BARS: &[Opt] = &[
    Opt {
        value: "none",
        label: "None",
    },
    Opt {
        value: "se",
        label: "Mean plus and minus one standard error",
    },
    Opt {
        value: "ci",
        label: "95% confidence interval of the mean",
    },
    Opt {
        value: "sd",
        label: "Mean plus and minus one standard deviation",
    },
];

const AXIS_SCALES: &[Opt] = &[
    Opt {
        value: "none",
        label: "Linear",
    },
    Opt {
        value: "log10",
        label: "Log (base 10)",
    },
    Opt {
        value: "sqrt",
        label: "Square root",
    },
];

/// The start of a ggplot2 function a free-text layer may be written with
/// (so `geom_hline(yintercept = 0)` works without typing `ggplot2::`).
const GGPLOT_PREFIXES: &[&str] = &[
    "geom_",
    "stat_",
    "scale_",
    "theme",
    "annotate",
    "labs",
    "coord_",
    "facet_",
    "guides",
    "xlim",
    "ylim",
    "lims",
    "expand_limits",
];

/// The free-text layer, with `ggplot2::` put before a leading ggplot2 call
/// that has none. Anything else is left exactly as typed.
fn qualified_extra(text: &str) -> String {
    let t = text.trim();
    let end = t
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .unwrap_or(t.len());
    let (name, rest) = t.split_at(end);
    if rest.starts_with('(') && GGPLOT_PREFIXES.iter().any(|p| name.starts_with(p)) {
        format!("ggplot2::{t}")
    } else {
        t.to_string()
    }
}

/// A column of any kind, optional.
const fn any_var(id: &'static str, label: &'static str, hint: &'static str) -> Widget {
    Widget::Variable {
        id,
        label,
        kinds: &[],
        required: false,
        hint,
    }
}

const fn label_text(id: &'static str, label: &'static str) -> Widget {
    Widget::Text {
        id,
        label,
        default: TextDefault::Empty,
        rule: TextRule::Any,
        hint: "Optional. If left empty, ggplot2 names the variable.",
    }
}

/// The kind of the column chosen for `id`, when one is.
fn kind_of(a: &Args, id: &str) -> Option<VarKind> {
    let name = a.var_text(id);
    a.ctx
        .columns
        .iter()
        .find(|c| c.name == name)
        .map(|c| c.kind)
}

fn builder_check(a: &Args) -> Vec<Problem> {
    let mut out = Vec::new();
    let geom = a.choice("geom");
    let (has_x, has_y) = (!a.var_text("x").is_empty(), !a.var_text("y").is_empty());
    let numeric = |id: &str| kind_of(a, id) == Some(VarKind::Number);
    let categories = |id: &str| {
        kind_of(a, id)
            .is_some_and(|k| matches!(k, VarKind::Factor | VarKind::Text | VarKind::Logical))
    };
    match geom {
        "bar" | "histogram" | "density" => {
            if !has_x {
                out.push(Problem::new("x", "Choose the horizontal variable."));
            }
            if has_y {
                out.push(Problem::new(
                    "y",
                    "This plot counts the rows itself: leave the vertical variable empty.",
                ));
            }
            if geom != "bar" && has_x && !numeric("x") {
                out.push(Problem::new("x", "This plot needs a number variable."));
            }
        }
        "box" => {
            if !has_y {
                out.push(Problem::new("y", "Choose the vertical variable."));
            } else if !numeric("y") {
                out.push(Problem::new("y", "A box plot needs a number variable."));
            }
            if has_x && !categories("x") {
                out.push(Problem::new(
                    "x",
                    "Boxes are drawn one per group: choose a factor, text or yes/no variable, or none.",
                ));
            }
        }
        _ => {
            if !has_x {
                out.push(Problem::new("x", "Choose the horizontal variable."));
            }
            if !has_y {
                out.push(Problem::new("y", "Choose the vertical variable."));
            } else if geom != "point" && !numeric("y") {
                out.push(Problem::new("y", "This plot needs a number variable."));
            }
            if geom == "smooth" && has_x && !numeric("x") {
                out.push(Problem::new("x", "A smooth needs a number variable."));
            }
        }
    }
    if a.choice("layer2") != "none" {
        if !(has_x && has_y) {
            out.push(Problem::new(
                "layer2",
                "A second layer needs both axes: choose a horizontal and a vertical variable.",
            ));
        } else if a.choice("layer2") == "smooth" && !(numeric("x") && numeric("y")) {
            out.push(Problem::new(
                "layer2",
                "A smooth needs number variables on both axes.",
            ));
        }
    }
    match a.choice("facet") {
        "wrap" if a.var_text("facet_a").is_empty() => {
            out.push(Problem::new("facet_a", "Choose the variable to wrap by."));
        }
        "grid" => {
            if a.var_text("facet_a").is_empty() {
                out.push(Problem::new("facet_a", "Choose the variable for the rows."));
            }
            if a.var_text("facet_b").is_empty() {
                out.push(Problem::new(
                    "facet_b",
                    "Choose the variable for the columns.",
                ));
            } else if a.var_text("facet_a") == a.var_text("facet_b") {
                out.push(Problem::new(
                    "facet_b",
                    "Choose a different variable for the columns.",
                ));
            }
        }
        _ => {}
    }
    let bins = a.values.text("bins").trim();
    if !(bins.is_empty() || bins.parse::<u32>().is_ok_and(|n| (1..=1000).contains(&n))) {
        out.push(Problem::new(
            "bins",
            "Type a whole number of bars from 1 to 1000, or leave it empty.",
        ));
    }
    if a.choice("stat") != "none" && geom != "column" {
        out.push(Problem::new(
            "stat",
            "A statistic for the bars needs the Columns kind of plot; the others count or draw \
             the rows themselves.",
        ));
    }
    if a.flag("jitter") && !has_point_layer(a) {
        out.push(Problem::new(
            "jitter",
            "Jitter moves points: choose Points as the kind of plot or as the second layer.",
        ));
    }
    let extra = a.values.text("extra").trim();
    if !extra.is_empty() {
        if let Some(why) = expression_problem(extra) {
            out.push(Problem::new("extra", why));
        }
    }
    if a.choice("palette") != "none" {
        let (colour, fill) = (
            !a.var_text("colour").is_empty(),
            !a.var_text("fill").is_empty(),
        );
        if !(colour || fill) {
            out.push(Problem::new(
                "palette",
                "Colours are chosen for a variable: pick one for Colour by or Fill by.",
            ));
        } else if (numeric("colour") || numeric("fill"))
            && (a.choice("palette") == "grey"
                || brewer_of(a.choice("palette")).is_some_and(|(_, qualitative)| qualitative))
        {
            out.push(Problem::new(
                "palette",
                "This palette is for a category variable; Viridis and the sequential Brewer \
                 palettes (Blues, Greens, Oranges, Purples, Reds) also suit a number.",
            ));
        }
    }
    if a.choice("errorbar") != "none" {
        let column_of_means = geom == "column" && a.choice("stat") == "mean";
        if !(matches!(geom, "point" | "line") || column_of_means) {
            out.push(Problem::new(
                "errorbar",
                "Error bars go on Points, Lines, or Columns whose height is the Mean.",
            ));
        } else if !(has_x && has_y) {
            out.push(Problem::new(
                "errorbar",
                "Error bars need a horizontal and a vertical variable: the bars are drawn \
                 for the vertical one at each horizontal value.",
            ));
        } else if !numeric("y") {
            out.push(Problem::new(
                "errorbar",
                "Error bars need a number variable on the vertical axis.",
            ));
        }
    }
    for (id, label) in [("xscale", "horizontal"), ("yscale", "vertical")] {
        let var = &id[..1];
        if a.choice(id) != "none" && !a.var_text(var).is_empty() && !numeric(var) {
            out.push(Problem::new(
                id,
                format!("A log or square-root scale needs a number on the {label} axis."),
            ));
        }
    }
    out
}

/// A point layer is drawn: the first plot or the second layer.
fn has_point_layer(a: &Args) -> bool {
    a.choice("geom") == "point" || a.choice("layer2") == "point"
}

/// `ggplot2::geom_point(...)`, jittered when asked (a fixed seed, so the
/// same dialog gives the same picture each time).
fn point_layer(a: &Args) -> String {
    if a.flag("jitter") {
        "ggplot2::geom_point(position = ggplot2::position_jitter(seed = 1))".to_string()
    } else {
        "ggplot2::geom_point()".to_string()
    }
}

/// The colour and fill scales for the palette chosen, for each of the two
/// that a variable is mapped to.
fn palette_scales(a: &Args) -> Vec<String> {
    let palette = a.choice("palette");
    let mut out = Vec::new();
    for aes in ["colour", "fill"] {
        if a.var(aes).is_none() {
            continue;
        }
        let continuous = kind_of(a, aes) == Some(VarKind::Number);
        out.push(match (palette, brewer_of(palette)) {
            ("viridis", _) => format!(
                "ggplot2::scale_{aes}_viridis_{}()",
                if continuous { "c" } else { "d" }
            ),
            // a number gets the palette's colours blended, darkest for the largest
            (_, Some((name, false))) if continuous => {
                format!("ggplot2::scale_{aes}_distiller(palette = \"{name}\", direction = 1)")
            }
            (_, Some((name, _))) => format!("ggplot2::scale_{aes}_brewer(palette = \"{name}\")"),
            ("grey", _) => format!("ggplot2::scale_{aes}_grey()"),
            _ => continue,
        });
    }
    out
}

/// The error bars chosen, drawn for the vertical variable at each horizontal
/// value (and for each colour, fill or group).
fn error_bars(a: &Args) -> Option<String> {
    let summary = match a.choice("errorbar") {
        "se" => "fun.data = ggplot2::mean_se",
        "ci" => {
            "fun.data = function(x) ggplot2::mean_se(x, mult = stats::qt(0.975, length(x) - 1))"
        }
        "sd" => "fun.data = function(x) ggplot2::mean_se(x, mult = sqrt(length(x)))",
        _ => return None,
    };
    Some(format!(
        "ggplot2::stat_summary({summary}, geom = \"errorbar\", width = 0.2)"
    ))
}

/// `ggplot2::geom_smooth(...)` for the chosen method.
fn smooth_layer(a: &Args) -> String {
    let method = if a.choice("method") == "loess" {
        "loess"
    } else {
        "lm"
    };
    format!(
        "ggplot2::geom_smooth(formula = y ~ x, method = \"{method}\", se = {})",
        if a.flag("band") { "TRUE" } else { "FALSE" }
    )
}

fn builder_code(a: &Args, _: rcraft_rcodegen::dialog::Style) -> String {
    let mut aes = Vec::new();
    for id in ["x", "y", "colour", "fill", "group"] {
        if let Some(v) = a.var(id) {
            aes.push(format!("{id} = {v}"));
        }
    }
    let mut pieces = vec![format!(
        "ggplot2::ggplot(data = {}, mapping = ggplot2::aes({}))",
        a.data(),
        aes.join(", ")
    )];
    pieces.push(match a.choice("geom") {
        "line" => "ggplot2::geom_line()".to_string(),
        "bar" => "ggplot2::geom_bar()".to_string(),
        "column" => match a.choice("stat") {
            s @ ("mean" | "median" | "sum" | "min" | "max") => {
                format!("ggplot2::geom_bar(stat = \"summary\", fun = {s})")
            }
            _ => "ggplot2::geom_col()".to_string(),
        },
        "histogram" => {
            let bins = a.values.text("bins").trim();
            format!(
                "ggplot2::geom_histogram(bins = {})",
                if bins.is_empty() { "30" } else { bins }
            )
        }
        "density" => "ggplot2::geom_density()".to_string(),
        "box" => "ggplot2::geom_boxplot()".to_string(),
        "smooth" => smooth_layer(a),
        _ => point_layer(a),
    });
    match a.choice("layer2") {
        "smooth" => pieces.push(smooth_layer(a)),
        "point" => pieces.push(point_layer(a)),
        "line" => pieces.push("ggplot2::geom_line()".to_string()),
        _ => {}
    }
    if let Some(bars) = error_bars(a) {
        pieces.push(bars);
    }
    pieces.extend(palette_scales(a));
    for (id, axis) in [("xscale", "x"), ("yscale", "y")] {
        if let s @ ("log10" | "sqrt") = a.choice(id) {
            pieces.push(format!("ggplot2::scale_{axis}_{s}()"));
        }
    }
    if a.flag("flip") {
        pieces.push("ggplot2::coord_flip()".to_string());
    }
    match a.choice("facet") {
        "wrap" => pieces.push(format!(
            "ggplot2::facet_wrap(ggplot2::vars({}))",
            a.var("facet_a").unwrap_or_default()
        )),
        "grid" => pieces.push(format!(
            "ggplot2::facet_grid(rows = ggplot2::vars({}), cols = ggplot2::vars({}))",
            a.var("facet_a").unwrap_or_default(),
            a.var("facet_b").unwrap_or_default()
        )),
        _ => {}
    }
    let mut labels = Vec::new();
    for (arg, id) in [("title", "title"), ("x", "xlab"), ("y", "ylab")] {
        let text = a.values.text(id).trim();
        if !text.is_empty() {
            labels.push(format!("{arg} = {}", r_string(text)));
        }
    }
    if !labels.is_empty() {
        pieces.push(format!("ggplot2::labs({})", labels.join(", ")));
    }
    pieces.push(format!(
        "ggplot2::theme_{}()",
        match a.choice("theme") {
            "minimal" => "minimal",
            "classic" => "classic",
            "bw" => "bw",
            _ => "grey",
        }
    ));
    // last, so a theme(...) typed here changes the theme chosen above (a complete
    // theme added after it would replace it), and a layer is drawn over the rest
    let extra = a.values.text("extra").trim();
    if !extra.is_empty() {
        pieces.push(qualified_extra(extra));
    }
    format!("print({})", pieces.join(" +\n  "))
}

pub const PLOT_BUILDER: Spec = Spec {
    entry: "Plot builder",
    menu: "Graphs > Plot builder",
    about: "Build a ggplot2 picture piece by piece: a kind of plot, the variables behind its \
            position, colour and grouping, panels, a theme and labels, and an optional second \
            layer. The code it writes is ggplot2 you can keep and change.",
    widgets: &[
        Widget::Choice {
            id: "geom",
            label: "Kind of plot",
            options: GEOMS,
            default: "point",
            hint: "Bars, histograms and densities count the rows and take only a horizontal \
                   variable; box plots take only a vertical one, with an optional group.",
        },
        any_var("x", "Horizontal axis (x)", ""),
        any_var("y", "Vertical axis (y)", ""),
        any_var(
            "colour",
            "Colour by",
            "Optional: the outline or point colour.",
        ),
        any_var(
            "fill",
            "Fill by",
            "Optional: the inside of bars, boxes, densities and bands (points and lines ignore it).",
        ),
        any_var(
            "group",
            "Group by",
            "Optional: one line or box per group without a colour.",
        ),
        Widget::Choice {
            id: "method",
            label: "Smooth method",
            options: SMOOTHS,
            default: "lm",
            hint: "For a smooth plot or a smooth second layer.",
        },
        Widget::Check {
            id: "band",
            label: "Show the confidence band of a smooth",
            default: true,
            hint: "",
        },
        Widget::Text {
            id: "bins",
            label: "Number of bars (histogram)",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "Optional. Left empty, a histogram uses 30.",
        },
        Widget::Choice {
            id: "stat",
            label: "Height of a column",
            options: STATS,
            default: "none",
            hint: "Only for Columns: draw a statistic of the vertical variable for each \
                   horizontal value instead of stacking the values.",
        },
        Widget::Choice {
            id: "errorbar",
            label: "Error bars",
            options: ERROR_BARS,
            default: "none",
            hint: "For Points, Lines, or Columns whose height is the Mean: a bar for the \
                   vertical variable at each horizontal value.",
        },
        Widget::Choice {
            id: "layer2",
            label: "Second layer",
            options: LAYER2,
            default: "none",
            hint: "Drawn over the first, with the same variables.",
        },
        Widget::Check {
            id: "jitter",
            label: "Jitter the points",
            default: false,
            hint: "Spreads overlapping points a little (the same way every time). Applies to \
                   Points, as the plot or as the second layer.",
        },
        Widget::Text {
            id: "extra",
            label: "Another layer or setting (R)",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "Optional ggplot2, added last and as it is, for example geom_hline(yintercept = 0) or \
                   theme(legend.position = \"top\"). Write other functions with ggplot2:: first.",
        },
        Widget::Choice {
            id: "palette",
            label: "Colour palette",
            options: PALETTES,
            default: "none",
            hint: "For the variable chosen under Colour by or Fill by. A Brewer palette for \
                   categories holds 8 to 12 colours; with more categories, use Viridis.",
        },
        Widget::Choice {
            id: "xscale",
            label: "Horizontal scale",
            options: AXIS_SCALES,
            default: "none",
            hint: "",
        },
        Widget::Choice {
            id: "yscale",
            label: "Vertical scale",
            options: AXIS_SCALES,
            default: "none",
            hint: "",
        },
        Widget::Check {
            id: "flip",
            label: "Swap the axes (horizontal bars and boxes)",
            default: false,
            hint: "",
        },
        Widget::Choice {
            id: "facet",
            label: "Panels",
            options: FACETS,
            default: "none",
            hint: "",
        },
        Widget::Variable {
            id: "facet_a",
            label: "Panels by (rows of a grid)",
            kinds: GROUPS,
            required: false,
            hint: "A factor, text or yes/no variable.",
        },
        Widget::Variable {
            id: "facet_b",
            label: "Columns of a grid",
            kinds: GROUPS,
            required: false,
            hint: "Only for a grid.",
        },
        Widget::Choice {
            id: "theme",
            label: "Theme",
            options: THEMES,
            default: "grey",
            hint: "",
        },
        Widget::Text {
            id: "title",
            label: "Title",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "Optional.",
        },
        label_text("xlab", "Horizontal axis label"),
        label_text("ylab", "Vertical axis label"),
    ],
    needs: &["ggplot2"],
    styles: BASE,
    check: builder_check,
    code: builder_code,
};

/// The Graphs menu's dialogs, in menu order.
pub const SPECS: &[&Spec] = &[
    &HISTOGRAM,
    &DENSITY,
    &BOX_PLOT,
    &BAR_CHART,
    &QQ_PLOT,
    &SCATTER,
    &LINE_PLOT,
    &SCATTER_MATRIX,
    &HEATMAP,
    &PLOT_BUILDER,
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
                col("age", VarKind::Number),
                col("arm", VarKind::Factor),
                col("born", VarKind::Date),
                col("smoker", VarKind::Text),
            ],
        }
    }

    fn make(
        spec: &Spec,
        set: &[(&str, &str)],
        lists: &[(&str, &[&str])],
        flags: &[&str],
    ) -> Result<String, Vec<Problem>> {
        let c = ctx();
        let mut v: Values = spec.defaults(&c);
        for (id, text) in set {
            v.set_text(id, *text);
        }
        for (id, names) in lists {
            v.set_list(id, names.iter().map(|n| n.to_string()).collect());
        }
        for id in flags {
            v.set_flag(id, true);
        }
        spec.generate(&c, &v, Style::Base)
    }

    fn code(spec: &Spec, set: &[(&str, &str)], flags: &[&str]) -> String {
        match make(spec, set, &[], flags) {
            Ok(code) => code,
            Err(p) => format!("problems: {p:?}"),
        }
    }

    fn message(spec: &Spec, set: &[(&str, &str)]) -> String {
        match make(spec, set, &[], &[]) {
            Ok(code) => format!("no problem: {code}"),
            Err(p) => p
                .iter()
                .map(|p| p.message.clone())
                .collect::<Vec<_>>()
                .join(" "),
        }
    }

    #[test]
    fn histogram_titles_itself_and_takes_bars_or_a_rule() {
        let plain = code(&HISTOGRAM, &[("x", "blood pressure")], &[]);
        assert_eq!(
            plain,
            "graphics::hist(`my data`[[\"blood pressure\"]], breaks = \"Sturges\", \
             main = \"Histogram of blood pressure\", xlab = \"blood pressure\", \
             col = \"#8fb4e6\", border = \"white\")"
        );
        let full = code(
            &HISTOGRAM,
            &[("x", "age"), ("bins", "12"), ("title", "Ages \"so far\"")],
            &["density"],
        );
        assert!(full.contains("breaks = 12, freq = FALSE"), "{full}");
        assert!(full.contains("main = \"Ages \\\"so far\\\"\""), "{full}");
        assert!(
            full.ends_with(
                "graphics::lines(stats::density(`my data`[[\"age\"]], na.rm = TRUE), lwd = 2)"
            ),
            "{full}"
        );
        for bad in ["0", "1001", "abc", "2.5", "-3"] {
            assert!(
                message(&HISTOGRAM, &[("x", "age"), ("bins", bad)]).contains("whole number"),
                "{bad}"
            );
        }
        assert!(message(&HISTOGRAM, &[("x", "arm")]).contains("needs number"));
    }

    #[test]
    fn grouped_plots_use_the_group_and_refuse_the_same_variable() {
        let boxes = code(&BOX_PLOT, &[("x", "age"), ("g", "arm")], &[]);
        assert!(
            boxes.starts_with("graphics::boxplot(age ~ arm, data = `my data`"),
            "{boxes}"
        );
        assert!(code(&BOX_PLOT, &[("x", "age")], &[]).contains("boxplot(`my data`[[\"age\"]]"));
        assert!(message(&BOX_PLOT, &[("x", "age"), ("g", "age")]).contains("needs"));
        let dens = code(&DENSITY, &[("x", "age"), ("g", "smoker")], &[]);
        assert!(dens.contains("hcl.colors(nlevels(g)"), "{dens}");
        assert!(
            dens.ends_with("(`my data`[[\"age\"]], `my data`[[\"smoker\"]])"),
            "{dens}"
        );
        let one = code(&DENSITY, &[("x", "age")], &[]);
        assert!(one.contains("graphics::polygon(d"), "{one}");
    }

    #[test]
    fn bar_chart_counts_or_shows_percent_and_takes_any_categories() {
        let counts = code(&BAR_CHART, &[("x", "arm")], &[]);
        assert!(
            counts.starts_with("graphics::barplot(table(`my data`[[\"arm\"]])"),
            "{counts}"
        );
        assert!(counts.contains("ylab = \"Count\""), "{counts}");
        let pct = code(&BAR_CHART, &[("x", "smoker")], &["percent"]);
        assert!(pct.contains("100 * prop.table(table("), "{pct}");
        assert!(pct.contains("ylab = \"Percent\""), "{pct}");
        assert!(message(&BAR_CHART, &[("x", "born")]).contains("needs"));
        assert!(message(&BAR_CHART, &[("x", "age")]).starts_with("no problem"));
    }

    #[test]
    fn scatter_and_line_plots_check_their_axes_and_write_their_extras() {
        let plain = code(&SCATTER, &[("x", "age"), ("y", "blood pressure")], &[]);
        assert!(plain.starts_with("(function(x, y, g) {"), "{plain}");
        assert!(
            plain.ends_with("(`my data`[[\"age\"]], `my data`[[\"blood pressure\"]], NULL)"),
            "{plain}"
        );
        assert!(
            !plain.contains("abline") && !plain.contains("lowess"),
            "{plain}"
        );
        let rich = code(
            &SCATTER,
            &[("x", "age"), ("y", "blood pressure"), ("g", "arm")],
            &["fit", "smooth"],
        );
        assert!(
            rich.contains("graphics::abline(stats::lm(y ~ x), lwd = 2)"),
            "{rich}"
        );
        assert!(rich.contains("stats::lowess(x[ok], y[ok])"), "{rich}");
        assert!(rich.ends_with("`my data`[[\"arm\"]])"), "{rich}");
        assert!(message(&SCATTER, &[("x", "age"), ("y", "age")]).contains("different variable"));
        assert!(message(&SCATTER, &[("x", "age")]).contains("Choose vertical axis"));
        let line = code(&LINE_PLOT, &[("x", "born"), ("y", "age")], &["points"]);
        assert!(line.contains("type = \"b\""), "{line}");
        assert!(code(&LINE_PLOT, &[("x", "born"), ("y", "age")], &[]).contains("type = \"l\""));
        assert!(message(&LINE_PLOT, &[("x", "smoker"), ("y", "age")]).contains("needs"));
    }

    #[test]
    fn q_q_plot_and_scatter_matrix() {
        let qq = code(&QQ_PLOT, &[("x", "age")], &[]);
        assert!(qq.contains("stats::qqnorm("), "{qq}");
        assert!(
            qq.ends_with("stats::qqline(`my data`[[\"age\"]], lwd = 2)"),
            "{qq}"
        );
        let matrix = make(
            &SCATTER_MATRIX,
            &[("title", "All pairs")],
            &[("vars", &["age", "blood pressure"])],
            &[],
        )
        .unwrap_or_default();
        assert_eq!(
            matrix,
            "graphics::pairs(`my data`[c(\"age\", \"blood pressure\")], pch = 19, \
             col = \"#2465b8\", main = \"All pairs\")"
        );
        assert!(message(&SCATTER_MATRIX, &[]).contains("at least 2 variables"));
    }

    #[test]
    fn heatmap_shows_correlations_or_values_and_can_order_them() {
        let vars: &[&str] = &["age", "blood pressure"];
        let cor = make(&HEATMAP, &[], &[("vars", vars)], &["numbers"]).unwrap_or_default();
        assert!(
            cor.contains("stats::cor(d, use = \"pairwise.complete.obs\", method = \"pearson\")"),
            "{cor}"
        );
        assert!(cor.contains("zlim = c(-1, 1)"), "{cor}");
        assert!(cor.contains("sprintf(\"%.2f\", r[, k:1])"), "{cor}");
        assert!(
            cor.contains("col = ifelse(abs(r[, k:1]) > 0.6, \"white\", \"black\")"),
            "{cor}"
        );
        assert!(cor.contains("main = \"Correlations\""), "{cor}");
        assert!(!cor.contains("hclust"), "no order asked: {cor}");
        assert!(
            cor.ends_with("})(`my data`[c(\"age\", \"blood pressure\")])"),
            "{cor}"
        );
        let ranked = make(
            &HEATMAP,
            &[("method", "spearman"), ("title", "Ranks")],
            &[("vars", vars)],
            &["cluster"],
        )
        .unwrap_or_default();
        assert!(ranked.contains("method = \"spearman\""), "{ranked}");
        assert!(ranked.contains("stats::as.dist(1 - abs(r))"), "{ranked}");
        assert!(ranked.contains("tryCatch("), "{ranked}");
        assert!(
            ranked.contains("sprintf"),
            "numbers are on by default: {ranked}"
        );
        let c = ctx();
        let mut plain = HEATMAP.defaults(&c);
        plain.set_list("vars", vars.iter().map(|v| v.to_string()).collect());
        plain.set_flag("numbers", false);
        let plain = HEATMAP
            .generate(&c, &plain, Style::Base)
            .unwrap_or_default();
        assert!(plain.contains("graphics::image("), "{plain}");
        assert!(!plain.contains("sprintf"), "numbers unticked: {plain}");
        assert!(ranked.contains("main = \"Ranks\""), "{ranked}");
        let values = make(
            &HEATMAP,
            &[("show", "values")],
            &[("vars", vars)],
            &["cluster"],
        )
        .unwrap_or_default();
        assert!(values.contains("m <- scale(as.matrix(d))"), "{values}");
        assert!(values.contains("stats::dist(t(m))"), "{values}");
        assert!(!values.contains("stats::cor("), "{values}");
        assert!(values.contains("if (n <= 60)"), "{values}");
        assert!(message(&HEATMAP, &[]).contains("at least 2 variables"));
        // the margins are put back, so the next plot is not squeezed
        assert!(cor.contains("on.exit(graphics::par(op))"), "{cor}");
    }

    #[test]
    fn plot_builder_writes_each_piece_on_its_own_line() {
        let all = code(
            &PLOT_BUILDER,
            &[
                ("x", "age"),
                ("y", "blood pressure"),
                ("colour", "arm"),
                ("layer2", "smooth"),
                ("facet", "wrap"),
                ("facet_a", "smoker"),
                ("theme", "minimal"),
                ("title", "Pressure \"by\" age"),
                ("ylab", "mmHg"),
            ],
            &["band"],
        );
        assert_eq!(
            all,
            "print(ggplot2::ggplot(data = `my data`, mapping = ggplot2::aes(x = age, \
             y = `blood pressure`, colour = arm)) +\n  \
             ggplot2::geom_point() +\n  \
             ggplot2::geom_smooth(formula = y ~ x, method = \"lm\", se = TRUE) +\n  \
             ggplot2::facet_wrap(ggplot2::vars(smoker)) +\n  \
             ggplot2::labs(title = \"Pressure \\\"by\\\" age\", y = \"mmHg\") +\n  \
             ggplot2::theme_minimal())"
        );
        let grid = code(
            &PLOT_BUILDER,
            &[
                ("geom", "histogram"),
                ("x", "age"),
                ("fill", "arm"),
                ("bins", "12"),
                ("facet", "grid"),
                ("facet_a", "arm"),
                ("facet_b", "smoker"),
                ("theme", "bw"),
            ],
            &[],
        );
        assert!(
            grid.contains("ggplot2::aes(x = age, fill = arm)")
                && grid.contains("ggplot2::geom_histogram(bins = 12)")
                && grid.contains(
                    "facet_grid(rows = ggplot2::vars(arm), cols = ggplot2::vars(smoker))"
                )
                && grid.ends_with("ggplot2::theme_bw())"),
            "{grid}"
        );
        assert!(!grid.contains("labs("), "{grid}");
        let loess = code(
            &PLOT_BUILDER,
            &[
                ("geom", "smooth"),
                ("x", "age"),
                ("y", "blood pressure"),
                ("method", "loess"),
            ],
            &[],
        );
        assert!(
            loess.contains("method = \"loess\", se = TRUE") && loess.contains("theme_grey()"),
            "{loess}"
        );
    }

    #[test]
    fn plot_builder_extras_write_their_pieces_and_leave_the_rest_alone() {
        let base = [("x", "age"), ("y", "blood pressure")];
        let plain = code(&PLOT_BUILDER, &base, &["band"]);
        // every extra is at its "none" by default
        assert!(
            !plain.contains("jitter")
                && !plain.contains("scale_")
                && !plain.contains("coord_")
                && !plain.contains("summary"),
            "{plain}"
        );
        let with = |extra: &[(&str, &str)], flags: &[&str]| {
            let mut set = base.to_vec();
            set.extend_from_slice(extra);
            code(&PLOT_BUILDER, &set, flags)
        };
        assert_eq!(
            with(&[], &["jitter"]),
            plain.replace(
                "geom_point()",
                "geom_point(position = ggplot2::position_jitter(seed = 1))"
            )
        );
        let layered = with(
            &[
                ("layer2", "point"),
                ("extra", "geom_hline(yintercept = 120)"),
                ("xscale", "log10"),
                ("yscale", "sqrt"),
            ],
            &["jitter", "flip"],
        );
        let lines: Vec<&str> = layered.lines().collect();
        // layers, scales, the flip, the theme, and the free-text piece last
        assert!(
            lines
                .get(1)
                .is_some_and(|l| l.contains("geom_point(position"))
                && lines
                    .get(2)
                    .is_some_and(|l| l.contains("geom_point(position"))
                && lines.get(3).is_some_and(|l| l.contains("scale_x_log10()"))
                && lines.get(4).is_some_and(|l| l.contains("scale_y_sqrt()"))
                && lines.get(5).is_some_and(|l| l.contains("coord_flip()"))
                && lines.get(6).is_some_and(|l| l.contains("theme_grey()"))
                && lines
                    .get(7)
                    .is_some_and(|l| l.contains("ggplot2::geom_hline(yintercept = 120)")),
            "{layered}"
        );
        // a free-text piece that already names its package is left as typed
        let named = with(&[("extra", "ggplot2::xlim(0, 5)")], &[]);
        assert!(named.ends_with("  ggplot2::xlim(0, 5))"), "{named}");
        assert!(!named.contains("ggplot2::ggplot2::"), "{named}");
        assert_eq!(
            qualified_extra("  theme(legend.position = \"top\") "),
            "ggplot2::theme(legend.position = \"top\")"
        );
        assert_eq!(qualified_extra("my_layer()"), "my_layer()");
        assert_eq!(qualified_extra("geom_point"), "geom_point");
        // palettes: one scale for each mapped aesthetic, discrete or continuous by kind
        let viridis = code(
            &PLOT_BUILDER,
            &[
                ("x", "age"),
                ("y", "blood pressure"),
                ("colour", "arm"),
                ("fill", "age"),
                ("palette", "viridis"),
            ],
            &[],
        );
        assert!(
            viridis.contains("ggplot2::scale_colour_viridis_d() +")
                && viridis.contains("ggplot2::scale_fill_viridis_c() +"),
            "{viridis}"
        );
        let brewer = code(
            &PLOT_BUILDER,
            &[
                ("x", "age"),
                ("y", "blood pressure"),
                ("colour", "arm"),
                ("palette", "set1"),
            ],
            &[],
        );
        assert!(
            brewer.contains("ggplot2::scale_colour_brewer(palette = \"Set1\") +")
                && !brewer.contains("scale_fill"),
            "{brewer}"
        );
        // every other Brewer palette: a name for each, qualitative ones for categories
        for (value, name) in [
            ("set2", "Set2"),
            ("set3", "Set3"),
            ("paired", "Paired"),
            ("pastel1", "Pastel1"),
            ("pastel2", "Pastel2"),
            ("accent", "Accent"),
            ("blues", "Blues"),
        ] {
            let pal = code(
                &PLOT_BUILDER,
                &[
                    ("x", "age"),
                    ("y", "blood pressure"),
                    ("colour", "arm"),
                    ("palette", value),
                ],
                &[],
            );
            assert!(
                pal.contains(&format!(
                    "ggplot2::scale_colour_brewer(palette = \"{name}\") +"
                )),
                "{pal}"
            );
        }
        // a sequential palette on a number blends its colours, the largest darkest
        let blended = code(
            &PLOT_BUILDER,
            &[
                ("x", "age"),
                ("y", "blood pressure"),
                ("colour", "age"),
                ("fill", "arm"),
                ("palette", "greens"),
            ],
            &[],
        );
        assert!(
            blended
                .contains("ggplot2::scale_colour_distiller(palette = \"Greens\", direction = 1) +")
                && blended.contains("ggplot2::scale_fill_brewer(palette = \"Greens\") +"),
            "{blended}"
        );
        // error bars: a layer after the plot's own, before the colour scales
        for (choice, fun) in [
            ("se", "fun.data = ggplot2::mean_se"),
            (
                "ci",
                "fun.data = function(x) ggplot2::mean_se(x, mult = stats::qt(0.975, length(x) - 1))",
            ),
            (
                "sd",
                "fun.data = function(x) ggplot2::mean_se(x, mult = sqrt(length(x)))",
            ),
        ] {
            let bars = with(&[("errorbar", choice), ("colour", "arm"), ("palette", "set2")], &[]);
            let lines: Vec<&str> = bars.lines().collect();
            assert_eq!(
                lines.get(2).copied(),
                Some(
                    format!("  ggplot2::stat_summary({fun}, geom = \"errorbar\", width = 0.2) +")
                        .as_str()
                ),
                "{bars}"
            );
            assert!(
                lines
                    .get(3)
                    .is_some_and(|l| l.contains("scale_colour_brewer(palette = \"Set2\")")),
                "{bars}"
            );
        }
        // and with them off, nothing of them is written
        assert_eq!(with(&[("errorbar", "none")], &[]), plain);
        // the height of a column
        let mean = code(
            &PLOT_BUILDER,
            &[
                ("geom", "column"),
                ("x", "arm"),
                ("y", "age"),
                ("stat", "mean"),
            ],
            &[],
        );
        assert!(
            mean.contains("ggplot2::geom_bar(stat = \"summary\", fun = mean) +")
                && !mean.contains("geom_col"),
            "{mean}"
        );
    }

    #[test]
    fn plot_builder_extras_are_checked() {
        let pb = |set: &[(&str, &str)], flags: &[&str]| match make(&PLOT_BUILDER, set, &[], flags) {
            Ok(_) => "no problem".to_string(),
            Err(p) => p
                .iter()
                .map(|p| p.message.clone())
                .collect::<Vec<_>>()
                .join(" "),
        };
        let base = |extra: &[(&'static str, &'static str)]| {
            let mut set = vec![("x", "age"), ("y", "blood pressure")];
            set.extend_from_slice(extra);
            set
        };
        assert!(pb(&base(&[("stat", "mean")]), &[]).contains("needs the Columns kind"));
        assert_eq!(
            pb(
                &[
                    ("geom", "column"),
                    ("x", "arm"),
                    ("y", "age"),
                    ("stat", "max")
                ],
                &[]
            ),
            "no problem"
        );
        assert!(pb(&base(&[]), &["jitter"]).starts_with("no problem"));
        assert!(
            pb(&[("geom", "line"), ("x", "age"), ("y", "age")], &["jitter"])
                .contains("Jitter moves points")
        );
        assert!(pb(
            &[
                ("geom", "line"),
                ("x", "age"),
                ("y", "age"),
                ("layer2", "point")
            ],
            &["jitter"]
        )
        .starts_with("no problem"));
        assert!(pb(&base(&[("extra", "geom_hline(yintercept = 1")]), &[]).contains("never closed"));
        assert!(pb(&base(&[("extra", "geom_hline() # no")]), &[]).contains("comment"));
        assert!(
            pb(&base(&[("extra", "geom_hline(yintercept = 1)")]), &[]).starts_with("no problem")
        );
        assert!(pb(&base(&[("palette", "viridis")]), &[]).contains("pick one for Colour by"));
        assert!(
            pb(&base(&[("palette", "set1"), ("colour", "age")]), &[]).contains("category variable")
        );
        assert!(
            pb(&base(&[("palette", "viridis"), ("colour", "age")]), &[]).starts_with("no problem")
        );
        assert!(pb(&base(&[("palette", "grey"), ("colour", "arm")]), &[]).starts_with("no problem"));
        // the new Brewer palettes: qualitative for categories, sequential for either
        for value in ["set2", "set3", "paired", "pastel1", "pastel2", "accent"] {
            assert!(
                pb(&base(&[("palette", value), ("colour", "age")]), &[])
                    .contains("category variable"),
                "{value}"
            );
            assert!(
                pb(&base(&[("palette", value), ("colour", "arm")]), &[]).starts_with("no problem"),
                "{value}"
            );
        }
        for value in ["blues", "greens", "oranges", "purples", "reds"] {
            for var in ["age", "arm"] {
                assert!(
                    pb(&base(&[("palette", value), ("fill", var)]), &[]).starts_with("no problem"),
                    "{value} {var}"
                );
            }
        }
        // error bars: points, lines or columns of means, with a number to average
        for geom in ["point", "line"] {
            assert!(pb(
                &[
                    ("geom", geom),
                    ("x", "arm"),
                    ("y", "age"),
                    ("errorbar", "se")
                ],
                &[]
            )
            .starts_with("no problem"));
        }
        let column = |stat: &'static str| {
            pb(
                &[
                    ("geom", "column"),
                    ("x", "arm"),
                    ("y", "age"),
                    ("stat", stat),
                    ("errorbar", "ci"),
                ],
                &[],
            )
        };
        assert_eq!(column("mean"), "no problem");
        assert!(column("none").contains("Columns whose height is the Mean"));
        assert!(column("max").contains("Columns whose height is the Mean"));
        assert!(pb(
            &[
                ("geom", "box"),
                ("x", "arm"),
                ("y", "age"),
                ("errorbar", "sd")
            ],
            &[]
        )
        .contains("Error bars go on Points, Lines, or Columns"));
        assert!(pb(&[("x", "age"), ("errorbar", "se")], &[]).contains("horizontal and a vertical"));
        assert!(pb(&[("x", "age"), ("y", "arm"), ("errorbar", "se")], &[])
            .contains("number variable on the vertical axis"));
        assert!(pb(
            &[
                ("geom", "box"),
                ("x", "arm"),
                ("y", "age"),
                ("xscale", "log10")
            ],
            &[]
        )
        .contains("needs a number on the horizontal axis"));
        assert!(
            pb(&base(&[("xscale", "log10"), ("yscale", "sqrt")]), &[]).starts_with("no problem")
        );
        // counted bars have no vertical variable, so its scale is for the counts
        assert!(
            pb(&[("geom", "bar"), ("x", "arm"), ("yscale", "sqrt")], &[]).starts_with("no problem")
        );
    }

    #[test]
    fn plot_builder_asks_for_the_variables_its_plot_needs() {
        let pb = |set: &[(&str, &str)]| message(&PLOT_BUILDER, set);
        assert!(pb(&[("x", "age")]).contains("Choose the vertical variable"));
        assert!(pb(&[("y", "age")]).contains("Choose the horizontal variable"));
        assert!(pb(&[("x", "age"), ("y", "blood pressure")]).starts_with("no problem"));
        let histogram = |extra: &[(&str, &str)]| {
            let mut set = vec![("geom", "histogram")];
            set.extend_from_slice(extra);
            pb(&set)
        };
        assert!(histogram(&[]).contains("Choose the horizontal variable"));
        assert!(
            histogram(&[("x", "age"), ("y", "age")]).contains("leave the vertical variable empty")
        );
        assert!(histogram(&[("x", "arm")]).contains("needs a number variable"));
        assert!(histogram(&[("x", "age"), ("bins", "0")]).contains("whole number"));
        assert!(histogram(&[("x", "age"), ("bins", "20")]).starts_with("no problem"));
        assert!(pb(&[("geom", "box"), ("x", "arm")]).contains("Choose the vertical variable"));
        assert!(pb(&[("geom", "box"), ("y", "age"), ("x", "age")]).contains("one per group"));
        assert!(pb(&[("geom", "box"), ("y", "age"), ("x", "arm")]).starts_with("no problem"));
        assert!(pb(&[("geom", "bar"), ("x", "smoker")]).starts_with("no problem"));
        assert!(pb(&[("geom", "line"), ("x", "born"), ("y", "smoker")]).contains("needs a number"));
        assert!(
            pb(&[("geom", "histogram"), ("x", "age"), ("layer2", "point")])
                .contains("needs both axes")
        );
        assert!(
            pb(&[("x", "age"), ("y", "arm"), ("layer2", "smooth")]).contains("number variables")
        );
        assert!(pb(&[("x", "age"), ("y", "age"), ("facet", "wrap")]).contains("wrap by"));
        let grid = |a: &'static str, b: &'static str| {
            pb(&[
                ("x", "age"),
                ("y", "age"),
                ("facet", "grid"),
                ("facet_a", a),
                ("facet_b", b),
            ])
        };
        assert!(grid("arm", "").contains("for the columns"));
        assert!(grid("arm", "arm").contains("different variable"));
        assert!(grid("arm", "smoker").starts_with("no problem"));
    }

    #[test]
    fn every_graph_dialog_is_a_catalog_entry_in_the_graphs_menu() {
        for spec in SPECS {
            assert!(
                crate::ENTRIES
                    .iter()
                    .any(|e| e.name == spec.entry && e.area == crate::Area::Graphs),
                "{} has no Graphs catalog entry",
                spec.entry
            );
            assert!(spec.menu.starts_with("Graphs > "));
            let depth = spec.menu.split(" > ").count();
            assert!((2..=3).contains(&depth), "{}", spec.menu);
            let mut ids: Vec<&str> = spec.widgets.iter().map(|w| w.id()).collect();
            ids.sort_unstable();
            let n = ids.len();
            ids.dedup();
            assert_eq!(n, ids.len(), "{} repeats a widget id", spec.entry);
        }
    }
}
