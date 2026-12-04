//! A small reader for the PDFs this writer makes, for checking them: it
//! follows the cross-reference table to every object, counts the pages, checks
//! that each font's file is embedded whole, and reads each page's text back
//! through the fonts' `ToUnicode` maps. It is not a general PDF reader.

use std::collections::HashMap;
use std::io::Read as _;

use flate2::read::ZlibDecoder;

/// One font a PDF uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontCheck {
    pub name: String,
    /// `Type0`, `Type1`, `TrueType` and so on.
    pub subtype: String,
    /// The font's file is in the PDF, whole: it unpacks to `Length1` bytes of
    /// TrueType.
    pub embedded: bool,
    /// The file's bytes, when it is embedded.
    pub file: Vec<u8>,
}

/// What [`inspect`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    /// The pages, as `/Count` gives them; checked against the page objects.
    pub pages: usize,
    pub fonts: Vec<FontCheck>,
    /// Each page's text, a line for each line of type.
    pub text: Vec<String>,
    /// The bookmarks' titles.
    pub outline: Vec<String>,
}

/// Most bytes a stream may unpack to here.
const MAX_STREAM: u64 = 64 << 20;

struct Pdf<'a> {
    objects: HashMap<usize, &'a [u8]>,
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).rposition(|w| w == needle)
}

/// The number after `key` in a dictionary: `/Length 12`.
fn number_after(dict: &str, key: &str) -> Option<usize> {
    let at = dict.find(&format!("{key} "))? + key.len() + 1;
    let digits: String = dict
        .get(at..)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The object a key refers to: `/Parent 2 0 R`.
fn ref_after(dict: &str, key: &str) -> Option<usize> {
    let at = dict.find(&format!("{key} "))? + key.len() + 1;
    let rest = dict.get(at..)?;
    let mut words = rest.split_whitespace();
    let n = words.next()?.parse().ok()?;
    (words.next()? == "0" && words.next()?.starts_with('R')).then_some(n)
}

/// The name after a key: `/Subtype /Type0`.
fn name_after(dict: &str, key: &str) -> Option<String> {
    let at = dict.find(&format!("{key} /"))? + key.len() + 2;
    Some(
        dict.get(at..)?
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '_' | '.'))
            .collect(),
    )
}

impl<'a> Pdf<'a> {
    fn open(bytes: &'a [u8]) -> Result<Self, String> {
        if !bytes.starts_with(b"%PDF-") {
            return Err("not a PDF".into());
        }
        let sx = rfind(bytes, b"startxref").ok_or("no startxref")?;
        let tail = String::from_utf8_lossy(bytes.get(sx + 9..).unwrap_or_default());
        let xref: usize = tail
            .split_whitespace()
            .next()
            .and_then(|w| w.parse().ok())
            .ok_or("no xref offset")?;
        let table = bytes.get(xref..).ok_or("xref offset is past the end")?;
        let text =
            String::from_utf8_lossy(table.get(..table.len().min(1 << 22)).unwrap_or_default());
        let mut lines = text.lines();
        if lines.next() != Some("xref") {
            return Err("no xref table at its offset".into());
        }
        let head = lines.next().ok_or("no xref header")?;
        let mut words = head.split_whitespace();
        let first: usize = words
            .next()
            .and_then(|w| w.parse().ok())
            .ok_or("bad xref")?;
        let count: usize = words
            .next()
            .and_then(|w| w.parse().ok())
            .ok_or("bad xref")?;
        let mut offsets: Vec<(usize, usize)> = Vec::new();
        for k in 0..count {
            let line = lines.next().ok_or("xref table is short")?;
            let mut w = line.split_whitespace();
            let off: usize = w
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or("bad xref row")?;
            let _gen = w.next();
            if w.next() == Some("n") {
                offsets.push((first + k, off));
            }
        }
        let mut sorted: Vec<usize> = offsets.iter().map(|&(_, o)| o).collect();
        sorted.push(xref);
        sorted.sort_unstable();
        let mut objects = HashMap::new();
        for &(n, off) in &offsets {
            let end = sorted.iter().copied().find(|&o| o > off).unwrap_or(xref);
            let body = bytes.get(off..end).ok_or("object offset is past the end")?;
            let header = format!("{n} 0 obj");
            if !body.starts_with(header.as_bytes()) {
                return Err(format!("object {n} is not at its offset"));
            }
            objects.insert(n, body);
        }
        Ok(Pdf { objects })
    }

