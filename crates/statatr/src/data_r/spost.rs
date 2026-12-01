//! SPost13 (J. Scott Long and Jeremy Freese's add-on): `listcoef`, `fitstat`,
//! `mtable`, `mchange` and `mgen` after `logit`, `ologit`, `mlogit` and
//! `poisson`, as observed in Stata 19 on made-up data (`plan/stata/spost13.md`);
//! the add-on's program files were not read.
//!
//! The arithmetic is the public methods': the pseudo R-squareds of the
//! manuals and of Long and Freese's book, predicted probabilities (or the
//! expected count) averaged over the estimation sample or set at the means,
//! changes of +1, of one standard deviation and the derivative (the
//! "marginal" change), each with the delta method's standard error from the
//! model's own variance. The model is the one RCraft fitted (`glm`, `polr`,
//! `multinom`); the numbers come from its coefficients and variance, and the
//! Jacobian is a four-point difference.

use super::model::Fit;
use super::*;

/// What every command reads from the fitted model: its terms, coefficients,
/// the design for any version of the data, the outcome probabilities (or the
/// expected count) and the delta method.
pub(super) const SPOST_HELPER: &str = r##"stata_sp_ctx <- function(kind, data) {
  fit <- stata_estimates
  plain <- function(v) if (inherits(v, "haven_labelled")) as.vector(unclass(v)) else v
  data <- as.data.frame(lapply(data, plain), check.names = FALSE)
  tt <- stats::delete.response(stats::terms(fit))
  vars <- attr(tt, "term.labels")
  if (length(attr(tt, "offset")) > 0) stop("SPost13 after a model with an offset or exposure is not translated yet", call. = FALSE)
  bad <- vars[!vapply(vars, function(v) v %in% names(data) && is.numeric(data[[v]]), TRUE)]
  if (length(bad)) stop("SPost13 after a model with ", paste(bad, collapse = ", "), " (factor variables, interactions, powers) is not translated yet", call. = FALSE)
  xnames <- switch(kind, ologit = names(fit$coefficients), mlogit = colnames(stats::model.matrix(fit)), names(stats::coef(fit)))
  b <- stata_b
  V <- as.matrix(stata_vcov)
  if (kind %in% c("logit", "poisson")) {
    b <- b[xnames]
    V <- V[xnames, xnames, drop = FALSE]
  }
  lev <- if (kind %in% c("ologit", "mlogit")) as.character(sort(as.numeric(fit$lev))) else NULL
  base <- if (kind == "mlogit") fit$lev[1] else NULL
  if (!is.null(lev) && !identical(as.character(lev), as.character(seq_along(lev)))) stop("SPost13 after ", kind, " with outcome values other than 1, 2, 3, ... (here ", paste(lev, collapse = ","), ") is not translated yet", call. = FALSE)
  design <- function(nd) {
    mf <- stats::model.frame(tt, nd, xlev = fit$xlevels, na.action = stats::na.pass)
    stats::model.matrix(tt, mf, contrasts.arg = fit$contrasts)[, xnames, drop = FALSE]
  }
  pr <- function(X, bb) {
    n <- nrow(X)
    if (kind == "logit") return(matrix(stats::plogis(drop(X %*% bb[xnames])), n))
    if (kind == "poisson") return(matrix(exp(drop(X %*% bb[xnames])), n))
    if (kind == "ologit") {
      eta <- drop(X %*% bb[xnames])
      K <- length(lev)
      z <- c(-Inf, bb[paste0("/cut", seq_len(K - 1))], Inf)
      return(matrix(vapply(seq_len(K), function(k) stats::plogis(z[k + 1] - eta) - stats::plogis(z[k] - eta), numeric(n)), n))
    }
    E <- matrix(vapply(lev, function(l) if (l == base) numeric(n) else drop(X %*% bb[paste0(l, ":", xnames)]), numeric(n)), n)
    exp(E) / rowSums(exp(E))
  }
  # the Jacobian of f at bb, a four-point difference (error of order h^4)
  jac <- function(f, bb) {
    f0 <- f(bb)
    J <- matrix(0, length(f0), length(bb))
    for (j in seq_along(bb)) {
      h <- 1e-4 * (abs(bb[[j]]) + 1e-2)
      mv <- function(t) { x <- bb; x[j] <- x[j] + t; f(x) }
      J[, j] <- (-mv(2 * h) + 8 * mv(h) - 8 * mv(-h) + mv(-2 * h)) / (12 * h)
    }
    J
  }
  list(kind = kind, fit = fit, data = data, vars = vars, xnames = xnames, b = b, V = V, lev = lev, base = base,
       design = design, pr = pr, jac = jac, N = nrow(data))
}
# Stata's float: the value at four bytes, as a variable or an at() value holds it
stata_sp_float <- function(x) readBin(writeBin(as.numeric(x), raw(), size = 4), "double", size = 4, n = length(x))
# a cell right-justified so that it ends at `end`; a label ending in ) takes the space after it
stata_sp_row <- function(cells, widths, shift = FALSE, sep = "") {
  E <- cumsum(widths)
  s <- ""
  for (j in seq_along(cells)) {
    e <- E[j] + (shift && grepl(")$", cells[j]))
    s <- paste0(s, formatC(cells[j], width = max(e - nchar(s), nchar(cells[j]))))
  }
  s
}
stata_sp_num <- function(x, d = 3, w = 0) if (is.na(x)) formatC(".", width = w) else formatC(x, format = "f", digits = d, width = w)
# the table of values (at(), at the means) Stata shows beneath a table
stata_sp_g3 <- function(x) stata_fmt(x, "%9.3g", trim = TRUE)
stata_sp_atspec <- function(x) sub("^(-?)0\\.", "\\1.", sprintf("%.8g", x))
stata_sp_means <- function(cx, at, atmeans) {
  # the value of each covariate: at() values (a vector), or its mean as a float
  vals <- list()
  for (v in cx$vars) {
    if (!is.null(at[[v]])) vals[[v]] <- stata_sp_float(at[[v]])
    else if (atmeans) vals[[v]] <- stata_sp_float(mean(cx$data[[v]]))
  }
  vals
}

