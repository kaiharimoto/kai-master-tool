//! `core/ydk/DeckQr.kt`: the whole deck as QR codes.
//!
//! A code's body is the deck's own `.ydkx` under a `#name` line and a `#covers` line, zlib'd, then written in Base45
//! behind `NMT1:`. A deck too large for one comfortable code is split into parts, `NMT1P:<i>/<n>/<tag>:`, the tag a
//! hash of the whole; only a deck past the most parts sheds its extras, then its groups.
//!
//! zlib is the platform's: the JDK's and Android's do not write the same bytes, so a code is held to being read by
//! any build, not to its characters. [`Miniz`] is this crate's.

use super::base45;
use super::ydk_codec::{self, YdkDocument, YdkParseResult};
use crate::deck::deck_groups_codec;
use crate::json::{self, Element, Object};
use crate::kotlin;

/// `DeckQr.PREFIX`.
pub const PREFIX: &str = "NMT1:";
/// `DeckQr.PART_PREFIX`.
pub const PART_PREFIX: &str = "NMT1P:";
/// `DeckQr.SINGLE_CHARS`: one code up to this many characters.
pub const SINGLE_CHARS: usize = 1600;
/// `DeckQr.PART_CHARS`: past one code, parts of at most this.
pub const PART_CHARS: usize = 1200;
/// `DeckQr.MAX_PARTS`.
pub const MAX_PARTS: usize = 24;
/// The most a code may inflate to.
const INFLATED_LIMIT: usize = 1 << 20;
const NAME: &str = "#name ";
const COVERS: &str = "#covers ";

/// `Zlib`: the platform's compression.
pub trait Zlib {
    /// The bytes deflated, zlib-wrapped.
    fn deflate(&self, bytes: &[u8]) -> Vec<u8>;
    /// The bytes inflated, or none when they are no zlib stream or would grow past `limit`.
    fn inflate(&self, bytes: &[u8], limit: usize) -> Option<Vec<u8>>;
}

/// zlib in Rust, at the best compression, as `JvmZlib` asks of the JDK's.
pub struct Miniz;

impl Zlib for Miniz {
    fn deflate(&self, bytes: &[u8]) -> Vec<u8> {
        miniz_oxide::deflate::compress_to_vec_zlib(bytes, 9)
    }

    fn inflate(&self, bytes: &[u8], limit: usize) -> Option<Vec<u8>> {
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, limit).ok()
    }
}

/// `DeckQrCode`: each code's text, what they carry, and what a deck too large had to leave behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckQrCode {
    /// The codes.
    pub parts: Vec<String>,
    /// What they carry, in words.
    pub carries: Vec<String>,
    /// What was left behind, in words.
    pub left_out: Vec<String>,
}

/// `DeckRead`: a deck read from a code, with its name and covers when it carried them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeckRead {
    /// The deck file it held.
    pub parsed: YdkParseResult,
    /// Its name.
    pub name: Option<String>,
    /// Its covers.
    pub covers: Vec<i32>,
}

/// `DeckQr.write`: the codes for a deck, or none when even its cards and name do not fit. `limits` are the most
/// parts, one code's characters and a part's, [`MAX_PARTS`], [`SINGLE_CHARS`] and [`PART_CHARS`] when none.
pub fn write(
    name: &str,
    document: &YdkDocument,
    covers: &[i32],
    zlib: &dyn Zlib,
    limits: Option<(usize, usize, usize)>,
) -> Result<Option<DeckQrCode>, json::EncodingError> {
    let (max_parts, single_chars, part_chars) = limits.unwrap_or((MAX_PARTS, SINGLE_CHARS, PART_CHARS));
    let extended = document.extended.as_ref();
    let only_groups = extended.and_then(|e| e.get("groups")).map(|g| {
        let mut o = Object::default();
        o.put("groups", g.clone());
        o
    });
    let groups_and_sets = extended.and_then(|e| {
        let mut o = Object::default();
        for (key, value) in e.entries() {
            if key == "groups" || key == "groupSets" {
                o.put(key, value.clone());
            }
        }
        (!o.is_empty()).then_some(o)
    });
    // Everything; then the groups and their sets; then the groups alone; then the cards, the name and the covers.
    let mut tries: Vec<Option<Object>> = Vec::new();
    for attempt in [extended.cloned(), groups_and_sets, only_groups, None] {
        if !tries.contains(&attempt) {
            tries.push(attempt);
        }
    }
    for attempt in tries {
        let text = body(name, &document.deck, attempt.as_ref(), covers)?;
        let payload = base45::encode(&zlib.deflate(text.as_bytes()));
        let parts = split(&payload, single_chars, part_chars);
        if parts.len() <= max_parts {
            return Ok(Some(DeckQrCode {
                parts,
                carries: describe(attempt.as_ref(), covers),
                left_out: left_out(extended, attempt.as_ref()),
            }));
        }
    }
    Ok(None)
}

