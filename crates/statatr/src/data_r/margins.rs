//! P2B.4, `margins` after `regress`, `logit`, `probit`, `poisson` and
//! `nbreg`.
//!
//! Stata's `margins` averages a prediction over the estimation sample after
//! setting some variables to chosen values, and gives the standard error by
//! the delta method. The translation does the same in R, from the model
//! matrix, so the answers are Stata's and not those of an R package that
//! averages differently:
//!
//! - the rows are the estimation sample as it was when the model was fitted
//!   (`stata_data`, Stata's `e(sample)`); a command between the model and
//!   `margins` that may have changed the data makes `margins` refuse, since
//!   Stata would use the changed values;
//! - the prediction is the model's default one (`xb` after regress, `pr`
//!   after logit and probit, `n` after poisson and nbreg, so the exposure is
//!   in it), or the one `predict()` names;
//! - `dydx(x)` of a continuous variable is the average of the derivative of
//!   the prediction, worked out through the model matrix, so `c.x##c.x` and
//!   interactions are right; of a factor variable it is the average change
//!   from the base level to each other level, as Stata's is;
//! - `margins g` and `at()` set the variable for every row and average;
//!   `atmeans` sets the covariates to their means first;
//! - the standard errors are the delta method's with the model's own
//!   variance (robust or clustered when the model was), and the tests are t
//!   tests where the model has residual degrees of freedom, as Stata's are.

use super::model::{Estimates, Fit};
use super::stats::r_logical;
use super::*;