stata_listcoef <- function(kind, data, dep, vars = character(), percent = FALSE) {
  cx <- stata_sp_ctx(kind, data)
  miss <- setdiff(vars, cx$vars)
  if (length(miss)) stop(miss[1], " is not in the model (Stata: r(111))", call. = FALSE)
  use <- if (length(vars)) cx$vars[cx$vars %in% vars] else cx$vars
  se <- sqrt(diag(cx$V))
  names(se) <- names(cx$b)
  sdx <- vapply(use, function(v) stats::sd(cx$data[[v]]), 0)
  names(sdx) <- use
  cat("\n")
  if (kind == "mlogit") {
    if (percent) stop("listcoef, percent after mlogit is not translated yet", call. = FALSE)
    lev <- cx$lev
    K <- length(lev)
    # each outcome's coefficient on a variable, the base outcome's zero
    bk <- function(v, l) if (l == cx$base) 0 else cx$b[[paste0(l, ":", v)]]
    cat(sprintf("mlogit (N=%d): Factor change in the odds of %s \n\n", cx$N, dep))
    tab <- NULL
    for (v in use) {
      if (!is.null(tab)) cat("\n")
      cat(sprintf("Variable: %s (sd=%.3f)\n", v, sdx[[v]]))
      cat(strrep("-", 78), "\n", sep = "")
      cat(strrep(" ", 29), "|", stata_sp_row(c("b", "z", "P>|z|", "e^b", "e^bStdX"), c(10, 9, 9, 10, 10)), "\n", sep = "")
      cat(strrep("-", 29), "+", strrep("-", 48), "\n", sep = "")
      for (a in lev) for (c2 in lev) {
        if (a == c2) next
        bb <- bk(v, a) - bk(v, c2)
        # the variance of the difference of two outcomes' coefficients on v
        ia <- if (a == cx$base) NULL else paste0(a, ":", v)
        ic <- if (c2 == cx$base) NULL else paste0(c2, ":", v)
        L <- stats::setNames(numeric(length(cx$b)), names(cx$b))
        if (!is.null(ia)) L[ia] <- 1
        if (!is.null(ic)) L[ic] <- -1
        s <- sqrt(drop(t(L) %*% cx$V %*% L))
        z <- bb / s
        p <- 2 * stats::pnorm(-abs(z))
        cat(sprintf("%-13svs %-13s|", a, c2), stata_sp_num(bb, 4, 10), stata_sp_num(z, 3, 9), stata_sp_num(p, 3, 9),
            stata_sp_num(exp(bb), 3, 10), stata_sp_num(exp(bb * sdx[[v]]), 3, 10), "\n", sep = "")
        tab <- rbind(tab, c(bb, z, p, exp(bb), exp(bb * sdx[[v]])))
        rownames(tab)[nrow(tab)] <- paste0(v, ":", a, " vs ", c2)
      }
      cat(strrep("-", 78), "\n", sep = "")
    }
    colnames(tab) <- c("b", "z", "P>|z|", "e^b", "e^bStdX")
    cat("\n")
    return(invisible(list(pvalue = 1, cmd = "mlogit", table = tab)))
  }
  what <- switch(kind, poisson = "expected count", "odds")
  cat(sprintf("%s (N=%d): %s change in %s \n\n", kind, cx$N, if (percent) "Percentage" else "Factor", what))
  if (kind == "logit") cat("  Odds of: 1 vs 0\n\n")
  if (kind == "ologit") cat("  Odds of: >m vs <=m\n\n")
  if (kind == "poisson") cat(sprintf("  Observed SD: %7.4f\n\n", stats::sd(cx$data[[dep]])))
  cat(strrep("-", 72), "\n", sep = "")
  cat(strrep(" ", 13), "|", stata_sp_row(c("b", "z", "P>|z|", if (percent) "%" else "e^b", if (percent) "%StdX" else "e^bStdX", "SDofX"), c(10, 9, 9, 10, 10, 10)), "\n", sep = "")
  cat(strrep("-", 13), "+", strrep("-", 58), "\n", sep = "")
  rows <- NULL
  one <- function(label, nm, sd) {
    bb <- cx$b[[nm]]
    z <- bb / se[[nm]]
    p <- 2 * stats::pnorm(-abs(z))
    if (is.na(sd)) {
      e <- NA_real_
      es <- NA_real_
    } else {
      e <- if (percent) 100 * (exp(bb) - 1) else exp(bb)
      es <- if (percent) 100 * (exp(bb * sd) - 1) else exp(bb * sd)
    }
    d <- if (percent) 1 else 3
    cat(sprintf("%12s |", label), stata_sp_num(bb, 4, 10), stata_sp_num(z, 3, 9), stata_sp_num(p, 3, 9),
        stata_sp_num(e, d, 10), stata_sp_num(es, d, 10), stata_sp_num(sd, 3, 10), "\n", sep = "")
    rows <<- rbind(rows, c(bb, z, p, e, es, sd))
    rownames(rows)[nrow(rows)] <<- label
  }
  for (v in use) one(v, v, sdx[[v]])
  if (!length(vars) && kind != "ologit") one("constant", "(Intercept)", NA_real_)
  cat(strrep("-", 72), "\n", sep = "")
  colnames(rows) <- c("b", "z", "P>|z|", if (percent) "%" else "e^b", if (percent) "%StdX" else "e^bStdX", "SDofX")
  cat("\n")
  invisible(list(pvalue = 1, cmd = kind, table = rows))
}

