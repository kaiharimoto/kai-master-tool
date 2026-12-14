//! `core/ydk/DeckExports.kt`: the deck as a `ydke://` code and as a list a person reads.

use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::Deck;

/// `YdkeCodec.PREFIX`.
pub const YDKE_PREFIX: &str = "ydke://";

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Kotlin's `Base64.Default.encode`: the standard alphabet, padded.
fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let at = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (at(0) << 16) | (at(1) << 8) | at(2);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let symbol = usize::try_from((n >> shift) & 63).unwrap_or(0);
            out.push(if i <= chunk.len() { char::from(ALPHABET[symbol]) } else { '=' });
        }
    }
    out
}

/// Kotlin's `Base64.Default.decode`, or none where it throws: the standard alphabet only, padding required, the
/// bits under the padding zero, nothing after it, no whitespace.
fn unbase64(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let groups = bytes.chunks(4).count();
    for (g, group) in bytes.chunks(4).enumerate() {
        let padding = group.iter().rev().take_while(|b| **b == b'=').count();
        if padding > 2 || (padding > 0 && g + 1 != groups) {
            return None;
        }
        let mut n: u32 = 0;
        for &b in group.get(..4 - padding)? {
            let value = ALPHABET.iter().position(|a| *a == b)?;
            n = (n << 6) | u32::try_from(value).ok()?;
        }
        n <<= 6 * u32::try_from(padding).ok()?;
        let [_, high, middle, low] = n.to_be_bytes();
        let kept = [high, middle, low];
        let take = 3 - padding;
        // The bits under the padding must be zero.
        if kept.get(take..)?.iter().any(|b| *b != 0) {
            return None;
        }
        out.extend_from_slice(kept.get(..take)?);
    }
    Some(out)
}

/// `YdkeCodec.encode`: each section's passcodes as 32-bit little-endian integers, Base64'd, each followed by `!`.
#[must_use]
pub fn ydke_encode(deck: &Deck) -> String {
    let mut out = String::from(YDKE_PREFIX);
    for section in [&deck.main, &deck.extra, &deck.side] {
        let bytes: Vec<u8> = section.iter().flat_map(|id| id.0.to_le_bytes()).collect();
        out.push_str(&base64(&bytes));
        out.push('!');
    }
    out
}

/// `YdkeCodec.decode`: the deck in a code, or none. Trimmed the JVM's way; three sections at least, the rest ignored.
#[must_use]
pub fn ydke_decode(code: &str) -> Option<Deck> {
    let body = kotlin::trim(code).strip_prefix(YDKE_PREFIX)?;
    let parts: Vec<&str> = kotlin::split(body, '!').collect();
    if parts.len() < 3 {
        return None;
    }
    let mut sections = Vec::with_capacity(3);
    for part in parts.get(..3)? {
        let raw = unbase64(part)?;
        if !raw.len().is_multiple_of(4) {
            return None;
        }
        let ids = raw.chunks_exact(4).map(|b| CardId(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))).collect();
        sections.push(ids);
    }
    let [main, extra, side]: [Vec<CardId>; 3] = sections.try_into().ok()?;
    Some(Deck { main, extra, side })
}

/// `DeckText.write`: each section that holds a card, as `Main Deck (40)` and a line a card, `3 Name`, in the order
/// each card first appears; a card `name` does not know is written by its passcode.
#[must_use]
pub fn deck_text(deck: &Deck, name: impl Fn(CardId) -> Option<String>) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (title, ids) in [("Main Deck", &deck.main), ("Extra Deck", &deck.extra), ("Side Deck", &deck.side)] {
        if ids.is_empty() {
            continue;
        }
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(format!("{title} ({})", ids.len()));
        let mut counts: Vec<(CardId, usize)> = Vec::new();
        for id in ids {
            match counts.iter_mut().find(|(seen, _)| seen == id) {
                Some((_, n)) => *n += 1,
                None => counts.push((*id, 1)),
            }
        }
        for (id, n) in counts {
            let written = name(id).unwrap_or_else(|| id.0.to_string());
            lines.push(format!("{n} {written}"));
        }
    }
    lines.join("\n")
}
