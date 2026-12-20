# asdoc and asdocx (P2C.17, plan/asdocx-parity.md): the documents asdoc
# writes and the files they go to. Each writer is a port of StatCraft's
# (statcraft@17188c5, crates/report/src/write.rs, rich.rs and
# crates/dta/src/zip/mod.rs, our own code), so the two programs write the
# same bytes: Word and Excel files are zips of stored parts dated
# 1 January 2026, with no author, program name or time inside.
#
# A document: list(font, size, paper, landscape, blocks). A block is a
# paragraph list(type = "p", runs, size, font, style), a table
# list(type = "t", ...) or a page break list(type = "pb"). A run is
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
    } else if (b$type == "t") stata_ad_rtf_table(doc, fonts, b) else "\\page\n")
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
  body <- vapply(doc$blocks, function(b) {
    if (b$type == "p") {
      st <- stata_ad_styled(b, doc$size)
      stata_ad_w_para(if (is.null(b$font)) doc$font else b$font, st$runs, st$size, "left", 120, b$style)
    } else if (b$type == "t") stata_ad_docx_table(doc, b) else "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"
  }, "")
  pg <- stata_ad_page_twips(doc)
  orient <- if (isTRUE(doc$landscape)) " w:orient=\"landscape\"" else ""
  document <- paste0(stata_ad_xml_head,
    "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>",
    paste(body, collapse = ""), "<w:sectPr><w:pgSz w:w=\"", stata_ad_int(pg[1]), "\" w:h=\"", stata_ad_int(pg[2]),
    "\"", orient, "/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>")
  styled <- any(vapply(doc$blocks, function(b) b$type == "p" && !is.null(b$style), TRUE))
  overrides <- if (styled) "<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>" else ""
  types <- paste0(stata_ad_xml_head,
    "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>",
    overrides, "</Types>")
  rels <- paste0(stata_ad_xml_head,
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>")
  files <- list(stata_ad_part("[Content_Types].xml", types), stata_ad_part("_rels/.rels", rels),
                stata_ad_part("word/document.xml", document))
  if (styled) {
    files[[4]] <- stata_ad_part("word/_rels/document.xml.rels", paste0(stata_ad_xml_head,
      "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>"))
    files[[5]] <- stata_ad_part("word/styles.xml", stata_ad_docx_styles())
  }
  stata_ad_zip(files)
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
    } else if (b$type == "t") stata_ad_html_table(b) else "<div style=\"break-after:page\"></div>\n"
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
stata_ad_latex <- function(doc) {
  paper <- switch(doc$paper, letter = NULL, legal = "legalpaper", a3 = "a3paper", a4 = "a4paper", b4jis = "b4j")
  options <- c(paper, if (isTRUE(doc$landscape)) "landscape")
  geometry <- isTRUE(doc$landscape) || doc$paper %in% c("a3", "b4jis")
  opt <- if (length(options)) paste0("[", paste(options, collapse = ","), "]") else ""
  out <- paste0("\\documentclass", opt, "{article}\n\\usepackage[T1]{fontenc}\n\\usepackage[utf8]{inputenc}\n\\usepackage{booktabs}\n",
                if (geometry) "\\usepackage{geometry}\n" else "", "\\begin{document}\n\n")
  parts <- vapply(doc$blocks, function(b) {
    if (b$type == "p") {
      text <- stata_ad_tex_runs(b$runs)
      line <- if (is.null(b$style)) text else switch(as.character(min(b$style, 5)),
        "0" = paste0("\\begin{center}\\LARGE\\bfseries ", text, "\\end{center}"),
        "1" = paste0("\\section*{", text, "}"), "2" = paste0("\\subsection*{", text, "}"),
        "3" = paste0("\\subsubsection*{", text, "}"), "4" = paste0("\\paragraph*{", text, "}"),
        paste0("\\subparagraph*{", text, "}"))
      paste0(line, "\n\n")
    } else if (b$type == "t") stata_ad_latex_table(b) else "\\clearpage\n\n"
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
    }
  }
  paste(out, collapse = "")
}

# ---- writing and the command

stata_ad_render <- function(doc, format) {
  switch(format,
    rtf = stata_ad_bytes(stata_ad_rtf(doc)), docx = stata_ad_docx(doc), xlsx = stata_ad_xlsx(doc),
    html = stata_ad_bytes(stata_ad_html(doc)), latex = stata_ad_bytes(stata_ad_latex(doc)),
    markdown = stata_ad_bytes(stata_ad_markdown(doc)))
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
# one asdoc line: blocks are the paragraphs and tables it adds; `font` is
# asdoc's document font (asdoc) or the added paragraphs' (asdocx)
stata_ad_add <- function(asdocx, save = NULL, replace = FALSE, blocks = list(), font = NULL, quiet = FALSE) {
  file <- stata_ad_file(save)
  ext <- stata_ad_ext(file)
  format <- stata_ad_format(file)
  if (is.na(format)) {
    stop(sprintf("asdoc cannot write .%s files; use .docx, .doc, .rtf, .xlsx, .html, .tex or .md (Stata: r(198))", ext), call. = FALSE)
  }
  doc <- if (replace || is.null(stata_ad$docs[[file]])) stata_ad_new_doc(asdocx) else stata_ad$docs[[file]]
  if (!asdocx && !is.null(font)) doc$font <- font
  for (b in blocks) {
    if (asdocx && !is.null(font) && b$type == "p") b$font <- font
    doc$blocks[[length(doc$blocks) + 1L]] <- b
  }
  # asdocx sets table titles in bold unless title_bold(0) said not
  if (asdocx) {
    for (k in seq_along(doc$blocks)) {
      if (doc$blocks[[k]]$type == "t" && is.null(doc$blocks[[k]]$title_bold)) doc$blocks[[k]]$title_bold <- TRUE
    }
  }
  bytes <- stata_ad_render(doc, format)
  ok <- tryCatch({
    writeBin(bytes, file)
    TRUE
  }, error = function(e) conditionMessage(e), warning = function(w) conditionMessage(w))
  if (!isTRUE(ok)) stop(sprintf("file %s could not be written (%s) (Stata: r(603))", file, ok), call. = FALSE)
  if (!quiet) cat("Click to Open File:  ", basename(file), "\n", sep = "")
  stata_ad$docs[[file]] <- doc
  stata_ad$current <- file
  invisible(NULL)
}
# `asdoc, text(...)`: fs and font are NULL when not typed, NA when typed
# without a value that reads. Under asdocx they last for the session: one
# typed replaces the lasting one, one not typed takes it.
stata_ad_text_line <- function(asdocx, save = NULL, replace = FALSE, text = NULL, fs = NULL, font = NULL) {
  if (asdocx) {
    if (is.null(stata_ad$sticky)) stata_ad$sticky <- list()
    if (is.null(fs)) fs <- stata_ad$sticky$fs else stata_ad$sticky["fs"] <- list(fs)
    if (is.null(font)) font <- stata_ad$sticky$font else stata_ad$sticky["font"] <- list(font)
  }
  if (!is.null(fs) && is.na(fs)) fs <- NULL
  if (!is.null(font) && is.na(font)) font <- NULL
  blocks <- if (is.null(text)) list() else list(stata_ad_paragraph(stata_ad_runs(text), size = fs))
  stata_ad_add(asdocx, save, replace, blocks, font)
}