stata_fitstat <- function(kind, data, dep) {
  cx <- stata_sp_ctx(kind, data)
  l <- stata_ml_ll(cx$fit)
  ll <- l[["ll"]]
  ll0 <- l[["ll_0"]]
  N <- cx$N
  b <- cx$b[!is.na(cx$b)]
  K <- length(b)
  nslope <- sum(!grepl("(Intercept)|^/cut", names(b)))
  dev <- -2 * ll
  dev_df <- N - K
  lrx2 <- 2 * (ll - ll0)
  x2p <- stats::pchisq(lrx2, nslope, lower.tail = FALSE)
  r2_mf <- 1 - ll / ll0
  r2_mfadj <- 1 - (ll - K) / ll0
  r2_ml <- 1 - exp(-lrx2 / N)
  r2_cu <- r2_ml / (1 - exp(2 * ll0 / N))
  aic <- -2 * ll + 2 * K
  bic <- -2 * ll + K * log(N)
  r <- list(N = N, Nparm = K, ll = ll, ll_0 = ll0, dev = dev, lrx2 = lrx2, x2p = x2p, aic = aic, aicbyn = aic / N,
            bic = bic, bic_dev = dev - dev_df * log(N), bic_p = -lrx2 + nslope * log(N),
            r2 = NA_real_, r2_adj = NA_real_, r2_mf = r2_mf, r2_mfadj = r2_mfadj, r2_ml = r2_ml, r2_cu = r2_cu,
            x2_df = nslope, dev_df = dev_df, bic_k = K)
  rows <- list(c("Log-likelihood", NA), c("Model", ll), c("Intercept-only", ll0), "-",
               c("Chi-square", NA), c(sprintf("Deviance(df=%d)", dev_df), dev), c(sprintf("LR(df=%d)", nslope), lrx2), c("p-value", x2p), "-",
               c("R2", NA), c("McFadden", r2_mf), c("McFadden(adjusted)", r2_mfadj))
  if (kind %in% c("logit", "ologit")) {
    X <- cx$design(cx$data)
    eta <- drop(X %*% cx$b[cx$xnames])
    Verr <- pi^2 / 3
    ve <- stats::var(eta)
    Vystar <- ve + Verr
    r2_mz <- ve / Vystar
    y <- cx$data[[dep]]
    if (kind == "logit") {
      p <- stats::plogis(eta)
      yy <- as.numeric(y != 0)
      n1 <- sum(yy == 1)
      ct <- sum((p >= 0.5) == (yy == 1))
      mx <- max(n1, N - n1)
      ef <- 1 - sum((yy - p)^2) / sum((yy - mean(yy))^2)
      tj <- mean(p[yy == 1]) - mean(p[yy == 0])
    } else {
      P <- cx$pr(X, cx$b)
      pred <- max.col(P, ties.method = "first")
      yy <- match(as.character(y), cx$lev)
      ct <- sum(pred == yy)
      mx <- max(table(factor(yy, levels = seq_along(cx$lev))))
    }
    ctadj <- (ct - mx) / (N - mx)
    r <- c(r, list(Verr = Verr, Vystar = Vystar, r2_mz = r2_mz, r2_ct = ct / N, r2_ctadj = ctadj))
    if (kind == "logit") r <- c(r, list(r2_ef = ef, tjur = tj))
    rows <- c(rows, list(c("McKelvey & Zavoina", r2_mz), c("Cox-Snell/ML", r2_ml), c("Cragg-Uhler/Nagelkerke", r2_cu)))
    if (kind == "logit") rows <- c(rows, list(c("Efron", ef), c("Tjur's D", tj)))
    rows <- c(rows, list(c("Count", ct / N), c("Count(adjusted)", ctadj)))
  } else {
    rows <- c(rows, list(c("Cox-Snell/ML", r2_ml), c("Cragg-Uhler/Nagelkerke", r2_cu)))
  }
  rows <- c(rows, list("-", c("IC", NA), c("AIC", aic), c("AIC divided by N", aic / N), c(sprintf("BIC(df=%d)", K), bic)))
  if (kind %in% c("logit", "ologit")) rows <- c(rows, list("-", c("Variance of", NA), c("e", Verr), c("y-star", Vystar)))
  cat("\n")
  cat(strrep(" ", 25), "|", formatC(kind, width = 12), " \n", sep = "")
  cat(strrep("-", 25), "+", strrep("-", 12), "\n", sep = "")
  for (rw in rows) {
    if (identical(rw, "-")) {
      cat(strrep("-", 25), "+", strrep("-", 12), "\n", sep = "")
      next
    }
    lab <- rw[[1]]
    v <- suppressWarnings(as.numeric(rw[[2]]))
    if (is.na(v)) {
      cat(formatC(lab, width = -25), "|", strrep(" ", 12), "\n", sep = "")
      next
    }
    cat(stata_sp_row(lab, 24, shift = TRUE), if (grepl(")$", lab)) "" else " ", "|", stata_sp_num(v, 3, 12), " \n", sep = "")
  }
  cat("\n")
  invisible(r)
}
"##;

