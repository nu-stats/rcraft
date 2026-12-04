//! RCraft's own PDF writer (P2A.10): it lays out a document itself, with no
//! LaTeX and no other program, and embeds its fonts (Noto Sans and Noto Sans
//! Mono, whole files, see [`font`]), so a PDF looks the same on every machine.
//!
//! Ported from StatCraft's `putpdf` writer (`crates/report/src/put.rs`, the
//! same owner's project): Letter pages with one-inch margins, paragraphs of
//! runs wrapped to the text width, and tables of ruled cells. Added here:
//! the embedded TrueType fonts (written as `Type0` fonts with `Identity-H`
//! glyph codes and a `ToUnicode` map, so text can be searched and copied), a
//! contents page with page numbers and links, bookmarks, a topic index, code
//! blocks in the mono font, pictures (8-bit PNGs, passed through as they are)
//! and page numbers.
//!
//! [`package_manual`] makes a package's reference manual from R's help text;
//! the RCraft manual is made from its pages by `rcraft_engine::manual_pdf`.

pub mod font;
pub mod read;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::OnceLock;

use flate2::write::ZlibEncoder;
use flate2::Compression;

pub use font::Face;
use font::Font;
pub use read::{inspect, FontCheck, Inspection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

/// A run of text in one face.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    /// In the mono font (code inside a line).
    pub mono: bool,
    pub underline: bool,
    /// A line break after the text.
    pub linebreak: bool,
}

impl Run {
    pub fn plain(text: impl Into<String>) -> Self {
        Run {
            text: text.into(),
            ..Run::default()
        }
    }

    pub fn bold(text: impl Into<String>) -> Self {
        Run {
            bold: true,
            ..Run::plain(text)
        }
    }

    pub fn italic(text: impl Into<String>) -> Self {
        Run {
            italic: true,
            ..Run::plain(text)
        }
    }

    pub fn mono(text: impl Into<String>) -> Self {
        Run {
            mono: true,
            ..Run::plain(text)
        }
    }

    fn face(&self) -> Face {
        Face::of(self.bold, self.italic, self.mono)
    }
}

/// How big a paragraph's type is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Normal,
    Title,
    Subtitle,
    Small,
}

impl Style {
    fn size(self) -> f64 {
        match self {
            Style::Normal => SIZE,
            Style::Title => 28.0,
            Style::Subtitle => 15.0,
            Style::Small => 8.5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Para {
    pub style: Style,
    pub align: Option<HAlign>,
    pub runs: Vec<Run>,
    /// A list item's mark (`•`, `3.`), hung in the left margin of its text.
    pub bullet: Option<String>,
    /// The anchor of a heading ([`Heading::anchor`]) a click on the paragraph
    /// goes to; one that names no heading is no link.
    pub link: Option<String>,
    /// Words of the paragraph for the index, each on the page the line that
    /// ends it is drawn on.
    pub index: Vec<String>,
}

impl Para {
    pub fn new(runs: Vec<Run>) -> Self {
        Para {
            runs,
            ..Para::default()
        }
    }
}

/// A table cell; `span` is how many columns it covers, and the cells it
/// covers are `covered`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GridCell {
    pub text: String,
    pub span: usize,
    pub covered: bool,
    pub align: Option<HAlign>,
    pub bold: bool,
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
    /// The anchor of a heading ([`Heading::anchor`]) a click on the cell goes
    /// to; its text is then in the colour of a link. One that names no
    /// heading is no link.
    pub link: Option<String>,
}

/// A table: its rows of cells, and whether every cell is ruled round
/// (the default grid) or only where its cells say.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Grid {
    pub rows: Vec<Vec<GridCell>>,
    pub grid: bool,
    /// Each column's share of the width; empty (or the wrong length) for equal columns.
    pub widths: Vec<f64>,
}

impl Grid {
    /// An empty table of `rows` by `cols`, ruled as a grid.
    pub fn new(rows: usize, cols: usize) -> Self {
        let cell = GridCell {
            span: 1,
            ..GridCell::default()
        };
        Grid {
            rows: vec![vec![cell; cols]; rows],
            grid: true,
            widths: Vec::new(),
        }
    }

    pub fn ncols(&self) -> usize {
        self.rows.first().map_or(0, Vec::len)
    }

    pub fn cell_mut(&mut self, row: usize, col: usize) -> Option<&mut GridCell> {
        self.rows.get_mut(row).and_then(|r| r.get_mut(col))
    }
}

/// A heading. Those `in_contents` are listed on the contents page and as
/// bookmarks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heading {
    /// 1 to 3.
    pub level: u8,
    pub text: String,
    pub in_contents: bool,
    /// Start a new page for it.
    pub new_page: bool,
    /// A name paragraphs can link to ([`Para::link`]).
    pub anchor: Option<String>,
}

/// A picture: an 8-bit grey or RGB PNG (others show their caption alone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub png: Vec<u8>,
    pub caption: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Heading(Heading),
    Paragraph(Para),
    /// Code in the mono font on a shaded block, its lines kept.
    Code(String),
    /// Text in the mono font as it is, its lines and spaces kept (R's help).
    Plain(String),
    Table(Grid),
    Picture(Picture),
    /// A word for the index, on the page where it falls.
    IndexTerm(String),
    /// The tag the index terms after it carry, shown after each in brackets
    /// (a volume's code, `D` for `[D]`), and the heading anchor a click on
    /// the tag goes to; an empty tag ends it.
    IndexTag {
        tag: String,
        anchor: Option<String>,
    },
    PageBreak,
    /// The running head, left and right, at the top of every numbered page
    /// from the next page on (and of this one, when nothing is drawn on it
    /// yet); two empty strings end it.
    RunningHead(String, String),
}

/// A document: front matter (a title page), then the contents, the body and
/// the index.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub title: String,
    /// Pages before the contents; they have no page number shown.
    pub front: Vec<Item>,
    pub body: Vec<Item>,
    pub contents: bool,
    pub index: bool,
}

/// A line of the contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub level: u8,
    pub text: String,
    /// The page it is on, from 1.
    pub page: usize,
}

/// A line of the index: a term, its tag, and the pages it is on (from 1),
/// each a link to its page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub term: String,
    /// The tag the term was under ([`Item::IndexTag`]), empty for none.
    pub tag: String,
    pub pages: Vec<usize>,
}

/// A written PDF and what is in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub bytes: Vec<u8>,
    pub pages: usize,
    pub contents: Vec<Entry>,
    /// The index, in its order.
    pub index: Vec<IndexEntry>,
}

// ---------------------------------------------------------------- layout

const PAGE_W: f64 = 612.0;
const PAGE_H: f64 = 792.0;
const MARGIN: f64 = 72.0;
const TOP: f64 = PAGE_H - MARGIN;
const BOTTOM: f64 = MARGIN;
const WIDTH: f64 = PAGE_W - 2.0 * MARGIN;
const SIZE: f64 = 10.5;
const CODE_SIZE: f64 = 8.5;
const CELL_SIZE: f64 = 9.5;
const CONTENTS_LEAD: f64 = 15.0;
const CONTENTS_TITLE: f64 = 40.0;
/// Most pages one document may have.
const MAX_PAGES: usize = 20_000;
/// Most pages listed after one index term.
const MAX_TERM_PAGES: usize = 12;
/// The colour of a link's text (a dark blue), as PDF's red, green and blue.
const LINK_RGB: &str = "0.05 0.30 0.70";

#[derive(Default)]
struct PageOut {
    content: String,
    links: Vec<Link>,
    images: BTreeSet<usize>,
    numbered: bool,
    /// The running head, left and right.
    head: Option<(String, String)>,
}

/// A link on a page to a place in the document.
struct Link {
    rect: [f64; 4],
    page: usize,
    y: f64,
}

struct Image {
    width: u32,
    height: u32,
    colors: u8,
    /// The PNG's compressed pixel data, which PDF reads as it is.
    data: Vec<u8>,
}

struct Layout {
    fonts: [&'static Font; 4],
    pages: Vec<PageOut>,
    y: f64,
    numbered: bool,
    used: [BTreeMap<u16, char>; 4],
    images: Vec<Image>,
    /// Contents entries, with the height on their page.
    entries: Vec<(Entry, f64)>,
    /// Each index term, its tag and its page (from 1).
    terms: Vec<(String, String, usize)>,
    /// The tag index terms get now.
    tag: String,
    /// The heading anchor each tag links to in the index.
    tag_anchors: BTreeMap<String, String>,
    /// The running head new pages get.
    head: Option<(String, String)>,
    /// Each heading's anchor: its page and height.
    anchors: BTreeMap<String, (usize, f64)>,
    /// Links to anchors, by page and rectangle, made once every anchor is known.
    pending: Vec<(usize, [f64; 4], String)>,
}

fn slot(face: Face) -> usize {
    match face {
        Face::Regular => 0,
        Face::Bold => 1,
        Face::Italic => 2,
        Face::Mono => 3,
    }
}

/// Text as it is drawn: tabs as spaces, other control characters dropped.
fn printable(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|c| !c.is_control())
}

