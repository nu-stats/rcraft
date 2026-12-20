# RCraft browser edition: faster permutation tests (P8.5, phase 5a), the user's R side.
#
# Typed at R's console after pool.R in console mode (webR) and nowhere else;
# desktop R never sees it. A permutation test is 50,000 calls of a small
# statistic, and every call is slow in webR (5 to 12 times desktop R, against
# 3.6 for a whole bootstrap), so the loop the Permutation test dialog writes
#
#   t <- replicate(B, stat(sample(second)))        # or stat(sample.int(n)),
#                                                  # or the same within strata
# is answered here instead, with the same shuffles from the same seed:
#
#   - the shuffles are drawn in blocks, call for call as `replicate` draws
#     them, so the seed ends where desktop R's ends;
#   - the difference of means, the difference of medians and the correlation
#     are then computed for a whole block in one call (the means to within
#     1e-15 of the loop; the correlation to the last digit; the median to the last digit
#     where R's mean() has extended precision, one digit off on Apple silicon);
#   - a regression coefficient is a model fit per shuffle: the helpers (pool.R)
#     take chunks of the shuffles, each starting from the seed state the
#     chunk would have in the plain loop.
#
# Only the exact loops and statistics the dialog writes are recognized (their
# text is compared, and the data are checked); any other call of `replicate`
# goes to base R's own, and anything that goes wrong restores the seed and
# does the same. A result is never different, only slower.
local({
  where <- as.environment("rcraft:session")
  min_work <- 1.5

  key <- function(e) paste(deparse(e, width.cutoff = 500L, control = c("keepNA", "keepInteger")), collapse = " ")
  src <- function(text) key(parse(text = text, keep.source = FALSE)[[1L]])
  # a function as `stat` is deparsed once evaluated
  fun <- function(text) key(eval(parse(text = text, keep.source = FALSE)[[1L]], baseenv()))

  # the loops (the expression `replicate` is given) and the statistics
  # `stat` the dialog writes, as text
  loops <- c(
    two = src("stat(sample(second))"),
    two_strata = src("{ s <- second; for (u in units) s[u] <- s[u][sample.int(length(u))]; stat(s) }"),
    one = src("stat(sample.int(n))"),
    one_strata = src("{ p <- seq_len(n); for (u in units) p[u] <- u[sample.int(length(u))]; stat(p) }"))
  stats_known <- c(
    means = fun("function(s) mean(y[s]) - mean(y[!s])"),
    medians = fun("function(s) stats::median(y[s]) - stats::median(y[!s])"),
    correlation = fun("function(p) stats::cor(x, y[p])"),
    coefficient = fun("function(p) stats::lm.fit(cbind(1, x[p], Z), y)$coefficients[[2]]"))

  # n x k positions of k shuffles, drawn call for call as the loops draw them.
  # The closures made here carry only n and units (the helpers receive them).
  make_draw <- function(n, units) {
    n <- n
    units <- units
    function(k) {
      if (is.null(units)) {
        vapply(seq_len(k), function(j) sample.int(n), integer(n))
      } else {
        vapply(seq_len(k), function(j) {
          p <- seq_len(n)
          for (u in units) p[u] <- u[sample.int(length(u))]
          p
        }, integer(n))
      }
    }
  }
  environment(make_draw) <- baseenv()
  # the draws alone, nothing kept: moves the seed along
  make_skip <- function(n, units) {
    n <- n
    units <- units
    function(k) {
      if (is.null(units)) {
        for (j in seq_len(k)) sample.int(n)
      } else {
        for (j in seq_len(k)) for (u in units) sample.int(length(u))
      }
      invisible()
    }
  }
  environment(make_skip) <- baseenv()
  # a statistic for a block of positions, computed in one call
  make_block <- function(kind, y, x, second) {
    n <- length(y)
    if (kind == "means") {
      k2 <- sum(second)
      k1 <- n - k2
      sy <- sum(y)
      return(function(P) {
        cs <- as.vector(crossprod(matrix(second[P], n), y))
        cs / k2 - (sy - cs) / k1
      })
    }
    if (kind == "medians") {
      k2 <- sum(second)
      k1 <- n - k2
      ord <- order(y)
      ys <- y[ord]
      med <- function(w, k) {
        v <- matrix(ys[((w - 1L) %% n) + 1L], k)
        h <- (k + 1L) %/% 2L
        if (k %% 2L == 1L) v[h, ] else (v[h, ] + v[h + 1L, ]) / 2
      }
      return(function(P) {
        M <- matrix(second[P], n)[ord, , drop = FALSE]
        med(which(M), k2) - med(which(!M), k1)
      })
    }
    function(P) as.vector(stats::cor(x, matrix(y[P], n)))
  }

  attempt <- function(reps, e, env) {
    shape <- match(key(e), loops)
    if (is.na(shape)) return(NULL)
    if (!is.numeric(reps) || length(reps) != 1L || is.na(reps) || reps < 2 || reps > 2e9) return(NULL)
    reps <- as.integer(reps)
    # the dialog writes its loop inside local(): a loop in the workspace itself has data the
    # helpers could not see (a closure sent to them carries its own environment, not the workspace)
    if (identical(env, globalenv())) return(NULL)
    stat <- get0("stat", envir = env, inherits = FALSE)
    if (!is.function(stat) || !identical(environment(stat), env)) return(NULL)
    kind <- names(stats_known)[match(key(stat), stats_known)]
    if (is.na(kind)) return(NULL)
    two <- names(loops)[shape] %in% c("two", "two_strata")
    if (two != (kind %in% c("means", "medians"))) return(NULL)
    strata <- names(loops)[shape] %in% c("two_strata", "one_strata")
    g <- function(name) get0(name, envir = env, inherits = FALSE)
    n <- g("n"); y <- g("y")
    if (!is.numeric(n) || length(n) != 1L || is.na(n) || n < 3 || n > 1e7) return(NULL)
    n <- as.integer(n)
    if (!is.numeric(y) || length(y) != n || anyNA(y) || !all(is.finite(y))) return(NULL)
    second <- x <- Z <- units <- NULL
    if (two) {
      second <- g("second")
      if (!is.logical(second) || length(second) != n || anyNA(second) ||
          sum(second) < 1L || sum(second) > n - 1L) return(NULL)
    } else {
      x <- g("x")
      if (!is.numeric(x) || length(x) != n || anyNA(x) || !all(is.finite(x))) return(NULL)
      if (kind == "correlation" && (stats::sd(x) == 0 || stats::sd(y) == 0)) return(NULL)
      if (kind == "coefficient") {
        Z <- g("Z")
        if (!is.matrix(Z) || !is.numeric(Z) || nrow(Z) != n || anyNA(Z)) return(NULL)
      }
    }
    if (strata) {
      units <- g("units")
      if (!is.list(units) || length(units) < 1L || any(lengths(units) < 1L) ||
          !identical(sort(as.integer(unlist(units, use.names = FALSE))), seq_len(n))) return(NULL)
      units <- lapply(units, as.integer)
    }
    # the functions the loop and the statistic call are base R's own
    for (f in c("sample", "sample.int", "seq_len", "mean", "cbind", "vapply"))
      if (!identical(get0(f, envir = env), get(f, envir = baseenv()))) return(NULL)
    if (!exists(".Random.seed", envir = globalenv(), inherits = FALSE)) return(NULL)
    saved <- get(".Random.seed", envir = globalenv(), inherits = FALSE)
    cap <- max(1L, as.integer(floor(2e6 / n)))
    draw <- make_draw(n, units)
    out <- tryCatch({
      if (kind != "coefficient") {
        block <- make_block(kind, y, x, second)
        out <- numeric(reps)
        done <- 0L
        while (done < reps) {
          k <- min(cap, reps - done)
          out[done + seq_len(k)] <- block(draw(k))
          done <- done + k
        }
        out
      } else {
        run <- if (isTRUE(getOption("rcraft.pool.local"))) {
          function(fn, chunks) lapply(chunks, unserialize(serialize(fn, NULL)))
        } else {
          get(".rcraft_pool_map", envir = where)
        }
        if (!isTRUE(getOption("rcraft.pool")) && !isTRUE(getOption("rcraft.pool.local"))) stop("no helpers")
        spent <- system.time(for (j in 1:20) stat(draw(1L)[, 1L]))[["elapsed"]] / 20
        assign(".Random.seed", saved, envir = globalenv())
        if (!is.finite(spent) || (spent * reps < min_work && !isTRUE(getOption("rcraft.pool.local")))) stop("not worth sending")
        skip <- make_skip(n, units)
        size <- ceiling(reps / min(reps, 48L))
        sizes <- diff(c(seq.int(0L, reps - 1L, by = size), reps))
        chunks <- vector("list", length(sizes))
        for (i in seq_along(sizes)) {
          chunks[[i]] <- list(state = get(".Random.seed", envir = globalenv(), inherits = FALSE),
                              k = sizes[[i]])
          skip(sizes[[i]])
        }
        fn <- function(chunk) {
          assign(".Random.seed", chunk$state, envir = globalenv())
          out <- numeric(chunk$k)
          done <- 0L
          while (done < chunk$k) {
            k <- min(cap, chunk$k - done)
            P <- draw(k)
            out[done + seq_len(k)] <- vapply(seq_len(k), function(j) stat(P[, j]), 0)
            done <- done + k
          }
          out
        }
        environment(fn) <- list2env(list(draw = draw, stat = stat, cap = cap), parent = globalenv())
        parts <- run(fn, chunks)
        if (is.null(parts)) stop("the helpers did not answer")
        parts <- unlist(parts, use.names = FALSE)
        if (length(parts) != reps || !is.numeric(parts)) stop("the helpers' answers do not fit")
        parts
      }
    }, error = function(cond) NULL)
    if (is.null(out)) {
      assign(".Random.seed", saved, envir = globalenv())
      return(NULL)
    }
    # how many loops were answered here (the desktop test reads it)
    hits <- get0(".rcraft_permute_hits", envir = where, inherits = FALSE)
    assign(".rcraft_permute_hits", if (is.null(hits)) 1L else hits + 1L, envir = where)
    out
  }

  shim <- function(n, expr, simplify = "array") {
    e <- substitute(expr)
    env <- parent.frame()
    done <- tryCatch(attempt(n, e, env), error = function(cond) NULL)
    if (!is.null(done)) return(done)
    eval(substitute(base::replicate(N, E, S), list(N = n, E = e, S = simplify)), env)
  }
  assign("replicate", shim, envir = where)
})
