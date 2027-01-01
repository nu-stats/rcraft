# asdoc and asdocx (P2C.17, plan/asdocx-parity.md): the documents asdoc
# writes and the files they go to. Each writer is a port of StatCraft's
# (statcraft@17188c5, crates/report/src/write.rs, rich.rs and
# crates/dta/src/zip/mod.rs, our own code), so the two programs write the
# same bytes: Word and Excel files are zips of stored parts dated
# 1 January 2026, with no author, program name or time inside. Pictures
# (P2C.17i) are a port of statcraft@ea744a2 (P5.6g); R draws their pixels.
#
# A document: list(font, size, paper, landscape, blocks). A block is a
# paragraph list(type = "p", runs, size, font, style), a table
# list(type = "t", ...), a page break list(type = "pb") or a picture
# list(type = "img", png, width, height) (P2C.17i). A run is
# list(text, bold, italic, vert) with vert "base", "super" or "sub"; a run
# whose text is "\n" alone is a paragraph break.
if (!exists("stata_ad", inherits = FALSE)) {
  stata_ad <- new.env(parent = emptyenv())
  stata_ad$docs <- list()
  stata_ad$current <- NULL
}

# ---- text helpers, as Rust writes them

# Rust's char::is_whitespace and str::trim
stata_ad_ws <- c(9:13, 32, 0x85, 0xA0, 0x1680, 0x2000:0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000)
stata_ad_is_ws <- function(ch) {
  cp <- utf8ToInt(enc2utf8(ch))
  length(cp) == 1 && cp %in% stata_ad_ws
}
stata_ad_trim <- function(s) {
  cp <- utf8ToInt(enc2utf8(s))
  keep <- which(!(cp %in% stata_ad_ws))
  if (!length(keep)) return("")
  intToUtf8(cp[min(keep):max(keep)])
}
stata_ad_chars <- function(s) {
  s <- enc2utf8(s)
  if (!nzchar(s)) character(0) else strsplit(s, "", fixed = TRUE)[[1]]
}
stata_ad_nchar <- function(s) nchar(enc2utf8(s), type = "chars")
# f64::round: half away from zero
stata_ad_round <- function(x) sign(x) * floor(abs(x) + 0.5)
stata_ad_int <- function(x) sprintf("%.0f", x)
# a number as Rust's `{}` writes an f64: whole numbers without a point,
# others in the fewest digits that read back as the same number
stata_ad_num <- function(x) {
  if (!is.finite(x)) return(if (is.nan(x)) "NaN" else if (x > 0) "inf" else "-inf")
  if (x == trunc(x) && abs(x) < 1e15) return(sprintf("%.0f", x))
  for (d in 1:17) {
    s <- sprintf(paste0("%.", d, "g"), x)
    if (as.numeric(s) == x) break
  }
  if (grepl("e", s, fixed = TRUE)) s <- format(x, scientific = FALSE, digits = d)
  s
}
stata_ad_half_points <- function(size) stata_ad_round(size * 2)

# ---- runs: asdoc's RTF control words read (rich.rs)

stata_ad_run <- function(text, bold = FALSE, italic = FALSE, vert = "base") {
  list(text = text, bold = bold, italic = italic, vert = vert)
}

stata_ad_runs <- function(text) {
  ch <- stata_ad_chars(text)
  n <- length(ch)
  out <- list()
  bold <- FALSE
  italic <- FALSE
  vert <- "base"
  cur <- ""
  flush <- function() {
    if (nzchar(cur)) {
      out[[length(out) + 1L]] <<- stata_ad_run(cur, bold, italic, vert)
      cur <<- ""
    }
  }
  alpha <- function(k) k <= n && grepl("^[A-Za-z]$", ch[k])
  i <- 1L
  while (i <= n) {
    c <- ch[i]
    if (c == "\\" && alpha(i + 1L)) {
      start <- i + 1L
      j <- start
      while (alpha(j)) j <- j + 1L
      word <- paste(ch[start:(j - 1L)], collapse = "")
      num <- ""
      while (j <= n && grepl("^[0-9-]$", ch[j])) {
        num <- paste0(num, ch[j])
        j <- j + 1L
      }
      raise <- word %in% c("super", "sub")
      raised_digits <- raise && nzchar(num) && num != "0"
      if (!raised_digits && j <= n && ch[j] == " ") j <- j + 1L
      on <- num != "0"
      if (word == "b") {
        flush()
        bold <- on
      } else if (word == "i") {
        flush()
        italic <- on
      } else if (raise) {
        flush()
        vert <- if (!on) "base" else word
        if (raised_digits) cur <- paste0(cur, num)
      } else if (word == "nosupersub") {
        flush()
        vert <- "base"
      } else if (word %in% c("par", "line", "cr")) {
        flush()
        vert <- "base"
        out[[length(out) + 1L]] <- stata_ad_run("\n")
      } else if (word == "tab") {
        cur <- paste0(cur, "\t")
      }
      i <- j
      next
    }
    if (vert != "base" && stata_ad_is_ws(c)) {
      flush()
      vert <- "base"
    }
    cur <- paste0(cur, c)
    i <- i + 1L
  }
  flush()
  out
}

stata_ad_rich_cell <- function(text) grepl("\\super", text, fixed = TRUE) || grepl("\\sub", text, fixed = TRUE)
stata_ad_plain <- function(text) {
  if (stata_ad_rich_cell(text)) paste(vapply(stata_ad_runs(text), `[[`, "", "text"), collapse = "") else text
}

# ---- the document model (crates/report/src/lib.rs)

stata_ad_papers <- list(
  letter = c(12240, 15840), legal = c(12240, 20160), a3 = c(16838, 23811),
  a4 = c(11906, 16838), b4jis = c(14570, 20636)
)
stata_ad_new_doc <- function(asdocx) {
  list(font = "Garamond", size = if (asdocx) 12 else 10, paper = if (asdocx) "a4" else "letter",
       landscape = FALSE, blocks = list())
}
stata_ad_page_twips <- function(doc) {
  p <- stata_ad_papers[[doc$paper]]
  if (isTRUE(doc$landscape)) c(p[2], p[1]) else p
}
stata_ad_text_width <- function(doc) max(stata_ad_page_twips(doc)[1] - 2 * 1440, 0)

stata_ad_cell <- function(text, align = "center", span = 1L) list(text = text, align = align, span = span)
stata_ad_row <- function(cells, rule_below = FALSE) list(cells = cells, rule_below = rule_below)
stata_ad_table <- function(title = list(), header = 0L, rows = list(), notes = character(0)) {
  list(type = "t", title = title, header = header, rows = rows, notes = notes, size = NULL,
       heading_style = c(bold = FALSE, italic = FALSE), stub_style = c(bold = FALSE, italic = FALSE),
       kind = "", font = NULL, align = "center", layout = "text", title_bold = NULL,
       title_italic = NULL, title_size = NULL,
       borders = list(hlines = NULL, styles = character(0), end_style = NULL, end_width = NULL))
}
stata_ad_paragraph <- function(runs, size = NULL, font = NULL, style = NULL) {
  list(type = "p", runs = runs, size = size, font = font, style = style)
}

stata_ad_row_width <- function(row) sum(vapply(row$cells, function(c) c$span, 0))
stata_ad_columns <- function(t) {
  if (!length(t$rows)) return(0)
  max(vapply(t$rows, stata_ad_row_width, 0))
}
stata_ad_title_runs <- function(t) {
  lapply(t$title, function(r) {
    if (!is.null(t$title_bold)) r$bold <- t$title_bold
    if (!is.null(t$title_italic)) r$italic <- t$title_italic
    r
  })
}
stata_ad_line <- function(style = "single", size = 8) list(style = style, size = size)
stata_ad_plain_line <- function(l) l$style == "single" && l$size == 8
stata_ad_rule_above <- function(t, i) {
  h <- t$borders$hlines
  if (is.null(h)) return(if (i == 0) stata_ad_line() else NULL)
  k <- match(i + 1, h)
  if (is.na(k)) return(NULL)
  s <- if (k <= length(t$borders$styles)) t$borders$styles[k] else "single"
  stata_ad_line(s, 8)
}
stata_ad_rule_under <- function(t, i) {
  last <- max(length(t$rows) - 1, 0)
  b <- t$borders
  if (i == last) {
    return(stata_ad_line(if (is.null(b$end_style)) "single" else b$end_style,
                         if (is.null(b$end_width)) 8 else b$end_width))
  }
  marked <- i + 1 <= length(t$rows) && isTRUE(t$rows[[i + 1]]$rule_below)
  heading <- is.null(b$hlines) && t$header > 0 && i + 1 == t$header
  if (marked || heading) stata_ad_line() else NULL
}
stata_ad_is_apa <- function(t) identical(t$kind, "apatable")
stata_ad_apa_symbol <- function(text) stata_ad_trim(text) %in% c("n", "N", "M", "SD", "SE", "b", "\u03b2", "r", "p", "t", "F")
stata_ad_note_runs <- function(t, note) {
  if (!stata_ad_is_apa(t)) return(list(stata_ad_run(note, italic = TRUE)))
  if (startsWith(note, "Note.")) {
    list(stata_ad_run("Note.", italic = TRUE), stata_ad_run(substring(note, 6)))
  } else {
    list(stata_ad_run(note))
  }
}

# ---- shared pieces of the writers (write.rs)

# each row's cells with the column they start in (from 0)
stata_ad_placed <- function(t) {
  lapply(t$rows, function(r) {
    at <- 0
    lapply(r$cells, function(c) {
      start <- at
      at <<- at + c$span
      list(start = start, cell = c)
    })
  })
}
stata_ad_column_widths <- function(t) {
  w <- rep(4, stata_ad_columns(t))
  for (row in stata_ad_placed(t)) for (pc in row) {
    if (pc$cell$span == 1 && pc$start + 1 <= length(w)) {
      w[pc$start + 1] <- max(w[pc$start + 1], stata_ad_nchar(stata_ad_plain(pc$cell$text)))
    }
  }
  w
}
stata_ad_emphasis <- function(t, row, start, text) {
  if (row < t$header) {
    e <- t$heading_style
    e[["italic"]] <- e[["italic"]] || (stata_ad_is_apa(t) && stata_ad_apa_symbol(text))
    e
  } else if (start == 0) {
    t$stub_style
  } else {
    c(bold = FALSE, italic = FALSE)
  }
}
stata_ad_cell_runs <- function(text, e) {
  lapply(stata_ad_runs(text), function(r) {
    r$bold <- r$bold || e[["bold"]]
    r$italic <- r$italic || e[["italic"]]
    r
  })
}
stata_ad_styled <- function(p, text_size) {
  if (is.null(p$style)) return(list(runs = p$runs, size = if (is.null(p$size)) text_size else p$size))
  runs <- lapply(p$runs, function(r) {
    r$bold <- TRUE
    r
  })
  size <- if (!is.null(p$size)) p$size else {
    lv <- p$style
    if (lv == 0) text_size + 10 else if (lv == 1) text_size + 6 else if (lv == 2) text_size + 4 else if (lv == 3) text_size + 2 else text_size
  }
  list(runs = runs, size = size)
}
stata_ad_fonts <- function(doc) {
  out <- doc$font
  for (b in doc$blocks) {
    f <- if (b$type %in% c("p", "t")) b$font else NULL
    if (!is.null(f) && !(f %in% out)) out <- c(out, f)
  }
  out
}
# the width of each column in twips: from its text, equal across the page
# (fixed) or in proportion to its text across the page (auto)
stata_ad_grid <- function(doc, t, size) {
  text <- stata_ad_round((stata_ad_column_widths(t) + 2) * size * 11)
  page <- stata_ad_text_width(doc)
  if (t$layout %in% c("text", "autofit")) return(text)
  if (t$layout == "fixed") return(rep(floor(page / max(length(text), 1)), length(text)))
  total <- max(sum(text), 1)
  floor(text * page / total)
}

# ---- RTF

stata_ad_rtf_text <- function(s) {
  cps <- utf8ToInt(enc2utf8(s))
  if (!length(cps) || anyNA(cps)) return("")
  out <- character(length(cps))
  for (k in seq_along(cps)) {
    cp <- cps[k]
    out[k] <- if (cp == 92) "\\\\" else if (cp == 123) "\\{" else if (cp == 125) "\\}" else
      if (cp == 9) "\\tab " else if (cp == 10) "\\par " else if (cp < 128) intToUtf8(cp) else {
        units <- if (cp > 0xFFFF) {
          v <- cp - 0x10000
          c(0xD800 + v %/% 1024, 0xDC00 + v %% 1024)
        } else cp
        units <- ifelse(units >= 32768, units - 65536, units)
        paste0("\\u", units, "?", collapse = "")
      }
  }
  paste(out, collapse = "")
}
stata_ad_rtf_runs <- function(runs) {
  paste(vapply(runs, function(r) {
    if (r$text == "\n") return("\\par ")
    s <- stata_ad_rtf_text(r$text)
    if (r$italic) s <- paste0("{\\i ", s, "}")
    if (r$bold) s <- paste0("{\\b ", s, "}")
    if (r$vert == "super") s <- paste0("{\\super ", s, "}")
    if (r$vert == "sub") s <- paste0("{\\sub ", s, "}")
    s
  }, ""), collapse = "")
}
stata_ad_rtf_border <- function(line) {
  style <- switch(line$style,
    double = "\\brdrdb", dotted = "\\brdrdot", dashed = , dashSmallGap = "\\brdrdash",
    dotDash = "\\brdrdashd", dotDotDash = "\\brdrdashdd", thick = "\\brdrth",
    triple = "\\brdrtriple", wave = "\\brdrwavy", doubleWave = "\\brdrwavydb",
    threeDEmboss = "\\brdremboss", threeDEngrave = "\\brdrengrave", inset = "\\brdrinset",
    outset = "\\brdroutset", nil = , none = "\\brdrnone", "\\brdrs")
  paste0(style, "\\brdrw", max((line$size * 10) %/% 8, 1))
}
stata_ad_rtf_font <- function(fonts, font) {
  if (is.null(font)) return("")
  k <- match(font, fonts)
  if (is.na(k) || k == 1) "" else paste0("\\f", k - 1)
}
stata_ad_rtf <- function(doc) {
  pg <- stata_ad_page_twips(doc)
  fonts <- stata_ad_fonts(doc)
  tbl <- paste0("{\\f", seq_along(fonts) - 1, "\\fnil ", vapply(fonts, stata_ad_rtf_text, ""), ";}", collapse = "")
  out <- paste0("{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl", tbl, "}\n\\paperw", stata_ad_int(pg[1]),
                "\\paperh", stata_ad_int(pg[2]), if (isTRUE(doc$landscape)) "\\landscape" else "",
                "\\uc1\\pard\\f0\\fs", stata_ad_int(stata_ad_half_points(doc$size)), "\n")
  parts <- character(0)
  for (b in doc$blocks) {
    parts <- c(parts, if (b$type == "p") {
      st <- stata_ad_styled(b, doc$size)
      outline <- if (!is.null(b$style) && b$style > 0) paste0("\\outlinelevel", b$style - 1) else ""
      paste0("{\\pard\\sa120", outline, stata_ad_rtf_font(fonts, b$font), "\\fs",
             stata_ad_int(stata_ad_half_points(st$size)), " ", stata_ad_rtf_runs(st$runs), "\\par}\n")
    } else if (b$type == "t") stata_ad_rtf_table(doc, fonts, b) else if (b$type == "img") stata_ad_rtf_image(b) else "\\page\n")
  }
  paste0(out, paste(parts, collapse = ""), "}\n")
}
stata_ad_rtf_table <- function(doc, fonts, t) {
  size <- if (is.null(t$size)) doc$size else t$size
  fs <- stata_ad_half_points(size)
  f <- stata_ad_rtf_font(fonts, t$font)
  widths <- stata_ad_grid(doc, t, size)
  edges <- cumsum(widths)
  x <- if (length(edges)) edges[length(edges)] else 0
  q_table <- switch(t$align, left = "\\ql", right = "\\qr", "\\qc")
  row_align <- switch(t$align, left = "\\trql", right = "\\trqr", "\\trqc")
  autofit <- if (t$layout %in% c("autofit", "auto")) "\\trautofit1" else ""
  out <- character(0)
  if (length(t$title)) {
    tfs <- if (is.null(t$title_size)) fs else stata_ad_half_points(t$title_size)
    out <- c(out, paste0("{\\pard\\keepn", q_table, "\\sa60", f, "\\fs", stata_ad_int(tfs), " ",
                         stata_ad_rtf_runs(stata_ad_title_runs(t)), "\\par}\n"))
  }
  placed <- stata_ad_placed(t)
  for (i in seq_along(placed) - 1) {
    row <- placed[[i + 1]]
    top <- stata_ad_rule_above(t, i)
    bottom <- stata_ad_rule_under(t, i)
    s <- paste0("\\trowd\\trgaph60", row_align, "\\trkeep", autofit)
    for (pc in row) {
      if (!is.null(top)) s <- paste0(s, "\\clbrdrt", stata_ad_rtf_border(top))
      if (!is.null(bottom)) s <- paste0(s, "\\clbrdrb", stata_ad_rtf_border(bottom))
      end <- max(pc$start + pc$cell$span - 1, 0)
      s <- paste0(s, "\\cellx", stata_ad_int(if (end + 1 <= length(edges)) edges[end + 1] else x))
    }
    s <- paste0(s, "\n")
    for (pc in row) {
      cl <- pc$cell
      e <- stata_ad_emphasis(t, i, pc$start, cl$text)
      q <- switch(cl$align, left = "\\ql", right = "\\qr", "\\qc")
      text <- stata_ad_rtf_text(cl$text)
      if (e[["italic"]]) text <- paste0("{\\i ", text, "}")
      if (e[["bold"]]) text <- paste0("{\\b ", text, "}")
      if (stata_ad_rich_cell(cl$text)) text <- stata_ad_rtf_runs(stata_ad_cell_runs(cl$text, e))
      s <- paste0(s, "\\pard\\intbl", q, f, "\\fs", stata_ad_int(fs), " ", text, "\\cell\n")
    }
    out <- c(out, s, "\\row\n")
  }
  for (note in t$notes) {
    out <- c(out, paste0("{\\pard", q_table, f, "\\fs", stata_ad_int(max(max(fs - 2, 0), 12)), " ",
                         stata_ad_rtf_runs(stata_ad_note_runs(t, note)), "\\par}\n"))
  }
  paste0(paste(out, collapse = ""), "{\\pard\\sa120\\fs", stata_ad_int(fs), " \\par}\n")
}

# ---- XML

stata_ad_xml <- function(s) {
  s <- enc2utf8(s)
  s <- gsub("&", "&amp;", s, fixed = TRUE)
  s <- gsub("<", "&lt;", s, fixed = TRUE)
  s <- gsub(">", "&gt;", s, fixed = TRUE)
  s <- gsub("\"", "&quot;", s, fixed = TRUE)
  gsub("[\\x{0000}-\\x{0008}\\x{000B}-\\x{001F}]", "", s, perl = TRUE)
}

# ---- zip: stored entries, dated 1 January 2026 (dta/src/zip/mod.rs)

stata_ad_crc_table <- local({
  lo <- integer(256)
  hi <- integer(256)
  for (i in 0:255) {
    c_lo <- i
    c_hi <- 0L
    for (k in 1:8) {
      odd <- bitwAnd(c_lo, 1L) == 1L
      # shift the 32 bits right by one
      c_lo <- bitwOr(bitwShiftR(c_lo, 1L), bitwShiftL(bitwAnd(c_hi, 1L), 15L))
      c_hi <- bitwShiftR(c_hi, 1L)
      if (odd) {
        c_lo <- bitwXor(c_lo, 0x8320L)
        c_hi <- bitwXor(c_hi, 0xEDB8L)
      }
    }
    lo[i + 1] <- c_lo
    hi[i + 1] <- c_hi
  }
  list(lo = lo, hi = hi)
})
stata_ad_crc32 <- function(bytes) {
  lo <- 0xFFFFL
  hi <- 0xFFFFL
  tl <- stata_ad_crc_table$lo
  th <- stata_ad_crc_table$hi
  for (b in as.integer(bytes)) {
    k <- bitwXor(bitwAnd(lo, 0xFFL), b) + 1L
    n_lo <- bitwOr(bitwShiftR(lo, 8L), bitwShiftL(bitwAnd(hi, 0xFFL), 8L))
    n_hi <- bitwShiftR(hi, 8L)
    lo <- bitwXor(n_lo, tl[k])
    hi <- bitwXor(n_hi, th[k])
  }
  c(bitwXor(lo, 0xFFFFL), bitwXor(hi, 0xFFFFL))
}
stata_ad_u16 <- function(x) as.raw(c(x %% 256, (x %/% 256) %% 256))
stata_ad_u32 <- function(x) as.raw(c(x %% 256, (x %/% 256) %% 256, (x %/% 65536) %% 256, (x %/% 16777216) %% 256))
stata_ad_zip <- function(files) {
  out <- list()
  central <- list()
  at <- 0
  date <- (2026 - 1980) * 512 + 1 * 32 + 1
  for (f in files) {
    name <- charToRaw(enc2utf8(f$name))
    data <- f$data
    crc <- stata_ad_crc32(data)
    crc_raw <- c(stata_ad_u16(crc[1]), stata_ad_u16(crc[2]))
    size <- stata_ad_u32(length(data))
    common <- c(stata_ad_u16(20), stata_ad_u16(0x0800), stata_ad_u16(0), stata_ad_u16(0),
                stata_ad_u16(date), crc_raw, size, size, stata_ad_u16(length(name)), stata_ad_u16(0))
    local_h <- c(stata_ad_u32(0x04034b50), common, name)
    central[[length(central) + 1L]] <- c(stata_ad_u32(0x02014b50), stata_ad_u16(20), common,
      stata_ad_u16(0), stata_ad_u16(0), stata_ad_u16(0), stata_ad_u32(0), stata_ad_u32(at), name)
    out[[length(out) + 1L]] <- c(local_h, data)
    at <- at + length(local_h) + length(data)
  }
  cen <- do.call(c, central)
  n <- length(files)
  c(do.call(c, out), cen, stata_ad_u32(0x06054b50), as.raw(c(0, 0, 0, 0)), stata_ad_u16(n),
    stata_ad_u16(n), stata_ad_u32(length(cen)), stata_ad_u32(at), stata_ad_u16(0))
}
stata_ad_bytes <- function(s) charToRaw(enc2utf8(s))
stata_ad_part <- function(name, s) list(name = name, data = if (is.raw(s)) s else stata_ad_bytes(s))

