//! Reports (Phase 7): a table of models side by side (P7.1), in base R so it
//! needs no package. Each coefficient with its stars, and below it what the
//! user chose in parentheses; then the rows that describe each fit. The value
//! is a data frame, so Results shows it as a grid that copies into Word or
//! Excel, and it can be kept under a name.

use rcraft_rcodegen::dialog::{Args, Opt, Problem, Spec, TextDefault, TextRule, Widget};
use rcraft_rcodegen::{r_name, r_string};

use crate::data::BASE;

/// The names typed in the Other models box, separated by commas.
fn other_models<'a>(a: &'a Args) -> Vec<&'a str> {
    a.values
        .text("others")
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect()
}

const PARENS: &[Opt] = &[
    Opt {
        value: "se",
        label: "Standard errors",
    },
    Opt {
        value: "statistic",
        label: "t or z statistics",
    },
    Opt {
        value: "p",
        label: "p-values",
    },
    Opt {
        value: "ci",
        label: "95% confidence intervals (in brackets)",
    },
];

/// The standard errors the table is built on.
const TABLE_SES: &[Opt] = &[
    Opt {
        value: "model",
        label: "The model's own",
    },
    Opt {
        value: "HC1",
        label: "Robust, HC1 (the usual \"robust\" correction)",
    },
    Opt {
        value: "HC3",
        label: "Robust, HC3 (better in small samples)",
    },
    Opt {
        value: "cluster",
        label: "Clustered on a variable (Stata's vce(cluster))",
    },
];

/// Most decimal places offered.
const MAX_DIGITS: u32 = 10;

/// The rows typed in the Rows box, one per line, as `label | value | value`:
/// the label and what to show under each model (none for a blank).
fn custom_rows(a: &Args) -> Vec<(String, Vec<String>)> {
    a.values
        .text("rows")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|line| {
            let mut parts = line.split('|').map(|p| p.trim().to_string());
            let label = parts.next().unwrap_or_default();
            (label, parts.collect())
        })
        .collect()
}

/// The lines typed in the Coefficients box, `term` or `term | label`: the
/// coefficients to show first, in that order, and what to call them.
fn coefficient_lines(a: &Args) -> Vec<(String, Option<String>)> {
    a.values
        .text("coefs")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|line| match line.split_once('|') {
            Some((term, label)) => {
                let label = label.trim();
                (
                    term.trim().to_string(),
                    (!label.is_empty()).then(|| label.to_string()),
                )
            }
            None => (line.to_string(), None),
        })
        .collect()
}

fn table_check(a: &Args) -> Vec<Problem> {
    let mut out = Vec::new();
    if a.choice("vcov") == "cluster" && a.expr("cluster").is_empty() {
        out.push(Problem::new(
            "cluster",
            "Type the name of the variable to cluster on.",
        ));
    }
    let mut listed: Vec<String> = Vec::new();
    for (term, _) in coefficient_lines(a) {
        if term.is_empty() {
            out.push(Problem::new(
                "coefs",
                "A line needs the coefficient's name before the |.",
            ));
        } else if listed.contains(&term) {
            out.push(Problem::new(
                "coefs",
                format!("{term} is listed more than once."),
            ));
        } else {
            listed.push(term);
        }
    }
    let models = 1 + other_models(a).len();
    for (label, values) in custom_rows(a) {
        if label.is_empty() {
            out.push(Problem::new(
                "rows",
                "A row needs a label before the first |.",
            ));
        } else if values.len() > models {
            out.push(Problem::new(
                "rows",
                format!(
                    "{label} has {} values for {models} model{}; give at most one per model.",
                    values.len(),
                    if models == 1 { "" } else { "s" }
                ),
            ));
        }
    }
    let mut seen = vec![a.ctx.dataset.as_str()];
    for name in other_models(a) {
        if seen.contains(&name) {
            out.push(Problem::new(
                "others",
                format!("{name} is listed more than once, or is this model."),
            ));
            break;
        }
        seen.push(name);
    }
    if !a
        .number("digits")
        .parse::<u32>()
        .is_ok_and(|d| d <= MAX_DIGITS)
    {
        out.push(Problem::new(
            "digits",
            format!("Type a whole number of decimal places, 0 to {MAX_DIGITS}."),
        ));
    }
    out
}

