//! `putdocx` and `putpdf`, as Stata 19 does them (`plan/stata/putdocx.md`):
//! a document built in memory by `begin`, `paragraph`, `text`, `table`,
//! `pagebreak` and `describe`, written by `save`. The model lives in R
//! (`stata_pd`, one document per command), so the messages and the counts
//! `describe` leaves in r() are Stata's; the file is written from it.
//!
//! - Word: the package is written here (zip of the parts), not with officer:
//!   officer's template has no `Title` or `TableGrid` style, French style ids
//!   and A4 pages, and Stata's file has Letter pages and those styles.
//! - PDF: R's own `pdf()` device draws the text (Helvetica 11, A4 pages with 36 points of margin, as the file Stata 19 wrote here).
//! - `putdocx image` (P2C.17i, P2C.17i2): a PNG, JPEG, GIF, BMP, TIFF or EMF
//!   picture in the open paragraph,
//!   at Stata's size (StatCraft's P5.6g, probe 1350, `plan/stata/putdocx.md`):
//!   its pixels at 96 to the inch, cut down to the 6.5-inch text width;
//!   `width()`/`height()` in inches, `in`, `pt` or `cm`, the other side
//!   keeping the shape; `linebreak(#)`; `link` (Word reads the file).
//!   `save, append` adds the new pictures to the old package under names it
//!   does not use yet.
//! - `putpdf image` (P2C.17i2): a PNG or JPEG picture in the line, a pixel a
//!   point, cut down to 540 points; R's device cannot draw it, so its place is
//!   kept and the picture is added to the file afterwards (an update at the
//!   end of the PDF), in base R.
//! - Not translated (refused): `sectionbreak`, `pagenumber`,
//!   `textblock`, `textfile`, `append` of documents, `collect`, begin's options,
//!   fonts, cell formats and table options other than `nformat()`.

use super::*;

