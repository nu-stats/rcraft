# margins after tobit, intreg, truncreg, cloglog, hetprobit and heckman: the prediction averaged over the estimation
# sample (or at the settings of at() and atmeans), its derivative with respect to a variable for dydx(), delta-method
# errors from the model's own variance. The prediction is the model's predict(), recomputed with the coefficients
# moved one at a time for the Jacobian.
# the coefficients as the model's e(b) without the zero columns of factors' base levels
stata_cx_theta <- function(e) {
  pos <- which(!grepl("[0-9]b\\.", colnames(e$b)))
  list(pos = pos, theta = e$b[1, pos], V = e$V[pos, pos, drop = FALSE])
}
# the model with its coefficients set to theta (what predict reads)
stata_cx_withb <- function(e, th, theta) {
  nb <- length(theta)
  nx <- length(attr(e, "stata_b"))
  switch(e$cmd,
    tobit = { attr(e, "stata_b")[] <- theta[seq_len(nx)]; e$b[1, th$pos] <- theta },
    intreg = { attr(e, "stata_b")[] <- theta[seq_len(nx)]; e$sigma <- exp(theta[nb]) },
    truncreg = { attr(e, "stata_b")[] <- theta[seq_len(nx)]; e$sigma <- theta[nb] },
    cloglog = { attr(e, "stata_b")[] <- theta },
    hetprobit = { e$b[1, ] <- theta },
    heckman = { e$b[1, ] <- theta; e$lambda <- tanh(theta[nb - 1]) * exp(theta[nb]) })
  e
}
stata_cx_predict_with <- function(e, d, what, a = NULL, b = NULL) {
  switch(e$cmd,
    cloglog = stata_cloglog_predict(e, d, what),
    hetprobit = stata_hetprobit_predict(e, d, what),
    heckman = stata_heckman_predict(e, d, what),
    stata_tobit_predict(e, d, what, a, b))
}
# the variables of the model's equations in the order they appear, and which are factors with their levels
stata_cx_modelvars <- function(e) {
  ar <- attr(e, "stata_areg")
  vars <- if (identical(e$cmd, "heckman")) unique(c(ar$terms, ar$sel)) else unique(c(ar$nmx, ar$het))
  vars <- unique(sub("^[0-9]+[bo]*\\.", "", vars))
  xl <- if (!is.null(ar$xlev)) ar$xlev else list()
  names(xl) <- sub("^[A-Za-z_.]+\\(([^,()]+).*\\)$", "\\1", names(xl))
  list(vars = vars, xlev = xl)
}
stata_cx_margins <- function(e, d, rows, w = NULL, what = NULL, a = NULL, b = NULL, dydx = character(), at = list(),
                             atmeans = FALSE, level = 95, expr = "", show = TRUE, nobs = NULL) {
  if (isTRUE(attr(e, "stata_disp")$twostep)) stop("RCraft: margins after heckman, twostep is not translated yet", call. = FALSE)
  th <- stata_cx_theta(e)
  theta <- th$theta
  V <- th$V
  mv <- stata_cx_modelvars(e)
  vars <- mv$vars
  fcts <- names(mv$xlev)
  x0 <- d[rows, , drop = FALSE]
  ww <- if (is.null(w)) NULL else w[rows]
  fl <- function(x) readBin(writeBin(as.numeric(x), raw(), size = 4), "double", size = 4, n = length(x))
  num <- stata_cx_num
  wmean <- function(v) { v <- num(v); if (is.null(ww)) mean(v) else sum(ww * v) / sum(ww) }
  avg <- function(v) if (is.null(ww) || length(v) == 1) mean(v) else sum(ww * v) / sum(ww)
  stat <- function(s, v) {
    xx <- num(x0[[v]])
    ok <- !is.na(xx)
    u <- xx[ok]
    if (identical(s, "mean")) return(wmean(x0[[v]]))
    p <- switch(s, median = 50, min = 0, max = 100, as.numeric(sub("^p", "", s)))
    if (is.null(ww)) {
      if (p == 0) return(min(u))
      if (p == 100) return(max(u))
      return(unname(stats::quantile(u, p / 100, type = 2)))
    }
    # weighted: the first value whose cumulative weight reaches p% of the weights, the mean of it and the next when it is exact
    o <- order(u); u <- u[o]; wv <- ww[ok][o]
    cw <- cumsum(wv); tg <- p / 100 * sum(wv)
    if (p == 0) return(u[1L])
    i <- which(cw >= tg - 1e-9 * sum(wv))[1L]
    if (abs(cw[i] - tg) < 1e-9 * sum(wv) && i < length(u)) (u[i] + u[i + 1L]) / 2 else u[i]
  }
  # the at() settings: the variables in the model's order, the last changing fastest
  ats <- list()
  for (s in at) {
    labs <- vapply(names(s), function(v) if (is.character(s[[v]])) s[[v]] else "", "")
    s <- lapply(stats::setNames(names(s), names(s)), function(v) { z <- s[[v]]; if (is.character(z)) stat(z, v) else z })
    bad <- setdiff(names(s), vars)
    if (length(bad)) stop("variable ", bad[1], " not found in list of covariates (Stata: r(322))", call. = FALSE)
    s <- s[order(match(names(s), vars))]
    g <- expand.grid(rev(s), KEEP.OUT.ATTRS = FALSE)[names(s)]
    for (r in seq_len(nrow(g))) {
      one <- as.list(g[r, , drop = FALSE])
      attr(one, "stat") <- labs
      ats[[length(ats) + 1L]] <- one
    }
  }
  nat <- length(ats)
  if (nat == 0L) ats <- list(list())
  if (atmeans && length(fcts) > 0) stop("RCraft: atmeans after a model with factor variables is not translated yet", call. = FALSE)
  setting <- function(s) {
    nd <- x0
    if (atmeans) for (v in setdiff(vars, names(s))) nd[[v]] <- fl(wmean(x0[[v]]))
    for (v in names(s)) nd[[v]] <- fl(s[[v]])
    nd
  }
  if (length(dydx) > 0L && nat > 1L) stop("RCraft: margins, dydx() with several at() settings after ", e$cmd, " is not translated yet", call. = FALSE)
  if (identical(dydx, "*")) dydx <- vars
  for (v in dydx) if (!v %in% vars) stop("invalid dydx() option;\n", v, " not found in list of covariates (Stata: r(322))", call. = FALSE)
  pr <- function(thv, dd) stata_cx_predict_with(stata_cx_withb(e, th, thv), dd, what, a, b)
  items <- list()
  labels <- character()
  kinds <- character()
  flats <- logical()
  add <- function(f, lab, kind, flat = FALSE) { items[[length(items) + 1L]] <<- f; labels <<- c(labels, lab); kinds <<- c(kinds, kind); flats <<- c(flats, flat) }
  if (length(dydx) == 0L) {
    for (i in seq_along(ats)) local({
      nd <- setting(ats[[i]])
      add(function(thv) avg(pr(thv, nd)), if (nat > 1L) as.character(i) else "_cons", if (nat > 1L) "at" else "cons")
    })
  } else {
    nd <- setting(ats[[1L]])
    for (v in dydx) {
      if (v %in% fcts) {
        local({
          vv <- v
          lv <- mv$xlev[[vv]]
          d0 <- nd; d0[[vv]] <- as.numeric(lv[1L])
          for (l in lv[-1L]) local({
            ll <- l
            d1 <- nd; d1[[vv]] <- as.numeric(ll)
            add(function(thv) avg(pr(thv, d1) - pr(thv, d0)), paste0(ll, ".", vv), if (length(lv) > 2L) paste0("f:", vv) else "fp")
          })
        })
      } else {
        local({
          xv <- num(nd[[v]])
          h <- 1e-3 * (mean(abs(xv)) + 1e-3)
          at <- function(k) { z <- nd; z[[v]] <- xv + k * h; z }
          d2 <- at(2); d1 <- at(1); m1 <- at(-1); m2 <- at(-2)
          # the five-point difference, as StatCraft's margins takes it
          add(function(thv) avg((-pr(thv, d2) + 8 * pr(thv, d1) - 8 * pr(thv, m1) + pr(thv, m2)) / (12 * h)), v, "c", flat = identical(pr(theta, d2), pr(theta, m2)))
        })
      }
    }
  }
  m <- vapply(items, function(f) f(theta), 0)
  m[flats] <- 0
  J <- t(vapply(seq_along(items), function(i) vapply(seq_along(theta), function(j) {
    h <- 1e-5 * (abs(theta[j]) + 1e-3)
    tp <- theta; tm <- theta
    tp[j] <- theta[j] + h; tm[j] <- theta[j] - h
    (items[[i]](tp) - items[[i]](tm)) / (2 * h)
  }, 0), numeric(length(theta))))
  if (length(items) == 1L) J <- matrix(J, 1L)
  J[flats, ] <- 0
  Vm <- J %*% V %*% t(J)
  omitted <- length(dydx) > 0L & flats
  names(m) <- labels
  dimnames(Vm) <- list(labels, labels)
  small <- identical(e$cmd, "tobit") && (is.null(what) || identical(what, "xb"))
  dfr <- if (small) { v <- attr(e, "stata_disp")$df_r; if (is.null(v)) Inf else v } else Inf
  allfixed <- length(vars) > 0L && all(vars %in% c(if (atmeans) vars, unlist(lapply(ats, names))))
  if (show) {
    ttl <- if (length(dydx) > 0L) (if (allfixed) "Conditional marginal effects" else "Average marginal effects") else if (allfixed) "Adjusted predictions" else "Predictive margins"
    nn <- if (!is.null(ww) && identical(e$wtype, "fweight")) sum(ww) else nrow(x0)
    cat("\n", sprintf("%-59sNumber of obs = %s", ttl, format(nn, big.mark = ",")), "\n", sep = "")
    cat("Model VCE: ", if (!is.null(e$vcetype)) "Robust" else "OIM", "\n\n", sep = "")
    cat("Expression: ", expr, "\n", sep = "")
    if (length(dydx) > 0L) cat("dy/dx wrt:  ", paste(vapply(seq_along(items), function(i) labels[i], ""), collapse = " "), "\n", sep = "")
    # the settings as Stata lists them, the values right-aligned to a common width
    fixed <- lapply(ats, function(s) {
      f <- list()
      st <- attr(s, "stat")
      for (v in vars) {
        if (!is.null(s[[v]])) f[[v]] <- list(val = s[[v]], tag = if (!is.null(st) && nzchar(st[[v]])) paste0(" (", st[[v]], ")") else "")
        else if (atmeans) f[[v]] <- list(val = fl(wmean(x0[[v]])), tag = " (mean)")
      }
      f
    })
    if (any(lengths(fixed) > 0L)) {
      txt <- lapply(fixed, function(f) vapply(f, function(z) stata_fmt(z$val, "%9.0g", trim = TRUE), ""))
      wd <- max(nchar(unlist(txt)))
      nw <- max(nchar(unlist(lapply(fixed, names))))
      for (i in seq_along(fixed)) {
        lead <- if (nat > 1L) paste0(i, "._at: ") else "At: "
        f <- fixed[[i]]
        for (q in seq_along(f)) {
          cat(if (q == 1L) lead else strrep(" ", nchar(lead)), formatC(names(f)[q], width = -nw), " = ", formatC(txt[[i]][q], width = wd), f[[q]]$tag, "\n", sep = "")
        }
      }
    }
    cat("\n", strrep("-", 78), "\n", sep = "")
    tst <- if (is.finite(dfr)) "t" else "z"
    cat(strrep(" ", 13), "|            Delta-method\n", sep = "")
    cat(strrep(" ", 13), "|", if (length(dydx) > 0L) "      dy/dx" else "     Margin", "   std. err.      ", tst, "    P>|", tst, "|     [", format(level), "% conf. interval]\n", sep = "")
    cat(strrep("-", 13), "+", strrep("-", 64), "\n", sep = "")
    se <- sqrt(pmax(diag(Vm), 0))
    crit <- if (is.finite(dfr)) stats::qt((1 + level / 100) / 2, dfr) else stats::qnorm((1 + level / 100) / 2)
    pad <- stata_tab_pad
    row <- function(j, label) {
      st <- m[j] / se[j]
      p <- if (is.finite(dfr)) 2 * stats::pt(-abs(st), dfr) else 2 * stats::pnorm(-abs(st))
      if (omitted[j]) { cat(label, " |", pad("0", 11), "  (omitted)\n", sep = ""); return(invisible()) }
      cat(label, " |", pad(stata_tab_g(m[j]), 11), pad(stata_tab_g(se[j]), 11), pad(sprintf("%.2f", st), 9), pad(sprintf("%.3f", p), 8),
          pad(stata_tab_g(m[j] - crit * se[j]), 13), pad(stata_tab_g(m[j] + crit * se[j]), 12), "\n", sep = "")
    }
    if (nat > 1L && length(dydx) == 0L) {
      cat(pad("_at", 12), " |\n", sep = "")
      for (j in seq_along(items)) row(j, paste0(pad(labels[j], 11), " "))
    } else if (length(dydx) == 0L) {
      row(1L, pad("_cons", 12))
    } else {
      cur <- ""
      prevblock <- FALSE
      for (j in seq_along(items)) {
        blk <- startsWith(kinds[j], "f:")
        v <- if (blk) sub("^f:", "", kinds[j]) else ""
        if (blk && !identical(v, cur)) {
          if (j > 1L) cat(strrep(" ", 13), "|\n", sep = "")
          cat(pad(stata_tab_abbrev(v), 12), " |\n", sep = "")
          cur <- v
        } else if (!blk && prevblock) {
          cat(strrep(" ", 13), "|\n", sep = "")
        }
        row(j, if (blk) paste0(pad(sub("\\..*$", "", labels[j]), 11), " ") else pad(stata_tab_abbrev(labels[j]), 12))
        prevblock <- blk
        if (!blk) cur <- ""
      }
    }
    cat(strrep("-", 78), "\n", sep = "")
    if (any(startsWith(kinds, "f:") | kinds == "fp")) cat("Note: dy/dx for factor levels is the discrete change from the base level.\n")
  }
  # e(b) and r(table) of a factor's effects hold its base level too, as a zero (1b.g3), in the levels' order
  nm <- character(); src <- integer(); done <- character()
  for (j in seq_along(items)) {
    k <- kinds[j]
    if (k == "fp" || startsWith(k, "f:")) {
      v <- if (k == "fp") sub("^[0-9]+\\.", "", labels[j]) else sub("^f:", "", k)
      if (!v %in% done) {
        done <- c(done, v)
        lv <- mv$xlev[[v]]
        for (l in lv) {
          if (identical(l, lv[1L])) { nm <- c(nm, paste0(l, "b.", v)); src <- c(src, NA_integer_) }
          else { nm <- c(nm, paste0(l, ".", v)); src <- c(src, match(paste0(l, ".", v), labels)) }
        }
      }
    } else { nm <- c(nm, labels[j]); src <- c(src, j) }
  }
  have <- !is.na(src)
  full_b <- stats::setNames(numeric(length(nm)), nm)
  full_b[have] <- m[src[have]]
  full_V <- matrix(0, length(nm), length(nm), dimnames = list(nm, nm))
  full_V[have, have] <- Vm[src[have], src[have]]
  nase <- rep(FALSE, length(nm)); nase[have] <- omitted[src[have]]; nase[!have] <- TRUE
  invisible(list(b = m, V = Vm, full_b = full_b, full_V = full_V, nase = nase, df = dfr, level = level / 100, at = ats, omitted = omitted,
                 nobs = if (!is.null(ww) && identical(e$wtype, "fweight")) sum(ww) else nrow(x0)))
}
# r(table): as margins' own, with the standard error missing where the effect is a base level or omitted
stata_cx_mtable <- function(m) {
  tb <- stata_margins_table(m)
  tb["se", m$nase] <- NA
  tb
}
# the Expression line: Stata's words for the prediction
stata_cx_mexpr <- function(e, what, ptext) {
  dep <- strsplit(e$depvar, " ", fixed = TRUE)[[1]][1]
  pt <- paste0("predict(", ptext, ")")
  g <- function(t) stata_fmt(as.numeric(t), "%9.0g", trim = TRUE)
  cond <- function() {
    inner <- sub("^[a-z]+\\((.*)\\)$", "\\1", ptext)
    ab <- trimws(strsplit(inner, ",", fixed = TRUE)[[1]])
    lo <- ab[1] != "."; hi <- ab[2] != "."
    if (lo && hi) paste0(g(ab[1]), "<", dep, "<", g(ab[2])) else if (lo) paste0(dep, ">", g(ab[1])) else paste0(dep, "<", g(ab[2]))
  }
  sel <- unique(sub(":.*$", "", colnames(e$b)))[2]
  switch(what,
    xb = paste0("Linear prediction, ", pt),
    pr = if (ptext == "" || identical(ptext, "pr")) paste0("Pr(", dep, "), ", pt) else paste0("Pr(", cond(), "), ", pt),
    e = paste0("E(", dep, "|", cond(), "), ", pt),
    ystar = paste0("E(", dep, "*|", cond(), "), ", pt),
    sigma = paste0("Sigma, ", pt),
    xbsel = paste0("Linear prediction of ", sel, ", ", pt),
    psel = paste0("Pr(", sel, "), ", pt),
    mills = paste0("Mills' ratio, ", pt),
    ycond = paste0("E(", dep, "|Zg>0), ", pt),
    yexp = paste0("E(", dep, "*|Pr(", sel, ")), ", pt))
}