/// Predictive margins and average marginal effects with delta-method errors.
pub(super) const MARGINS_HELPER: &str = r##"stata_margins <- function(fit, data, b, V, df = Inf, type = "response", terms = list(),
                          within = character(), at = list(), dydx = character(), eyex = character(),
                          dyex = character(), eydx = character(), factors = character(),
                          atmeans = FALSE, level = 0.95, expression = "", outcomes = NULL,
                          compare = "", unconditional = NULL, w = NULL, mcomp = "", dydx_levels = list()) {
  plain <- function(v) if (inherits(v, "haven_labelled")) as.vector(unclass(v)) else v
  data <- as.data.frame(lapply(data, plain), check.names = FALSE)
  tt <- stats::delete.response(stats::terms(fit))
  kind <- if (inherits(fit, "polr")) "polr" else if (inherits(fit, "multinom")) "multinom" else "glm"
  # after stcox the default prediction is the relative hazard, exp(xb)
  # after clogit, pu0 is invlogit(xb), the fixed effect taken as zero
  fam <- if (inherits(fit, "glm")) fit$family else if (inherits(fit, "coxph")) list(linkinv = exp, mu.eta = exp) else if (inherits(fit, "stata_clogit_mfit")) list(linkinv = stats::plogis, mu.eta = stats::dlogis) else stats::gaussian()
  xnames <- if (kind == "multinom") colnames(stats::model.matrix(fit)) else names(stats::coef(fit))
  if (kind == "glm") {
    b <- b[xnames]
    V <- V[xnames, xnames, drop = FALSE]
  }
  # Stata sets a variable to an at() value or a mean as a float, which moves
  # the margin in about the eighth digit (checked in Stata 19)
  fl <- function(x) readBin(writeBin(as.numeric(x), raw(), size = 4), "double", size = 4, n = length(x))
  # atmeans: each variable at its mean, a factor's indicators at theirs, and
  # every column of the design the product of its parts
  part_mean <- function(p, nd, sv = NULL, h = 0) {
    if (p == "(Intercept)") return(1)
    m <- regmatches(p, regexec("^(factor|stata_ib)\\(([^,()]+)(, \"[^\"]*\")?\\)(.+)$", p))[[1]]
    if (length(m)) return(fl(mean(as.character(nd[[m[3]]]) == m[5])))
    m <- regmatches(p, regexec("^I\\(([^()^]+)\\^([0-9]+)\\)$", p))[[1]]
    if (length(m)) return((fl(mean(nd[[m[2]]])) + if (identical(m[2], sv)) h else 0)^as.integer(m[3]))
    fl(mean(nd[[p]])) + if (identical(p, sv)) h else 0
  }
  # sv, h: a variable moved by h for a derivative (after the float at means)
  design <- function(nd, sv = NULL, h = 0) {
    if (!atmeans && !is.null(sv)) nd[[sv]] <- nd[[sv]] + h
    mf <- stats::model.frame(tt, nd, xlev = fit$xlevels, na.action = stats::na.pass)
    X <- stats::model.matrix(tt, mf, contrasts.arg = fit$contrasts)[, xnames, drop = FALSE]
    off <- stats::model.offset(mf)
    if (is.null(off)) off <- 0
    if (atmeans) {
      row <- vapply(colnames(X), function(cn) prod(vapply(strsplit(cn, ":", fixed = TRUE)[[1]], part_mean, 0, nd = nd, sv = sv, h = h)), 0)
      X <- matrix(row, 1, dimnames = list(NULL, colnames(X)))
      off <- mean(off)
    }
    list(X = X, off = off)
  }
  # the probability of each outcome, in the order of the outcome values
  probs <- function(d, bb) {
    n <- nrow(d$X)
    if (kind == "polr") {
      eta <- drop(d$X %*% bb[xnames])
      z <- c(-Inf, bb[paste0("/cut", seq_along(fit$zeta))], Inf)
      F <- if (fit$method == "probit") stats::pnorm else stats::plogis
      return(matrix(vapply(seq_len(length(z) - 1), function(k) F(z[k + 1] - eta) - F(z[k] - eta), numeric(n)), n))
    }
    lev <- fit$lev
    E <- matrix(vapply(lev, function(l) {
      if (l == lev[1]) numeric(n) else drop(d$X %*% bb[paste0(l, ":", xnames)])
    }, numeric(n)), n)
    P <- exp(E) / rowSums(exp(E))
    P[, order(as.numeric(lev)), drop = FALSE]
  }
  pred <- function(d, bb, o = NULL) {
    if (!is.null(o)) return(probs(d, bb)[, o])
    eta <- drop(d$X %*% bb) + d$off
    if (type == "link") eta else fam$linkinv(eta)
  }
  vars <- all.vars(tt)
  offs <- attr(tt, "offset")
  if (length(offs) > 0) {
    used <- unlist(lapply(offs, function(i) all.vars(attr(tt, "variables")[[i + 1]])))
    vars <- setdiff(vars, used)
  }
  if (identical(dydx, "*")) dydx <- vars
  for (v in c(dydx, eyex, dyex, eydx)) {
    if (!v %in% vars) stop("invalid dydx() option;\n", v, " not found in list of covariates")
  }
  for (v in unlist(terms)) {
    if (!v %in% vars) stop(v, " not found in list of covariates")
  }
  levels_of <- function(v) sort(unique(data[[v]]))
  setv <- function(nd, vals) {
    for (v in names(vals)) nd[[v]] <- fl(vals[[v]])
    nd
  }
  # at(): a statistic of the estimation sample, or the values given
  stat <- function(s, v) {
    x <- sort(data[[v]][!is.na(data[[v]])])
    switch(s,
      mean = mean(x), median = , p50 = unname(stats::quantile(x, 0.5, type = 2)),
      min = min(x), max = max(x),
      unname(stats::quantile(x, as.numeric(sub("^p", "", s)) / 100, type = 2)))
  }
  ats <- list()
  for (a in at) {
    a <- lapply(stats::setNames(names(a), names(a)), function(v) {
      x <- a[[v]]
      if (is.character(x)) stat(x, v) else x
    })
    # the variables in the model's order (e(b)'s), the last changing fastest, as Stata 19
    # numbers the _at: regress y w c.a##c.p, at(p=(0 1) a=(0 1)) is w a p
    covs <- unique(sub("^.*\\.", "", unlist(strsplit(names(b), "#", fixed = TRUE))))
    a <- a[order(match(names(a), covs, nomatch = length(covs) + seq_along(a)))]
    g <- expand.grid(rev(a), KEEP.OUT.ATTRS = FALSE)[names(a)]
    for (r in seq_len(nrow(g))) ats[[length(ats) + 1]] <- as.list(g[r, , drop = FALSE])
  }
  at_names <- if (length(ats) > 0) paste0(seq_along(ats), "._at") else ""
  if (length(ats) == 0) ats <- list(list())
  # the marginlist: each term's cells, a term with # setting its variables together
  cells <- list(list(vals = list(), name = ""))
  if (length(terms) > 0) {
    cells <- list()
    for (tm in terms) {
      g <- expand.grid(rev(lapply(stats::setNames(tm, tm), levels_of)), KEEP.OUT.ATTRS = FALSE)[tm]
      for (r in seq_len(nrow(g))) {
        vals <- as.list(g[r, , drop = FALSE])
        cells[[length(cells) + 1]] <- list(vals = vals, name = paste(paste0(unlist(vals), ".", names(vals)), collapse = "#"))
      }
    }
  }
  # over(): each group of the estimation sample on its own
  groups <- list(list(rows = rep(TRUE, nrow(data)), name = ""))
  if (length(within) > 0) {
    g <- unique(data[within])
    g <- g[do.call(order, unname(as.list(g))), , drop = FALSE]
    groups <- lapply(seq_len(nrow(g)), function(r) {
      rows <- Reduce(`&`, lapply(within, function(w) data[[w]] == g[r, w]))
      list(rows = rows, name = paste(paste0(unlist(g[r, ]), ".", within), collapse = "#"))
    })
  }
  outs <- if (is.null(outcomes)) list(NULL) else as.list(outcomes)
  items <- list()
  wts <- list()
  cur_w <- NULL
  labels <- character()
  add <- function(f, label) {
    items[[length(items) + 1]] <<- f
    wts[length(items)] <<- list(cur_w)
    labels <<- c(labels, label)
  }
  join <- function(...) {
    p <- c(...)
    paste(p[nzchar(p)], collapse = "#")
  }
  effects <- list(dydx = dydx, eyex = eyex, dyex = dyex, eydx = eydx)
  any_effect <- length(unlist(effects)) > 0
  for (o in outs) {
    oname <- if (is.null(o)) "" else paste0(o, "._predict")
    for (ai in seq_along(ats)) {
      for (cl in cells) {
        for (gr in groups) {
          cur_w <- if (is.null(w)) NULL else w[gr$rows]
          nd <- setv(setv(data[gr$rows, , drop = FALSE], ats[[ai]]), cl$vals)
          where <- join(cl$name, at_names[min(ai, length(at_names))], gr$name)
          if (!any_effect) {
            local({
              d <- design(nd)
              oo <- o
              j <- join(oname, where)
              add(function(bb) pred(d, bb, oo), if (nzchar(j)) j else "_cons")
            })
          }
          for (e in names(effects)) {
            for (v in effects[[e]]) {
              lab <- if (nzchar(join(oname, where))) paste0(v, ":", join(oname, where)) else v
              if (v %in% names(factors)) {
                if (e != "dydx") stop(e, "(): ", v, " is a factor variable, which Stata does not allow here")
                lv <- levels_of(v)
                base <- if (is.na(factors[[v]])) lv[1] else as.numeric(factors[[v]])
                if (!all(dydx_levels[[v]] %in% setdiff(lv, base))) stop("margins: dydx() of a base or unseen level is not translated yet", call. = FALSE)
                local({
                  d0 <- design(setv(nd, stats::setNames(list(base), v)))
                  for (l in if (is.null(dydx_levels[[v]])) setdiff(lv, base) else dydx_levels[[v]]) {
                    local({
                      d1 <- design(setv(nd, stats::setNames(list(l), v)))
                      oo <- o
                      lab1 <- if (nzchar(join(oname, where))) paste0(l, ".", v, ":", join(oname, where)) else paste0(l, ".", v)
                      add(function(bb) pred(d1, bb, oo) - pred(d0, bb, oo), lab1)
                    })
                  }
                })
              } else {
                local({
                  x <- nd[[v]]
                  h <- 1e-4 * (mean(abs(x)) + 1e-4)
                  du <- design(nd, v, h)
                  dd <- design(nd, v, -h)
                  d <- design(nd)
                  xv <- if (atmeans) fl(mean(x)) else x
                  oo <- o
                  ee <- e
                  dX <- (du$X - dd$X) / (2 * h)
                  add(function(bb) {
                    # one outcome: the chain rule through the design, exactly;
                    # several: the outcome probabilities differenced
                    s <- if (is.null(oo)) {
                      g <- drop(dX %*% bb)
                      if (type == "link") g else fam$mu.eta(drop(d$X %*% bb) + d$off) * g
                    } else {
                      (pred(du, bb, oo) - pred(dd, bb, oo)) / (2 * h)
                    }
                    y <- pred(d, bb, oo)
                    switch(ee, dydx = s, eyex = s * xv / y, dyex = s * xv, eydx = s / y)
                  }, lab)
                })
              }
            }
          }
        }
      }
    }
  }
  # each item gives one value per row; the margin is their mean
  # with weights each item is the weighted mean over its rows, as Stata's
  avg <- function(v, j) {
    ww <- wts[[j]]
    if (is.null(ww) || length(v) == 1) mean(v) else sum(ww * v) / sum(ww)
  }
  m <- vapply(seq_along(items), function(j) avg(items[[j]](b), j), 0)
  J <- t(vapply(seq_along(items), function(i) vapply(seq_along(b), function(j) {
    f <- items[[i]]
    h <- 1e-5 * (abs(b[[j]]) + 1e-3)
    bp <- b
    bm <- b
    bp[j] <- b[j] + h
    bm[j] <- b[j] - h
    (avg(f(bp), i) - avg(f(bm), i)) / (2 * h)
  }, 0), numeric(length(b))))
  Vm <- J %*% V %*% t(J)
  if (!is.null(unconditional)) {
    # vce(unconditional): each row's part of the margin, (f_i - m) / N, and
    # its part through b, its influence on b times the Jacobian, summed in
    # squares (or by cluster) and scaled by the model's own small-sample
    # factor (so an effect the same in every row keeps the model's variance)
    vals <- lapply(items, function(f) f(b))
    IF <- unconditional$IF[, names(b), drop = FALSE]
    n <- nrow(IF)
    # with weights (svy) each row's part is w_i (f_i - m) / sum(w)
    own <- function(j) {
      ww <- wts[[j]]
      d0 <- rep_len(vals[[j]], n) - m[j]
      if (is.null(ww) || length(ww) != n) d0 / n else ww * d0 / sum(ww)
    }
    S <- matrix(vapply(seq_along(items), function(j) own(j) + drop(IF %*% J[j, ]), numeric(n)), n)
    if (!is.null(unconditional$cluster)) S <- rowsum(S, unconditional$cluster)
    Vm <- unconditional$c * crossprod(S)
  }
  names(m) <- labels
  dimnames(Vm) <- list(labels, labels)
  what <- if (length(dydx) > 0) "dy/dx" else if (length(eyex) > 0) "ey/ex" else if (length(dyex) > 0) "dy/ex" else if (length(eydx) > 0) "ey/dx" else "Margin"
  cat(if (any_effect) "Average marginal effects\n" else "Predictive margins\n")
  cat(sprintf("Number of obs = %d\n", nrow(data)))
  cat("Expression:", expression, "\n")
  wrt <- unlist(lapply(unlist(effects), function(v) if (is.null(dydx_levels[[v]])) v else paste0(dydx_levels[[v]], ".", v)))
  if (any_effect) cat(what, "wrt:", paste(wrt, collapse = " "), "\n")
  if (atmeans) cat("at: the covariates at their means\n")
  cat("\n")
  if (compare == "") {
    # post after factor effects: e(b) has the base levels too, as zeros, in
    # Stata's order (5b.actor after 4.actor)
    full_b <- m
    full_V <- Vm
    fterm <- sub("^[^.]*\\.", "", labels)
    if (any_effect && length(factors) && all(grepl("^[^.:#]+\\.[^.:#]+$", labels))) {
      nm <- character()
      src <- integer()
      for (j in seq_along(labels)) {
        v <- fterm[j]
        if (!v %in% names(factors)) {
          nm <- c(nm, labels[j])
          src <- c(src, j)
        } else if (!any(grepl(paste0("\\.", v, "$"), nm))) {
          lvv <- levels_of(v)
          base <- if (is.na(factors[[v]])) lvv[1] else as.numeric(factors[[v]])
          if (!is.null(dydx_levels[[v]])) lvv <- sort(unique(c(as.numeric(dydx_levels[[v]]), base)))
          for (l in lvv) {
            lab <- paste0(l, ".", v)
            nm <- c(nm, if (l == base) paste0(l, "b.", v) else lab)
            src <- c(src, if (l == base) NA else match(lab, labels))
          }
        }
      }
      have <- !is.na(src)
      full_b <- stats::setNames(rep(0, length(nm)), nm)
      full_b[have] <- m[src[have]]
      full_V <- matrix(0, length(nm), length(nm), dimnames = list(nm, nm))
      full_V[have, have] <- Vm[src[have], src[have]]
      # e(b) after post is laid out as Stata's: matrix list may show it
      attr(full_b, "stata_layout") <- TRUE
    } else if (any_effect && all(grepl("^[A-Za-z_][A-Za-z0-9_]*$", labels))) {
      attr(full_b, "stata_layout") <- TRUE
    }
    if (identical(mcomp, "bonferroni")) {
      # the p-values and intervals Bonferroni-adjusted within each term (as
      # Stata prints them; e(b) and e(V) are not changed)
      k <- as.numeric(table(fterm)[fterm])
      se <- sqrt(diag(Vm))
      z <- m / se
      p <- pmin(1, k * 2 * (if (is.finite(df)) stats::pt(-abs(z), df) else stats::pnorm(-abs(z))))
      q <- if (is.finite(df)) stats::qt(1 - (1 - level) / (2 * k), df) else stats::qnorm(1 - (1 - level) / (2 * k))
      cat(sprintf("%12s | %10s %10s %8s %7s   [%2.0f%% conf. interval] (Bonferroni)\n", "", what, "std. err.", if (is.finite(df)) "t" else "z", "P>|z|", 100 * level))
      for (j in seq_along(m)) cat(sprintf("%12s | %10.7g %10.7g %8.2f %7.3f %12.7g %12.7g\n", labels[j], m[j], se[j], z[j], p[j], m[j] - q[j] * se[j], m[j] + q[j] * se[j]))
      return(invisible(list(b = m, V = Vm, full_b = full_b, full_V = full_V)))
    }
    tab <- stata_coefs(m, Vm, df, level, label = what)
    return(invisible(list(b = m, V = Vm, table = tab, full_b = full_b, full_V = full_V, at = ats, df = df, level = level,
                          title = if (any_effect) "Average marginal effects" else "Predictive margins",
                          at_vars = if (length(at)) names(at[[1]]) else character())))
  }
  # contrasts of the margins of one term: each level against the first (r.),
  # every pair (pwcompare), or the joint test that they are all equal
  k <- length(m)
  if (k < 2) stop("a contrast needs at least two margins")
  lv <- sub("\\..*$", "", labels)
  term <- sub("^[^.]*\\.", "", labels)
  if (compare %in% c("r", "ar")) {
    # each term on its own: each level against the first (r.) or the one
    # before it (ar.)
    pairs <- NULL
    for (tm in unique(term)) {
      ix <- which(term == tm)
      if (length(ix) < 2) next
      from <- if (compare == "r") rep(ix[1], length(ix) - 1) else ix[-length(ix)]
      pairs <- cbind(pairs, rbind(from, ix[-1]))
    }
  } else {
    pairs <- if (compare == "pwcompare") utils::combn(k, 2) else rbind(1, 2:k)
  }
  L <- matrix(0, ncol(pairs), k)
  for (i in seq_len(ncol(pairs))) {
    L[i, pairs[2, i]] <- 1
    L[i, pairs[1, i]] <- -1
  }
  rownames(L) <- paste0(if (compare == "pwcompare") "" else compare, lv[pairs[2, ]], "vs", lv[pairs[1, ]], ".", term[pairs[2, ]])
  cc <- drop(L %*% m)
  Vc <- L %*% Vm %*% t(L)
  dimnames(Vc) <- list(rownames(L), rownames(L))
  if (compare == "contrast") {
    W <- drop(t(cc) %*% solve(Vc, cc))
    q <- length(cc)
    if (is.finite(df)) {
      F <- W / q
      p <- stats::pf(F, q, df, lower.tail = FALSE)
      cat(sprintf("Contrasts of predictive margins\n   df = %d   F = %.2f   P>F = %.4f   (denominator %g)\n", q, F, p, df))
      return(invisible(list(b = cc, V = Vc, F = F, df = q, df_r = df, p = p)))
    }
    p <- stats::pchisq(W, q, lower.tail = FALSE)
    cat(sprintf("Contrasts of predictive margins\n   df = %d   chi2 = %.2f   P>chi2 = %.4f\n", q, W, p))
    return(invisible(list(b = cc, V = Vc, chi2 = W, df = q, p = p)))
  }
  if (compare %in% c("r", "ar") && !is.finite(df)) {
    # Stata's tests first: each contrast, and each term's jointly
    cat("------------------------------------------------\n             |         df        chi2     P>chi2\n-------------+----------------------------------\n")
    ct <- term[pairs[2, ]]
    for (tm in unique(ct)) {
      ix <- which(ct == tm)
      cat(formatC(tm, width = 12), " |\n", sep = "")
      for (i in ix) {
        w1 <- cc[i]^2 / Vc[i, i]
        cat(sprintf("%12s |  %9d  %10.2f     %6.4f\n", sprintf("(%s vs %s) ", lv[pairs[2, i]], lv[pairs[1, i]]), 1L, w1, stats::pchisq(w1, 1, lower.tail = FALSE)))
      }
      wj <- drop(t(cc[ix]) %*% solve(Vc[ix, ix, drop = FALSE], cc[ix]))
      cat(sprintf("%12s |  %9d  %10.2f     %6.4f\n", "Joint ", length(ix), wj, stats::pchisq(wj, length(ix), lower.tail = FALSE)))
    }
    cat("------------------------------------------------\n\n")
  }
  tab <- stata_coefs(cc, Vc, df, level, label = "Contrast")
  invisible(list(b = cc, V = Vc, table = tab))
}
# the names Stata 19 gives margins' columns: the first level of each term is k bn.
# (1bn._at 2._at, 1bn.g 2.g 3.g), as colfullnames r(b) shows
stata_margins_names <- function(nm) {
  one <- grepl("^[0-9]+\\.[A-Za-z_][A-Za-z0-9_]*$", nm)
  term <- sub("^[0-9]+\\.", "", nm)
  first <- one & !duplicated(ifelse(one, term, paste0("\001", seq_along(nm))))
  ifelse(first, sub("^([0-9]+)\\.", "\\1bn.", nm), nm)
}
# r(table) of margins (not posted): b se z (t with the model's df) pvalue ll ul df crit
# eform, a column each margin
stata_margins_table <- function(m) {
  # with the base levels (0) when margins has them, as r(b)
  b <- if (is.null(m$full_b)) m$b else m$full_b
  se <- sqrt(pmax(diag(as.matrix(if (is.null(m$full_V)) m$V else m$full_V)), 0))
  df <- if (is.null(m$df)) Inf else m$df
  lv <- if (is.null(m$level)) 0.95 else m$level
  small <- is.finite(df)
  z <- ifelse(se > 0, b / se, NA)
  p <- if (small) 2 * stats::pt(-abs(z), df) else 2 * stats::pnorm(-abs(z))
  crit <- if (small) stats::qt((1 + lv) / 2, df) else stats::qnorm((1 + lv) / 2)
  tab <- rbind(b = b, se = se, z = z, pvalue = p, ll = ifelse(se > 0, b - crit * se, NA),
               ul = ifelse(se > 0, b + crit * se, NA), df = if (small) df else NA, crit = crit, eform = 0)
  if (small) rownames(tab)[3] <- "t"
  colnames(tab) <- stata_margins_names(names(b))
  tab
}
# marginsplot after margins with at(): the margins against the first at() variable,
# a line for each value of the others, with their intervals (drawn by ggplot2)
stata_marginsplot <- function(m, vars) {
  cat("\nVariables that uniquely identify margins: ", paste(vars, collapse = " "), "\n", sep = "")
  tab <- stata_margins_table(m)
  ats <- m$at
  if (length(ats) != ncol(tab)) stop("RCraft: marginsplot of these margins is not translated yet", call. = FALSE)
  d <- data.frame(x = vapply(ats, function(a) as.numeric(a[[vars[1]]]), 0), b = tab["b", ],
                  ll = tab["ll", ], ul = tab["ul", ])
  g <- ggplot2::ggplot(d, ggplot2::aes(x = x, y = b))
  if (length(vars) > 1) {
    d$grp <- vapply(ats, function(a) paste(vapply(vars[-1], function(v) paste0(v, "=", format(a[[v]])), ""), collapse = " "), "")
    g <- ggplot2::ggplot(d, ggplot2::aes(x = x, y = b, colour = grp, group = grp)) + ggplot2::labs(colour = NULL)
  }
  g + ggplot2::geom_line() + ggplot2::geom_point() +
    ggplot2::geom_errorbar(ggplot2::aes(ymin = ll, ymax = ul), width = 0) +
    ggplot2::labs(x = vars[1], y = "Linear prediction", title = "Adjusted predictions with 95% CIs")
}"##;