impl Layout {
    fn new(fonts: [&'static Font; 4]) -> Self {
        Layout {
            fonts,
            pages: vec![PageOut::default()],
            y: TOP,
            numbered: false,
            used: Default::default(),
            images: Vec::new(),
            entries: Vec::new(),
            terms: Vec::new(),
            tag: String::new(),
            tag_anchors: BTreeMap::new(),
            head: None,
            anchors: BTreeMap::new(),
            pending: Vec::new(),
        }
    }

    fn font(&self, face: Face) -> &'static Font {
        match face {
            Face::Regular => self.fonts[0],
            Face::Bold => self.fonts[1],
            Face::Italic => self.fonts[2],
            Face::Mono => self.fonts[3],
        }
    }

    fn page(&self) -> usize {
        self.pages.len().saturating_sub(1)
    }

    fn push(&mut self, s: &str) {
        if let Some(p) = self.pages.last_mut() {
            p.content.push_str(s);
        }
    }

    fn break_page(&mut self) {
        if let Some(p) = self.pages.last_mut() {
            p.numbered = self.numbered;
        }
        if self.pages.len() < MAX_PAGES {
            self.pages.push(PageOut {
                head: self.head.clone(),
                ..PageOut::default()
            });
        } else if let Some(p) = self.pages.last_mut() {
            // past the cap, the rest is drawn over the last page rather than
            // growing without end
            p.content.clear();
        }
        self.y = TOP;
    }

    /// Whether nothing has been drawn on this page yet.
    fn at_top(&self) -> bool {
        self.y >= TOP - 0.01
    }

    /// Room for `h` more points on this page, or a new page.
    fn room(&mut self, h: f64) {
        if self.y - h < BOTTOM && !self.at_top() {
            self.break_page();
        }
    }

    /// The glyph for a character, `?` when the font has none.
    fn glyph(&self, face: Face, c: char) -> (u16, char) {
        let f = self.font(face);
        match f.glyph(c) {
            Some(g) => (g, c),
            None => (f.glyph('?').unwrap_or(0), '?'),
        }
    }

    fn char_width(&self, face: Face, size: f64, c: char) -> f64 {
        if c.is_control() && c != '\t' {
            return 0.0;
        }
        let c = if c == '\t' { ' ' } else { c };
        self.font(face).advance(self.glyph(face, c).0) * size / 1000.0
    }

    fn width(&self, face: Face, size: f64, text: &str) -> f64 {
        text.chars().map(|c| self.char_width(face, size, c)).sum()
    }

    fn text_in(&mut self, x: f64, y: f64, size: f64, face: Face, text: &str, grey: bool) {
        let s = self.text_op(x, y, size, face, text, grey);
        self.push(&s);
    }

    /// The PDF operators that draw `text`, its glyphs marked as used; empty
    /// when nothing in it can be drawn.
    fn text_op(&mut self, x: f64, y: f64, size: f64, face: Face, text: &str, grey: bool) -> String {
        let mut hex = String::new();
        for c in printable(text) {
            let (g, shown) = self.glyph(face, c);
            if let Some(used) = self.used.get_mut(slot(face)) {
                used.entry(g).or_insert(shown);
            }
            let _ = write!(hex, "{g:04X}");
        }
        if hex.is_empty() {
            return String::new();
        }
        let colour = if grey { "0.38 g " } else { "" };
        let reset = if grey { " 0 g" } else { "" };
        format!(
            "BT /{} {size:.1} Tf {x:.2} {y:.2} Td {colour}<{hex}> Tj{reset} ET\n",
            face.key()
        )
    }

    fn text(&mut self, x: f64, y: f64, size: f64, face: Face, text: &str) {
        self.text_in(x, y, size, face, text, false);
    }

    /// Text in the colour of a link, so it is seen to be one.
    fn link_text(&mut self, x: f64, y: f64, size: f64, face: Face, text: &str) {
        let op = self.text_op(x, y, size, face, text, false);
        if !op.is_empty() {
            let op = op
                .replacen(" Td <", &format!(" Td {LINK_RGB} rg <"), 1)
                .replacen("> Tj ET", "> Tj 0 g ET", 1);
            self.push(&op);
        }
    }

    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let s = format!("{x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S\n");
        self.push(&s);
    }

    fn shade(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let s = format!("0.94 g {x:.2} {y:.2} {w:.2} {h:.2} re f 0 g\n");
        self.push(&s);
    }

    /// Text cut to `width`, with `…` when it was cut.
    fn fit(&self, face: Face, size: f64, text: &str, width: f64) -> String {
        if self.width(face, size, text) <= width {
            return text.to_string();
        }
        let room = width - self.width(face, size, "…");
        let mut out = String::new();
        let mut used = 0.0;
        for c in text.chars() {
            used += self.char_width(face, size, c);
            if used > room {
                break;
            }
            out.push(c);
        }
        out.push('…');
        out
    }
}

/// A line of a paragraph: pieces of text, each in a face, underlined or not.
type Line = Vec<(String, Face, bool)>;

/// The runs' words wrapped into lines no wider than `width`. A word wider
/// than a line is broken between characters.
fn wrap(l: &Layout, runs: &[Run], size: f64, width: f64) -> Vec<Line> {
    let mut lines: Vec<Line> = vec![Vec::new()];
    let mut used = 0.0;
    for r in runs {
        let face = r.face();
        // words keep the spaces after them
        let mut pieces: Vec<String> = Vec::new();
        let mut word = String::new();
        for c in r.text.chars() {
            if c == '\n' {
                pieces.push(std::mem::take(&mut word));
                pieces.push("\n".into());
                continue;
            }
            word.push(c);
            if c == ' ' {
                pieces.push(std::mem::take(&mut word));
            }
        }
        if !word.is_empty() {
            pieces.push(word);
        }
        for p in pieces {
            if p == "\n" {
                lines.push(Vec::new());
                used = 0.0;
                continue;
            }
            let w = l.width(face, size, &p);
            if used + w > width && used > 0.0 {
                lines.push(Vec::new());
                used = 0.0;
            }
            if w > width {
                // break a long word (an address, a long name) where it must
                let mut part = String::new();
                let mut part_w = 0.0;
                for c in p.chars() {
                    let cw = l.char_width(face, size, c);
                    if used + part_w + cw > width && !part.is_empty() {
                        if let Some(line) = lines.last_mut() {
                            line.push((std::mem::take(&mut part), face, r.underline));
                        }
                        lines.push(Vec::new());
                        used = 0.0;
                        part_w = 0.0;
                    }
                    part.push(c);
                    part_w += cw;
                }
                used += part_w;
                if let Some(line) = lines.last_mut() {
                    line.push((part, face, r.underline));
                }
                continue;
            }
            used += w;
            if let Some(line) = lines.last_mut() {
                // a piece in the same face joins the one before it
                match line.last_mut() {
                    Some((t, f, u)) if *f == face && *u == r.underline => t.push_str(&p),
                    _ => line.push((p, face, r.underline)),
                }
            }
        }
        if r.linebreak {
            lines.push(Vec::new());
            used = 0.0;
        }
    }
    // a space at the end of a line is not drawn
    for line in &mut lines {
        if let Some((t, _, _)) = line.last_mut() {
            let kept = t.trim_end().len();
            t.truncate(kept);
        }
    }
    lines
}