fn table_code(a: &Args, _: rcraft_rcodegen::dialog::Style) -> String {
    let mut names = vec![a.ctx.dataset.as_str()];
    names.extend(other_models(a));
    let list: Vec<String> = names
        .iter()
        .map(|n| format!("{} = {}", r_name(n), r_name(n)))
        .collect();
    let paren = a.choice("paren");
    let words = match paren {
        "statistic" => "t or z statistics",
        "p" => "p-values",
        "ci" => "95% confidence intervals",
        _ => "standard errors",
    };
    let robust = match a.choice("vcov") {
        kind @ ("HC1" | "HC3") => Some(kind),
        _ => None,
    };
    let enclosed = if paren == "ci" {
        "in brackets"
    } else {
        "in parentheses"
    };
    let stars = a.flag("stars");
    let clustered = a.choice("vcov") == "cluster";
    let cluster = a.expr("cluster");
    let shown: String = cluster
        .chars()
        .filter(|c| !matches!(c, '"' | '\\'))
        .collect();
    let mut note = match (robust, paren) {
        (None, "se") if clustered => {
            format!("Standard errors clustered on {shown} {enclosed}")
        }
        (None, _) if clustered => format!(
            "{} from standard errors clustered on {shown}, {enclosed}",
            capitalised(words)
        ),
        (None, _) => format!("{} {enclosed}", capitalised(words)),
        (Some(kind), "se") => format!("Robust ({kind}) standard errors {enclosed}"),
        (Some(kind), _) => format!(
            "{} from robust ({kind}) standard errors, {enclosed}",
            capitalised(words)
        ),
    };
    // each model's estimates, standard errors, degrees of freedom; robust
    // errors are the sandwich's for lm and glm, fixest's heteroskedasticity-
    // robust ones, plm's vcovHC (clustered on the unit), the sandwich for a Cox
    // or survreg model (refitted with robust = TRUE), and sandwich::sandwich for
    // polr and multinom; svyglm's are design-based already, and lme4 has none
    // clustered errors on the variable as the model's rows have it: sandwich's
    // vcovCL for lm; for glm the sandwich at the fitted values (vcovCL takes glm's
    // working weights from the last iteration, 3e-8 off). The factors are CR1
    // for lm (Stata's regress, vce(cluster): G / (G - 1) and
    // (N - 1) / (N - K)) and G / (G - 1) alone for glm (Stata's logit and
    // poisson); the number of clusters is kept for lm's t degrees of freedom
    let guard = match robust {
        None if clustered => format!(
            "if (!requireNamespace(\"sandwich\", quietly = TRUE)) \
             stop(\"clustered standard errors need the sandwich package; install it from Packages\")\n  \
             robust_vcov <- function(m) {{\n    \
             if (!inherits(m, \"lm\") || inherits(m, \"svyglm\")) stop(\"clustered standard errors \
             are offered for lm and glm models, not for \", class(m)[1], \" models\")\n    \
             cl <- stats::expand.model.frame(m, ~ {}, na.expand = FALSE)[[{}]]\n    \
             if (anyNA(cl)) stop(\"the cluster variable is missing in rows the model used\")\n    \
             V <- if (inherits(m, \"glm\")) {{\n      \
             X <- stats::model.matrix(m)\n      \
             de <- m$family$mu.eta(m$linear.predictors)\n      \
             va <- m$family$variance(m$fitted.values)\n      \
             bread <- solve(crossprod(X, (m$prior.weights * de^2 / va) * X))\n      \
             S <- X * (m$prior.weights * (m$y - m$fitted.values) * de / va)\n      \
             G <- length(unique(cl))\n      \
             bread %*% crossprod(rowsum(S, cl)) %*% bread * G / (G - 1)\n    \
             }} else sandwich::vcovCL(m, cluster = cl, type = \"HC1\", cadjust = TRUE)\n    \
             attr(V, \"clusters\") <- length(unique(cl))\n    \
             V\n  \
             }}\n  ",
            r_name(cluster),
            r_string(cluster)
        ),
        None => String::new(),
        Some(kind) => format!(
            "if (!requireNamespace(\"sandwich\", quietly = TRUE)) \
             stop(\"robust standard errors need the sandwich package; install it from Packages\")\n  \
             robust_vcov <- function(m) {{\n    \
             if (inherits(m, \"svyglm\")) stop(\"robust standard errors are not offered for a survey \
             model; its standard errors already follow the design\")\n    \
             if (inherits(m, \"merMod\")) stop(\"robust standard errors are not offered for a mixed model\")\n    \
             if (inherits(m, \"lm\")) sandwich::vcovHC(m, type = \"{kind}\")\n    \
             else if (inherits(m, \"fixest\")) {{\n      \
             if (\"{kind}\" != \"HC1\") stop(\"fixest has the HC1 robust errors only; choose HC1\")\n      \
             stats::vcov(m, vcov = \"hetero\")\n    \
             }} else if (inherits(m, \"plm\")) plm::vcovHC(m, type = \"{kind}\")\n    \
             else if (inherits(m, c(\"coxph\", \"survreg\"))) stats::vcov(stats::update(m, robust = TRUE))\n    \
             else if (inherits(m, \"polr\")) sandwich::sandwich(m)\n    \
             else if (inherits(m, \"multinom\")) {{\n      \
             X <- stats::model.matrix(m)\n      \
             y <- stats::model.response(stats::model.frame(m))\n      \
             P <- as.matrix(stats::fitted(m))\n      \
             if (ncol(P) == 1) P <- cbind(1 - P, P)\n      \
             Y <- outer(as.character(y), m$lev, \"==\") * 1\n      \
             S <- do.call(cbind, lapply(seq_len(ncol(P))[-1], function(j) (Y[, j] - P[, j]) * X))\n      \
             V <- stats::vcov(m)\n      \
             V %*% crossprod(S) %*% V\n    \
             }}\n    \
             else stop(\"robust standard errors are not offered for \", class(m)[1], \" models\")\n  \
             }}\n  "
        ),
    };
    let errors = match robust {
        None if clustered => "V <- robust_vcov(m)\n    \
                              se <- sqrt(diag(as.matrix(V)))[names(est)]"
            .to_string(),
        None => "se <- sqrt(diag(as.matrix(stats::vcov(m))))[names(est)]".to_string(),
        Some(_) => "se <- sqrt(diag(as.matrix(robust_vcov(m))))[names(est)]".to_string(),
    };
    // Stata's t tests after regress, vce(cluster) take G - 1 degrees of freedom
    let cluster_df = if clustered {
        "if (!inherits(m, \"glm\")) df <- attr(V, \"clusters\") - 1\n    "
    } else {
        ""
    };
    let below = match paren {
        "statistic" => "paste0(\"(\", fmt(stat), \")\")",
        "p" => "paste0(\"(\", fmt(p), \")\")",
        "ci" => {
            "paste0(\"[\", fmt(f$est - stats::qt(0.975, f$df) * f$se), \", \", \
             fmt(f$est + stats::qt(0.975, f$df) * f$se), \"]\")"
        }
        _ => "paste0(\"(\", fmt(f$se), \")\")",
    };
    if stars {
        note.push_str("; * p < 0.05, ** p < 0.01, *** p < 0.001");
    }
    let star = if stars {
        "ifelse(p < 0.001, \"***\", ifelse(p < 0.01, \"**\", ifelse(p < 0.05, \"*\", \"\")))"
    } else {
        "rep(\"\", length(p))"
    };
    // the statistics a class has are shown; blank where it has none
    let mut stats: Vec<&str> = Vec::new();
    if a.flag("n") {
        stats.push(
            "    Observations = vapply(models, function(m) tryCatch(as.character(\
             if (inherits(m, \"coxph\")) m$n else stats::nobs(m)), error = function(e) \"\"), \"\")",
        );
    }
    if a.flag("r2") {
        // lm, fixest and plm have an R-squared; a glm, a survey model and the
        // rest have none, and are left blank
        stats.push("    `R-squared` = vapply(models, r2, \"\", adjusted = FALSE)");
        stats.push("    `Adjusted R-squared` = vapply(models, r2, \"\", adjusted = TRUE)");
    }
    if a.flag("ic") {
        stats.push("    AIC = vapply(models, one, \"\", stats::AIC)");
        stats.push("    BIC = vapply(models, one, \"\", stats::BIC)");
    }
    if a.flag("ll") {
        stats.push("    `Log-likelihood` = vapply(models, one, \"\", stats::logLik)");
    }
    let foot = if stats.is_empty() {
        String::new()
    } else {
        format!(
            "  extra <- list(\n{}\n  )\n  \
             fit <- data.frame(term = names(extra), do.call(rbind, extra), check.names = FALSE, \
             row.names = NULL)\n  \
             names(fit) <- names(out)\n  \
             out <- rbind(out, fit)\n",
            stats.join(",\n")
        )
    };
    // the coefficients the user listed come first, in that order, under the
    // labels typed; the rest follow as they are
    let listed = coefficient_lines(a);
    let order_block = if listed.is_empty() {
        "shown <- terms\n  ".to_string()
    } else {
        let keys: Vec<String> = listed.iter().map(|(t, _)| r_string(t)).collect();
        let named: Vec<&(String, Option<String>)> =
            listed.iter().filter(|(_, l)| l.is_some()).collect();
        let label_keys: Vec<String> = named.iter().map(|(t, _)| r_string(t)).collect();
        let label_values: Vec<String> = named
            .iter()
            .map(|(_, l)| r_string(l.as_deref().unwrap_or_default()))
            .collect();
        format!(
            "keep <- c({})\n  terms <- c(intersect(keep, terms), setdiff(terms, keep))\n  \
             labels <- stats::setNames(c({}), c({}))\n  \
             shown <- unname(ifelse(terms %in% names(labels), labels[terms], terms))\n  ",
            keys.join(", "),
            label_values.join(", "),
            label_keys.join(", ")
        )
    };
    // the user's own rows, under the statistics
    let custom = custom_rows(a);
    let custom_block = if custom.is_empty() {
        String::new()
    } else {
        let rows: Vec<String> = custom
            .iter()
            .map(|(label, values)| {
                let mut cells = vec![r_string(label)];
                cells.extend(values.iter().map(|v| r_string(v)));
                format!("c({})", cells.join(", "))
            })
            .collect();
        format!(
            "  custom <- list({})\n  \
             custom <- do.call(rbind, lapply(custom, function(r) \
             c(r, rep(\"\", length(models) + 1 - length(r)))))\n  \
             custom <- as.data.frame(custom, stringsAsFactors = FALSE)\n  \
             names(custom) <- names(out)\n  \
             out <- rbind(out, custom)\n",
            rows.join(", ")
        )
    };
    let call = format!(
        "(function(models, digits) {{\n  \
         known <- c(\"lm\", \"glm\", \"fixest\", \"plm\", \"coxph\", \"survreg\", \"svyglm\", \"merMod\", \
         \"polr\", \"multinom\")\n  \
         ok <- vapply(models, function(m) inherits(m, known), logical(1))\n  \
         if (!all(ok)) stop(\"the table takes lm, glm, fixest, plm, coxph, survreg, svyglm, lme4, \
         polr and multinom models; not: \", paste(names(models)[!ok], collapse = \", \"))\n  \
         {guard}fmt <- function(x) ifelse(is.finite(x), formatC(x, format = \"f\", digits = digits), \"\")\n  \
         one <- function(m, f) if (inherits(m, \"svyglm\")) \"\" else \
         tryCatch({{ v <- as.numeric(f(m)); if (length(v) == 1) fmt(v) else \"\" }}, \
         error = function(e) \"\")\n  \
         r2 <- function(m, adjusted) {{\n    \
         if (inherits(m, \"svyglm\") || inherits(m, \"glm\")) \"\"\n    \
         else if (inherits(m, \"lm\")) fmt(if (adjusted) stats::summary.lm(m)$adj.r.squared else stats::summary.lm(m)$r.squared)\n    \
         else if (inherits(m, \"fixest\")) fmt(as.numeric(fixest::r2(m, if (adjusted) \"ar2\" else \"r2\")))\n    \
         else if (inherits(m, \"plm\")) fmt(unname(summary(m)$r.squared[if (adjusted) 2 else 1]))\n    \
         else \"\"\n  \
         }}\n  \
         fit_of <- function(m) {{\n    \
         est <- if (inherits(m, \"merMod\")) lme4::fixef(m) \
         else if (inherits(m, \"multinom\") && is.matrix(stats::coef(m))) {{\n      \
         cm <- stats::coef(m)\n      \
         stats::setNames(as.vector(t(cm)), as.vector(t(outer(rownames(cm), colnames(cm), paste, sep = \":\"))))\n    \
         }} else stats::coef(m)\n    \
         est <- est[!is.na(est)]\n    \
         {errors}\n    \
         df <- if (inherits(m, \"glm\")) {{\n      \
         if (m$family$family %in% c(\"binomial\", \"poisson\")) Inf else m$df.residual\n    \
         }} else if (inherits(m, c(\"lm\", \"plm\"))) stats::df.residual(m) else Inf\n    \
         {cluster_df}list(est = est, se = se, df = df)\n  \
         }}\n  \
         fits <- lapply(models, fit_of)\n  \
         terms <- unique(unlist(lapply(fits, function(f) names(f$est))))\n  \
         {order_block}\
         cells <- vapply(fits, function(f) {{\n    \
         stat <- f$est / f$se\n    \
         p <- 2 * stats::pt(-abs(stat), f$df)\n    \
         out <- rep(\"\", 2 * length(terms))\n    \
         i <- match(names(f$est), terms)\n    \
         out[2 * i - 1] <- paste0(fmt(f$est), {star})\n    \
         out[2 * i] <- {below}\n    \
         out\n  \
         }}, character(2 * length(terms)))\n  \
         out <- data.frame(term = as.vector(rbind(shown, \"\")), \
         matrix(cells, ncol = length(models), dimnames = list(NULL, names(models))), \
         check.names = FALSE, row.names = NULL)\n\
         {foot}{custom_block}  \
         names(out)[1] <- \" \"\n  \
         cat(\"{note}\\n\")\n  \
         attr(out, \"note\") <- \"{note}\"\n  \
         out\n}})(list({}), {})",
        list.join(", "),
        a.number("digits"),
    );
    let to_report = |value: &str| {
        add_part(&format!(
            "list(kind = \"table\", title = \"\", value = {value})"
        ))
    };
    match (a.name_text("save").is_empty(), a.flag("report")) {
        (true, false) => call,
        (true, true) => format!(
            "local({{\n  tab <- {call}\n  {}\n  tab\n}})",
            to_report("tab").replace('\n', "\n  ")
        ),
        (false, report) => {
            let save = a.name("save");
            let add = if report {
                format!("\n{}", to_report(&save))
            } else {
                String::new()
            };
            format!("{save} <- {call}{add}\n{save}")
        }
    }
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

pub const MODEL_TABLE: Spec = Spec {
    entry: "Model table",
    menu: "Objects > Model > Model table",
    about: "Put this model and others side by side in one table: each coefficient with its \
            stars and, below it, its standard error (or statistic, p-value or 95% interval), \
            the model's own or robust, then the number of rows, R-squared, AIC and BIC, then \
            any extra rows you type. The table copies into Word or Excel from Results, and can \
            go into the report. Models of different kinds can share a table: lm, glm, fixest, \
            plm, coxph, survreg, svyglm, lme4, polr and multinom; coefficients come from the \
            model and standard errors from its covariance matrix (robust ones for lm and glm \
            only), and a statistic a class does not have is left blank. P-values use the t \
            distribution for linear models (and plm), the normal for the others.",
    widgets: &[
        Widget::Text {
            id: "others",
            label: "Other models",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "Optional: names of models in the workspace, separated by commas. This model \
                   is the first column.",
        },
        Widget::Choice {
            id: "paren",
            label: "In parentheses",
            options: PARENS,
            default: "se",
            hint: "Intervals use the t distribution for linear models and the normal for \
                   generalized linear models.",
        },
        Widget::Choice {
            id: "vcov",
            label: "Standard errors",
            options: TABLE_SES,
            default: "model",
            hint: "Robust ones need the sandwich package; the stars, statistics, p-values and \
                   intervals are then worked out from them. lm and glm use the HC type chosen; \
                   plm uses it too (clustered on the unit); fixest has HC1 only; a Cox, survreg, \
                   polr or multinom model uses the plain sandwich (no HC adjustment); survey \
                   and mixed models have none and are refused.",
        },
        Widget::Text {
            id: "cluster",
            label: "Cluster variable",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "With clustered errors: a column of the data the models were fitted on. lm \
                   models get Stata's regress, vce(cluster) errors (CR1: G / (G - 1) times \
                   (N - 1) / (N - K)) with t on G - 1 degrees of freedom; glm models Stata's \
                   logit or poisson ones (G / (G - 1)); other classes are refused.",
        },
        Widget::Check {
            id: "stars",
            label: "Stars for p < 0.05, 0.01 and 0.001",
            default: true,
            hint: "",
        },
        Widget::Text {
            id: "digits",
            label: "Decimal places",
            default: TextDefault::Fixed("3"),
            rule: TextRule::Number,
            hint: "",
        },
        Widget::Check {
            id: "n",
            label: "Number of observations",
            default: true,
            hint: "",
        },
        Widget::Check {
            id: "r2",
            label: "R-squared and adjusted R-squared (lm, fixest, plm)",
            default: true,
            hint: "",
        },
        Widget::Check {
            id: "ic",
            label: "AIC and BIC",
            default: true,
            hint: "",
        },
        Widget::Check {
            id: "ll",
            label: "Log-likelihood",
            default: false,
            hint: "",
        },
        Widget::Text {
            id: "coefs",
            label: "Coefficient order and labels",
            default: TextDefault::Empty,
            rule: TextRule::Lines,
            hint: "Optional, one coefficient per line: its name as the table shows it, then | and \
                   the label to show, such as age | Age in years. Those listed come first, in \
                   this order; the rest follow. A multinomial model's names are outcome:term.",
        },
        Widget::Text {
            id: "rows",
            label: "Extra rows",
            default: TextDefault::Empty,
            rule: TextRule::Lines,
            hint: "Optional, one row per line, written label | value for the first model | value \
                   for the next, such as Controls | No | Yes. They go under the statistics; a \
                   missing value is left blank.",
        },
        Widget::Text {
            id: "save",
            label: "Also save the table as",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "Optional: a name for the table, so later commands can use it.",
        },
        Widget::Check {
            id: "report",
            label: "Also add it to the report",
            default: false,
            hint: "Reports > Save report writes the report as a Word document or a web page.",
        },
    ],
    needs: &[],
    styles: BASE,
    check: table_check,
    code: table_code,
};

/// The Reports dialogs that work on a fitted model; they are offered in the
/// Objects pane's Model menu with the post-estimation ones.
pub const MODEL_REPORTS: &[&Spec] = &[&MODEL_TABLE];

// ---- Export table (P7.2) ----

/// The kinds of file a table is written as, by the file name's ending.
const TABLE_FILES: &[(&str, &str)] = &[
    (".html", "a web page"),
    (".htm", "a web page"),
    (".docx", "a Word document"),
    (".rtf", "a Word document (RTF, which Word opens)"),
    (".tex", "LaTeX"),
    (".xlsx", "an Excel workbook"),
    (".md", "Markdown"),
];

fn table_file_kind(path: &str) -> Option<&'static str> {
    let lower = path.to_ascii_lowercase();
    TABLE_FILES
        .iter()
        .find(|(end, _)| lower.ends_with(end))
        .map(|(end, _)| *end)
}