/// `mtable`, `mgen` and `mchange`: predictions at chosen values and the
/// changes in them, each with the delta method's standard error.
pub(super) const SPOST_MORE_HELPER: &str = r##"# the at() grid, the last variable changing fastest, the variables in the model's order
stata_sp_grid <- function(cx, at) {
  nm <- as.character(names(at))
  bad <- setdiff(nm, cx$vars)
  if (length(bad)) stop(bad[1], " is not in the model (at() of another variable is not translated yet)", call. = FALSE)
  if (!identical(nm, cx$vars[cx$vars %in% nm])) stop("at() with the variables in another order than the model's is not translated yet", call. = FALSE)
  if (!length(nm)) return(data.frame(matrix(nrow = 1, ncol = 0)))
  expand.grid(rev(at), KEEP.OUT.ATTRS = FALSE)[nm]
}
# the prediction at each row of the grid (a row per grid row, a column per outcome) and its
# standard error; at the means every other covariate is its mean (a float), else the
# prediction is averaged over the estimation sample
stata_sp_pred <- function(cx, at, atmeans) {
  g <- stata_sp_grid(cx, at)
  ng <- nrow(g)
  means <- if (atmeans) stats::setNames(lapply(cx$vars, function(v) stata_sp_float(mean(cx$data[[v]]))), cx$vars) else list()
  setrow <- function(r) {
    nd <- cx$data
    for (v in names(means)) nd[[v]] <- means[[v]]
    for (v in names(g)) nd[[v]] <- stata_sp_float(g[[v]][r])
    nd
  }
  f <- function(bb) {
    out <- NULL
    for (r in seq_len(ng)) {
      nd <- setrow(r)
      p <- if (atmeans) cx$pr(cx$design(nd[1, , drop = FALSE]), bb)[1, ] else colMeans(cx$pr(cx$design(nd), bb))
      out <- rbind(out, p)
    }
    out
  }
  P <- f(cx$b)
  J <- cx$jac(function(bb) as.vector(f(bb)), cx$b)
  se <- matrix(sqrt(rowSums((J %*% cx$V) * J)), nrow = ng)
  first <- setrow(1)
  list(g = g, P = P, se = se, first = vapply(cx$vars, function(v) first[[v]][1], 0))
}
stata_sp_expr <- function(kind, dep) switch(kind, poisson = paste0("Predicted number of ", dep), paste0("Pr(", dep, ")"))
stata_sp_predict <- function(kind) switch(kind, logit = "predict()", poisson = "predict()", "predict(outcome())")

stata_mtable <- function(kind, data, dep, at = list(), atmeans = FALSE, ci = FALSE) {
  cx <- stata_sp_ctx(kind, data)
  pd <- stata_sp_pred(cx, at, atmeans)
  K <- ncol(pd$P)
  if (ci && K > 1) stop("mtable, ci after ", kind, " is not translated yet", call. = FALSE)
  varying <- names(at)[vapply(at, length, 1L) > 1]
  fixed <- cx$vars[cx$vars %in% (if (atmeans) setdiff(cx$vars, varying) else setdiff(names(at), varying))]
  lab <- if (K > 1) cx$lev else if (kind == "poisson") "mu" else "Pr(y)"
  z <- stats::qnorm(0.975)
  val <- pd$P
  if (ci) val <- cbind(pd$P, pd$P - z * pd$se, pd$P + z * pd$se)
  if (ci) lab <- c(lab, "ll", "ul")
  cat("\nExpression: ", stata_sp_expr(kind, dep), ", ", stata_sp_predict(kind), "\n\n", sep = "")
  ng <- nrow(pd$P)
  nv <- length(varying)
  if (nv > 0) {
    w <- c(9, rep(10, nv - 1), rep(10, ncol(val)))
    cat(strrep(" ", 11), "|", stata_sp_row(c(varying, lab), w, shift = TRUE), "\n", sep = "")
    cat(" ", strrep("-", 10), "+", strrep("-", sum(w)), "\n", sep = "")
    for (r in seq_len(ng)) {
      cells <- c(vapply(varying, function(v) stata_sp_g3(stata_sp_float(pd$g[[v]][r])), ""), vapply(val[r, ], function(x) sprintf("%.3f", x), ""))
      cat(sprintf("%10d |", r), stata_sp_row(cells, w), "\n", sep = "")
    }
  } else {
    w <- c(8, rep(10, ncol(val) - 1))
    cat(stata_sp_row(lab, w, shift = TRUE), "\n", sep = "")
    cat(strrep("-", sum(w)), "\n", sep = "")
    cat(stata_sp_row(vapply(val[1, ], function(x) sprintf("%.3f", x), ""), w), "\n", sep = "")
  }
  cat("\n")
  if (length(fixed)) {
    w <- c(9, rep(10, length(fixed) - 1))
    cat("Specified values of covariates\n\n")
    cat(strrep(" ", 11), "|", stata_sp_row(fixed, w), "\n", sep = "")
    cat(" ", strrep("-", 10), "+", strrep("-", sum(w)), "\n", sep = "")
    cells <- vapply(fixed, function(v) stata_sp_g3(if (!is.null(at[[v]])) stata_sp_float(at[[v]]) else stata_sp_float(mean(cx$data[[v]]))), "")
    cat("   Current |", stata_sp_row(cells, w), "\n", sep = "")
  } else {
    cat("Specified values where .n indicates no values specified with at()\n\n")
    cat(strrep(" ", 11), "|", stata_sp_row("No at()", 9, shift = TRUE), "\n", sep = "")
    cat(" ", strrep("-", 10), "+", strrep("-", 9), "\n", sep = "")
    cat("   Current |", stata_sp_row(".n", 9), "\n", sep = "")
  }
  cat("\n")
  tab <- cbind(if (nv > 0) vapply(varying, function(v) stata_sp_float(pd$g[[v]]), numeric(ng)) else NULL, val)
  colnames(tab) <- c(varying, lab)
  rownames(tab) <- if (nv == 0 && ncol(val) == 1) "estimate" else as.character(seq_len(ng))
  r <- list(table = tab)
  if (atmeans) {
    # the values as typed (the first of an at() list) and the means in double precision
    v <- vapply(cx$vars, function(n) if (n %in% names(pd$g)) as.numeric(pd$g[[n]][1]) else mean(cx$data[[n]]), 0)
    r$atspec <- paste0(paste0(names(v), "=", vapply(v, stata_sp_atspec, ""), collapse = " "), " ")
  }
  invisible(r)
}