    /// An object's dictionary, as text (before any stream).
    fn dict(&self, n: usize) -> Option<String> {
        let body = self.objects.get(&n)?;
        let end = find(body, b"stream\n").unwrap_or(body.len());
        Some(String::from_utf8_lossy(body.get(..end)?).into_owned())
    }

    /// An object's stream, unpacked when it is compressed.
    fn stream(&self, n: usize) -> Option<Vec<u8>> {
        let body = self.objects.get(&n)?;
        let dict = self.dict(n)?;
        let start = find(body, b"stream\n")? + 7;
        let length = number_after(&dict, "/Length")?;
        let raw = body.get(start..start.checked_add(length)?)?;
        if dict.contains("/FlateDecode") {
            let mut out = Vec::new();
            ZlibDecoder::new(raw)
                .take(MAX_STREAM)
                .read_to_end(&mut out)
                .ok()?;
            Some(out)
        } else {
            Some(raw.to_vec())
        }
    }

    fn by_type(&self, kind: &str) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .objects
            .keys()
            .copied()
            .filter(|&n| {
                self.dict(n).is_some_and(|d| {
                    d.contains(&format!("/Type /{kind} ")) || d.contains(&format!("/Type /{kind}>"))
                })
            })
            .collect();
        out.sort_unstable();
        out
    }

    fn font(&self, n: usize) -> Option<FontCheck> {
        let dict = self.dict(n)?;
        let subtype = name_after(&dict, "/Subtype").unwrap_or_default();
        let name = name_after(&dict, "/BaseFont").unwrap_or_default();
        let descendant = if subtype == "Type0" {
            let at = dict.find("/DescendantFonts [")? + 18;
            let n: usize = dict.get(at..)?.split_whitespace().next()?.parse().ok()?;
            self.dict(n)?
        } else {
            dict.clone()
        };
        let file = ref_after(&descendant, "/FontDescriptor")
            .and_then(|d| self.dict(d))
            .and_then(|d| ref_after(&d, "/FontFile2"))
            .and_then(|f| {
                let length1 = number_after(&self.dict(f)?, "/Length1")?;
                let bytes = self.stream(f)?;
                (bytes.len() == length1 && bytes.starts_with(&[0, 1, 0, 0])).then_some(bytes)
            });
        Some(FontCheck {
            name,
            subtype,
            embedded: file.is_some(),
            file: file.unwrap_or_default(),
        })
    }

    /// A font's `ToUnicode` map: glyph code to text.
    fn to_unicode(&self, font: usize) -> HashMap<u16, String> {
        let mut map = HashMap::new();
        let Some(cmap) = self
            .dict(font)
            .and_then(|d| ref_after(&d, "/ToUnicode"))
            .and_then(|n| self.stream(n))
        else {
            return map;
        };
        let text = String::from_utf8_lossy(&cmap);
        let mut inside = false;
        for line in text.lines() {
            if line.ends_with("beginbfchar") {
                inside = true;
            } else if line == "endbfchar" {
                inside = false;
            } else if inside {
                let mut parts = line.split('>').map(|p| p.trim().trim_start_matches('<'));
                let (Some(code), Some(uni)) = (parts.next(), parts.next()) else {
                    continue;
                };
                let Ok(code) = u16::from_str_radix(code, 16) else {
                    continue;
                };
                let units: Vec<u16> = (0..uni.len() / 4)
                    .filter_map(|k| u16::from_str_radix(uni.get(4 * k..4 * k + 4)?, 16).ok())
                    .collect();
                map.insert(code, String::from_utf16_lossy(&units));
            }
        }
        map
    }

    /// A page's text: `<hex> Tj` in the fonts its resources name.
    fn page_text(&self, page: usize, maps: &HashMap<usize, HashMap<u16, String>>) -> String {
        let Some(dict) = self.dict(page) else {
            return String::new();
        };
        let fonts: HashMap<String, usize> = ["F1", "F2", "F3", "F4"]
            .iter()
            .filter_map(|k| Some((k.to_string(), ref_after(&dict, &format!("/{k}"))?)))
            .collect();
        let Some(content) = ref_after(&dict, "/Contents").and_then(|c| self.stream(c)) else {
            return String::new();
        };
        let mut lines: Vec<String> = Vec::new();
        let mut last_y = f64::NAN;
        for op in String::from_utf8_lossy(&content).lines() {
            let Some(rest) = op.strip_prefix("BT /") else {
                continue;
            };
            let key: String = rest
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            let words: Vec<&str> = op.split_whitespace().collect();
            let y = words
                .iter()
                .position(|w| *w == "Td")
                .and_then(|i| words.get(i.checked_sub(1)?))
                .and_then(|w| w.parse::<f64>().ok())
                .unwrap_or(0.0);
            let (Some(open), Some(close)) = (op.find('<'), op.find("> Tj")) else {
                continue;
            };
            let hex = op.get(open + 1..close).unwrap_or_default();
            let map = fonts.get(&key).and_then(|f| maps.get(f));
            let piece: String = (0..hex.len() / 4)
                .filter_map(|k| u16::from_str_radix(hex.get(4 * k..4 * k + 4)?, 16).ok())
                .map(|g| map.and_then(|m| m.get(&g)).cloned().unwrap_or_default())
                .collect();
            match lines.last_mut() {
                Some(line) if (y - last_y).abs() < 0.5 => {
                    // pieces drawn apart are words apart, but for
                    // punctuation drawn after a word (the index's commas)
                    if !line.ends_with(' ') && !piece.starts_with([' ', ',', '.', ';', ':', ')']) {
                        line.push(' ');
                    }
                    line.push_str(&piece);
                }
                _ => lines.push(piece),
            }
            last_y = y;
        }
        lines.join("\n")
    }
}