fn lay_paragraph(l: &mut Layout, p: &Para) {
    let size = p.style.size();
    let lead = size * 1.4;
    let indent = if p.bullet.is_some() { 16.0 } else { 0.0 };
    let width = WIDTH - indent;
    let lines = wrap(l, &p.runs, size, width);
    // the words for the index not yet found in what is drawn, and what is
    // drawn so far, its spaces made single
    let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut wanted: Vec<(String, String)> = p
        .index
        .iter()
        .map(|t| (t.trim().to_string(), words(t)))
        .filter(|(t, _)| !t.is_empty())
        .collect();
    let mut drawn = String::new();
    for (k, line) in lines.iter().enumerate() {
        l.room(lead);
        l.y -= lead;
        let text: String = line.iter().map(|(t, _, _)| t.as_str()).collect();
        drawn = words(&format!("{drawn} {text}"));
        let page = l.page() + 1;
        let tag = l.tag.clone();
        wanted.retain(|(term, w)| {
            let found = drawn.contains(w.as_str());
            if found {
                l.terms.push((term.clone(), tag.clone(), page));
            }
            !found
        });
        let total: f64 = line.iter().map(|(t, f, _)| l.width(*f, size, t)).sum();
        let mut x = MARGIN
            + indent
            + match p.align {
                Some(HAlign::Center) => (width - total) / 2.0,
                Some(HAlign::Right) => width - total,
                _ => 0.0,
            };
        let y = l.y + size * 0.3;
        if k == 0 {
            if let Some(b) = &p.bullet {
                l.text(MARGIN + 3.0, y, size, Face::Regular, b);
            }
        }
        if let Some(anchor) = &p.link {
            let page = l.page();
            l.pending
                .push((page, [x, y - 3.0, x + total, y + size], anchor.clone()));
        }
        for (t, f, u) in line {
            l.text(x, y, size, *f, t);
            let w = l.width(*f, size, t);
            if *u {
                l.line(x, y - 1.5, x + w, y - 1.5);
            }
            x += w;
        }
    }
    // a word not drawn as it was given is on the page the paragraph ends on
    let page = l.page() + 1;
    for (term, _) in wanted {
        let tag = l.tag.clone();
        l.terms.push((term, tag, page));
    }
    l.y -= size * if p.bullet.is_some() { 0.25 } else { 0.55 };
}

fn lay_heading(l: &mut Layout, h: &Heading) {
    if h.new_page && !l.at_top() {
        l.break_page();
    }
    let size = match h.level {
        0 | 1 => 18.0,
        2 => 13.5,
        _ => 11.0,
    };
    let lead = size * 1.3;
    let before = if l.at_top() {
        0.0
    } else {
        match h.level {
            0 | 1 => 16.0,
            2 => 10.0,
            _ => 5.0,
        }
    };
    // keep a heading with the first lines after it
    l.room(before + lead + 3.0 * SIZE * 1.4);
    if !l.at_top() {
        l.y -= before;
    }
    if let Some(anchor) = &h.anchor {
        let at = (l.page(), l.y);
        l.anchors.entry(anchor.clone()).or_insert(at);
    }
    let runs = [Run::bold(h.text.clone())];
    for (k, line) in wrap(l, &runs, size, WIDTH).iter().enumerate() {
        if k == 0 && h.in_contents {
            let entry = Entry {
                level: h.level.max(1),
                text: h.text.clone(),
                page: l.page() + 1,
            };
            l.entries.push((entry, l.y));
        }
        l.y -= lead;
        let mut x = MARGIN;
        for (t, f, _) in line {
            l.text(x, l.y + size * 0.28, size, *f, t);
            x += l.width(*f, size, t);
        }
    }
    l.y -= size * 0.35;
}

/// Lines of mono text, each broken to fit `width`.
fn mono_lines(l: &Layout, text: &str, size: f64, width: f64) -> Vec<String> {
    let advance = l.width(Face::Mono, size, " ").max(0.1);
    let per_line = ((width / advance).floor() as usize).max(8);
    let mut out = Vec::new();
    for raw in text.lines() {
        // tabs to the next stop of four
        let mut line = String::new();
        for c in raw.chars() {
            if c == '\t' {
                let pad = 4 - line.chars().count() % 4;
                line.extend(std::iter::repeat_n(' ', pad));
            } else {
                line.push(c);
            }
        }
        let chars: Vec<char> = line.trim_end().chars().collect();
        if chars.is_empty() {
            out.push(String::new());
        }
        for piece in chars.chunks(per_line) {
            out.push(piece.iter().collect());
        }
    }
    out
}

fn lay_mono(l: &mut Layout, text: &str, shaded: bool) {
    let size = CODE_SIZE;
    let lead = size * 1.3;
    let pad = if shaded { 5.0 } else { 0.0 };
    let lines = mono_lines(l, text, size, WIDTH - 2.0 * pad);
    let count = lines.len();
    for (k, line) in lines.iter().enumerate() {
        // a shaded block has a little room above its first line and below its last
        let above = if shaded && k == 0 { 3.0 } else { 0.0 };
        let below = if shaded && k + 1 == count { 3.0 } else { 0.0 };
        let h = lead + above + below;
        l.room(h);
        if shaded {
            l.shade(MARGIN, l.y - h, WIDTH, h);
        }
        l.y -= lead + above;
        l.text(MARGIN + pad, l.y + size * 0.3, size, Face::Mono, line);
        l.y -= below;
    }
    l.y -= SIZE * 0.6;
}

fn lay_table(l: &mut Layout, g: &Grid) {
    let cols = g.ncols().max(1);
    let shares: Vec<f64> =
        if g.widths.len() == cols && g.widths.iter().all(|w| w.is_finite() && *w > 0.0) {
            g.widths.clone()
        } else {
            vec![1.0; cols]
        };
    let total: f64 = shares.iter().sum();
    let col_w: Vec<f64> = shares.iter().map(|s| WIDTH * s / total).collect();
    let h = CELL_SIZE * 1.9;
    for row in &g.rows {
        l.room(h);
        let top = l.y;
        let bottom = top - h;
        let mut x = MARGIN;
        for (k, c) in row.iter().enumerate() {
            if c.covered {
                continue;
            }
            let w: f64 = col_w.iter().skip(k).take(c.span.max(1)).sum();
            let face = if c.bold { Face::Bold } else { Face::Regular };
            let text = l.fit(face, CELL_SIZE, &c.text, w - 8.0);
            let tw = l.width(face, CELL_SIZE, &text);
            let tx = match c.align {
                Some(HAlign::Right) => x + w - 4.0 - tw,
                Some(HAlign::Center) => x + (w - tw) / 2.0,
                _ => x + 4.0,
            };
            let ty = bottom + h * 0.32;
            match &c.link {
                Some(anchor) => {
                    l.link_text(tx, ty, CELL_SIZE, face, &text);
                    let page = l.page();
                    l.pending.push((
                        page,
                        [tx, ty - 3.0, tx + tw, ty + CELL_SIZE],
                        anchor.clone(),
                    ));
                }
                None => l.text(tx, ty, CELL_SIZE, face, &text),
            }
            let (t, b, lf, r) = if g.grid {
                (true, true, true, true)
            } else {
                (c.top, c.bottom, c.left, c.right)
            };
            if t {
                l.line(x, top, x + w, top);
            }
            if b {
                l.line(x, bottom, x + w, bottom);
            }
            if lf {
                l.line(x, top, x, bottom);
            }
            if r {
                l.line(x + w, top, x + w, bottom);
            }
            x += w;
        }
        l.y = bottom;
    }
    l.y -= SIZE * 0.8;
}