impl Session {
    pub(super) fn margins(
        &mut self,
        c: &Command,
        opts: &Opts,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        self.no_by(c, "margins")?;
        // after cmclogit: its own margins
        if matches!(&self.e_ret, super::returned::Returned::Program { cmd, .. } if cmd == "cmclogit")
        {
            return self.cm_margins(c, opts, out);
        }
        // after tobit, intreg, truncreg, cloglog, hetprobit and heckman: their own margins
        if let Some(cmd) = self.censored_active() {
            return self.censored_margins(c, opts, out, cmd);
        }
        // with weights the margins are weighted means, as Stata's; the means of
        // atmeans and at() statistics would need weighting too, not done yet
        if self.weighted_fit
            && (opts.has("atmeans", 5)
                || c.options.iter().any(|o| {
                    let a = o.arg().replace(' ', "");
                    o.is("at", 2)
                        && ["(mean)", "(median)", "(min)", "(max)", "(p"]
                            .iter()
                            .any(|s| a.contains(s))
                }))
        {
            return Err(no(
                "margins, atmeans or at() statistics after a weighted model are not translated yet",
            ));
        }
        let est_cmd = match &self.e_ret {
            super::returned::Returned::Kept { cmd, .. } if cmd != "margins" => Some(cmd.clone()),
            _ => None,
        };
        let est = self.estimates_for("margins")?;
        let name = est.fit.name();
        if est.fit == Fit::Suest {
            return self.margins_suest(c, opts, out, &est);
        }
        if est.fit == Fit::Margins {
            return Err(no("margins after margins, post is not translated yet"));
        }
        if est.fit == Fit::Nlsur {
            return self.nlsur_margins(c, opts, out);
        }
        if let Some(o) = opts.other(&[
            ("dydx", 4),
            ("eyex", 4),
            ("dyex", 4),
            ("eydx", 4),
            ("at", 2),
            ("atmeans", 5),
            ("over", 4),
            ("predict", 7),
            ("level", 3),
            ("post", 4),
            ("pwcompare", 2),
            ("contrast", 4),
            ("vce", 3),
            ("mcompare", 5),
        ]) {
            return Err(no(format!(
                "margins with the option {o} is not translated yet"
            )));
        }
        let unconditional = match opts.arg("vce", 3).as_deref().map(str::trim) {
            None | Some("delta") => false,
            Some(v) if v.len() >= 3 && "unconditional".starts_with(v) => {
                if !self.fit_robust {
                    // Stata's own words
                    return Err(no(
                        "option vce(unconditional) is allowed only after estimation with robust, \
                         semirobust, or linearized standard errors",
                    ));
                }
                if !matches!(
                    est.fit,
                    Fit::Regress | Fit::Logit | Fit::Probit | Fit::Poisson | Fit::Clogit
                ) {
                    return Err(no(format!(
                        "margins, vce(unconditional) after {name} is not translated yet"
                    )));
                }
                if self.changed_since_fit
                    || c.parts.if_exp.is_some()
                    || c.parts.in_range.is_some()
                    || opts.has("over", 4)
                    || opts.has("atmeans", 5)
                {
                    return Err(no(
                        "margins, vce(unconditional) with if, over(), atmeans or changed data is \
                         not translated yet",
                    ));
                }
                true
            }
            Some(other) => return Err(no(format!("margins, vce({other}) is not translated yet"))),
        };
        // the marginlist: factor variables of the model, alone or joined by #,
        // or one r.v (each level against the first)
        let mut terms = Vec::new();
        let mut compare = "";
        for w in c.parts.main.split_whitespace() {
            let w = if let Some(v) = w.strip_prefix("ar.") {
                compare = "ar";
                v
            } else if let Some(v) = w.strip_prefix("r.") {
                compare = "r";
                v
            } else {
                w
            };
            let mut term = Vec::new();
            for part in w.split('#') {
                let v = part.strip_prefix("i.").unwrap_or(part);
                if !est.factors.contains_key(v) {
                    return Err(no(format!(
                        "margins {w}: {v} is not in the model as a factor variable (i.{v}), as Stata requires"
                    )));
                }
                term.push(r_text(v));
            }
            terms.push(format!("c({})", term.join(", ")));
        }
        if opts.has("pwcompare", 2) {
            if compare == "r" {
                return Err(no("margins: r. and pwcompare together are not translated"));
            }
            if let Some(a) = opts.arg("pwcompare", 2) {
                if !matches!(a.trim(), "" | "effects") {
                    return Err(no(format!("pwcompare({a}) is not translated yet")));
                }
            }
            compare = "pwcompare";
        }
        if opts.has("contrast", 4) {
            if opts
                .arg("contrast", 4)
                .is_some_and(|a| !a.trim().is_empty())
            {
                return Err(no(
                    "margins, contrast() with suboptions is not translated yet",
                ));
            }
            compare = "contrast";
        }
        if !compare.is_empty() && !matches!(compare, "r" | "ar") && terms.len() != 1 {
            return Err(no(
                "margins: a contrast of the margins of one marginlist term is translated, not more",
            ));
        }
        let list = |o: &str, min: usize| -> Result<String, Untranslated> {
            match opts.arg(o, min) {
                None => Ok("character()".to_string()),
                Some(list) => {
                    let list = list.trim();
                    if o == "dydx" && (list == "*" || list == "_all") {
                        return Ok("\"*\"".to_string());
                    }
                    let mut vs = Vec::new();
                    for w in list.split_whitespace() {
                        let v = w
                            .strip_prefix("c.")
                            .or_else(|| w.strip_prefix("i."))
                            .unwrap_or(w);
                        if !is_name(v) {
                            return Err(no(format!(
                                "{o}({list}): only variable names are translated"
                            )));
                        }
                        vs.push(r_text(v));
                    }
                    if vs.is_empty() {
                        return Err(no(format!("{o}() needs a variable")));
                    }
                    Ok(format!("c({})", vs.join(", ")))
                }
            }
        };
        // dydx(1.reform 3.opinion): those levels' effects only
        let mut dydx_levels: Vec<(String, Vec<String>)> = Vec::new();
        let dydx_list = match opts.arg("dydx", 4) {
            Some(l)
                if l.split_whitespace()
                    .any(|w| w.contains('.') && !w.starts_with("c.") && !w.starts_with("i.")) =>
            {
                let mut vs = Vec::new();
                for w in l.split_whitespace() {
                    let Some((lv, v)) = w.split_once('.') else {
                        return Err(no(format!(
                            "dydx({l}): names and levels of factor variables together are not translated yet"
                        )));
                    };
                    if lv.is_empty() || !lv.bytes().all(|b| b.is_ascii_digit()) || !is_name(v) {
                        return Err(no(format!(
                            "dydx({l}): only variable names and #.name are translated"
                        )));
                    }
                    match dydx_levels.iter_mut().find(|(n, _)| n == v) {
                        Some((_, ls)) => ls.push(lv.to_string()),
                        None => {
                            dydx_levels.push((v.to_string(), vec![lv.to_string()]));
                            vs.push(r_text(v));
                        }
                    }
                }
                if opts.has("post", 4) {
                    return Err(no("margins, dydx(#.name) post is not translated yet"));
                }
                Some(format!("c({})", vs.join(", ")))
            }
            _ => None,
        };
        let (dydx, eyex, dyex, eydx) = (
            match dydx_list {
                Some(l) => l,
                None => list("dydx", 4)?,
            },
            list("eyex", 4)?,
            list("dyex", 4)?,
            list("eydx", 4)?,
        );
        let effects = [&dydx, &eyex, &dyex, &eydx]
            .iter()
            .filter(|e| e.as_str() != "character()")
            .count();
        if effects > 1 {
            return Err(no(
                "margins: one of dydx(), eyex(), dyex() and eydx() at a time",
            ));
        }
        if effects > 0 && !compare.is_empty() {
            return Err(no(
                "margins: contrasts of marginal effects are not translated yet",
            ));
        }
        let mut ats = Vec::new();
        for o in c.options.iter().filter(|o| o.is("at", 2)) {
            ats.push(at_set(&o.arg())?);
        }
        let within = match opts.arg("over", 4) {
            None => "character()".to_string(),
            Some(v) => {
                let vs: Vec<&str> = v.split_whitespace().collect();
                if vs.is_empty() || vs.iter().any(|w| !is_name(w)) {
                    return Err(no(format!("over({v}): only variable names are translated")));
                }
                let vs: Vec<String> = vs.iter().map(|w| r_text(w)).collect();
                format!("c({})", vs.join(", "))
            }
        };
        let atmeans = opts.has("atmeans", 5);
        let mut outcomes = "NULL".to_string();
        let (ty, expression) = match (opts.arg("predict", 7).as_deref().map(str::trim), est.fit) {
            (Some("xb"), f) if f.one_outcome() => {
                ("link", "Linear prediction, predict(xb)".to_string())
            }
            (None | Some("pu0"), Fit::Clogit) => (
                "response",
                format!("Pr({}|fixed effect is 0), predict(pu0)", est.dep),
            ),
            (None, Fit::Regress | Fit::Xtreg | Fit::Ivregress) => {
                ("response", "Linear prediction, predict()".to_string())
            }
            (None | Some("pr"), Fit::Logit | Fit::Probit) => {
                ("response", format!("Pr({}), predict()", est.dep))
            }
            (None | Some("hr"), Fit::Stcox) => {
                ("response", "Relative hazard, predict()".to_string())
            }
            (None | Some("n"), Fit::Poisson | Fit::Nbreg) => (
                "response",
                "Predicted number of events, predict()".to_string(),
            ),
            (None | Some("pr"), f) if !f.one_outcome() => {
                outcomes = "seq_along(stata_levels)".to_string();
                ("response", "Pr of each outcome, predict()".to_string())
            }
            (Some(p), f) if !f.one_outcome() => {
                let k = p
                    .strip_prefix("outcome(")
                    .and_then(|r| r.strip_suffix(')'))
                    .map(str::trim)
                    .ok_or_else(|| {
                        no(format!(
                            "margins, predict({p}) after {name} is not translated yet"
                        ))
                    })?;
                outcomes = match k.strip_prefix('#') {
                    Some(n) => match n.trim().parse::<usize>() {
                        Ok(n) if n >= 1 => format!("{n}"),
                        _ => return Err(no(format!("outcome({k}) is not an outcome number"))),
                    },
                    None if k.parse::<f64>().is_ok() => format!(
                        "match({}, as.character(sort(as.numeric(stata_levels))))",
                        r_text(k)
                    ),
                    None => {
                        return Err(no(format!(
                            "outcome({k}): only a value or #k is translated, not a label"
                        )))
                    }
                };
                ("response", format!("Pr({}=={k}), predict({p})", est.dep))
            }
            (Some(p), _) => {
                return Err(no(format!(
                    "margins, predict({p}) after {name} is not translated yet"
                )))
            }
            (None, _) => return Err(no(format!("margins after {name} is not translated yet"))),
        };
        let level = super::model::level(opts)?;
        // the estimation sample: as it was fitted, or, once the data may have
        // changed, the current values of its rows (what Stata averages)
        let rows = if !self.changed_since_fit {
            "stata_data".to_string()
        } else if self.esample {
            out.caveat(
                "the data changed since the model, so the current values of its rows are used, \
                 as Stata does",
            );
            format!("{}[stata_esample, , drop = FALSE]", self.data()?)
        } else {
            return Err(no(format!(
                "margins after a command that may have changed the rows since {name} (Stata \
                 would average the rows it then finds in e(sample)), which is not translated yet"
            )));
        };
        let data = match self.condition(c, out)? {
            Some(cond) => {
                out.package("dplyr");
                format!("dplyr::filter({rows}, {cond})")
            }
            None => rows,
        };
        let factors: Vec<String> = est
            .factors
            .iter()
            .map(|(v, expr)| {
                let base = factor_base(expr).map_or("NA_character_".to_string(), |b| r_text(&b));
                format!("{} = {base}", r_text(v))
            })
            .collect();
        let factors = if factors.is_empty() {
            "character()".to_string()
        } else {
            format!("c({})", factors.join(", "))
        };
        // effects alone, posted: e(b) is laid out as Stata's (R checks it)
        let plain_effects =
            effects > 0 && terms.is_empty() && ats.is_empty() && !opts.has("over", 4);
        let terms = format!("list({})", terms.join(", "));
        let at = if ats.is_empty() {
            "list()".to_string()
        } else {
            format!("list({})", ats.join(", "))
        };
        self.helpers.insert("stata_coefs");
        self.helpers.insert("stata_margins");
        // after clogit: its model as written, whose prediction margins takes
        let clogit = est.fit == Fit::Clogit;
        let model = if clogit {
            "stata_estimates$stata_mfit"
        } else {
            "stata_estimates"
        };
        let mcomp = match opts.arg("mcompare", 5).as_deref().map(str::trim) {
            None | Some("noadjust") => "",
            Some(m) if m.len() >= 3 && "bonferroni".starts_with(m) => "bonferroni",
            Some(m) => return Err(no(format!("margins, mcompare({m}) is not translated yet"))),
        };
        let lv = if dydx_levels.is_empty() {
            String::new()
        } else {
            format!(
                ", dydx_levels = list({})",
                dydx_levels
                    .iter()
                    .map(|(v, ls)| format!("{} = c({})", r_name(v), ls.join(", ")))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        // after xtreg Stata 19's margins are z statistics (its r(table) df is .), fe and re
        let df = if matches!(est.fit, Fit::Xtreg) {
            "Inf"
        } else {
            "stata_df"
        };
        let call = format!(
            "stata_margins({model}, {data}, stata_b, stata_vcov, {df}, type = \"{ty}\", terms = {terms}, within = {within}, at = {at}, dydx = {dydx}, eyex = {eyex}, dyex = {dyex}, eydx = {eydx}, factors = {factors}, atmeans = {}, level = {}, expression = {}, outcomes = {outcomes}, compare = {}{uncond}{wts}{mc}{lv})",
            r_logical(atmeans),
            r_number(level),
            r_text(&expression),
            r_text(compare),
            wts = if self.svy_fit {
                ", w = stata_estimates$stata_weights"
            } else if self.weighted_fit {
                ", w = stats::model.weights(stats::model.frame(stata_estimates))"
            } else {
                ""
            },
            mc = if mcomp.is_empty() {
                String::new()
            } else {
                format!(", mcomp = {}", r_text(mcomp))
            },
            uncond = if unconditional {
                self.helpers.insert("stata_unconditional");
                if clogit {
                    // robust after clogit clusters on the group; its own clusters
                    ", unconditional = stata_unconditional(stata_estimates, cluster = stata_estimates$stata_cluster)"
                } else if self.fit_cluster {
                    ", unconditional = stata_unconditional(stata_estimates, cluster = stata_cluster)"
                } else {
                    ", unconditional = stata_unconditional(stata_estimates)"
                }
            } else {
                ""
            }
        );
        if opts.has("post", 4) {
            // the margins become e(b) and e(V), as for a model (with the base
            // levels of factor effects, as zeros)
            out.line(format!("stata_m <- {call}"));
            out.line("stata_b <- if (is.null(stata_m$full_b)) stata_m$b else stata_m$full_b");
            out.line("stata_vcov <- if (is.null(stata_m$full_V)) stata_m$V else stata_m$full_V");
            out.line("rm(stata_m)");
            self.estimates = Some(Estimates {
                fit: Fit::Margins,
                dep: est.dep.clone(),
                factors: est.factors.clone(),
            });
            out.caveat("post: the margins are now e(b) and e(V), named as Stata names them (1.g, x, 1._at)");
            match &est_cmd {
                Some(ec) if !self.weighted_fit => {
                    let args = format!(
                        "{}, extra = list(N = sum(stata_esample), est_cmd = {})",
                        super::returned::e_args(&est.dep, "delta", None, &None),
                        r_text(ec)
                    );
                    self.keep_e(c, out, &args, if plain_effects { "dydx" } else { "" });
                }
                _ => {
                    self.e_ret = super::returned::Returned::Lost(
                        "e() after margins, post here is not kept in R yet".into(),
                    );
                }
            }
        } else {
            out.line(format!("{call} -> stata_m"));
            // r(): the count, the level, what was fitted, and the margins (or
            // contrasts) with their variance, as a row vector and a matrix
            if let (Some(ec), false) = (&est_cmd, self.weighted_fit) {
                out.line(format!(
                    "stata_r <- list(N = sum(stata_esample), level = {}, cmd = \"margins\", est_cmd = {}, est_cmdline = stata_e$cmdline, b = local({{ mb <- if (is.null(stata_m$full_b)) stata_m$b else stata_m$full_b; matrix(mb, 1, dimnames = list(\"r1\", stata_margins_names(names(mb)))) }}), V = local({{ mv <- if (is.null(stata_m$full_V)) stata_m$V else stata_m$full_V; dimnames(mv) <- list(stata_margins_names(rownames(mv)), stata_margins_names(colnames(mv))); mv }}), table = stata_margins_table(stata_m), title = stata_m$title{vcetype}){df_r}",
                    r_number(super::returned::percent(level)),
                    r_text(ec),
                    // Stata's r(vcetype) and, with t statistics, r(df_r)
                    vcetype = if unconditional {
                        ""
                    } else {
                        ", vcetype = \"Delta-method\""
                    },
                    df_r = "\nif (isTRUE(is.finite(stata_m$df))) stata_r$df_r <- stata_m$df",
                ));
                self.r_new = Some((super::returned::R_MARGINS, "margins".into()));
                // kept for marginsplot, which is translated after one at() and no terms
                out.line("stata_mplot <- stata_m");
                self.mplot_ok = c.parts.main.trim().is_empty()
                    && opts.0.iter().filter(|o| o.is("at", 2)).count() == 1
                    && ["dydx", "eyex", "dyex", "eydx"]
                        .iter()
                        .all(|o| !opts.has(o, 4));
            }
            out.line("rm(stata_m)");
        }
        out.caveat("averaged over the estimation sample, Stata's e(sample)");
        out.caveat("delta-method standard errors from the model's own variance, as Stata's");
        Ok(())
    }
}

/// The base level of `stata_ib(g, "2")`; none for `factor(g)`, whose base
/// is the lowest value.
pub(super) fn factor_base(expr: &str) -> Option<String> {
    let rest = expr.strip_prefix("stata_ib(")?.split_once(", \"")?.1;
    rest.split_once('"').map(|(b, _)| b.to_string())
}

/// One `at()`: `x=1 w=(1 2 3) z=(0(0.5)2)` as R's `list("x" = 1, ...)`.
pub(super) fn at_set(text: &str) -> Result<String, Untranslated> {
    let mut parts = Vec::new();
    let mut rest = text.trim();
    // `(mean) x w`: a statistic of the estimation sample for the names after it
    let mut stat: Option<String> = None;
    while !rest.is_empty() {
        if let Some(inner) = rest.strip_prefix('(') {
            let (s, next) = inner
                .split_once(')')
                .ok_or_else(|| no(format!("at({text}): a ( without its )")))?;
            let s = s.trim();
            let known = matches!(s, "mean" | "median" | "min" | "max")
                || s.strip_prefix('p')
                    .and_then(|k| k.parse::<u32>().ok())
                    .is_some_and(|k| (1..=99).contains(&k));
            if !known {
                return Err(no(format!("at({text}): ({s}) is not translated yet")));
            }
            stat = Some(s.to_string());
            rest = next.trim_start();
            continue;
        }
        if let Some(s) = &stat {
            // names up to the next = or (
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let (word, next) = rest.split_at(end);
            if !word.contains('=') && !next.trim_start().starts_with('=') {
                if !is_name(word) {
                    return Err(no(format!("at({text}): {word} is not a variable name")));
                }
                parts.push(format!("{} = {}", r_text(word), r_text(s)));
                rest = next.trim_start();
                continue;
            }
            stat = None;
        }
        let (name, after) = rest
            .split_once('=')
            .ok_or_else(|| no(format!("at({text}) needs name=value")))?;
        let name = name.trim();
        if !is_name(name) {
            return Err(no(format!("at({text}): {name} is not a variable name")));
        }
        let after = after.trim_start();
        let (values, next) = if let Some(inner) = after.strip_prefix('(') {
            // the ) that closes this (, past any a(d)b inside it
            let mut depth = 1usize;
            let close = inner.char_indices().find_map(|(i, ch)| {
                match ch {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                (depth == 0).then_some(i)
            });
            let close = close.ok_or_else(|| no(format!("at({text}): a ( without its )")))?;
            let (list, next) = inner.split_at(close);
            (numlist(list)?, next.get(1..).unwrap_or(""))
        } else {
            let end = after.find(char::is_whitespace).unwrap_or(after.len());
            let (v, next) = after.split_at(end);
            (numlist(v)?, next)
        };
        let values: Vec<String> = values.into_iter().map(r_number).collect();
        let values = if values.len() == 1 {
            values.join("")
        } else {
            format!("c({})", values.join(", "))
        };
        parts.push(format!("{} = {values}", r_text(name)));
        rest = next.trim_start();
    }
    if parts.is_empty() {
        return Err(no("at() needs name=value"));
    }
    Ok(format!("list({})", parts.join(", ")))
}

/// A Stata numlist: numbers, `a/b` (whole steps) and `a(d)b`.
fn numlist(text: &str) -> Result<Vec<f64>, Untranslated> {
    let bad = || no(format!("{text} is not a list of numbers"));
    let mut out = Vec::new();
    for tok in text.split_whitespace() {
        let range = |a: f64, d: f64, b: f64| -> Result<Vec<f64>, Untranslated> {
            if d == 0.0 || (b - a) / d < 0.0 || (b - a) / d > 10_000.0 {
                return Err(bad());
            }
            let n = ((b - a) / d + 1e-9).floor() as usize;
            Ok((0..=n).map(|i| a + d * i as f64).collect())
        };
        if let Some((a, rest)) = tok.split_once('(') {
            let (d, b) = rest.split_once(')').ok_or_else(bad)?;
            let (a, d, b) = (
                a.parse::<f64>().map_err(|_| bad())?,
                d.parse::<f64>().map_err(|_| bad())?,
                b.parse::<f64>().map_err(|_| bad())?,
            );
            out.extend(range(a, d, b)?);
        } else if let Some((a, b)) = tok.split_once('/') {
            let (a, b) = (
                a.parse::<f64>().map_err(|_| bad())?,
                b.parse::<f64>().map_err(|_| bad())?,
            );
            out.extend(range(a, 1.0, b)?);
        } else {
            out.push(tok.parse::<f64>().map_err(|_| bad())?);
        }
    }
    if out.is_empty() || out.iter().any(|v| !v.is_finite()) {
        return Err(bad());
    }
    Ok(out)
}

/// What `margins, vce(unconditional)` needs from the model: each row's
/// influence on b (so that their sum of squares is the model's sandwich
/// without its small-sample factor), the clusters, and Stata's scale:
/// N / (N - 1), or with clusters the model's own (G / (G - 1), and
/// (N - 1) / (N - k) after regress), as decoded in Stata 19.
pub(super) const UNCONDITIONAL_HELPER: &str = r#"stata_unconditional <- function(fit, cluster = NULL) {
  # clogit: its rows' influence on b, from the scores of the exact likelihood
  if (!is.null(fit$stata_influence)) {
    G <- length(unique(cluster))
    return(list(IF = fit$stata_influence, cluster = cluster, c = G / (G - 1)))
  }
  X <- stats::model.matrix(fit)
  N <- nrow(X)
  k <- ncol(X)
  if (inherits(fit, "glm")) {
    eta <- fit$linear.predictors
    fam <- fit$family
    mu <- fam$linkinv(eta)
    me <- fam$mu.eta(eta)
    y <- fit$y
    if (fam$link == "probit") {
      P <- stats::pnorm(eta)
      f <- stats::dnorm(eta)
      w <- y * (eta * f * P + f^2) / P^2 + (1 - y) * (f^2 - eta * f * (1 - P)) / (1 - P)^2
    } else {
      w <- me^2 / fam$variance(mu)
    }
    IF <- (X * ((y - mu) * me / fam$variance(mu))) %*% solve(crossprod(X * w, X))
    small <- 1
  } else {
    IF <- (X * stats::residuals(fit)) %*% solve(crossprod(X))
    small <- (N - 1) / (N - k)
  }
  colnames(IF) <- colnames(X)
  c <- if (is.null(cluster)) {
    if (inherits(fit, "glm")) N / (N - 1) else N / (N - k)
  } else {
    G <- length(unique(cluster))
    G / (G - 1) * small
  }
  list(IF = IF, cluster = cluster, c = c)
}"#;
impl Session {
    /// `marginsplot` after `margins, at()` (not posted): Stata's line naming the
    /// variables, a graph of the margins against the first, and r() left alone.
    pub(super) fn marginsplot(
        &mut self,
        c: &Command,
        opts: &Opts,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        // the options that only change the graph's look
        let look = [
            ("title", 2),
            ("subtitle", 3),
            ("xtitle", 2),
            ("ytitle", 2),
            ("xlabel", 3),
            ("ylabel", 3),
            ("legend", 3),
            ("scheme", 3),
            ("name", 4),
            ("graphregion", 6),
            ("plotregion", 5),
            ("noci", 4),
        ];
        if let Some(o) = opts.other(&look) {
            return Err(no(format!(
                "marginsplot with the option {o} is not translated yet"
            )));
        }
        if !c.parts.main.trim().is_empty() || c.parts.if_exp.is_some() {
            return Err(no("marginsplot takes no varlist or if"));
        }
        if !matches!(&self.r_ret, super::returned::Returned::Kept { cmd, .. } if cmd == "margins") {
            return Err(no(
                "marginsplot is translated right after margins (not posted) whose r() R holds",
            ));
        }
        if !self.mplot_ok {
            return Err(no(
                "marginsplot is translated after margins with one at() and no terms or effects, so far",
            ));
        }
        self.helpers.insert("stata_margins");
        self.helpers.insert("stata_coefs");
        out.package("ggplot2");
        // the variables at() sets to more than one value, in its order
        out.line(
            "stata_graph <- local({ stata_av <- stata_mplot$at_vars; \
             stata_av <- stata_av[vapply(stata_av, function(v) length(unique(vapply(stata_mplot$at, function(a) as.numeric(a[[v]]), 0))) > 1, TRUE)]; \
             if (!length(stata_av) || any(lengths(stata_mplot$at) != length(stata_mplot$at[[1]]))) stop(\"RCraft: marginsplot of margins without at() lists is not translated yet\", call. = FALSE); \
             if (!all(grepl(\"^[0-9]+[.]_at$\", names(stata_mplot$b)))) stop(\"RCraft: marginsplot of margins with terms or effects is not translated yet\", call. = FALSE); \
             stata_marginsplot(stata_mplot, stata_av) })",
        );
        // kept in memory under name(), or as Graph
        self.remember_graph(opts, out)?;
        if !self.quiet(c) {
            out.line("print(stata_graph)");
        }
        out.caveat("marginsplot drawn by ggplot2, so its look is R's");
        self.graph_drawn = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numlists_are_read_as_stata_reads_them() {
        assert_eq!(numlist("1 2 3"), Ok(vec![1.0, 2.0, 3.0]));
        assert_eq!(numlist("1/3"), Ok(vec![1.0, 2.0, 3.0]));
        assert_eq!(numlist("0(0.5)1.5"), Ok(vec![0.0, 0.5, 1.0, 1.5]));
        assert!(numlist("a").is_err());
        assert!(numlist("3/1").is_err());
    }

    #[test]
    fn an_at_becomes_rs_list() {
        assert_eq!(
            at_set("x=(1 2) w = 0").as_deref(),
            Ok("list(\"x\" = c(1, 2), \"w\" = 0)")
        );
        assert_eq!(
            at_set("x=(0(1)2)").as_deref(),
            Ok("list(\"x\" = c(0, 1, 2))")
        );
        assert_eq!(
            at_set("(mean) x w=0.5").as_deref(),
            Ok("list(\"x\" = \"mean\", \"w\" = 0.5)")
        );
        assert!(at_set("(asobserved) x").is_err(), "not translated yet");
        assert!(at_set("x").is_err());
    }

    #[test]
    fn the_base_level_is_read_back_from_the_r() {
        assert_eq!(factor_base("stata_ib(g, \"2\")").as_deref(), Some("2"));
        assert_eq!(factor_base("factor(g)"), None);
    }
}