/// One code, or even parts of at most `part_chars`, each carrying its place, the count and the whole's tag.
fn split(payload: &str, single_chars: usize, part_chars: usize) -> Vec<String> {
    if PREFIX.len() + payload.len() <= single_chars {
        return vec![format!("{PREFIX}{payload}")];
    }
    let count = payload.len().div_ceil(part_chars).max(2);
    let size = payload.len().div_ceil(count);
    let chunks: Vec<&str> = (0..payload.len())
        .step_by(size)
        .map(|at| payload.get(at..(at + size).min(payload.len())).unwrap_or_default())
        .collect();
    let tag = tag(payload);
    chunks
        .iter()
        .enumerate()
        .map(|(i, chunk)| format!("{PART_PREFIX}{}/{}/{tag}:{chunk}", i + 1, chunks.len()))
        .collect()
}

/// `DeckQr.tag`: FNV-1a over the code's UTF-16 units, in upper-case base 36.
#[must_use]
pub fn tag(payload: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for unit in payload.encode_utf16() {
        h ^= u32::from(unit);
        h = h.wrapping_mul(0x0100_0193);
    }
    let mut digits = Vec::new();
    let mut n = h;
    loop {
        digits.push(char::from_digit(n % 36, 36).unwrap_or('0').to_ascii_uppercase());
        n /= 36;
        if n == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

/// The deck file a code carries, under its name and covers.
fn body(
    name: &str,
    deck: &crate::model::deck::Deck,
    extended: Option<&Object>,
    covers: &[i32],
) -> Result<String, json::EncodingError> {
    let mut out = format!("{NAME}{}\n", name.replace(['\n', '\r'], " "));
    // An own picture (a negative choice) is a file on this machine only.
    let shared: Vec<String> = covers.iter().filter(|c| **c > 0).map(ToString::to_string).collect();
    if !shared.is_empty() {
        out.push_str(&format!("{COVERS}{}\n", shared.join(",")));
    }
    out.push_str(&ydk_codec::write(deck, None, None)?);
    if let Some(extended) = extended {
        out.push_str("#ydkx-extended\n");
        out.push_str(&json::write(&Element::Object(extended.clone()))?);
        out.push('\n');
    }
    Ok(out)
}

/// `sidingPatterns` as `siding patterns`: a space where a lower-case letter meets a capital, then lowered.
fn words(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        out.push(c);
        if c.is_ascii_lowercase() && chars.get(i + 1).is_some_and(char::is_ascii_uppercase) {
            out.push(' ');
            out.push(chars[i + 1]);
            i += 1;
        }
        i += 1;
    }
    out.to_lowercase()
}

fn describe(extended: Option<&Object>, covers: &[i32]) -> Vec<String> {
    let mut out = vec!["the cards".to_string(), "the name".to_string()];
    let stored = deck_groups_codec::read(extended);
    let groups = stored.groups.groups.len();
    if groups > 0 {
        out.push(if groups == 1 { "1 group".to_string() } else { format!("{groups} groups") });
    }
    let goals = stored.goals.len();
    if goals > 0 {
        out.push(if goals == 1 { "1 hand goal".to_string() } else { format!("{goals} hand goals") });
    }
    let shared = covers.iter().filter(|c| **c > 0).count();
    if shared > 0 {
        out.push(if shared == 1 { "the cover".to_string() } else { format!("the {shared} covers") });
    }
    for key in extended.map(Object::keys).into_iter().flatten() {
        if key != "groups" && key != "version" {
            out.push(words(key));
        }
    }
    out
}

fn left_out(full: Option<&Object>, carried: Option<&Object>) -> Vec<String> {
    full.map(Object::keys)
        .into_iter()
        .flatten()
        .filter(|key| *key != "version" && carried.is_none_or(|c| c.get(key).is_none()))
        .map(words)
        .collect()
}

/// `DeckQr.read`: the deck in a code this writes, or none.
#[must_use]
pub fn read(text: &str, zlib: &dyn Zlib) -> Option<DeckRead> {
    let start = text.find(PREFIX)?;
    if !kotlin::is_blank(text.get(..start)?) {
        return None;
    }
    // Not trimmed at the end but for line ends: a space is a Base45 digit.
    let payload = text.get(start + PREFIX.len()..)?.trim_end_matches(['\n', '\r']);
    let bytes = base45::decode(payload)?;
    let inflated = zlib.inflate(&bytes, INFLATED_LIMIT)?;
    let body = String::from_utf8_lossy(&inflated).into_owned();
    let lines: Vec<&str> = kotlin::lines(&body).into_iter().take(3).collect();
    let name =
        lines.iter().find_map(|l| l.strip_prefix(NAME)).map(kotlin::trim).filter(|n| !n.is_empty()).map(str::to_string);
    let covers = lines
        .iter()
        .find_map(|l| l.strip_prefix(COVERS))
        .map(|list| {
            kotlin::split(list, ',')
                .filter_map(|c| kotlin::to_int_or_null(kotlin::trim(c)))
                .filter(|c| *c > 0)
                .collect()
        })
        .unwrap_or_default();
    Some(DeckRead { parsed: ydk_codec::parse(&body), name, covers })
}

/// `DeckQrParts.Offer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// A whole code: the text as it was, or the parts joined.
    Whole(String),
    /// A part: how many are in, of how many, and whether this one was new.
    Part {
        /// In.
        have: usize,
        /// Of.
        of: usize,
        /// New.
        new: bool,
    },
}

