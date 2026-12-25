//! `core/ai/playbook/PlaybookIds.kt`: what a playbook's entries are called. Two devices each learned something of one deck
//! before they synced, both numbered it `line-7`, and one of the two was dropped (B400). So a new entry's id carries a short
//! print of its own words before its number, `line-k3f9x-7`. Entries stored before keep the ids they have.
//!
//! An older build reads an id as any text, and orders entries by the number after the last dash, so the number stays last.
//!
//! Parity lane: `ai-playbook`.

use super::playbook::{Confidence, Play};

/// `PlaybookIds.of(play, n)`: the id of `play`, new, as the book's entry number `n`.
#[must_use]
pub fn of(play: &Play, n: i32) -> String {
    format!("{}-{}-{n}", play.kind.word(), print(play))
}

/// `PlaybookIds.shared(id)`: whether two devices may each have given it to an entry of their own: it is of before, a number
/// and no print.
#[must_use]
pub fn shared(id: &str) -> bool {
    id.find('-') == id.rfind('-')
}

/// `PlaybookIds.plain(id)`: `id` without its print, `line-7`: what puts equals in order, so that a print never does.
#[must_use]
pub fn plain(id: &str) -> String {
    let kind = id.split_once('-').map_or(id, |(kind, _)| kind);
    format!("{kind}-{}", id.rsplit_once('-').map_or(id, |(_, number)| number))
}

/// `PlaybookIds.apart(play)`: what it is called once told apart from another entry with its id, the same on every device that
/// tells them apart.
#[must_use]
pub fn apart(play: &Play) -> String {
    let (before, number) = play.id.rsplit_once('-').unwrap_or((&play.id, &play.id));
    format!("{before}-x-{}-{number}", print(play))
}

/// `PlaybookIds.same(a, b)`: the same words, whatever a check, a source or a time set on them since.
#[must_use]
pub fn same(a: &Play, b: &Play) -> bool {
    let words = |p: &Play| Play {
        id: String::new(),
        sources: Vec::new(),
        check: None,
        confidence: Confidence::Stated,
        updated_at: 0,
        ..p.clone()
    };
    words(a) == words(b)
}

/// Five letters and digits of what it says: FNV-1a, 64 bits, over UTF-16 as Kotlin counts it.
fn print(p: &Play) -> String {
    const LENGTH: u32 = 5;
    let mut said = vec![&p.title, &p.body, &p.situation, &p.choice, &p.why, &p.end_board, &p.against];
    said.extend(&p.needs);
    said.extend(p.steps.iter().flat_map(|s| [&s.card, &s.action, &s.result]));
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (i, words) in said.into_iter().enumerate() {
        for unit in (i > 0).then_some(u16::from(b'\n')).into_iter().chain(words.encode_utf16()) {
            hash = (hash ^ u64::from(unit)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    (0..LENGTH).rev().map(|at| char::from_digit(digit(hash, at), 36).unwrap_or('0')).collect()
}

/// The digit of `hash` that stands at `at` from the right, written in letters and digits.
fn digit(hash: u64, at: u32) -> u32 {
    u32::try_from(hash / 36_u64.pow(at) % 36).unwrap_or(0)
}