/// UTF-16 text in a PDF string `<FEFF...>`.
fn text_string(s: &str) -> String {
    let Some(hex) = s.strip_prefix("<FEFF").and_then(|h| h.split('>').next()) else {
        return String::new();
    };
    let units: Vec<u16> = (0..hex.len() / 4)
        .filter_map(|k| u16::from_str_radix(hex.get(4 * k..4 * k + 4)?, 16).ok())
        .collect();
    String::from_utf16_lossy(&units)
}

/// Reads a PDF this writer made. An error says what is wrong with it.
pub fn inspect(bytes: &[u8]) -> Result<Inspection, String> {
    let pdf = Pdf::open(bytes)?;
    let catalog = pdf.by_type("Catalog");
    let root = catalog.first().ok_or("no catalog")?;
    let pages_root = pdf
        .dict(*root)
        .and_then(|d| ref_after(&d, "/Pages"))
        .ok_or("the catalog has no pages")?;
    let count = pdf
        .dict(pages_root)
        .and_then(|d| number_after(&d, "/Count"))
        .ok_or("the pages have no count")?;
    let kids: Vec<usize> = pdf
        .dict(pages_root)
        .and_then(|d| {
            let at = d.find("/Kids [")? + 7;
            let end = d.get(at..)?.find(']')? + at;
            let words: Vec<&str> = d.get(at..end)?.split_whitespace().collect();
            Some(
                words
                    .chunks(3)
                    .filter_map(|c| c.first()?.parse().ok())
                    .collect(),
            )
        })
        .unwrap_or_default();
    let page_objects = pdf.by_type("Page");
    if kids.len() != count || page_objects.len() != count {
        return Err(format!(
            "/Count is {count}, but there are {} kids and {} page objects",
            kids.len(),
            page_objects.len()
        ));
    }
    let font_objects = pdf.by_type("Font");
    let mut fonts = Vec::new();
    let mut maps = HashMap::new();
    for &n in &font_objects {
        let Some(check) = pdf.font(n) else {
            return Err(format!("font object {n} could not be read"));
        };
        // the descendant of a Type0 font is checked with its parent
        if check.subtype != "CIDFontType2" {
            fonts.push(check);
            maps.insert(n, pdf.to_unicode(n));
        }
    }
    let text = kids.iter().map(|&k| pdf.page_text(k, &maps)).collect();
    // bookmarks are written in the document's order, so their numbers keep it
    let mut outline: Vec<(usize, String)> = Vec::new();
    for &n in pdf.objects.keys() {
        if let Some(d) = pdf.dict(n) {
            if d.contains("/Dest [") {
                if let Some(at) = d.find("/Title <FEFF") {
                    outline.push((n, text_string(d.get(at + 7..).unwrap_or_default())));
                }
            }
        }
    }
    outline.sort();
    Ok(Inspection {
        pages: count,
        fonts,
        text,
        outline: outline.into_iter().map(|(_, t)| t).collect(),
    })
}