fn export_check(a: &Args) -> Vec<Problem> {
    let file = a.name_text("file");
    // an empty box is the file box's own check (it is a save path)
    if file.is_empty() {
        Vec::new()
    } else if table_file_kind(file).is_none() {
        vec![Problem::new(
            "file",
            "End the file name in .docx (Word), .html, .rtf, .tex, .xlsx or .md.",
        )]
    } else {
        Vec::new()
    }
}

fn export_code(a: &Args, _: rcraft_rcodegen::dialog::Style) -> String {
    let path_text = a.name_text("file").replace('\\', "/");
    let path = rcraft_rcodegen::r_string(&path_text);
    let title = a.values.text("title").trim().to_string();
    let guard = if a.flag("replace") {
        String::new()
    } else {
        format!(
            "  if (file.exists(path)) stop({})\n",
            rcraft_rcodegen::r_string("the file already exists; tick Replace to write over it")
        )
    };
    let write = match table_file_kind(&path_text).unwrap_or(".html") {
        ".xlsx" => {
            let head = if title.is_empty() {
                String::new()
            } else {
                format!(
                    "  wb$add_data(x = {}, start_row = 1, col_names = FALSE)\n",
                    rcraft_rcodegen::r_string(&title)
                )
            };
            let first = if title.is_empty() { 1 } else { 3 };
            format!(
                "  wb <- openxlsx2::wb_workbook()\n  wb$add_worksheet(\"Table\")\n{head}  \
                 wb$add_data(x = tab, start_row = {first})\n  \
                 if (!is.null(note)) wb$add_data(x = note, start_row = {first} + nrow(tab) + 2, \
                 col_names = FALSE)\n  \
                 wb$save(path)\n"
            )
        }
        ".docx" => {
            let head = if title.is_empty() {
                String::new()
            } else {
                format!(
                    "  ft <- flextable::add_header_lines(ft, {})
",
                    rcraft_rcodegen::r_string(&title)
                )
            };
            format!(
                "  if (requireNamespace(\"webr\", quietly = TRUE)) for (pkg in c(\"zip\", \"xml2\")) loadNamespace(pkg)
  ft <- flextable::flextable(tab)
{head}                   if (!is.null(note)) ft <- flextable::add_footer_lines(ft, note)
                   ft <- flextable::autofit(ft)
                   flextable::save_as_docx(ft, path = path)
"
            )
        }
        ".md" => {
            let head = if title.is_empty() {
                String::new()
            } else {
                format!("{}, \"\", ", rcraft_rcodegen::r_string(&title))
            };
            format!(
                "  cell <- function(x) gsub(\"|\", \"\\\\|\", ifelse(is.na(x), \"\", as.character(x)), fixed = TRUE)\n  \
                 row <- function(x) paste0(\"| \", paste(cell(x), collapse = \" | \"), \" |\")\n  \
                 body <- vapply(seq_len(nrow(tab)), function(i) row(unlist(tab[i, ], use.names = FALSE)), \"\")\n  \
                 writeLines(c({head}row(names(tab)), paste0(\"|\", strrep(\"---|\", ncol(tab))), body, \
                 if (!is.null(note)) c(\"\", note)), path)\n"
            )
        }
        _ => {
            let head = if title.is_empty() {
                String::new()
            } else {
                format!(
                    "  g <- gt::tab_header(g, title = {})\n",
                    rcraft_rcodegen::r_string(&title)
                )
            };
            format!(
                "  g <- gt::gt(tab)\n{head}  \
                 if (!is.null(note)) g <- gt::tab_source_note(g, note)\n  \
                 gt::gtsave(g, path)\n"
            )
        }
    };
    format!(
        "local({{\n  tab <- {}\n  \
         stopifnot(\"only a data frame can be written as a table\" = is.data.frame(tab))\n  \
         path <- {path}\n{guard}  \
         note <- attr(tab, \"note\")\n{write}  \
         if (!isTRUE(file.size(path) > 0)) stop(\"R wrote no file; check that the folder exists and can be written to\")\n  \
         cat(\"Wrote \", path, \"\\n\", sep = \"\")\n}})",
        a.data()
    )
}

