# RCraft browser edition: R helpers (P8.5, phase 5a), the user's R side.
#
# Typed at R's console after bootstrap.R in console mode (webR) and nowhere
# else; desktop R never sees it. R cannot call out of its own worker while it
# computes, so a job that splits cleanly is handed over like this:
#
#   1. R writes the job (a function and its chunks) to a file in its own file
#      system and prints a POOL frame, then waits for a line at the console
#      (readline()). webR serves its file system while R waits there.
#   2. RCraft (Rust, in the page) copies the job to the helper Rs, which are
#      other copies of webR, hands out the chunks, copies their answers back
#      and types `ok` (or `fail`, or `cancel` after Stop) at the console.
#   3. R reads the answers and goes on with the user's code.
#
# Only when the page set options(rcraft.pool = TRUE) (cross-origin isolated).
# Anything that goes wrong gives NULL and the caller runs the job in line, so
# a result is never wrong, only slower.
#
# boot::boot() is the one function that uses it: the replicates are the same
# ones desktop R draws for the same seed (the resampling rows are made here
# by boot itself, the helpers only run the statistic on them), so the answer
# is the same for any number of helpers and the same as desktop's.
local({
  where <- as.environment("rcraft:session")
  emit <- get(".rcraft_emit", envir = where)
  dir <- "/tmp/rcraft-pool"
  job_no <- 0L

  # fn(chunk) for each chunk, run by the helpers; the answers in chunk order,
  # or NULL when the helpers could not do it.
  pool_map <- function(fn, chunks) {
    if (!isTRUE(getOption("rcraft.pool")) || length(chunks) < 2L) return(NULL)
    # a frame written while a sink is on would be held until the run ends
    if (sink.number() > 0L || sink.number(type = "message") != 2L) return(NULL)
    job_no <<- job_no + 1L
    dir.create(dir, showWarnings = FALSE)
    job <- file.path(dir, sprintf("job-%d.rds", job_no))
    mine <- function() c(job, list.files(dir, sprintf("^out-%d-", job_no), full.names = TRUE))
    on.exit(unlink(mine()), add = TRUE)
    saved <- tryCatch({
      saveRDS(list(fn = fn, chunks = chunks), job, compress = FALSE)
      TRUE
    }, error = function(e) FALSE)
    if (!saved) return(NULL)
    emit("POOL", job_no, length(chunks))
    answer <- readline()
    if (identical(answer, "cancel")) {
      signalCondition(structure(class = c("interrupt", "condition"),
                                list(message = "", call = NULL)))
      return(NULL)
    }
    if (!identical(answer, "ok")) return(NULL)
    got <- list()
    for (f in list.files(dir, sprintf("^out-%d-", job_no), full.names = TRUE)) {
      part <- tryCatch(readRDS(f), error = function(e) NULL)
      if (is.null(part)) return(NULL)
      got <- c(got, part)
    }
    out <- got[as.character(seq_along(chunks))]
    if (any(vapply(out, is.null, TRUE))) return(NULL)
    unname(out)
  }
  assign(".rcraft_pool_map", pool_map, envir = where)

  # Work below this many seconds (a guess from one run of the statistic) is
  # not worth sending to helpers.
  min_work <- 1.5

  # boot::boot() with its replicates run by the helpers.
  pooled_boot <- function(orig) {
    force(orig)
    function(data, statistic, R, ...) {
      serial <- function() orig(data, statistic, R, ...)
      if (!isTRUE(getOption("rcraft.pool"))) return(serial())
      dots <- list(...)
      own_names <- names(formals(orig))
      nm <- names(dots)
      if (length(dots) > 0L && (is.null(nm) || any(!nzchar(nm)))) return(serial())
      own <- dots[nm %in% own_names]
      extra <- dots[!(nm %in% own_names)]
      plain <- function(name, value) is.null(own[[name]]) || isTRUE(unname(own[[name]])[1L] == value)
      if (!plain("sim", "ordinary") || !plain("stype", "i") || !plain("parallel", "no") ||
          !plain("simple", FALSE) || !plain("ncpus", 1L)) return(serial())
      if (any(c("weights", "ran.gen", "mle", "L", "m", "cl") %in% names(own))) return(serial())
      if (!is.numeric(R) || length(R) != 1L || R < 2L) return(serial())
      n <- NROW(data)
      # the index rows are R x n integers
      if (as.numeric(R) * n > 5e7) return(serial())
      stat <- function(i) do.call(statistic, c(list(data, i), extra))
      t0 <- NULL
      spent <- tryCatch(system.time(t0 <- stat(seq_len(n)))[["elapsed"]], error = function(e) NA_real_)
      if (!is.finite(spent) || spent * R < min_work) return(serial())
      if (!exists(".Random.seed", envir = globalenv(), inherits = FALSE)) runif(1)
      saved <- get(".Random.seed", envir = globalenv(), inherits = FALSE)
      call <- tryCatch(match.call(orig, sys.call()), error = function(e) NULL)
      boot_array <- get("boot.array", envir = environment(orig))
      done <- tryCatch({
        # boot itself makes the resampling rows from the seed; a statistic that
        # returns 0 gives them back at once (boot.array rebuilds them from the seed)
        dry <- do.call(orig, c(list(data, function(d, i, ...) 0, R), own))
        rows <- boot_array(dry, indices = TRUE)
        assign(".Random.seed", saved, envir = globalenv())
        fn <- function(ix) {
          one <- if (length(extra)) function(r) do.call(statistic, c(list(data, ix[r, ]), extra)) else function(r) statistic(data, ix[r, ])
          vals <- lapply(seq_len(nrow(ix)), one)
          matrix(unlist(vals, use.names = FALSE), nrow = nrow(ix), byrow = TRUE)
        }
        environment(fn) <- list2env(list(data = data, statistic = statistic, extra = extra),
                                    parent = globalenv())
        size <- ceiling(R / min(R, 48L))
        starts <- seq.int(1L, R, by = size)
        chunks <- lapply(starts, function(s) rows[s:min(R, s + size - 1L), , drop = FALSE])
        parts <- pool_map(fn, chunks)
        if (is.null(parts)) stop("the helpers did not answer")
        tstar <- do.call(rbind, parts)
        if (nrow(tstar) != R || ncol(tstar) != length(t0)) stop("the helpers' answers do not fit")
        # the real boot() once more, with the answers in place of the statistic:
        # it draws the same rows from the same seed, so everything else it
        # keeps (the seed, the arrays boot.ci reads) is what desktop R's holds
        k <- 0L
        out <- do.call(orig, c(list(data, function(d, i, ...) {
          k <<- k + 1L
          if (k == 1L) t0 else tstar[k - 1L, ]
        }, R), own))
        if (k != R + 1L) stop("boot() asked for another number of replicates")
        out$statistic <- statistic
        if (!is.null(call)) out$call <- call
        out
      }, error = function(e) NULL)
      if (is.null(done)) {
        assign(".Random.seed", saved, envir = globalenv())
        return(serial())
      }
      done
    }
  }
  patch_boot <- function(...) {
    try({
      ns <- asNamespace("boot")
      orig <- get("boot", envir = ns)
      if (isTRUE(attr(orig, "rcraft_pooled"))) return(invisible())
      shim <- pooled_boot(orig)
      attr(shim, "rcraft_pooled") <- TRUE
      unlockBinding("boot", ns)
      assign("boot", shim, envir = ns)
      lockBinding("boot", ns)
      if ("package:boot" %in% search()) {
        pkg <- as.environment("package:boot")
        unlockBinding("boot", pkg)
        assign("boot", shim, envir = pkg)
        lockBinding("boot", pkg)
      }
    }, silent = TRUE)
    invisible()
  }
  setHook(packageEvent("boot", "onLoad"), patch_boot)
  setHook(packageEvent("boot", "attach"), patch_boot)
  if ("boot" %in% loadedNamespaces()) patch_boot()
})
