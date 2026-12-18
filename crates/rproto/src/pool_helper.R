# RCraft browser edition: R helpers (P8.5, phase 5a), the helper's side.
#
# Typed once at the console of each helper R (another copy of webR) when the
# pool starts. RCraft then types .rcraft_load(), .rcraft_do(k) and
# .rcraft_save() at it and reads the one line each answers (see pool.R). The
# lines start with the pool's token, which the user's code never sees.
local({
  job <- NULL
  out <- list()
  say <- function(...) {
    cat(.rcraft_pool_token, " ", paste(..., sep = " "), "\n", sep = "")
    flush(stdout())
  }
  options(warn = -1)
  load <- function(path) {
    job <<- readRDS(path)
    out <<- list()
    unlink(path)
    say("LOADED")
  }
  run <- function(k) {
    began <- proc.time()[["elapsed"]]
    r <- tryCatch(list(ok = job$fn(job$chunks[[k]])), error = function(e) list(err = conditionMessage(e)))
    if (is.null(r$err)) {
      out[[as.character(k)]] <<- r$ok
      say("DONE", k, sprintf("%.4f", proc.time()[["elapsed"]] - began))
    } else {
      say("FAIL", k, gsub("[\r\n]+", " ", r$err))
    }
  }
  save <- function(path) {
    saveRDS(out, path, compress = FALSE)
    say("SAVED")
  }
  assign(".rcraft_load", load, envir = globalenv())
  assign(".rcraft_do", run, envir = globalenv())
  assign(".rcraft_save", save, envir = globalenv())
})