/// A PNG's size, colours and pixel data, when PDF can take it as it is
/// (8 bits, grey or RGB, not interlaced).
fn png(bytes: &[u8]) -> Option<Image> {
    let rest = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let mut at = 0usize;
    let mut header: Option<(u32, u32, u8)> = None;
    let mut data = Vec::new();
    while let Some(len) = rest.get(at..at + 4) {
        let len = usize::try_from(u32::from_be_bytes(len.try_into().ok()?)).ok()?;
        let kind = rest.get(at + 4..at + 8)?;
        let body = rest.get(at + 8..at.checked_add(8)?.checked_add(len)?)?;
        match kind {
            b"IHDR" => {
                let w = u32::from_be_bytes(body.get(0..4)?.try_into().ok()?);
                let h = u32::from_be_bytes(body.get(4..8)?.try_into().ok()?);
                let (depth, colour, interlace) = (*body.get(8)?, *body.get(9)?, *body.get(12)?);
                let colors = match colour {
                    0 => 1,
                    2 => 3,
                    _ => return None,
                };
                if depth != 8 || interlace != 0 || w == 0 || h == 0 || w > 20_000 || h > 20_000 {
                    return None;
                }
                header = Some((w, h, colors));
            }
            b"IDAT" => data.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at = at.checked_add(12)?.checked_add(len)?;
    }
    let (width, height, colors) = header?;
    (!data.is_empty()).then_some(Image {
        width,
        height,
        colors,
        data,
    })
}

fn lay_picture(l: &mut Layout, p: &Picture) {
    let caption_h = SIZE * 1.6;
    if let Some(img) = png(&p.png) {
        let (w, h) = (f64::from(img.width), f64::from(img.height));
        // screenshots are drawn at about 150 pixels to the inch, never wider
        // than the text or taller than a page
        let mut shown_w = (w * 0.48).min(WIDTH);
        let mut shown_h = h * shown_w / w;
        let tallest = TOP - BOTTOM - caption_h - 12.0;
        if shown_h > tallest {
            shown_w *= tallest / shown_h;
            shown_h = tallest;
        }
        l.room(shown_h + caption_h + 6.0);
        l.y -= 6.0 + shown_h;
        // a picture shown twice is in the file once
        let k = match l.images.iter().position(|i| i.data == img.data) {
            Some(k) => k,
            None => {
                l.images.push(img);
                l.images.len() - 1
            }
        };
        let x = MARGIN;
        let y = l.y;
        let s = format!(
            "q {shown_w:.2} 0 0 {shown_h:.2} {x:.2} {y:.2} cm /Im{k} Do Q\n0.6 G {x:.2} {y:.2} {shown_w:.2} {shown_h:.2} re S 0 G\n"
        );
        l.push(&s);
        if let Some(page) = l.pages.last_mut() {
            page.images.insert(k);
        }
    } else {
        l.room(caption_h);
    }
    // the caption, wrapped, in grey
    let size = SIZE * 0.85;
    for line in wrap(l, &[Run::italic(p.caption.clone())], size, WIDTH) {
        l.room(size * 1.35);
        l.y -= size * 1.35;
        let mut x = MARGIN;
        for (t, f, _) in &line {
            l.text_in(x, l.y + size * 0.3, size, *f, t, true);
            x += l.width(*f, size, t);
        }
    }
    l.y -= SIZE * 0.6;
}

fn lay(l: &mut Layout, item: &Item) {
    match item {
        Item::Heading(h) => lay_heading(l, h),
        Item::Paragraph(p) => lay_paragraph(l, p),
        Item::Code(t) => lay_mono(l, t, true),
        Item::Plain(t) => lay_mono(l, t, false),
        Item::Table(g) => lay_table(l, g),
        Item::Picture(p) => lay_picture(l, p),
        Item::IndexTerm(t) => {
            let term = t.trim();
            if !term.is_empty() {
                let tag = l.tag.clone();
                l.terms.push((term.to_string(), tag, l.page() + 1));
            }
        }
        Item::IndexTag { tag, anchor } => {
            l.tag = tag.trim().to_string();
            if let Some(a) = anchor {
                if !l.tag.is_empty() {
                    l.tag_anchors.insert(l.tag.clone(), a.clone());
                }
            }
        }
        Item::PageBreak => l.break_page(),
        Item::RunningHead(left, right) => {
            let head =
                (!left.is_empty() || !right.is_empty()).then(|| (left.clone(), right.clone()));
            if l.at_top() {
                if let Some(p) = l.pages.last_mut() {
                    p.head = head.clone();
                }
            }
            l.head = head;
        }
    }
}

/// Size of the running head's type.
const HEAD_SIZE: f64 = 8.5;

/// Draws each numbered page's running head above the text, with a rule under it.
fn draw_heads(l: &mut Layout) {
    let y = PAGE_H - 46.0;
    let half = WIDTH / 2.0 - 6.0;
    for k in 0..l.pages.len() {
        let Some((left, right)) = l
            .pages
            .get(k)
            .filter(|p| p.numbered)
            .and_then(|p| p.head.clone())
        else {
            continue;
        };
        let left = l.fit(Face::Italic, HEAD_SIZE, &left, half);
        let right = l.fit(Face::Bold, HEAD_SIZE, &right, half);
        let rw = l.width(Face::Bold, HEAD_SIZE, &right);
        let mut ops = l.text_op(MARGIN, y, HEAD_SIZE, Face::Italic, &left, true);
        ops.push_str(&l.text_op(MARGIN + WIDTH - rw, y, HEAD_SIZE, Face::Bold, &right, false));
        let _ = writeln!(
            ops,
            "0.6 G 0.4 w {MARGIN:.2} {:.2} m {:.2} {:.2} l S 0 G 0.5 w",
            y - 5.0,
            MARGIN + WIDTH,
            y - 5.0
        );
        if let Some(p) = l.pages.get_mut(k) {
            p.content.push_str(&ops);
        }
    }
}

/// Turns the links to anchors into links on their pages; a link to an anchor
/// no heading has is dropped.
fn resolve_links(l: &mut Layout) {
    for (page, rect, anchor) in std::mem::take(&mut l.pending) {
        let Some(&(to, y)) = l.anchors.get(&anchor) else {
            continue;
        };
        if let Some(p) = l.pages.get_mut(page) {
            p.links.push(Link { rect, page: to, y });
        }
    }
}

/// How many contents entries fit on the first contents page and on the rest.
fn contents_capacity() -> (usize, usize) {
    let first = ((TOP - BOTTOM - CONTENTS_TITLE) / CONTENTS_LEAD).floor() as usize;
    let rest = ((TOP - BOTTOM) / CONTENTS_LEAD).floor() as usize;
    (first.max(1), rest.max(1))
}

fn contents_pages(entries: usize) -> usize {
    let (first, rest) = contents_capacity();
    if entries <= first {
        1
    } else {
        1 + (entries - first).div_ceil(rest)
    }
}

/// Draws the contents on the pages kept for it, from `first`.
fn draw_contents(l: &mut Layout, first: usize, count: usize) {
    let entries: Vec<(Entry, f64)> = l.entries.clone();
    let nested = entries.iter().any(|(e, _)| e.level > 1);
    let (cap_first, cap_rest) = contents_capacity();
    let mut k = 0usize;
    for page in first..first + count {
        // draw on a page of its own, then move what was drawn to the kept page
        let saved = std::mem::replace(&mut l.pages, vec![PageOut::default()]);
        l.y = TOP;
        let cap = if page == first {
            l.y -= 22.0;
            l.text(MARGIN, l.y, 18.0, Face::Bold, "Contents");
            l.y = TOP - CONTENTS_TITLE;
            cap_first
        } else {
            cap_rest
        };
        let mut links = Vec::new();
        for (e, target_y) in entries.iter().skip(k).take(cap) {
            l.y -= CONTENTS_LEAD;
            let indent = 16.0 * f64::from(e.level.saturating_sub(1));
            let face = if nested && e.level == 1 {
                Face::Bold
            } else {
                Face::Regular
            };
            let size = SIZE;
            let number = e.page.to_string();
            let nw = l.width(Face::Regular, size, &number);
            let x = MARGIN + indent;
            let text = l.fit(face, size, &e.text, WIDTH - indent - nw - 24.0);
            let tw = l.width(face, size, &text);
            // the whole line is a link: its words in the colour of one
            l.link_text(x, l.y, size, face, &text);
            // dot leaders between the words and the number
            let dot = l.width(Face::Regular, size, ". ").max(1.0);
            let from = x + tw + 6.0;
            let to = MARGIN + WIDTH - nw - 6.0;
            if to > from + dot {
                let n = ((to - from) / dot).floor() as usize;
                let dots = ". ".repeat(n);
                let start = to - n as f64 * dot;
                l.text_in(start, l.y, size, Face::Regular, &dots, true);
            }
            l.link_text(MARGIN + WIDTH - nw, l.y, size, Face::Regular, &number);
            links.push(Link {
                rect: [x, l.y - 3.0, MARGIN + WIDTH, l.y + size],
                page: e.page.saturating_sub(1),
                y: *target_y,
            });
            k += 1;
        }
        let drawn = std::mem::replace(&mut l.pages, saved);
        if let (Some(target), Some(done)) = (l.pages.get_mut(page), drawn.into_iter().next()) {
            target.content.push_str(&done.content);
            target.links.extend(links);
            target.numbered = true;
        }
    }
}

/// The index's terms, each with its tag and pages, sorted as an index is:
/// by the term, then the tag.
fn index_terms(terms: &[(String, String, usize)]) -> Vec<IndexEntry> {
    let mut by_key: BTreeMap<(String, String, String), BTreeSet<usize>> = BTreeMap::new();
    for (t, tag, page) in terms {
        let key = t
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        by_key
            .entry((key, t.clone(), tag.clone()))
            .or_default()
            .insert(*page);
    }
    by_key
        .into_iter()
        .map(|((_, term, tag), pages)| IndexEntry {
            term,
            tag,
            pages: pages.into_iter().collect(),
        })
        .collect()
}

/// The letter an index term is listed under.
fn index_letter(term: &str) -> String {
    match term.chars().find(|c| c.is_alphanumeric()) {
        Some(c) if c.is_ascii_digit() => "0–9".into(),
        Some(c) => c.to_uppercase().collect(),
        None => "Symbols".into(),
    }
}

/// Draws the index in two columns, a letter over each group: each term with
/// its tag in brackets, then its pages, each page number a link to its page.
fn draw_index(l: &mut Layout, terms: &[IndexEntry]) {
    let size = 9.0;
    let lead = size * 1.35;
    let gap = 18.0;
    let col_w = (WIDTH - gap) / 2.0;
    let hang = 10.0;
    let top = TOP - 34.0;
    l.y -= 22.0;
    l.text(MARGIN, l.y, 18.0, Face::Bold, "Index");
    l.y = top;
    let mut col = 0usize;
    let mut letter = String::new();
    // where a column starts: under the title on the first page, at the top
    // of the others
    let mut col_top = top;
    let mut next_line = |l: &mut Layout, col: &mut usize| {
        if l.y - lead < BOTTOM {
            if *col == 0 {
                *col = 1;
                l.y = col_top;
            } else {
                *col = 0;
                l.break_page();
                col_top = TOP;
                l.y = TOP;
            }
        }
        l.y -= lead;
    };
    for e in terms {
        let first = index_letter(&e.term);
        if first != letter {
            if !letter.is_empty() {
                l.y -= lead * 0.5;
            }
            next_line(l, &mut col);
            let x = MARGIN + col as f64 * (col_w + gap);
            l.text(x, l.y, size + 1.0, Face::Bold, &first);
            letter = first;
        }
        // the term and its tag, wrapped
        let mut runs = vec![Run::plain(e.term.clone())];
        if !e.tag.is_empty() {
            runs.push(Run::plain(" "));
            runs.push(Run::bold(format!("[{}]", e.tag)));
        }
        // the term is a link to its first page, the tag (in bold) to its
        // volume, so both are in the colour of a link
        let first_page = e.pages.first().copied();
        let tag_anchor = l.tag_anchors.get(&e.tag).cloned();
        let mut x = MARGIN;
        for (k, line) in wrap(l, &runs, size, col_w - hang).iter().enumerate() {
            next_line(l, &mut col);
            x = MARGIN + col as f64 * (col_w + gap) + if k == 0 { 0.0 } else { hang };
            for (t, f, _) in line {
                let w = l.width(*f, size, t);
                let rect = [x - 1.0, l.y - 2.5, x + w + 1.0, l.y + size];
                let page = l.page();
                match (*f, &tag_anchor, first_page) {
                    (Face::Bold, Some(anchor), _) => {
                        l.link_text(x, l.y, size, *f, t);
                        l.pending.push((page, rect, anchor.clone()));
                    }
                    (Face::Bold, None, _) => l.text(x, l.y, size, *f, t),
                    (_, _, Some(n)) if !t.trim().is_empty() => {
                        l.link_text(x, l.y, size, *f, t);
                        if let Some(p) = l.pages.get_mut(page) {
                            p.links.push(Link {
                                rect,
                                page: n.saturating_sub(1),
                                y: PAGE_H,
                            });
                        }
                    }
                    _ => l.text(x, l.y, size, *f, t),
                }
                x += w;
            }
        }
        // then its pages, on the same line while they fit, each a link
        let mut shown: Vec<Option<usize>> = e
            .pages
            .iter()
            .take(MAX_TERM_PAGES)
            .map(|&n| Some(n))
            .collect();
        if e.pages.len() > MAX_TERM_PAGES {
            shown.push(None);
        }
        let sep = l.width(Face::Regular, size, ", ");
        for n in shown {
            let text = n.map_or_else(|| "…".to_string(), |n| n.to_string());
            let w = l.width(Face::Regular, size, &text);
            let right = MARGIN + col as f64 * (col_w + gap) + col_w;
            if x + sep + w > right {
                next_line(l, &mut col);
                x = MARGIN + col as f64 * (col_w + gap) + hang;
            } else {
                l.text(x, l.y, size, Face::Regular, ",");
                x += sep;
            }
            if n.is_some() {
                l.link_text(x, l.y, size, Face::Regular, &text);
            } else {
                l.text(x, l.y, size, Face::Regular, &text);
            }
            if let Some(n) = n {
                let page = l.page();
                if let Some(p) = l.pages.get_mut(page) {
                    p.links.push(Link {
                        rect: [x - 1.0, l.y - 2.5, x + w + 1.0, l.y + size],
                        page: n.saturating_sub(1),
                        y: PAGE_H,
                    });
                }
            }
            x += w;
        }
    }
}

// ---------------------------------------------------------------- output

/// The font file, compressed once.
fn packed_font(face: Face) -> &'static [u8] {
    static PACKED: [OnceLock<Vec<u8>>; 4] = [
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
    ];
    match PACKED.get(slot(face)) {
        Some(cell) => cell.get_or_init(|| deflate(face.file())),
        None => &[],
    }
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    // writing to a Vec cannot fail
    if z.write_all(data).is_err() {
        return Vec::new();
    }
    z.finish().unwrap_or_default()
}