pub const EXPORT_TABLE: Spec = Spec {
    entry: "Export table",
    menu: "Objects > Export table",
    about: "Write this data frame (a Model table, say) to a file as a formatted table: a web page \
            (.html), a Word document (.docx), rich text (.rtf), LaTeX (.tex), an Excel workbook (.xlsx) \
            or Markdown (.md), chosen by the file name's ending. A Model table's note goes \
            below it.",
    widgets: &[
        Widget::Text {
            id: "file",
            label: "File",
            default: TextDefault::Empty,
            rule: TextRule::SavePath,
            hint: "Its ending chooses the kind: .docx, .html, .rtf, .tex, .xlsx or .md.",
        },
        Widget::Text {
            id: "title",
            label: "Title",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "Optional: a line above the table.",
        },
        Widget::Check {
            id: "replace",
            label: "Replace the file if it is already there",
            default: false,
            hint: "Left unticked, nothing is written when the file exists.",
        },
    ],
    needs: &["gt", "openxlsx2", "flextable", "officer"],
    styles: BASE,
    check: export_check,
    code: export_code,
};

/// The Reports dialogs that work on a data frame in the Objects pane.
pub const TABLE_REPORTS: &[&Spec] = &[&EXPORT_TABLE, &ADD_TABLE];

// ---- The session report (P7.2): tables, plots and text gathered into one document ----

