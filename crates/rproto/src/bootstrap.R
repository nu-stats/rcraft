# RCraft session loop. Started as: Rscript --vanilla bootstrap.R <token>
#
# Requests arrive on standard input:   RUN <id> <nbytes>\n<code>\n   or   QUIT\n
# Frames leave on standard output as lines that start with <token> and a tab,
# mixed with whatever the user's code prints. Messages and other standard
# error output stay on standard error. See crates/rproto/src/lib.rs.
#
# Interrupts are held off everywhere except while the user's code runs, so one
# that arrives while a request is read or a run is being reported cannot lose
# the END frame. RCraft interrupts a run only after it has seen the run's
# BEGIN, so an interrupt still pending when the next run is about to begin was
# meant for an earlier one (sent just as it ended) and is dropped there.
#
# Console mode (the browser edition, P8.5.1): where R has no standard input to
# read (webR), RCraft first sets .rcraft_console_token at the prompt and then
# evaluates this script. It then reads nothing itself: it leaves two functions
# on the search path, .rcraft_put(piece) and .rcraft_run(id), which RCraft
# types at R's console, and each run goes through the same run_code() handler
# and sends the same frames.
local({
  console_token <- get0(".rcraft_console_token", envir = globalenv(), inherits = FALSE)
  console <- is.character(console_token) && length(console_token) == 1L
  if (console) {
    rm(".rcraft_console_token", envir = globalenv())
    token <- console_token
    con <- NULL
  } else {
    token <- commandArgs(trailingOnly = TRUE)[[1L]]
    con <- file("stdin", "rb")
  }

  # Plots: when RCraft names a folder, the graphics the user's code draws go to
  # one device that stays open between commands (so a plot can be added to by
  # the next command, as in any R console). A snapshot of the page is written
  # as <run id>-001.png, <run id>-002.png, ... when a command ends with the
  # page changed, and just before a new page replaces it.
  plot_dir <- Sys.getenv("RCRAFT_PLOT_DIR")
  # result tables go in the plot folder unless RCraft names one for them
  table_dir <- Sys.getenv("RCRAFT_TABLE_DIR")
  if (!nzchar(table_dir)) table_dir <- plot_dir
  live_dev <- NA_integer_
  last_dl <- NULL
  cur_run <- ""
  page_started <- FALSE
  page_no <- 0L
  keep_plots <- 30L
  # what a page shows: its recorded drawing calls, without par() settings, which
  # change the record but not the picture
  drawing <- function(dl) {
    Filter(function(e) {
      !identical(tryCatch(e[[2L]][[1L]]$name, error = function(err) ""), "C_par")
    }, dl)
  }
  snap <- function() {
    if (!page_started || is.na(live_dev) || !identical(unname(grDevices::dev.cur()), live_dev)) {
      return(invisible())
    }
    rec <- tryCatch(grDevices::recordPlot(), error = function(e) NULL)
    dl <- if (is.null(rec)) NULL else drawing(rec[[1L]])
    if (is.null(dl) || length(dl) == 0L || identical(dl, last_dl)) return(invisible())
    page_no <<- page_no + 1L
    file <- file.path(plot_dir, sprintf("%s-%03d.png", cur_run, page_no))
    # the recording is kept, under the snapshot's file name, so the plot can be
    # drawn again on a file device of any size (Graphs > Export plot); the
    # newest few only, as a recording can hold the data it plots
    kept <- c(getOption("rcraft.plots"), stats::setNames(list(rec), basename(file)))
    if (length(kept) > keep_plots) kept <- kept[seq.int(length(kept) - keep_plots + 1L, length(kept))]
    options(rcraft.plots = kept)
    try(
      {
        grDevices::dev.copy(grDevices::png, file, width = 1000, height = 700, res = 120)
        grDevices::dev.off()
        grDevices::dev.set(live_dev)
      },
      silent = TRUE
    )
    # RCraft learns of each page from a frame: a browser's R has files of its
    # own, which RCraft cannot list
    if (file.exists(file)) emit("PLOT", cur_run, esc(basename(file)))
    last_dl <<- dl
    invisible()
  }
  if (nzchar(plot_dir)) {
    options(device = function(...) {
      grDevices::png(file.path(plot_dir, "live-%04d.png"), width = 1000, height = 700, res = 120)
      grDevices::dev.control("enable")
      live_dev <<- unname(grDevices::dev.cur())
      last_dl <<- NULL
      page_started <<- FALSE
    })
    # plot.new() starts a new page, or the next figure of a multi-figure page
    # (pairs(), par(mfrow = ...)); only a new page ends the page being drawn
    setHook("before.plot.new", function(...) {
      mfg <- graphics::par("mfg")
      if (length(mfg) == 4L && (prod(mfg[3:4]) == 1L || all(mfg[1:2] == mfg[3:4]))) snap()
    })
    setHook("before.grid.newpage", function(...) snap())
    # a page counts only once plot.new() or grid.newpage() has begun it: par() and
    # similar calls open the device before that, and a blank page is not a plot
    setHook("plot.new", function(...) page_started <<- TRUE)
    setHook("grid.newpage", function(...) page_started <<- TRUE)
  }

  # closeAllConnections() in the user's code closes `con` too, and R may give
  # its number to a newer connection, so the id is compared as well
  con_ok <- function() {
    tryCatch(
      identical(attr(getConnection(as.integer(con)), "conn_id"), attr(con, "conn_id")),
      error = function(e) FALSE
    )
  }

  esc <- function(x) {
    x <- paste(as.character(x), collapse = "\n")
    x <- gsub("\\", "\\\\", x, fixed = TRUE)
    x <- gsub("\n", "\\n", x, fixed = TRUE)
    x <- gsub("\r", "\\r", x, fixed = TRUE)
    gsub("\t", "\\t", x, fixed = TRUE)
  }

  # frames written while the user's code has a sink() on (capture.output()
  # uses one) would land in the sink, so they wait until the run's end
  held <- character()

  emit <- function(...) {
    line <- paste0(token, "\t", paste(c(...), collapse = "\t"), "\n")
    if (sink.number() > 0L) {
      held <<- c(held, line)
    } else {
      cat(line, sep = "", file = stdout())
      flush(stdout())
    }
  }

  # sinks the run left on would swallow every later frame
  end_sinks <- function(id) {
    n <- sink.number()
    for (i in seq_len(n)) sink()
    diverted <- sink.number(type = "message") != 2L
    if (diverted) sink(type = "message")
    for (line in held) cat(line, sep = "", file = stdout())
    held <<- character()
    if (n > 0L || diverted) {
      emit("WARN", id, esc(paste(
        "sink() was still on when the code finished;",
        "RCraft turned it off so it can keep reading R's output"
      )))
    }
  }

  # Tables: a visible value that is a data frame, matrix or table (or a named
  # list of them) is sent as a table file in the plot folder, with what R
  # prints for it, and Results shows a grid (see crates/rproto/src/table.rs).
  # Anything else, anything larger, and anything that goes wrong prints as usual.
  # options(rcraft.tables = FALSE) turns this off.
  table_no <- 0L
  or_else <- function(x, y) if (is.null(x)) y else x
  cell_text <- function(x) {
    out <- trimws(format(x))
    out[is.na(out)] <- "NA"
    out
  }
  grid_of <- function(v) {
    if (is.data.frame(v)) {
      ok <- length(v) > 0L && length(v) <= 50L && nrow(v) <= 500L &&
        all(vapply(v, function(x) is.atomic(x) && is.null(dim(x)), TRUE))
      if (!ok) return(NULL)
      cells <- vapply(v, function(x) {
        if (is.factor(x)) x <- as.character(x)
        cell_text(x)
      }, character(nrow(v)))
      if (!is.matrix(cells)) cells <- matrix(cells, nrow = nrow(v))
      # AIC(m1, m2), BIC(m1, m2): the models' fit side by side
      fit <- all(names(v) %in% c("df", "AIC", "BIC")) && any(names(v) %in% c("AIC", "BIC"))
      return(list(corner = "", cols = names(v), num = vapply(v, is.numeric, TRUE),
                  rows = as.character(row.names(v)), cells = cells,
                  kind = if (fit) "fit" else "frame"))
    }
    if (inherits(v, "table") && length(dim(v)) == 1L) {
      if (length(v) > 500L) return(NULL)
      dn <- names(dimnames(v))
      return(list(corner = if (length(dn) == 1L) dn else "", cols = "Count", num = TRUE,
                  rows = or_else(names(v), as.character(seq_along(v))),
                  cells = matrix(cell_text(as.vector(v)), ncol = 1L), kind = "freq"))
    }
    two_d <- is.matrix(v) || (inherits(v, "table") && length(dim(v)) == 2L)
    if (two_d && (is.numeric(v) || is.character(v) || is.logical(v))) {
      m <- unclass(v)
      if (nrow(m) > 500L || ncol(m) > 50L || ncol(m) == 0L) return(NULL)
      cells <- matrix("", nrow(m), ncol(m))
      for (j in seq_len(ncol(m))) cells[, j] <- cell_text(m[, j])
      dn <- names(dimnames(v))
      corner <- if (length(dn) == 2L && any(nzchar(dn))) paste(dn[nzchar(dn)], collapse = " \\ ") else ""
      # what it is, for the title Results gives it: a table of counts, a table
      # of words (summary of a data frame), a correlation matrix, or a matrix
      kind <- if (inherits(v, "table")) {
        if (is.numeric(m)) "cross" else "summary"
      } else if (is.numeric(m) && nrow(m) == ncol(m) && nrow(m) >= 2L &&
                 !is.null(rownames(m)) && identical(rownames(m), colnames(m)) &&
                 isTRUE(all(abs(diag(m) - 1) < 1e-12)) && isTRUE(all(abs(m) <= 1 + 1e-12)) &&
                 isTRUE(all(abs(m - t(m)) < 1e-12))) {
        "cor"
      } else {
        "matrix"
      }
      return(list(corner = corner, kind = kind,
                  cols = or_else(colnames(m), sprintf("[,%d]", seq_len(ncol(m)))),
                  num = rep(is.numeric(m), ncol(m)),
                  rows = or_else(rownames(m), sprintf("[%d,]", seq_len(nrow(m)))),
                  cells = cells))
    }
    NULL
  }
  # A table inside what R printed (summary(lm)'s coefficients, an anova table):
  # the `rows` lines that start with their row names, under a header naming
  # `cols` in order. Each column ends where its name ends, as R right-aligns
  # both, so the cells are R's own text (a column after the last, such as the
  # significance stars, too). The lines above and below go with it.
  printed_grid <- function(lines, rows, cols, from = 1L) {
    n <- length(rows)
    if (n == 0L || n > 500L || length(cols) == 0L || length(cols) > 49L ||
        anyNA(rows) || anyNA(cols) || length(lines) - n < from) return(NULL)
    w <- max(nchar(rows))
    for (h in seq.int(from, length(lines) - n)) {
      body <- lines[h + seq_len(n)]
      if (!identical(trimws(substr(body, 1L, w), "right"), rows)) next
      header <- lines[h]
      if (!identical(trimws(substr(header, 1L, w)), "")) return(NULL)
      ends <- integer(length(cols))
      pos <- w
      for (j in seq_along(cols)) {
        k <- regexpr(cols[j], substring(header, pos + 1L), fixed = TRUE)
        if (k < 1L) return(NULL)
        ends[j] <- pos + k + nchar(cols[j]) - 1L
        pos <- ends[j]
      }
      starts <- c(w + 1L, ends[-length(ends)] + 1L)
      cells <- matrix("", n, length(cols))
      for (j in seq_along(cols)) cells[, j] <- trimws(substr(body, starts[j], ends[j]))
      num <- rep(TRUE, length(cols))
      extra <- trimws(substring(body, pos + 1L))
      if (any(nzchar(extra))) {
        cells <- cbind(cells, extra)
        cols <- c(cols, "")
        num <- c(num, FALSE)
      }
      joined <- function(x) if (length(x) == 0L) "" else paste(x, collapse = "\n")
      return(list(g = list(corner = "", cols = cols, num = num, rows = rows, cells = cells),
                  above = joined(lines[seq_len(h - 1L)]),
                  below = joined(lines[-seq_len(h + n)])))
    }
    NULL
  }
  # The printed objects whose table is read this way, or NULL.
  inner_grid <- function(v, lines) {
    if (inherits(v, c("summary.lm", "summary.glm"))) {
      cf <- v$coefficients
      if (!is.matrix(cf)) return(NULL)
      rows <- rownames(cf)
      # R prints a row of NAs for a coefficient left out (aliased)
      if (!is.null(v$aliased) && any(v$aliased)) rows <- names(v$aliased)
      at <- grep("^Coefficients:", lines)
      if (length(at) == 0L || is.null(rows)) return(NULL)
      return(printed_grid(lines, rows, colnames(cf), from = at[1L] + 1L))
    }
    if (inherits(v, "anova") && is.data.frame(v)) {
      return(printed_grid(lines, row.names(v), names(v)))
    }
    # summary(aov(...)) with one stratum: R pads the row names
    if (inherits(v, "summary.aov") && length(v) == 1L && is.data.frame(v[[1L]])) {
      return(printed_grid(lines, trimws(row.names(v[[1L]]), "right"), names(v[[1L]])))
    }
    if (inherits(v, "coeftest") && is.matrix(v)) {
      return(printed_grid(lines, rownames(v), colnames(v)))
    }
    NULL
  }
  # The outcome of a model's formula as printed, or "".
  outcome_of <- function(call) {
    f <- tryCatch(eval(call$formula, globalenv()), error = function(e) call$formula)
    if (!inherits(f, "formula") && !is.call(f)) return("")
    if (length(f) != 3L) return("")
    paste(deparse(f[[2L]], width.cutoff = 500L), collapse = " ")
  }
  # The model summaries other than lm, glm and zeroinfl that come to Results
  # as the model card's grid (P8.7r3): a title in words, the coefficient rows
  # and columns as R prints them, the line the coefficients come under, and
  # the outcome. NULL for anything else.
  other_model <- function(v) {
    part <- function(title, cf, from = "", rows = rownames(cf)) {
      if (!is.matrix(cf) || is.null(rows) || is.null(colnames(cf))) return(NULL)
      list(title = title, rows = rows, cols = colnames(cf), from = from,
           outcome = tryCatch(outcome_of(v$call), error = function(e) ""))
    }
    if (inherits(v, "summary.merMod")) {
      title <- if (is.null(v$family) || identical(v$family, "gaussian")) {
        "Mixed model"
      } else {
        "Generalized mixed model"
      }
      return(part(title, v$coefficients, "^Fixed effects:"))
    }
    if (inherits(v, "summary.coxph")) return(part("Cox model", v$coefficients))
    if (inherits(v, "summary.plm")) return(part("Panel model", v$coefficients, "^Coefficients:"))
    if (inherits(v, "summary.survreg")) return(part("Parametric survival model", v$table))
    if (inherits(v, "summary.polr")) {
      cf <- v$coefficients
      k <- nrow(cf) - length(v$zeta)
      if (!is.matrix(cf) || k < 1L) return(NULL)
      return(part("Ordinal model", cf, "^Coefficients:", rownames(cf)[seq_len(k)]))
    }
    NULL
  }
  # The title of an lm or glm summary that the model card does not take.
  model_title <- function(v) {
    if (inherits(v, "summary.svyglm")) return("Survey-weighted model")
    if (inherits(v, "summary.negbin")) return("Negative binomial model")
    if (inherits(v, "summary.glm")) return("Generalized linear model")
    if (inherits(v, "summary.lm")) return("Linear model")
    ""
  }
  # A hypothesis test (t.test, chisq.test, cor.test, wilcox.test, shapiro.test,
  # ...): one row of R's own numbers, to four significant digits: the
  # statistic, its degrees of freedom, the p-value, the estimates and the
  # confidence interval. The method is the title; R's "data:" line goes above
  # and its "alternative hypothesis:" line below. NULL when the test does not
  # have that shape (then it prints as usual).
  htest_parts <- function(v, lines) {
    named <- function(x) {
      is.null(x) || (is.numeric(x) && length(x) >= 1L && length(x) <= 10L &&
                       !is.null(names(x)) && all(nzchar(names(x))))
    }
    if (!is.list(v) || !named(v$statistic) || !named(v$parameter) || !named(v$estimate)) {
      return(NULL)
    }
    p <- v$p.value
    if (!(is.null(p) || (is.numeric(p) && length(p) == 1L))) return(NULL)
    show <- function(x) format(signif(as.numeric(x), 4L))
    # R's short names, said in words (the rest are R's own: t, df, W, F, ...)
    plain <- function(name) {
      switch(name,
             "X-squared" = "chi-squared", "num df" = "df (numerator)",
             "denom df" = "df (denominator)", "p" = "proportion", "cor" = "correlation",
             name)
    }
    cols <- character()
    cells <- character()
    add <- function(name, text) {
      cols <<- c(cols, plain(name))
      cells <<- c(cells, text)
    }
    for (part in list(v$statistic, v$parameter)) {
      for (i in seq_along(part)) add(names(part)[i], show(part[[i]]))
    }
    if (!is.null(p)) add("p-value", format.pval(p, digits = 3L))
    for (i in seq_along(v$estimate)) add(names(v$estimate)[i], show(v$estimate[[i]]))
    ci <- v$conf.int
    level <- attr(ci, "conf.level")
    if (is.numeric(ci) && length(ci) == 2L && is.numeric(level) && length(level) == 1L) {
      add(sprintf("%s%% CI", format(100 * level)),
          paste(show(ci[[1L]]), "to", show(ci[[2L]])))
    }
    if (length(cols) == 0L || anyDuplicated(cols) > 0L) return(NULL)
    joined <- function(x) if (length(x) == 0L) "" else paste(x, collapse = "\n")
    list(g = list(corner = "", cols = cols, num = rep(TRUE, length(cols)), rows = "",
                  cells = matrix(cells, nrow = 1L)),
         title = trimws(paste(as.character(v$method), collapse = " ")),
         above = joined(grep("^data:", lines, value = TRUE)),
         below = joined(grep("^alternative hypothesis:", lines, value = TRUE)))
  }
  # A linear model's numbers as data (P8.7.1), for the cards Results opens on
  # a term or a fit measure: `key<TAB>value...` lines, numbers to 15
  # significant digits (see crates/rproto/src/model.rs). Only what the summary
  # holds is used, and the data frame its call names, when that is a plain
  # name, for the variable labels: nothing is run again. "" when anything is
  # odd, and the table comes without cards.
  # Sweep 2026-12-15, N1: each predictor that is a category (`fvar`: its name
  # as the formula writes it, factor, ordered or logical, its variable label
  # and its levels, the base first), or a number that is 0/1 or looks like
  # codes for groups (`nvar`), so the cards say "south compared with east" and
  # "female 1 compared with 0", never "each 1 more". `tt` is a terms object;
  # only the data frame is read, nothing is run again.
  model_vars <- function(tt) {
    if (is.null(tt)) return(character())
    vs <- as.list(attr(tt, "variables"))[-1L]
    resp <- attr(tt, "response")
    if (length(resp) == 1L && resp >= 1L) vs <- vs[-resp]
    vapply(vs, function(x) paste(deparse(x, width.cutoff = 500L), collapse = " "), "")
  }
  var_lines <- function(vars, d, num, word, line) {
    out <- character()
    if (!is.data.frame(d)) return(out)
    for (e in utils::head(unique(vars), 50L)) {
      inner <- sub("^(as\\.)?(factor|ordered)\\(([^(),]+)\\)$", "\\3", e)
      wrapped <- !identical(inner, e)
      inner <- trimws(inner)
      if (!(inner %in% names(d))) next
      x <- d[[inner]]
      l <- attr(x, "label", exact = TRUE)
      lab <- if (is.character(l) && length(l) == 1L && !is.na(l)) word(l) else ""
      if (wrapped) x <- if (grepl("ordered", e, fixed = TRUE)) factor(x, ordered = TRUE) else factor(x)
      if (is.logical(x)) {
        out <- c(out, line("fvar", word(e), "logical", lab, "FALSE", "TRUE"))
      } else if (is.factor(x) || is.character(x)) {
        lv <- if (is.factor(x)) levels(droplevels(x)) else levels(factor(x))
        if (length(lv) >= 2L && length(lv) <= 50L) {
          out <- c(out, line("fvar", word(e), if (is.ordered(x)) "ordered" else "factor", lab,
                             vapply(lv, word, "")))
        }
      } else if (is.numeric(x)) {
        u <- sort(unique(as.numeric(x[is.finite(x)])))
        labelled <- !is.null(attr(x, "labels", exact = TRUE))
        if (length(u) == 2L) {
          out <- c(out, line("nvar", word(e), "binary", num(u[[1L]]), num(u[[2L]])))
        } else if (length(u) >= 3L && length(u) <= 20L && all(u == round(u)) &&
                   (labelled || length(u) <= 5L)) {
          out <- c(out, line("nvar", word(e), if (labelled) "labelled" else "few", num(length(u))))
        }
      }
    }
    out
  }
  lm_facts <- function(v) {
    if (!identical(class(v), "summary.lm")) return("")
    cf <- v$coefficients
    tt <- v$terms
    if (!is.matrix(cf) || ncol(cf) < 4L || nrow(cf) == 0L || nrow(cf) > 500L ||
        is.null(rownames(cf)) || is.null(tt) || length(tt) != 3L) return("")
    num <- function(x) {
      if (length(x) == 1L && is.numeric(x) && is.finite(x)) sprintf("%.15g", x) else "NA"
    }
    word <- function(x) {
      x <- paste(as.character(x), collapse = " ")
      substr(gsub("[[:cntrl:]]", " ", x), 1L, 200L)
    }
    line <- function(...) paste(c(...), collapse = "\t")
    n <- length(v$residuals)
    df <- v$df
    rdf <- if (length(df) >= 2L) df[[2L]] else NA_real_
    d <- v$call$data
    d <- if (is.name(d)) get0(as.character(d), envir = globalenv(), inherits = FALSE) else NULL
    label_of <- function(name) {
      if (!is.data.frame(d) || !(name %in% names(d))) return("")
      l <- attr(d[[name]], "label", exact = TRUE)
      if (is.character(l) && length(l) == 1L && !is.na(l)) word(l) else ""
    }
    y <- word(deparse(tt[[2L]], width.cutoff = 500L, nlines = 1L))
    intercept <- identical(as.integer(attr(tt, "intercept")), 1L)
    plain <- intercept && is.null(v$weights) && n > 1L
    sdy <- NA_real_
    if (plain && is.finite(v$r.squared) && v$r.squared < 1) {
      sdy <- sqrt(sum(v$residuals^2) / (1 - v$r.squared) / (n - 1L))
    }
    # each column's mean and SD from X'X, the inverse of the unscaled covariance
    xtx <- if (plain) tryCatch(solve(v$cov.unscaled), error = function(e) NULL) else NULL
    classes <- attr(tt, "dataClasses")
    fs <- v$fstatistic
    has_f <- length(fs) == 3L
    fp <- if (has_f) stats::pf(fs[[1L]], fs[[2L]], fs[[3L]], lower.tail = FALSE) else NA_real_
    tcrit <- if (is.finite(rdf) && rdf > 0) stats::qt(0.975, rdf) else NA_real_
    out <- c(
      line("kind", "lm"),
      line("formula", word(deparse(stats::formula(tt), width.cutoff = 500L, nlines = 1L))),
      line("response", y, label_of(y)),
      line("data", if (is.name(v$call$data)) word(as.character(v$call$data)) else ""),
      line("n", num(n)),
      line("df", num(if (has_f) fs[[2L]] else NA_real_), num(rdf)),
      line("r2", num(v$r.squared)),
      line("adjr2", num(v$adj.r.squared)),
      line("sigma", num(v$sigma)),
      line("f", num(if (has_f) fs[[1L]] else NA_real_), num(fp)),
      line("tcrit", num(tcrit)),
      line("sdy", num(sdy))
    )
    # the data's rows, the outcome's range in it, and the misses
    if (is.data.frame(d)) {
      out <- c(out, line("rows", num(nrow(d))))
      yv <- if (y %in% names(d)) d[[y]] else NULL
      if (is.numeric(yv) && any(is.finite(yv))) {
        r <- range(yv[is.finite(yv)])
        out <- c(out, line("yrange", num(r[[1L]]), num(r[[2L]])))
      }
    }
    res <- v$residuals
    if (is.numeric(res) && length(res) > 0L && all(is.finite(res))) {
      q <- stats::quantile(res, c(0.25, 0.5, 0.75), names = FALSE)
      out <- c(out, line("resid", num(q[[1L]]), num(q[[2L]]), num(q[[3L]])))
      big <- which.max(abs(res))
      big_name <- if (is.null(names(res))) "" else word(names(res)[[big]])
      out <- c(out, line("biggest", num(res[[big]]), big_name))
    }
    for (i in seq_len(nrow(cf))) {
      name <- rownames(cf)[i]
      b <- cf[i, 1L]
      se <- cf[i, 2L]
      sdx <- NA_real_
      meanx <- NA_real_
      if (!is.null(xtx) && all(c(name, "(Intercept)") %in% colnames(xtx)) && name != "(Intercept)") {
        meanx <- xtx["(Intercept)", name] / n
        vx <- (xtx[name, name] - n * meanx^2) / (n - 1L)
        if (is.finite(vx) && vx > 0) sdx <- sqrt(vx)
      }
      numeric_var <- !is.null(classes) && name %in% names(classes) &&
        identical(unname(classes[name]), "numeric")
      beta <- if (numeric_var && is.finite(sdx) && is.finite(sdy) && sdy > 0) b * sdx / sdy else NA_real_
      out <- c(out, line("term", word(name), num(b), num(se), num(cf[i, 3L]), num(cf[i, 4L]),
                         num(b - tcrit * se), num(b + tcrit * se), num(beta), num(sdx),
                         num(meanx), label_of(name)))
    }
    out <- c(out, tryCatch(var_lines(model_vars(tt), d, num, word, line), error = function(e) character()))
    # N3: the terms R dropped as redundant (NA in the table), by name
    al <- v$aliased
    if (is.logical(al) && !is.null(names(al))) for (a in utils::head(names(al)[al %in% TRUE], 50L)) out <- c(out, line("aliased", word(a)))
    # P8.7.3: what the Visualizations shelf draws a prediction from: the
    # coefficients' covariance (sigma^2 times the unscaled one), and each
    # predictor's range in the data frame
    vc <- v$cov.unscaled * v$sigma^2
    if (nrow(cf) <= 30L && is.matrix(vc) && identical(rownames(vc), rownames(cf)) &&
        identical(colnames(vc), rownames(cf))) {
      for (i in seq_len(nrow(vc))) {
        out <- c(out, paste(c("vcov", word(rownames(vc)[i]), vapply(vc[i, ], num, "")), collapse = "\t"))
      }
    }
    if (is.data.frame(d)) {
      for (name in rownames(cf)) {
        xv <- if (name %in% names(d)) d[[name]] else NULL
        if (is.numeric(xv) && any(is.finite(xv))) {
          r <- range(xv[is.finite(xv)])
          out <- c(out, line("xrange", word(name), num(r[[1L]]), num(r[[2L]])))
        }
      }
    }
    out <- c(out, tryCatch(lm_checks(v, num, word, line), error = function(e) character()))
    paste(out, collapse = "\n")
  }
  # P8.7o: whether `v` is a logistic model's summary (binomial, logit link).
  logit_summary <- function(v) {
    fam <- v$family
    identical(class(v), "summary.glm") && inherits(fam, "family") &&
      identical(fam$family, "binomial") && identical(fam$link, "logit")
  }
  # P8.7o Poisson: a Poisson model's summary (poisson, log link). Quasi-Poisson
  # and negative binomial fits are other families and stay as they were.
  poisson_summary <- function(v) {
    fam <- v$family
    identical(class(v), "summary.glm") && inherits(fam, "family") &&
      identical(fam$family, "poisson") && identical(fam$link, "log")
  }
  # P8.7o negative binomial: the summary of `MASS::glm.nb` (negative binomial,
  # log link); its call and family differ from glm()'s, its numbers do not.
  negbin_summary <- function(v) {
    fam <- v$family
    inherits(v, "summary.negbin") && inherits(v, "summary.glm") &&
      inherits(fam, "family") && identical(fam$link, "log") &&
      is.numeric(v$theta) && length(v$theta) == 1L && is.finite(v$theta) && v$theta > 0
  }
  glm_summary <- function(v) logit_summary(v) || poisson_summary(v) || negbin_summary(v)
  # A logistic model's numbers (P8.7o), in the lines lm_facts() writes, with
  # `kind logit`: the term lines carry z in t's place and a Wald 95% interval
  # (estimate +/- qnorm(0.975) SE, the one z and p agree with), and the fit is
  # told by `dev` (residual and null deviance), `aic`, `lr` (the likelihood
  # ratio test against the intercept alone) and, when the model is found and
  # its outcome is 0/1 rows, `r2mf` (McFadden's pseudo R-squared) and `events`
  # (rows with the outcome yes, and its "yes" and "no" in words).
  # A Poisson model's too (`kind poisson`, P8.7o Poisson), without `r2mf`,
  # `events`, the checks and the shelf's numbers, and with `offset`,
  # `pearson` (Pearson's chi-square) and `counts` (see glm_poisson()).
  glm_facts <- function(v) {
    if (!glm_summary(v)) return("")
    negbin <- negbin_summary(v)
    poisson <- poisson_summary(v) || negbin
    cf <- v$coefficients
    tt <- v$terms
    if (!is.matrix(cf) || ncol(cf) < 4L || nrow(cf) == 0L || nrow(cf) > 500L ||
        is.null(rownames(cf)) || is.null(tt) || length(tt) != 3L) return("")
    num <- function(x) {
      if (length(x) == 1L && is.numeric(x) && is.finite(x)) sprintf("%.15g", x) else "NA"
    }
    word <- function(x) {
      x <- paste(as.character(x), collapse = " ")
      substr(gsub("[[:cntrl:]]", " ", x), 1L, 200L)
    }
    line <- function(...) paste(c(...), collapse = "\t")
    n <- length(v$deviance.resid)
    d <- v$call$data
    d <- if (is.name(d)) get0(as.character(d), envir = globalenv(), inherits = FALSE) else NULL
    label_of <- function(name) {
      if (!is.data.frame(d) || !(name %in% names(d))) return("")
      l <- attr(d[[name]], "label", exact = TRUE)
      if (is.character(l) && length(l) == 1L && !is.na(l)) word(l) else ""
    }
    y <- word(deparse(tt[[2L]], width.cutoff = 500L, nlines = 1L))
    zcrit <- stats::qnorm(0.975)
    dev <- v$deviance
    dev0 <- v$null.deviance
    lr <- dev0 - dev
    lr_df <- v$df.null - v$df.residual
    lr_p <- if (is.finite(lr) && is.finite(lr_df) && lr_df > 0) {
      stats::pchisq(lr, lr_df, lower.tail = FALSE)
    } else NA_real_
    found <- tryCatch(glm_model(v), error = function(e) NULL)
    m <- if (is.null(found)) NULL else found$m
    out <- c(
      line("kind", if (negbin) "negbin" else if (poisson) "poisson" else "logit"),
      line("formula", word(deparse(stats::formula(tt), width.cutoff = 500L, nlines = 1L))),
      line("response", y, label_of(y)),
      line("data", if (is.name(v$call$data)) word(as.character(v$call$data)) else ""),
      line("n", num(n)),
      line("df", num(lr_df), num(v$df.residual)),
      line("dev", num(dev), num(dev0), num(v$df.null)),
      line("aic", num(v$aic)),
      line("lr", num(lr), num(lr_p)),
      line("tcrit", num(zcrit)),
      line("iter", num(v$iter))
    )
    if (is.data.frame(d)) out <- c(out, line("rows", num(nrow(d))))
    # the outcome as 0/1 rows: McFadden's R-squared, and how many are yes
    mm <- NULL
    if (poisson) {
      out <- c(out, tryCatch(glm_poisson(v, tt, found, num, word, line, negbin),
                             error = function(e) character()))
      if (!is.null(m)) mm <- tryCatch(stats::model.matrix(m), error = function(e) NULL)
    } else if (!is.null(m)) {
      out <- c(out, line("object", word(found$obj)), line("call", found$call))
      yv <- m$y
      w <- m$prior.weights
      if (is.numeric(yv) && length(yv) == n && all(yv %in% c(0, 1)) &&
          (is.null(w) || all(w == 1))) {
        if (is.finite(dev0) && dev0 > 0) out <- c(out, line("r2mf", num(1 - dev / dev0)))
        r <- stats::model.response(stats::model.frame(m))
        yes <- "1"
        no <- "0"
        if (is.factor(r) && nlevels(r) >= 2L) {
          yes <- levels(r)[[2L]]
          no <- levels(r)[[1L]]
          if (nlevels(r) > 2L) no <- paste0("not ", yes)
        } else if (is.logical(r)) {
          yes <- "TRUE"
          no <- "FALSE"
        }
        out <- c(out, line("events", num(sum(yv)), word(yes), word(no)))
        # P8.7o step 2: the checks, for an unweighted model of 0/1 rows
        out <- c(out, tryCatch(glm_checks(m, yes, no, num, word, line),
                               error = function(e) character()))
        # P8.7o step 3: the calibration picture's groups
        out <- c(out, tryCatch(glm_calibration(m, num, line),
                               error = function(e) character()))
        # the binned residuals: each group's average miss and its 95% bound
        out <- c(out, tryCatch(glm_bins(m, num, line),
                               error = function(e) character()))
      }
      mm <- tryCatch(stats::model.matrix(m), error = function(e) NULL)
    }
    classes <- attr(tt, "dataClasses")
    xnames <- character()
    for (i in seq_len(nrow(cf))) {
      name <- rownames(cf)[i]
      b <- cf[i, 1L]
      se <- cf[i, 2L]
      sdx <- NA_real_
      meanx <- NA_real_
      numeric_var <- !is.null(classes) && name %in% names(classes) &&
        identical(unname(classes[name]), "numeric")
      if (numeric_var && is.matrix(mm) && name %in% colnames(mm) && nrow(mm) > 1L) {
        x <- mm[, name]
        meanx <- mean(x)
        sdx <- stats::sd(x)
        xnames <- c(xnames, name)
      }
      out <- c(out, line("term", word(name), num(b), num(se), num(cf[i, 3L]), num(cf[i, 4L]),
                         num(b - zcrit * se), num(b + zcrit * se), "NA", num(sdx),
                         num(meanx), label_of(name)))
      # P8.7o step 3: the quartiles of a numeric predictor in the rows used,
      # for the lines of "Chance at chosen levels"
      if (numeric_var && is.matrix(mm) && name %in% colnames(mm) && nrow(mm) > 1L) {
        q <- stats::quantile(mm[, name], c(0.25, 0.5, 0.75), names = FALSE)
        out <- c(out, line("xq", word(name), num(q[[1L]]), num(q[[2L]]), num(q[[3L]])))
      }
    }
    out <- c(out, tryCatch(var_lines(model_vars(tt), d, num, word, line), error = function(e) character()))
    # N3: the terms R dropped as redundant (NA in the table), by name
    al <- v$aliased
    if (is.logical(al) && !is.null(names(al))) for (a in utils::head(names(al)[al %in% TRUE], 50L)) out <- c(out, line("aliased", word(a)))
    # P8.7o step 3: what the Visualizations shelf draws a chance from, as
    # lm_facts() sends it: the coefficients' covariance and each numeric
    # predictor's range in the data frame; a Poisson model's shelf also
    # takes the counts' groups and points (P8.7o Poisson step 3)
    if (poisson && !is.null(m)) {
      out <- c(out, tryCatch(glm_poisson_shelf(m, mm, xnames, num, word, line),
                             error = function(e) character()))
    }
    vc <- v$cov.scaled
    if (nrow(cf) <= 30L && is.matrix(vc) && identical(rownames(vc), rownames(cf)) &&
        identical(colnames(vc), rownames(cf))) {
      for (i in seq_len(nrow(vc))) {
        out <- c(out, paste(c("vcov", word(rownames(vc)[i]), vapply(vc[i, ], num, "")), collapse = "\t"))
      }
    }
    if (is.data.frame(d)) {
      for (name in rownames(cf)) {
        xv <- if (name %in% names(d)) d[[name]] else NULL
        if (is.numeric(xv) && any(is.finite(xv))) {
          r <- range(xv[is.finite(xv)])
          out <- c(out, line("xrange", word(name), num(r[[1L]]), num(r[[2L]])))
        }
      }
    }
    paste(out, collapse = "\n")
  }
  # P8.7o Poisson: what a Poisson model's cards read beside the table: its
  # offset (as the call writes it: the `offset` argument, and an `offset()` in
  # the formula), and, when the fitted model is found, Pearson's chi-square
  # (the sum of the squared Pearson residuals, on the residual df) and the
  # counts of an unweighted outcome: how many are zero, their mean and largest,
  # and how many zeros the model expects (the sum of dpois(0, fitted)). The
  # dispersion the cards read is Pearson's chi-square over the residual df.
  # P8.7o negative binomial: the same for a `glm.nb` model, whose zeros are
  # expected by dnbinom(0, size = theta, mu = fitted), and with a `theta` line
  # (theta, its SE, and the likelihood-ratio test of the extra spread against
  # the Poisson model of the same formula, its p halved).
  glm_poisson <- function(v, tt, found, num, word, line, negbin = FALSE) {
    out <- character()
    m <- if (is.null(found)) NULL else found$m
    theta <- if (negbin) v$theta else NA_real_
    p0_of <- function(mu) {
      if (negbin) stats::dnbinom(0, size = theta, mu = mu) else stats::dpois(0, mu)
    }
    if (negbin) {
      lrp <- NA_real_
      lrx <- NA_real_
      if (!is.null(m)) {
        pf <- tryCatch(stats::glm.fit(stats::model.matrix(m), m$y, offset = m$offset,
                                      family = stats::poisson()), error = function(e) NULL)
        if (!is.null(pf) && is.finite(pf$aic)) {
          lrx <- max(0, 2 * (as.numeric(stats::logLik(m)) - (pf$rank - pf$aic / 2)))
          lrp <- stats::pchisq(lrx, 1, lower.tail = FALSE) / 2
        }
      }
      out <- c(out, line("theta", num(theta), num(v$SE.theta), num(lrx), num(lrp)))
    }
    text <- function(e) paste(deparse(e, width.cutoff = 500L, nlines = 1L), collapse = " ")
    off <- character()
    oi <- attr(tt, "offset")
    vars <- attr(tt, "variables")
    for (i in oi) {
      e <- vars[[i + 1L]]
      if (is.call(e) && length(e) == 2L) off <- c(off, text(e[[2L]]))
    }
    if (!is.null(v$call$offset)) off <- c(off, text(v$call$offset))
    if (length(off) > 0L) out <- c(out, line("offset", word(paste(off, collapse = " + "))))
    if (!is.null(m)) {
      pe <- stats::residuals(m, type = "pearson")
      if (all(is.finite(pe))) out <- c(out, line("pearson", num(sum(pe^2))))
      y <- m$y
      w <- m$prior.weights
      if (is.numeric(y) && length(y) > 0L && all(is.finite(y)) && (is.null(w) || all(w == 1))) {
        out <- c(out, line("counts", num(sum(y == 0)), num(length(y)), num(mean(y)),
                           num(max(y)), num(sum(p0_of(stats::fitted(m)))),
                           num(mean(stats::fitted(m) < 5))))
      }
      # P8.7o Poisson step 2: the model's object or call (for the steps) and
      # the checks of an unweighted model
      out <- c(out, line("object", word(found$obj)), line("call", found$call))
      out <- c(out, tryCatch(poisson_checks(m, paste(off, collapse = " + "), num, word, line,
                                            if (negbin) list(theta = theta, lr = lrx, p = lrp) else NULL),
                             error = function(e) character()))
    }
    out
  }
  # P8.7o Poisson step 3: what the Visualizations shelf draws beside the
  # coefficients' covariance and the predictors' ranges, for an unweighted fit
  # that was found (the shelf's R uses the same rules):
  # - obsy and obsx: up to 200 rows' counts (each divided by its exposure, exp
  #   of the offset, when the model has an offset, so a rate) and each numeric
  #   predictor's values, to draw the counts or rates seen as dots
  glm_poisson_shelf <- function(m, mm, xnames, num, word, line) {
    out <- character()
    w <- m$prior.weights
    y <- m$y
    mu <- stats::fitted(m)
    n <- length(y)
    if (!(is.null(w) || all(w == 1)) || !is.numeric(y) || n < 1L || length(mu) != n ||
        !all(is.finite(y)) || !all(is.finite(mu))) {
      return(out)
    }
    xnames <- xnames[xnames %in% colnames(mm)]
    if (n <= 200L && is.matrix(mm) && nrow(mm) == n && length(xnames) > 0L) {
      off <- m$offset
      rate <- if (!is.null(off) && length(off) == n && all(is.finite(off))) y / exp(off) else y
      out <- c(out, paste(c("obsy", vapply(rate, num, "")), collapse = "\t"))
      for (name in xnames) {
        out <- c(out, paste(c("obsx", word(name), vapply(mm[, name], num, "")), collapse = "\t"))
      }
    }
    out
  }
  # P8.7o zero-inflated: a `pscl::zeroinfl` model's summary (a count part with
  # the log link, Poisson or negative binomial, and a zero part with the logit
  # link). The count part goes out as `kind zeroinfl` and the zero part as
  # `kind zeropart`, two sets of lines for the two tables Results shows:
  # - zeroinfl: formula, response, data, n, df (NA, residual df), aic,
  #   loglik (value, numbers estimated), tcrit, one `term` per count
  #   coefficient (not Log(theta)), `theta` (value, SE, the likelihood-ratio
  #   chi-square against the Poisson counts with the same parts and its p
  #   halved), offset, pearson, counts (zeros seen, rows, mean, largest, zeros
  #   the whole model expects), zshare (mean, smallest, largest chance of an
  #   always-zero case) and the checks
  # - zeropart: formula, response, data, n, tcrit and the zero part's terms
  zi_summary <- function(v) {
    inherits(v, "summary.zeroinfl") && is.list(v$coefficients) &&
      is.matrix(v$coefficients$count) && is.matrix(v$coefficients$zero) &&
      ncol(v$coefficients$count) >= 4L && ncol(v$coefficients$zero) >= 4L &&
      identical(v$link, "logit") && length(v$dist) == 1L &&
      v$dist %in% c("poisson", "negbin") && is.finite(v$loglik)
  }
  zi_model <- function(v) {
    model_of(v, "zeroinfl", "zeroinfl", function(m) {
      isTRUE(all.equal(unname(stats::residuals(m, type = "pearson")), unname(v$residuals)))
    })
  }
  zi_facts <- function(v, part) {
    cf <- v$coefficients[[part]]
    nb <- identical(v$dist, "negbin")
    if (nrow(cf) == 0L || nrow(cf) > 200L || is.null(rownames(cf)) || !is.numeric(v$n)) return("")
    num <- function(x) {
      if (length(x) == 1L && is.numeric(x) && is.finite(x)) sprintf("%.15g", x) else "NA"
    }
    word <- function(x) {
      x <- paste(as.character(x), collapse = " ")
      substr(gsub("[[:cntrl:]]", " ", x), 1L, 200L)
    }
    line <- function(...) paste(c(...), collapse = "\t")
    d <- v$call$data
    d <- if (is.name(d)) get0(as.character(d), envir = globalenv(), inherits = FALSE) else NULL
    label_of <- function(name) {
      if (!is.data.frame(d) || !(name %in% names(d))) return("")
      l <- attr(d[[name]], "label", exact = TRUE)
      if (is.character(l) && length(l) == 1L && !is.na(l)) word(l) else ""
    }
    fml <- v$formula
    y <- word(deparse(fml[[2L]], width.cutoff = 500L, nlines = 1L))
    zcrit <- stats::qnorm(0.975)
    found <- tryCatch(zi_model(v), error = function(e) NULL)
    m <- if (is.null(found)) NULL else found$m
    out <- c(
      line("kind", if (identical(part, "count")) "zeroinfl" else "zeropart"),
      line("formula", word(paste(deparse(fml, width.cutoff = 500L), collapse = " "))),
      line("response", y, label_of(y)),
      line("data", if (is.name(v$call$data)) word(as.character(v$call$data)) else ""),
      line("n", num(v$n)),
      line("df", "NA", num(v$df.residual)),
      line("tcrit", num(zcrit))
    )
    if (identical(part, "count")) {
      k <- nrow(v$coefficients$count) + nrow(v$coefficients$zero)
      out <- c(out, line("aic", num(-2 * v$loglik + 2 * k)), line("loglik", num(v$loglik), num(k)))
    }
    mm <- if (is.null(m)) NULL else tryCatch(stats::model.matrix(m, model = part),
                                            error = function(e) NULL)
    for (i in seq_len(nrow(cf))) {
      name <- rownames(cf)[i]
      if (identical(part, "count") && identical(name, "Log(theta)")) next
      b <- cf[i, 1L]
      se <- cf[i, 2L]
      sdx <- NA_real_
      meanx <- NA_real_
      if (is.matrix(mm) && name %in% colnames(mm) && nrow(mm) > 1L &&
          name %in% names(m$model) && is.numeric(m$model[[name]])) {
        sdx <- stats::sd(mm[, name])
        meanx <- mean(mm[, name])
      }
      out <- c(out, line("term", word(name), num(b), num(se), num(cf[i, 3L]), num(cf[i, 4L]),
                         num(b - zcrit * se), num(b + zcrit * se), "NA", num(sdx), num(meanx),
                         label_of(name)))
    }
    zvars <- if (!is.null(m) && is.list(m$terms) && !is.null(m$terms$full)) model_vars(m$terms$full) else all.vars(fml[[3L]])
    out <- c(out, tryCatch(var_lines(zvars, d, num, word, line), error = function(e) character()))
    if (!identical(part, "count")) return(paste(out, collapse = "\n"))
    if (is.null(m) || !is.numeric(m$y) || !(is.null(m$weights) || all(m$weights == 1))) {
      return(paste(out, collapse = "\n"))
    }
    out <- c(out, tryCatch(zi_count_lines(v, m, found, nb, num, word, line),
                           error = function(e) character()))
    out <- c(out, tryCatch(zi_shelf_lines(v, m, mm, tryCatch(stats::model.matrix(m, model = "zero"), error = function(e) NULL), d, zcrit, num, word, line, label_of),
                           error = function(e) character()))
    paste(out, collapse = "\n")
  }
  # P8.7o zero-inflated shelf: what the Visualizations shelf draws an expected
  # count from: the zero part's terms, the joint covariance of the count and
  # zero coefficients, the count predictors' ranges and quartiles, and the
  # counts seen (up to 200 rows). Sent only when the zero part has no offset.
  zi_shelf_lines <- function(v, m, mmc, mmz, d, zcrit, num, word, line, label_of) {
    out <- character()
    if (!is.null(m$offset$zero)) return(out)
    cn <- rownames(v$coefficients$count)
    cn <- cn[cn != "Log(theta)"]
    zn <- rownames(v$coefficients$zero)
    V <- stats::vcov(m)
    cnames <- paste0("count_", cn)
    znames <- paste0("zero_", zn)
    if (!all(c(cnames, znames) %in% rownames(V)) || length(cn) + length(zn) > 60L) return(out)
    zf <- v$coefficients$zero
    for (i in seq_along(zn)) {
      b <- zf[i, 1L]
      se <- zf[i, 2L]
      out <- c(out, line("zterm", word(zn[[i]]), num(b), num(se), num(zf[i, 3L]), num(zf[i, 4L]),
                         num(b - zcrit * se), num(b + zcrit * se), "NA", "NA", "NA", ""))
    }
    all_names <- c(cnames, znames)
    labels <- c(cn, zn)
    for (i in seq_along(all_names)) {
      out <- c(out, paste(c("jvcov", word(labels[[i]]), vapply(V[all_names[[i]], all_names], num, "")),
                          collapse = "\t"))
    }
    for (i in seq_along(cn)) {
      out <- c(out, paste(c("vcov", word(cn[[i]]), vapply(V[cnames[[i]], cnames], num, "")),
                          collapse = "\t"))
    }
    xnames <- character()
    for (name in cn) {
      xv <- if (is.data.frame(d) && name %in% names(d)) d[[name]] else NULL
      if (is.numeric(xv) && any(is.finite(xv))) {
        r <- range(xv[is.finite(xv)])
        out <- c(out, line("xrange", word(name), num(r[[1L]]), num(r[[2L]])))
      }
      if (is.matrix(mmc) && name %in% colnames(mmc) && nrow(mmc) > 1L &&
          name %in% names(m$model) && is.numeric(m$model[[name]])) {
        q <- stats::quantile(mmc[, name], c(0.25, 0.5, 0.75), names = FALSE)
        out <- c(out, line("xq", word(name), num(q[[1L]]), num(q[[2L]]), num(q[[3L]])))
        xnames <- c(xnames, name)
      }
    }
    y <- m$y
    n <- length(y)
    if (n <= 200L && is.matrix(mmc) && nrow(mmc) == n && length(xnames) > 0L && all(is.finite(y))) {
      off <- m$offset$count
      rate <- if (!is.null(off) && length(off) == n && all(is.finite(off))) y / exp(off) else y
      out <- c(out, paste(c("obsy", vapply(rate, num, "")), collapse = "\t"))
      for (name in xnames) {
        out <- c(out, paste(c("obsx", word(name), vapply(mmc[, name], num, "")), collapse = "\t"))
      }
    }
    out
  }
  zi_count_lines <- function(v, m, found, nb, num, word, line) {
    out <- character()
    y <- m$y
    n <- length(y)
    if (n < 5L || n > 1e6 || !all(is.finite(y)) || any(y < 0) || !all(y == round(y))) return(out)
    pz <- stats::predict(m, type = "prob")
    p0 <- pz[, 1L]
    pe <- stats::residuals(m, type = "pearson")
    pi0 <- stats::predict(m, type = "zero")
    df <- v$df.residual
    zeros <- sum(y == 0)
    expected <- sum(p0)
    lrx <- NA_real_
    lrp <- NA_real_
    if (nb) {
      m0 <- tryCatch(suppressWarnings(stats::update(m, dist = "poisson")), error = function(e) NULL)
      if (!is.null(m0)) {
        lrx <- max(0, 2 * (as.numeric(stats::logLik(m)) - as.numeric(stats::logLik(m0))))
        lrp <- stats::pchisq(lrx, 1, lower.tail = FALSE) / 2
      }
      out <- c(out, line("theta", num(v$theta), num(v$theta * v$SE.logtheta), num(lrx), num(lrp)))
    }
    text <- function(e) paste(deparse(e, width.cutoff = 500L, nlines = 1L), collapse = " ")
    tc <- m$terms$count
    off <- character()
    for (i in attr(tc, "offset")) {
      e <- attr(tc, "variables")[[i + 1L]]
      if (is.call(e) && length(e) == 2L) off <- c(off, text(e[[2L]]))
    }
    if (!is.null(m$call$offset)) off <- c(off, text(m$call$offset))
    if (length(off) > 0L) out <- c(out, line("offset", word(paste(off, collapse = " + "))))
    if (all(is.finite(pe))) out <- c(out, line("pearson", num(sum(pe^2))))
    out <- c(out, line("counts", num(zeros), num(n), num(mean(y)), num(max(y)), num(expected), "NA"))
    if (all(is.finite(pi0))) out <- c(out, line("zshare", num(mean(pi0)), num(min(pi0)), num(max(pi0))))
    out <- c(out, line("object", word(found$obj)), line("call", found$call))
    check <- function(kind, look, stat, pv = NA, df1 = NA, df2 = NA, cut = NA, what = "") {
      status <- if (identical(look, "design")) "design" else if (isTRUE(look)) "look" else "fine"
      line("check", kind, status, num(stat), num(pv), num(df1), num(df2), num(cut), word(what))
    }
    # is the zero part needed? Vuong's test of the model against the same
    # counts without it (the AIC-corrected statistic; negative favors the
    # zero-inflated model), the p one-sided for the zero-inflated model
    dat <- if (is.name(m$call$data)) get0(as.character(m$call$data), envir = globalenv(),
                                          inherits = FALSE) else NULL
    if (is.data.frame(dat)) {
      fc <- stats::formula(m$terms$count)
      environment(fc) <- globalenv()
      std <- tryCatch(suppressWarnings(
        if (nb) MASS::glm.nb(fc, data = dat) else stats::glm(fc, family = stats::poisson(), data = dat)),
        error = function(e) NULL)
      if (!is.null(std) && length(stats::fitted(std)) == n && all(is.finite(stats::fitted(std)))) {
        p2 <- pz[cbind(seq_len(n), y + 1L)]
        mu <- stats::fitted(std)
        p1 <- if (nb) stats::dnbinom(y, size = std$theta, mu = mu) else stats::dpois(y, mu)
        lr <- log(p1 / p2)
        k1 <- std$rank + if (nb) 1 else 0
        k2 <- attr(stats::logLik(m), "df")
        sdl <- stats::sd(lr)
        if (all(is.finite(lr)) && is.finite(sdl) && sdl > 0) {
          za <- (sum(lr) - (k1 - k2)) / (sqrt(n) * sdl)
          zr <- sum(lr) / (sqrt(n) * sdl)
          pv <- stats::pnorm(za)
          out <- c(out, check("inflation", pv >= 0.05, za, pv, k1, k2, zr))
        }
      }
    }
    # more spread than the model expects
    if (df >= 1 && all(is.finite(pe))) {
      ratio <- sum(pe^2) / df
      out <- c(out, check("dispersion", ratio > 1.5, ratio, NA, df, NA, 1.5))
    }
    # zeros seen against the zeros the whole model expects
    v0 <- sum(p0 * (1 - p0))
    if (is.finite(v0) && v0 > 0) {
      s <- (zeros - expected)^2 / v0
      pv <- stats::pchisq(s, 1, lower.tail = FALSE)
      out <- c(out, check("zeros", pv < 0.05, s, pv, zeros, n, expected))
    }
    if (nb && is.finite(lrp)) {
      out <- c(out, check("theta", lrp >= 0.05, lrx, lrp, 1, NA, v$theta))
    }
    if (length(off) > 0L && !is.null(m$offset$count)) {
      oc <- m$offset$count
      if (length(oc) == n && all(is.finite(oc))) {
        out <- c(out, check("offset", "design", stats::median(oc), NA, min(oc), max(oc), NA,
                            paste(off, collapse = " + ")))
      }
    }
    out
  }
  # the two tables of `summary()` of a zero-inflated model: the count part with
  # its cards, the zero part with its own
  zi_tables <- function(id, v, lines) {
    ca <- grep("^Count model coefficients", lines)
    za <- grep("^Zero-inflation model coefficients", lines)
    if (length(ca) != 1L || length(za) != 1L || za < ca) return(FALSE)
    cf <- v$coefficients$count
    zf <- v$coefficients$zero
    cg <- printed_grid(lines, rownames(cf), colnames(cf), from = ca + 1L)
    zg <- printed_grid(lines, rownames(zf), colnames(zf), from = za + 1L)
    if (is.null(cg) || is.null(zg)) return(FALSE)
    text <- paste0(paste(lines, collapse = "\n"), "\n")
    mc <- tryCatch(zi_facts(v, "count"), error = function(e) "")
    mz <- tryCatch(zi_facts(v, "zero"), error = function(e) "")
    names <- c(write_table(id, "", cg$g, text, cg$above, "", mc),
               write_table(id, "", zg$g, "", lines[za], zg$below, mz))
    for (name in names) emit("TABLE", id, esc(name))
    TRUE
  }
  # P8.7o Poisson step 2: the checks of an unweighted Poisson model, by fixed
  # rules in base R, in lm_checks()'s lines with these kinds:
  # - dispersion: number = Pearson's chi-square over the residual df, df1 =
  #   that df, cut = 1.5; p = Cameron and Trivedi's test of Var = (1 + a) mu
  #   against Var = mu, the t test of the mean of ((y - mu)^2 - y) / mu,
  #   one-sided for more spread; worth a look over 1.5 or under p 0.05. A
  #   `disp` line gives a, its SE and t
  # - counts: the deviance goodness of fit, number = the residual deviance,
  #   df1 = the residual df, p = pchisq(deviance, df, lower.tail = FALSE)
  # - zeros: van den Broek's score test for zero inflation (needs an
  #   intercept), number = its chi-square (1 df), df1 = zeros observed, df2 =
  #   rows, cut = zeros expected (sum of dpois(0, mu)); worth a look when
  #   there are more zeros than expected and p is under 0.05
  # - influence: Cook's distance over 4/n, `case` lines as for a logistic
  #   model
  # - offset: named, not judged (status design): number = the offset's median,
  #   df1 = its smallest, df2 = its largest (on the log scale), word = as
  #   written
  # and `var` lines (the rows put in up to 8 groups by fitted count: average
  # fitted count, average squared miss, rows), `cnt` lines (a count from 0 to
  # 10, rows observed with it, rows expected with it) and `pt`/`smooth` lines
  # (linear predictor, standardized Pearson residual, Cook's distance, lowess).
  # P8.7o negative binomial: for a `glm.nb` model (`nb` = its theta and the
  # likelihood-ratio test against the Poisson fit) the same lines, with
  # - dispersion: Pearson's chi-square over the df against the negative
  #   binomial's own variance, no test (only the cut of 1.5)
  # - theta: number = the likelihood-ratio chi-square of the extra spread
  #   against Poisson, p = its p halved, df1 = 1, cut = theta; worth a look
  #   when p is 0.05 or more (Poisson may do)
  # - zeros: expected by dnbinom; number = (zeros - expected)^2 over the sum
  #   of p0 (1 - p0), p on 1 df (a rough gap test), worth a look when there
  #   are more zeros than expected and p is under 0.05
  # and `cnt` lines from dnbinom.
  poisson_checks <- function(m, offset_text, num, word, line, nb = NULL) {
    out <- character()
    w <- m$prior.weights
    if (!(is.null(w) || all(w == 1)) || m$rank < 1L) return(out)
    check <- function(kind, look, stat, pv = NA, df1 = NA, df2 = NA, cut = NA, what = "") {
      status <- if (identical(look, "design")) "design" else if (isTRUE(look)) "look" else "fine"
      line("check", kind, status, num(stat), num(pv), num(df1), num(df2), num(cut), word(what))
    }
    mu <- stats::fitted(m)
    eta <- m$linear.predictors
    y <- m$y
    n <- length(mu)
    if (n < 5L || n > 1e7 || length(eta) != n || length(y) != n || !is.numeric(y) ||
        !all(is.finite(mu)) || !all(is.finite(eta)) || !all(is.finite(y)) ||
        any(mu <= 0) || any(y < 0)) {
      return(out)
    }
    rows <- if (is.null(names(mu))) as.character(seq_len(n)) else names(mu)
    has_int <- identical(as.integer(attr(stats::terms(m), "intercept")), 1L)
    df <- m$df.residual
    # more spread than a Poisson model expects
    pe <- stats::residuals(m, type = "pearson")
    if (df >= 1L && all(is.finite(pe))) {
      ratio <- sum(pe^2) / df
      aux <- ((y - mu)^2 - y) / mu
      sa <- stats::sd(aux)
      if (!is.null(nb)) {
        out <- c(out, check("dispersion", ratio > 1.5, ratio, NA, df, NA, 1.5))
      } else if (is.finite(sa) && sa > 0) {
        a <- mean(aux)
        se <- sa / sqrt(n)
        tv <- a / se
        pv <- stats::pt(tv, n - 1, lower.tail = FALSE)
        out <- c(out, check("dispersion", ratio > 1.5 || pv < 0.05, ratio, pv, df, NA, 1.5),
                 line("disp", num(a), num(se), num(tv)))
      } else {
        out <- c(out, check("dispersion", ratio > 1.5, ratio, NA, df, NA, 1.5))
      }
      k <- min(8L, n %/% 5L)
      if (k >= 3L) {
        g <- integer(n)
        g[order(mu)] <- ceiling(seq_len(n) * k / n)
        out <- c(out, vapply(seq_len(k), function(j) {
          i <- which(g == j)
          line("var", num(mean(mu[i])), num(mean((y[i] - mu[i])^2)), num(length(i)))
        }, ""))
      }
    }
    # the extra spread over Poisson, tested (negative binomial)
    if (!is.null(nb) && is.finite(nb$lr)) {
      out <- c(out, check("theta", is.finite(nb$p) && nb$p >= 0.05, nb$lr, nb$p, 1, NA,
                          nb$theta))
    }
    # the deviance goodness of fit
    dev <- m$deviance
    if (df >= 1L && is.finite(dev)) {
      pv <- stats::pchisq(dev, df, lower.tail = FALSE)
      out <- c(out, check("counts", pv < 0.05, dev, pv, df))
    }
    # zeros: observed against expected, and van den Broek's score test
    p0 <- if (is.null(nb)) exp(-mu) else stats::dnbinom(0, size = nb$theta, mu = mu)
    zeros <- sum(y == 0)
    expected <- sum(p0)
    if (!is.null(nb)) {
      v0 <- sum(p0 * (1 - p0))
      if (is.finite(v0) && v0 > 0) {
        s <- (zeros - expected)^2 / v0
        pv <- stats::pchisq(s, 1, lower.tail = FALSE)
        out <- c(out, check("zeros", zeros > expected && pv < 0.05, s, pv, zeros, n, expected))
      }
    } else if (has_int && all(p0 > 1e-300)) {
      u <- sum((y == 0) / p0 - 1)
      info <- sum((1 - p0) / p0) - sum(mu)
      if (is.finite(u) && is.finite(info) && info > 0) {
        s <- u^2 / info
        pv <- stats::pchisq(s, 1, lower.tail = FALSE)
        out <- c(out, check("zeros", zeros > expected && pv < 0.05, s, pv, zeros, n, expected))
      }
    }
    top <- min(10, max(y))
    if (all(y == round(y)) && top >= 1) {
      out <- c(out, vapply(0:top, function(v) {
        d <- if (is.null(nb)) stats::dpois(v, mu) else stats::dnbinom(v, size = nb$theta, mu = mu)
        line("cnt", num(v), num(sum(y == v)), num(sum(d)))
      }, ""))
    }
    # cases that pull the fit: Cook's distance over 4/n
    cd <- tryCatch(stats::cooks.distance(m), error = function(e) rep(NA_real_, n))
    ok <- is.finite(cd)
    if (any(ok) && length(cd) == n) {
      cut <- 4 / n
      big <- which(ok & cd > cut)
      big <- big[order(cd[big], decreasing = TRUE)]
      most <- which.max(ifelse(ok, cd, -Inf))
      out <- c(out, check("influence", length(big) > 0L, cd[[most]], NA, length(big), NA, cut,
                          rows[[most]]))
      for (i in utils::head(big, 20L)) {
        out <- c(out, line("case", word(rows[[i]]), num(cd[[i]]), num(i)))
      }
    }
    # the offset, named and not judged
    off <- m$offset
    if (!is.null(off) && length(off) == n && all(is.finite(off))) {
      out <- c(out, check("offset", "design", stats::median(off), NA, min(off), max(off), NA,
                          offset_text))
    }
    # what the cards draw
    rs <- tryCatch(as.numeric(stats::rstandard(m, type = "pearson")),
                   error = function(err) rep(NA_real_, n))
    at <- which(is.finite(rs))
    if (length(at) >= 3L && length(rs) == n) {
      short <- function(x) if (is.finite(x)) sprintf("%.6g", x) else "NA"
      thin <- function(q, most) unique(round(seq(1, q, length.out = min(q, most))))
      drawn <- at[thin(length(at), 2000L)]
      out <- c(out, vapply(drawn, function(i) {
        line("pt", num(i), short(eta[[i]]), short(rs[[i]]), short(cd[[i]]))
      }, ""))
      sm <- tryCatch(stats::lowess(eta[drawn], rs[drawn]), error = function(err) NULL)
      if (!is.null(sm)) {
        out <- c(out, vapply(thin(length(sm$x), 60L), function(j) {
          line("smooth", short(sm$x[[j]]), short(sm$y[[j]]))
        }, ""))
      }
    }
    out
  }
  # P8.7o step 3: the calibration picture of a logistic model of 0/1 rows:
  # the rows put into groups by their fitted chance (at most 10, about 5 rows
  # or more each, cut at the fitted chances' quantiles), each group's average
  # fitted chance, the share of it that was yes, its rows, and the Wilson
  # 95% interval of that share (Wilson 1927). `cal` lines; none when fewer
  # than 2 groups come out. The shelf's R uses the same rule.
  glm_calibration <- function(m, num, line) {
    p <- stats::fitted(m)
    y <- m$y
    n <- length(p)
    if (n < 10L || length(y) != n || !all(is.finite(p))) return(character())
    k <- max(2L, min(10L, n %/% 5L))
    br <- unique(stats::quantile(p, seq(0, 1, length.out = k + 1L), names = FALSE))
    if (length(br) < 3L) return(character())
    g <- cut(p, br, include.lowest = TRUE)
    pred <- tapply(p, g, mean)
    obs <- tapply(y, g, mean)
    size <- tabulate(g, nbins = nlevels(g))
    ok <- which(size > 0L & is.finite(pred) & is.finite(obs))
    if (length(ok) < 2L) return(character())
    z <- stats::qnorm(0.975)
    vapply(ok, function(i) {
      o <- obs[[i]]
      s <- size[[i]]
      d <- 1 + z^2 / s
      mid <- (o + z^2 / (2 * s)) / d
      half <- z * sqrt(o * (1 - o) / s + z^2 / (4 * s^2)) / d
      line("cal", num(pred[[i]]), num(o), num(s), num(max(0, mid - half)), num(min(1, mid + half)))
    }, "")
  }
  # P8.7o.3: the binned residuals of a logistic model of 0/1 rows (Gelman
  # and Hill 2007, 5.6): the rows sorted by fitted chance and put into k
  # groups of nearly equal size, k = sqrt(n) rounded down, 2 to 20; for each
  # group its average fitted chance, its average miss (y minus the fitted
  # chance), its rows and the 95% bound of that average, z sqrt(p (1 - p) / n).
  # `bin` lines; none under 20 rows. The shelf's R uses the same rule.
  glm_bins <- function(m, num, line) {
    p <- stats::fitted(m)
    y <- m$y
    n <- length(p)
    if (n < 20L || length(y) != n || !all(is.finite(p))) return(character())
    k <- max(2L, min(20L, as.integer(floor(sqrt(n)))))
    g <- integer(n)
    g[order(p)] <- ceiling(seq_len(n) * k / n)
    z <- stats::qnorm(0.975)
    vapply(seq_len(k), function(j) {
      i <- which(g == j)
      pb <- mean(p[i])
      line("bin", num(pb), num(mean(y[i] - p[i])), num(length(i)),
           num(z * sqrt(pb * (1 - pb) / length(i))))
    }, "")
  }
  # P8.7o step 2: the checks of a logistic model of 0/1 rows, by fixed rules
  # in base R, in lm_checks()'s lines with these kinds:
  # - separation: rows whose fitted probability is 0 or 1 to R's own
  #   precision (glm.fit's 10 * .Machine$double.eps), or a fit that did not
  #   converge; number = those rows, df1 = iterations, df2 = 1 when it
  #   converged, word = the term with the largest SE; `edge` lines name them
  # - events: the rarer outcome's rows per coefficient beyond the intercept,
  #   worth a look under 10 (Peduzzi et al. 1996); df1 = those rows, df2 =
  #   the coefficients, cut = 10, word = the rarer outcome
  # - tangle: the VIFs, generalized (Fox and Monette 1992), from the
  #   correlations of the coefficients (cov2cor of vcov), as for a glm
  # - logit: Box and Tidwell's test of a straight line in the logit: x log(x)
  #   added for each numeric predictor whose values are all above 0, and the
  #   likelihood-ratio test of what they add; word = those predictors
  # - influence: Cook's distance over 4/n, `case` lines as lm's
  # and `pt` lines (row, linear predictor, standardized deviance residual,
  # Cook's distance) with a lowess smooth of the residuals on the linear
  # predictor.
  glm_checks <- function(m, yes, no, num, word, line) {
    out <- character()
    if (!is.null(m$offset) || m$rank < 1L) return(out)
    check <- function(kind, look, stat, pv = NA, df1 = NA, df2 = NA, cut = NA, what = "") {
      status <- if (identical(look, "design")) "design" else if (isTRUE(look)) "look" else "fine"
      line("check", kind, status, num(stat), num(pv), num(df1), num(df2), num(cut), word(what))
    }
    mu <- stats::fitted(m)
    eta <- m$linear.predictors
    y <- m$y
    n <- length(mu)
    if (n < 3L || n > 1e7 || length(eta) != n || length(y) != n || !all(is.finite(eta))) {
      return(out)
    }
    rows <- if (is.null(names(mu))) as.character(seq_len(n)) else names(mu)
    has_int <- identical(as.integer(attr(stats::terms(m), "intercept")), 1L)
    b <- stats::coef(m)
    k <- sum(!is.na(b)) - as.integer(has_int)
    V <- tryCatch(stats::vcov(m), error = function(e) NULL)
    # separation
    eps <- 10 * .Machine$double.eps
    edge <- which(mu < eps | mu > 1 - eps)
    se <- if (is.matrix(V)) sqrt(pmax(diag(V), 0)) else numeric()
    widest <- if (length(se) > 0L && any(is.finite(se))) names(se)[[which.max(ifelse(is.finite(se), se, -Inf))]] else ""
    converged <- isTRUE(m$converged)
    out <- c(out, check("separation", length(edge) > 0L || !converged, length(edge), NA,
                        m$iter, as.numeric(converged), NA, widest))
    for (i in utils::head(edge, 20L)) out <- c(out, line("edge", word(rows[[i]]), num(i)))
    # events per coefficient
    ones <- sum(y)
    rare <- min(ones, n - ones)
    if (k >= 1L) {
      epv <- rare / k
      out <- c(out, check("events", epv < 10, epv, NA, rare, k, 10,
                          if (ones <= n - ones) yes else no))
    }
    # predictors not tangled
    X <- stats::model.matrix(m)
    labels <- attr(stats::terms(m), "term.labels")
    if (is.matrix(V) && has_int && length(labels) >= 2L && k >= 2L && k <= 200L &&
        identical(colnames(V), names(b))) {
      keep <- !is.na(b)
      asg <- attr(X, "assign")[keep]
      R <- suppressWarnings(stats::cov2cor(V[keep, keep, drop = FALSE]))
      cols <- which(asg > 0L)
      R <- R[cols, cols, drop = FALSE]
      dR <- if (all(is.finite(R))) det(R) else NA
      if (is.finite(dR) && dR > 0) {
        at <- asg[cols]
        vars <- lapply(labels, function(l) {
          tryCatch(all.vars(str2lang(l)), error = function(err) l)
        })
        flagged <- 0L
        design <- TRUE
        best <- -Inf
        best_term <- ""
        for (j in sort(unique(at))) {
          J <- which(at == j)
          g <- if (length(J) == length(at)) 1 else
            det(R[J, J, drop = FALSE]) * det(R[-J, -J, drop = FALSE]) / dR
          value <- g^(1 / length(J))
          if (!is.finite(value) || j > length(labels)) next
          out <- c(out, line("vif", word(labels[[j]]), num(value), num(length(J))))
          if (value > best) {
            best <- value
            best_term <- labels[[j]]
          }
          if (value > 5) {
            flagged <- flagged + 1L
            shares <- any(vapply(setdiff(seq_along(labels), j), function(q) {
              length(intersect(vars[[j]], vars[[q]])) > 0L
            }, TRUE))
            if (!shares) design <- FALSE
          }
        }
        if (is.finite(best)) {
          look <- if (flagged == 0L) FALSE else if (design) "design" else TRUE
          out <- c(out, check("tangle", look, best, what = best_term))
        }
      }
    }
    # a straight line in the logit: Box and Tidwell
    mf <- stats::model.frame(m)
    tested <- Filter(function(l) {
      l %in% names(mf) && is.numeric(mf[[l]]) && !is.matrix(mf[[l]]) &&
        all(is.finite(mf[[l]])) && all(mf[[l]] > 0) && length(unique(mf[[l]])) > 2L
    }, labels)
    if (length(tested) >= 1L && length(tested) <= 50L && nrow(mf) == n) {
      extra <- vapply(tested, function(l) mf[[l]] * log(mf[[l]]), numeric(n))
      if (!is.matrix(extra)) extra <- matrix(extra, ncol = length(tested))
      X1 <- X[, !is.na(b), drop = FALSE]
      wide <- suppressWarnings(stats::glm.fit(cbind(X1, extra), y, family = stats::binomial()))
      added <- wide$rank - m$rank
      lr <- m$deviance - wide$deviance
      if (added >= 1L && is.finite(lr)) {
        lr <- max(lr, 0)
        pv <- stats::pchisq(lr, added, lower.tail = FALSE)
        out <- c(out, check("logit", pv < 0.05, lr, pv, added, NA, NA,
                            paste(tested, collapse = ", ")))
      }
    }
    # influence: Cook's distance over 4/n
    cd <- tryCatch(stats::cooks.distance(m), error = function(e) rep(NA_real_, n))
    ok <- is.finite(cd)
    if (any(ok) && length(cd) == n) {
      cut <- 4 / n
      big <- which(ok & cd > cut)
      big <- big[order(cd[big], decreasing = TRUE)]
      top <- which.max(ifelse(ok, cd, -Inf))
      out <- c(out, check("influence", length(big) > 0L, cd[[top]], NA, length(big), NA, cut,
                          rows[[top]]))
      for (i in utils::head(big, 20L)) {
        out <- c(out, line("case", word(rows[[i]]), num(cd[[i]]), num(i)))
      }
    }
    # what the cards draw
    rs <- tryCatch(as.numeric(stats::rstandard(m)), error = function(err) rep(NA_real_, n))
    at <- which(is.finite(rs))
    if (length(at) >= 3L && length(rs) == n) {
      short <- function(x) if (is.finite(x)) sprintf("%.6g", x) else "NA"
      thin <- function(q, most) unique(round(seq(1, q, length.out = min(q, most))))
      drawn <- at[thin(length(at), 2000L)]
      out <- c(out, vapply(drawn, function(i) {
        line("pt", num(i), short(eta[[i]]), short(rs[[i]]), short(cd[[i]]))
      }, ""))
      sm <- tryCatch(stats::lowess(eta[drawn], rs[drawn]), error = function(err) NULL)
      if (!is.null(sm)) {
        out <- c(out, vapply(thin(length(sm$x), 60L), function(j) {
          line("smooth", short(sm$x[[j]]), short(sm$y[[j]]))
        }, ""))
      }
    }
    out
  }
  # P8.7.2: the fitted model behind a linear model's summary, for its checks.
  # It is the object `summary(x)` names when that is the model the summary
  # came from; otherwise the call is run again, only when it is `lm()` and
  # every argument is a name, a formula or a constant (a data argument that is
  # an expression is never run again). NULL when neither gives this model.
  cur_expr <- NULL
  # P8.7o: the same for a logistic model, from `glm()`, whose call may also
  # name its family as `binomial(link = "logit")` with constant arguments.
  lm_model <- function(v) {
    model_of(v, "lm", "lm", function(m) {
      r <- stats::residuals(m)
      w <- m$weights
      # summary.lm keeps weighted residuals, without the rows of weight 0
      if (!is.null(w)) r <- (sqrt(w) * r)[w != 0]
      isTRUE(all.equal(unname(r), unname(v$residuals)))
    })
  }
  glm_model <- function(v) {
    nb <- inherits(v, "summary.negbin")
    model_of(v, if (nb) "glm.nb" else "glm", if (nb) c("negbin", "glm", "lm") else c("glm", "lm"), function(m) {
      isTRUE(all.equal(unname(stats::residuals(m, type = "deviance")),
                       unname(v$deviance.resid)))
    })
  }
  # a call of stats' own `name`, written `name` or `stats::name`
  stats_fn <- function(f, name) {
    identical(f, call("::", quote(stats), as.name(name))) ||
      (identical(f, as.name(name)) &&
         identical(get0(name, envir = globalenv()), get(name, envir = asNamespace("stats"))))
  }
  model_of <- function(v, fun, cls, same) {
    e <- cur_expr
    if (printed_summary(e)) e <- e[[2L]]
    obj <- ""
    m <- NULL
    if (is.call(e) && length(e) == 2L && is.null(names(e)) && is.name(e[[2L]]) &&
        (identical(e[[1L]], quote(summary)) || identical(e[[1L]], quote(base::summary)))) {
      obj <- as.character(e[[2L]])
      m <- get0(obj, envir = globalenv(), inherits = FALSE)
    }
    cl <- v$call
    constant <- function(a) is.name(a) || (is.atomic(a) && length(a) <= 1L)
    # glm.nb: MASS's own, written `MASS::glm.nb`, or `glm.nb` once MASS is attached
    mass_fn <- function(f, name) {
      identical(f, call("::", quote(MASS), as.name(name))) ||
        (identical(f, as.name(name)) &&
           identical(get0(name, envir = globalenv()), get(name, envir = asNamespace("MASS"))))
    }
    # zeroinfl: pscl's own, written `pscl::zeroinfl`, or `zeroinfl` once pscl is attached
    pscl_fn <- function(f, name) {
      identical(f, call("::", quote(pscl), as.name(name))) ||
        (identical(f, as.name(name)) &&
           identical(get0(name, envir = globalenv()), get(name, envir = asNamespace("pscl"))))
    }
    is_glm <- fun %in% c("glm", "glm.nb", "zeroinfl")
    fn_ok <- is.call(cl) &&
      (if (identical(fun, "glm.nb")) mass_fn(cl[[1L]], fun)
       else if (identical(fun, "zeroinfl")) pscl_fn(cl[[1L]], fun)
       else stats_fn(cl[[1L]], fun))
    plain <- fn_ok && all(vapply(as.list(cl)[-1L], function(a) {
      constant(a) || (is.call(a) && identical(a[[1L]], as.name("~"))) ||
        (identical(fun, "glm") && is.call(a) &&
           (stats_fn(a[[1L]], "binomial") || stats_fn(a[[1L]], "poisson")) &&
           all(vapply(as.list(a)[-1L], function(x) is.atomic(x) && length(x) <= 1L, TRUE))) ||
        # an offset of base R's log() of a name: `offset = log(days)`
        (is_glm && is.call(a) && length(a) == 2L && is.name(a[[2L]]) &&
           identical(a[[1L]], as.name("log")) &&
           identical(get0("log", envir = globalenv()), base::log))
    }, TRUE))
    if (!identical(class(m), cls)) {
      obj <- ""
      m <- if (plain) {
        tryCatch(suppressWarnings(eval(cl, globalenv())), error = function(err) NULL)
      }
    }
    if (!identical(class(m), cls) || !same(m)) {
      return(NULL)
    }
    text <- if (plain) paste(deparse(cl, width.cutoff = 500L), collapse = " ") else ""
    if (nchar(text) > 1000L || grepl("[[:cntrl:]]", text)) text <- ""
    list(m = m, obj = obj, call = text)
  }
  # The checks of an unweighted linear model, by fixed rules in base R:
  # `check<TAB>kind<TAB>status<TAB>number<TAB>p<TAB>df1<TAB>df2<TAB>cut<TAB>word`
  # lines (status fine, look or design), `vif` lines per term and `case` lines
  # for the cases that pull the line (see crates/rproto/src/model.rs).
  lm_checks <- function(v, num, word, line) {
    found <- lm_model(v)
    if (is.null(found)) return(character())
    m <- found$m
    out <- c(line("object", word(found$obj)), line("call", found$call))
    if (!is.null(m$weights)) return(c(out, line("skipped", "weights")))
    if (!is.null(m$offset)) return(c(out, line("skipped", "offset")))
    if (m$rank < 1L) return(out)
    e <- stats::residuals(m)
    n <- length(e)
    p <- m$rank
    if (n < p + 3L || n > 1e7 || !all(is.finite(e))) return(out)
    X <- stats::model.matrix(m)
    keep <- m$qr$pivot[seq_len(p)]
    X <- X[, keep, drop = FALSE]
    fit <- stats::fitted(m)
    y <- fit + e
    has_int <- identical(as.integer(attr(stats::terms(m), "intercept")), 1L)
    check <- function(kind, look, stat, pv = NA, df1 = NA, df2 = NA, cut = NA, what = "") {
      status <- if (identical(look, "design")) "design" else if (isTRUE(look)) "look" else "fine"
      line("check", kind, status, num(stat), num(pv), num(df1), num(df2), num(cut), word(what))
    }
    # spread: Breusch and Pagan's test in Koenker's studentized form, n times
    # the R-squared of the squared residuals on the model's predictors
    u <- e^2
    if (has_int && p >= 2L && stats::var(u) > 0) {
      a <- stats::lm.fit(X, u)
      r2 <- 1 - sum(a$residuals^2) / sum((u - mean(u))^2)
      bp <- n * r2
      pb <- stats::pchisq(bp, p - 1L, lower.tail = FALSE)
      out <- c(out, check("spread", pb < 0.05, bp, pb, p - 1L))
    }
    # normal residuals: Shapiro and Wilk's test (R's own, for 3 to 5000 rows)
    if (n >= 3L && n <= 5000L && diff(range(e)) > 0) {
      sw <- stats::shapiro.test(e)
      out <- c(out, check("normal", sw$p.value < 0.05, sw$statistic[[1L]], sw$p.value))
    }
    # functional form: Ramsey's RESET, the squares and cubes of the fitted
    # values added (centered and scaled, which spans the same columns), an F test
    sf <- stats::sd(fit)
    if (has_int && p >= 2L && is.finite(sf) && sf > 0) {
      z <- (fit - mean(fit)) / sf
      b <- stats::lm.fit(cbind(X, z^2, z^3), y)
      rss0 <- sum(e^2)
      rss1 <- sum(b$residuals^2)
      df2 <- n - b$rank
      if (b$rank == p + 2L && df2 >= 1L && rss1 > 0) {
        f <- ((rss0 - rss1) / 2) / (rss1 / df2)
        pf <- stats::pf(f, 2, df2, lower.tail = FALSE)
        out <- c(out, check("form", pf < 0.05, f, pf, 2L, df2))
      }
    }
    # predictors not tangled: the variance inflation factor of each term,
    # generalized (Fox and Monette 1992) for a term of several columns and
    # given on the VIF's scale, GVIF^(1/df). Over 5 is worth a look, unless
    # each such term shares a variable with another (x and its square, x and
    # x:z): then the tangle comes from the design.
    labels <- attr(stats::terms(m), "term.labels")
    asg <- m$assign[keep]
    if (has_int && length(labels) >= 2L && ncol(X) >= 3L && ncol(X) <= 200L) {
      cols <- which(asg > 0L)
      R <- suppressWarnings(stats::cor(X[, cols, drop = FALSE]))
      dR <- if (all(is.finite(R))) det(R) else NA
      if (is.finite(dR) && dR > 0) {
        at <- asg[cols]
        vars <- lapply(labels, function(l) {
          tryCatch(all.vars(str2lang(l)), error = function(err) l)
        })
        flagged <- 0L
        design <- TRUE
        best <- -Inf
        best_term <- ""
        for (j in sort(unique(at))) {
          J <- which(at == j)
          g <- if (length(J) == length(at)) 1 else
            det(R[J, J, drop = FALSE]) * det(R[-J, -J, drop = FALSE]) / dR
          value <- g^(1 / length(J))
          if (!is.finite(value) || j > length(labels)) next
          out <- c(out, line("vif", word(labels[[j]]), num(value), num(length(J))))
          if (value > best) {
            best <- value
            best_term <- labels[[j]]
          }
          if (value > 5) {
            flagged <- flagged + 1L
            shares <- any(vapply(setdiff(seq_along(labels), j), function(k) {
              length(intersect(vars[[j]], vars[[k]])) > 0L
            }, TRUE))
            if (!shares) design <- FALSE
          }
        }
        if (is.finite(best)) {
          look <- if (flagged == 0L) FALSE else if (design) "design" else TRUE
          out <- c(out, check("tangle", look, best, what = best_term))
        }
      }
    }
    # cases that pull the line: Cook's distance over 4/n, the largest first
    cd <- stats::cooks.distance(m)
    ok <- is.finite(cd)
    if (any(ok)) {
      cut <- 4 / n
      rows <- if (is.null(names(cd))) as.character(seq_along(cd)) else names(cd)
      big <- which(ok & cd > cut)
      big <- big[order(cd[big], decreasing = TRUE)]
      top <- which.max(ifelse(ok, cd, -Inf))
      out <- c(out, check("pull", length(big) > 0L, cd[[top]], NA, length(big), NA, cut, rows[[top]]))
      for (i in utils::head(big, 20L)) {
        out <- c(out, line("case", word(rows[[i]]), num(cd[[i]]), num(i)))
      }
    }
    # what the cards draw: each row's fitted value, standardized residual and
    # Cook's distance (2000 rows at most, evenly spread), the normal Q-Q
    # points (500 at most) and the line through their quartiles, a lowess
    # smooth of the residuals on the fitted values, and the residuals' shape:
    # skewness, excess kurtosis, and the spread of the top third of fitted
    # values over the bottom third's
    rs <- tryCatch(as.numeric(stats::rstandard(m)), error = function(err) rep(NA_real_, n))
    at <- which(is.finite(rs) & is.finite(fit))
    if (length(at) >= 3L && length(rs) == n) {
      short <- function(x) if (is.finite(x)) sprintf("%.6g", x) else "NA"
      thin <- function(k, most) unique(round(seq(1, k, length.out = min(k, most))))
      drawn <- at[thin(length(at), 2000L)]
      out <- c(out, vapply(drawn, function(i) {
        line("pt", num(i), short(fit[[i]]), short(rs[[i]]), short(cd[[i]]))
      }, ""))
      s <- sort(rs[at])
      th <- stats::qnorm(stats::ppoints(length(s)))
      out <- c(out, vapply(thin(length(s), 500L), function(j) {
        line("qq", short(th[[j]]), short(s[[j]]))
      }, ""))
      yq <- stats::quantile(s, c(0.25, 0.75), names = FALSE)
      xq <- stats::qnorm(c(0.25, 0.75))
      if (diff(yq) > 0) {
        slope <- diff(yq) / diff(xq)
        out <- c(out, line("qqline", num(yq[[1L]] - slope * xq[[1L]]), num(slope)))
      }
      sm <- tryCatch(stats::lowess(fit[drawn], rs[drawn]), error = function(err) NULL)
      if (!is.null(sm)) {
        out <- c(out, vapply(thin(length(sm$x), 60L), function(j) {
          line("smooth", short(sm$x[[j]]), short(sm$y[[j]]))
        }, ""))
      }
      ez <- e - mean(e)
      sz <- sqrt(mean(ez^2))
      by_fit <- at[order(fit[at])]
      third <- max(2L, length(by_fit) %/% 3L)
      low <- stats::sd(rs[utils::head(by_fit, third)])
      high <- stats::sd(rs[utils::tail(by_fit, third)])
      if (sz > 0) {
        out <- c(out, line("shape", num(mean((ez / sz)^3)), num(mean((ez / sz)^4) - 3),
                           num(if (is.finite(low) && low > 0) high / low else NA)))
      }
    }
    out
  }
  write_table <- function(id, title, g, text, above = "", below = "", model = "",
                          kind = or_else(g$kind, "")) {
    table_no <<- table_no + 1L
    name <- sprintf("%s-t%d.rct", id, table_no)
    rows <- vapply(seq_along(g$rows), function(i) {
      paste(vapply(c(g$rows[[i]], g$cells[i, ]), esc, ""), collapse = "\t")
    }, "")
    lines <- c("RCT1", esc(title), esc(g$corner),
               paste(vapply(g$cols, esc, ""), collapse = "\t"),
               paste(as.integer(g$num), collapse = "\t"),
               rows, "TEXT", esc(text), "ABOVE", esc(above), "BELOW", esc(below),
               if (nzchar(model)) c("MODEL", esc(model)),
               if (nzchar(kind)) c("KIND", esc(kind)))
    out <- file(file.path(table_dir, name), open = "wb")
    on.exit(close(out))
    writeLines(enc2utf8(lines), out, useBytes = TRUE)
    name
  }
  printed <- function(v) {
    text <- utils::capture.output(print(v))
    if (length(text) == 0L) "" else paste0(paste(text, collapse = "\n"), "\n")
  }
  # TRUE when `v` went out as tables; FALSE to print it as usual
  as_tables <- function(id, v) {
    if (!nzchar(table_dir) || !isTRUE(getOption("rcraft.tables", TRUE)) || sink.number() > 0L) {
      return(FALSE)
    }
    if (zi_summary(v)) {
      shown <- tryCatch(zi_tables(id, v, utils::capture.output(print(v))), error = function(e) FALSE)
      if (isTRUE(shown)) return(TRUE)
    }
    if (inherits(v, c("summary.lm", "summary.glm", "anova", "coeftest", "summary.aov"))) {
      lines <- utils::capture.output(print(v))
      inner <- inner_grid(v, lines)
      if (!is.null(inner)) {
        text <- paste0(paste(lines, collapse = "\n"), "\n")
        model <- tryCatch(if (glm_summary(v)) glm_facts(v) else lm_facts(v),
                          error = function(e) "")
        kind <- if (inherits(v, c("anova", "summary.aov"))) {
          "anova"
        } else if (inherits(v, "coeftest")) {
          "coef"
        } else {
          "model"
        }
        title <- if (kind == "model") model_title(v) else ""
        g <- inner$g
        if (kind == "model") g$corner <- tryCatch(outcome_of(v$call), error = function(e) "")
        emit("TABLE", id, esc(write_table(id, title, g, text, inner$above, inner$below, model,
                                          kind = kind)))
        return(TRUE)
      }
    }
    om <- tryCatch(other_model(v), error = function(e) NULL)
    if (!is.null(om)) {
      lines <- utils::capture.output(print(v))
      at <- if (nzchar(om$from)) grep(om$from, lines)[1L] else 0L
      inner <- if (is.na(at)) NULL else printed_grid(lines, om$rows, om$cols, from = at + 1L)
      if (!is.null(inner)) {
        text <- paste0(paste(lines, collapse = "\n"), "\n")
        g <- inner$g
        g$corner <- om$outcome
        emit("TABLE", id, esc(write_table(id, om$title, g, text, inner$above, inner$below,
                                          kind = "model")))
        return(TRUE)
      }
    }
    if (inherits(v, "htest")) {
      lines <- utils::capture.output(print(v))
      h <- tryCatch(htest_parts(v, lines), error = function(e) NULL)
      if (!is.null(h)) {
        text <- paste0(paste(lines, collapse = "\n"), "\n")
        emit("TABLE", id, esc(write_table(id, h$title, h$g, text, h$above, h$below, kind = "test")))
        return(TRUE)
      }
    }
    g <- grid_of(v)
    parts <- if (!is.null(g)) {
      list(list(title = "", g = g))
    } else if (is.list(v) && !is.object(v) && length(v) >= 1L && length(v) <= 20L &&
               !is.null(names(v)) && all(nzchar(names(v))) &&
               identical(names(attributes(v)), "names")) {
      gs <- lapply(v, grid_of)
      if (any(vapply(gs, is.null, TRUE))) return(FALSE)
      Map(function(t, g) list(title = t, g = g), names(v), gs)
    } else {
      return(FALSE)
    }
    # all the text goes with the first table, so the log reads as R printed it
    text <- printed(v)
    names <- character()
    for (i in seq_along(parts)) {
      p <- parts[[i]]
      names <- c(names, write_table(id, p$title, p$g, if (i == 1L) text else ""))
    }
    for (name in names) emit("TABLE", id, esc(name))
    TRUE
  }

  # `print(summary(...))` at the top level, with R's own print and summary
  printed_summary <- function(e) {
    is_fn <- function(f, name) {
      identical(f, as.name(name)) || identical(f, call("::", quote(base), as.name(name)))
    }
    is.call(e) && length(e) == 2L && is.null(names(e)) && is_fn(e[[1L]], "print") &&
      is.call(e[[2L]]) && is_fn(e[[2L]][[1L]], "summary") &&
      identical(get0("print", envir = globalenv()), base::print) &&
      identical(get0("summary", envir = globalenv()), base::summary)
  }

  # RCraft has no step-by-step debugger and R's would read the next request as
  # its commands, leaving the session half inside it (`debug:` lines under every
  # later call). browser(), debug() and debugonce() are put on the search path as
  # notes that do nothing, ahead of base's; undebug() and trace() still work.
  debug_stubs <- function(where) {
    note <- function(what) {
      force(what)
      function(...) {
        warning(what, " is not available in RCraft: there is no step-by-step debugger. ",
                "Use print() or cat() inside the function to see what it holds.",
                call. = FALSE)
        invisible(NULL)
      }
    }
    for (name in c("browser", "debug", "debugonce")) {
      assign(name, note(paste0(name, "()")), envir = where)
    }
  }

  # one request, from either route: runs `code` as run `id` and sends its frames
  run_code <- function(id, code) {
    Encoding(code) <- "UTF-8"
    # Sys.sleep() looks for interrupts, so a stale one is taken here
    tryCatch(allowInterrupts(Sys.sleep(0)), interrupt = function(i) NULL)
    emit("BEGIN", id)
    cur_run <<- id
    page_no <<- 0L
    table_no <<- 0L
    status <- "ok"
    tryCatch(
      withCallingHandlers(
        allowInterrupts({
          exprs <- parse(text = code, keep.source = FALSE)
          for (e in exprs) {
            cur_expr <<- e
            # print(summary(m)), as the model dialogs write it so that their
            # code prints under source() too: a linear model's summary comes
            # to Results as summary(m) typed alone does (P8.7.1), and a
            # logistic model's too (P8.7o)
            if (printed_summary(e)) {
              v <- eval(e[[2L]], globalenv())
              shown <- (identical(class(v), "summary.lm") || glm_summary(v) || zi_summary(v) ||
                        !is.null(tryCatch(other_model(v), error = function(e) NULL))) &&
                tryCatch(as_tables(id, v), error = function(err) FALSE)
              if (!shown) print(v)
              next
            }
            r <- withVisible(eval(e, globalenv()))
            if (r$visible) {
              shown <- tryCatch(as_tables(id, r$value), error = function(err) FALSE)
              if (!shown) print(r$value)
            }
          }
        }),
        warning = function(w) {
          warn <- getOption("warn", 0)
          # warn >= 2: R itself turns the warning into an error
          if (is.numeric(warn) && length(warn) == 1L && warn >= 2) {
            return()
          }
          if (!is.numeric(warn) || length(warn) != 1L || warn >= 0) {
            emit("WARN", id, esc(conditionMessage(w)))
          }
          # a warning raised with signalCondition() has nothing to muffle
          tryInvokeRestart("muffleWarning")
        }
      ),
      interrupt = function(i) status <<- "interrupted",
      error = function(e) {
        status <<- "error"
        call <- conditionCall(e)
        text <- if (is.null(call)) "" else paste(deparse(call, nlines = 1L), collapse = " ")
        # this loop's own calls are not the user's: a top-level stop() or a
        # syntax error should read "Error: message", not name them
        if (text %in% c("eval(e, globalenv())", "parse(text = code, keep.source = FALSE)")) text <- ""
        emit("ERROR", id, esc(conditionMessage(e)), esc(text))
      }
    )
    if (nzchar(plot_dir)) try(snap(), silent = TRUE)
    end_sinks(id)
    flush(stdout())
    # tell the reader of standard error that everything for this run is written
    cat(token, "\tSYNC\t", id, "\n", sep = "", file = stderr())
    flush(stderr())
    emit("END", id, status)
  }

  run_one <- function(id, n) {
    code <- readChar(con, n, useBytes = TRUE)
    run_code(id, code)
    if (!con_ok()) con <<- file("stdin", "rb")
  }

  if (console) {
    # pieces of the next request's code, as RCraft typed them
    pending <- character()
    put <- function(piece) {
      pending <<- c(pending, piece)
      invisible()
    }
    run <- function(id) {
      code <- paste(pending, collapse = "")
      pending <<- character()
      suspendInterrupts(run_code(as.character(id), code))
      invisible()
    }
    # on the search path, not in the workspace, so rm(list = ls()) keeps them
    where <- attach(NULL, name = "rcraft:session")
    assign(".rcraft_put", put, envir = where)
    debug_stubs(where)
    assign(".rcraft_run", run, envir = where)
    # the pool's R code (pool.R) sends its request frames through this
    assign(".rcraft_emit", emit, envir = where)
    # In a browser (webR) packages come from webR's own package site, not
    # from CRAN: install.packages() hands the names to webR's installer. Only
    # this one function: webR's shim_install() also replaces library() and
    # requireNamespace(), which then return NULL for a missing package.
    if (requireNamespace("webr", quietly = TRUE)) {
      assign("install.packages", function(pkgs, repos = NULL, ...) {
        # an r-universe named in repos is searched first (its browser builds), then
        # webR's own site; CRAN addresses are dropped, CRAN has no browser builds
        extra <- as.character(repos)
        extra <- extra[grepl("^https://[A-Za-z0-9.-]+\\.r-universe\\.dev/?$", extra)]
        if (length(extra)) {
          webr::install(as.character(pkgs), repos = c(extra, "https://repo.r-wasm.org"))
        } else {
          webr::install(as.character(pkgs))
        }
        # R remembers installed.packages() in a temporary file, and webR's file
        # system does not always make it look old: forget it, so the Packages
        # window and library() see what was just installed
        unlink(list.files(tempdir(), "^libloc_", full.names = TRUE))
        # webR stops in officer (Word files) when it is loaded before zip and
        # xml2 are, so these two small packages are loaded first, whatever
        # was installed and whatever loads next
        for (p in c("zip", "xml2")) {
          if (nzchar(system.file(package = p))) try(loadNamespace(p), silent = TRUE)
        }
        invisible()
      }, envir = where)
      # webR cannot end its process (q() leaves R stuck mid-exit): tell the
      # host, which ends this R and starts a new one, as it does when R dies
      quit_here <- function(save = "default", status = 0, runLast = TRUE) {
        emit("QUIT")
        stop("R was asked to quit; RCraft starts a new R", call. = FALSE)
      }
      # the desktop's R on Windows prints straight quotes, webR's R curly ones:
      # the browser prints what the desktop does
      options(useFancyQuotes = FALSE)
      # parallel::detectCores() asks the system, which a browser has not: it gives NA
      cores <- getOption("rcraft.cores")
      if (is.numeric(cores) && length(cores) == 1L && !is.na(cores) && cores >= 1) {
        local({
          ns <- asNamespace("parallel")
          cores <- as.integer(cores)
          if (bindingIsLocked("detectCores", ns)) unlockBinding("detectCores", ns)
          assign("detectCores", function(all.tests = FALSE, logical = TRUE) cores, envir = ns)
          lockBinding("detectCores", ns)
        })
      }
      assign("q", quit_here, envir = where)
      assign("quit", quit_here, envir = where)
    }
    emit("READY", R.version.string, Sys.getpid())
    return(invisible())
  }

  # on the search path, not in the workspace (the browser edition does the same)
  debug_stubs(attach(NULL, name = "rcraft:session"))
  emit("READY", R.version.string, Sys.getpid())
  done <- FALSE
  # Interrupts stay suspended for the whole loop, between requests as well as
  # within one, and are allowed only inside run_one() (around the stale-interrupt
  # drop and around the user's code). A SIGINT that lands just as a run ends is
  # then held until the next run's drop. Were they allowed again between two
  # requests, R would raise it at its next periodic check, which can fall where
  # no handler is set yet, and the interrupt would unwind to the top level of
  # this script and end R.
  suspendInterrupts({
    while (!done) {
      tryCatch({
        header <- readLines(con, n = 1L, warn = FALSE)
        if (length(header) == 0L) {
          done <- TRUE # the parent closed the pipe
        } else if (nzchar(header)) {
          parts <- strsplit(header, " ", fixed = TRUE)[[1L]]
          if (identical(parts[[1L]], "QUIT")) {
            done <- TRUE
          } else if (identical(parts[[1L]], "RUN") && length(parts) == 3L) {
            run_one(parts[[2L]], as.integer(parts[[3L]]))
          }
        }
      },
      interrupt = function(i) NULL
      )
    }
  })
  quit(save = "no", status = 0L)
})