/// Text as a PDF text string: UTF-16, in hex.
fn text_string(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for unit in s.encode_utf16() {
        let _ = write!(out, "{unit:04X}");
    }
    out.push('>');
    out
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// A font's `ToUnicode` map, so its text can be searched and copied.
fn to_unicode(used: &BTreeMap<u16, char>) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let pairs: Vec<(&u16, &char)> = used.iter().collect();
    for chunk in pairs.chunks(100) {
        let _ = writeln!(out, "{} beginbfchar", chunk.len());
        for (g, c) in chunk {
            let mut units = [0u16; 2];
            let hex: String = c
                .encode_utf16(&mut units)
                .iter()
                .map(|u| format!("{u:04X}"))
                .collect();
            let _ = writeln!(out, "<{g:04X}> <{hex}>");
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

/// The objects of a PDF, numbered from 1.
#[derive(Default)]
struct Objects {
    list: Vec<Vec<u8>>,
}

impl Objects {
    fn reserve(&mut self) -> usize {
        self.list.push(Vec::new());
        self.list.len()
    }

    fn set(&mut self, id: usize, body: Vec<u8>) {
        if let Some(slot) = id.checked_sub(1).and_then(|k| self.list.get_mut(k)) {
            *slot = body;
        }
    }

    fn add(&mut self, body: Vec<u8>) -> usize {
        let id = self.reserve();
        self.set(id, body);
        id
    }
}

fn serialise(l: &Layout, title: &str) -> Vec<u8> {
    let mut o = Objects::default();
    let catalog = o.reserve();
    let pages_root = o.reserve();
    let info = o.add(
        format!(
            "<< /Title {} /Producer (RCraft) /Creator (RCraft) >>",
            text_string(title)
        )
        .into_bytes(),
    );
    // fonts: only the faces used
    let mut font_ids: Vec<(Face, usize)> = Vec::new();
    for face in Face::ALL {
        let Some(used) = l.used.get(slot(face)).filter(|u| !u.is_empty()) else {
            continue;
        };
        let f = l.font(face);
        let packed = packed_font(face);
        let file = o.add(stream(
            &format!("/Filter /FlateDecode /Length1 {}", face.file().len()),
            packed,
        ));
        let mut flags = 32; // non-symbolic
        if f.fixed_pitch || face == Face::Mono {
            flags |= 1;
        }
        if f.italic_angle != 0.0 {
            flags |= 64;
        }
        let [x0, y0, x1, y1] = f.bbox.map(|v| f.scaled(v).round());
        let descriptor = o.add(
            format!(
                "<< /Type /FontDescriptor /FontName /{name} /Flags {flags} /FontBBox [{x0} {y0} {x1} {y1}] /ItalicAngle {angle:.1} /Ascent {asc} /Descent {desc} /CapHeight {cap} /StemV {stem} /FontFile2 {file} 0 R >>",
                name = face.name(),
                angle = f.italic_angle,
                asc = f.scaled(f.ascent).round(),
                desc = f.scaled(f.descent).round(),
                cap = f.scaled(f.cap_height).round(),
                stem = if face == Face::Bold { 140 } else { 80 },
            )
            .into_bytes(),
        );
        let mut widths = String::new();
        for g in used.keys() {
            let _ = write!(widths, "{g} [{}] ", f.advance(*g).round());
        }
        let cid = o.add(
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /DW 1000 /W [{widths}] /CIDToGIDMap /Identity >>",
                name = face.name(),
            )
            .into_bytes(),
        );
        let cmap = o.add(stream(
            "/Filter /FlateDecode",
            &deflate(to_unicode(used).as_bytes()),
        ));
        let type0 = o.add(
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{cid} 0 R] /ToUnicode {cmap} 0 R >>",
                name = face.name(),
            )
            .into_bytes(),
        );
        font_ids.push((face, type0));
    }
    let fonts: String = font_ids
        .iter()
        .map(|(f, id)| format!("/{} {id} 0 R ", f.key()))
        .collect();
    let image_ids: Vec<usize> = l
        .images
        .iter()
        .map(|img| {
            let space = if img.colors == 1 { "/DeviceGray" } else { "/DeviceRGB" };
            o.add(stream(
                &format!(
                    "/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace {space} /BitsPerComponent 8 /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors {c} /BitsPerComponent 8 /Columns {w} >>",
                    w = img.width,
                    h = img.height,
                    c = img.colors,
                ),
                &img.data,
            ))
        })
        .collect();
    let page_ids: Vec<usize> = l.pages.iter().map(|_| o.reserve()).collect();
    let page_ref = |k: usize| page_ids.get(k).or(page_ids.last()).copied().unwrap_or(0);
    let count = l.pages.len();
    for (k, page) in l.pages.iter().enumerate() {
        let mut body = String::from("0 G 0 g 0.5 w\n");
        body.push_str(&page.content);
        if page.numbered {
            // the page number, centred under the text
            let number = (k + 1).to_string();
            let w = l.width(Face::Regular, 9.0, &number);
            let mut hex = String::new();
            for c in number.chars() {
                let _ = write!(hex, "{:04X}", l.glyph(Face::Regular, c).0);
            }
            let _ = writeln!(
                body,
                "BT /F1 9.0 Tf {:.2} 40.00 Td 0.38 g <{hex}> Tj 0 g ET",
                (PAGE_W - w) / 2.0
            );
        }
        let content = o.add(stream("/Filter /FlateDecode", &deflate(body.as_bytes())));
        let xobjects: String = page
            .images
            .iter()
            .filter_map(|&i| Some(format!("/Im{i} {} 0 R ", image_ids.get(i)?)))
            .collect();
        let xobjects = if xobjects.is_empty() {
            String::new()
        } else {
            format!(" /XObject << {xobjects}>>")
        };
        let annots: String = page
            .links
            .iter()
            .map(|a| {
                let [x0, y0, x1, y1] = a.rect;
                format!(
                    "<< /Type /Annot /Subtype /Link /Rect [{x0:.2} {y0:.2} {x1:.2} {y1:.2}] /Border [0 0 0] /Dest [{} 0 R /XYZ 0 {:.2} null] >> ",
                    page_ref(a.page),
                    a.y
                )
            })
            .collect();
        let annots = if annots.is_empty() {
            String::new()
        } else {
            format!(" /Annots [{annots}]")
        };
        if let Some(&id) = page_ids.get(k) {
            o.set(
                id,
                format!(
                    "<< /Type /Page /Parent {pages_root} 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << {fonts}>>{xobjects} >> /Contents {content} 0 R{annots} >>"
                )
                .into_bytes(),
            );
        }
    }
    // bookmarks: the level 1 entries, each with its level 2 entries under it
    let mut tops: Vec<(usize, Vec<usize>)> = Vec::new();
    for (k, (e, _)) in l.entries.iter().enumerate() {
        match tops.last_mut() {
            Some((_, kids)) if e.level > 1 => kids.push(k),
            _ => tops.push((k, Vec::new())),
        }
    }
    let outline_root = (!tops.is_empty()).then(|| o.reserve());
    if let Some(root) = outline_root {
        let top_ids: Vec<usize> = tops.iter().map(|_| o.reserve()).collect();
        let visible = top_ids.len();
        for (t, (entry, kids)) in tops.iter().enumerate() {
            let kid_ids: Vec<usize> = kids.iter().map(|_| o.reserve()).collect();
            let item = |o: &mut Objects,
                        id: usize,
                        e: usize,
                        parent: usize,
                        prev: Option<&usize>,
                        next: Option<&usize>,
                        extra: String| {
                let Some((entry, y)) = l.entries.get(e) else {
                    return;
                };
                let mut d = format!(
                    "<< /Title {} /Parent {parent} 0 R /Dest [{} 0 R /XYZ 0 {y:.2} null]",
                    text_string(&entry.text),
                    page_ref(entry.page.saturating_sub(1)),
                );
                if let Some(p) = prev {
                    let _ = write!(d, " /Prev {p} 0 R");
                }
                if let Some(n) = next {
                    let _ = write!(d, " /Next {n} 0 R");
                }
                d.push_str(&extra);
                d.push_str(" >>");
                o.set(id, d.into_bytes());
            };
            let Some(&id) = top_ids.get(t) else {
                continue;
            };
            let extra = match (kid_ids.first(), kid_ids.last()) {
                (Some(first), Some(last)) => {
                    format!(
                        " /First {first} 0 R /Last {last} 0 R /Count -{}",
                        kid_ids.len()
                    )
                }
                _ => String::new(),
            };
            item(
                &mut o,
                id,
                *entry,
                root,
                t.checked_sub(1).and_then(|p| top_ids.get(p)),
                top_ids.get(t + 1),
                extra,
            );
            for (c, kid) in kids.iter().enumerate() {
                if let Some(&kid_id) = kid_ids.get(c) {
                    item(
                        &mut o,
                        kid_id,
                        *kid,
                        id,
                        c.checked_sub(1).and_then(|p| kid_ids.get(p)),
                        kid_ids.get(c + 1),
                        String::new(),
                    );
                }
            }
        }
        if let (Some(first), Some(last)) = (top_ids.first(), top_ids.last()) {
            o.set(
                root,
                format!(
                    "<< /Type /Outlines /First {first} 0 R /Last {last} 0 R /Count {visible} >>"
                )
                .into_bytes(),
            );
        }
    }
    let outlines = outline_root.map_or(String::new(), |r| {
        format!(" /Outlines {r} 0 R /PageMode /UseOutlines")
    });
    o.set(
        catalog,
        format!("<< /Type /Catalog /Pages {pages_root} 0 R{outlines} >>").into_bytes(),
    );
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    o.set(
        pages_root,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {count} >>",
            kids.join(" ")
        )
        .into_bytes(),
    );
    let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (k, body) in o.list.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", k + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", o.list.len() + 1);
    for off in offsets {
        let _ = writeln!(tail, "{off:010} 00000 n ");
    }
    let _ = write!(
        tail,
        "trailer\n<< /Size {} /Root {catalog} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        o.list.len() + 1
    );
    out.extend_from_slice(tail.as_bytes());
    out
}

