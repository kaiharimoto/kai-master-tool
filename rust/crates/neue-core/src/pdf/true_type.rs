//! `core/pdf/TrueType.kt`: what a PDF needs of a font file to set words in it: the glyph of each character, its width, and
//! the numbers for the font's descriptor. Every layout measures through it, so a width here is the app's.
//!
//! Parity lane: `pdf`.

use std::collections::{BTreeMap, HashMap};

use crate::ai::long_to_double;
use crate::kotlinx::Failure;
use crate::layout::{float, narrow};

/// `TrueType`.
#[derive(Debug, Clone)]
pub struct TrueType {
    /// The file.
    pub bytes: Vec<u8>,
    /// Units in an em.
    pub units_per_em: i32,
    /// Above the baseline.
    pub ascent: i32,
    /// Below it.
    pub descent: i32,
    /// A capital's height.
    pub cap_height: i32,
    /// The box round every glyph.
    pub bbox: [i32; 4],
    /// The slant, in degrees.
    pub italic_angle: f32,
    /// Whether every glyph is one width.
    pub fixed_pitch: bool,
    /// How many glyphs.
    pub glyph_count: i32,
    advances: Vec<i32>,
    cmap: HashMap<i32, i32>,
}

/// The file read as Kotlin's `ByteArray` is: past its end is a failure. Offsets are wider than Kotlin's, so one a broken
/// file makes too large is past the end too, as Kotlin's own wraps to before its beginning.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn u8(&self, at: i64) -> Result<i64, Failure> {
        usize::try_from(at)
            .ok()
            .and_then(|at| self.0.get(at))
            .map(|b| i64::from(*b))
            .ok_or_else(|| Failure::new(format!("the font ends before {at}")))
    }

    fn u16(&self, at: i64) -> Result<i64, Failure> {
        Ok(self.u8(at)? << 8 | self.u8(at + 1)?)
    }

    fn s16(&self, at: i64) -> Result<i64, Failure> {
        let n = self.u16(at)?;
        Ok(if n >= 0x8000 { n - 0x1_0000 } else { n })
    }

    /// `u32(at).toInt()`.
    fn int(&self, at: i64) -> Result<i64, Failure> {
        Ok(self.s16(at)? << 16 | self.u16(at + 2)?)
    }
}

/// An `Int` read above.
fn small(n: i64) -> i32 {
    i32::try_from(n).unwrap_or(0)
}

impl TrueType {
    /// `TrueType(bytes)`.
    ///
    /// # Errors
    ///
    /// The file is no TrueType font: a table it needs is missing, or it ends too soon.
    pub fn new(bytes: Vec<u8>) -> Result<Self, Failure> {
        let r = Reader(&bytes);
        let mut tables: BTreeMap<Vec<i64>, i64> = BTreeMap::new();
        for i in 0..r.u16(4)? {
            let at = 12 + 16 * i;
            let tag = (0..4).map(|k| r.u8(at + k)).collect::<Result<_, _>>()?;
            tables.insert(tag, r.int(at + 8)?);
        }
        let find = |tag: &str| tables.get(&tag.bytes().map(i64::from).collect::<Vec<_>>()).copied();
        let table = |tag: &str| find(tag).ok_or_else(|| Failure::new(format!("Not a TrueType font: no {tag} table")));
        let head = table("head")?;
        let units_per_em = small(r.u16(head + 18)?);
        let bbox = [r.s16(head + 36)?, r.s16(head + 38)?, r.s16(head + 40)?, r.s16(head + 42)?].map(small);
        let hhea = table("hhea")?;
        let (ascent, descent) = (small(r.s16(hhea + 4)?), small(r.s16(hhea + 6)?));
        let metrics = r.u16(hhea + 34)?;
        let glyphs = r.u16(table("maxp")? + 4)?;
        let hmtx = table("hmtx")?;
        let advances =
            (0..glyphs).map(|g| r.u16(hmtx + 4 * g.min(metrics - 1)).map(small)).collect::<Result<Vec<_>, _>>()?;
        let named = match find("OS/2") {
            Some(os2) if r.u16(os2)? >= 2 => Some(small(r.s16(os2 + 88)?)),
            _ => None,
        };
        let (italic_angle, fixed_pitch) = match find("post") {
            Some(post) => {
                let part = float(small(r.u16(post + 6)?)) / 65536.0;
                (float(small(r.s16(post + 4)?)) + part, r.int(post + 12)? != 0)
            }
            None => (0.0, false),
        };
        let cmap = read_cmap(&r, table("cmap")?)?;
        Ok(Self {
            units_per_em,
            ascent,
            descent,
            cap_height: named.unwrap_or(ascent * 7 / 10),
            bbox,
            italic_angle,
            fixed_pitch,
            glyph_count: small(glyphs),
            advances,
            cmap,
            bytes,
        })
    }