/// R that gives the report so far (an empty list if there is none yet).
const REPORT_SO_FAR: &str =
    "if (exists(\"rcraft_report\", envir = globalenv(), inherits = FALSE)) \
     get(\"rcraft_report\", envir = globalenv()) else list()";

/// R that adds `part` (an R expression for a list) to the report and says how
/// many parts it has.
fn add_part(part: &str) -> String {
    format!(
        "assign(\"rcraft_report\", c({REPORT_SO_FAR}, list({part})), envir = globalenv())\n\
         cat(\"The report has \", length(rcraft_report), \" part\", \
         if (length(rcraft_report) == 1) \"\" else \"s\", \". Reports > Save report writes it.\\n\", sep = \"\")"
    )
}

fn part_title(a: &Args) -> String {
    rcraft_rcodegen::r_string(a.values.text("title").trim())
}

const PART_TITLE: Widget = Widget::Text {
    id: "title",
    label: "Heading",
    default: TextDefault::Empty,
    rule: TextRule::Any,
    hint: "Optional: a heading above it in the report.",
};

pub const ADD_TABLE: Spec = Spec {
    entry: "Add table to report",
    menu: "Objects > Add table to report",
    about: "Add this data frame (a Model table, say) to the session's report, as it is now; \
            Reports > Save report writes the report as a Word document or a web page.",
    widgets: &[PART_TITLE],
    needs: &[],
    styles: BASE,
    check: |_| Vec::new(),
    code: |a, _| {
        format!(
            "stopifnot(\"only a data frame can go in the report as a table\" = is.data.frame({d}))\n{}",
            add_part(&format!(
                "list(kind = \"table\", title = {}, value = {d})",
                part_title(a),
                d = a.data()
            )),
            d = a.data()
        )
    },
};

