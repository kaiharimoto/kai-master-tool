//! `core/ai/text/MicroCaps.kt`: micro caps that leave a name as it is written. The kit sets every label in capitals;
//! the assistant's name, and its possessive, keep their own spelling inside one ("ASK Ai", "Ai's NOTES"), a name
//! matched whole and case for case.
//!
//! Parity lane: `ai-text`.

use crate::ai::{text_of, units};
use crate::kotlin;

const QUOTE: u16 = 0x27;
const CURLY: u16 = 0x2019;

/// `MicroCaps.of(text, keep)`: `text` in capitals, the names in `keep` (in their order, the first that fits) as
/// written. Each unit is put in capitals on its own, as `uppercaseChar` does; with no name kept, the whole text is
/// `uppercase()`, the full mapping (`ß` is `SS`).
#[must_use]
pub fn of(text: &str, keep: &[String]) -> String {
    let names: Vec<Vec<u16>> = keep.iter().filter(|n| !kotlin::is_blank(n)).map(|n| units(n)).collect();
    if names.is_empty() {
        return kotlin::uppercase(text);
    }
    let t = units(text);
    let mut out: Vec<u16> = Vec::with_capacity(t.len());
    let mut i = 0usize;
    while i < t.len() {
        let hit = names.iter().find(|name| {
            t.get(i..i + name.len()) == Some(name.as_slice())
                && boundary(&t, i.checked_sub(1), false)
                && boundary(&t, Some(i + name.len()), true)
        });
        let Some(hit) = hit else {
            out.push(kotlin::uppercase_char(t[i]));
            i += 1;
            continue;
        };
        out.extend_from_slice(hit);
        i += hit.len();
        if i + 1 < t.len()
            && (t[i] == QUOTE || t[i] == CURLY)
            && t[i + 1] == u16::from(b's')
            && boundary(&t, Some(i + 2), false)
        {
            out.push(t[i]);
            out.push(u16::from(b's'));
            i += 2;
        }
    }
    text_of(&out)
}

fn boundary(t: &[u16], at: Option<usize>, allow_possessive: bool) -> bool {
    let Some(ch) = at.and_then(|a| t.get(a)) else { return true };
    if allow_possessive && (*ch == QUOTE || *ch == CURLY) {
        return true;
    }
    !kotlin::is_letter_or_digit(*ch)
}
