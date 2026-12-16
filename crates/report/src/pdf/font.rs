//! The TrueType fonts the PDF writer embeds (Noto Sans and Noto Sans Mono,
//! SIL Open Font License 1.1; see `ATTRIBUTION.md`), and the few tables of
//! them it reads: the glyph for each character (`cmap`), each glyph's width
//! (`hmtx`) and the measures a PDF font descriptor names (`head`, `hhea`,
//! `OS/2`, `post`). The whole file is embedded, so nothing is cut from it.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The font files the browser edition fetched (`lazy-fonts`), by face.
static PROVIDED: [OnceLock<Vec<u8>>; 4] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

/// One of the four faces a document is set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Face {
    Regular,
    Bold,
    Italic,
    Mono,
}

impl Face {
    pub const ALL: [Face; 4] = [Face::Regular, Face::Bold, Face::Italic, Face::Mono];

    /// The font file: compiled in, or (with the `lazy-fonts` feature, for the
    /// browser edition) the one [`Face::provide`] was given, empty until then.
    pub fn file(self) -> &'static [u8] {
        #[cfg(not(feature = "lazy-fonts"))]
        {
            match self {
                Face::Regular => {
                    include_bytes!("../../../../assets/fonts/noto/NotoSans-Regular.ttf")
                }
                Face::Bold => include_bytes!("../../../../assets/fonts/noto/NotoSans-Bold.ttf"),
                Face::Italic => include_bytes!("../../../../assets/fonts/noto/NotoSans-Italic.ttf"),
                Face::Mono => {
                    include_bytes!("../../../../assets/fonts/noto/NotoSansMono-Regular.ttf")
                }
            }
        }
        #[cfg(feature = "lazy-fonts")]
        {
            PROVIDED
                .get(self.slot())
                .and_then(OnceLock::get)
                .map_or(&[][..], Vec::as_slice)
        }
    }

    /// The font file's name, where the browser edition's site keeps it.
    pub fn file_name(self) -> &'static str {
        match self {
            Face::Regular => "NotoSans-Regular.ttf",
            Face::Bold => "NotoSans-Bold.ttf",
            Face::Italic => "NotoSans-Italic.ttf",
            Face::Mono => "NotoSansMono-Regular.ttf",
        }
    }

    /// Hands over the font file the browser edition fetched. Only the first
    /// call for a face counts; without the `lazy-fonts` feature the compiled-in
    /// file is used and this changes nothing.
    pub fn provide(self, bytes: Vec<u8>) {
        if let Some(cell) = PROVIDED.get(self.slot()) {
            let _ = cell.set(bytes);
        }
    }

    /// The font's PostScript name.
    pub fn name(self) -> &'static str {
        match self {
            Face::Regular => "NotoSans-Regular",
            Face::Bold => "NotoSans-Bold",
            Face::Italic => "NotoSans-Italic",
            Face::Mono => "NotoSansMono-Regular",
        }
    }

    /// The name a page's resources give it.
    pub fn key(self) -> &'static str {
        match self {
            Face::Regular => "F1",
            Face::Bold => "F2",
            Face::Italic => "F3",
            Face::Mono => "F4",
        }
    }

    fn slot(self) -> usize {
        match self {
            Face::Regular => 0,
            Face::Bold => 1,
            Face::Italic => 2,
            Face::Mono => 3,
        }
    }

    /// The face for text that is bold, italic or code.
    pub fn of(bold: bool, italic: bool, mono: bool) -> Face {
        if mono {
            Face::Mono
        } else if bold {
            Face::Bold
        } else if italic {
            Face::Italic
        } else {
            Face::Regular
        }
    }
}

/// What the writer needs to know of a font.
#[derive(Debug)]
pub struct Font {
    units_per_em: f64,
    /// Each glyph's advance, in font units.
    advances: Vec<u16>,
    cmap: HashMap<u32, u16>,
    pub bbox: [i16; 4],
    pub ascent: i16,
    pub descent: i16,
    pub cap_height: i16,
    pub italic_angle: f64,
    pub fixed_pitch: bool,
}