stata_mchange <- function(kind, data, dep, vars = character()) {
  cx <- stata_sp_ctx(kind, data)
  miss <- setdiff(vars, cx$vars)
  if (length(miss)) stop(miss[1], " is not in the model (Stata: r(111))", call. = FALSE)
  use <- if (length(vars)) cx$vars[cx$vars %in% vars] else cx$vars
  X0 <- cx$design(cx$data)
  P0 <- function(bb) colMeans(cx$pr(X0, bb))
  base <- P0(cx$b)
  K <- length(base)
  se_of <- function(f) {
    J <- cx$jac(f, cx$b)
    sqrt(rowSums((J %*% cx$V) * J))
  }
  one <- function(v, kindc) {
    sdv <- stats::sd(cx$data[[v]])
    if (kindc == "marg") {
      t <- 1e-3 * max(sdv, 1e-3)
      nu <- cx$data
      nd <- cx$data
      nu[[v]] <- nu[[v]] + t
      nd[[v]] <- nd[[v]] - t
      dX <- (cx$design(nu) - cx$design(nd)) / (2 * t)
      f <- function(bb) {
        h <- function(s) colMeans(cx$pr(X0 + s * dX, bb))
        (-h(2 * t) + 8 * h(t) - 8 * h(-t) + h(-2 * t)) / (12 * t)
      }
      return(list(ch = f(cx$b), se = se_of(f)))
    }
    nd <- cx$data
    nd[[v]] <- nd[[v]] + (if (kindc == "one") 1 else sdv)
    X1 <- cx$design(nd)
    f <- function(bb) colMeans(cx$pr(X1, bb)) - colMeans(cx$pr(X0, bb))
    list(ch = f(cx$b), se = se_of(f))
  }
  lev <- if (K > 1) cx$lev else if (kind == "poisson") "Rate" else "1"
  title <- switch(kind, poisson = "Changes in mu", "Changes in Pr(y)")
  cat(sprintf("\n%s: %s | Number of obs = %d\n\n", kind, title, cx$N))
  cat("Expression: ", stata_sp_expr(kind, dep), ", ", if (kind == "logit") "predict(pr)" else stata_sp_predict(kind), "\n\n", sep = "")
  multi <- K > 1
  w <- if (multi) c(10, rep(11, K - 1)) else c(10, 11)
  cat(strrep(" ", 13), "|", stata_sp_row(if (multi) lev else c("Change", "p-value"), w), " \n", sep = "")
  cat(strrep("-", 13), "+", strrep("-", sum(w)), "\n", sep = "")
  tab <- NULL
  nm <- character()
  p3 <- function(x) sprintf("%.3f", x)
  for (v in use) {
    cat(formatC(v, width = -13), "|", strrep(" ", sum(w)), "\n", sep = "")
    for (kc in c("one", "sd", "marg")) {
      res <- one(v, kc)
      z <- res$ch / res$se
      p <- 2 * stats::pnorm(-abs(z))
      lab <- switch(kc, one = "+1", sd = "+SD", marg = "Marginal")
      if (multi) {
        cat(sprintf("%12s |", lab), stata_sp_row(vapply(res$ch, p3, ""), w), " \n", sep = "")
        cat(sprintf("%12s |", "p-value"), stata_sp_row(vapply(p, p3, ""), w), " \n", sep = "")
        tab <- rbind(tab, res$ch, p)
        nm <- c(nm, paste0(v, ":", lab), paste0(v, ":p-value"))
      } else {
        cat(sprintf("%12s |", lab), stata_sp_row(c(p3(res$ch), p3(p)), w), " \n", sep = "")
        tab <- rbind(tab, c(res$ch, p))
        nm <- c(nm, paste0(v, ":", lab))
      }
    }
  }
  rownames(tab) <- nm
  colnames(tab) <- if (multi) lev else c("Change", "p-value")
  bp <- if (kind == "logit") c(1 - base, base) else base
  bl <- if (kind == "logit") c("0", "1") else if (kind == "poisson") "c1" else lev
  cat("\n", if (length(bp) > 1) "Average predictions" else "Average prediction", "\n\n", sep = "")
  if (length(bp) > 1) {
    bw <- c(10, rep(11, length(bp) - 1))
    cat(strrep(" ", 13), "|", stata_sp_row(bl, bw), " \n", sep = "")
    cat(strrep("-", 13), "+", strrep("-", sum(bw)), "\n", sep = "")
    cat(stata_sp_row("Pr(y|base)", 12, shift = TRUE), "|", stata_sp_row(vapply(bp, p3, ""), bw), " \n", sep = "")
  } else {
    cat(sprintf("%9.3f \n", bp))
  }
  cat("\n\n")
  bm <- matrix(bp, 1, dimnames = list(if (kind == "poisson") "Rate" else "Pr(y|base)", bl))
  invisible(list(centering = "uncentered", basepred = bm, table = tab))
}

