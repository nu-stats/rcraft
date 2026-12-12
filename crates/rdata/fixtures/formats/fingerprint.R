# A plain-text fingerprint of a data frame: its size, names, each column's
# class and every value, and the variable and value labels haven keeps. The
# same text from desktop R and from the browser edition's R (webR) means both
# read a file alike (P8.5.3 step 2). Numbers are written with 15 significant
# digits and times in UTC, so the computer's clock and locale do not matter.
rcraft_fingerprint <- function(x) {
  x <- as.data.frame(x)
  out <- c(paste("size", nrow(x), "x", ncol(x)), paste("names", paste(names(x), collapse = " ")))
  for (n in names(x)) {
    v <- x[[n]]
    shown <- if (inherits(v, "POSIXt")) {
      format(v, tz = "UTC", usetz = TRUE)
    } else if (inherits(v, "Date")) {
      format(v)
    } else if (is.numeric(v)) {
      trimws(formatC(as.numeric(unclass(v)), digits = 15, format = "g"))
    } else {
      enc2utf8(as.character(v))
    }
    shown[is.na(v)] <- "NA"
    out <- c(out, paste0(n, " <", class(v)[1], "> ", paste(shown, collapse = " | ")))
    label <- attr(v, "label", exact = TRUE)
    if (!is.null(label)) out <- c(out, paste0(n, " label: ", label))
    labels <- attr(v, "labels", exact = TRUE)
    if (!is.null(labels)) {
      out <- c(out, paste0(n, " value labels: ", paste0(unname(labels), "=", names(labels), collapse = ", ")))
    }
  }
  paste(out, collapse = "\n")
}