pub(super) const PUTDOC_HELPER: &str = r##"if (!exists("stata_pd")) stata_pd <- list()
stata_pd_doc <- function(k) {
  d <- stata_pd[[k]]
  if (is.null(d)) stop("document not opened (Stata: r(198))", call. = FALSE)
  d
}
stata_pd_put <- function(k, d) {
  stata_pd[[k]] <<- d
  invisible(NULL)
}
stata_pd_begin <- function(k) {
  if (!is.null(stata_pd[[k]])) stop("document already open in memory (Stata: r(110))", call. = FALSE)
  stata_pd_put(k, list(blocks = list(), cur = 0L, names = list(), npara = 0L))
}
stata_pd_clear <- function(k) {
  stata_pd[[k]] <<- NULL
  invisible(NULL)
}
stata_pd_add <- function(d, blk) {
  d$blocks[[length(d$blocks) + 1L]] <- blk
  d
}
stata_pd_paragraph <- function(k, style = "", halign = "") {
  d <- stata_pd_doc(k)
  d <- stata_pd_add(d, list(t = "p", style = style, jc = halign, runs = list()))
  d$cur <- length(d$blocks)
  d$npara <- d$npara + 1L
  stata_pd_put(k, d)
}
# a number as text: the default is %11.0g trimmed; nformat() is used as given (padded to its width)
stata_pd_num <- function(x, nformat = NULL, pad = TRUE, default = "%11.0g") {
  x <- x[1]
  if (is.na(x)) return(".")
  if (is.null(nformat)) stata_fmt(x, default, trim = TRUE) else stata_fmt(x, nformat, trim = !pad)
}
stata_pd_text <- function(k, x, bold = FALSE, italic = FALSE, underline = FALSE, linebreak = FALSE, nformat = NULL) {
  d <- stata_pd_doc(k)
  if (d$cur == 0L) stop("no active paragraph (Stata: r(198))", call. = FALSE)
  s <- if (is.character(x)) x[1] else stata_pd_num(x, nformat)
  if (is.na(s)) s <- ""
  b <- d$blocks[[d$cur]]
  b$runs[[length(b$runs) + 1L]] <- list(text = s, b = bold, i = italic, u = underline, br = linebreak)
  d$blocks[[d$cur]] <- b
  stata_pd_put(k, d)
}
stata_pd_pagebreak <- function(k) {
  d <- stata_pd_doc(k)
  d <- stata_pd_add(d, list(t = "pb"))
  d$cur <- 0L
  stata_pd_put(k, d)
}
# putdocx image (P2C.17i) and putpdf image (P2C.17i2): Stata's checks in its
# order, then the picture as a run of the open paragraph, its size in English
# Metric Units (Word) or points (PDF)
stata_pd_image <- function(k, file, width = NULL, height = NULL, linebreak = NULL, link = FALSE, bad = NULL) {
  if (is.null(stata_pd[[k]])) stop(if (k == "pdf") "document not opened" else "document not created", " (Stata: r(198))", call. = FALSE)
  d <- stata_pd[[k]]
  if (d$cur == 0L || !identical(d$blocks[[d$cur]]$t, "p")) stop("no active paragraph (Stata: r(198))", call. = FALSE)
  half_up <- function(x) floor(x + 0.5)
  # a positive number, in inches or with in, pt or cm after it; Stata gave
  # 5cm as 141.7 points, so centimetres go to points to 0.1 first
  size <- function(v, name) {
    if (is.null(v)) return(NULL)
    no <- function() stop(sprintf("option %s() specified incorrectly (Stata: r(198))", name), call. = FALSE)
    a <- tolower(trimws(v))
    at <- regexpr("[a-z]", a)
    num <- trimws(if (at > 0) substr(a, 1, at - 1) else a)
    unit <- if (at > 0) trimws(substring(a, at)) else ""
    x <- if (grepl("^[+-]?([0-9]+[.]?[0-9]*|[.][0-9]+)$", num)) as.numeric(num) else NA_real_
    if (is.na(x) || !is.finite(x) || x <= 0) no()
    emu <- if (unit %in% c("", "in")) x * 914400 else if (unit == "pt") x * 12700
      else if (unit == "cm") half_up(x * 72 / 2.54 * 10) / 10 * 12700 else no()
    # in a PDF, points: 5cm was 141.732 there, not rounded
    if (k == "pdf") return(if (unit %in% c("", "in")) x * 72 else if (unit == "pt") x else x * 72 / 2.54)
    half_up(emu)
  }
  cx <- size(width, "width")
  cy <- size(height, "height")
  breaks <- 0
  if (!is.null(linebreak)) {
    n <- trimws(linebreak)
    breaks <- if (!nzchar(n)) 1 else if (grepl("^[+]?[0-9]{1,6}$", n) && as.numeric(n) > 0) as.numeric(n)
      else stop("option linebreak() specified incorrectly (Stata: r(198))", call. = FALSE)
  }
  if (!is.null(bad)) stop(sprintf("option %s not allowed (Stata: r(198))", bad), call. = FALSE)
  if (!nzchar(file)) stop("invalid syntax (Stata: r(198))", call. = FALSE)
  path <- stata_pd_abs(file)
  if (!file.exists(path) || dir.exists(path)) stop(sprintf("file %s not found (Stata: r(601))", file), call. = FALSE)
  b <- readBin(path, "raw", file.info(path)$size)
  be <- function(at, n) {
    v <- as.integer(b[at + seq_len(n)])
    if (length(v) < n || anyNA(v)) NA_real_ else sum(v * 256^((n - 1):0))
  }
  pic <- NULL
  if (length(b) >= 24 && identical(b[1:8], as.raw(c(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a)))) {
    pic <- list(ext = "png", w = be(16, 4), h = be(20, 4))
  } else if (length(b) >= 2 && identical(b[1:2], as.raw(c(0xff, 0xd8)))) {
    # the frame header (SOF0-SOF15, not DHT, JPG or DAC) holds the size
    at <- 2
    while (at + 1 < length(b) && b[at + 1] == as.raw(0xff)) {
      marker <- as.integer(b[at + 2])
      len <- be(at + 2, 2)
      if (is.na(len)) break
      if (marker >= 0xc0 && marker <= 0xcf && !(marker %in% c(0xc4, 0xc8, 0xcc))) {
        pic <- list(ext = "jpeg", w = be(at + 7, 2), h = be(at + 5, 2))
        break
      }
      at <- at + 2 + len
    }
  }
  le <- function(at, n) {
    v <- as.integer(b[at + seq_len(n)])
    if (length(v) < n || anyNA(v)) NA_real_ else sum(v * 256^(0:(n - 1)))
  }
  signed <- function(v) if (is.na(v)) v else if (v >= 2^31) v - 2^32 else v
  starts <- function(s) length(b) >= length(s) && identical(b[seq_along(s)], s)
  # GIF, BMP, TIFF and EMF (P2C.17i2): Stata 19 read all four, and sized each
  # by its pixels as a PNG, whatever resolution the file names
  if (is.null(pic) && length(b) >= 10 && (starts(charToRaw("GIF87a")) || starts(charToRaw("GIF89a")))) {
    pic <- list(ext = "gif", w = le(6, 2), h = le(8, 2))
  } else if (is.null(pic) && length(b) >= 26 && starts(charToRaw("BM"))) {
    hs <- le(14, 4)
    pic <- if (identical(hs, 12)) list(ext = "bmp", w = le(18, 2), h = le(20, 2))
      else list(ext = "bmp", w = abs(signed(le(18, 4))), h = abs(signed(le(22, 4))))
  } else if (is.null(pic) && length(b) >= 8 && (starts(as.raw(c(0x49, 0x49, 0x2a, 0))) || starts(as.raw(c(0x4d, 0x4d, 0, 0x2a))))) {
    rd <- if (b[1] == as.raw(0x49)) le else be
    ifd <- rd(4, 4)
    n <- if (is.na(ifd)) NA_real_ else rd(ifd, 2)
    tw <- NA_real_; th <- NA_real_
    for (e in seq_len(if (is.na(n)) 0 else min(n, 4096))) {
      at <- ifd + 2 + (e - 1) * 12
      tag <- rd(at, 2)
      typ <- rd(at + 2, 2)
      val <- if (identical(typ, 3)) rd(at + 8, 2) else if (identical(typ, 4)) rd(at + 8, 4) else NA_real_
      if (identical(tag, 256)) tw <- val
      if (identical(tag, 257)) th <- val
    }
    pic <- list(ext = "tiff", w = tw, h = th)
  } else if (is.null(pic) && length(b) >= 88 && identical(le(0, 4), 1) && identical(b[41:44], charToRaw(" EMF"))) {
    # a metafile's frame is in hundredths of a millimeter; Stata gave it the
    # pixels of the reference device (its pixels over its millimeters)
    fw <- signed(le(32, 4)) - signed(le(24, 4))
    fh <- signed(le(36, 4)) - signed(le(28, 4))
    dpx <- le(72, 4); dpy <- le(76, 4); dmx <- le(80, 4); dmy <- le(84, 4)
    ok <- !anyNA(c(fw, fh, dpx, dpy, dmx, dmy)) && dmx > 0 && dmy > 0
    pic <- if (ok) list(ext = "emf", w = half_up(fw / 100 * dpx / dmx), h = half_up(fh / 100 * dpy / dmy)) else NULL
  }
  if (is.null(pic) || is.na(pic$w) || is.na(pic$h) || pic$w < 1 || pic$h < 1) {
    stop("failed to add image (Stata: r(198))", call. = FALSE)
  }
  w <- max(pic$w, 1)
  h <- max(pic$h, 1)
  if (k == "pdf") {
    # Stata 19's PDF takes PNG and JPEG only; a pixel is a point (whatever the
    # file's resolution), cut down to the 540-point text width; height()
    # alone keeps that width, width() alone keeps the shape
    if (!(pic$ext %in% c("png", "jpeg"))) stop("failed to add image (Stata: r(198))", call. = FALSE)
    if (pic$ext == "png" && length(b) >= 29 && b[29] != as.raw(0))
      stop("RCraft: putpdf image of an interlaced PNG is not translated yet", call. = FALSE)
    pw <- if (is.null(cx)) w else cx
    ph <- if (!is.null(cy)) cy else if (is.null(cx)) h else cx * h / w
    if (pw > 540) {
      if (is.null(cy)) ph <- ph * 540 / pw
      pw <- 540
    }
    blk <- d$blocks[[d$cur]]
    blk$runs[[length(blk$runs) + 1L]] <- list(text = "", img = list(bytes = b, ext = pic$ext, pw = pw, ph = ph, breaks = breaks))
    d$blocks[[d$cur]] <- blk
    return(stata_pd_put(k, d))
  }
  # with no size, its pixels at 96 to the inch, cut down to the 6.5-inch
  # text width; with one side, the other keeps the shape
  if (!is.null(cx) && is.null(cy)) cy <- (cx * h) %/% w
  if (is.null(cx) && !is.null(cy)) cx <- (cy * w) %/% h
  if (is.null(cx) && is.null(cy)) {
    cx <- w * 9525
    cy <- h * 9525
    if (cx > 5943600) {
      cx <- 5943600
      cy <- (5943600 * h) %/% w
    }
  }
  # link: Word reads the picture from the file, file:/ and its full path
  target <- if (isTRUE(link)) paste0("file:/", normalizePath(path, winslash = "/", mustWork = FALSE)) else NULL
  run <- list(text = "", img = list(bytes = if (is.null(target)) b else raw(0), ext = pic$ext, link = target,
                                    cx = cx, cy = cy, breaks = breaks))
  blk <- d$blocks[[d$cur]]
  blk$runs[[length(blk$runs) + 1L]] <- run
  d$blocks[[d$cur]] <- blk
  stata_pd_put(k, d)
}
stata_pd_cell <- function(text = "", span = 1L, jc = "") list(text = text, span = span, jc = jc)
stata_pd_new_table <- function(k, d, name, cells, etable = FALSE) {
  if (!is.null(d$names[[name]])) cat("(note: table ", name, " has been redefined)\n", sep = "")
  d <- stata_pd_add(d, list(t = "tbl", name = name, cells = cells, etable = etable))
  d$names[[name]] <- length(d$blocks)
  d <- stata_pd_add(d, list(t = "empty"))
  d$cur <- 0L
  stata_pd_put(k, d)
}
stata_pd_table_size <- function(k, name, nr, nc) {
  d <- stata_pd_doc(k)
  if (!is.na(nr) && !is.na(nc) && (nr < 1 || nc < 1) && k == "pdf") stop("RCraft: putpdf table with no rows or columns leaves Stata's own document unusable (r(3301) at the next command); not reproduced", call. = FALSE)
  if (is.na(nr) || is.na(nc) || nr < 1 || nc < 1) stop("failed to add table (Stata: r(198))", call. = FALSE)
  if (nr * nc > 1e6) stop("RCraft: a table of more than a million cells is not made here", call. = FALSE)
  cells <- lapply(seq_len(nr), function(i) lapply(seq_len(nc), function(j) stata_pd_cell()))
  stata_pd_new_table(k, d, name, cells)
}
stata_pd_set_cell <- function(k, name, i, j, x, nformat = NULL) {
  d <- stata_pd_doc(k)
  idx <- d$names[[name]]
  if (is.null(idx)) stop("table ", name, " does not exist (Stata: r(198))", call. = FALSE)
  tb <- d$blocks[[idx]]
  if (is.na(i) || i < 1 || i > length(tb$cells)) stop("invalid cell specification; row out of range (Stata: r(198))", call. = FALSE)
  if (is.na(j) || j < 1 || j > length(tb$cells[[i]])) stop("invalid cell specification; column out of range (Stata: r(198))", call. = FALSE)
  tb$cells[[i]][[j]]$text <- if (is.character(x)) x[1] else stata_pd_num(x, nformat)
  d$blocks[[idx]] <- tb
  stata_pd_put(k, d)
}
# the values of the variables as Stata shows them in the cells: each variable's display format
# (value labels used), a string as it is, a missing value as . (or .a ...)
stata_pd_table_data <- function(k, name, dat, varnames = FALSE, obsno = FALSE, defaults = character(0)) {
  d <- stata_pd_doc(k)
  obs <- dat$stata_obs_
  dat$stata_obs_ <- NULL
  miss <- function(z) { t <- tryCatch(haven::na_tag(z), error = function(e) NA_character_); if (is.na(t)) "." else paste0(".", t) }
  cols <- lapply(names(dat), function(v) {
    x <- dat[[v]]
    if (is.character(x)) return(ifelse(is.na(x), "", x))
    if (!is.numeric(x)) stop("RCraft: putdocx table of the variable ", v, " (not a number or a string) is not translated yet", call. = FALSE)
    u <- unclass(x); attributes(u) <- NULL
    f <- attr(x, "format.stata", exact = TRUE)
    if (is.null(f) && v %in% names(defaults)) f <- defaults[[v]]
    if (is.null(f)) {
      kk <- u[!is.na(u)]
      f <- if (all(kk == round(kk))) "%12.0g" else if (all(kk == stata_float(kk))) "%9.0g" else "%10.0g"
    }
    if (!grepl("^%-?0?[0-9]+(\\.[0-9]+)?[gfe]c?$", f)) stop("RCraft: putdocx table of a variable with the display format ", f, " is not translated yet", call. = FALSE)
    s <- vapply(u, function(z) if (is.na(z)) miss(z) else stata_fmt(z, f, trim = TRUE), "")
    vl <- attr(x, "labels", exact = TRUE)
    if (length(vl)) {
      m <- match(u, as.numeric(unclass(vl)))
      s[!is.na(m)] <- names(vl)[m[!is.na(m)]]
    }
    s
  })
  n <- length(obs)
  cells <- list()
  if (varnames) cells[[1]] <- c(if (obsno) list(stata_pd_cell("")), lapply(names(dat), function(v) stata_pd_cell(v)))
  for (i in seq_len(n)) {
    cells[[length(cells) + 1L]] <- c(if (obsno) list(stata_pd_cell(as.character(obs[i]))), lapply(cols, function(cl) stata_pd_cell(cl[i])))
  }
  if (!length(cells) || !length(cells[[1]])) stop("RCraft: putdocx table from data with no observations or variables is not translated yet", call. = FALSE)
  stata_pd_new_table(k, d, name, cells)
}
stata_pd_table_matrix <- function(k, name, M, rows = FALSE, cols = FALSE, nformat = NULL) {
  d <- stata_pd_doc(k)
  why <- attr(M, "stata_names")
  if (!is.null(why)) stop("RCraft: putdocx table of a matrix not laid out here as Stata keeps it: ", why, call. = FALSE)
  M <- as.matrix(M)
  rn <- if (is.null(rownames(M))) paste0("r", seq_len(nrow(M))) else rownames(M)
  cn <- if (is.null(colnames(M))) paste0("c", seq_len(ncol(M))) else colnames(M)
  num <- function(z) stata_pd_num(z, nformat, pad = FALSE, default = "%12.0g")
  cells <- list()
  if (cols) cells[[1]] <- c(if (rows) list(stata_pd_cell("")), lapply(cn, function(v) stata_pd_cell(v)))
  for (i in seq_len(nrow(M))) {
    cells[[length(cells) + 1L]] <- c(if (rows) list(stata_pd_cell(rn[i])), lapply(seq_len(ncol(M)), function(j) stata_pd_cell(num(unname(M[i, j])))))
  }
  if (!length(cells)) stop("failed to add table (Stata: r(198))", call. = FALSE)
  stata_pd_new_table(k, d, name, cells)
}
# the coefficient table of the last estimation command's output, as Stata keeps it for etable
stata_pd_table_etable <- function(k, name) {
  d <- stata_pd_doc(k)
  txt <- utils::capture.output(stata_regress_print(level = 0.95))
  h <- grep("\\| *Coefficient", txt)
  if (!length(h)) stop("information for the estimation table not found;\n    Please replay estimation results and try again (Stata: r(111))", call. = FALSE)
  h <- h[1]
  hl <- txt[h]
  dep <- trimws(sub("\\|.*$", "", hl))
  rh <- sub("^[^|]*\\|", "", hl)
  titles <- regmatches(rh, gregexpr("Coefficient|Std\\. err\\.|std\\. err\\.|P>\\|[tz]\\||\\[[0-9.]+% conf\\. interval\\]|\\b[tz]\\b", rh))[[1]]
  ci <- grep("conf\\. interval", titles)
  right <- function(x, span = 1L) stata_pd_cell(x, span, "right")
  head <- c(list(right(dep)), lapply(titles, function(t) right(t, if (length(ci) && t == titles[ci]) 2L else 1L)))
  cells <- list(head)
  i <- h + 2L
  while (i <= length(txt) && grepl("\\|", txt[i])) {
    nm <- trimws(sub("\\|.*$", "", txt[i]))
    val <- strsplit(trimws(sub("^[^|]*\\|", "", txt[i])), " +")[[1]]
    if (length(val) != length(titles) + length(ci)) stop("RCraft: putdocx table = etable of this coefficient table (base levels, equations) is not translated yet", call. = FALSE)
    cells[[length(cells) + 1L]] <- c(list(right(nm)), lapply(val, right))
    i <- i + 1L
  }
  stata_pd_new_table(k, d, name, cells, etable = TRUE)
}
stata_pd_describe <- function(k, name = NULL) {
  d <- stata_pd_doc(k)
  rule <- function() cat("\n  ", strrep("-", 20), "+", strrep("-", 23), "\n", sep = "")
  row <- function(l, v) cat("  ", formatC(l, width = -20), "|  ", v, "\n", sep = "")
  if (is.null(name)) {
    rule()
    row("No. of tables", sum(vapply(d$blocks, function(b) b$t == "tbl", NA)))
    row("No. of paragraphs", d$npara)
    cat("\n")
    return(invisible(NULL))
  }
  idx <- d$names[[name]]
  if (is.null(idx)) stop("table ", name, " does not exist (Stata: r(198))", call. = FALSE)
  tb <- d$blocks[[idx]]
  nr <- length(tb$cells)
  nc <- sum(vapply(tb$cells[[1]], function(z) z$span, 1L))
  rule()
  row("Table name", name)
  row("No. of rows", nr)
  row("No. of cols", nc)
  cat("\n")
  list(nrows = nr, ncols = nc)
}
stata_pd_esc <- function(s) {
  s <- gsub("&", "&amp;", s, fixed = TRUE)
  s <- gsub("<", "&lt;", s, fixed = TRUE)
  gsub(">", "&gt;", s, fixed = TRUE)
}
# a picture's run (P2C.17i): an inline drawing of its relationship, then
# its line breaks
stata_pd_img_xml <- function(i) {
  n <- i$id
  cx <- sprintf("%.0f", i$cx)
  cy <- sprintf("%.0f", i$cy)
  blip <- paste0("<a:blip r:", if (is.null(i$link)) "embed" else "link", "=\"", i$rid, "\"/>")
  paste0("<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"", cx, "\" cy=\"", cy,
         "\"/><wp:docPr id=\"", n, "\" name=\"Picture ", n, "\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"",
         n, "\" name=\"image", n, "\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill>", blip,
         "<a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"", cx, "\" cy=\"", cy,
         "\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing>",
         strrep("<w:br w:type=\"textWrapping\"/>", i$breaks), "</w:r>")
}
stata_pd_run_xml <- function(r) {
  if (!is.null(r$img)) return(stata_pd_img_xml(r$img))
  pr <- paste0(c(if (isTRUE(r$b)) "<w:b/>", if (isTRUE(r$i)) "<w:i/>", if (isTRUE(r$u)) "<w:u w:val=\"single\"/>"), collapse = "")
  paste0("<w:r>", if (nzchar(pr)) paste0("<w:rPr>", pr, "</w:rPr>"), "<w:t xml:space=\"preserve\">", stata_pd_esc(r$text), "</w:t>", if (isTRUE(r$br)) "<w:br/>", "</w:r>")
}
stata_pd_cell_xml <- function(cell, w, edges) {
  bd <- paste0(vapply(c("top", "left", "bottom", "right")[c("top", "left", "bottom", "right") %in% edges], function(e)
    paste0("<w:", e, " w:val=\"single\" w:color=\"000000\"/>"), ""), collapse = "")
  paste0("<w:tc><w:tcPr><w:tcW w:w=\"", w * cell$span, "\" w:type=\"dxa\"/>",
         if (cell$span > 1L) paste0("<w:gridSpan w:val=\"", cell$span, "\"/>"),
         if (nzchar(bd)) paste0("<w:tcBorders>", bd, "</w:tcBorders>"), "</w:tcPr>",
         "<w:p><w:pPr><w:spacing w:after=\"0\"/>", if (nzchar(cell$jc)) paste0("<w:jc w:val=\"", cell$jc, "\"/>"), "</w:pPr>",
         if (nzchar(cell$text)) paste0("<w:r><w:t xml:space=\"preserve\">", stata_pd_esc(cell$text), "</w:t></w:r>"), "</w:p></w:tc>")
}
stata_pd_xml <- function(b) {
  switch(b$t,
    p = paste0("<w:p>", if (nzchar(b$style) || nzchar(b$jc)) paste0("<w:pPr>", if (nzchar(b$style)) paste0("<w:pStyle w:val=\"", b$style, "\"/>"),
        if (nzchar(b$jc)) paste0("<w:jc w:val=\"", b$jc, "\"/>"), "</w:pPr>"), paste0(vapply(b$runs, stata_pd_run_xml, ""), collapse = ""), "</w:p>"),
    empty = "<w:p/>",
    pb = "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>",
    tbl = {
      nc <- sum(vapply(b$cells[[1]], function(z) z$span, 1L))
      w <- 9360L %/% nc
      nr <- length(b$cells)
      rows <- vapply(seq_len(nr), function(i) {
        col <- 0L
        paste0("<w:tr>", paste0(vapply(b$cells[[i]], function(cell) {
          col <<- col + cell$span
          edges <- if (b$etable) c(if (i <= 2L) "top", if (i == 1L || i == nr) "bottom", if (col == 1L) "right", if (col == 2L) "left") else character(0)
          stata_pd_cell_xml(cell, w, edges)
        }, ""), collapse = ""), "</w:tr>")
      }, "")
      paste0("<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/>",
             if (b$etable) "<w:tblBorders><w:top w:val=\"nil\"/><w:left w:val=\"nil\"/><w:bottom w:val=\"nil\"/><w:right w:val=\"nil\"/><w:insideH w:val=\"nil\"/><w:insideV w:val=\"nil\"/></w:tblBorders>",
             "</w:tblPr><w:tblGrid>", paste0(rep(paste0("<w:gridCol w:w=\"", w, "\"/>"), nc), collapse = ""), "</w:tblGrid>",
             paste0(rows, collapse = ""), "</w:tbl>")
    })
}
stata_pd_styles <- function() {
  ns <- "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\""
  head <- vapply(1:9, function(n) paste0("<w:style w:type=\"paragraph\" w:styleId=\"Heading", n, "\"><w:name w:val=\"heading ", n,
    "\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:pPr><w:keepNext/><w:spacing w:before=\"240\" w:after=\"60\"/><w:outlineLvl w:val=\"", n - 1,
    "\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"", max(22L, 36L - 4L * (n - 1L)), "\"/></w:rPr></w:style>"), "")
  paste0("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:styles ", ns, ">",
    "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\"/><w:sz w:val=\"22\"/></w:rPr></w:rPrDefault>",
    "<w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"259\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>",
    "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>",
    "<w:style w:type=\"character\" w:default=\"1\" w:styleId=\"DefaultParagraphFont\"><w:name w:val=\"Default Paragraph Font\"/></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"80\"/></w:pPr><w:rPr><w:sz w:val=\"56\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Subtitle\"><w:name w:val=\"Subtitle\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:rPr><w:color w:val=\"5A5A5A\"/><w:sz w:val=\"30\"/></w:rPr></w:style>",
    paste0(head, collapse = ""),
    "<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>",
    "<w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/><w:basedOn w:val=\"TableNormal\"/><w:tblPr><w:tblBorders>",
    paste0(vapply(c("top", "left", "bottom", "right", "insideH", "insideV"), function(e) paste0("<w:", e, " w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/>"), ""), collapse = ""),
    "</w:tblBorders></w:tblPr></w:style></w:styles>")
}
stata_pd_abs <- function(f) if (grepl("^([A-Za-z]:)?[/\\]|^~", f)) f else file.path(getwd(), f)
stata_pd_write_docx <- function(d, file, append) {
  file <- stata_pd_abs(file)
  ns <- "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\""
  # the pictures, numbered in order: each its own media part, or linked
  pics <- list()
  for (i in seq_along(d$blocks)) {
    if (!identical(d$blocks[[i]]$t, "p")) next
    for (j in seq_along(d$blocks[[i]]$runs)) {
      if (is.null(d$blocks[[i]]$runs[[j]]$img)) next
      pics[[length(pics) + 1L]] <- c(i = i, j = j)
    }
  }
  pic_ns <- c(r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
              wp = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
              a = "http://schemas.openxmlformats.org/drawingml/2006/main",
              pic = "http://schemas.openxmlformats.org/drawingml/2006/picture")
  types <- c(png = "image/png", jpeg = "image/jpeg", gif = "image/gif", bmp = "image/bmp", tiff = "image/tiff", emf = "image/x-emf")
  if (length(pics)) ns <- paste0(ns, paste0(" xmlns:", names(pic_ns), "=\"", pic_ns, "\"", collapse = ""))
  td <- tempfile("pd")
  dir.create(td)
  on.exit(unlink(td, recursive = TRUE), add = TRUE)
  put <- function(path, x) {
    p <- file.path(td, path)
    dir.create(dirname(p), showWarnings = FALSE, recursive = TRUE)
    writeBin(charToRaw(enc2utf8(x)), p)
  }
  rd <- function(path) {
    p <- file.path(td, path)
    x <- readChar(p, file.info(p)$size, useBytes = TRUE)
    Encoding(x) <- "UTF-8"
    x
  }
  if (append) utils::unzip(file, exdir = td)
  doc <- if (append && file.exists(file.path(td, "word", "document.xml"))) rd("word/document.xml") else ""
  rels_path <- "word/_rels/document.xml.rels"
  old_rels <- if (append && file.exists(file.path(td, rels_path))) rd(rels_path) else ""
  # each picture's relationship, media part and drawing id: new names that
  # the document being appended to does not use yet (P2C.17i2)
  ids <- suppressWarnings(as.numeric(regmatches(doc, gregexpr("(?<=<wp:docPr id=\")[0-9]+", doc, perl = TRUE))[[1]]))
  next_id <- if (length(ids) && any(!is.na(ids))) max(ids, na.rm = TRUE) else 0
  media_types <- character(0)
  pic_rels <- character(0)
  serial <- 0L
  for (n in seq_along(pics)) {
    at <- pics[[n]]
    i <- d$blocks[[at[["i"]]]]$runs[[at[["j"]]]]$img
    repeat {
      serial <- serial + 1L
      rid <- paste0("rIdImg", serial)
      part <- paste0("media/image", serial, ".", i$ext)
      if (!grepl(paste0("Id=\"", rid, "\""), old_rels, fixed = TRUE) && !file.exists(file.path(td, "word", part))) break
    }
    i$rid <- rid
    i$id <- next_id + n
    kind <- "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image"
    if (!is.null(i$link)) {
      pic_rels <- c(pic_rels, paste0("<Relationship Id=\"", rid, "\" Type=\"", kind, "\" Target=\"", stata_pd_esc(i$link), "\" TargetMode=\"External\"/>"))
    } else {
      pic_rels <- c(pic_rels, paste0("<Relationship Id=\"", rid, "\" Type=\"", kind, "\" Target=\"", part, "\"/>"))
      media_types <- union(media_types, i$ext)
      p <- file.path(td, "word", part)
      dir.create(dirname(p), showWarnings = FALSE, recursive = TRUE)
      writeBin(i$bytes, p)
    }
    d$blocks[[at[["i"]]]]$runs[[at[["j"]]]]$img <- i
  }
  type_xml <- function(e) paste0("<Default Extension=\"", e, "\" ContentType=\"", types[[e]], "\"/>")
  body <- paste0(vapply(d$blocks, stata_pd_xml, ""), collapse = "")
  if (append) {
    if (length(pics)) {
      # the root gets the picture namespaces it lacks; relationships and
      # content types are added to what is there
      root <- regmatches(doc, regexpr("<w:document[^>]*>", doc))
      if (length(root)) {
        add <- paste0(vapply(names(pic_ns), function(p) if (grepl(paste0("xmlns:", p, "="), root, fixed = TRUE)) "" else paste0(" xmlns:", p, "=\"", pic_ns[[p]], "\""), ""), collapse = "")
        doc <- sub("<w:document[^>]*>", paste0(sub(">$", "", root), add, ">"), doc)
      }
      if (!nzchar(old_rels)) old_rels <- "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>"
      at <- regexpr("</Relationships>", old_rels, fixed = TRUE)[[1]]
      if (at > 0) put(rels_path, paste0(substr(old_rels, 1, at - 1), paste(pic_rels, collapse = ""), substring(old_rels, at)))
      ct <- rd("[Content_Types].xml")
      miss <- media_types[!vapply(media_types, function(e) grepl(paste0("Extension=\"", e, "\""), ct, ignore.case = TRUE), TRUE)]
      at <- regexpr("<Default ", ct, fixed = TRUE)[[1]]
      if (length(miss) && at > 0) put("[Content_Types].xml", paste0(substr(ct, 1, at - 1), paste(vapply(miss, type_xml, ""), collapse = ""), substring(ct, at)))
    }
    hits <- gregexpr("<w:sectPr", doc, fixed = TRUE)[[1]]
    pos <- if (hits[1] > 0) max(hits) else regexpr("</w:body>", doc, fixed = TRUE)[[1]]
    put("word/document.xml", paste0(substr(doc, 1, pos - 1), "<w:p><w:pPr><w:pStyle w:val=\"Normal\"/></w:pPr></w:p>", body, substring(doc, pos)))
  } else {
    put("[Content_Types].xml", paste0("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
      "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>",
      paste(vapply(media_types, type_xml, ""), collapse = ""), "<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>",
      "<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>"))
    put("_rels/.rels", paste0("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
      "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>"))
    put("word/_rels/document.xml.rels", paste0("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
      "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>",
      paste(pic_rels, collapse = ""), "</Relationships>"))
    put("word/styles.xml", stata_pd_styles())
    put("word/document.xml", paste0("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document ", ns, "><w:body>", body,
      "<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"))
  }
  files <- list.files(td, recursive = TRUE, all.files = TRUE, include.dirs = FALSE)
  files <- c("[Content_Types].xml", setdiff(files, "[Content_Types].xml"))
  unlink(file)
  zip::zip(file, files, root = td, mode = "mirror")
}
stata_pd_save <- function(k, file, replace = FALSE, append = FALSE) {
  d <- stata_pd_doc(k)
  ext <- if (k == "docx") "docx" else "pdf"
  if (!nzchar(file)) stop("invalid file specification (Stata: r(198))", call. = FALSE)
  ex <- sub("^.*\\.([^./\\\\]+)$", "\\1", basename(file))
  has <- grepl("\\.[^./\\\\]+$", basename(file))
  if (!has) file <- paste0(file, ".", ext)
  else if (tolower(ex) != ext) stop(file, " is not a ", ext, " file (Stata: r(198))", call. = FALSE)
  if (file.exists(file) && !replace && !append) {
    if (k == "docx") stop("file ", file, " already exists\nyou must specify one of the replace , append, and append() options (Stata: r(198))", call. = FALSE)
    stop(file, " already exists\nyou must specify the replace option (Stata: r(198))", call. = FALSE)
  }
  if (append && !file.exists(file)) stop("file ", file, " not found (Stata: r(601))", call. = FALSE)
  if (k == "docx") stata_pd_write_docx(d, file, append && file.exists(file)) else stata_pd_write_pdf(d, file)
  stata_pd[[k]] <<- NULL
  cat("successfully ", if (append) "appended to" else "created", " \"", normalizePath(stata_pd_abs(file), winslash = "/", mustWork = FALSE), "\"\n", sep = "")
  invisible(NULL)
}
# a picture as PDF image objects numbered from n (P2C.17i2; a list of each
# one's number and bytes), in base R: a
# JPEG as it is (DCTDecode); a PNG's compressed rows as they are (FlateDecode
# with the PNG predictor), or, with an alpha channel, the rows unfiltered and
# split into the colors and a soft mask of the alpha, compressed again
stata_pd_pdf_image <- function(b, ext, n) {
  bad <- function() stop("failed to add image (Stata: r(198))", call. = FALSE)
  obj <- function(num, dict, data) c(charToRaw(paste0(num, " 0 obj\n<< /Type /XObject /Subtype /Image ", dict, " /Length ", length(data), " >>\nstream\n")),
                                     data, charToRaw("\nendstream\nendobj\n"))
  be <- function(at, k) {
    v <- as.integer(b[at + seq_len(k)])
    if (length(v) < k || anyNA(v)) bad()
    sum(v * 256^((k - 1):0))
  }
  if (ext == "jpeg") {
    at <- 2
    while (at + 4 <= length(b) && b[at + 1] == as.raw(0xff)) {
      marker <- as.integer(b[at + 2])
      if (marker >= 0xc0 && marker <= 0xcf && !(marker %in% c(0xc4, 0xc8, 0xcc))) {
        comps <- be(at + 9, 1)
        cs <- switch(as.character(comps), "1" = "/DeviceGray", "3" = "/DeviceRGB", "4" = "/DeviceCMYK /Decode [1 0 1 0 1 0 1 0]", bad())
        dict <- paste0("/Width ", be(at + 7, 2), " /Height ", be(at + 5, 2), " /ColorSpace ", cs, " /BitsPerComponent ", be(at + 4, 1), " /Filter /DCTDecode")
        return(list(list(n = n, raw = obj(n, dict, b))))
      }
      at <- at + 2 + be(at + 2, 2)
    }
    bad()
  }
  at <- 8; idat <- list(); plte <- raw(0); w <- NA; h <- NA; depth <- 8; ctype <- 2
  while (at + 8 <= length(b)) {
    len <- be(at, 4); type <- rawToChar(b[at + 4 + 1:4])
    data <- if (len > 0) b[at + 8 + seq_len(len)] else raw(0)
    if (type == "IHDR") { w <- be(at + 8, 4); h <- be(at + 12, 4); depth <- be(at + 16, 1); ctype <- be(at + 17, 1) }
    if (type == "PLTE") plte <- data
    if (type == "IDAT") idat[[length(idat) + 1L]] <- data
    if (type == "IEND") break
    at <- at + 12 + len
  }
  idat <- do.call(c, idat)
  if (is.na(w) || is.na(h) || !length(idat) || anyNA(idat)) bad()
  size <- paste0("/Width ", w, " /Height ", h, " /BitsPerComponent ", depth)
  if (ctype %in% c(0, 2, 3)) {
    colors <- if (ctype == 2) 3 else 1
    cs <- if (ctype == 3) paste0("[/Indexed /DeviceRGB ", length(plte) %/% 3 - 1, " <", paste(as.character(plte), collapse = ""), ">]")
      else if (ctype == 2) "/DeviceRGB" else "/DeviceGray"
    dict <- paste0(size, " /ColorSpace ", cs, " /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors ", colors, " /BitsPerComponent ", depth, " /Columns ", w, " >>")
    return(list(list(n = n, raw = obj(n, dict, idat))))
  }
  if (!(ctype %in% c(4, 6)) || !(depth %in% c(8, 16))) bad()
  ch <- if (ctype == 6) 4 else 2
  sb <- depth / 8; bpp <- ch * sb; rowbytes <- w * bpp
  px <- tryCatch(as.integer(memDecompress(idat, "gzip")), error = function(e) bad())
  if (length(px) < h * (rowbytes + 1)) bad()
  out <- integer(h * rowbytes); prev <- integer(rowbytes)
  for (r in seq_len(h)) {
    s0 <- (r - 1) * (rowbytes + 1)
    line <- px[s0 + 1 + seq_len(rowbytes)]
    v <- line
    f <- px[s0 + 1]
    if (f == 1) {
      for (k in seq_len(bpp)) { ix <- seq(k, rowbytes, by = bpp); v[ix] <- cumsum(line[ix]) %% 256 }
    } else if (f == 2) {
      v <- (line + prev) %% 256
    } else if (f == 3 || f == 4) {
      left <- integer(bpp); ul <- integer(bpp)
      for (q in seq_len(w)) {
        ix <- (q - 1) * bpp + seq_len(bpp)
        up <- prev[ix]
        pr <- if (f == 3) (left + up) %/% 2 else {
          pa <- abs(up - ul); pb <- abs(left - ul); pc <- abs(left + up - 2 * ul)
          ifelse(pa <= pb & pa <= pc, left, ifelse(pb <= pc, up, ul))
        }
        v[ix] <- (line[ix] + pr) %% 256
        left <- v[ix]; ul <- up
      }
    } else if (f != 0) bad()
    out[(r - 1) * rowbytes + seq_len(rowbytes)] <- v
    prev <- v
  }
  m <- matrix(out, nrow = bpp)
  keep <- seq_len((ch - 1) * sb)
  colours <- memCompress(as.raw(m[keep, , drop = FALSE]), "gzip")
  alpha <- memCompress(as.raw(m[-keep, , drop = FALSE]), "gzip")
  dict <- paste0(size, " /ColorSpace ", if (ch == 4) "/DeviceRGB" else "/DeviceGray", " /Filter /FlateDecode /SMask ", n + 1, " 0 R")
  list(list(n = n, raw = obj(n, dict, colours)), list(n = n + 1, raw = obj(n + 1, paste0(size, " /ColorSpace /DeviceGray /Filter /FlateDecode"), alpha)))
}
# the pictures put into the file R's pdf() device wrote, as an update at its
# end (the PDF way of changing a file): the images, a second content stream
# for each page that has some, the pages pointing to both, and the shared
# resources naming the images
stata_pd_pdf_pictures <- function(file, places) {
  if (!length(places)) return(invisible(NULL))
  b <- readBin(file, "raw", file.info(file)$size)
  txt <- iconv(rawToChar(replace(b, b == as.raw(0), as.raw(1))), "latin1", "ASCII", sub = "?")
  last <- function(pat) {
    m <- regmatches(txt, gregexpr(pat, txt, perl = TRUE))[[1]]
    if (length(m)) m[length(m)] else NA_character_
  }
  obj_body <- function(num) {
    m <- regmatches(txt, regexpr(paste0("(?s)(?<![0-9])", num, " 0 obj\\s*.*?endobj"), txt, perl = TRUE))
    if (!length(m)) stop("RCraft: putpdf image could not place its pictures in this file", call. = FALSE)
    sub("(?s)\\s*endobj$", "", sub("(?s)^[0-9]+ 0 obj\\s*", "", m, perl = TRUE), perl = TRUE)
  }
  size <- as.numeric(last("(?<=/Size )[0-9]+"))
  root <- last("(?<=/Root )[0-9]+ 0 R")
  info <- last("(?<=/Info )[0-9]+ 0 R")
  prev <- last("(?<=startxref)\\s*[0-9]+")
  kids <- last("(?<=/Kids \\[)[^\\]]*")
  if (anyNA(c(size, root, prev, kids))) stop("RCraft: putpdf image could not place its pictures in this file", call. = FALSE)
  pages <- regmatches(kids, gregexpr("[0-9]+(?= 0 R)", kids, perl = TRUE))[[1]]
  objs <- list(); n <- size; xnames <- character(0); streams <- list()
  for (p in places) {
    im <- stata_pd_pdf_image(p$img$bytes, p$img$ext, n)
    nm <- paste0("/RcIm", length(xnames) + 1L)
    xnames <- c(xnames, paste0(nm, " ", n, " 0 R"))
    objs <- c(objs, im)
    n <- n + length(im)
    k <- as.character(p$page)
    streams[[k]] <- c(streams[[k]], sprintf("q %.4f 0 0 %.4f %.4f %.4f cm %s Do Q", p$w, p$h, p$x, p$y, nm))
  }
  res <- NA_character_
  for (k in names(streams)) {
    page <- pages[as.integer(k)]
    if (is.na(page)) next
    data <- charToRaw(paste0(paste(streams[[k]], collapse = "\n"), "\n"))
    objs[[length(objs) + 1L]] <- list(n = n, raw = c(charToRaw(paste0(n, " 0 obj\n<< /Length ", length(data), " >>\nstream\n")), data, charToRaw("endstream\nendobj\n")))
    pd <- obj_body(page)
    res <- sub(".*/Resources ([0-9]+) 0 R.*", "\\1", pd)
    pd2 <- sub("/Contents ([0-9]+) 0 R", paste0("/Contents [\\1 0 R ", n, " 0 R]"), pd)
    if (identical(pd2, pd)) stop("RCraft: putpdf image could not place its pictures in this file", call. = FALSE)
    objs[[length(objs) + 1L]] <- list(n = as.numeric(page), raw = charToRaw(paste0(page, " 0 obj\n", pd2, "\nendobj\n")))
    n <- n + 1
  }
  if (is.na(res) || !grepl("^[0-9]+$", res)) stop("RCraft: putpdf image could not place its pictures in this file", call. = FALSE)
  rd <- obj_body(res)
  xo <- paste(xnames, collapse = " ")
  rd2 <- if (grepl("/XObject <<", rd, fixed = TRUE)) sub("/XObject <<", paste0("/XObject << ", xo), rd, fixed = TRUE)
    else sub(">>\\s*$", paste0("/XObject << ", xo, " >>\n>>"), rd)
  objs[[length(objs) + 1L]] <- list(n = as.numeric(res), raw = charToRaw(paste0(res, " 0 obj\n", rd2, "\nendobj\n")))
  if (length(b) && b[length(b)] != as.raw(10)) b <- c(b, as.raw(10))
  at <- length(b); xref <- "xref\n"; parts <- list(b)
  for (o in objs) {
    xref <- paste0(xref, sprintf("%.0f 1\n%010.0f 00000 n \n", o$n, at))
    parts[[length(parts) + 1L]] <- o$raw
    at <- at + length(o$raw)
  }
  trailer <- paste0(xref, "trailer\n<< /Size ", max(n, size), " /Root ", root, if (!is.na(info)) paste0(" /Info ", info), " /Prev ", trimws(prev),
                 " >>\nstartxref\n", sprintf("%.0f", at), "\n%%EOF\n")
  writeBin(c(do.call(c, parts), charToRaw(trailer)), file)
  invisible(NULL)
}
# the document drawn by R's pdf() device: A4 pages, 36 points of margin, Helvetica 11 (as the file Stata 19 made here)
stata_pd_write_pdf <- function(d, file) {
  file <- stata_pd_abs(file)
  W <- 595.276; H <- 841.89; M <- 36; TOP <- 85.89; CW <- W - 2 * M; LH <- 15.09; GAP <- 8; RH <- 18.716
  grDevices::pdf(file, width = W / 72, height = H / 72, paper = "special", family = "Helvetica", compress = FALSE, title = "")
  dev <- grDevices::dev.cur()
  open <- TRUE
  on.exit(if (open) grDevices::dev.off(dev), add = TRUE)
  y <- TOP
  # pictures (P2C.17i2): R's device cannot read them, so each one's page and
  # place is kept and the file gets them afterwards; a line holding one is as
  # tall as its tallest picture and 2 points, the pictures standing on its
  # base line, and fits and aligns in Stata's 540 points
  PW <- 540; pg <- 0L; places <- list()
  newpage <- function() {
    graphics::par(mar = c(0, 0, 0, 0), xaxs = "i", yaxs = "i")
    graphics::plot.new()
    graphics::plot.window(xlim = c(0, W), ylim = c(H, 0))
    y <<- TOP
    pg <<- pg + 1L
  }
  newpage()
  sw <- function(s, f) if (nzchar(s)) graphics::strwidth(s, units = "inches", cex = 11 / 12, font = f) * 72 else 0
  put <- function(x, yy, s, f) graphics::text(x, yy, s, adj = c(0, 0), cex = 11 / 12, font = f, xpd = NA)
  for (b in d$blocks) {
    if (b$t == "pb") { newpage(); next }
    if (b$t == "p") {
      toks <- list()
      for (ri in seq_along(b$runs)) {
        r <- b$runs[[ri]]
        f <- 1L + isTRUE(r$b) + 2L * isTRUE(r$i)
        if (!is.null(r$img)) {
          toks[[length(toks) + 1L]] <- list(t = "", pic = r$img, f = f, run = ri, u = FALSE, w = r$img$pw, wt = r$img$pw)
          for (n in seq_len(r$img$breaks)) toks[[length(toks) + 1L]] <- list(t = "\n", f = f, run = ri, u = FALSE, w = 0, wt = 0)
          next
        }
        for (t in regmatches(r$text, gregexpr("[^ ]+ *| +", r$text))[[1]]) toks[[length(toks) + 1L]] <- list(t = t, f = f, run = ri, u = isTRUE(r$u), w = sw(t, f), wt = sw(sub(" +$", "", t), f))
        if (isTRUE(r$br)) toks[[length(toks) + 1L]] <- list(t = "\n", f = f, run = ri, u = FALSE, w = 0, wt = 0)
      }
      lines <- list(); cur <- list(); cw <- 0
      for (t in toks) {
        if (t$t == "\n") { lines[[length(lines) + 1L]] <- cur; cur <- list(); cw <- 0; next }
        if (length(cur) && cw + t$wt > (if (is.null(t$pic)) CW else PW)) { lines[[length(lines) + 1L]] <- cur; cur <- list(); cw <- 0 }
        cur[[length(cur) + 1L]] <- t
        cw <- cw + t$w
      }
      if (length(cur) || !length(lines)) lines[[length(lines) + 1L]] <- cur
      for (ln in lines) {
        tall <- max(c(0, vapply(ln, function(t) if (is.null(t$pic)) 0 else t$pic$ph, 0)))
        hl <- if (tall > 0 && tall + 2 > LH) tall + 2 else LH
        if (y + hl > H - M) newpage()
        base <- if (tall > 0 && tall + 2 > LH) y + tall else y + 10.8
        tot <- sum(vapply(ln, function(t) t$w, 0)) - if (length(ln)) (ln[[length(ln)]]$w - ln[[length(ln)]]$wt) else 0
        lw <- if (tall > 0) PW else CW
        x <- M + switch(b$jc, center = (lw - tot) / 2, right = lw - tot, 0)
        i <- 1L
        while (i <= length(ln)) {
          j <- i
          while (j < length(ln) && ln[[j + 1L]]$run == ln[[i]]$run) j <- j + 1L
          s <- paste0(vapply(ln[i:j], function(t) t$t, ""), collapse = "")
          wd <- sum(vapply(ln[i:j], function(t) t$w, 0))
          if (!is.null(ln[[i]]$pic)) {
            for (t in ln[i:j]) if (!is.null(t$pic)) places[[length(places) + 1L]] <- list(page = pg, x = x, y = H - base, w = t$pic$pw, h = t$pic$ph, img = t$pic)
          } else {
            put(x, base, s, ln[[i]]$f)
            if (ln[[i]]$u) graphics::segments(x, base + 1.5, x + sw(sub(" +$", "", s), ln[[i]]$f), base + 1.5, lwd = 0.5)
          }
          x <- x + wd
          i <- j + 1L
        }
        y <- y + hl
      }
      y <- y + GAP
    } else if (b$t == "tbl") {
      nc <- sum(vapply(b$cells[[1]], function(z) z$span, 1L))
      cw <- CW / nc
      nr <- length(b$cells)
      for (i in seq_len(nr)) {
        if (y + RH > H - M) newpage()
        x <- M; col <- 0L
        for (cell in b$cells[[i]]) {
          w <- cw * cell$span
          col <- col + cell$span
          if (!b$etable) graphics::rect(x, y + RH, x + w, y, lwd = 0.75)
          else {
            if (i <= 2L) graphics::segments(x, y, x + w, y, lwd = 0.75)
            if (i == 1L || i == nr) graphics::segments(x, y + RH, x + w, y + RH, lwd = 0.75)
            if (col == 1L) graphics::segments(x + w, y, x + w, y + RH, lwd = 0.75)
          }
          if (nzchar(cell$text)) put(if (identical(cell$jc, "right")) x + w - 2 - sw(cell$text, 1L) else x + 2, y + 13.44, cell$text, 1L)
          x <- x + w
        }
        y <- y + RH
      }
      y <- y + GAP
    }
  }
  grDevices::dev.off(dev)
  open <- FALSE
  stata_pd_pdf_pictures(file, places)
  invisible(NULL)
}"##;