    /// `glyph(codePoint)`: the glyph that draws it, or 0, the font's box for what it lacks.
    #[must_use]
    pub fn glyph(&self, code_point: i32) -> i32 {
        self.cmap.get(&code_point).copied().unwrap_or(0)
    }

    /// `advance(glyph)`, in the font's units; a glyph past the last has the last's.
    #[must_use]
    pub fn advance(&self, glyph: i32) -> i32 {
        let own = usize::try_from(glyph).ok().and_then(|g| self.advances.get(g));
        own.or(self.advances.last()).copied().unwrap_or(0)
    }

    /// `advance1000(glyph)`: in thousandths of the size, as a PDF writes widths.
    #[must_use]
    pub fn advance1000(&self, glyph: i32) -> i32 {
        self.advance(glyph) * 1000 / self.units_per_em
    }

    /// `width(text, size)`: how wide the text is set at `size` points.
    #[must_use]
    pub fn width(&self, text: &str, size: f32) -> f32 {
        let units: i64 = code_points(text).map(|c| i64::from(self.advance(self.glyph(c)))).sum();
        narrow(long_to_double(units)) * size / float(self.units_per_em)
    }
}

/// `TrueType.codePoints(text)`.
pub(crate) fn code_points(text: &str) -> impl Iterator<Item = i32> {
    text.chars().filter_map(|c| i32::try_from(u32::from(c)).ok())
}

fn read_cmap(r: &Reader, at: i64) -> Result<HashMap<i32, i32>, Failure> {
    let mut best: Option<(i64, i64)> = None;
    for i in 0..r.u16(at + 2)? {
        let (platform, encoding) = (r.u16(at + 4 + 8 * i)?, r.u16(at + 6 + 8 * i)?);
        let sub = at + r.int(at + 8 + 8 * i)?;
        let format = r.u16(sub)?;
        if platform != 0 && !(platform == 3 && (encoding == 1 || encoding == 10)) {
            continue;
        }
        // Format 12 reaches past U+FFFF: taken over format 4 where both are there.
        let held = best.map_or(0, |(_, f)| f);
        if (format == 12 && held != 12) || (format == 4 && held == 0) {
            best = Some((sub, format));
        }
    }
    let mut map = HashMap::new();
    let Some((sub, format)) = best else { return Ok(map) };
    if format != 4 {
        for i in 0..r.int(sub + 12)? {
            let g = sub + 16 + 12 * i;
            let (start, end, first) = (r.int(g)?, r.int(g + 4)?, r.int(g + 8)?);
            for c in start..=end {
                map.insert(small(c), small(first).wrapping_add(small(c - start)));
            }
        }
        return Ok(map);
    }
    let segments = r.u16(sub + 6)? / 2;
    let ends = sub + 14;
    let starts = ends + 2 * segments + 2;
    let deltas = starts + 2 * segments;
    let offsets = deltas + 2 * segments;
    for s in 0..segments {
        let (end, start) = (r.u16(ends + 2 * s)?, r.u16(starts + 2 * s)?);
        let (delta, offset) = (r.s16(deltas + 2 * s)?, r.u16(offsets + 2 * s)?);
        if start == 0xffff {
            continue;
        }
        for c in start..=end {
            let glyph = if offset == 0 {
                (c + delta) & 0xffff
            } else {
                match r.u16(offsets + 2 * s + offset + 2 * (c - start))? {
                    0 => 0,
                    raw => (raw + delta) & 0xffff,
                }
            };
            if glyph != 0 {
                map.insert(small(c), small(glyph));
            }
        }
    }
    Ok(map)
}