/// Lays out a document and writes it as a PDF.
pub fn write(doc: &Document) -> Result<Written, String> {
    let mut fonts = Vec::new();
    for face in Face::ALL {
        fonts.push(
            font::font(face)
                .ok_or_else(|| format!("the font {} could not be read", face.name()))?,
        );
    }
    let fonts: [&'static Font; 4] = fonts
        .try_into()
        .map_err(|_| "the fonts could not be read".to_string())?;
    let mut l = Layout::new(fonts);
    for item in &doc.front {
        lay(&mut l, item);
    }
    let has_terms = doc.index
        && doc.body.iter().any(|i| match i {
            Item::IndexTerm(t) => !t.trim().is_empty(),
            Item::Paragraph(p) => p.index.iter().any(|t| !t.trim().is_empty()),
            _ => false,
        });
    let contents_kept = if doc.contents {
        let entries = doc
            .body
            .iter()
            .filter(|i| matches!(i, Item::Heading(h) if h.in_contents))
            .count()
            + usize::from(has_terms);
        if !doc.front.is_empty() {
            l.break_page();
        }
        let first = l.page();
        let count = contents_pages(entries);
        for _ in 1..count {
            l.break_page();
        }
        Some((first, count))
    } else {
        None
    };
    l.numbered = true;
    if contents_kept.is_some() || !doc.front.is_empty() {
        l.break_page();
    }
    for item in &doc.body {
        lay(&mut l, item);
    }
    let terms = index_terms(&l.terms);
    l.head = None;
    if has_terms {
        l.break_page();
        let entry = Entry {
            level: 1,
            text: "Index".into(),
            page: l.page() + 1,
        };
        l.entries.push((entry, TOP));
        draw_index(&mut l, &terms);
    }
    if let Some(p) = l.pages.last_mut() {
        p.numbered = true;
    }
    // the page numbers' digits, which the footers draw
    for c in '0'..='9' {
        let (g, shown) = l.glyph(Face::Regular, c);
        if let Some(used) = l.used.get_mut(slot(Face::Regular)) {
            used.entry(g).or_insert(shown);
        }
    }
    if let Some((first, count)) = contents_kept {
        draw_contents(&mut l, first, count);
    }
    resolve_links(&mut l);
    draw_heads(&mut l);
    let bytes = serialise(&l, &doc.title);
    Ok(Written {
        bytes,
        pages: l.pages.len(),
        contents: l.entries.into_iter().map(|(e, _)| e).collect(),
        index: terms,
    })
}

// ---------------------------------------------------------------- reference manuals

/// One help topic of a package, as R gave it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ManualTopic {
    pub name: String,
    pub title: String,
    /// The other names its page is found by.
    pub aliases: Vec<String>,
    /// R's own text of the page (`tools::Rd2txt`).
    pub text: String,
    /// The RCraft dialogs whose code calls it (`Statistics > Linear model`).
    pub dialogs: Vec<String>,
}