stata_mgen <- function(cur, kind, data, dep, at, atmeans, stub, atext) {
  cx <- stata_sp_ctx(kind, data)
  pd <- stata_sp_pred(cx, at, atmeans)
  ng <- nrow(pd$P)
  K <- ncol(pd$P)
  if (ng > nrow(cur)) stop("mgen with more at() values than rows is not translated yet", call. = FALSE)
  z <- stats::qnorm(0.975)
  vars <- list()
  labs <- character()
  add <- function(name, x, label) {
    vars[[paste0(stub, name)]] <<- stata_sp_float(x)
    labs[paste0(stub, name)] <<- label
  }
  xs <- function() for (v in names(at)) add(v, pd$g[[v]], v)
  if (K == 1) {
    nm <- if (kind == "poisson") c("mu", "ll", "ul") else c("pr1", "ll1", "ul1")
    add(nm[1], pd$P[, 1], if (kind == "poisson") paste("mean", dep, "from margins") else "pr(y=1) from margins")
    add(nm[2], pd$P[, 1] - z * pd$se[, 1], "95% lower limit")
    add(nm[3], pd$P[, 1] + z * pd$se[, 1], "95% upper limit")
    xs()
  } else {
    cum <- numeric(ng)
    for (k in seq_len(K)) {
      add(paste0("pr", k), pd$P[, k], paste0("pr(y=", cx$lev[k], ") from margins"))
      add(paste0("ll", k), pd$P[, k] - z * pd$se[, k], "95% lower limit")
      add(paste0("ul", k), pd$P[, k] + z * pd$se[, k], "95% upper limit")
      if (k == 1) xs()
      cum <- cum + vars[[paste0(stub, "pr", k)]]
      add(paste0("Cpr", k), cum, paste0("pr(y<=", cx$lev[k], ")"))
    }
  }
  for (n in names(vars)) {
    if (n %in% names(cur)) stop("variable ", n, " already defined (Stata: r(110); not translated yet)", call. = FALSE)
  }
  for (n in names(vars)) {
    x <- c(vars[[n]], rep(NA_real_, nrow(cur) - ng))
    attr(x, "label") <- labs[[n]]
    attr(x, "format.stata") <- "%9.0g"
    cur[[n]] <- x
  }
  parts <- c(atext, if (atmeans) "atmeans", stata_sp_predict_opt(kind))
  cat("\nPredictions from: margins, ", paste(parts[nzchar(parts)], collapse = " "), "\n\n", sep = "")
  nms <- names(vars)
  wn <- max(8, nchar(nms))
  cat(sprintf("%-*s %5s %6s %9s %9s %9s  %s\n", wn, "Variable", "Obs", "Unique", "Mean", "Min", "Max", "Label"))
  cat(strrep("-", 79), "\n", sep = "")
  g <- function(x) stata_fmt(x, "%9.0g", trim = TRUE)
  for (n in nms) {
    x <- vars[[n]]
    cat(sprintf("%-*s %5d %6d %9s %9s %9s  %s\n", wn, n, length(x), length(unique(x)), g(mean(x)), g(min(x)), g(max(x)), labs[[n]]))
  }
  cat(strrep("-", 79), "\n", sep = "")
  tab <- do.call(cbind, lapply(vars, function(x) x))
  rownames(tab) <- as.character(seq_len(ng))
  fixed <- if (atmeans) setdiff(cx$vars, names(at)[vapply(at, length, 1L) > 1]) else character()
  if (length(fixed)) {
    cells <- vapply(fixed, function(v) g(stata_sp_float(if (!is.null(at[[v]])) at[[v]] else mean(cx$data[[v]]))), "")
    cat("Specified values of covariates\n")
    cat(paste0(vapply(fixed, function(v) formatC(v, width = 10), ""), collapse = ""), " \n", sep = "")
    cat(strrep("-", 10 * length(fixed)), "\n", sep = "")
    cat(paste0(vapply(cells, function(s) formatC(s, width = 10), ""), collapse = ""), " \n", sep = "")
  }
  cat("\n")
  structure(list(newvars = paste(nms, collapse = " "), table = tab), data = cur)
}
stata_sp_predict_opt <- function(kind) switch(kind, logit = "predict(pr)", poisson = "", "predict(outcome())")
"##;

const R_LISTCOEF: &[&str] = &["pvalue", "cmd", "table"];
const R_FITSTAT_LOGIT: &[&str] = &[
    "bic_k", "x2_df", "dev_df", "Vystar", "Verr", "r2_ctadj", "r2_ct", "tjur", "r2_ef", "r2_cu",
    "r2_ml", "r2_mz", "r2_mfadj", "r2_mf", "r2_adj", "r2", "bic_p", "bic_dev", "bic", "aicbyn",
    "aic", "x2p", "lrx2", "dev", "ll_0", "ll", "Nparm", "N",
];
const R_FITSTAT_ORDERED: &[&str] = &[
    "bic_k", "x2_df", "dev_df", "Vystar", "Verr", "r2_ctadj", "r2_ct", "r2_cu", "r2_ml", "r2_mz",
    "r2_mfadj", "r2_mf", "r2_adj", "r2", "bic_p", "bic_dev", "bic", "aicbyn", "aic", "x2p", "lrx2",
    "dev", "ll_0", "ll", "Nparm", "N",
];
const R_FITSTAT_COUNT: &[&str] = &[
    "bic_k", "x2_df", "dev_df", "r2_cu", "r2_ml", "r2_mfadj", "r2_mf", "r2_adj", "r2", "bic_p",
    "bic_dev", "bic", "aicbyn", "aic", "x2p", "lrx2", "dev", "ll_0", "ll", "Nparm", "N",
];

/// The model kind SPost13 is translated after, as the helpers name it.
fn kind_of(fit: Fit) -> Option<&'static str> {
    match fit {
        Fit::Logit => Some("logit"),
        Fit::Ologit => Some("ologit"),
        Fit::Mlogit => Some("mlogit"),
        Fit::Poisson => Some("poisson"),
        _ => None,
    }
}

impl Session {
    /// The model these commands read, and why they refuse the ones they do.
    fn spost_model(
        &self,
        what: &str,
        c: &Command,
        fits: &[Fit],
    ) -> Result<(super::model::Estimates, &'static str), Untranslated> {
        let est = self.estimates_for(what)?;
        let kind = match (kind_of(est.fit), fits.contains(&est.fit)) {
            (Some(k), true) => k,
            _ => {
                return Err(no(format!(
                    "{what} after {} is not translated (it is after {})",
                    est.fit.name(),
                    fits.iter().map(|f| f.name()).collect::<Vec<_>>().join(", ")
                )))
            }
        };
        if self.weighted_fit || self.svy_fit || self.fit_weight.is_some() {
            return Err(no(format!(
                "{what} after a fit with weights is not translated yet"
            )));
        }
        if self.fit_robust || self.fit_cluster {
            return Err(no(format!(
                "{what} after a fit with robust or clustered errors is not translated yet"
            )));
        }
        if !est.factors.is_empty() {
            return Err(no(format!(
                "{what} after a model with factor variables is not translated yet"
            )));
        }
        if c.parts.if_exp.is_some() || c.parts.in_range.is_some() {
            return Err(no(format!("{what} with if or in is not translated yet")));
        }
        Ok((est, kind))
    }