/// The text inside the first balanced parentheses of `s` (which must start
/// with one), and what follows the closing one. Quotes keep a `)` inside text.
fn paren(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    if !s.starts_with('(') {
        return None;
    }
    let mut depth = 0usize;
    let mut quoted = false;
    for (i, ch) in s.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return Some((s.get(1..i)?, s.get(i + 1..)?));
                }
            }
            _ => {}
        }
    }
    None
}

/// `%w.df` and its kin, as Stata's `nformat()` takes them.
fn nformat_ok(f: &str) -> bool {
    let Some(rest) = f.strip_prefix('%') else {
        return false;
    };
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let rest = rest.strip_prefix('0').unwrap_or(rest);
    let Some((w, d)) = rest.split_once('.') else {
        return false;
    };
    let d = d.strip_suffix('c').unwrap_or(d);
    let Some(d) = d
        .strip_suffix('f')
        .or_else(|| d.strip_suffix('g'))
        .or_else(|| d.strip_suffix('e'))
    else {
        return false;
    };
    !w.is_empty()
        && w.bytes().all(|b| b.is_ascii_digit())
        && !d.is_empty()
        && d.bytes().all(|b| b.is_ascii_digit())
}

impl Session {
    pub(super) fn putdoc(
        &mut self,
        c: &Command,
        opts: &Opts,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        let cmd = c.name.as_str();
        let docx = cmd == "putdocx";
        let k = if docx { "docx" } else { "pdf" };
        let stop = |out: &mut Out, msg: &str| {
            out.line(format!("stop({}, call. = FALSE)", r_text(msg)));
        };
        let main = c.parts.main.trim();
        let (sub, rest) = first_word(main);
        let rest = rest.trim();
        if c.parts.if_exp.is_some() && sub != "table"
            || c.parts.in_range.is_some() && sub != "table"
        {
            return Err(no(format!(
                "{cmd} {sub} with if or in is not translated yet"
            )));
        }
        self.helpers.insert("stata_putdoc");
        self.helpers.insert("stata_fmt");
        let refuse_opts = |known: &[(&str, usize)]| -> Result<(), Untranslated> {
            match opts.other(known) {
                Some(o) => Err(no(format!(
                    "{cmd} {sub} with the option {o} is not translated yet"
                ))),
                None => Ok(()),
            }
        };
        let quoted = |s: &str| r_text(k) + ", " + &r_text(s);
        match sub {
            "begin" | "clear" | "pagebreak" => {
                refuse_opts(&[])?;
                if !rest.is_empty() {
                    return Err(no(format!(
                        "{cmd} {sub} with more than its name is not translated yet"
                    )));
                }
                out.line(format!("stata_pd_{sub}({})", r_text(k)));
                Ok(())
            }
            "paragraph" => {
                refuse_opts(&[("style", 1), ("halign", 1)])?;
                if !rest.is_empty() {
                    return Err(no(format!(
                        "{cmd} paragraph with more than its name is not translated yet"
                    )));
                }
                let mut args = String::new();
                if let Some(s) = opts.arg("style", 1) {
                    let s = crate::dofile::macros::unquote(s.trim());
                    if !docx {
                        // putpdf has no style(): Stata 19 says so, with the option as typed
                        stop(
                            out,
                            &format!("option style({s}) not allowed (Stata: r(198))"),
                        );
                        return Ok(());
                    }
                    let ok = s == "Title"
                        || s == "Subtitle"
                        || s.strip_prefix("Heading")
                            .and_then(|n| n.parse::<u32>().ok())
                            .is_some_and(|n| {
                                (1..=9).contains(&n) && n.to_string() == s["Heading".len()..]
                            });
                    if !ok {
                        // Stata 19 refused Normal, title, heading1, Emphasis, Caption and Heading10
                        if [
                            "Normal",
                            "title",
                            "heading1",
                            "Emphasis",
                            "Caption",
                            "Heading10",
                        ]
                        .contains(&s.as_str())
                        {
                            stop(out, "option style() specified incorrectly (Stata: r(198))");
                            return Ok(());
                        }
                        return Err(no(format!("putdocx paragraph, style({s}): only Title, Subtitle and Heading1 to Heading9 are translated")));
                    }
                    args.push_str(&format!(", style = {}", r_text(&s)));
                }
                if let Some(h) = opts.arg("halign", 1) {
                    let h = crate::dofile::macros::unquote(h.trim());
                    if !["left", "center", "right"].contains(&h.as_str()) {
                        if h == "justified" || h == "both" {
                            return Err(no(format!(
                                "putdoc paragraph, halign({h}) is not translated yet"
                            )));
                        }
                        stop(out, "option halign() specified incorrectly (Stata: r(198))");
                        return Ok(());
                    }
                    args.push_str(&format!(", halign = {}", r_text(&h)));
                }
                out.line(format!("stata_pd_paragraph({}{args})", r_text(k)));
                Ok(())
            }
            "text" => {
                refuse_opts(&[
                    ("bold", 1),
                    ("italic", 1),
                    ("underline", 1),
                    ("linebreak", 2),
                    ("nformat", 2),
                ])?;
                let Some((inner, after)) = paren(rest) else {
                    return Err(no(format!(
                        "{cmd} text is translated for text (expression) only"
                    )));
                };
                if !after.trim().is_empty() {
                    return Err(no(format!(
                        "{cmd} text with more than one expression is not translated yet"
                    )));
                }
                let (code, _) = self.value(inner, out)?;
                let mut args = String::new();
                for (flag, name, min) in [
                    ("bold", "bold", 1),
                    ("italic", "italic", 1),
                    ("underline", "underline", 1),
                    ("linebreak", "linebreak", 2),
                ] {
                    if opts.has(name, min) {
                        args.push_str(&format!(", {flag} = TRUE"));
                    }
                }
                if let Some(f) = opts.arg("nformat", 2) {
                    let f = crate::dofile::macros::unquote(f.trim());
                    if !nformat_ok(&f) {
                        stop(
                            out,
                            "option nformat() specified incorrectly (Stata: r(198))",
                        );
                        return Ok(());
                    }
                    args.push_str(&format!(", nformat = {}", r_text(&f)));
                }
                out.line(format!("stata_pd_text({}, {code}{args})", r_text(k)));
                Ok(())
            }
            "describe" => {
                refuse_opts(&[])?;
                if rest.is_empty() {
                    out.line(format!("stata_pd_describe({})", r_text(k)));
                } else if is_name(rest) {
                    out.line(format!(
                        "stata_r <- stata_pd_describe({}, {})",
                        r_text(k),
                        r_text(rest)
                    ));
                    self.r_new = Some((returned::R_PUTDOC_DESCRIBE, format!("{cmd} describe")));
                } else {
                    return Err(no(format!(
                        "{cmd} describe with more than a table name is not translated yet"
                    )));
                }
                Ok(())
            }
            "save" => {
                refuse_opts(&[("replace", 1), ("append", 1)])?;
                if rest.is_empty() {
                    stop(out, "invalid file specification (Stata: r(198))");
                    return Ok(());
                }
                if !docx && opts.has("append", 1) {
                    stop(out, "option append not allowed (Stata: r(198))");
                    return Ok(());
                }
                if opts.raw("append", 1).is_some() {
                    return Err(no("putdocx save, append(docname) is not translated yet"));
                }
                let file = file_name(rest, "");
                out.package("zip");
                out.line(format!(
                    "stata_pd_save({}, replace = {}, append = {})",
                    quoted(&file),
                    super::stats::r_logical(opts.has("replace", 1)),
                    super::stats::r_logical(opts.has("append", 1))
                ));
                Ok(())
            }
            "table" => self.putdoc_table(c, opts, k, rest, out),
            "image" => {
                // the options go to R, which checks them in Stata's order
                // (after the document and its paragraph); putpdf has no
                // link, and names a refused option with its argument
                let mut args = String::new();
                let mut bad = None;
                for o in opts.0 {
                    if !docx
                        && bad.is_none()
                        && (o.is("link", 4)
                            || !(o.is("width", 5) || o.is("height", 6) || o.is("linebreak", 9)))
                    {
                        bad = Some(match &o.arg {
                            Some(a) => format!("{}({a})", o.name),
                            None => o.name.clone(),
                        });
                        continue;
                    }
                    if o.is("width", 5) || o.is("height", 6) {
                        let name = if o.is("width", 5) { "width" } else { "height" };
                        let v = o.arg.clone().unwrap_or_default();
                        args.push_str(&format!(", {name} = {}", r_text(&v)));
                    } else if o.is("linebreak", 9) {
                        let v = o.arg.clone().unwrap_or_default();
                        args.push_str(&format!(", linebreak = {}", r_text(&v)));
                    } else if o.is("link", 4) {
                        args.push_str(", link = TRUE");
                    } else if bad.is_none() {
                        bad = Some(o.name.clone());
                    }
                }
                if let Some(b) = bad {
                    args.push_str(&format!(", bad = {}", r_text(&b)));
                }
                let file = if rest.is_empty() {
                    String::new()
                } else {
                    file_name(rest, "")
                };
                out.line(format!("stata_pd_image({}{args})", quoted(&file)));
                Ok(())
            }
            "sectionbreak" | "pagenumber" | "textblock" | "textfile" | "append" | "collect" => {
                Err(no(format!("{cmd} {sub} is not translated yet")))
            }
            _ => Err(no(format!("{cmd} {sub} is not translated yet"))),
        }
    }