# ---- pictures (P2C.17i, StatCraft's P5.6g): a graph drawn by R as a PNG
# at twice the size it is shown at, so it prints sharply. Its size and
# place in the file are StatCraft's; its pixels are R's.

# what a file says where a graph would be when R could not draw a PNG
stata_ad_no_png <- "(graph not in this file: R could not draw it as a PNG picture here)"
# the namespaces a Word picture needs, on the document's root
stata_ad_drawing_ns <- " xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\""
# `width()` or `height()`: a whole number of pixels from 8 to 16000
stata_ad_side <- function(v, key) {
  if (is.null(v)) return(NULL)
  s <- stata_ad_trim(v)
  n <- if (grepl("^\\+?[0-9]{1,6}$", s)) as.numeric(s) else NA_real_
  if (is.na(n) || n < 8 || n > 16000) {
    stop(sprintf("%s() must be an integer between 8 and 16000 (Stata: r(198))", key), call. = FALSE)
  }
  n
}
# the size a graph is shown at, in pixels of 1/96 inch: as given, the
# other side at the graph's aspect (StatCraft's graphs are 5400 by 3240);
# neither, 6 inches wide
stata_ad_pic_size <- function(width, height, aspect = 3240 / 5400) {
  r <- function(v) min(max(stata_ad_round(v), 1), 16000)
  if (!is.null(width) && !is.null(height)) c(width, height)
  else if (!is.null(width)) c(width, r(width * aspect))
  else if (!is.null(height)) c(r(height / aspect), height)
  else c(576, r(576 * aspect))
}
# the current graph (stata_graph) drawn by R's png() device at w by h
# pixels; the device that was current stays current; no bytes when R
# could not draw it
stata_ad_png <- function(w, h) {
  if (!exists("stata_graph", envir = globalenv())) stop("no graphs in memory (Stata: r(111))", call. = FALSE)
  g <- get("stata_graph", envir = globalenv())
  f <- tempfile(fileext = ".png")
  on.exit(unlink(f), add = TRUE)
  old <- grDevices::dev.cur()
  drawn <- tryCatch({
    grDevices::png(f, width = w, height = h, units = "px", res = 192)
    if (inherits(g, "ggplot")) print(g) else {
      grid::grid.newpage()
      grid::grid.draw(g)
    }
    TRUE
  }, error = function(e) FALSE, finally = {
    if (grDevices::dev.cur() != old) grDevices::dev.off()
    if (old > 1 && old %in% grDevices::dev.list()) grDevices::dev.set(old)
  })
  if (!isTRUE(drawn) || !file.exists(f)) return(raw(0))
  readBin(f, "raw", file.info(f)$size)
}
# a graph as a block of the document: shown at `width` by `height`
stata_ad_picture <- function(width = NULL, height = NULL) {
  size <- stata_ad_pic_size(stata_ad_side(width, "width"), stata_ad_side(height, "height"))
  side <- function(v) min(max(v * 2, 8), 16000)
  list(type = "img", png = stata_ad_png(side(size[1]), side(size[2])), width = size[1], height = size[2])
}
# the PNGs a LaTeX file takes from beside it, in order
stata_ad_pictures <- function(doc) {
  out <- list()
  for (b in doc$blocks) if (identical(b$type, "img") && length(b$png)) out[[length(out) + 1L]] <- b$png
  out
}
# `bytes` in base64 (RFC 4648, with padding)
stata_ad_base64 <- function(bytes) {
  n <- length(bytes)
  if (!n) return("")
  abc <- strsplit("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/", "")[[1]]
  pad <- (3 - n %% 3) %% 3
  m <- matrix(c(as.integer(bytes), integer(pad)), nrow = 3)
  v <- m[1, ] * 65536 + m[2, ] * 256 + m[3, ]
  out <- abc[rbind(v %/% 262144, (v %/% 4096) %% 64, (v %/% 64) %% 64, v %% 64) + 1]
  if (pad) out[(length(out) - pad + 1):length(out)] <- "="
  paste(out, collapse = "")
}
# English Metric Units for `px` pixels of 1/96 inch
stata_ad_emu <- function(px) sprintf("%.0f", px * 9525)
# a picture as its own centred paragraph: an inline drawing of
# word/media/image`n`.png at the shown size
stata_ad_docx_image <- function(b, n) {
  cx <- stata_ad_emu(b$width)
  cy <- stata_ad_emu(b$height)
  paste0("<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"",
         cx, "\" cy=\"", cy, "\"/><wp:docPr id=\"", n, "\" name=\"Graph ", n, "\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"",
         n, "\" name=\"image", n, ".png\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rIdImg", n,
         "\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"",
         cx, "\" cy=\"", cy, "\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>")
}
# a picture in RTF: the PNG's bytes in hex, 64 to a line, shown at the
# shown size (\picwgoal and \pichgoal in twips, 15 to a pixel)
stata_ad_rtf_image <- function(b) {
  if (!length(b$png)) return(paste0("{\\pard\\sa120 ", stata_ad_no_png, "\\par}\n"))
  hex <- sprintf("%02x", as.integer(b$png))
  lines <- vapply(split(hex, (seq_along(hex) - 1L) %/% 64L), paste, "", collapse = "")
  # the PNG's own pixel size, from its header
  at <- function(k) {
    v <- as.integer(b$png[k + 1:4])
    if (length(v) < 4 || anyNA(v)) 0 else sum(v * 256^(3:0))
  }
  paste0("{\\pard\\qc\\sa120{\\pict\\pngblip\\picw", stata_ad_int(at(16)), "\\pich", stata_ad_int(at(20)),
         "\\picwgoal", stata_ad_int(b$width * 15), "\\pichgoal", stata_ad_int(b$height * 15), "\n",
         paste(lines, collapse = "\n"), "}\\par}\n")
}
# a picture in HTML: the PNG inline as base64
stata_ad_html_image <- function(b) {
  if (!length(b$png)) return(paste0("<p>", stata_ad_no_png, "</p>\n"))
  paste0("<p style=\"text-align:center\"><img alt=\"graph\" width=\"", stata_ad_int(b$width), "\" height=\"",
         stata_ad_int(b$height), "\" src=\"data:image/png;base64,", stata_ad_base64(b$png), "\"></p>\n")
}
# `px` pixels of 1/96 inch in big points (0.75 each), without trailing
# zeros: 576 is "432", 401 is "300.75"
stata_ad_big_points <- function(px) sub("\\.$", "", sub("0+$", "", sprintf("%.2f", px * 0.75)))

# ---- Word

