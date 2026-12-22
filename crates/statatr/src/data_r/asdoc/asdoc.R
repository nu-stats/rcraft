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
# the document a line adds to: a new one with `replace` or for a new file
stata_ad_doc <- function(asdocx, file, replace) {
  if (replace || is.null(stata_ad$docs[[file]])) stata_ad_new_doc(asdocx) else stata_ad$docs[[file]]
}
# one asdoc line: blocks are the paragraphs and tables it adds; `font` is
# asdoc's document font (asdoc) or the added paragraphs' (asdocx)
stata_ad_add <- function(asdocx, save = NULL, replace = FALSE, blocks = list(), font = NULL, quiet = FALSE) {
  tg <- stata_ad_target(save)
  doc <- stata_ad_doc(asdocx, tg$file, replace)
  if (!asdocx && !is.null(font)) doc$font <- font
  start <- length(doc$blocks) + 1L
  doc$blocks <- c(doc$blocks, blocks)
  stata_ad_finish(asdocx, tg, doc, start, NULL, font, quiet)
}
# writes the document and keeps it: under asdocx, font() goes to the
# paragraphs and tables this line added (from block `start`) or added to
# (`touched`)
stata_ad_finish <- function(asdocx, tg, doc, start, touched = NULL, font = NULL, quiet = FALSE) {
  file <- tg$file
  format <- tg$format
  if (asdocx && !is.null(font)) {
    k <- seq_along(doc$blocks)
    for (i in unique(c(k[k >= start], touched[touched < start]))) {
      if (doc$blocks[[i]]$type %in% c("p", "t")) doc$blocks[[i]]$font <- font
    }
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
# the options that last for the session under asdocx (StatCraft's
# sticky.rs, owner's Q2): fs, font, dec and tzok. NULL when not typed, NA
# when typed without a value that reads: one typed replaces the lasting
# one, one not typed takes it. Under asdoc every line starts afresh.
stata_ad_lasting <- function(asdocx, o) {
  if (asdocx) {
    if (is.null(stata_ad$sticky)) stata_ad$sticky <- list()
    for (n in names(o)) {
      if (is.null(o[[n]])) o[n] <- list(stata_ad$sticky[[n]]) else stata_ad$sticky[n] <- list(o[[n]])
    }
  }
  for (n in names(o)) if (!is.null(o[[n]]) && anyNA(o[[n]])) o[n] <- list(NULL)
  o
}
# `asdoc, text(...)`
stata_ad_text_line <- function(asdocx, save = NULL, replace = FALSE, text = NULL, fs = NULL, font = NULL,
                               dec = NULL, tzok = NULL) {
  o <- stata_ad_lasting(asdocx, list(fs = fs, font = font, dec = dec, tzok = tzok))
  blocks <- if (is.null(text)) list() else list(stata_ad_paragraph(stata_ad_runs(text), size = o$fs))
  stata_ad_add(asdocx, save, replace, blocks, o$font)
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
stata_ad_cnum <- function(x, cx) stata_ad_number(x, cx$dec, cx$tzok)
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
      text <- stata_ad_number(rn$r, cx$dec, TRUE)
      if (!is.null(star) && is.finite(p) && p <= star) {
        text <- paste0(text, "*")
        any_star <- TRUE
      }
      cells <- c(cells, text)
      sigs <- c(sigs, if (i == j || !is.finite(p)) "" else paste0("(", stata_ad_number(p, cx$dec, TRUE), ")"))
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
      cells <- c(sprintf("%d", as.integer(k)), stata_ad_number(100 * k / n, 2, TRUE))
      if (!nocf) cells <- c(cells, stata_ad_number(100 * cum / n, 2, TRUE))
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
      put("t value", stata_ad_cnum(get("t"), cx))
    } else if (k == "p") {
      put("p value", stata_ad_cnum(get("p"), cx))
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
  cell <- function(rs) {
    vapply(items, function(it) {
      if (it[1] == "freq") return(sprintf("%d", length(rs)))
      stata_ad_stat_cell(stata_ad_stats(stata_ad_values(d, it[2], rs)), it[1], cx)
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

# under by: the first group's line alone replaces the file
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
                          show = FALSE, quiet = FALSE) {
  o <- stata_ad_lasting(asdocx, list(fs = fs, font = font, dec = dec, tzok = tzok))
  cx <- list(dec = if (is.null(o$dec)) 3 else o$dec, tzok = isTRUE(o$tzok), label = label, abb = abb)
  if (!is.null(by)) {
    replace <- replace && isTRUE(stata_ad$by_first)
    stata_ad$by_first <- FALSE
  }
  tg <- stata_ad_target(save)
  tables <- if (is.null(build)) list() else build(cx)
  doc <- stata_ad_doc(asdocx, tg$file, replace)
  if (!asdocx && !is.null(o$font)) doc$font <- o$font
  start <- length(doc$blocks) + 1L
  touched <- NULL
  add <- function(b) doc$blocks[[length(doc$blocks) + 1L]] <<- b
  if (!is.null(text)) add(stata_ad_paragraph(stata_ad_runs(text), size = o$fs))
  if (!is.null(row)) {
    doc <- stata_ad_row_into(doc, row, row_title, cx, o$fs)
    if (length(doc$blocks) == start - 1L) touched <- start - 1L
  }
  if (!is.null(cmd)) add(stata_ad_paragraph(stata_ad_runs(cmd), size = o$fs))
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
      add(t)
    }
    if (show && !quiet) stata_ad_show(t)
  }
  stata_ad_finish(asdocx, tg, doc, start, touched, o$font, quiet)
}