    fn putdoc_table(
        &mut self,
        c: &Command,
        opts: &Opts,
        k: &str,
        rest: &str,
        out: &mut Out,
    ) -> Result<(), Untranslated> {
        let cmd = c.name.as_str();
        let stop = |out: &mut Out, msg: &str| {
            out.line(format!("stop({}, call. = FALSE)", r_text(msg)));
        };
        // name = ... or name(i,j) = ...
        let Some((lhs, rhs)) = rest.split_once('=') else {
            if rest.is_empty() {
                stop(out, "table or cell specification required (Stata: r(198))");
                return Ok(());
            }
            return Err(no(format!(
                "{cmd} table is translated for name = ... and name(i,j) = ..."
            )));
        };
        let (lhs, rhs) = (lhs.trim(), rhs.trim());
        // a cell
        if let Some((name, cell)) = lhs.split_once('(') {
            let name = name.trim();
            let Some(cell) = cell.trim().strip_suffix(')') else {
                return Err(no(format!("{cmd} table {lhs}: a cell is name(row,column)")));
            };
            let ij: Vec<&str> = cell.split(',').map(str::trim).collect();
            let [i, j] = ij.as_slice() else {
                return Err(no(format!("{cmd} table {lhs}: a cell is name(row,column)")));
            };
            if !is_name(name) {
                return Err(no(format!("{cmd} table {lhs}: not a table name")));
            }
            let (i, _) = self.value(i, out)?;
            let (j, _) = self.value(j, out)?;
            if let Some(o) = opts.other(&[("nformat", 2)]) {
                return Err(no(format!(
                    "{cmd} table cell with the option {o} is not translated yet"
                )));
            }
            let Some((inner, after)) = paren(rhs) else {
                return Err(no(format!("{cmd} table cell = needs (expression)")));
            };
            if !after.trim().is_empty() {
                return Err(no(format!(
                    "{cmd} table cell with more than one expression is not translated yet"
                )));
            }
            let (code, _) = self.value(inner, out)?;
            let mut nf = String::new();
            if let Some(f) = opts.arg("nformat", 2) {
                let f = crate::dofile::macros::unquote(f.trim());
                if !nformat_ok(&f) {
                    stop(
                        out,
                        "option nformat() specified incorrectly (Stata: r(198))",
                    );
                    return Ok(());
                }
                nf = format!(", nformat = {}", r_text(&f));
            }
            out.line(format!(
                "stata_pd_set_cell({}, {}, {i}, {j}, {code}{nf})",
                r_text(k),
                r_text(name)
            ));
            return Ok(());
        }
        let name = lhs;
        if !is_name(name) {
            return Err(no(format!("{cmd} table {name}: not a table name")));
        }
        // name = (rows, columns)
        if rhs.starts_with('(') {
            if let Some(o) = opts.other(&[]) {
                return Err(no(format!(
                    "{cmd} table with the option {o} is not translated yet"
                )));
            }
            let Some((inner, after)) = paren(rhs) else {
                return Err(no(format!("{cmd} table size: a ( without its )")));
            };
            let sz: Vec<&str> = inner.split(',').map(str::trim).collect();
            let [r, cc] = sz.as_slice() else {
                return Err(no(format!("{cmd} table {name} = (rows, columns)")));
            };
            if !after.trim().is_empty() {
                return Err(no(format!(
                    "{cmd} table size with more than (rows, columns) is not translated yet"
                )));
            }
            let (r, _) = self.value(r, out)?;
            let (cc, _) = self.value(cc, out)?;
            out.line(format!(
                "stata_pd_table_size({}, {}, {r}, {cc})",
                r_text(k),
                r_text(name)
            ));
            return Ok(());
        }
        // name = etable
        if rhs == "etable" {
            if let Some(o) = opts.other(&[]) {
                return Err(no(format!(
                    "{cmd} table = etable with the option {o} is not translated yet"
                )));
            }
            if self.estimates.is_none() && self.estimates_lost.is_some() {
                return Err(no(format!(
                    "{cmd} table = etable: the model Stata holds here is not known"
                )));
            }
            let fit = self.estimates.as_ref().map(|e| e.fit);
            // Stata takes the table from r(), which the last printed estimation command
            // left: none after quietly, or once a command has replaced r()
            if self.est_shown == Some(false) || fit.is_none() {
                stop(
                    out,
                    "information for the estimation table not found;\n    Please replay estimation results and try again (Stata: r(111))",
                );
                return Ok(());
            }
            if self.est_shown.is_none() {
                return Err(no(format!(
                    "{cmd} table = etable: an earlier line may have replaced the r() the table is kept in"
                )));
            }
            if fit != Some(super::model::Fit::Regress) {
                return Err(no(format!(
                    "{cmd} table = etable is translated after regress only, so far"
                )));
            }
            if self.weighted_fit {
                return Err(no(format!(
                    "{cmd} table = etable after a fit with weights is not translated yet"
                )));
            }
            for h in [
                "stata_tables",
                "stata_fmt",
                "stata_coefs",
                "stata_ml_header",
            ] {
                self.helpers.insert(h);
            }
            out.line(format!(
                "stata_pd_table_etable({}, {})",
                r_text(k),
                r_text(name)
            ));
            return Ok(());
        }
        // name = matrix(M)
        if let Some(arg) = rhs.strip_prefix("matrix") {
            if let Some((inner, after)) = paren(arg) {
                if !after.trim().is_empty() {
                    return Err(no(format!(
                        "{cmd} table matrix() with more than one matrix is not translated yet"
                    )));
                }
                if let Some(o) = opts.other(&[("rownames", 4), ("colnames", 4), ("nformat", 2)]) {
                    return Err(no(format!(
                        "{cmd} table = matrix() with the option {o} is not translated yet"
                    )));
                }
                let mname = inner.trim();
                if is_name(mname)
                    && !self.user_mats.contains(mname)
                    && !self.lost_mats.contains_key(mname)
                {
                    // never made: Stata stops with the name and "not found" (r(111))
                    stop(out, &format!("{mname} not found (Stata: r(111))"));
                    return Ok(());
                }
                let (m, kind) = self.matrix_expr(mname, out)?;
                if !matches!(kind, super::mexpr::MKind::Matrix) {
                    return Err(no(format!(
                        "{cmd} table = matrix({inner}): a matrix is translated here"
                    )));
                }
                let mut args = String::new();
                if opts.has("rownames", 4) {
                    args.push_str(", rows = TRUE");
                }
                if opts.has("colnames", 4) {
                    args.push_str(", cols = TRUE");
                }
                if let Some(f) = opts.arg("nformat", 2) {
                    let f = crate::dofile::macros::unquote(f.trim());
                    if !nformat_ok(&f) {
                        stop(
                            out,
                            "option nformat() specified incorrectly (Stata: r(198))",
                        );
                        return Ok(());
                    }
                    args.push_str(&format!(", nformat = {}", r_text(&f)));
                }
                self.helpers.insert("stata_matrix");
                out.line(format!(
                    "stata_pd_table_matrix({}, {}, {m}{args})",
                    r_text(k),
                    r_text(name)
                ));
                return Ok(());
            }
        }
        // name = data(varlist) [if] [in] [, varnames obsno]
        if let Some(arg) = rhs.strip_prefix("data") {
            if let Some((inner, after)) = paren(arg) {
                if !after.trim().is_empty() {
                    return Err(no(format!(
                        "{cmd} table data() with more than a varlist is not translated yet"
                    )));
                }
                if let Some(o) = opts.other(&[("varnames", 4), ("obsno", 3)]) {
                    return Err(no(format!(
                        "{cmd} table = data() with the option {o} is not translated yet"
                    )));
                }
                let d = self.data()?;
                let vars = inner.trim();
                if vars.is_empty() {
                    return Err(no(format!("{cmd} table = data() needs a varlist")));
                }
                // a variable that is not there stops as Stata does (r(111))
                for v in vars.split_whitespace().filter(|v| is_name(v)) {
                    out.line(format!(
                        "if (!{} %in% names({d})) stop(\"variable {v} not found (Stata: r(111))\", call. = FALSE)",
                        r_text(v)
                    ));
                }
                let mut steps = vec![format!(
                    "dplyr::mutate({d}, stata_obs_ = dplyr::row_number())"
                )];
                if let Some(cond) = self.condition(c, out)? {
                    steps.push(format!("dplyr::filter({cond})"));
                }
                steps.push(format!("dplyr::select({}, stata_obs_)", select(vars)?));
                let defaults: Vec<String> = self
                    .storage
                    .iter()
                    .filter_map(|(v, t)| {
                        Some(format!("{} = {}", r_text(v), r_text(t.default_format()?)))
                    })
                    .collect();
                let mut args = String::new();
                if opts.has("varnames", 4) {
                    args.push_str(", varnames = TRUE");
                }
                if opts.has("obsno", 3) {
                    args.push_str(", obsno = TRUE");
                }
                if !defaults.is_empty() {
                    args.push_str(&format!(", defaults = c({})", defaults.join(", ")));
                }
                for h in ["stata_float", "stata_fmt"] {
                    self.helpers.insert(h);
                }
                out.package("dplyr");
                out.package("haven");
                out.line(format!(
                    "stata_pd_table_data({}, {}, {}{args})",
                    r_text(k),
                    r_text(name),
                    steps.join(" |> ")
                ));
                return Ok(());
            }
        }
        Err(no(format!(
            "{cmd} table {name} = {rhs}: only (rows, columns), data(), matrix() and etable are translated"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parentheses_and_formats_are_read_as_stata_does() {
        assert_eq!(paren(r#"("a)b") , bold"#), Some(("\"a)b\"", " , bold")));
        assert_eq!(paren("(1/(2+1))"), Some(("1/(2+1)", "")));
        assert!(paren("x(1)").is_none() && paren("(1").is_none());
        assert!(nformat_ok("%5.3f") && nformat_ok("%-9.2f") && nformat_ok("%9.0g"));
        assert!(!nformat_ok("bogus") && !nformat_ok("%5f") && !nformat_ok("%.3f"));
    }
}