pub const ADD_PLOT: Spec = Spec {
    entry: "Add plot to report",
    menu: "Reports > Add plot to report",
    about: "Add a plot to the session's report: the newest one, or one named in the Graph tab. \
            It is drawn again at the size given when the report is saved.",
    widgets: &[
        Widget::Text {
            id: "plot",
            label: "Plot",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "The plot's file name in the Graph tab. Empty: the newest plot.",
        },
        PART_TITLE,
        Widget::Text {
            id: "width",
            label: "Width (inches)",
            default: TextDefault::Fixed("6"),
            rule: TextRule::Number,
            hint: "",
        },
        Widget::Text {
            id: "height",
            label: "Height (inches)",
            default: TextDefault::Fixed("4"),
            rule: TextRule::Number,
            hint: "",
        },
    ],
    needs: &[],
    styles: BASE,
    check: |a| {
        let ok = |id: &str| {
            a.number(id)
                .parse::<f64>()
                .is_ok_and(|v| (0.5..=20.0).contains(&v))
        };
        let mut out = Vec::new();
        for id in ["width", "height"] {
            if !ok(id) {
                out.push(Problem::new(id, "Type a size from 0.5 to 20 inches."));
            }
        }
        out
    },
    code: |a, _| {
        let lookup = if a.name_text("plot").is_empty() {
            "if (length(plots)) plots[[length(plots)]]".to_string()
        } else {
            format!(
                "plots[[{}]]",
                rcraft_rcodegen::r_string(a.name_text("plot"))
            )
        };
        format!(
            "local({{\n  plots <- getOption(\"rcraft.plots\")\n  rec <- {lookup}\n  \
             if (is.null(rec)) stop(\"that plot is no longer kept; draw it again, then add it\")\n  \
             {}\n}})",
            add_part(&format!(
                "list(kind = \"plot\", title = {}, value = rec, width = {}, height = {})",
                part_title(a),
                a.number("width"),
                a.number("height")
            ))
            .replace('\n', "\n  ")
        )
    },
};

pub const ADD_TEXT: Spec = Spec {
    entry: "Add text to report",
    menu: "Reports > Add text to report",
    about:
        "Add text, under an optional heading, to the session's report. A blank line starts a new \
            paragraph.",
    widgets: &[
        PART_TITLE,
        Widget::Text {
            id: "text",
            label: "Text",
            default: TextDefault::Empty,
            rule: TextRule::Lines,
            hint: "A blank line starts a new paragraph.",
        },
    ],
    needs: &[],
    styles: BASE,
    check: |a| {
        if a.values.text("text").trim().is_empty() && a.values.text("title").trim().is_empty() {
            vec![Problem::new(
                "text",
                "Type the text, or at least a heading.",
            )]
        } else {
            Vec::new()
        }
    },
    code: |a, _| {
        add_part(&format!(
            "list(kind = \"text\", title = {}, value = {})",
            part_title(a),
            rcraft_rcodegen::r_string(a.values.text("text").trim())
        ))
    },
};

pub const REPORT_CONTENTS: Spec = Spec {
    entry: "Report contents",
    menu: "Reports > Report contents",
    about: "List what is in the session's report so far, in order.",
    widgets: &[],
    needs: &[],
    styles: BASE,
    check: |_| Vec::new(),
    code: |_, _| {
        format!(
            "local({{\n  rep <- {REPORT_SO_FAR}\n  \
             if (!length(rep)) cat(\"The report is empty.\\n\") else \
             print(data.frame(part = seq_along(rep), kind = vapply(rep, `[[`, \"\", \"kind\"), \
             heading = vapply(rep, `[[`, \"\", \"title\")), row.names = FALSE)\n}})"
        )
    },
};

pub const CLEAR_REPORT: Spec = Spec {
    entry: "Clear report",
    menu: "Reports > Clear report",
    about: "Start the session's report again, empty. Files already saved are not touched.",
    widgets: &[],
    needs: &[],
    styles: BASE,
    check: |_| Vec::new(),
    code: |_, _| {
        "if (exists(\"rcraft_report\", envir = globalenv(), inherits = FALSE)) \
         rm(\"rcraft_report\", envir = globalenv())\ncat(\"The report is empty.\\n\")"
            .to_string()
    },
};

fn save_report_check(a: &Args) -> Vec<Problem> {
    let file = a.name_text("file").to_ascii_lowercase();
    if file.is_empty() {
        vec![Problem::new("file", "Type where to write the report.")]
    } else if !(file.ends_with(".docx") || file.ends_with(".html") || file.ends_with(".htm")) {
        vec![Problem::new(
            "file",
            "End the file name in .docx (Word) or .html.",
        )]
    } else {
        Vec::new()
    }
}