/// A package's reference manual.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackageManual {
    pub package: String,
    pub version: String,
    /// The package's one-line title.
    pub title: String,
    /// `R version 4.4.3 (2025-02-28)`.
    pub r_version: String,
    pub rcraft_version: String,
    pub topics: Vec<ManualTopic>,
}

/// Whether a line of R's help text is a section's heading (`Arguments:`).
fn section_heading(line: &str) -> bool {
    !line.starts_with(' ')
        && line.ends_with(':')
        && line.chars().count() < 60
        && line.chars().next().is_some_and(char::is_alphabetic)
}

/// A topic's text as items: section headings, and R's text under each as it is.
fn topic_items(topic: &ManualTopic, out: &mut Vec<Item>) {
    let lines: Vec<&str> = topic.text.lines().collect();
    // R's text starts with the title, which the entry already shows
    let start = if lines
        .first()
        .is_some_and(|l| !l.trim().is_empty() && !section_heading(l))
    {
        lines
            .iter()
            .position(|l| l.trim().is_empty())
            .unwrap_or(lines.len())
    } else {
        0
    };
    let mut block: Vec<&str> = Vec::new();
    let flush = |block: &mut Vec<&str>, out: &mut Vec<Item>| {
        while block.first().is_some_and(|l| l.trim().is_empty()) {
            block.remove(0);
        }
        while block.last().is_some_and(|l| l.trim().is_empty()) {
            block.pop();
        }
        if !block.is_empty() {
            out.push(Item::Plain(block.join("\n")));
        }
        block.clear();
    };
    for line in lines.iter().skip(start) {
        if section_heading(line) {
            flush(&mut block, out);
            let section = line.trim_end_matches(':');
            out.push(Item::Heading(Heading {
                level: 3,
                text: section.to_string(),
                ..Heading::default()
            }));
            if section == "Examples" {
                out.push(Item::Paragraph(Para {
                    style: Style::Small,
                    runs: vec![Run::italic(format!(
                        "Runnable in RCraft: open {} in the Help window and press Run examples.",
                        topic.name
                    ))],
                    ..Para::default()
                }));
            }
        } else {
            block.push(line);
        }
    }
    flush(&mut block, out);
}

/// The document of a package's reference manual: a title page with the
/// RCraft, R and package versions, the contents, each topic (its title, the
/// RCraft dialogs that write it, and R's text), and an index of every name a
/// topic is found by.
pub fn package_manual_document(m: &PackageManual) -> Document {
    let mut front = vec![Item::Paragraph(Para {
        style: Style::Title,
        runs: vec![Run::bold(m.package.clone())],
        ..Para::default()
    })];
    if !m.title.is_empty() {
        front.push(Item::Paragraph(Para {
            style: Style::Subtitle,
            runs: vec![Run::plain(m.title.clone())],
            ..Para::default()
        }));
    }
    front.push(Item::Paragraph(Para::new(vec![Run::italic(
        "Reference manual",
    )])));
    let mut versions = Grid::new(3, 2);
    versions.grid = false;
    versions.widths = vec![1.0, 3.0];
    let rows = [
        (
            "Package",
            format!("{} {}", m.package, m.version).trim().to_string(),
        ),
        ("R", m.r_version.clone()),
        (
            "Printed by",
            format!("RCraft {}", m.rcraft_version).trim().to_string(),
        ),
    ];
    for (k, (label, value)) in rows.into_iter().enumerate() {
        if let Some(c) = versions.cell_mut(k, 0) {
            c.text = label.into();
            c.bold = true;
        }
        if let Some(c) = versions.cell_mut(k, 1) {
            c.text = value;
        }
    }
    front.push(Item::Table(versions));
    front.push(Item::Paragraph(Para {
        style: Style::Small,
        runs: vec![Run::plain(format!(
            "The help text is R's own, for {} as it is installed here, as R's help shows it. \
             RCraft lays it out and adds, under each topic, the RCraft dialogs whose code calls it. \
             RCraft is not made or endorsed by the R Foundation.",
            m.package
        ))],
        ..Para::default()
    }));
    let mut body = Vec::new();
    for t in &m.topics {
        body.push(Item::Heading(Heading {
            level: 1,
            text: t.name.clone(),
            in_contents: true,
            ..Heading::default()
        }));
        let mut names: Vec<&str> = vec![t.name.as_str()];
        for a in &t.aliases {
            if !names.contains(&a.as_str()) {
                names.push(a);
            }
        }
        body.extend(names.into_iter().map(|n| Item::IndexTerm(n.to_string())));
        if !t.title.is_empty() {
            body.push(Item::Paragraph(Para::new(vec![Run::italic(
                t.title.clone(),
            )])));
        }
        if !t.dialogs.is_empty() {
            body.push(Item::Paragraph(Para::new(vec![
                Run::bold("In RCraft: "),
                Run::plain(t.dialogs.join("; ")),
            ])));
        }
        topic_items(t, &mut body);
    }
    Document {
        title: format!("{}: reference manual", m.package),
        front,
        body,
        contents: true,
        index: true,
    }
}