    /// The estimation sample, as it was fitted or, once the data may have
    /// changed, the current values of its rows (as `margins` does).
    fn spost_rows(&mut self, what: &str, out: &mut Out) -> Result<String, Untranslated> {
        if !self.changed_since_fit {
            Ok("stata_data".to_string())
        } else if self.esample {
            out.caveat(
                "the data changed since the model, so the current values of its rows are used",
            );
            Ok(format!("{}[stata_esample, , drop = FALSE]", self.data()?))
        } else {
            Err(no(format!(
                "{what} after a command that may have changed the rows since the model is not translated yet"
            )))
        }
    }

    fn spost_run(&mut self, c: &Command, out: &mut Out, call: String) {
        for h in [
            "stata_spost",
            "stata_ml_header",
            "stata_fmt",
            "stata_returned",
        ] {
            self.helpers.insert(h);
        }
        let call = format!("stata_r <- {call}");
        out.line(if self.quiet(c) {
            format!("invisible(utils::capture.output({call}))")
        } else {
            call
        });
    }

    /// `listcoef [varlist] [, percent]`.
    pub(super) fn listcoef(
        &mut self,
        c: &Command,
        opts: &Opts,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("percent", 3)]) {
            return Err(no(format!(
                "listcoef with the option {o} is not translated yet"
            )));
        }
        let (est, kind) = self.spost_model(
            "listcoef",
            c,
            &[Fit::Logit, Fit::Ologit, Fit::Mlogit, Fit::Poisson],
        )?;
        let vars: Vec<String> = c
            .parts
            .main
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if let Some(v) = vars.iter().find(|v| !is_name(v)) {
            return Err(no(format!(
                "listcoef {v}: names are translated (patterns and ranges are when the do-file runs)"
            )));
        }
        let rows = self.spost_rows("listcoef", out)?;
        let list = if vars.is_empty() {
            "character()".to_string()
        } else {
            format!(
                "c({})",
                vars.iter()
                    .map(|v| r_text(v))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let call = format!(
            "stata_listcoef({}, {rows}, {}, {list}, percent = {})",
            r_text(kind),
            r_text(&est.dep),
            super::stats::r_logical(opts.has("percent", 3))
        );
        self.spost_run(c, out, call);
        self.r_new = Some((R_LISTCOEF, "listcoef".into()));
        Ok(())
    }

    /// `fitstat`.
    pub(super) fn fitstat(
        &mut self,
        c: &Command,
        opts: &Opts,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[]) {
            return Err(no(format!(
                "fitstat with the option {o} is not translated yet"
            )));
        }
        if !c.parts.main.trim().is_empty() {
            return Err(no("fitstat with a model list is not translated yet"));
        }
        let (est, kind) =
            self.spost_model("fitstat", c, &[Fit::Logit, Fit::Ologit, Fit::Poisson])?;
        let rows = self.spost_rows("fitstat", out)?;
        let call = format!(
            "stata_fitstat({}, {rows}, {})",
            r_text(kind),
            r_text(&est.dep)
        );
        self.spost_run(c, out, call);
        self.r_new = Some((
            match kind {
                "logit" => R_FITSTAT_LOGIT,
                "ologit" => R_FITSTAT_ORDERED,
                _ => R_FITSTAT_COUNT,
            },
            "fitstat".into(),
        ));
        Ok(())
    }
}

/// The r() of `mtable`, `mchange` and `mgen` that hold text (macros).
pub(super) fn text_name(cmd: &str, name: &str) -> bool {
    matches!(
        (cmd, name),
        ("mtable", "atspec") | ("mchange", "centering") | ("mgen", "newvars")
    )
}

const R_MTABLE: &[&str] = &["table"];
const R_MTABLE_MEANS: &[&str] = &["atspec", "table"];
const R_MCHANGE: &[&str] = &["centering", "basepred", "table"];
const R_MGEN: &[&str] = &["newvars", "table"];

/// A numlist: numbers and `a(d)b`.
fn numlist(text: &str) -> Result<Vec<f64>, Untranslated> {
    let bad = || no(format!("{text} is not a list of numbers"));
    let mut out = Vec::new();
    for tok in text.split_whitespace() {
        if let Some((a, rest)) = tok.split_once('(') {
            let (d, b) = rest.split_once(')').ok_or_else(bad)?;
            let (a, d, b) = (
                a.parse::<f64>().map_err(|_| bad())?,
                d.parse::<f64>().map_err(|_| bad())?,
                b.parse::<f64>().map_err(|_| bad())?,
            );
            if d == 0.0 || (b - a) / d < 0.0 || (b - a) / d > 10_000.0 {
                return Err(bad());
            }
            let n = ((b - a) / d + 1e-9).floor() as usize;
            out.extend((0..=n).map(|i| a + d * i as f64));
        } else {
            out.push(tok.parse::<f64>().map_err(|_| bad())?);
        }
    }
    if out.is_empty() || out.iter().any(|v| !v.is_finite()) {
        return Err(bad());
    }
    Ok(out)
}