fn save_report_code(a: &Args, _: rcraft_rcodegen::dialog::Style) -> String {
    let path_text = a.name_text("file").replace('\\', "/");
    let path = rcraft_rcodegen::r_string(&path_text);
    let title = a.values.text("title").trim().to_string();
    let guard = if a.flag("replace") {
        String::new()
    } else {
        format!(
            "  if (file.exists(path)) stop({})\n",
            rcraft_rcodegen::r_string("the file already exists; tick Replace to write over it")
        )
    };
    let draw = "    png_of <- function(p, f) {\n      before <- grDevices::dev.cur()\n      \
                grDevices::png(f, width = p$width, height = p$height, units = \"in\", res = 150)\n      \
                opened <- grDevices::dev.cur()\n      \
                if (opened == before) stop(\"R could not open a file to draw the plot in\")\n      \
                on.exit(grDevices::dev.off(opened))\n      grDevices::replayPlot(p$value)\n    }\n";
    let body = if path_text.to_ascii_lowercase().ends_with(".docx") {
        let head = if title.is_empty() {
            String::new()
        } else {
            format!(
                "  doc <- officer::body_add_par(doc, {}, style = \"heading 1\")\n",
                rcraft_rcodegen::r_string(&title)
            )
        };
        format!(
            "  doc <- officer::read_docx()\n{head}{draw}  \
             for (p in rep) {{\n    \
             if (nzchar(p$title)) doc <- officer::body_add_par(doc, p$title, style = \"heading 2\")\n    \
             if (p$kind == \"text\") for (t in trimws(strsplit(p$value, \"\\n[ \\t]*\\n\")[[1]])) if (nzchar(t)) doc <- officer::body_add_par(doc, t, style = \"Normal\")\n    \
             if (p$kind == \"table\") {{\n      ft <- flextable::autofit(flextable::flextable(p$value))\n      \
             if (!is.null(attr(p$value, \"note\"))) ft <- flextable::add_footer_lines(ft, attr(p$value, \"note\"))\n      \
             doc <- flextable::body_add_flextable(doc, ft)\n    }}\n    \
             if (p$kind == \"plot\") {{\n      f <- tempfile(fileext = \".png\")\n      png_of(p, f)\n      \
             doc <- officer::body_add_img(doc, f, width = p$width, height = p$height)\n    }}\n  }}\n  \
             print(doc, target = path)\n"
        )
    } else {
        let head = if title.is_empty() {
            String::new()
        } else {
            format!(
                "  out <- c(out, paste0(\"<h1>\", esc({}), \"</h1>\"))\n",
                rcraft_rcodegen::r_string(&title)
            )
        };
        format!(
            "  esc <- function(x) {{ x <- gsub(\"&\", \"&amp;\", x, fixed = TRUE); \
             x <- gsub(\"<\", \"&lt;\", x, fixed = TRUE); gsub(\">\", \"&gt;\", x, fixed = TRUE) }}\n  \
             images <- paste0(tools::file_path_sans_ext(path), \"_files\")\n  \
             out <- c(\"<!DOCTYPE html>\", \"<html><head><meta charset=\\\"utf-8\\\"><title>\", \
             esc({}), \"</title></head><body>\")\n{head}{draw}  \
             n <- 0\n  \
             for (p in rep) {{\n    \
             if (nzchar(p$title)) out <- c(out, paste0(\"<h2>\", esc(p$title), \"</h2>\"))\n    \
             if (p$kind == \"text\") for (t in trimws(strsplit(p$value, \"\\n[ \\t]*\\n\")[[1]])) if (nzchar(t)) out <- c(out, paste0(\"<p>\", esc(t), \"</p>\"))\n    \
             if (p$kind == \"table\") {{\n      g <- gt::gt(p$value)\n      \
             if (!is.null(attr(p$value, \"note\"))) g <- gt::tab_source_note(g, attr(p$value, \"note\"))\n      \
             out <- c(out, as.character(gt::as_raw_html(g)))\n    }}\n    \
             if (p$kind == \"plot\") {{\n      n <- n + 1\n      dir.create(images, showWarnings = FALSE)\n      \
             f <- file.path(images, sprintf(\"plot%d.png\", n))\n      png_of(p, f)\n      \
             out <- c(out, sprintf(\"<p><img src=\\\"%s/%s\\\" width=\\\"%d\\\"></p>\", \
             basename(images), basename(f), round(p$width * 96)))\n    }}\n  }}\n  \
             writeLines(c(out, \"</body></html>\"), path, useBytes = TRUE)\n",
            rcraft_rcodegen::r_string(if title.is_empty() { "Report" } else { &title })
        )
    };
    format!(
        "local({{\n  rep <- {REPORT_SO_FAR}\n  \
         if (!length(rep)) stop(\"the report is empty; add a table, a plot or text first\")\n  \
         path <- {path}\n{guard}{body}  \
         if (!isTRUE(file.size(path) > 0)) stop(\"R wrote no file; check that the folder exists and can be written to\")\n  \
         cat(\"Wrote the report (\", length(rep), \" part\", if (length(rep) == 1) \"\" else \"s\", \") to \", path, \"\\n\", sep = \"\")\n}})"
    )
}

pub const SAVE_REPORT: Spec = Spec {
    entry: "Save report",
    menu: "Reports > Save report",
    about: "Write the session's report, its tables, plots and text in the order they were \
            added, as a Word document (.docx) or a web page (.html, its plots in a folder beside \
            it).",
    widgets: &[
        Widget::Text {
            id: "file",
            label: "File",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "End it in .docx or .html.",
        },
        Widget::Text {
            id: "title",
            label: "Title",
            default: TextDefault::Empty,
            rule: TextRule::Any,
            hint: "Optional: a title at the top.",
        },
        Widget::Check {
            id: "replace",
            label: "Replace the file if it is already there",
            default: false,
            hint: "",
        },
    ],
    needs: &["gt", "flextable", "officer"],
    styles: BASE,
    check: save_report_check,
    code: save_report_code,
};

/// The Reports menu's dialogs, in menu order. They need no data frame.
pub const REPORT_SPECS: &[&Spec] = &[
    &ADD_TEXT,
    &ADD_PLOT,
    &REPORT_CONTENTS,
    &SAVE_REPORT,
    &CLEAR_REPORT,
];

#[cfg(test)]
mod tests {
    use super::*;
    use rcraft_rcodegen::dialog::{Context, Style, Values};