/// The face's font, read once. `None` only if the compiled-in file could not be
/// read, which the tests rule out.
pub fn font(face: Face) -> Option<&'static Font> {
    static FONTS: [OnceLock<Option<Font>>; 4] = [
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
    ];
    // a font the browser has not fetched yet is not read, nor remembered as unreadable
    #[cfg(feature = "lazy-fonts")]
    {
        if face.file().is_empty() {
            return None;
        }
    }
    FONTS
        .get(face.slot())?
        .get_or_init(|| parse(face.file()))
        .as_ref()
}

impl Font {
    /// The glyph for a character, if the font has one.
    pub fn glyph(&self, c: char) -> Option<u16> {
        self.cmap.get(&u32::from(c)).copied().filter(|&g| g != 0)
    }

    /// A glyph's advance in thousandths of the type size (PDF's unit for widths).
    pub fn advance(&self, glyph: u16) -> f64 {
        let units = self
            .advances
            .get(usize::from(glyph))
            .or(self.advances.last())
            .copied()
            .unwrap_or(0);
        f64::from(units) * 1000.0 / self.units_per_em
    }

    /// A value in font units as thousandths of the type size.
    pub fn scaled(&self, units: i16) -> f64 {
        f64::from(units) * 1000.0 / self.units_per_em
    }
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    let b: [u8; 2] = d.get(at..at.checked_add(2)?)?.try_into().ok()?;
    Some(u16::from_be_bytes(b))
}

fn i16_at(d: &[u8], at: usize) -> Option<i16> {
    let b: [u8; 2] = d.get(at..at.checked_add(2)?)?.try_into().ok()?;
    Some(i16::from_be_bytes(b))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    let b: [u8; 4] = d.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_be_bytes(b))
}

fn usize_at(d: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32_at(d, at)?).ok()
}

/// The table with this tag.
fn table<'a>(d: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = usize::from(u16_at(d, 4)?);
    (0..count).find_map(|k| {
        let rec = 12 + 16 * k;
        if d.get(rec..rec + 4)? != tag {
            return None;
        }
        let offset = usize_at(d, rec + 8)?;
        let length = usize_at(d, rec + 12)?;
        d.get(offset..offset.checked_add(length)?)
    })
}

/// Most characters one font may map (Noto Sans maps about 3000).
const MAX_MAPPED: usize = 200_000;

/// A format 4 subtable (16-bit characters, in segments).
fn cmap4(t: &[u8], out: &mut HashMap<u32, u16>) -> Option<()> {
    let seg_x2 = usize::from(u16_at(t, 6)?);
    let ends = 14;
    let starts = ends + seg_x2 + 2;
    let deltas = starts + seg_x2;
    let ranges = deltas + seg_x2;
    for i in 0..seg_x2 / 2 {
        let end = u16_at(t, ends + 2 * i)?;
        let start = u16_at(t, starts + 2 * i)?;
        let delta = u16_at(t, deltas + 2 * i)?;
        let range = usize::from(u16_at(t, ranges + 2 * i)?);
        for c in start..=end {
            if c == 0xFFFF || out.len() >= MAX_MAPPED {
                break;
            }
            let g = if range == 0 {
                c.wrapping_add(delta)
            } else {
                let at = ranges + 2 * i + range + 2 * usize::from(c - start);
                match u16_at(t, at)? {
                    0 => 0,
                    g => g.wrapping_add(delta),
                }
            };
            if g != 0 {
                out.insert(u32::from(c), g);
            }
        }
    }
    Some(())
}

/// A format 12 subtable (all of Unicode, in groups).
fn cmap12(t: &[u8], out: &mut HashMap<u32, u16>) -> Option<()> {
    let groups = usize_at(t, 12)?;
    for k in 0..groups.min(MAX_MAPPED) {
        let at = 16 + 12 * k;
        let (start, end, first) = (u32_at(t, at)?, u32_at(t, at + 4)?, u32_at(t, at + 8)?);
        for c in start..=end {
            if out.len() >= MAX_MAPPED {
                return Some(());
            }
            if let Ok(g) = u16::try_from(first.saturating_add(c - start)) {
                out.insert(c, g);
            }
        }
    }
    Some(())
}