/// `DeckQrParts`: the parts of a split code, collected in any order.
#[derive(Debug, Default)]
pub struct DeckQrParts {
    parts: Vec<(usize, String)>,
    tag: Option<String>,
    of: usize,
}

/// `NMT1P:(\d{1,3})/(\d{1,3})/([0-9A-Z]{1,8}):(.*)`, the whole text.
fn header(text: &str) -> Option<(usize, usize, &str, &str)> {
    let rest = text.strip_prefix(PART_PREFIX)?;
    let number = |s: &str| -> Option<(usize, usize)> {
        let digits = s.bytes().take_while(u8::is_ascii_digit).count();
        if !(1..=3).contains(&digits) {
            return None;
        }
        Some((s.get(..digits)?.parse().ok()?, digits))
    };
    let (at, n) = number(rest)?;
    let rest = rest.get(n..)?.strip_prefix('/')?;
    let (count, n) = number(rest)?;
    let rest = rest.get(n..)?.strip_prefix('/')?;
    let tag_len = rest.bytes().take_while(|b| b.is_ascii_digit() || b.is_ascii_uppercase()).count();
    if !(1..=8).contains(&tag_len) {
        return None;
    }
    let tag = rest.get(..tag_len)?;
    let chunk = rest.get(tag_len..)?.strip_prefix(':')?;
    // `.` takes no line end.
    if chunk.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}']) {
        return None;
    }
    Some((at, count, tag, chunk))
}