    fn make(
        model: &str,
        set: &[(&str, &str)],
        flags: &[(&str, bool)],
    ) -> Result<String, Vec<Problem>> {
        let c = Context {
            dataset: model.into(),
            frames: Vec::new(),
            columns: Vec::new(),
        };
        let mut v: Values = MODEL_TABLE.defaults(&c);
        for (id, text) in set {
            v.set_text(id, *text);
        }
        for (id, on) in flags {
            v.set_flag(id, *on);
        }
        MODEL_TABLE.generate(&c, &v, Style::Base)
    }

    #[test]
    fn one_model_or_several_with_the_choices_made() {
        let one = make("fit", &[], &[]).unwrap_or_default();
        assert!(one.ends_with("})(list(fit = fit), 3)"), "{one}");
        assert!(
            one.contains("se <- sqrt(diag(as.matrix(stats::vcov(m))))")
                && one.contains("fmt(f$se)"),
            "{one}"
        );
        assert!(
            one.contains("Standard errors in parentheses; * p < 0.05"),
            "{one}"
        );
        assert!(
            one.contains("Observations = ") && one.contains("AIC = "),
            "{one}"
        );
        assert!(!one.contains("Log-likelihood"), "{one}");

        let two = make(
            "my fit",
            &[
                ("others", "m2, m3"),
                ("paren", "p"),
                ("digits", "2"),
                ("save", "tab"),
            ],
            &[
                ("stars", false),
                ("n", false),
                ("r2", false),
                ("ic", false),
                ("ll", true),
            ],
        )
        .unwrap_or_default();
        assert!(two.starts_with("tab <- (function(models, digits)"), "{two}");
        assert!(
            two.contains("})(list(`my fit` = `my fit`, m2 = m2, m3 = m3), 2)\ntab"),
            "{two}"
        );
        assert!(
            two.contains("p <- 2 * stats::pt(-abs(stat), f$df)")
                && two.contains("fmt(p)")
                && two.contains("P-values in parentheses\\n"),
            "{two}"
        );
        assert!(!two.contains("***") && !two.contains("AIC ="), "{two}");
        assert!(two.contains("`Log-likelihood` = "), "{two}");

        // nothing below the coefficients: no rows to add
        let bare =
            make("fit", &[], &[("n", false), ("r2", false), ("ic", false)]).unwrap_or_default();
        assert!(!bare.contains("extra <- list("), "{bare}");
    }

    #[test]
    fn extra_rows_go_under_the_statistics_and_are_checked() {
        let code = make(
            "fit",
            &[
                ("others", "m2"),
                ("rows", "Controls | No | Yes\nCluster | state\n\n"),
            ],
            &[],
        )
        .unwrap_or_default();
        // after the statistics block, before the first column is named
        let at_stats = code.find("out <- rbind(out, fit)").unwrap_or(usize::MAX);
        let at_rows = code
            .find("custom <- list(c(\"Controls\", \"No\", \"Yes\"), c(\"Cluster\", \"state\"))")
            .unwrap_or(0);
        assert!(at_stats < at_rows, "{code}");
        assert!(code.contains("out <- rbind(out, custom)"), "{code}");
        // more values than models, and a row with no label
        for rows in ["Controls | No | Yes | Maybe", " | No"] {
            let made = make("fit", &[("others", "m2"), ("rows", rows)], &[]);
            let problems = made.err().unwrap_or_default();
            assert!(problems.iter().any(|p| p.widget == "rows"), "{rows}");
        }
        // no rows, nothing added
        assert!(!make("fit", &[], &[])
            .unwrap_or_default()
            .contains("custom <- "));
    }

    #[test]
    fn a_table_is_written_as_its_file_ending_says() {
        let c = Context {
            dataset: "tab".into(),
            frames: Vec::new(),
            columns: Vec::new(),
        };
        let code = |file: &str, title: &str| {
            let mut v: Values = EXPORT_TABLE.defaults(&c);
            v.set_text("file", file);
            v.set_text("title", title);
            EXPORT_TABLE.generate(&c, &v, Style::Base)
        };
        let html = code(r"C:\out\t.HTML", "").unwrap_or_default();
        assert!(html.contains("path <- \"C:/out/t.HTML\""), "{html}");
        assert!(
            html.contains("gt::gtsave(g, path)") && html.contains("if (file.exists(path)) stop("),
            "{html}"
        );
        assert!(code("t.rtf", "Table 1")
            .unwrap_or_default()
            .contains("gt::tab_header(g, title = \"Table 1\")"));
        assert!(code("t.tex", "").unwrap_or_default().contains("gt::gtsave"));
        let xlsx = code("t.xlsx", "Table 1").unwrap_or_default();
        assert!(
            xlsx.contains("openxlsx2::wb_workbook()") && xlsx.contains("start_row = 3"),
            "{xlsx}"
        );
        let md = code("t.md", "").unwrap_or_default();
        assert!(md.contains("writeLines(c(row(names(tab))"), "{md}");
        let docx = code("t.docx", "Table 1").unwrap_or_default();
        assert!(
            docx.contains("flextable::save_as_docx(ft, path = path)")
                && docx.contains("flextable::add_header_lines(ft, \"Table 1\")"),
            "{docx}"
        );
        for bad in ["", "t.doc", "t.csv"] {
            assert!(code(bad, "").is_err(), "{bad}");
        }
    }

    #[test]
    fn names_listed_twice_and_odd_decimal_places_are_refused() {
        let problems = |set: &[(&str, &str)]| match make("fit", set, &[]) {
            Ok(_) => Vec::new(),
            Err(p) => p.into_iter().map(|p| p.message).collect(),
        };
        assert!(problems(&[("others", "fit")])[0].contains("listed more than once"));
        assert!(problems(&[("others", "a, a")])[0].contains("listed more than once"));
        assert!(problems(&[("digits", "11")])[0].contains("decimal places"));
        assert!(problems(&[("digits", "1.5")])[0].contains("decimal places"));
        assert!(problems(&[("others", "a, b"), ("digits", "0")]).is_empty());
    }
}
