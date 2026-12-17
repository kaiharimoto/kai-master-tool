//! `core/ai/memory/MemoryBudget.kt`'s marks: a memory file put in a context block ([`tagged`]), and how many of a
//! text's characters are such blocks ([`tagged_chars`]), in UTF-16 units. The budget itself is R6.1b's.
//!
//! Parity lane: `ai-windows`.

use crate::kotlin;

const OPEN: &str = "<memory file=\"";
const CLOSE: &str = "</memory>";

/// `MemoryBudget.tagged(file, body)`: `body` marked as memory from `file`.
#[must_use]
pub fn tagged(file: &str, body: &str) -> String {
    format!("{OPEN}{file}\">\n{}\n{CLOSE}", kotlin::trim(body))
}

/// `MemoryBudget.taggedChars(text)`: how many of `text`'s characters are memory blocks; an unclosed one runs to the end.
#[must_use]
pub fn tagged_chars(text: &str) -> usize {
    let units: Vec<u16> = text.encode_utf16().collect();
    let open: Vec<u16> = OPEN.encode_utf16().collect();
    let close: Vec<u16> = CLOSE.encode_utf16().collect();
    let index_of = |what: &[u16], from: usize| -> Option<usize> {
        (from..=units.len().saturating_sub(what.len())).find(|&i| units.get(i..i + what.len()) == Some(what))
    };
    let mut at = index_of(&open, 0);
    let mut sum = 0;
    while let Some(a) = at {
        let Some(end) = index_of(&close, a) else { return sum + (units.len() - a) };
        sum += end + close.len() - a;
        at = index_of(&open, end);
    }
    sum
}