stata_ad_xml_head <- "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"
stata_ad_w_run <- function(font, text, bold, italic, vert, size) {
  font <- stata_ad_xml(font)
  props <- paste0("<w:rFonts w:ascii=\"", font, "\" w:hAnsi=\"", font, "\" w:cs=\"", font, "\"/>")
  if (bold) props <- paste0(props, "<w:b/>")
  if (italic) props <- paste0(props, "<w:i/>")
  hp <- stata_ad_int(stata_ad_half_points(size))
  props <- paste0(props, "<w:sz w:val=\"", hp, "\"/><w:szCs w:val=\"", hp, "\"/>")
  if (vert == "super") props <- paste0(props, "<w:vertAlign w:val=\"superscript\"/>")
  if (vert == "sub") props <- paste0(props, "<w:vertAlign w:val=\"subscript\"/>")
  paste0("<w:r><w:rPr>", props, "</w:rPr><w:t xml:space=\"preserve\">", stata_ad_xml(text), "</w:t></w:r>")
}
stata_ad_w_para <- function(font, runs, size, jc, after, style = NULL) {
  if (is.null(style)) {
    p_style <- ""
    outline <- ""
  } else {
    p_style <- paste0("<w:pStyle w:val=\"", if (style == 0) "Title" else paste0("Heading", style), "\"/>")
    outline <- if (style == 0) "" else paste0("<w:outlineLvl w:val=\"", style - 1, "\"/>")
  }
  p_pr <- paste0("<w:pPr>", p_style, "<w:spacing w:after=\"", after,
                 "\" w:line=\"240\" w:lineRule=\"auto\"/><w:jc w:val=\"", jc, "\"/>", outline, "</w:pPr>")
  body <- vapply(runs, function(r) {
    if (r$text == "\n") paste0("</w:p><w:p>", p_pr) else stata_ad_w_run(font, r$text, r$bold, r$italic, r$vert, size)
  }, "")
  paste0("<w:p>", p_pr, paste(body, collapse = ""), "</w:p>")
}
stata_ad_docx <- function(doc) {
  images <- list()
  body <- vapply(doc$blocks, function(b) {
    if (b$type == "p") {
      st <- stata_ad_styled(b, doc$size)
      stata_ad_w_para(if (is.null(b$font)) doc$font else b$font, st$runs, st$size, "left", 120, b$style)
    } else if (b$type == "t") stata_ad_docx_table(doc, b) else if (b$type == "img") {
      if (!length(b$png)) return(stata_ad_w_para(doc$font, list(stata_ad_run(stata_ad_no_png)), doc$size, "left", 120))
      images[[length(images) + 1L]] <<- b$png
      stata_ad_docx_image(b, length(images))
    } else "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"
  }, "")
  pg <- stata_ad_page_twips(doc)
  orient <- if (isTRUE(doc$landscape)) " w:orient=\"landscape\"" else ""
  document <- paste0(stata_ad_xml_head,
    "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"",
    if (length(images)) stata_ad_drawing_ns else "", "><w:body>",
    paste(body, collapse = ""), "<w:sectPr><w:pgSz w:w=\"", stata_ad_int(pg[1]), "\" w:h=\"", stata_ad_int(pg[2]),
    "\"", orient, "/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>")
  styled <- any(vapply(doc$blocks, function(b) b$type == "p" && !is.null(b$style), TRUE))
  overrides <- if (styled) "<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>" else ""
  # the png type only when there is a picture, so other files stay as they were
  png_type <- if (length(images)) "<Default Extension=\"png\" ContentType=\"image/png\"/>" else ""
  types <- paste0(stata_ad_xml_head,
    "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>",
    png_type, "<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>",
    overrides, "</Types>")
  rels <- paste0(stata_ad_xml_head,
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>")
  files <- list(stata_ad_part("[Content_Types].xml", types), stata_ad_part("_rels/.rels", rels),
                stata_ad_part("word/document.xml", document))
  # the parts beside the document, each related from it: the styles,
  # then each picture as word/media/imageN.png
  doc_rels <- character(0)
  parts <- list()
  if (styled) {
    doc_rels <- "<Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>"
    parts[[1L]] <- stata_ad_part("word/styles.xml", stata_ad_docx_styles())
  }
  for (n in seq_along(images)) {
    doc_rels <- c(doc_rels, paste0("<Relationship Id=\"rIdImg", n, "\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image", n, ".png\"/>"))
    parts[[length(parts) + 1L]] <- stata_ad_part(paste0("word/media/image", n, ".png"), images[[n]])
  }
  if (length(doc_rels)) {
    files[[4L]] <- stata_ad_part("word/_rels/document.xml.rels", paste0(stata_ad_xml_head,
      "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">", paste(doc_rels, collapse = ""), "</Relationships>"))
  }
  stata_ad_zip(c(files, parts))
}
stata_ad_docx_styles <- function() {
  styles <- paste0("<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style><w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:rPr><w:b/></w:rPr></w:style>",
    paste0("<w:style w:type=\"paragraph\" w:styleId=\"Heading", 1:9, "\"><w:name w:val=\"heading ", 1:9,
           "\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:uiPriority w:val=\"9\"/><w:qFormat/><w:pPr><w:keepNext/><w:outlineLvl w:val=\"",
           0:8, "\"/></w:pPr><w:rPr><w:b/></w:rPr></w:style>", collapse = ""))
  paste0(stata_ad_xml_head, "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">", styles, "</w:styles>")
}
stata_ad_docx_table <- function(doc, t) {
  size <- if (is.null(t$size)) doc$size else t$size
  font <- if (is.null(t$font)) doc$font else t$font
  widths <- stata_ad_grid(doc, t, size)
  jc_table <- t$align
  out <- character(0)
  if (length(t$title)) {
    out <- c(out, stata_ad_w_para(font, stata_ad_title_runs(t), if (is.null(t$title_size)) size else t$title_size, jc_table, 60))
  }
  total <- sum(widths)
  tbl_w <- switch(t$layout, fixed = paste0("<w:tblW w:w=\"", stata_ad_int(total), "\" w:type=\"dxa\"/>"),
                  autofit = "<w:tblW w:w=\"0\" w:type=\"auto\"/>", auto = "<w:tblW w:w=\"5000\" w:type=\"pct\"/>", "")
  layout <- if (t$layout %in% c("text", "fixed")) "fixed" else "autofit"
  s <- paste0("<w:tbl><w:tblPr>", tbl_w, "<w:jc w:val=\"", jc_table, "\"/><w:tblLayout w:type=\"", layout,
              "\"/><w:tblCellMar><w:left w:w=\"60\" w:type=\"dxa\"/><w:right w:w=\"60\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid>",
              paste0("<w:gridCol w:w=\"", stata_ad_int(widths), "\"/>", collapse = ""), "</w:tblGrid>")
  placed <- stata_ad_placed(t)
  for (i in seq_along(placed) - 1) {
    top <- stata_ad_rule_above(t, i)
    bottom <- stata_ad_rule_under(t, i)
    s <- paste0(s, "<w:tr><w:trPr><w:cantSplit/></w:trPr>")
    for (pc in placed[[i + 1]]) {
      cl <- pc$cell
      tc_w <- if (t$layout == "autofit") "<w:tcW w:w=\"0\" w:type=\"auto\"/>" else {
        k <- pc$start + seq_len(cl$span)
        w <- sum(ifelse(k <= length(widths), widths[pmin(k, length(widths))], 0))
        paste0("<w:tcW w:w=\"", stata_ad_int(w), "\" w:type=\"dxa\"/>")
      }
      borders <- ""
      if (!is.null(top)) borders <- paste0(borders, "<w:top w:val=\"", top$style, "\" w:sz=\"", top$size, "\" w:space=\"0\" w:color=\"000000\"/>")
      if (!is.null(bottom)) borders <- paste0(borders, "<w:bottom w:val=\"", bottom$style, "\" w:sz=\"", bottom$size, "\" w:space=\"0\" w:color=\"000000\"/>")
      span <- if (cl$span > 1) paste0("<w:gridSpan w:val=\"", cl$span, "\"/>") else ""
      e <- stata_ad_emphasis(t, i, pc$start, cl$text)
      runs <- if (stata_ad_rich_cell(cl$text)) {
        paste(vapply(stata_ad_cell_runs(cl$text, e), function(r) stata_ad_w_run(font, r$text, r$bold, r$italic, r$vert, size), ""), collapse = "")
      } else stata_ad_w_run(font, cl$text, e[["bold"]], e[["italic"]], "base", size)
      s <- paste0(s, "<w:tc><w:tcPr>", tc_w, span, "<w:tcBorders>", borders,
                  "</w:tcBorders></w:tcPr><w:p><w:pPr><w:spacing w:before=\"20\" w:after=\"20\" w:line=\"240\" w:lineRule=\"auto\"/><w:jc w:val=\"",
                  cl$align, "\"/></w:pPr>", runs, "</w:p></w:tc>")
    }
    s <- paste0(s, "</w:tr>")
  }
  out <- c(out, paste0(s, "</w:tbl>"))
  for (note in t$notes) out <- c(out, stata_ad_w_para(font, stata_ad_note_runs(t, note), max(size - 1, 6), jc_table, 0))
  paste0(paste(out, collapse = ""), stata_ad_w_para(font, list(), size, "left", 120))
}

# ---- Excel

stata_ad_col_letters <- function(index) {
  n <- index + 1
  out <- character(0)
  while (n > 0) {
    rem <- (n - 1) %% 26
    out <- c(LETTERS[rem + 1], out)
    n <- (n - 1) %/% 26
  }
  paste(out, collapse = "")
}
stata_ad_xlsx <- function(doc) {
  styles <- list(c(FALSE, FALSE, FALSE, FALSE, FALSE))
  style_of <- function(s) {
    for (k in seq_along(styles)) if (identical(styles[[k]], s)) return(k - 1)
    styles[[length(styles) + 1L]] <<- s
    length(styles) - 1
  }
  widths <- integer(0)
  cell <- function(r, c, text, style, measure) {
    if (measure) {
      if (length(widths) <= c) widths <<- c(widths, rep(8L, c + 1 - length(widths)))
      widths[c + 1] <<- max(widths[c + 1], min(stata_ad_nchar(text), 60))
    }
    at <- paste0(stata_ad_col_letters(c), r + 1)
    numeric <- grepl("^-?([0-9]+\\.?[0-9]*|\\.[0-9]+)$", text)
    if (numeric) paste0("<c r=\"", at, "\" s=\"", style, "\"><v>", text, "</v></c>")
    else paste0("<c r=\"", at, "\" s=\"", style, "\" t=\"inlineStr\"><is><t xml:space=\"preserve\">", stata_ad_xml(text), "</t></is></c>")
  }
  rows <- character(0)
  merges <- character(0)
  r <- 0
  for (b in doc$blocks) {
    if (b$type == "p") {
      text <- paste(vapply(b$runs, function(x) if (x$text == "\n") " " else x$text, ""), collapse = "")
      bold <- !is.null(b$style) || any(vapply(b$runs, function(x) x$bold, TRUE))
      s <- style_of(c(bold, FALSE, FALSE, FALSE, FALSE))
      rows <- c(rows, paste0("<row r=\"", r + 1, "\">", cell(r, 0, text, s, FALSE), "</row>"))
      r <- r + 1
    } else if (b$type == "t") {
      t <- b
      if (length(t$title)) {
        text <- paste(vapply(t$title, function(x) x$text, ""), collapse = "")
        s <- style_of(c(TRUE, FALSE, FALSE, FALSE, FALSE))
        rows <- c(rows, paste0("<row r=\"", r + 1, "\">", cell(r, 0, text, s, FALSE), "</row>"))
        r <- r + 1
      }
      cols <- stata_ad_columns(t)
      placed <- stata_ad_placed(t)
      for (i in seq_along(placed) - 1) {
        top <- !is.null(stata_ad_rule_above(t, i))
        bottom <- !is.null(stata_ad_rule_under(t, i))
        cells <- ""
        filled <- rep(FALSE, cols)
        for (pc in placed[[i + 1]]) {
          cl <- pc$cell
          e <- stata_ad_emphasis(t, i, pc$start, cl$text)
          s <- style_of(c(e[["bold"]], e[["italic"]], top, bottom, cl$align == "center"))
          cells <- paste0(cells, cell(r, pc$start, stata_ad_plain(cl$text), s, TRUE))
          for (k in pc$start + seq_len(cl$span) - 1) {
            if (k + 1 <= cols) filled[k + 1] <- TRUE
            if (k > pc$start) cells <- paste0(cells, cell(r, k, "", s, TRUE))
          }
          if (cl$span > 1) {
            merges <- c(merges, paste0(stata_ad_col_letters(pc$start), r + 1, ":",
                                       stata_ad_col_letters(pc$start + cl$span - 1), r + 1))
          }
        }
        for (k in seq_len(cols) - 1) {
          if (!filled[k + 1] && (top || bottom)) {
            s <- style_of(c(FALSE, FALSE, top, bottom, FALSE))
            cells <- paste0(cells, cell(r, k, "", s, TRUE))
          }
        }
        rows <- c(rows, paste0("<row r=\"", r + 1, "\">", cells, "</row>"))
        r <- r + 1
      }
      for (note in t$notes) {
        s <- style_of(c(FALSE, TRUE, FALSE, FALSE, FALSE))
        rows <- c(rows, paste0("<row r=\"", r + 1, "\">", cell(r, 0, note, s, FALSE), "</row>"))
        r <- r + 1
      }
      r <- r + 1
    }
  }
  cols_xml <- if (length(widths)) paste0("<cols>", paste0("<col min=\"", seq_along(widths), "\" max=\"", seq_along(widths),
    "\" width=\"", widths + 2, "\" customWidth=\"1\"/>", collapse = ""), "</cols>") else ""
  merge_xml <- if (length(merges)) paste0("<mergeCells count=\"", length(merges), "\">",
    paste0("<mergeCell ref=\"", merges, "\"/>", collapse = ""), "</mergeCells>") else ""
  sheet <- paste0(stata_ad_xml_head, "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
                  cols_xml, "<sheetData>", paste(rows, collapse = ""), "</sheetData>", merge_xml, "</worksheet>")
  font <- stata_ad_xml(doc$font)
  sz <- stata_ad_num(doc$size)
  f1 <- paste0("<sz val=\"", sz, "\"/><name val=\"", font, "\"/></font>")
  fonts <- paste0("<fonts count=\"4\"><font>", f1, "<font><b/>", f1, "<font><i/>", f1, "<font><b/><i/>", f1, "</fonts>")
  borders <- "<borders count=\"4\"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top style=\"thin\"/><bottom/><diagonal/></border><border><left/><right/><top/><bottom style=\"thin\"/><diagonal/></border><border><left/><right/><top style=\"thin\"/><bottom style=\"thin\"/><diagonal/></border></borders>"
  xfs <- paste(vapply(styles, function(s) {
    paste0("<xf numFmtId=\"0\" fontId=\"", s[1] + 2 * s[2], "\" fillId=\"0\" borderId=\"", s[3] + 2 * s[4],
           "\" xfId=\"0\" applyFont=\"1\" applyBorder=\"1\" applyAlignment=\"1\">",
           if (s[5]) "<alignment horizontal=\"center\"/>" else "", "</xf>")
  }, ""), collapse = "")
  styles_xml <- paste0(stata_ad_xml_head, "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">", fonts,
    "<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>",
    borders, "<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"",
    length(styles), "\">", xfs, "</cellXfs></styleSheet>")
  types <- paste0(stata_ad_xml_head, "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>")
  rels <- paste0(stata_ad_xml_head, "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")
  workbook <- paste0(stata_ad_xml_head, "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Tables\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>")
  wb_rels <- paste0(stata_ad_xml_head, "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>")
  stata_ad_zip(list(stata_ad_part("[Content_Types].xml", types), stata_ad_part("_rels/.rels", rels),
                    stata_ad_part("xl/workbook.xml", workbook), stata_ad_part("xl/_rels/workbook.xml.rels", wb_rels),
                    stata_ad_part("xl/styles.xml", styles_xml), stata_ad_part("xl/worksheets/sheet1.xml", sheet)))
}

# ---- HTML

stata_ad_html_runs <- function(runs) {
  paste(vapply(runs, function(r) {
    if (r$text == "\n") return("<br>")
    s <- stata_ad_xml(r$text)
    if (r$italic) s <- paste0("<em>", s, "</em>")
    if (r$bold) s <- paste0("<strong>", s, "</strong>")
    if (r$vert == "super") s <- paste0("<sup>", s, "</sup>")
    if (r$vert == "sub") s <- paste0("<sub>", s, "</sub>")
    s
  }, ""), collapse = "")
}
stata_ad_html_page <- function(doc) {
  if (doc$paper == "letter" && !isTRUE(doc$landscape)) return("")
  turn <- if (isTRUE(doc$landscape)) " landscape" else ""
  size <- switch(doc$paper, letter = paste0("letter", turn), legal = paste0("legal", turn),
                 a3 = paste0("A3", turn), a4 = paste0("A4", turn),
                 b4jis = if (isTRUE(doc$landscape)) "364mm 257mm" else "257mm 364mm")
  paste0("@page{size:", size, "}\n")
}
stata_ad_html_style <- function(css) if (!length(css)) "" else paste0(" style=\"", paste(css, collapse = ";"), "\"")
stata_ad_css_border <- function(side, line) {
  style <- switch(line$style, double = , triple = "double", dotted = "dotted",
                  dashed = , dashSmallGap = , dotDash = , dotDotDash = , dashDotStroked = "dashed",
                  inset = , threeDEngrave = "inset", outset = , threeDEmboss = "outset",
                  nil = , none = "none", "solid")
  px <- max(line$size / 6, 1)
  if (style == "double") px <- max(px, 3)
  paste0("border-", side, ":", sprintf("%.1f", px), "px ", style, " #000")
}
stata_ad_html <- function(doc) {
  out <- paste0("<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>Tables</title>\n<style>\n",
    stata_ad_html_page(doc), "body{font-family:", stata_ad_xml(doc$font), ",serif;font-size:", stata_ad_num(doc$size),
    "pt;margin:2em}\ntable{border-collapse:collapse;margin:0.4em auto 0.2em}\ntd{padding:2px 9px}\n.t{border-top:1px solid #000}\n.b{border-bottom:1px solid #000}\n.l{text-align:left}.c{text-align:center}.r{text-align:right}\n.title{text-align:center;margin-top:1.2em}\n.note{text-align:center;font-size:0.9em;margin:0.1em 0 1.2em}\n</style></head><body>\n")
  parts <- vapply(doc$blocks, function(b) {
    if (b$type == "p") {
      css <- character(0)
      if (!is.null(b$size)) css <- c(css, paste0("font-size:", stata_ad_num(b$size), "pt"))
      if (!is.null(b$font)) css <- c(css, paste0("font-family:", stata_ad_xml(b$font), ",serif"))
      if (is.null(b$style)) {
        tag <- "p"
        class <- ""
      } else if (b$style == 0) {
        tag <- "h1"
        class <- " class=\"doctitle\""
      } else {
        tag <- paste0("h", min(b$style, 6))
        class <- ""
      }
      paste0("<", tag, class, stata_ad_html_style(css), ">", stata_ad_html_runs(b$runs), "</", tag, ">\n")
    } else if (b$type == "t") stata_ad_html_table(b) else if (b$type == "img") stata_ad_html_image(b) else "<div style=\"break-after:page\"></div>\n"
  }, "")
  paste0(out, paste(parts, collapse = ""), "</body></html>\n")
}
stata_ad_html_table <- function(t) {
  text_css <- character(0)
  table_css <- character(0)
  if (t$align == "left") {
    text_css <- c(text_css, "text-align:left")
    table_css <- c(table_css, "margin-left:0;margin-right:auto")
  } else if (t$align == "right") {
    text_css <- c(text_css, "text-align:right")
    table_css <- c(table_css, "margin-left:auto;margin-right:0")
  }
  if (t$layout == "fixed") table_css <- c(table_css, "width:100%;table-layout:fixed")
  if (t$layout == "auto") table_css <- c(table_css, "width:100%")
  if (!is.null(t$font)) {
    family <- paste0("font-family:", stata_ad_xml(t$font), ",serif")
    text_css <- c(text_css, family)
    table_css <- c(table_css, family)
  }
  out <- character(0)
  if (length(t$title)) {
    css <- text_css
    if (!is.null(t$title_size)) css <- c(css, paste0("font-size:", stata_ad_num(t$title_size), "pt"))
    out <- c(out, paste0("<div class=\"title\"", stata_ad_html_style(css), ">", stata_ad_html_runs(stata_ad_title_runs(t)), "</div>\n"))
  }
  out <- c(out, paste0("<table", stata_ad_html_style(table_css), ">\n"))
  placed <- stata_ad_placed(t)
  for (i in seq_along(placed) - 1) {
    top <- stata_ad_rule_above(t, i)
    bottom <- stata_ad_rule_under(t, i)
    s <- "<tr>"
    for (pc in placed[[i + 1]]) {
      cl <- pc$cell
      class <- switch(cl$align, left = "l", right = "r", "c")
      css <- character(0)
      for (side in c("top", "bottom")) {
        l <- if (side == "top") top else bottom
        if (!is.null(l)) {
          if (stata_ad_plain_line(l)) class <- c(class, if (side == "top") "t" else "b") else css <- c(css, stata_ad_css_border(side, l))
        }
      }
      span <- if (cl$span > 1) paste0(" colspan=\"", cl$span, "\"") else ""
      e <- stata_ad_emphasis(t, i, pc$start, cl$text)
      body <- sub("^ +", "", cl$text)
      lead <- nchar(cl$text, type = "bytes") - nchar(body, type = "bytes")
      text <- paste0(strrep("&nbsp;", lead), stata_ad_xml(body))
      if (e[["italic"]]) text <- paste0("<em>", text, "</em>")
      if (e[["bold"]]) text <- paste0("<strong>", text, "</strong>")
      if (stata_ad_rich_cell(cl$text)) text <- stata_ad_html_runs(stata_ad_cell_runs(cl$text, e))
      s <- paste0(s, "<td class=\"", paste(class, collapse = " "), "\"", span, stata_ad_html_style(css), ">", text, "</td>")
    }
    out <- c(out, paste0(s, "</tr>\n"))
  }
  out <- c(out, "</table>\n")
  for (note in t$notes) {
    out <- c(out, paste0("<div class=\"note\"", stata_ad_html_style(text_css), ">", stata_ad_html_runs(stata_ad_note_runs(t, note)), "</div>\n"))
  }
  paste(out, collapse = "")
}

# ---- LaTeX

stata_ad_tex <- function(s) {
  ch <- stata_ad_chars(s)
  paste(vapply(ch, function(c) {
    switch(c, "\\" = "\\textbackslash{}", "&" = , "%" = , "$" = , "#" = , "_" = , "{" = , "}" = paste0("\\", c),
           "~" = "\\textasciitilde{}", "^" = "\\textasciicircum{}", "<" = "$<$", ">" = "$>$", c)
  }, ""), collapse = "")
}
stata_ad_tex_runs <- function(runs) {
  paste(vapply(runs, function(r) {
    if (r$text == "\n") return("\\\\\n")
    s <- stata_ad_tex(r$text)
    if (r$italic) s <- paste0("\\textit{", s, "}")
    if (r$bold) s <- paste0("\\textbf{", s, "}")
    if (r$vert == "super") s <- paste0("\\textsuperscript{", s, "}")
    if (r$vert == "sub") s <- paste0("\\textsubscript{", s, "}")
    s
  }, ""), collapse = "")
}
stata_ad_latex <- function(doc, stem = "graph") {
  paper <- switch(doc$paper, letter = NULL, legal = "legalpaper", a3 = "a3paper", a4 = "a4paper", b4jis = "b4j")
  options <- c(paper, if (isTRUE(doc$landscape)) "landscape")
  geometry <- isTRUE(doc$landscape) || doc$paper %in% c("a3", "b4jis")
  opt <- if (length(options)) paste0("[", paste(options, collapse = ","), "]") else ""
  # graphicx only when there is a picture, so other files stay as they were
  graphicx <- length(stata_ad_pictures(doc)) > 0
  out <- paste0("\\documentclass", opt, "{article}\n\\usepackage[T1]{fontenc}\n\\usepackage[utf8]{inputenc}\n\\usepackage{booktabs}\n",
                if (graphicx) "\\usepackage{graphicx}\n" else "",
                if (geometry) "\\usepackage{geometry}\n" else "", "\\begin{document}\n\n")
  figure <- 0L
  parts <- vapply(doc$blocks, function(b) {
    if (b$type == "p") {
      text <- stata_ad_tex_runs(b$runs)
      line <- if (is.null(b$style)) text else switch(as.character(min(b$style, 5)),
        "0" = paste0("\\begin{center}\\LARGE\\bfseries ", text, "\\end{center}"),
        "1" = paste0("\\section*{", text, "}"), "2" = paste0("\\subsection*{", text, "}"),
        "3" = paste0("\\subsubsection*{", text, "}"), "4" = paste0("\\paragraph*{", text, "}"),
        paste0("\\subparagraph*{", text, "}"))
      paste0(line, "\n\n")
    } else if (b$type == "t") stata_ad_latex_table(b) else if (b$type == "img") {
      # the PNG beside the .tex, at the shown size: a pixel of 1/96 inch
      # is 0.75 big point; where no PNG was drawn, the note Word and RTF give
      if (!length(b$png)) return(paste0(stata_ad_tex(stata_ad_no_png), "\n\n"))
      figure <<- figure + 1L
      paste0("\\begin{center}\n\\includegraphics[width=", stata_ad_big_points(b$width), "bp,height=",
             stata_ad_big_points(b$height), "bp]{", stem, "_fig", figure, ".png}\n\\end{center}\n\n")
    } else "\\clearpage\n\n"
  }, "")
  paste0(out, paste(parts, collapse = ""), "\\end{document}\n")
}
stata_ad_latex_table <- function(t) {
  place <- switch(t$align, left = "\\raggedright", right = "\\raggedleft", "\\centering")
  out <- paste0("\\begin{table}[htbp]\n", place, "\n")
  if (length(t$title)) out <- paste0(out, stata_ad_tex_runs(stata_ad_title_runs(t)), "\\par\\medskip\n")
  cols <- stata_ad_columns(t)
  spec <- paste(c(if (cols > 0) "l", rep("c", max(cols - 1, 0))), collapse = "")
  wide <- t$layout %in% c("fixed", "auto")
  out <- paste0(out, if (wide) paste0("\\begin{tabular*}{\\textwidth}{@{\\extracolsep{\\fill}}", spec, "}\n\\toprule\n")
                else paste0("\\begin{tabular}{", spec, "}\n\\toprule\n"))
  last <- max(length(t$rows) - 1, 0)
  placed <- stata_ad_placed(t)
  for (i in seq_along(placed) - 1) {
    cells <- vapply(placed[[i + 1]], function(pc) {
      cl <- pc$cell
      e <- stata_ad_emphasis(t, i, pc$start, cl$text)
      text <- stata_ad_tex(cl$text)
      if (e[["italic"]]) text <- paste0("\\textit{", text, "}")
      if (e[["bold"]]) text <- paste0("\\textbf{", text, "}")
      if (stata_ad_rich_cell(cl$text)) text <- stata_ad_tex_runs(stata_ad_cell_runs(cl$text, e))
      if (cl$span > 1) paste0("\\multicolumn{", cl$span, "}{c}{", text, "}") else text
    }, "")
    out <- paste0(out, paste(cells, collapse = " & "), " \\\\\n")
    bottom <- stata_ad_rule_under(t, i)
    nxt <- !is.null(stata_ad_rule_above(t, i + 1))
    if (i == last) out <- paste0(out, "\\bottomrule\n") else if (!is.null(bottom) || nxt) out <- paste0(out, "\\midrule\n")
  }
  out <- paste0(out, if (wide) "\\end{tabular*}\n" else "\\end{tabular}\n")
  for (note in t$notes) out <- paste0(out, "\\par\\smallskip{\\footnotesize ", stata_ad_tex_runs(stata_ad_note_runs(t, note)), "}\n")
  paste0(out, "\\end{table}\n\n")
}

# ---- Markdown

stata_ad_md_text <- function(s) gsub("|", "\\|", s, fixed = TRUE)
stata_ad_md_runs <- function(runs) {
  paste(vapply(runs, function(r) {
    if (r$text == "\n") return("\n\n")
    s <- r$text
    if (r$italic && nzchar(stata_ad_trim(s))) s <- paste0("*", s, "*")
    if (r$bold && nzchar(stata_ad_trim(s))) s <- paste0("**", s, "**")
    if (r$vert == "super") s <- paste0("<sup>", s, "</sup>")
    if (r$vert == "sub") s <- paste0("<sub>", s, "</sub>")
    s
  }, ""), collapse = "")
}
stata_ad_markdown <- function(doc) {
  out <- character(0)
  for (b in doc$blocks) {
    if (b$type == "p") {
      if (!is.null(b$style)) out <- c(out, paste0(strrep("#", max(b$style, 1)), " "))
      out <- c(out, stata_ad_md_runs(b$runs), "\n\n")
    } else if (b$type == "t") {
      t <- b
      if (length(t$title)) out <- c(out, paste0("**", stata_ad_trim(stata_ad_md_runs(t$title)), "**\n\n"))
      cols <- max(stata_ad_columns(t), 1)
      flat <- function(row) {
        cells <- character(0)
        for (cl in row$cells) {
          cells <- c(cells, if (stata_ad_rich_cell(cl$text)) {
            stata_ad_md_text(stata_ad_md_runs(stata_ad_cell_runs(cl$text, c(bold = FALSE, italic = FALSE))))
          } else stata_ad_md_text(cl$text), rep("", max(cl$span - 1, 0)))
        }
        length(cells) <- cols
        cells[is.na(cells)] <- ""
        cells
      }
      rows <- t$rows
      rest <- rows
      head <- character(0)
      if (length(rows)) {
        rest <- rows[-1]
        if (t$header > 0) {
          head <- flat(rows[[1]])
        } else {
          first <- flat(rows[[1]])
          out <- c(out, paste0("|", paste(rep(" ", cols), collapse = "|"), "|\n"),
                   paste0("|", paste(rep("---", cols), collapse = "|"), "|\n"),
                   paste0("| ", paste(first, collapse = " | "), " |\n"))
        }
      }
      if (length(head)) {
        out <- c(out, paste0("| ", paste(head, collapse = " | "), " |\n"),
                 paste0("|", paste(c(":---", rep(":---:", cols - 1)), collapse = "|"), "|\n"))
      }
      for (r in rest) out <- c(out, paste0("| ", paste(flat(r), collapse = " | "), " |\n"))
      for (note in t$notes) out <- c(out, paste0("\n*", gsub("*", "\\*", stata_ad_trim(note), fixed = TRUE), "*\n"))
      out <- c(out, "\n")
    } else if (b$type == "img") {
      out <- c(out, if (length(b$png)) paste0("![graph](data:image/png;base64,", stata_ad_base64(b$png), ")\n\n")
                    else paste0(stata_ad_no_png, "\n\n"))
    }
  }
  paste(out, collapse = "")
}

# ---- writing and the command

stata_ad_render <- function(doc, format, stem = "graph") {
  switch(format,
    rtf = stata_ad_bytes(stata_ad_rtf(doc)), docx = stata_ad_docx(doc), xlsx = stata_ad_xlsx(doc),
    html = stata_ad_bytes(stata_ad_html(doc)), latex = stata_ad_bytes(stata_ad_latex(doc, stem)),
    markdown = stata_ad_bytes(stata_ad_markdown(doc)))
}
# a file name without its extension, as Rust's Path::file_stem reads it
stata_ad_stem <- function(file) {
  b <- basename(file)
  if (is.na(stata_ad_ext(b))) b else sub("\\.[^.]*$", "", b)
}
# a file name's extension as Rust's Path::extension reads it: after the
# last dot, unless that dot starts the name; NA when there is none
stata_ad_ext <- function(file) {
  b <- basename(file)
  k <- regexpr("\\.[^.]*$", b)
  if (k <= 1) NA_character_ else substring(b, k + 1)
}
stata_ad_format <- function(file) {
  ext <- tolower(stata_ad_ext(file))
  if (is.na(ext)) return(NA_character_)
  switch(ext, doc = , rtf = "rtf", docx = "docx", xlsx = "xlsx", html = , htm = "html", tex = "latex",
         md = , markdown = "markdown", NA_character_)
}
# the file `save()` names (relative to the working folder), else the last
# one written, else myfile.docx
stata_ad_file <- function(save) {
  if (is.null(save)) {
    if (!is.null(stata_ad$current)) return(stata_ad$current)
    return(file.path(getwd(), "myfile.docx"))
  }
  path <- if (grepl("^([A-Za-z]:)?[/\\\\]", save)) save else file.path(getwd(), save)
  if (is.na(stata_ad_ext(path))) path <- paste0(path, ".docx")
  path
}
# the file a line writes and its format; a file asdoc cannot write is
# Stata's error, checked before the command runs
stata_ad_target <- function(save) {
  file <- stata_ad_file(save)
  ext <- stata_ad_ext(file)
  format <- stata_ad_format(file)
  if (is.na(format)) {
    stop(sprintf("asdoc cannot write .%s files; use .docx, .doc, .rtf, .xlsx, .html, .tex or .md (Stata: r(198))", ext), call. = FALSE)
  }
  list(file = file, format = format)
}
stata_ad_check <- function(save) invisible(stata_ad_target(save))
# the document a line adds to: a new one with `replace` or for a new file;
# `replace` also closes the nested or wide table open in that file
stata_ad_doc <- function(asdocx, file, replace) {
  if (replace) {
    if (identical(stata_ad$nest$file, file)) stata_ad$nest <- NULL
    if (identical(stata_ad$wide$file, file)) stata_ad$wide <- NULL
  }
  if (replace || is.null(stata_ad$docs[[file]])) stata_ad_new_doc(asdocx) else stata_ad$docs[[file]]
}
# page setup and the look of what a line adds (P2C.17d, StatCraft's Look,
# P5.6b): `landscape`, `paper` and `dfont` go to the document; `layout`,
# `align`, `title_bold`, `title_italic` and `title_size` to the tables the
# line makes or adds to; `pagebreak` ("before" or "after") puts a page
# break there; `hlines`, `hlines_style`, `hrend_style` and `hrend_width`
# (P2C.17g) rule the tables. Under asdocx all but pagebreak last for the
# session (StatCraft's sticky.rs; landscape and portrait are one option there).
stata_ad_look_keys <- c("landscape", "paper", "dfont", "layout", "align", "title_bold", "title_italic", "title_size",
                        "hlines", "hlines_style", "hrend_style", "hrend_width")
stata_ad_look <- function(asdocx, look) {
  o <- stata_ad_lasting(asdocx, stats::setNames(lapply(stata_ad_look_keys, function(k) look[[k]]), stata_ad_look_keys))
  o["pagebreak"] <- list(look$pagebreak)
  o
}
# the document's page and font: dfont(), then asdoc's font() (asdocx's
# font() is the table's or paragraph's)
stata_ad_setup <- function(doc, asdocx, look, font) {
  if (!is.null(look$landscape)) doc$landscape <- look$landscape
  if (!is.null(look$paper)) doc$paper <- look$paper
  if (!is.null(look$dfont)) doc$font <- look$dfont
  if (!asdocx && !is.null(font)) doc$font <- font
  doc
}
# a page break before block `at`, unless one is there already; the open
# nested or wide table's place moves with it
stata_ad_break_at <- function(doc, file, at) {
  n <- length(doc$blocks)
  at <- min(at, n + 1L)
  is_break <- function(i) i >= 1L && i <= n && identical(doc$blocks[[i]]$type, "pb")
  if (is_break(at - 1L) || is_break(at)) return(doc)
  doc$blocks <- append(doc$blocks, list(list(type = "pb")), after = at - 1L)
  if (identical(stata_ad$nest$file, file) && stata_ad$nest$block >= at) stata_ad$nest$block <- stata_ad$nest$block + 1L
  if (identical(stata_ad$wide$file, file) && stata_ad$wide$block >= at) stata_ad$wide$block <- stata_ad$wide$block + 1L
  doc
}
# one asdoc line: blocks are the paragraphs and tables it adds; `font` is
# asdoc's document font (asdoc) or the added paragraphs' (asdocx)
stata_ad_add <- function(asdocx, save = NULL, replace = FALSE, blocks = list(), font = NULL, quiet = FALSE,
                         look = NULL) {
  tg <- stata_ad_target(save)
  doc <- stata_ad_setup(stata_ad_doc(asdocx, tg$file, replace), asdocx, look, font)
  start <- length(doc$blocks) + 1L
  doc$blocks <- c(doc$blocks, blocks)
  stata_ad_finish(asdocx, tg, doc, start, NULL, font, quiet, look)
}
# writes the document and keeps it: the look (under asdocx font() too)
# goes to the paragraphs and tables this line added (from block `start`)
# or added to (`touched`), then the page break
stata_ad_finish <- function(asdocx, tg, doc, start, touched = NULL, font = NULL, quiet = FALSE, look = NULL) {
  file <- tg$file
  format <- tg$format
  # `asdocx collect on`: nothing on the screen
  quiet <- quiet || isTRUE(stata_ad$collect)
  # numbers still marked take this line's rules
  doc <- stata_ad_nf_doc(stata_ad$nf, doc)
  k <- seq_along(doc$blocks)
  earlier <- touched[touched < start]
  for (i in unique(c(k[k >= start], earlier))) {
    b <- doc$blocks[[i]]
    if (b$type %in% c("p", "t") && asdocx && !is.null(font)) b$font <- font
    if (b$type == "t") {
      for (n in c("layout", "align", "title_bold", "title_italic", "title_size")) {
        if (!is.null(look[[n]])) b[[n]] <- look[[n]]
      }
      if (!is.null(look[["hlines"]])) b$borders$hlines <- look[["hlines"]]
      if (!is.null(look[["hlines_style"]])) b$borders$styles <- look[["hlines_style"]]
      if (!is.null(look[["hrend_style"]])) b$borders$end_style <- look[["hrend_style"]]
      if (!is.null(look[["hrend_width"]])) b$borders$end_width <- look[["hrend_width"]]
    }
    doc$blocks[[i]] <- b
  }
  # asdocx sets table titles in bold unless title_bold(0) said not
  if (asdocx) {
    for (k in seq_along(doc$blocks)) {
      if (doc$blocks[[k]]$type == "t" && is.null(doc$blocks[[k]]$title_bold)) doc$blocks[[k]]$title_bold <- TRUE
    }
  }
  # pagebreak(): before or after what was added; with nothing added,
  # before or after the table added to, else at the end
  if (!is.null(look$pagebreak)) {
    added <- length(doc$blocks) >= start
    at <- if (look$pagebreak == "before" && added) start
      else if (look$pagebreak == "before" && length(earlier)) earlier[1]
      else if (look$pagebreak == "after" && !added && length(earlier)) earlier[1] + 1L
      else length(doc$blocks) + 1L
    doc <- stata_ad_break_at(doc, file, at)
  }
  # a LaTeX file's graphs go beside it, as name_fig1.png ... (written
  # again with the .tex each time)
  stem <- stata_ad_stem(file)
  bytes <- stata_ad_render(doc, format, stem)
  beside <- if (format == "latex") stata_ad_pictures(doc) else list()
  paths <- c(file, if (length(beside)) file.path(dirname(file), paste0(stem, "_fig", seq_along(beside), ".png")))
  datas <- c(list(bytes), beside)
  for (k in seq_along(paths)) {
    path <- paths[k]
    data <- datas[[k]]
    ok <- tryCatch({
      writeBin(data, path)
      TRUE
    }, error = function(e) conditionMessage(e), warning = function(w) conditionMessage(w))
    if (!isTRUE(ok)) stop(sprintf("file %s could not be written (%s) (Stata: r(603))", path, ok), call. = FALSE)
  }
  if (!quiet) cat("Click to Open File:  ", basename(file), "\n", sep = "")
  # asdocx shows the table it wrote with its rows and columns numbered, so
  # c#_dec() and the like can name a column: the last table that changed
  if (asdocx && !quiet) {
    before <- stata_ad$docs[[file]]
    for (i in rev(seq_along(doc$blocks))) {
      b <- doc$blocks[[i]]
      if (identical(b$type, "t") && !(i <= length(before$blocks) && identical(before$blocks[[i]], b))) {
        cat(stata_ad_numbered(b), sep = "\n")
        break
      }
    }
  }
  stata_ad$docs[[file]] <- doc
  stata_ad$current <- file
  invisible(NULL)
}
# the options that last for the session under asdocx (StatCraft's
# sticky.rs, owner's Q2): fs, font, dec and tzok. NULL when not typed, NA
# when typed without a value that reads: one typed replaces the lasting
# one, one not typed takes it, else the saved default (P2C.17g). Under
# asdoc every line starts afresh.
stata_ad_lasting <- function(asdocx, o) {
  if (asdocx) {
    if (is.null(stata_ad$sticky)) stata_ad$sticky <- list()
    saved <- stata_ad_defaults_values()
    for (n in names(o)) {
      if (is.null(o[[n]])) {
        o[n] <- list(if (!is.null(stata_ad$sticky[[n]])) stata_ad$sticky[[n]] else saved[[n]])
      } else {
        stata_ad$sticky[n] <- list(o[[n]])
      }
    }
  }
  for (n in names(o)) if (!is.null(o[[n]]) && anyNA(o[[n]])) o[n] <- list(NULL)
  o
}
# format() and the c#_ options of a line; under asdocx each lasts for the
# session by its own name (c3_dec, c3_tzok, format ...) until typed again
stata_ad_num_lasting <- function(asdocx, num) {
  if (!asdocx) return(num)
  if (is.null(stata_ad$sticky)) stata_ad$sticky <- list()
  for (i in seq_along(num)) stata_ad$sticky[names(num)[i]] <- list(num[[i]])
  rule <- function(n) n == "format" | grepl("^c[0-9]+_(dec|tzok|disfmt)$", n)
  out <- stata_ad$sticky[rule(names(stata_ad$sticky))]
  # the saved defaults for the rules not lasting
  saved <- stata_ad_defaults_values()
  for (n in setdiff(names(saved)[rule(names(saved))], names(out))) out[n] <- list(saved[[n]])
  out
}

# ---- saved defaults, resetfmt and collect (P2C.17g): a port of
# StatCraft's sticky.rs (statcraft@17188c5, P5.6e; owner's Q3).
# `asdocx setdefaults, options` keeps defaults for later asdocx lines in
# RCraft's own settings, `asdocx.txt` in RCraft's folder (the folder rhost's
# app_data_dir names), or in the file options(rcraft.asdocx_defaults) names:
# the browser edition names one and keeps it in the browser's storage.
# Where there is none (webR on its own) they last for the session. They
# are read at the first asdocx line and again after `asdocx resetfmt`;
# typed and lasting options come first. Each line of the file is one
# option: the name it lasts under, the option as typed, then its R value
# (the name, a kind, the values), tab-separated.
stata_ad_defaults_file <- function() {
  f <- getOption("rcraft.asdocx_defaults")
  if (is.character(f) && length(f) == 1L && !is.na(f)) return(if (nzchar(f)) f else NA_character_)
  if (.Platform$OS.type == "windows") {
    d <- Sys.getenv("LOCALAPPDATA")
    return(if (nzchar(d)) file.path(d, "RCraft", "asdocx.txt") else NA_character_)
  }
  home <- Sys.getenv("HOME")
  if (!nzchar(home) || identical(R.version$os, "emscripten")) return(NA_character_)
  if (grepl("^darwin", R.version$os)) return(file.path(home, "Library", "Application Support", "RCraft", "asdocx.txt"))
  file.path(home, ".local", "share", "rcraft", "asdocx.txt")
}
# the R name each lasting option's value goes by
stata_ad_default_names <- c(fs = "fs", font = "font", dfont = "dfont", dec = "dec", dect = "dect", tzok = "tzok",
                            paper = "paper", orient = "landscape", table_layout = "layout", table_align = "align",
                            title_bold = "title_bold", title_italic = "title_italic", fs_title = "title_size",
                            hlines = "hlines", hlines_style = "hlines_style", hrend_style = "hrend_style",
                            hrend_width = "hrend_width", format = "format")
stata_ad_border_styles <- c("single", "dashDotStroked", "dashed", "dashSmallGap", "dotDash", "dotDotDash", "dotted",
                            "double", "doubleWave", "inset", "nil", "none", "outset", "thick", "thickThinLargeGap",
                            "thickThinMediumGap", "thickThinSmallGap", "thinThickLargeGap", "thinThickMediumGap",
                            "thinThickSmallGap", "thinThickThinLargeGap", "thinThickThinMediumGap",
                            "thinThickThinSmallGap", "threeDEmboss", "threeDEngrave", "triple", "wave")
stata_ad_esc <- function(s) {
  s <- gsub("\\", "\\\\", s, fixed = TRUE)
  s <- gsub("\t", "\\t", s, fixed = TRUE)
  s <- gsub("\n", "\\n", s, fixed = TRUE)
  gsub("\r", "\\r", s, fixed = TRUE)
}
stata_ad_unesc <- function(s) {
  ch <- strsplit(s, "", fixed = TRUE)[[1]]
  out <- character(0)
  i <- 1L
  while (i <= length(ch)) {
    if (ch[i] == "\\" && i < length(ch)) {
      i <- i + 1L
      out <- c(out, switch(ch[i], t = "\t", n = "\n", r = "\r", ch[i]))
    } else {
      out <- c(out, ch[i])
    }
    i <- i + 1L
  }
  paste(out, collapse = "")
}
stata_ad_defaults_line <- function(e) {
  f <- c(e$key, e$shown)
  if (length(e$value)) {
    v <- e$value[[1L]]
    vals <- if (length(v) == 1L && is.na(v)) character(0)
      else if (is.logical(v)) ifelse(v, "TRUE", "FALSE")
      else if (is.numeric(v)) sprintf("%.17g", v)
      else as.character(v)
    kind <- if (length(v) == 1L && is.na(v)) "a" else if (is.logical(v)) "l" else if (is.numeric(v)) "n" else "s"
    f <- c(f, names(e$value)[1L], kind, vals)
  }
  paste(stata_ad_esc(f), collapse = "\t")
}
# one option of the file, or NULL when it is not one asdocx can use
stata_ad_defaults_entry <- function(f) {
  if (length(f) < 2L) return(NULL)
  key <- f[1L]
  column <- grepl("^c[0-9]+_(dec|tzok|disfmt)$", key)
  name <- if (column) key else unname(stata_ad_default_names[key])
  if (length(name) != 1L || is.na(name)) return(NULL)
  e <- list(key = key, shown = f[2L], value = list())
  if (length(f) == 2L) return(e)
  if (length(f) < 4L || f[3L] != name) return(NULL)
  kind <- f[4L]
  raw <- f[-(1:4)]
  v <- switch(kind,
    a = NA,
    l = if (length(raw) == 1L && raw %in% c("TRUE", "FALSE")) raw == "TRUE" else NULL,
    n = suppressWarnings(as.numeric(raw)),
    s = raw,
    NULL)
  if (is.null(v) || (kind != "a" && (!length(v) || anyNA(v)))) return(NULL)
  one <- length(v) == 1L
  whole <- function(lo, hi) is.numeric(v) && one && v == floor(v) && v >= lo && v <= hi
  ok <- if (kind == "a") name %in% c("fs", "font", "dfont", "dect") else switch(sub("^c[0-9]+_", "c_", name),
    fs = is.numeric(v) && one && is.finite(v),
    font = , dfont = , format = , c_disfmt = is.character(v) && one,
    dec = , dect = , c_dec = whole(0, 20),
    tzok = , c_tzok = isTRUE(v),
    landscape = , title_bold = , title_italic = is.logical(v) && one,
    paper = is.character(v) && one && v %in% c("letter", "legal", "a3", "a4", "b4jis"),
    layout = is.character(v) && one && v %in% c("fixed", "autofit", "auto"),
    align = is.character(v) && one && v %in% c("left", "center", "right"),
    title_size = is.numeric(v) && one && v > 0 && v <= 1638,
    hlines = is.numeric(v) && length(v) <= 10000L && all(v == floor(v) & v >= 1 & v <= 10000),
    hlines_style = is.character(v) && all(v %in% stata_ad_border_styles),
    hrend_style = is.character(v) && one && v %in% stata_ad_border_styles,
    hrend_width = whole(4, 75),
    FALSE)
  if (!isTRUE(ok)) return(NULL)
  e$value <- stats::setNames(list(v), name)
  e
}
# the saved defaults in `file`: none when there is no file or it cannot be
# read; a line that is not an option asdocx can use is passed over
stata_ad_defaults_read <- function(file) {
  if (is.na(file) || !file.exists(file)) return(list())
  lines <- tryCatch(readLines(file, warn = FALSE, encoding = "UTF-8"), error = function(e) character(0))
  out <- list()
  for (l in utils::head(lines, 500L)) {
    if (!nzchar(stata_ad_trim(l)) || startsWith(stata_ad_trim(l), "#")) next
    e <- stata_ad_defaults_entry(vapply(strsplit(l, "\t", fixed = TRUE)[[1]], stata_ad_unesc, "", USE.NAMES = FALSE))
    if (!is.null(e)) out <- c(Filter(function(s) !identical(s$key, e$key), out), list(e))
  }
  out
}
# the saved defaults' values by R name, read at the first asdocx line
stata_ad_defaults_values <- function() {
  if (is.null(stata_ad$defaults)) stata_ad$defaults <- stata_ad_defaults_read(stata_ad_defaults_file())
  v <- list()
  for (e in stata_ad$defaults) for (n in names(e$value)) v[n] <- list(e$value[[n]])
  v
}
# `asdocx setdefaults, options` (`entries`: list(key, shown, value) each),
# bare (shows them) or `clear`
stata_ad_setdefaults <- function(entries = list(), clear = FALSE) {
  file <- stata_ad_defaults_file()
  if (clear) {
    if (!is.na(file) && file.exists(file) && !isTRUE(suppressWarnings(file.remove(file)))) {
      stop(sprintf("file %s could not be removed (Stata: r(603))", file), call. = FALSE)
    }
    stata_ad$defaults <- list()
    cat("(asdocx defaults cleared; the built-in values apply)\n")
    return(invisible(NULL))
  }
  # new values replace saved ones with the same name
  saved <- stata_ad_defaults_read(file)
  for (e in entries) saved <- c(Filter(function(s) !identical(s$key, e$key), saved), list(e))
  line <- paste(vapply(saved, function(s) s$shown, ""), collapse = " ")
  if (!length(entries)) {
    cat(if (nzchar(line)) paste0("asdocx defaults: ", line) else "(no asdocx defaults saved)", "\n", sep = "")
    return(invisible(NULL))
  }
  if (is.na(file)) {
    cat("(no settings folder here; asdocx defaults kept for this session: ", line, ")\n", sep = "")
  } else {
    body <- c("# RCraft: asdocx defaults, written by `asdocx setdefaults`", vapply(saved, stata_ad_defaults_line, ""))
    ok <- tryCatch({
      dir.create(dirname(file), showWarnings = FALSE, recursive = TRUE)
      writeBin(charToRaw(enc2utf8(paste0(paste(body, collapse = "\n"), "\n"))), file)
      TRUE
    }, error = function(e) conditionMessage(e), warning = function(w) conditionMessage(w))
    if (!isTRUE(ok)) stop(sprintf("file %s could not be written (%s) (Stata: r(603))", file, ok), call. = FALSE)
    cat("(asdocx defaults saved: ", line, ")\n", sep = "")
  }
  # they apply from the next asdocx line on, under this session's options
  stata_ad$defaults <- saved
  invisible(NULL)
}
# `asdocx resetfmt`: the session's options go, and the saved defaults are
# read again at the next asdocx line
stata_ad_resetfmt <- function() {
  stata_ad$sticky <- list()
  stata_ad$defaults <- NULL
  cat("(asdocx options reset to the saved defaults)\n")
  invisible(NULL)
}
# `asdocx collect on|off`: asdoc lines print nothing while on, for loops
stata_ad_collect <- function(on) {
  stata_ad$collect <- isTRUE(on)
  invisible(NULL)
}
# `asdoc, text(...)`
# (P2C.17f) a line's text, a heading (style 1-9) or the document's title
# (style 0), then with `linebreak` an empty paragraph (StatCraft's P5.6d)
stata_ad_text_blocks <- function(text, size, style = NULL, linebreak = FALSE) {
  out <- list()
  if (!is.null(text)) out[[1L]] <- stata_ad_paragraph(stata_ad_runs(text), size = size, style = style)
  if (isTRUE(linebreak)) out[[length(out) + 1L]] <- stata_ad_paragraph(list())
  out
}
stata_ad_text_line <- function(asdocx, save = NULL, replace = FALSE, text = NULL, fs = NULL, font = NULL,
                               style = NULL, linebreak = FALSE, dec = NULL, tzok = NULL, look = NULL,
                               dect = NULL, num = NULL) {
  o <- stata_ad_lasting(asdocx, list(fs = fs, font = font, dec = dec, tzok = tzok, dect = dect))
  stata_ad$nf <- stata_ad_numfmt(stata_ad_num_lasting(asdocx, num))
  look <- stata_ad_look(asdocx, look)
  blocks <- stata_ad_text_blocks(text, o$fs, style, linebreak)
  stata_ad_add(asdocx, save, replace, blocks, o$font, look = look)
}

# ---- tables of data (P2C.17b): a port of StatCraft's tables.rs and
# stats.rs (statcraft@17188c5). The numbers are R's, from the data and
# from what the command left in stata_r; they are shown by StatCraft's
# rules, so the cells are the same text.

# a number to `dec` places, trailing zeros dropped unless tzok; missing "."
stata_ad_number <- function(x, dec, tzok) {
  if (length(x) != 1 || is.na(x) || !is.finite(x)) return(".")
  s <- sprintf(paste0("%.", dec, "f"), x)
  if (!tzok && grepl(".", s, fixed = TRUE)) {
    s <- sub("0+$", "", s)
    s <- sub("\\.$", "", s)
  }
  if (s == "-0") s <- "0"
  s
}
stata_ad_count <- function(x) if (length(x) != 1 || is.na(x)) "." else if (!is.finite(x)) "0" else sprintf("%.0f", stata_ad_round(x))

# ---- number rules (P2C.17e): a port of StatCraft's numfmt.rs and of its
# display formats (statcraft@17188c5, P5.6c). A table's numbers go into
# their cells as marks, the value and the places it would get; when the
# table is done each mark becomes text by the rules of the column it is in
# (`c#_dec()`, `c#_tzok`, `c#_disfmt()`; column 1 is the row names) and
# `format(%fmt)`. `fixed` marks `dect()` places, which `format()` leaves
# alone. Marks never reach a file or the screen.
stata_ad_mark <- function(x, dec, tzok, fixed = FALSE) {
  x <- if (length(x) != 1 || !is.numeric(x) || is.na(x)) NaN else as.numeric(x)
  paste0("\ue000", if (fixed) "k" else "g", dec, ",", if (isTRUE(tzok)) 1L else 0L, ",", sprintf("%.17g", x), "\ue001")
}
stata_ad_cnum <- function(x, cx) stata_ad_mark(x, cx$dec, cx$tzok)
# a t value, p value or standard error: exactly dect() places when given
stata_ad_tnum <- function(x, cx, dec, tzok) {
  if (is.null(cx$dect)) stata_ad_mark(x, dec, tzok) else stata_ad_mark(x, cx$dect, TRUE, TRUE)
}
# the rules of a line from its options (typed, and under asdocx lasting):
# format(%fmt) and the c#_ options, by name (c3_dec = 2, c5_tzok = TRUE,
# c4_disfmt = "%9.4e"); list(format, cols), cols keyed by column number
stata_ad_numfmt <- function(num) {
  nf <- list(format = NULL, cols = list())
  for (i in seq_along(num)) {
    n <- names(num)[i]
    v <- num[[i]]
    if (is.null(v) || anyNA(v)) next
    if (n == "format") {
      nf$format <- v
      next
    }
    m <- regmatches(n, regexec("^c([0-9]+)_(dec|tzok|disfmt)$", n))[[1]]
    if (length(m) != 3) next
    k <- as.character(as.integer(m[2]))
    c <- nf$cols[[k]]
    if (is.null(c)) c <- list(dec = NULL, tzok = FALSE, disfmt = NULL)
    if (m[3] == "dec") c$dec <- v else if (m[3] == "tzok") c$tzok <- TRUE else c$disfmt <- v
    nf$cols[[k]] <- c
  }
  nf
}
# later rules win, column by column (a nested or wide table's later models)
stata_ad_numfmt_merged <- function(old, new) {
  out <- old
  if (!is.null(new$format)) out$format <- new$format
  for (k in names(new$cols)) {
    c <- new$cols[[k]]
    slot <- out$cols[[k]]
    if (is.null(slot)) slot <- list(dec = NULL, tzok = FALSE, disfmt = NULL)
    if (!is.null(c$dec)) slot$dec <- c$dec
    if (isTRUE(c$tzok)) slot$tzok <- TRUE
    if (!is.null(c$disfmt)) slot$disfmt <- c$disfmt
    out$cols[[k]] <- slot
  }
  out
}
stata_ad_nf_show <- function(nf, col, x, dec, tzok, fixed) {
  c <- nf$cols[[as.character(col)]]
  fmt <- if (!is.null(c$disfmt)) c$disfmt else if (fixed || (!is.null(c) && (!is.null(c$dec) || isTRUE(c$tzok)))) NULL else nf$format
  f <- if (is.null(fmt)) NULL else stata_ad_fmt_parse(fmt)
  if (!is.null(f)) {
    if (is.na(x) || !is.finite(x)) return(".")
    return(stata_ad_trim(stata_ad_fmt(f, x)))
  }
  if (!is.null(c$dec)) dec <- c$dec
  stata_ad_number(x, dec, tzok || isTRUE(c$tzok))
}
# a cell's text in column `col`, its marks replaced
stata_ad_nf_cell <- function(nf, col, text) {
  if (!grepl("\ue000", text, fixed = TRUE)) return(text)
  pieces <- strsplit(paste0(text, "\ue000"), "\ue000", fixed = TRUE)[[1]]
  out <- pieces[1]
  for (p in pieces[-1]) {
    # a broken mark: its marker dropped rather than shown
    if (!grepl("\ue001", p, fixed = TRUE)) {
      out <- paste0(out, p)
      next
    }
    halves <- strsplit(paste0(p, "\ue001"), "\ue001", fixed = TRUE)[[1]]
    body <- halves[1]
    parts <- strsplit(substring(body, 2), ",", fixed = TRUE)[[1]]
    dec <- suppressWarnings(as.integer(parts[1]))
    if (is.na(dec)) dec <- 3L
    x <- suppressWarnings(as.numeric(parts[3]))
    out <- paste0(out, stata_ad_nf_show(nf, col, x, min(dec, 20L), identical(parts[2], "1"), startsWith(body, "k")),
                  paste(halves[-1], collapse = "\ue001"))
  }
  out
}
stata_ad_nf_table <- function(nf, t) {
  for (i in seq_along(t$rows)) {
    col <- 1
    for (j in seq_along(t$rows[[i]]$cells)) {
      cl <- t$rows[[i]]$cells[[j]]
      t$rows[[i]]$cells[[j]]$text <- stata_ad_nf_cell(nf, col, cl$text)
      col <- col + max(cl$span, 1)
    }
  }
  t
}
stata_ad_nf_doc <- function(nf, doc) {
  for (k in seq_along(doc$blocks)) {
    if (identical(doc$blocks[[k]]$type, "t")) doc$blocks[[k]] <- stata_ad_nf_table(nf, doc$blocks[[k]])
  }
  doc
}

# a display format as StatCraft reads it (`Format::parse`), number formats
# only: list(left, zero, width, dec, kind, commas, european), else NULL
stata_ad_fmt_parse <- function(text) {
  m <- regmatches(text, regexec("^%(-?)([0-9]+)([.,])([0-9]+)(gc|fc|g|f|e)$", text))[[1]]
  if (length(m) != 6) return(NULL)
  width <- suppressWarnings(as.numeric(m[3]))
  dec <- suppressWarnings(as.numeric(m[5]))
  if (is.na(width) || width == 0 || width > 2045 || is.na(dec)) return(NULL)
  if (dec >= max(width, 1) && dec > 0) return(NULL)
  list(left = m[2] == "-", zero = startsWith(m[3], "0") && nchar(m[3]) > 1, width = width, dec = dec,
       kind = substr(m[6], 1, 1), commas = nchar(m[6]) == 2, european = m[4] == ",")
}
# x rounded to `digits` places ("f") or mantissa places ("e") as Rust and
# C print it, but an exact half away from zero (StatCraft's fixed_away and
# exp_away): the half is found from the double itself, ax = m * 2^k
stata_ad_away <- function(kind, digits, ax) {
  out <- sprintf(paste0("%.", digits, kind), ax)
  if (ax == 0 || !is.finite(ax) || ax < 2^-1000) return(out)
  k <- floor(log2(ax)) - 52
  while (ax / 2^k >= 2^53) k <- k + 1
  while (ax / 2^k < 2^52) k <- k - 1
  m <- ax / 2^k
  q <- if (kind == "e") digits - as.integer(sub("^.*e", "", sprintf("%.16e", ax))) else digits
  half <- if (q >= 0) {
    t <- -(k + 1 + q)
    v <- 0
    while (t >= 0 && v <= t && m %% 2 == 0) {
      m <- m / 2
      v <- v + 1
    }
    t >= 0 && v == t
  } else {
    p <- -q
    p <= 22 && ax == floor(ax) && (2 * ax) %% 10^p == 0 && ((2 * ax) / 10^p) %% 2 == 1
  }
  if (half) sprintf(paste0("%.", digits, kind), ax + 2^k) else out
}
stata_ad_dexp <- function(a) as.integer(sub("^.*e", "", sprintf("%.16e", a)))
stata_ad_exp_dec <- function(width) max(width - 7, 0)
stata_ad_exp_text <- function(v, dec) {
  raw <- stata_ad_away("e", dec, abs(v))
  e <- as.integer(sub("^.*e", "", raw))
  paste0(if (v < 0) "-" else " ", sub("e.*$", "", raw), "e", if (e < 0) "-" else "+", sprintf("%02d", abs(e)))
}
stata_ad_group3 <- function(digits) {
  n <- nchar(digits)
  if (n <= 3) return(digits)
  ch <- strsplit(digits, "")[[1]]
  paste0(vapply(seq_len(n), function(i) if (i > 1 && (n - i + 1) %% 3 == 0) paste0(",", ch[i]) else ch[i], ""), collapse = "")
}
stata_ad_signed <- function(neg, body) if (neg) paste0("-", body) else body
stata_ad_fmt_fixed <- function(v, width, dec, commas) {
  plain <- sprintf(paste0("%.", dec, "f"), abs(v))
  if (commas) {
    int <- sub("\\..*$", "", plain)
    grouped <- stata_ad_signed(v < 0, paste0(stata_ad_group3(int), substring(plain, nchar(int) + 1)))
    if (nchar(grouped) <= width) return(grouped)
  }
  text <- stata_ad_signed(v < 0, plain)
  fd <- if (dec == 0) max(stata_ad_exp_dec(width), 1) else min(dec, max(stata_ad_exp_dec(width), 1))
  fallback <- stata_ad_exp_text(v, fd)
  if (nchar(text) > max(width, nchar(fallback))) fallback else text
}
stata_ad_strip <- function(text) {
  if (grepl(".", text, fixed = TRUE)) text <- sub("\\.$", "", sub("0+$", "", text))
  if (startsWith(text, "0.")) text <- substring(text, 2)
  text
}
stata_ad_fmt_general <- function(v, width, dec, commas) {
  if (v == 0) return("0")
  avail <- max(width - 1, 1)
  a <- abs(v)
  if (dec > 0) {
    sig <- max(dec, 2)
    if (a < 1) {
      e <- stata_ad_dexp(a)
      if (e < -5) return(stata_ad_exp_text(v, sig - 1))
      places <- min(max(sig - 1 - e, 0), max(avail - 1, 0))
      return(stata_ad_signed(v < 0, stata_ad_strip(stata_ad_away("f", places, a))))
    }
    int_len <- nchar(sprintf("%.0f", trunc(a)))
    if (int_len + 1 > avail) return(stata_ad_exp_text(v, sig - 1))
    total <- max(sig, int_len)
    text <- stata_ad_away("f", total - int_len, a)
    rounded <- nchar(sub("\\..*$", "", text))
    if (rounded > total || rounded + 1 > avail) return(stata_ad_exp_text(v, 1))
    return(stata_ad_signed(v < 0, stata_ad_strip(text)))
  }
  large <- function(cm) {
    iw <- function(digits) if (cm) nchar(digits) + max(nchar(digits) - 1, 0) %/% 3 else nchar(digits)
    int_len <- iw(sprintf("%.0f", trunc(a)))
    for (i in 1:3) {
      if (int_len + 1 > avail) return(NULL)
      text <- stata_ad_away("f", avail - 1 - int_len, a)
      int <- sub("\\..*$", "", text)
      frac <- if (grepl(".", text, fixed = TRUE)) sub("^[^.]*\\.", "", text) else ""
      if (iw(int) != int_len) {
        int_len <- iw(int)
        next
      }
      if (cm) int <- stata_ad_group3(int)
      frac <- sub("0+$", "", frac)
      return(if (nzchar(frac)) paste0(int, ".", frac) else int)
    }
    NULL
  }
  body <- NULL
  if (a < 1) {
    decimals <- max(avail - 1, 0)
    text <- stata_ad_away("f", decimals, a)
    if (startsWith(text, "0.") && grepl("[1-9]", substring(text, 3))) {
      zeros <- max(-stata_ad_dexp(a) - 1, 0)
      if (max(decimals - zeros, 0) >= 1 + max(stata_ad_exp_dec(width), 1)) body <- paste0(".", sub("0+$", "", substring(text, 3)))
    }
    if (is.null(body) && startsWith(text, "0")) {
      long <- as.integer(abs(stata_ad_dexp(a)) >= 100)
      return(stata_ad_exp_text(v, max(stata_ad_exp_dec(width) - long, 1)))
    }
  }
  if (is.null(body) && commas) body <- large(TRUE)
  if (is.null(body)) body <- large(FALSE)
  if (is.null(body)) {
    long <- as.integer(abs(stata_ad_dexp(a)) >= 100)
    return(stata_ad_exp_text(v, max(stata_ad_exp_dec(width) - long, 1)))
  }
  stata_ad_signed(v < 0, body)
}
# a number in a display format, as StatCraft's NumberFormat::render (the
# caller trims it)
stata_ad_fmt <- function(f, v) {
  body <- switch(f$kind,
    g = stata_ad_fmt_general(v, f$width, f$dec, f$commas),
    f = stata_ad_fmt_fixed(v, f$width, f$dec, f$commas),
    stata_ad_exp_text(v, min(f$dec, stata_ad_exp_dec(f$width))))
  if (f$european) body <- chartr(".,", ",.", body)
  if (f$left) body <- sub("^ +", "", body)
  n <- nchar(body)
  if (n >= f$width) return(body)
  if (f$zero && !f$left) {
    zeros <- strrep("0", f$width - n)
    return(if (startsWith(body, "-")) paste0("-", zeros, substring(body, 2)) else paste0(zeros, body))
  }
  if (f$left) paste0(body, strrep(" ", f$width - n)) else paste0(strrep(" ", f$width - n), body)
}
# a number as Rust's f64 parse reads it: list(ok, value)
stata_ad_parse <- function(s) {
  if (grepl("^[+-]?(inf|infinity|nan)$", s, ignore.case = TRUE)) {
    v <- if (grepl("nan", s, ignore.case = TRUE)) NaN else if (startsWith(s, "-")) -Inf else Inf
    return(list(ok = TRUE, value = v))
  }
  if (grepl("^[+-]?([0-9]+\\.?[0-9]*|\\.[0-9]+)([eE][+-]?[0-9]+)?$", s)) {
    return(list(ok = TRUE, value = as.numeric(s)))
  }
  list(ok = FALSE, value = NA_real_)
}

# a column's values without classes or labels
stata_ad_col <- function(d, v) {
  x <- d[[v]]
  if (is.null(x)) stop(sprintf("variable %s not found (Stata: r(111))", v), call. = FALSE)
  if (is.factor(x)) x <- as.character(x)
  u <- unclass(x)
  attributes(u) <- NULL
  if (is.character(u)) u[is.na(u)] <- ""
  u
}
stata_ad_is_num <- function(d, v) is.numeric(stata_ad_col(d, v)) || is.logical(stata_ad_col(d, v))
stata_ad_values <- function(d, v, rows) {
  x <- stata_ad_col(d, v)
  if (!(is.numeric(x) || is.logical(x))) return(numeric(0))
  x <- as.numeric(x[rows])
  x[!is.na(x)]
}
# a value as a level's name: its value label, "." when missing, else the
# number to six places
stata_ad_level_text <- function(col, u) {
  if (is.character(u)) return(u)
  if (is.na(u)) return(".")
  l <- attr(col, "labels")
  if (!is.null(l) && u == trunc(u) && any(l == u)) return(names(l)[match(u, l)])
  stata_ad_number(u, 6, FALSE)
}
stata_ad_sort_levels <- function(u) {
  u <- unique(u)
  if (is.character(u)) sort(u, method = "radix") else sort(u, na.last = TRUE, method = "radix")
}
stata_ad_same <- function(u, l) if (is.na(l)) is.na(u) else !is.na(u) & u == l
# the rows of each group of variable v, in order, named "v = level"
stata_ad_groups <- function(d, v, rows) {
  col <- d[[v]]
  u <- stata_ad_col(d, v)[rows]
  lapply(stata_ad_sort_levels(u), function(l) {
    list(label = paste(v, "=", stata_ad_level_text(col, l)), rows = rows[stata_ad_same(u, l)])
  })
}
# "g = Low" gives "Low"
stata_ad_group_value <- function(label) {
  k <- gregexpr(" = ", label, fixed = TRUE)[[1]]
  if (k[1] < 0) return(stata_ad_trim(label))
  stata_ad_trim(substring(label, max(k) + 3))
}
# a variable's name in a table: its label with `label`, shortened by abb()
stata_ad_name <- function(d, v, cx) {
  if (isTRUE(cx$label)) {
    l <- attr(d[[v]], "label")
    if (is.character(l) && length(l) == 1 && !is.na(l) && nzchar(l)) return(l)
  }
  if (!is.null(cx$abb) && cx$abb > 0 && stata_ad_nchar(v) > cx$abb) return(paste(stata_ad_chars(v)[seq_len(cx$abb)], collapse = ""))
  v
}
stata_ad_numeric_vars <- function(d, vars) vars[vapply(vars, function(v) stata_ad_is_num(d, v), TRUE)]
stata_ad_named <- function(name, values) stata_ad_row(c(list(stata_ad_cell(name, "left")), lapply(unname(values), stata_ad_cell)))
stata_ad_new_table <- function(title, header, kind) {
  t <- stata_ad_table(stata_ad_runs(title), header)
  t$kind <- kind
  t
}

# summary statistics as summarize, detail computes them
stata_ad_stats <- function(v) {
  v <- sort(v)
  n <- length(v)
  s <- sum(v)
  mean <- if (n > 0) s / n else NaN
  m2 <- sum((v - mean)^2)
  m3 <- sum((v - mean)^3)
  m4 <- sum((v - mean)^4)
  list(n = n, mean = mean, sd = if (n > 1) sqrt(m2 / (n - 1)) else NaN,
       min = if (n) v[1] else NaN, max = if (n) v[n] else NaN, sum = s,
       skew = (m3 / n) / (m2 / n)^1.5, kurt = (m4 / n) / ((m2 / n) * (m2 / n)), sorted = v)
}
stata_ad_pct <- function(s, p) {
  n <- length(s$sorted)
  if (!n) return(NaN)
  at <- n * p / 100
  i <- max(floor(at), 0)
  get <- function(k) s$sorted[max(min(k, n), 1)]
  if (abs(at - floor(at)) < 1e-12) {
    if (i == 0) return(get(1))
    if (i >= n) return(get(n))
    (get(i) + get(i + 1)) / 2
  } else get(i + 1)
}
stata_ad_stat <- function(s, key) {
  switch(key, n = , count = , obs = s$n, mean = s$mean, sd = s$sd, semean = , se = s$sd / sqrt(s$n),
         sum = s$sum, range = s$max - s$min, min = s$min, max = s$max, var = , variance = s$sd * s$sd,
         cv = s$sd / s$mean, skewness = , skew = s$skew, kurtosis = , kurt = s$kurt,
         iqr = stata_ad_pct(s, 75) - stata_ad_pct(s, 25), median = , p50 = stata_ad_pct(s, 50),
         tstat = s$mean / (s$sd / sqrt(s$n)), {
           p <- if (startsWith(key, "p")) stata_ad_parse(substring(key, 2)) else list(ok = FALSE)
           if (isTRUE(p$ok)) stata_ad_pct(s, p$value) else NaN
         })
}
stata_ad_stat_heading <- function(k) {
  switch(k, n = , count = , obs = "Obs", mean = "Mean", sd = "Std. Dev.", semean = , se = "Std. Err.",
         sum = "Sum", range = "Range", min = "Min", max = "Max", var = , variance = "Variance", cv = "CV",
         skewness = , skew = "Skew.", kurtosis = , kurt = "Kurt.", iqr = "IQR", median = , p50 = "Median",
         tstat = "t-stat", k)
}
stata_ad_stat_cell <- function(s, k, cx) {
  x <- stata_ad_stat(s, if (k == "count") "n" else k)
  if (k %in% c("n", "count", "obs")) stata_ad_count(x) else stata_ad_cnum(x, cx)
}

stata_ad_t_summarize <- function(d, rows, vars, keys, detail, by, cx) {
  if (is.null(rows)) rows <- seq_len(nrow(d))
  vars <- stata_ad_numeric_vars(d, vars)
  if (is.null(keys)) {
    keys <- if (detail) c("n", "mean", "sd", "min", "max", "p1", "p99", "skewness", "kurtosis") else c("n", "mean", "sd", "min", "max")
  }
  t <- stata_ad_new_table("Descriptive Statistics", 1L, "summarize")
  out <- list(stata_ad_row(c(list(stata_ad_cell("Variable", "left")), lapply(keys, function(k) stata_ad_cell(stata_ad_stat_heading(k))))))
  groups <- if (is.null(by)) list(list(label = "", rows = rows)) else stata_ad_groups(d, by, rows)
  for (g in groups) {
    if (nzchar(g$label)) out[[length(out) + 1L]] <- stata_ad_row(list(stata_ad_cell(g$label, "left", length(keys) + 1L)))
    for (v in vars) {
      s <- stata_ad_stats(stata_ad_values(d, v, g$rows))
      cells <- vapply(keys, function(k) {
        x <- stata_ad_stat(s, k)
        if (k %in% c("n", "count", "obs")) stata_ad_count(x) else stata_ad_cnum(x, cx)
      }, "")
      out[[length(out) + 1L]] <- stata_ad_named(stata_ad_name(d, v, cx), cells)
    }
  }
  t$rows <- out
  t
}

# variables down the side and statistics across when there are no more
# statistics than variables (or with by()), the other way round otherwise
stata_ad_t_tabstat <- function(d, rows, vars, stats, by, by_text, cx) {
  if (is.null(rows)) rows <- seq_len(nrow(d))
  vars <- stata_ad_numeric_vars(d, vars)
  value <- function(rs, v, k) stata_ad_stat_cell(stata_ad_stats(stata_ad_values(d, v, rs)), k, cx)
  stat_name <- function(k) if (k %in% c("n", "count")) "N" else if (k == "tstat") "t-stat" else stata_ad_stat_heading(k)
  t <- stata_ad_new_table("Summary statistics", 1L, "tabstat")
  groups <- if (!is.null(by)) c(stata_ad_groups(d, by, rows), list(list(label = "Total", rows = rows))) else list(list(label = "", rows = rows))
  names <- vapply(vars, function(v) stata_ad_name(d, v, cx), "")
  out <- list()
  add <- function(r) out[[length(out) + 1L]] <<- r
  if (!is.null(by) && length(stats) == 1) {
    add(stata_ad_row(c(list(stata_ad_cell(by_text, "left")), lapply(unname(names), stata_ad_cell))))
    for (g in groups) add(stata_ad_named(stata_ad_group_value(g$label), vapply(vars, function(v) value(g$rows, v, stats[1]), "")))
  } else if (length(stats) <= length(vars) || !is.null(by)) {
    add(stata_ad_row(c(list(stata_ad_cell("Variable", "left")), lapply(stats, function(k) stata_ad_cell(stat_name(k))))))
    for (g in groups) {
      if (nzchar(g$label)) add(stata_ad_row(list(stata_ad_cell(g$label, "left", length(stats) + 1L))))
      for (v in vars) add(stata_ad_named(names[[v]], vapply(stats, function(k) value(g$rows, v, k), "")))
    }
  } else {
    add(stata_ad_row(c(list(stata_ad_cell("Stats", "left")), lapply(unname(names), stata_ad_cell))))
    for (k in stats) add(stata_ad_named(stat_name(k), vapply(vars, function(v) value(rows, v, k), "")))
  }
  t$rows <- out
  t
}

# correlations: casewise (correlate) or pairwise (pwcorr), with star()
# and sig as pwcorr takes them
stata_ad_t_correlate <- function(d, rows, vars, pairwise, star, sig, nonum, cx) {
  if (is.null(rows)) rows <- seq_len(nrow(d))
  vars <- stata_ad_numeric_vars(d, vars)
  cols <- lapply(vars, function(v) as.numeric(stata_ad_col(d, v))[rows])
  complete <- Reduce(`&`, lapply(cols, function(x) !is.na(x)), rep(TRUE, length(rows)))
  r_of <- function(a, b) {
    ok <- !is.na(a) & !is.na(b) & (pairwise | complete)
    x <- a[ok]
    y <- b[ok]
    n <- length(x)
    mx <- sum(x) / n
    my <- sum(y) / n
    list(r = sum((x - mx) * (y - my)) / sqrt(sum((x - mx)^2) * sum((y - my)^2)), n = n)
  }
  t <- stata_ad_new_table("Matrix of correlations", 1L, "correlate")
  names <- vapply(vars, function(v) stata_ad_name(d, v, cx), "")
  heads <- if (nonum) unname(names) else paste0("(", seq_along(vars), ")")
  out <- list(stata_ad_row(c(list(stata_ad_cell("Variables", "left")), lapply(heads, stata_ad_cell))))
  any_star <- FALSE
  for (i in seq_along(cols)) {
    cells <- character(0)
    sigs <- character(0)
    for (j in seq_along(cols)) {
      if (j > i) {
        cells <- c(cells, "")
        sigs <- c(sigs, "")
        next
      }
      rn <- r_of(cols[[i]], cols[[j]])
      p <- if (i == j || rn$n < 3) NaN else {
        tt <- rn$r * sqrt((rn$n - 2) / (1 - rn$r * rn$r))
        2 * stats::pt(abs(tt), rn$n - 2, lower.tail = FALSE)
      }
      text <- stata_ad_mark(rn$r, cx$dec, TRUE)
      if (!is.null(star) && is.finite(p) && p <= star) {
        text <- paste0(text, "*")
        any_star <- TRUE
      }
      cells <- c(cells, text)
      sigs <- c(sigs, if (i == j || !is.finite(p)) "" else paste0("(", stata_ad_tnum(p, cx, cx$dec, TRUE), ")"))
    }
    out[[length(out) + 1L]] <- stata_ad_named(if (nonum) names[[i]] else paste0("(", i, ") ", names[[i]]), cells)
    if (sig && any(nzchar(sigs))) out[[length(out) + 1L]] <- stata_ad_named("", sigs)
  }
  t$rows <- out
  if (any_star && !is.null(star)) t$notes <- c(t$notes, sprintf("* shows significance at the %s level", stata_ad_number(star, 3, FALSE)))
  if (sig) t$notes <- c(t$notes, "p-values are in parentheses")
  t
}

# tabulate: one-way tables (one per variable for tab1), or two-way
stata_ad_t_tabulate <- function(d, rows, vars, missing, nocf, each) {
  if (is.null(rows)) rows <- seq_len(nrow(d))
  keep <- function(u) missing | (if (is.character(u)) nzchar(u) else !is.na(u))
  one_way <- function(v) {
    col <- d[[v]]
    u <- stata_ad_col(d, v)[rows]
    used <- u[keep(u)]
    n <- length(used)
    l <- attr(col, "label")
    heading <- if (is.character(l) && length(l) == 1 && !is.na(l) && nzchar(l)) l else v
    t <- stata_ad_new_table(heading, 1L, "tabulate")
    out <- list(stata_ad_row(c(list(stata_ad_cell(v, "left")), lapply(c("Freq.", "Percent", if (!nocf) "Cum."), stata_ad_cell))))
    cum <- 0
    for (lv in stata_ad_sort_levels(used)) {
      k <- sum(stata_ad_same(used, lv))
      cum <- cum + k
      cells <- c(sprintf("%d", as.integer(k)), stata_ad_mark(100 * k / n, 2, TRUE))
      if (!nocf) cells <- c(cells, stata_ad_mark(100 * cum / n, 2, TRUE))
      out[[length(out) + 1L]] <- stata_ad_named(stata_ad_level_text(col, lv), cells)
    }
    out[[length(out)]]$rule_below <- TRUE
    out[[length(out) + 1L]] <- stata_ad_named("Total", c(sprintf("%d", as.integer(n)), "100.00", if (!nocf) ""))
    t$rows <- out
    t
  }
  if (each || length(vars) == 1) return(lapply(vars, one_way))
  if (length(vars) < 2) stop("varlist required (Stata: r(100))", call. = FALSE)
  rv <- vars[1]
  cv <- vars[2]
  rcol <- d[[rv]]
  ccol <- d[[cv]]
  ur <- stata_ad_col(d, rv)[rows]
  uc <- stata_ad_col(d, cv)[rows]
  ok <- keep(ur) & keep(uc)
  ur <- ur[ok]
  uc <- uc[ok]
  rl <- stata_ad_sort_levels(ur)
  cl <- stata_ad_sort_levels(uc)
  t <- stata_ad_new_table(paste(rv, "by", cv), 2L, "tabulate2")
  out <- list(stata_ad_row(list(stata_ad_cell("", "left"), stata_ad_cell(cv, "center", max(length(cl), 1L)), stata_ad_cell(""))),
              stata_ad_row(c(list(stata_ad_cell(rv, "left")), lapply(c(vapply(cl, function(l) stata_ad_level_text(ccol, l), ""), "Total"), stata_ad_cell))))
  totals <- rep(0L, length(cl))
  for (a in rl) {
    ra <- stata_ad_same(ur, a)
    ks <- vapply(cl, function(b) sum(ra & stata_ad_same(uc, b)), 0L)
    totals <- totals + ks
    out[[length(out) + 1L]] <- stata_ad_named(stata_ad_level_text(rcol, a), c(sprintf("%d", ks), sprintf("%d", sum(ks))))
  }
  out[[length(out)]]$rule_below <- TRUE
  out[[length(out) + 1L]] <- stata_ad_named("Total", c(sprintf("%d", as.integer(totals)), sprintf("%d", length(ur))))
  t$rows <- out
  list(t)
}

# ttest from what it left in r()
stata_ad_t_ttest <- function(r, label, keys, cx) {
  get <- function(n) {
    x <- r[[n]]
    if (is.null(x) || length(x) != 1 || !is.numeric(x)) NaN else as.numeric(x)
  }
  two <- is.finite(get("N_2"))
  if (is.null(keys)) keys <- if (two) c("obs", "mean", "dif", "se", "t", "p") else c("obs", "mean", "se", "t", "p")
  head <- character(0)
  cells <- character(0)
  put <- function(h, v) {
    head <<- c(head, h)
    cells <<- c(cells, v)
  }
  for (k in keys) {
    if (k %in% c("obs", "n")) {
      if (two) put(c("Obs1", "Obs2"), c(stata_ad_count(get("N_1")), stata_ad_count(get("N_2")))) else put("Obs", stata_ad_count(get("N_1")))
    } else if (k == "mean") {
      if (two) put(c("Mean1", "Mean2"), c(stata_ad_cnum(get("mu_1"), cx), stata_ad_cnum(get("mu_2"), cx))) else put("Mean", stata_ad_cnum(get("mu_1"), cx))
    } else if (k == "dif") {
      put("dif", stata_ad_cnum(get("mu_1") - get("mu_2"), cx))
    } else if (k == "se") {
      put("St Err", stata_ad_cnum(get("se"), cx))
    } else if (k == "sd") {
      if (two) put(c("SD1", "SD2"), c(stata_ad_cnum(get("sd_1"), cx), stata_ad_cnum(get("sd_2"), cx))) else put("SD", stata_ad_cnum(get("sd_1"), cx))
    } else if (k == "df") {
      put("df", stata_ad_cnum(get("df_t"), cx))
    } else if (k == "t") {
      put("t value", stata_ad_tnum(get("t"), cx, cx$dec, cx$tzok))
    } else if (k == "p") {
      put("p value", stata_ad_tnum(get("p"), cx, cx$dec, cx$tzok))
    }
  }
  t <- stata_ad_new_table(if (two) "Two-sample t test" else "One-sample t test", 1L, paste0("ttest:", paste(keys, collapse = " ")))
  t$rows <- list(stata_ad_row(c(list(stata_ad_cell("Variable", "left")), lapply(head, stata_ad_cell))), stata_ad_named(label, cells))
  t
}

# list: the rows as numbered in the data, value labels shown
stata_ad_t_list <- function(d, rows, vars, cx) {
  if (is.null(rows)) rows <- seq_len(nrow(d))
  t <- stata_ad_new_table("Data", 1L, "list")
  out <- list(stata_ad_row(c(list(stata_ad_cell("")), lapply(vars, stata_ad_cell))))
  cols <- lapply(vars, function(v) stata_ad_col(d, v))
  for (r in rows) {
    cells <- list(stata_ad_cell(sprintf("%d", as.integer(r)), "left"))
    for (k in seq_along(vars)) {
      col <- d[[vars[k]]]
      u <- cols[[k]][r]
      text <- if (is.character(u)) u else if (!is.null(attr(col, "labels")) || is.na(u) || u == trunc(u)) stata_ad_level_text(col, u) else stata_ad_cnum(u, cx)
      cells[[length(cells) + 1L]] <- stata_ad_cell(text)
    }
    out[[length(out) + 1L]] <- stata_ad_row(cells)
  }
  t$rows <- out
  t
}

# wmat, matrix(name): a matrix, with rnames() and cnames()
stata_ad_t_wmat <- function(m, name, rnames, cnames, cx) {
  m <- as.matrix(m)
  rn <- if (is.null(rnames)) rownames(m) else rnames
  cn <- if (is.null(cnames)) colnames(m) else cnames
  pick <- function(names, k, prefix) if (k <= length(names) && !is.na(names[k])) names[k] else paste0(prefix, k)
  t <- stata_ad_new_table(name, 1L, "wmat")
  out <- list(stata_ad_row(c(list(stata_ad_cell("")), lapply(seq_len(ncol(m)), function(k) stata_ad_cell(pick(cn, k, "c"))))))
  for (r in seq_len(nrow(m))) {
    out[[length(out) + 1L]] <- stata_ad_named(pick(rn, r, "r"), vapply(seq_len(ncol(m)), function(k) stata_ad_cnum(m[r, k], cx), ""))
  }
  t$rows <- out
  t
}

# asdoc's own table rowvar [colvar], contents(): frequencies or the
# statistics named, by group, with row and col totals
stata_ad_t_table <- function(d, rows, rv, cv, items, row_total, col_total, cx) {
  if (is.null(rows)) rows <- seq_len(nrow(d))
  # format(): table's own, every statistic in it (counts stay whole)
  fmt <- if (is.null(cx$format)) NULL else stata_ad_fmt_parse(cx$format)
  cell <- function(rs) {
    vapply(items, function(it) {
      if (it[1] == "freq") return(sprintf("%d", length(rs)))
      s <- stata_ad_stats(stata_ad_values(d, it[2], rs))
      if (is.null(fmt) || it[1] %in% c("n", "count")) return(stata_ad_stat_cell(s, it[1], cx))
      x <- stata_ad_stat(s, it[1])
      if (!is.finite(x)) "." else stata_ad_trim(stata_ad_fmt(fmt, x))
    }, "")
  }
  item_name <- function(it) if (it[1] == "freq") "Freq." else paste0(it[1], "(", it[2], ")")
  row_groups <- stata_ad_groups(d, rv, rows)
  t <- stata_ad_new_table(paste("Table of", rv), 1L, "table")
  out <- list()
  add <- function(r) out[[length(out) + 1L]] <<- r
  if (is.null(cv)) {
    add(stata_ad_row(c(list(stata_ad_cell(rv, "left")), lapply(items, function(it) stata_ad_cell(item_name(it))))))
    for (g in row_groups) add(stata_ad_named(stata_ad_group_value(g$label), cell(g$rows)))
    if (col_total) {
      out[[length(out)]]$rule_below <- TRUE
      add(stata_ad_named("Total", cell(rows)))
    }
  } else {
    col_groups <- stata_ad_groups(d, cv, rows)
    t$header <- 2L
    add(stata_ad_row(list(stata_ad_cell("", "left"), stata_ad_cell(cv, "center", max(length(col_groups) + row_total, 1L)))))
    add(stata_ad_row(c(list(stata_ad_cell(rv, "left")), lapply(c(vapply(col_groups, function(g) stata_ad_group_value(g$label), ""), if (row_total) "Total"), stata_ad_cell))))
    line <- function(name, rs) {
      for (k in seq_along(items)) {
        cells <- vapply(col_groups, function(cg) cell(rs[rs %in% cg$rows])[k], "")
        if (row_total) cells <- c(cells, cell(rs)[k])
        add(stata_ad_named(if (k == 1) name else "", cells))
      }
    }
    for (g in row_groups) line(stata_ad_group_value(g$label), g$rows)
    if (col_total) {
      line("Total", rows)
      at <- max(length(out) - (length(items) + 1), 0) + 1
      if (at <= length(out)) out[[at]]$rule_below <- TRUE
    }
  }
  t$rows <- out
  t
}

# asdoc, row(a, b, c): a row added to the table of rows above, or the
# first row (the headings) of a new one
stata_ad_row_into <- function(doc, spec, title, cx, fs) {
  parts <- strsplit(paste0(spec, ",."), ",", fixed = TRUE)[[1]]
  parts <- parts[-length(parts)]
  cells <- vapply(parts, function(p) {
    p <- stata_ad_trim(p)
    x <- stata_ad_parse(p)
    if (nzchar(p) && x$ok) stata_ad_cnum(x$value, cx) else p
  }, "")
  cells <- unname(cells)
  row <- stata_ad_named(cells[1], cells[-1])
  n <- length(doc$blocks)
  last <- if (n) doc$blocks[[n]] else NULL
  if (!is.null(last) && last$type == "t" && identical(last$kind, "row") && is.null(title)) {
    doc$blocks[[n]]$rows <- c(last$rows, list(row))
    return(doc)
  }
  t <- stata_ad_new_table(if (is.null(title)) "" else title, 1L, "row")
  t$size <- fs
  t$rows <- list(row)
  doc$blocks[[n + 1L]] <- t
  doc
}

# ---- regression tables (P2C.17c): a port of StatCraft's regress.rs and
# fit.rs (statcraft@17188c5). The coefficients come from e(b) and e(V) in
# stata_e, as Stata names them (`b:x1`, `/:lnalpha`); the statistics from
# the scalars beside them.

# a scalar of e(): NULL when e() has none (NA when it holds a missing value)
stata_ad_e_has <- function(e, n) {
  x <- e[[n]]
  if (is.null(x) || length(x) != 1 || !(is.numeric(x) || is.logical(x))) NULL else as.numeric(x)
}
# a scalar e() holds and is not missing
stata_ad_e_num <- function(e, n) {
  x <- stata_ad_e_has(e, n)
  if (is.null(x) || is.na(x)) NULL else x
}
stata_ad_e_text <- function(e, n) {
  x <- e[[n]]
  if (is.character(x) && length(x) == 1 && !is.na(x) && nzchar(x)) x else NULL
}
# "x1, _cons" or "x1 _cons": the words
stata_ad_words <- function(s) {
  if (is.null(s)) return(character(0))
  w <- strsplit(s, "[ ,]")[[1]]
  w[nzchar(w)]
}
# a term's flags: a base level (`1b.g`, not `1bn.g`) and left out (`o.x`)
stata_ad_flags <- function(term) {
  base <- FALSE
  omitted <- FALSE
  for (part in strsplit(term, "#", fixed = TRUE)[[1]]) {
    k <- regexpr(".", part, fixed = TRUE)
    if (k < 1) next
    letters <- sub("^[0-9]*", "", substring(part, 1, k - 1))
    if (grepl("o", letters, fixed = TRUE)) omitted <- TRUE
    if (grepl("b", letters, fixed = TRUE) && !grepl("bn", letters, fixed = TRUE)) base <- TRUE
  }
  c(base = base, omitted = omitted)
}
# e() as it stood before the command ran (fit.rs's `before`): its cmd, b
# and N, to tell whether the command fitted a model
stata_ad_snap <- function() {
  if (!exists("stata_e", envir = globalenv())) return(NULL)
  e <- get("stata_e", envir = globalenv())
  if (!is.list(e)) return(NULL)
  list(cmd = e$cmd, b = e$b, N = e$N)
}
stata_ad_before <- function() {
  stata_ad$was <- stata_ad_snap()
  invisible(NULL)
}
# r() and its matrices
stata_ad_r <- function() if (exists("stata_r", envir = globalenv())) get("stata_r", envir = globalenv()) else list()
stata_ad_r_matrix <- function(name) {
  m <- stata_ad_r()[[name]]
  if (is.null(m) || !is.numeric(m)) NULL else as.matrix(m)
}
# where the coefficients are read from (fit.rs's Source): "e" for e(b)
# and e(V) of a model the command fitted (it left them and changed e(), or
# names itself in e(cmd)), "" for r(b) after margins, "_vs" after
# pwcompare; NULL when the command left none
stata_ad_source <- function(name, was) {
  returned <- function(m) !is.null(stata_ad_r_matrix(m))
  if (name == "margins" && returned("b") && returned("V")) return("")
  if (name == "pwcompare" && returned("b_vs") && returned("V_vs")) return("_vs")
  if (!exists("stata_e", envir = globalenv())) return(NULL)
  e <- get("stata_e", envir = globalenv())
  if (!is.list(e) || is.null(e$b) || is.null(e$V)) return(NULL)
  if (!identical(stata_ad_snap(), was) || identical(e$cmd, name)) "e" else NULL
}
# the coefficients of b and V, with t, p and the interval from `table` (the
# r(table) the command left) when it has them
stata_ad_coefficients <- function(b, V, table, df, level) {
  b <- as.matrix(b)
  V <- as.matrix(V)
  nm <- colnames(b)
  row <- function(name) {
    if (is.null(table)) return(NULL)
    i <- match(name, rownames(table))
    if (is.na(i)) NULL else i
  }
  t_row <- row("t")
  if (is.null(t_row)) t_row <- row("z")
  p_row <- row("pvalue")
  ll_row <- row("ll")
  ul_row <- row("ul")
  alpha <- (100 - level) / 200
  crit <- if (!is.null(df)) stats::qt(alpha, df, lower.tail = FALSE) else stats::qnorm(1 - alpha)
  has_eq <- grepl(":", nm, fixed = TRUE)
  eq <- ifelse(has_eq, sub(":.*$", "", nm), "")
  term <- ifelse(has_eq, sub("^[^:]*:", "", nm), nm)
  many <- length(unique(eq)) > 1
  at <- function(r, j) if (is.null(r)) NULL else as.numeric(table[r, j])
  lapply(seq_along(nm), function(j) {
    coef <- as.numeric(b[1, j])
    v <- as.numeric(V[j, j])
    se <- sqrt(if (is.na(v) || v < 0) 0 else v)
    t <- at(t_row, j)
    if (is.null(t)) t <- coef / se
    p <- at(p_row, j)
    if (is.null(p)) p <- if (!is.null(df)) 2 * stats::pt(abs(t), df, lower.tail = FALSE) else 2 * stats::pnorm(-abs(t))
    ll <- at(ll_row, j)
    if (is.null(ll)) ll <- coef - crit * se
    ul <- at(ul_row, j)
    if (is.null(ul)) ul <- coef + crit * se
    fl <- stata_ad_flags(term[j])
    list(eq = if (many) eq[j] else "", term = term[j], b = coef, se = se, t = t, p = p,
         ll = ll, ul = ul, base = fl[["base"]], omitted = fl[["omitted"]])
  })
}
# the model's coefficients (fit.rs's `read`): from e(b) and e(V) (source
# "e" or NULL), or from r() after margins and pwcompare; with `eform` the
# coefficients and intervals exponentiated
stata_ad_fit <- function(e, level, source = NULL, eform = FALSE) {
  if (is.null(source) || source == "e") {
    b <- e$b
    V <- e$V
    if (is.null(b) || is.null(V) || is.null(colnames(b))) stop("last estimates not found (Stata: r(301))", call. = FALSE)
    table <- stata_ad_r_matrix("table")
    if (!is.null(table) && !identical(colnames(table), colnames(b))) table <- NULL
    df <- stata_ad_e_num(e, "df_r")
    if (is.null(level)) level <- stata_ad_e_num(e, "level")
    from <- e
  } else {
    from <- stata_ad_r()
    b <- stata_ad_r_matrix(paste0("b", source))
    V <- stata_ad_r_matrix(paste0("V", source))
    if (is.null(b) || is.null(V) || is.null(colnames(b))) stop("last estimates not found (Stata: r(301))", call. = FALSE)
    table <- stata_ad_r_matrix(paste0("table", source))
    df <- stata_ad_e_num(from, "df_r")
    if (is.null(level)) level <- stata_ad_e_num(from, "level")
  }
  if (is.null(level)) level <- 95
  coefs <- stata_ad_coefficients(b, V, table, df, level)
  if (isTRUE(eform)) {
    coefs <- lapply(coefs, function(c) {
      if (!stata_ad_shown(c)) return(c)
      x <- exp(c$b)
      c$se <- c$se * x
      c$b <- x
      c$ll <- exp(c$ll)
      c$ul <- exp(c$ul)
      c
    })
  }
  cmd <- stata_ad_e_text(from, "cmd")
  list(coefs = coefs, linear = !is.null(df), level = level, title = stata_ad_e_text(from, "title"),
       vcetype = stata_ad_e_text(from, "vcetype"), cmd = if (is.null(cmd)) "" else cmd)
}
stata_ad_key <- function(c) if (nzchar(c$eq)) paste0(c$eq, ":", c$term) else c$term
stata_ad_shown <- function(c) !c$base && !c$omitted
# `2b.g` gives c("2b", "g"); `c.x` and `x` give NULL
stata_ad_factor_part <- function(part) {
  k <- regexpr(".", part, fixed = TRUE)
  if (k < 1) return(NULL)
  pre <- substring(part, 1, k - 1)
  if (!grepl("^[0-9]", pre)) return(NULL)
  c(pre, substring(part, k + 1))
}
# a factor level as the document shows it: its value label, or the number;
# `2vs1` (pwcompare) gives "two vs one"
stata_ad_fv_level <- function(d, var, level) {
  k <- regexpr("vs", level, fixed = TRUE)
  if (k > 0) {
    a <- sub("[A-Za-z]+$", "", substring(level, 1, k - 1))
    b <- sub("[A-Za-z]+$", "", substring(level, k + 2))
    return(paste(stata_ad_fv_level(d, var, a), "vs", stata_ad_fv_level(d, var, b)))
  }
  digits <- regmatches(level, regexpr("^[0-9]*", level))
  if (!nzchar(digits)) return(digits)
  k <- suppressWarnings(as.integer(digits))
  l <- if (is.null(d[[var]])) NULL else attr(d[[var]], "labels")
  if (!is.na(k) && !is.null(l)) {
    m <- which(!is.na(l) & l == k)
    if (length(m)) return(names(l)[m[1]])
  }
  digits
}
# the factor variable of a one-factor term (`2.g`): c(variable, level shown)
stata_ad_factor_of <- function(d, term) {
  if (grepl("#", term, fixed = TRUE)) return(NULL)
  fp <- stata_ad_factor_part(term)
  if (is.null(fp)) return(NULL)
  var <- sub("^(o\\.)+", "", fp[2])
  c(var, stata_ad_fv_level(d, var, fp[1]))
}
# a term as a row name: `_cons` as Intercept (asdocx) or Constant, a
# variable by name or label, `2.g` as its value label (under its variable's
# heading row), `c.x#c.w` as "x × w", `2.g#c.x` as "g two × x"
stata_ad_term_name <- function(d, term, cx) {
  if (term == "_cons") return(if (isTRUE(cx$intercept)) "Intercept" else "Constant")
  inter <- grepl("#", term, fixed = TRUE)
  parts <- vapply(strsplit(term, "#", fixed = TRUE)[[1]], function(part) {
    part <- sub("^o\\.", "", part)
    fp <- stata_ad_factor_part(part)
    if (!is.null(fp) && !inter) return(stata_ad_fv_level(d, fp[2], fp[1]))
    if (!is.null(fp)) {
      shown <- stata_ad_fv_level(d, fp[2], fp[1])
      return(if (grepl("^[0-9]*$", shown)) paste(stata_ad_name(d, fp[2], cx), "=", shown) else paste(stata_ad_name(d, fp[2], cx), shown))
    }
    var <- if (startsWith(part, "c.")) substring(part, 3) else if (startsWith(part, "co.")) substring(part, 4) else part
    stata_ad_name(d, var, cx)
  }, "")
  paste(parts, collapse = " \u00d7 ")
}
# a term as a wide table's column: a factor level as "g: two" (a wide
# table has no heading rows)
stata_ad_coef_name <- function(d, term, cx) {
  if (term == "_cons") return(if (isTRUE(cx$intercept)) "Intercept" else "Constant")
  fo <- stata_ad_factor_of(d, term)
  if (!is.null(fo)) return(paste0(stata_ad_name(d, fo[1], cx), ": ", fo[2]))
  if (grepl("#", term, fixed = TRUE)) return(stata_ad_term_name(d, term, cx))
  stata_ad_name(d, term, cx)
}
# the indent of a factor level's row under its variable's heading
stata_ad_level_indent <- "    "
# the coefficient's heading of a detailed table under `eform`
stata_ad_eform_word <- function(cmd) {
  if (cmd %in% c("logit", "logistic", "ologit", "clogit", "xtlogit", "melogit", "meologit")) return("Odds ratio")
  if (cmd %in% c("poisson", "nbreg", "gnbreg", "zip", "zinb", "tpoisson", "tnbreg", "xtpoisson", "xtnbreg", "mepoisson", "menbreg")) return("IRR")
  if (cmd == "mlogit") return("RRR")
  "exp(b)"
}
# setstars(***@.01, **@.05, *@.1), or the default levels
stata_ad_star_levels <- function(spec) {
  out <- list()
  if (!is.null(spec)) {
    for (part in strsplit(spec, ",", fixed = TRUE)[[1]]) {
      k <- regexpr("@", part, fixed = TRUE)
      if (k < 1) next
      v <- stata_ad_parse(stata_ad_trim(substring(part, k + 1)))
      if (isTRUE(v$ok)) out[[length(out) + 1L]] <- list(sym = stata_ad_trim(substring(part, 1, k - 1)), level = v$value)
    }
  }
  if (!length(out)) out <- list(list(sym = "***", level = 0.01), list(sym = "**", level = 0.05), list(sym = "*", level = 0.1))
  out
}
# the most stars whose level the p value meets
stata_ad_stars <- function(p, levels) {
  if (length(p) != 1 || is.na(p)) return("")
  best <- NULL
  for (l in levels) if (p <= l$level && (is.null(best) || l$level < best$level)) best <- l
  if (is.null(best)) "" else best$sym
}
stata_ad_star_note <- function(levels) {
  lv <- vapply(levels, function(l) l$level, 0)
  levels <- levels[order(lv, method = "radix")]
  paste(vapply(levels, function(l) paste0(l$sym, " p<", sub("^0+", "", stata_ad_number(l$level, 3, FALSE))), ""), collapse = ", ")
}
stata_ad_vce_words <- function(v) if (is.null(v)) NULL else paste(v, "standard errors")
# an e() statistic as shown: counts whole, the rest to three places
stata_ad_stat_text <- function(name, v) {
  if (name == "N" || startsWith(name, "N_") || startsWith(name, "df") || name == "rank") stata_ad_count(v) else stata_ad_number(v, 3, TRUE)
}
stata_ad_heading_row <- function(name, cells) stata_ad_named(name, rep("", cells))

# the statistics under a detailed table: those e() holds, two to a row
stata_ad_model_statistics <- function(d, e, returns = FALSE) {
  out <- list()
  put <- function(label, value) out[[length(out) + 1L]] <<- c(label, value)
  three <- function(x) stata_ad_number(x, 3, TRUE)
  dv <- stata_ad_e_text(e, "depvar")
  if (!is.null(dv) && !is.null(d[[dv]])) {
    rows <- if (exists("stata_esample") && is.logical(stata_esample) && length(stata_esample) == nrow(d)) which(stata_esample) else seq_len(nrow(d))
    st <- stata_ad_stats(stata_ad_values(d, dv, rows))
    if (is.finite(st$mean)) {
      put("Mean dependent var", three(st$mean))
      put("SD dependent var", three(st$sd))
    }
  }
  # after margins and pwcompare: the observations r() holds
  if (returns) {
    n <- stata_ad_r()$N
    if (is.numeric(n) && length(n) == 1) put("Number of obs", stata_ad_count(n))
    return(out)
  }
  has <- function(n) stata_ad_e_num(e, n)
  if (!is.null(has("r2"))) put("R-squared", three(has("r2"))) else if (!is.null(has("r2_p"))) put("Pseudo r-squared", three(has("r2_p")))
  if (!is.null(has("N"))) put("Number of obs", stata_ad_count(has("N")))
  for (k in c("r2_w", "r2_b", "r2_o", "r2_a")) {
    words <- c(r2_w = "R-squared within", r2_b = "R-squared between", r2_o = "R-squared overall", r2_a = "Adjusted R-squared")[[k]]
    if (!is.null(has(k))) put(words, three(has(k)))
  }
  df_m <- if (is.null(has("df_m"))) NaN else has("df_m")
  if (!is.null(has("F"))) {
    df_r <- if (is.null(has("df_r"))) NaN else has("df_r")
    p <- if (!is.null(has("p"))) has("p") else suppressWarnings(stats::pf(has("F"), df_m, df_r, lower.tail = FALSE))
    put("F-test", three(has("F")))
    put("Prob > F", three(p))
  } else if (!is.null(has("chi2"))) {
    p <- if (!is.null(has("p"))) has("p") else suppressWarnings(stats::pchisq(has("chi2"), df_m, lower.tail = FALSE))
    put("Chi-square", three(has("chi2")))
    put("Prob > chi2", three(p))
  }
  for (k in c("N_g", "sigma_u", "sigma_e", "rho")) {
    if (!is.null(has(k))) put(if (k == "N_g") "Number of groups" else k, if (k == "N_g") stata_ad_count(has(k)) else three(has(k)))
  }
  if (!is.null(has("ll"))) {
    ll <- has("ll")
    n <- if (is.null(has("N"))) NaN else has("N")
    k <- if (!is.null(has("df_m"))) has("df_m") + 1 else if (!is.null(has("rank"))) has("rank") else NaN
    put("Akaike crit. (AIC)", three(-2 * ll + 2 * k))
    put("Bayesian crit. (BIC)", three(-2 * ll + k * log(n)))
  }
  out
}
# statistics two to a row: name, value, name, value
stata_ad_statistics_rows <- function(pairs, cols) {
  left <- max(cols - 2, 0) %/% 2
  right <- max(cols - 2, 0) - left
  rows <- list()
  for (i in seq_len(ceiling(length(pairs) / 2)) * 2 - 1) {
    cells <- list()
    for (k in 0:1) {
      pair <- if (i + k <= length(pairs)) pairs[[i + k]] else NULL
      if (is.null(pair)) next
      cells[[length(cells) + 1L]] <- stata_ad_cell(pair[1], "left", if (k == 0) 1L else max(left, 1L))
      cells[[length(cells) + 1L]] <- stata_ad_cell(pair[2], "center", if (k == 0) 1L else max(right, 1L))
    }
    rows[[length(rows) + 1L]] <- stata_ad_row(cells)
  }
  rows
}

# the detailed table of one model: a row per coefficient with its standard
# error, t or z, p, interval and stars, factor variables under a heading
# row, equations under theirs, then the model's statistics
stata_ad_t_regress <- function(d, e, f, spec, cx, returns = FALSE) {
  noci <- isTRUE(spec$noci)
  nostars <- isTRUE(spec$nostars)
  levels <- stata_ad_star_levels(spec$setstars)
  dv <- stata_ad_e_text(e, "depvar")
  first <- if (returns) "" else stata_ad_name(d, if (is.null(dv)) "" else dv, cx)
  head <- list(stata_ad_cell(first, "left"), stata_ad_cell(if (isTRUE(spec$eform)) stata_ad_eform_word(f$cmd) else "Coef."),
               stata_ad_cell("St.Err."), stata_ad_cell(if (f$linear) "t-value" else "z-value"), stata_ad_cell("p-value"))
  if (!noci) head <- c(head, list(stata_ad_cell(paste0("[", stata_ad_number(f$level, 2, FALSE), "% Conf")), stata_ad_cell("Interval]")))
  if (!nostars) head <- c(head, list(stata_ad_cell("Sig")))
  cols <- length(head)
  title <- if (f$cmd == "regress") "Linear regression" else if (!is.null(f$title)) f$title else if (nzchar(f$cmd)) paste(f$cmd, "regression") else "Estimation results"
  t <- stata_ad_new_table(title, 1L, "regression")
  rows <- list(stata_ad_row(head))
  eq_now <- ""
  factor_now <- ""
  for (c in f$coefs) {
    if (c$eq != eq_now) {
      eq_now <- c$eq
      factor_now <- ""
      if (nzchar(c$eq) && c$eq != "/") rows[[length(rows) + 1L]] <- stata_ad_heading_row(stata_ad_name(d, c$eq, cx), cols - 1L)
    }
    if (c$base) next
    fo <- stata_ad_factor_of(d, c$term)
    if (!is.null(fo)) {
      if (fo[1] != factor_now) {
        factor_now <- fo[1]
        rows[[length(rows) + 1L]] <- stata_ad_heading_row(stata_ad_name(d, fo[1], cx), cols - 1L)
      }
    } else {
      factor_now <- ""
    }
    name <- stata_ad_term_name(d, c$term, cx)
    if (c$eq == "/") name <- paste0("/", name)
    if (!is.null(fo)) name <- paste0(stata_ad_level_indent, name)
    # a term Stata dropped is a row of words, its cells empty
    if (c$omitted) {
      rows[[length(rows) + 1L]] <- stata_ad_named(paste(name, "(omitted)"), rep("", cols - 1L))
      next
    }
    cells <- c(stata_ad_cnum(c$b, cx), stata_ad_cnum(c$se, cx), stata_ad_tnum(c$t, cx, 2, TRUE), stata_ad_tnum(c$p, cx, 3, TRUE))
    if (!noci) cells <- c(cells, stata_ad_cnum(c$ll, cx), stata_ad_cnum(c$ul, cx))
    if (!nostars) cells <- c(cells, stata_ad_stars(c$p, levels))
    rows[[length(rows) + 1L]] <- stata_ad_named(name, cells)
  }
  rows[[length(rows)]]$rule_below <- TRUE
  t$rows <- c(rows, stata_ad_statistics_rows(stata_ad_model_statistics(d, e, returns), cols))
  t$notes <- c(stata_ad_vce_words(f$vcetype), if (!nostars) stata_ad_star_note(levels))
  t
}

# `asdocx mean`, `proportion`, `ratio`, `total`: the estimate, its standard
# error and interval, a row per variable or level
stata_ad_t_estimate <- function(d, f, cx) {
  what <- switch(f$cmd, proportion = "Proportion", ratio = "Ratio", total = "Total", "Mean")
  title <- if (!is.null(f$title)) f$title else paste(what, "estimation")
  t <- stata_ad_new_table(title, 1L, "estimate")
  rows <- list(stata_ad_row(list(stata_ad_cell("Variable", "left"), stata_ad_cell(what), stata_ad_cell("Std. Err."),
                                 stata_ad_cell(paste0("[", stata_ad_number(f$level, 2, FALSE), "% conf.")), stata_ad_cell("interval]"))))
  factor_now <- ""
  for (c in Filter(stata_ad_shown, f$coefs)) {
    # proportions of one variable's levels: `1.g` or `g:1`
    fo <- stata_ad_factor_of(d, c$term)
    var <- if (!is.null(fo)) fo[1] else if (nzchar(c$eq)) c$eq else NULL
    name <- if (!is.null(fo)) fo[2] else if (nzchar(c$eq)) c$term else stata_ad_term_name(d, c$term, cx)
    if (!is.null(var) && var != factor_now) {
      rows[[length(rows) + 1L]] <- stata_ad_heading_row(stata_ad_name(d, var, cx), 4L)
      factor_now <- var
    }
    rows[[length(rows) + 1L]] <- stata_ad_named(name, c(stata_ad_cnum(c$b, cx), stata_ad_cnum(c$se, cx), stata_ad_cnum(c$ll, cx), stata_ad_cnum(c$ul, cx)))
  }
  rows[[length(rows)]]$rule_below <- TRUE
  t$rows <- rows
  t$notes <- stata_ad_vce_words(f$vcetype)
  t
}

# the table an open nested or wide table is replaced by keeps the look
# earlier lines gave it
stata_ad_keep_look <- function(t, old) {
  for (n in c("font", "align", "layout", "title_bold", "title_italic", "title_size", "borders")) t[n] <- list(old[[n]])
  t
}
stata_ad_open <- function(st, doc, file, kind) {
  !is.null(st) && identical(st$file, file) && st$block <= length(doc$blocks) &&
    identical(doc$blocks[[st$block]]$type, "t") && identical(doc$blocks[[st$block]]$kind, kind)
}

# `asdoc reg ..., nest`: the model is added as a column to the open nested
# table, or starts one; list(doc, block)
stata_ad_nest <- function(doc, file, d, e, f, spec, cx, title, notes, column, replace) {
  fresh <- replace || isTRUE(spec$reset) || !stata_ad_open(stata_ad$nest, doc, file, "nest")
  keep <- stata_ad_words(spec$keep)
  drop <- stata_ad_words(spec$drop)
  listed <- function(l, c) any(l == c$term | l == stata_ad_key(c))
  coefs <- Filter(function(c) (!length(keep) || listed(keep, c)) && !listed(drop, c), f$coefs)
  n_obs <- stata_ad_e_has(e, "N")
  stats <- list(c("Observations", stata_ad_count(if (is.null(n_obs)) NaN else n_obs)))
  r2 <- stata_ad_e_has(e, "r2")
  r2_p <- stata_ad_e_has(e, "r2_p")
  if (!is.null(r2)) {
    stats[[2]] <- c("R-squared", stata_ad_number(r2, 3, TRUE))
  } else if (!is.null(r2_p)) {
    stats[[2]] <- c("Pseudo R2", stata_ad_number(r2_p, 3, TRUE))
  }
  for (s in stata_ad_words(spec$stat)) {
    v <- stata_ad_e_has(e, s)
    stats[[length(stats) + 1L]] <- c(s, stata_ad_stat_text(s, if (is.null(v)) NaN else v))
  }
  adds <- list()
  if (!is.null(spec$add)) {
    parts <- vapply(strsplit(paste0(spec$add, ",."), ",", fixed = TRUE)[[1]], stata_ad_trim, "")
    parts <- parts[-length(parts)]
    for (i in seq_len(ceiling(length(parts) / 2)) * 2 - 1) {
      adds[[length(adds) + 1L]] <- c(parts[i], if (i + 1 <= length(parts)) parts[i + 1] else "")
    }
  }
  name <- if (!is.null(spec$cnames)) spec$cnames else if (!is.null(column)) column else { dv <- stata_ad_e_text(e, "depvar"); if (is.null(dv)) "" else dv }
  model <- list(name = name, coefs = coefs, stats = stats, adds = adds, vcetype = f$vcetype, level = f$level)
  if (fresh) {
    rep <- if (is.null(spec$rep)) "se" else stata_ad_trim(spec$rep)
    if (!(rep %in% c("se", "t", "p", "ci"))) {
      stop(sprintf("rep(%s) not allowed; use rep(se), rep(t), rep(p) or rep(ci) (Stata: r(198))", rep), call. = FALSE)
    }
    block <- length(doc$blocks) + 1L
    placeholder <- stata_ad_table()
    placeholder$kind <- "nest"
    doc$blocks[[block]] <- placeholder
    st <- list(file = file, block = block, models = list(), rep = rep,
               title = if (is.null(title)) "Regression results" else title,
               stars = stata_ad_star_levels(spec$setstars), dec = cx$dec, tzok = cx$tzok,
               label = isTRUE(cx$label), notes = character(0), dect = cx$dect, numfmt = stata_ad$nf)
  } else {
    st <- stata_ad$nest
    if (!is.null(title)) st$title <- title
    # number rules given with a later model join the table's
    st$numfmt <- stata_ad_numfmt_merged(st$numfmt, stata_ad$nf)
    if (!is.null(cx$dect)) st$dect <- cx$dect
  }
  if (!is.null(notes)) st$notes <- c(st$notes, notes)
  st$models[[length(st$models) + 1L]] <- model
  t <- stata_ad_keep_look(stata_ad_nested_table(d, st, cx), doc$blocks[[st$block]])
  doc$blocks[[st$block]] <- t
  stata_ad$nest <- st
  list(doc = doc, block = st$block)
}

stata_ad_nested_table <- function(d, n, cx) {
  # each coefficient where it first appears, the constants of one-equation
  # models last
  order <- list()
  keys <- character(0)
  for (m in n$models) for (c in m$coefs) {
    k <- stata_ad_key(c)
    if (!(k %in% keys)) {
      keys <- c(keys, k)
      order[[length(order) + 1L]] <- c
    }
  }
  cons <- vapply(order, function(c) !nzchar(c$eq) && c$term == "_cons", TRUE)
  order <- c(order[!cons], order[cons])
  cn <- list(dec = n$dec, tzok = n$tzok, label = n$label, abb = cx$abb, intercept = cx$intercept, dect = n$dect)
  num <- function(x) stata_ad_mark(x, n$dec, n$tzok)
  tnum <- function(x) stata_ad_tnum(x, cn, n$dec, n$tzok)
  t <- stata_ad_new_table(n$title, 2L, "nest")
  width <- length(n$models)
  rows <- list(stata_ad_row(c(list(stata_ad_cell("")), lapply(seq_len(width), function(k) stata_ad_cell(paste0("(", k, ")"))))),
               stata_ad_row(c(list(stata_ad_cell("")), lapply(n$models, function(m) stata_ad_cell(stata_ad_name(d, m$name, cn))))))
  found <- function(m, key) {
    for (c in m$coefs) if (stata_ad_key(c) == key) return(c)
    NULL
  }
  eq_now <- ""
  factor_now <- ""
  for (c in order) {
    key <- stata_ad_key(c)
    if (c$eq != eq_now) {
      eq_now <- c$eq
      factor_now <- ""
      if (nzchar(c$eq) && c$eq != "/") rows[[length(rows) + 1L]] <- stata_ad_heading_row(stata_ad_name(d, c$eq, cn), width)
    }
    if (!any(vapply(n$models, function(m) { x <- found(m, key); !is.null(x) && stata_ad_shown(x) }, TRUE))) next
    fo <- stata_ad_factor_of(d, c$term)
    if (!is.null(fo)) {
      if (fo[1] != factor_now) {
        factor_now <- fo[1]
        # "g (Reference: one)": the base level of the models
        base <- NULL
        for (b in order) {
          if (!b$base || b$eq != c$eq) next
          bo <- stata_ad_factor_of(d, b$term)
          if (!is.null(bo) && bo[1] == fo[1]) {
            base <- bo[2]
            break
          }
        }
        words <- if (is.null(base)) stata_ad_name(d, fo[1], cn) else paste0(stata_ad_name(d, fo[1], cn), " (Reference: ", base, ")")
        rows[[length(rows) + 1L]] <- stata_ad_heading_row(words, width)
      }
    } else {
      factor_now <- ""
    }
    coef_row <- character(0)
    below_row <- character(0)
    for (m in n$models) {
      x <- found(m, key)
      if (!is.null(x) && stata_ad_shown(x)) {
        coef_row <- c(coef_row, paste0(num(x$b), stata_ad_stars(x$p, n$stars)))
        below_row <- c(below_row, switch(n$rep,
          se = paste0("(", tnum(x$se), ")"), t = paste0("(", tnum(x$t), ")"),
          p = paste0("(", stata_ad_tnum(x$p, cn, 3, TRUE), ")"), ci = paste0("[", num(x$ll), ", ", num(x$ul), "]")))
      } else {
        coef_row <- c(coef_row, "")
        below_row <- c(below_row, "")
      }
    }
    name <- stata_ad_term_name(d, c$term, cn)
    if (c$eq == "/") name <- paste0("/", name)
    if (!is.null(fo)) name <- paste0(stata_ad_level_indent, name)
    rows[[length(rows) + 1L]] <- stata_ad_named(name, coef_row)
    rows[[length(rows) + 1L]] <- stata_ad_named("", below_row)
  }
  rows[[length(rows)]]$rule_below <- TRUE
  for (what in c("stats", "adds")) {
    names <- character(0)
    for (m in n$models) for (s in m[[what]]) if (!(s[1] %in% names)) names <- c(names, s[1])
    for (s in names) {
      cells <- vapply(n$models, function(m) {
        for (x in m[[what]]) if (x[1] == s) return(x[2])
        ""
      }, "")
      rows[[length(rows) + 1L]] <- stata_ad_named(s, cells)
    }
  }
  t$rows <- rows
  first <- if (length(n$models)) n$models[[1]] else NULL
  t$notes <- c(switch(n$rep,
    se = {
      same <- all(vapply(n$models, function(m) identical(m$vcetype, first$vcetype), TRUE))
      words <- if (same) stata_ad_vce_words(first$vcetype) else NULL
      if (is.null(words)) "Standard errors are in parentheses" else paste(words, "are in parentheses")
    },
    t = "t-values are in parentheses", p = "p-values are in parentheses",
    ci = sprintf("Confidence intervals are reported in brackets at %s%%", stata_ad_number(if (is.null(first)) 95 else first$level, 2, FALSE))),
    stata_ad_star_note(n$stars), n$notes)
  stata_ad_nf_table(n$numfmt, t)
}

# the coefficients a wide table shows: the first equation's, without base
# levels, terms left out or auxiliary parameters; list(name, b, se, p, t)
stata_ad_wide_coefs <- function(e) {
  b <- e$b
  V <- e$V
  if (is.null(b) || is.null(V) || is.null(colnames(b))) return(list())
  V <- as.matrix(V)
  nm <- colnames(b)
  df <- stata_ad_e_has(e, "df_r")
  eq_of <- function(n) if (grepl(":", n, fixed = TRUE)) sub(":.*$", "", n) else NA_character_
  first_eq <- eq_of(nm[1])
  out <- list()
  for (j in seq_along(nm)) {
    eq <- eq_of(nm[j])
    name <- if (is.na(eq)) nm[j] else sub("^[^:]*:", "", nm[j])
    if (!identical(eq, first_eq) || identical(eq, "/")) next
    fl <- stata_ad_flags(name)
    if (fl[["base"]] || fl[["omitted"]]) next
    if (j > 1 && nm[j] %in% nm[seq_len(j - 1)]) next
    if (startsWith(name, "lnalpha") || startsWith(name, "/")) next
    coef <- as.numeric(b[1, j])
    se <- suppressWarnings(sqrt(as.numeric(V[j, j])))
    t <- coef / se
    p <- if (!is.null(df)) 2 * stats::pt(abs(t), df, lower.tail = FALSE) else 2 * (1 - stats::pnorm(abs(t)))
    out[[length(out) + 1L]] <- list(name = name, b = coef, se = se, p = p, t = t)
  }
  out
}

# `asdoc reg ..., wide`: one model per row, the coefficients side by side;
# list(doc, block)
stata_ad_wide <- function(doc, file, d, e, spec, cx, title, row, replace) {
  if (is.null(e$b)) stop("last estimates not found (Stata: r(301))", call. = FALSE)
  fresh <- replace || isTRUE(spec$newtable) || !stata_ad_open(stata_ad$wide, doc, file, "wide")
  stat_list <- stata_ad_words(spec$stat)
  if (fresh) {
    block <- length(doc$blocks) + 1L
    placeholder <- stata_ad_table()
    placeholder$kind <- "wide"
    doc$blocks[[block]] <- placeholder
    st <- list(file = file, block = block, rows = list(), under = spec$under, stars = isTRUE(spec$stars),
               bracket = isTRUE(spec$bracket), notse = isTRUE(spec$notse), r2 = !isTRUE(spec$nor2),
               stats = stat_list[stat_list != "r2"],
               cnames = if (is.null(spec$cnames)) NULL else {
                 w <- strsplit(stata_ad_trim(spec$cnames), "[[:space:]]+")[[1]]
                 w[nzchar(w)]
               },
               dec = cx$dec, tzok = cx$tzok, title = if (is.null(title)) "Regression results" else title,
               dect = cx$dect, numfmt = stata_ad$nf)
  } else {
    st <- stata_ad$wide
    st$numfmt <- stata_ad_numfmt_merged(st$numfmt, stata_ad$nf)
    if (!is.null(cx$dect)) st$dect <- cx$dect
  }
  for (s in stat_list) if (s != "r2" && !(s %in% st$stats)) st$stats <- c(st$stats, s)
  linear <- !is.null(stata_ad_e_has(e, "df_r"))
  r2 <- stata_ad_e_has(e, if (linear) "r2" else "r2_p")
  stats <- lapply(st$stats, function(s) {
    v <- stata_ad_e_has(e, s)
    list(name = s, value = if (is.null(v)) NaN else v)
  })
  name <- if (!is.null(spec$add)) spec$add else if (!is.null(row)) row else { dv <- stata_ad_e_text(e, "depvar"); if (is.null(dv)) "" else dv }
  coefs <- stata_ad_wide_coefs(e)
  if (isTRUE(spec$eform)) {
    coefs <- lapply(coefs, function(c) {
      x <- exp(c$b)
      c$se <- c$se * x
      c$b <- x
      c
    })
  }
  st$rows[[length(st$rows) + 1L]] <- list(name = name, coefs = coefs, r2 = if (is.null(r2)) NaN else r2, stats = stats)
  t <- stata_ad_wide_table(d, st, cx)
  if (isTRUE(spec$end)) {
    if (!is.null(st$under)) t$notes <- c(t$notes, if (st$under[["t"]]) "t-statistics are in parentheses" else "Standard errors are in parentheses")
    if (st$stars) t$notes <- c(t$notes, stata_ad_star_note(stata_ad_star_levels(spec$setstars)))
  }
  doc$blocks[[st$block]] <- stata_ad_keep_look(t, doc$blocks[[st$block]])
  stata_ad$wide <- st
  list(doc = doc, block = st$block)
}

stata_ad_wide_table <- function(d, w, cx) {
  cw <- list(dec = w$dec, tzok = w$tzok, label = cx$label, abb = cx$abb, intercept = cx$intercept, dect = w$dect)
  num <- function(x) stata_ad_mark(x, w$dec, w$tzok)
  order <- character(0)
  for (r in w$rows) for (c in r$coefs) if (c$name != "_cons" && !(c$name %in% order)) order <- c(order, c$name)
  if (any(vapply(w$rows, function(r) any(vapply(r$coefs, function(c) c$name == "_cons", TRUE)), TRUE))) order <- c(order, "_cons")
  side <- !is.null(w$under) && w$under[["side"]]
  below <- !is.null(w$under) && !w$under[["side"]]
  label <- if (!is.null(w$under) && w$under[["t"]]) "t" else "se"
  wrap <- function(x) {
    v <- stata_ad_tnum(x, cw, w$dec, w$tzok)
    if (w$bracket) paste0("[", v, "]") else paste0("(", v, ")")
  }
  head <- list(stata_ad_cell("", "left"))
  for (k in seq_along(order)) {
    shown <- if (!is.null(w$cnames) && k <= length(w$cnames)) w$cnames[k] else stata_ad_coef_name(d, order[k], cw)
    head[[length(head) + 1L]] <- stata_ad_cell(shown)
    if (side) head[[length(head) + 1L]] <- stata_ad_cell(if (w$notse) "" else label)
  }
  if (w$r2) head[[length(head) + 1L]] <- stata_ad_cell("R2")
  for (s in w$stats) head[[length(head) + 1L]] <- stata_ad_cell(s)
  t <- stata_ad_new_table(w$title, 1L, "wide")
  rows <- list(stata_ad_row(head))
  levels <- stata_ad_star_levels(NULL)
  for (r in w$rows) {
    main <- character(0)
    second <- character(0)
    for (var in order) {
      c <- NULL
      for (x in r$coefs) if (x$name == var) {
        c <- x
        break
      }
      if (!is.null(c)) {
        main <- c(main, paste0(num(c$b), if (w$stars) stata_ad_stars(c$p, levels) else ""))
        extra <- wrap(if (label == "t") c$t else c$se)
        if (side) main <- c(main, extra) else second <- c(second, extra)
      } else {
        main <- c(main, "")
        if (side) main <- c(main, "") else second <- c(second, "")
      }
    }
    if (w$r2) {
      main <- c(main, stata_ad_number(r$r2, 3, TRUE))
      second <- c(second, "")
    }
    for (s in w$stats) {
      v <- NULL
      for (x in r$stats) if (x$name == s) {
        v <- x$value
        break
      }
      main <- c(main, if (is.null(v)) "" else stata_ad_stat_text(s, v))
      second <- c(second, "")
    }
    rows[[length(rows) + 1L]] <- stata_ad_named(r$name, main)
    if (below) rows[[length(rows) + 1L]] <- stata_ad_named(if (w$notse) "" else label, second)
  }
  t$rows <- rows
  stata_ad_nf_table(w$numfmt, t)
}

# the table as text, for the Results
stata_ad_show <- function(t) {
  rows <- lapply(t$rows, function(r) {
    out <- character(0)
    for (cl in r$cells) out <- c(out, cl$text, rep("", max(cl$span - 1, 0)))
    out
  })
  cols <- max(vapply(rows, length, 0L), 1L)
  rows <- lapply(rows, function(r) c(r, rep("", cols - length(r))))
  w <- vapply(seq_len(cols), function(k) max(vapply(rows, function(r) stata_ad_nchar(r[k]), 0)), 0)
  pad <- function(s, k) {
    gap <- strrep(" ", w[k] - stata_ad_nchar(s))
    if (k == 1) paste0(s, gap) else paste0(gap, s)
  }
  line <- function(r) sub(" +$", "", paste(vapply(seq_len(cols), function(k) pad(r[k], k), ""), collapse = "  "))
  rule <- strrep("-", sum(w) + 2 * (cols - 1))
  cat("\n", paste(vapply(t$title, `[[`, "", "text"), collapse = ""), "\n", rule, "\n", sep = "")
  for (i in seq_along(rows)) {
    cat(line(rows[[i]]), "\n", sep = "")
    if (i == t$header || isTRUE(t$rows[[i]]$rule_below)) cat(rule, "\n", sep = "")
  }
  cat(rule, "\n", sep = "")
}

# the table as asdocx shows it after writing it (StatCraft's
# report::numbered_lines): every row and column numbered, so c3_dec() and
# the like can name a column; columns left-aligned, a cell spanning
# several columns in the first of them
stata_ad_numbered <- function(t) {
  cols <- stata_ad_columns(t)
  grid <- lapply(t$rows, function(r) {
    out <- rep("", cols)
    at <- 1
    for (cl in r$cells) {
      if (at <= cols) out[at] <- stata_ad_plain(cl$text)
      at <- at + max(cl$span, 1)
    }
    out
  })
  widths <- nchar(as.character(seq_len(cols)))
  for (r in grid) widths <- pmax(widths, stata_ad_nchar(r))
  label <- max(nchar(as.character(length(t$rows))), 1)
  line <- function(first, cells) {
    s <- paste0(strrep(" ", label - nchar(first)), first, " |")
    for (k in seq_len(cols)) s <- paste0(s, "  ", cells[k], strrep(" ", widths[k] - stata_ad_nchar(cells[k])))
    sub(" +$", "", s)
  }
  rule <- paste0(strrep("-", label), "-+", strrep("-", sum(widths + 2)))
  title <- gsub("\n", " ", paste(vapply(t$title, `[[`, "", "text"), collapse = ""), fixed = TRUE)
  out <- c(sub(" +$", "", paste0("Table: ", stata_ad_trim(title))), line("", as.character(seq_len(cols))), rule)
  for (i in seq_along(grid)) {
    out <- c(out, line(as.character(i), grid[[i]]))
    if (t$header > 0 && i == t$header) out <- c(out, rule)
  }
  c(out, rule)
}

# under by: the first group's line alone replaces the file
# `keeprow(3)`, `keeprow(3, 5)`, `keeprow(2-4 7)`: the rows to keep
stata_ad_keeprow_list <- function(spec) {
  bad <- function() stop(sprintf("keeprow(%s): row numbers expected (Stata: r(198))", spec), call. = FALSE)
  out <- integer(0)
  for (w in strsplit(spec, "[, ]")[[1]]) {
    if (!nzchar(w)) next
    k <- regexpr("-", w, fixed = TRUE)
    ab <- if (k > 0) vapply(c(substring(w, 1, k - 1), substring(w, k + 1)), stata_ad_trim, "", USE.NAMES = FALSE) else c(w, w)
    if (!all(grepl("^[+]?[0-9]+$", ab))) bad()
    a <- as.numeric(ab[1])
    b <- as.numeric(ab[2])
    if (a == 0 || b < a || b > 100000) bad()
    out <- c(out, seq(a, b))
  }
  if (!length(out)) bad()
  out
}
stata_ad_by_start <- function() {
  stata_ad$by_first <- TRUE
  invisible(NULL)
}

# one asdoc line with a command (or row()): `build(cx)` makes its tables
# from what the command left; the options are asdoc's
stata_ad_cmd <- function(asdocx, save = NULL, replace = FALSE, build = NULL, text = NULL, cmd = NULL,
                          title = NULL, fs = NULL, font = NULL, dec = NULL, tzok = NULL, label = FALSE,
                          abb = NULL, fhc = c(bold = FALSE, italic = FALSE), fhr = c(bold = FALSE, italic = FALSE),
                          notes = NULL, rowappend = FALSE, by = NULL, row = NULL, row_title = NULL,
                          show = FALSE, quiet = FALSE, fit = NULL, look = NULL, dect = NULL, num = NULL,
                          style = NULL, linebreak = FALSE,
                          keeprow = NULL, picture = NULL) {
  o <- stata_ad_lasting(asdocx, list(fs = fs, font = font, dec = dec, tzok = tzok, dect = dect))
  stata_ad$nf <- stata_ad_numfmt(stata_ad_num_lasting(asdocx, num))
  look <- stata_ad_look(asdocx, look)
  cx <- list(dec = if (is.null(o$dec)) 3 else o$dec, tzok = isTRUE(o$tzok), label = label, abb = abb,
             intercept = asdocx, dect = o$dect, format = stata_ad$nf$format)
  if (!is.null(by)) {
    replace <- replace && isTRUE(stata_ad$by_first)
    stata_ad$by_first <- FALSE
  }
  tg <- stata_ad_target(save)
  # `keeprow()` collects rows until a line without it, or with `replace`
  if (replace || is.null(keeprow)) stata_ad$keeprow <- NULL
  tables <- if (is.null(build)) list() else build(cx)
  # a model the command fitted (any estimator: it left e(b) and e(V)), or
  # the margins or pairwise comparisons it computed: its detailed table, or
  # a model for the nested or wide one
  if (!is.null(fit)) {
    src <- stata_ad_source(fit$name, stata_ad$was)
    if (is.null(src)) {
      if (!quiet) cat(sprintf("(asdoc: RCraft does not make a table from %s yet; its output is not in the document)\n", fit$name))
      fit <- NULL
    } else {
      e <- if (exists("stata_e", envir = globalenv())) get("stata_e", envir = globalenv()) else list()
      f <- stata_ad_fit(e, fit$level, src, isTRUE(fit$eform))
      if (fit$mode == "wide" && src != "e") fit$mode <- "detail"
      if (fit$mode == "detail") {
        estimate <- f$cmd %in% c("mean", "proportion", "ratio", "total") && src == "e"
        tables <- list(if (estimate) stata_ad_t_estimate(fit$data, f, cx) else stata_ad_t_regress(fit$data, e, f, fit, cx, src != "e"))
      }
    }
  }
  doc <- stata_ad_setup(stata_ad_doc(asdocx, tg$file, replace), asdocx, look, o$font)
  start <- length(doc$blocks) + 1L
  touched <- NULL
  add <- function(b) doc$blocks[[length(doc$blocks) + 1L]] <<- b
  for (b in stata_ad_text_blocks(text, o$fs, style, linebreak)) add(b)
  if (!is.null(row)) {
    doc <- stata_ad_row_into(doc, row, row_title, cx, o$fs)
    if (length(doc$blocks) == start - 1L) touched <- start - 1L
  }
  if (!is.null(cmd)) add(stata_ad_paragraph(stata_ad_runs(cmd), size = o$fs))
  # (P2C.17i) the command drew a graph: it goes in as a picture
  if (!is.null(picture)) add(stata_ad_picture(picture$width, picture$height))
  if (!is.null(fit) && fit$mode %in% c("nest", "wide")) {
    group <- if (is.null(by)) NULL else stata_ad_group_value(by)
    done <- if (fit$mode == "nest") {
      stata_ad_nest(doc, tg$file, fit$data, e, f, fit, cx, title, notes, group, replace)
    } else {
      stata_ad_wide(doc, tg$file, fit$data, e, fit, cx, title, group, replace)
    }
    doc <- done$doc
    if (done$block < start) touched <- done$block
    return(stata_ad_finish(asdocx, tg, doc, start, touched, o$font, quiet, look))
  }
  if (length(tables)) {
    # tab1: each table but the last as it is
    for (t in tables[-length(tables)]) add(t)
    t <- tables[[length(tables)]]
    n <- length(doc$blocks)
    last <- if (n) doc$blocks[[n]] else NULL
    if (rowappend && !is.null(last) && last$type == "t" && identical(last$kind, t$kind)) {
      doc$blocks[[n]]$rows <- c(last$rows, t$rows[-seq_len(t$header)])
      touched <- start - 1L
    } else {
      if (!is.null(title)) t$title <- stata_ad_runs(title)
      if (!is.null(by)) t$title <- c(t$title, list(stata_ad_run(paste0(": ", by))))
      if (!is.null(o$fs)) t$size <- o$fs
      t$heading_style <- fhc
      t$stub_style <- fhr
      if (!is.null(notes)) t$notes <- c(t$notes, notes)
      if (is.null(keeprow)) {
        add(t)
      } else {
        # the header and the rows asked for, as the numbered table counts them
        wanted <- stata_ad_keeprow_list(keeprow)
        i <- seq_along(t$rows)
        t$rows <- t$rows[i <= t$header | i %in% wanted]
        open <- stata_ad$keeprow
        if (!is.null(open) && identical(open$file, tg$file) && open$block <= length(doc$blocks) &&
            identical(doc$blocks[[open$block]]$type, "t")) {
          # later lines add their rows to the table being collected
          doc$blocks[[open$block]]$rows <- c(doc$blocks[[open$block]]$rows, t$rows[-seq_len(t$header)])
          touched <- open$block
        } else {
          stata_ad$keeprow <- list(file = tg$file, block = length(doc$blocks) + 1L)
          add(t)
        }
      }
    }
    if (show && !quiet && !isTRUE(stata_ad$collect)) stata_ad_show(stata_ad_nf_table(stata_ad$nf, t))
  }
  stata_ad_finish(asdocx, tg, doc, start, touched, o$font, quiet, look)
}