/// A package's reference manual as a PDF.
pub fn package_manual(m: &PackageManual) -> Result<Written, String> {
    write(&package_manual_document(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Document {
        let mut g = Grid::new(2, 2);
        if let Some(c) = g.cell_mut(0, 0) {
            c.text = "a".into();
        }
        Document {
            title: "Report".into(),
            front: Vec::new(),
            body: vec![
                Item::Paragraph(Para {
                    style: Style::Title,
                    runs: vec![Run::plain("Report")],
                    ..Para::default()
                }),
                Item::Paragraph(Para::new(vec![
                    Run::plain("Plain, "),
                    Run::bold("bold, "),
                    Run::italic("italic and "),
                    Run::mono("x <- 1"),
                ])),
                Item::Code("fit <- lm(mpg ~ wt, data = mtcars)\nsummary(fit)".into()),
                Item::Table(g),
                Item::PageBreak,
                Item::Paragraph(Para::new(vec![Run::plain("Ünïcödé — “quotes” ‘too’")])),
            ],
            contents: false,
            index: false,
        }
    }

    #[test]
    fn fonts_are_embedded() {
        let written = write(&sample()).unwrap();
        let pdf = inspect(&written.bytes).unwrap();
        assert_eq!(pdf.pages, 2);
        assert_eq!(written.pages, 2);
        // the four faces the text uses, each embedded whole, none left to the reader
        let mut names: Vec<&str> = pdf.fonts.iter().map(|f| f.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "NotoSans-Bold",
                "NotoSans-Italic",
                "NotoSans-Regular",
                "NotoSansMono-Regular"
            ]
        );
        for f in &pdf.fonts {
            assert_eq!(f.subtype, "Type0", "{}", f.name);
            assert!(f.embedded, "{} is not embedded", f.name);
            let face = Face::ALL.into_iter().find(|x| x.name() == f.name).unwrap();
            assert!(f.file == face.file(), "{} is not the whole file", f.name);
        }
        // and the text reads back through the fonts' maps
        let first = &pdf.text[0];
        assert!(first.contains("Report"), "{first}");
        assert!(first.contains("x <- 1"), "{first}");
        assert!(
            first.contains("fit <- lm(mpg ~ wt, data = mtcars)"),
            "{first}"
        );
        assert!(
            pdf.text[1].contains("Ünïcödé — “quotes” ‘too’"),
            "{}",
            pdf.text[1]
        );
        // the same document writes the same bytes
        assert_eq!(write(&sample()).unwrap().bytes, written.bytes);
    }

    fn topic(name: &str, aliases: &[&str], lines: usize) -> ManualTopic {
        let mut text = format!("A title for {name}\n\nDescription:\n\n     What {name} does.\n\nUsage:\n\n     {name}(x, ...)\n\nArguments:\n\n");
        for k in 0..lines {
            text.push_str(&format!(
                "       x{k}: an argument of {name}, described at length here.\n"
            ));
        }
        ManualTopic {
            name: name.into(),
            title: format!("A title for {name}"),
            aliases: aliases.iter().map(|a| a.to_string()).collect(),
            text,
            dialogs: if name == "fitit" {
                vec!["Statistics > Fit it".into()]
            } else {
                Vec::new()
            },
        }
    }

    #[test]
    fn a_package_manual_has_contents_and_index() {
        let mut topics = vec![
            topic("fitit", &["fitit", "print.fitit", "summary.fitit"], 30),
            topic("helper", &["helper", "zeta_helper"], 5),
        ];
        // enough topics for two contents pages
        for k in 0..60 {
            topics.push(topic(&format!("more{k:02}"), &[], 2));
        }
        let m = PackageManual {
            package: "madeup".into(),
            version: "1.2.3".into(),
            title: "Made-up Tools".into(),
            r_version: "R version 4.4.3 (2025-02-28)".into(),
            rcraft_version: "0.0.1".into(),
            topics,
        };
        let written = package_manual(&m).unwrap();
        let pdf = inspect(&written.bytes).unwrap();
        assert_eq!(pdf.pages, written.pages);
        assert!(pdf.fonts.iter().all(|f| f.embedded));
        // front matter with the versions
        let front = &pdf.text[0];
        for words in [
            "madeup",
            "Made-up Tools",
            "madeup 1.2.3",
            "R version 4.4.3",
            "RCraft 0.0.1",
        ] {
            assert!(front.contains(words), "{words} not in {front}");
        }
        // contents: every topic, then the index, each with its page, over two pages
        assert_eq!(written.contents.len(), 63);
        assert_eq!(written.contents.last().unwrap().text, "Index");
        assert!(pdf.text[1].starts_with("Contents"), "{}", pdf.text[1]);
        assert!(!pdf.text[2].contains("Contents") && pdf.text[2].contains("more"));
        let fitit = &written.contents[0];
        assert_eq!((fitit.text.as_str(), fitit.page), ("fitit", 4));
        assert!(pdf.text[1].contains("fitit"), "{}", pdf.text[1]);
        assert!(pdf.text[1]
            .lines()
            .any(|l| l.starts_with("fitit") && l.ends_with(" 4")));
        let pages: Vec<usize> = written.contents.iter().map(|e| e.page).collect();
        assert!(pages.windows(2).all(|w| w[0] <= w[1]), "{pages:?}");
        let index_at = pdf
            .text
            .iter()
            .position(|t| t.starts_with("Index"))
            .unwrap();
        assert_eq!(*pages.last().unwrap(), index_at + 1);
        assert!(index_at < written.pages);
        // the topic's page: its title, the dialog, R's sections
        let page = &pdf.text[3];
        for words in [
            "fitit",
            "A title for fitit",
            "In RCraft: Statistics > Fit it",
            "Description",
            "fitit(x, ...)",
        ] {
            assert!(page.contains(words), "{words} not in {page}");
        }
        // the index: every alias, sorted, with its page
        let terms: Vec<&str> = written.index.iter().map(|e| e.term.as_str()).collect();
        let at = |t: &str| terms.iter().position(|x| *x == t).unwrap();
        assert!(written.index.iter().all(|e| e.tag.is_empty()));
        assert!(
            at("fitit") < at("helper")
                && at("helper") < at("more00")
                && at("more59") < at("print.fitit")
        );
        assert!(at("summary.fitit") < at("zeta_helper"));
        assert_eq!(written.index[at("print.fitit")].pages, vec![4]);
        let index_page = pdf
            .text
            .iter()
            .rev()
            .find(|t| t.starts_with("Index"))
            .unwrap();
        assert!(index_page.contains("print.fitit, 4"), "{index_page}");
        assert!(
            pdf.outline.iter().any(|t| t == "helper") && pdf.outline.last().unwrap() == "Index"
        );
    }

    /// Running heads on the pages after they are set, none on the title page,
    /// contents or index; a paragraph's link goes to its heading, forwards or
    /// back, and a link to no heading is dropped.
    #[test]
    fn running_heads_and_links_to_headings() {
        let heading = |text: &str, anchor: &str| {
            Item::Heading(Heading {
                level: 1,
                text: text.into(),
                in_contents: true,
                new_page: true,
                anchor: Some(anchor.into()),
            })
        };
        let link = |text: &str, anchor: &str| {
            Item::Paragraph(Para {
                link: Some(anchor.into()),
                ..Para::new(vec![Run::plain(text)])
            })
        };
        let doc = Document {
            title: "Heads".into(),
            front: vec![
                Item::Paragraph(Para::new(vec![Run::plain("Title page")])),
                Item::Table({
                    let mut g = Grid::new(1, 2);
                    g.grid = false;
                    if let Some(c) = g.cell_mut(0, 0) {
                        c.text = "[V2]".into();
                        c.link = Some("second".into());
                    }
                    if let Some(c) = g.cell_mut(0, 1) {
                        c.text = "Not a link".into();
                    }
                    g
                }),
            ],
            body: vec![
                Item::RunningHead("Volume one".into(), "First".into()),
                Item::IndexTag {
                    tag: "V1".into(),
                    anchor: Some("first".into()),
                },
                heading("First", "first"),
                link("See Second", "second"),
                link("See nothing", "nothing"),
                Item::IndexTerm("first".into()),
                Item::RunningHead("Volume one".into(), "Second".into()),
                Item::IndexTag {
                    tag: "V2".into(),
                    anchor: None,
                },
                heading("Second", "second"),
                link("Back to First", "first"),
                Item::IndexTerm("first".into()),
                Item::IndexTag {
                    tag: String::new(),
                    anchor: None,
                },
                Item::IndexTerm("second".into()),
            ],
            contents: true,
            index: true,
        };
        let written = write(&doc).unwrap();
        let pdf = inspect(&written.bytes).unwrap();
        // title page, contents, First, Second, index
        assert_eq!(pdf.pages, 5);
        let has = |page: usize, words: &str| pdf.text[page].contains(words);
        assert!(!has(0, "Volume one") && !has(1, "Volume one"));
        assert!(has(2, "Volume one") && has(2, "First"));
        assert!(has(3, "Volume one") && has(3, "Second"));
        assert!(!has(4, "Volume one"), "the index has no running head");
        // a term under two tags is two lines of the index, each with its
        // tag; a term with no tag has none
        let index: Vec<(&str, &str, &[usize])> = written
            .index
            .iter()
            .map(|e| (e.term.as_str(), e.tag.as_str(), e.pages.as_slice()))
            .collect();
        assert_eq!(
            index,
            vec![
                ("first", "V1", &[3][..]),
                ("first", "V2", &[4][..]),
                ("second", "", &[4][..])
            ]
        );
        assert!(
            has(4, "first [V1], 3") && has(4, "first [V2], 4"),
            "{}",
            pdf.text[4]
        );
        assert!(has(4, "second, 4") && !has(4, "second ["));
        // the title page's one linked cell; two contents lines + Index; the
        // two links that name a heading; and in the index each term (to its
        // first page), each page number, and the one tag with an anchor
        let links = written
            .bytes
            .windows(13)
            .filter(|w| w == b"/Subtype /Lin")
            .count();
        assert_eq!(links, 1 + 3 + 2 + (3 + 3 + 1));
    }

    #[test]
    fn hostile_text_and_pictures_do_not_crash() {
        let long = "x".repeat(5000);
        let doc = Document {
            title: "\u{0}odd".into(),
            front: vec![Item::Picture(Picture {
                png: b"\x89PNG\r\n\x1a\nnot really".to_vec(),
                caption: "broken".into(),
            })],
            body: vec![
                Item::Heading(Heading {
                    level: 9,
                    text: long.clone(),
                    in_contents: true,
                    new_page: true,
                    anchor: Some(long.clone()),
                }),
                Item::RunningHead(long.clone(), long.clone()),
                Item::Paragraph(Para {
                    link: Some("nowhere".into()),
                    ..Para::new(vec![Run::plain(long.clone())])
                }),
                Item::Paragraph(Para::new(vec![Run::plain(long.clone())])),
                Item::Code(format!("{long}\n\t\u{7}tab\n\u{1F600}")),
                Item::IndexTerm("   ".into()),
                Item::IndexTerm("(".into()),
                Item::Table(Grid::new(0, 0)),
                Item::Table(Grid::new(1, 3)),
            ],
            contents: true,
            index: true,
        };
        let written = write(&doc).unwrap();
        let pdf = inspect(&written.bytes).unwrap();
        assert_eq!(pdf.pages, written.pages);
        assert!(inspect(b"%PDF-1.7 nothing").is_err());
        assert!(inspect(b"").is_err());
        let mut cut = written.bytes.clone();
        cut.truncate(cut.len() / 2);
        assert!(inspect(&cut).is_err());
    }
}