impl DeckQrParts {
    /// `offer`: a text as a camera met it.
    pub fn offer(&mut self, text: &str) -> Offer {
        let trimmed = kotlin::trim_start(text.trim_matches(['\n', '\r']));
        let Some((at, count, part_tag, chunk)) = header(trimmed) else { return Offer::Whole(text.to_string()) };
        if count < 1 || !(1..=count).contains(&at) {
            return Offer::Part { have: self.parts.len(), of: self.of, new: false };
        }
        if self.tag.as_deref() != Some(part_tag) || count != self.of {
            self.parts.clear();
            self.tag = Some(part_tag.to_string());
            self.of = count;
        }
        let new = if let Some(entry) = self.parts.iter_mut().find(|(i, _)| *i == at) {
            entry.1 = chunk.to_string();
            false
        } else {
            self.parts.push((at, chunk.to_string()));
            true
        };
        if self.parts.len() < self.of {
            return Offer::Part { have: self.parts.len(), of: self.of, new };
        }
        let payload: String =
            (1..=self.of).filter_map(|i| self.parts.iter().find(|(at, _)| *at == i).map(|(_, c)| c.as_str())).collect();
        let whole = (tag(&payload) == self.tag.clone().unwrap_or_default()).then_some(payload);
        self.parts.clear();
        self.tag = None;
        self.of = 0;
        match whole {
            Some(payload) => Offer::Whole(format!("{PREFIX}{payload}")),
            None => Offer::Part { have: 0, of: count, new: false },
        }
    }
}

/// `DeckQrGrid.side`: the side of each code at `cols` columns.
#[must_use]
pub fn grid_side(count: i32, cols: i32, size: (f32, f32), gap: f32, label: f32) -> f32 {
    let (width, height) = size;
    let rows = (count + cols - 1) / cols;
    let across = (width - gap * whole(cols - 1)) / whole(cols);
    let down = (height - gap * whole(rows - 1)) / whole(rows) - label;
    across.min(down).max(0.0)
}

/// `DeckQrGrid.columns`: the columns that make each code largest, the fewest of the largest, and no more than leave
/// each code `least` across, which a camera needs, unless one does not (B73).
#[must_use]
pub fn grid_columns(count: i32, size: (f32, f32), gap: f32, label: f32, least: f32) -> i32 {
    let mut best = 1;
    let mut largest = f32::NEG_INFINITY;
    let across = |cols: i32| (size.0 - gap * whole(cols - 1)) / whole(cols);
    for cols in (1..=count.max(1)).filter(|cols| *cols == 1 || across(*cols) >= least) {
        let s = grid_side(count, cols, size, gap, label);
        if s > largest {
            (best, largest) = (cols, s);
        }
    }
    best
}

/// A small whole number as a float, exactly, as Kotlin's `Int` arithmetic with a `Float` does.
fn whole(n: i32) -> f32 {
    i16::try_from(n).map_or(f32::NAN, f32::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::card::CardId;
    use crate::model::deck::Deck;

    /// A code this crate's zlib writes reads back as the deck it was written from, whole and split.
    #[test]
    fn a_code_miniz_writes_reads_back_whole_and_in_parts() {
        let deck = Deck {
            main: (0..40).map(|i| CardId(10_000_000 + i * 7)).collect(),
            extra: (0..15).map(|i| CardId(20_000_000 + i)).collect(),
            side: (0..15).map(|i| CardId(30_000_000 + i * 3)).collect(),
        };
        let document = YdkDocument { deck: deck.clone(), ..YdkDocument::default() };
        for limits in [None, Some((MAX_PARTS, 100, 60))] {
            let code = write("A deck", &document, &[7, -1], &Miniz, limits).expect("written").expect("fits");
            let mut parts = DeckQrParts::default();
            let mut whole = None;
            for part in code.parts.iter().rev() {
                if let Offer::Whole(text) = parts.offer(part) {
                    whole = Some(text);
                }
            }
            let read = read(&whole.expect("the parts join"), &Miniz).expect("read");
            assert_eq!(read.parsed.document.deck, deck);
            assert_eq!(read.name.as_deref(), Some("A deck"));
            assert_eq!(read.covers, [7]);
        }
    }
}