fn read_cmap(d: &[u8]) -> Option<HashMap<u32, u16>> {
    let cmap = table(d, b"cmap")?;
    let count = usize::from(u16_at(cmap, 2)?);
    let mut best: Option<(u16, &[u8])> = None;
    for k in 0..count {
        let rec = 4 + 8 * k;
        let platform = u16_at(cmap, rec)?;
        let encoding = u16_at(cmap, rec + 2)?;
        let sub = cmap.get(usize_at(cmap, rec + 4)?..)?;
        let format = u16_at(sub, 0)?;
        let unicode = platform == 0 || (platform == 3 && (encoding == 1 || encoding == 10));
        if unicode && (format == 4 || format == 12) && best.is_none_or(|(f, _)| format > f) {
            best = Some((format, sub));
        }
    }
    let (format, sub) = best?;
    let mut out = HashMap::new();
    if format == 12 {
        cmap12(sub, &mut out)?;
    } else {
        cmap4(sub, &mut out)?;
    }
    Some(out)
}

/// Reads a TrueType file.
pub fn parse(d: &[u8]) -> Option<Font> {
    // TrueType outlines (not CFF), so the file can be a PDF FontFile2
    if u32_at(d, 0)? != 0x0001_0000 {
        return None;
    }
    let head = table(d, b"head")?;
    let hhea = table(d, b"hhea")?;
    let maxp = table(d, b"maxp")?;
    let hmtx = table(d, b"hmtx")?;
    let units_per_em = f64::from(u16_at(head, 18)?.max(1));
    let glyphs = usize::from(u16_at(maxp, 4)?);
    let metrics = usize::from(u16_at(hhea, 34)?).min(glyphs);
    let mut advances = Vec::with_capacity(glyphs);
    for g in 0..glyphs {
        let a = if g < metrics {
            u16_at(hmtx, 4 * g)?
        } else {
            advances.last().copied().unwrap_or(0)
        };
        advances.push(a);
    }
    let ascent = i16_at(hhea, 4)?;
    let descent = i16_at(hhea, 6)?;
    let os2 = table(d, b"OS/2");
    let cap_height = os2
        .filter(|t| u16_at(t, 0).is_some_and(|v| v >= 2))
        .and_then(|t| i16_at(t, 88))
        .unwrap_or(ascent);
    let post = table(d, b"post");
    let italic_angle = post
        .and_then(|t| u32_at(t, 4))
        .map_or(0.0, |v| f64::from(v as i32) / 65536.0);
    let fixed_pitch = post.and_then(|t| u32_at(t, 12)).is_some_and(|v| v != 0);
    Some(Font {
        units_per_em,
        advances,
        cmap: read_cmap(d)?,
        bbox: [
            i16_at(head, 36)?,
            i16_at(head, 38)?,
            i16_at(head, 40)?,
            i16_at(head, 42)?,
        ],
        ascent,
        descent,
        cap_height,
        italic_angle,
        fixed_pitch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_reads_and_has_latin_text() {
        for face in Face::ALL {
            let f = font(face).expect("font reads");
            for c in "Aaz09(é—’“".chars() {
                assert!(f.glyph(c).is_some(), "{face:?} has no {c}");
            }
            let a = f.glyph('a').unwrap();
            assert!(f.advance(a) > 300.0 && f.advance(a) < 700.0, "{face:?}");
        }
        let mono = font(Face::Mono).unwrap();

        let (i, m) = (mono.glyph('i').unwrap(), mono.glyph('m').unwrap());
        assert_eq!(mono.advance(i), mono.advance(m));
        assert!(font(Face::Italic).unwrap().italic_angle < 0.0);
    }

    #[test]
    fn a_broken_file_is_refused_not_a_crash() {
        assert!(parse(b"").is_none());
        assert!(parse(&[0, 1, 0, 0, 0, 9]).is_none());
        let mut cut = Face::Regular.file().to_vec();
        cut.truncate(4000);
        assert!(parse(&cut).is_none());
    }
}