/// `at(x=1 w=(1 2 3) z=(0(0.5)2))` as R's `list("x" = 1, ...)` and the names.
fn at_list(text: &str) -> Result<(String, Vec<String>), Untranslated> {
    let mut parts = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let (name, after) = rest
            .split_once('=')
            .ok_or_else(|| no(format!("at({text}) needs name=value")))?;
        let name = name.trim();
        if !is_name(name) || names.iter().any(|n| n == name) {
            return Err(no(format!(
                "at({text}): {name} is not a variable name written once (statistics such as (mean) are not translated yet)"
            )));
        }
        let after = after.trim_start();
        let (values, next) = if let Some(inner) = after.strip_prefix('(') {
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
        names.push(name.to_string());
        rest = next.trim_start();
    }
    Ok((format!("list({})", parts.join(", ")), names))
}

impl Session {
    /// `mtable [, at(...) atmeans ci]`.
    pub(super) fn mtable(
        &mut self,
        c: &Command,
        opts: &Opts,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("at", 2), ("atmeans", 3), ("ci", 2)]) {
            return Err(no(format!(
                "mtable with the option {o} is not translated yet"
            )));
        }
        if !c.parts.main.trim().is_empty() {
            return Err(no("mtable with an expression is not translated yet"));
        }
        let (est, kind) = self.spost_model(
            "mtable",
            c,
            &[Fit::Logit, Fit::Ologit, Fit::Mlogit, Fit::Poisson],
        )?;
        let at = match opts.arg("at", 2) {
            Some(a) => at_list(&a)?.0,
            None => "list()".to_string(),
        };
        let atmeans = opts.has("atmeans", 3);
        let rows = self.spost_rows("mtable", out)?;
        let call = format!(
            "stata_mtable({}, {rows}, {}, at = {at}, atmeans = {}, ci = {})",
            r_text(kind),
            r_text(&est.dep),
            super::stats::r_logical(atmeans),
            super::stats::r_logical(opts.has("ci", 2))
        );
        self.helpers.insert("stata_spost_more");
        self.spost_run(c, out, call);
        self.r_new = Some((
            if atmeans { R_MTABLE_MEANS } else { R_MTABLE },
            "mtable".into(),
        ));
        Ok(())
    }

    /// `mchange [varlist]`.
    pub(super) fn mchange(
        &mut self,
        c: &Command,
        opts: &Opts,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[]) {
            return Err(no(format!(
                "mchange with the option {o} is not translated yet"
            )));
        }
        let (est, kind) = self.spost_model(
            "mchange",
            c,
            &[Fit::Logit, Fit::Ologit, Fit::Mlogit, Fit::Poisson],
        )?;
        let vars: Vec<String> = c
            .parts
            .main
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if let Some(v) = vars.iter().find(|v| !is_name(v)) {
            return Err(no(format!(
                "mchange {v}: names are translated (patterns and ranges are when the do-file runs)"
            )));
        }
        let rows = self.spost_rows("mchange", out)?;
        let list = if vars.is_empty() {
            "character()".to_string()
        } else {
            format!(
                "c({})",
                vars.iter()
                    .map(|v| r_text(v))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let call = format!(
            "stata_mchange({}, {rows}, {}, {list})",
            r_text(kind),
            r_text(&est.dep)
        );
        self.helpers.insert("stata_spost_more");
        self.spost_run(c, out, call);
        self.r_new = Some((R_MCHANGE, "mchange".into()));
        // mchange keeps its model as _mc_model, with e(sample) in _est__mc_model (Stata 19)
        self.store_fit("_mc_model", "mchange", out)?;
        Ok(())
    }

    /// `mgen, at(...) [atmeans stub(name)]`.
    pub(super) fn mgen(
        &mut self,
        c: &Command,
        opts: &Opts,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        if let Some(o) = opts.other(&[("at", 2), ("atmeans", 3), ("stub", 4)]) {
            return Err(no(format!(
                "mgen with the option {o} is not translated yet"
            )));
        }
        if !c.parts.main.trim().is_empty() {
            return Err(no("mgen with an expression is not translated yet"));
        }
        let (est, kind) = self.spost_model(
            "mgen",
            c,
            &[Fit::Logit, Fit::Ologit, Fit::Mlogit, Fit::Poisson],
        )?;
        let Some(at_text) = opts.arg("at", 2) else {
            return Err(no("mgen without at() is not translated yet"));
        };
        let (at, names) = at_list(&at_text)?;
        let stub = match opts.arg("stub", 4) {
            Some(s) if is_name(s.trim()) => s.trim().to_string(),
            Some(s) => return Err(no(format!("mgen, stub({s}): a name is needed"))),
            None => "_".to_string(),
        };
        let atmeans = opts.has("atmeans", 3);
        let rows = self.spost_rows("mgen", out)?;
        let d = self.data()?;
        let call = format!(
            "stata_mgen({d}, {}, {rows}, {}, {at}, {}, {}, {})",
            r_text(kind),
            r_text(&est.dep),
            super::stats::r_logical(atmeans),
            r_text(&stub),
            r_text(&format!("at({})", at_text.trim()))
        );
        self.helpers.insert("stata_spost_more");
        self.spost_run(c, out, call);
        out.line(format!("{d} <- attr(stata_r, \"data\")"));
        out.line("attr(stata_r, \"data\") <- NULL");
        // the new variables: for one outcome their names are known here
        if matches!(kind, "logit" | "poisson") {
            let mut new: Vec<String> = if kind == "poisson" {
                ["mu", "ll", "ul"]
                    .iter()
                    .map(|s| format!("{stub}{s}"))
                    .collect()
            } else {
                ["pr1", "ll1", "ul1"]
                    .iter()
                    .map(|s| format!("{stub}{s}"))
                    .collect()
            };
            new.extend(names.iter().map(|n| format!("{stub}{n}")));
            for v in new {
                self.kinds.insert(v.clone(), Kind::Number);
                self.storage.insert(v, Storage::Float);
            }
        }
        self.r_new = Some((R_MGEN, "mgen".into()));
        Ok(())
    }
}
