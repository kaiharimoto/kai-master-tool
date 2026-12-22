//! `core/ai/crew/Unwatched.kt`: what this desk does not know of a conversation's start. A value of its own, never one of
//! the taint's sources, and read beside them by Claude at the desk alone ([`for_claude`]).
//!
//! Parity lane: `crew-words`.

use super::taint;

/// `Unwatched`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unwatched {
    /// Not begun on this desk.
    NotBegunHere,
    /// Its file arrived from another device.
    Arrived,
}

impl Unwatched {
    /// Every value, in its order.
    pub const ENTRIES: &'static [Self] = &[Self::NotBegunHere, Self::Arrived];

    /// `name`, as a conversation's record keeps it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::NotBegunHere => "NOT_BEGUN_HERE",
            Self::Arrived => "ARRIVED",
        }
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::NotBegunHere => "unknown: not begun on this desk",
            Self::Arrived => "unknown: it arrived from another device",
        }
    }

    /// `Unwatched.named(name)`: a stored name read back; a newer build's is dropped.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ENTRIES.iter().copied().find(|u| u.name() == name)
    }
}

/// `Unwatched.forClaude(taint, unknown)`: the real taint, then each unknown.
#[must_use]
pub fn for_claude(tainted: &[String], unknown: &[Unwatched]) -> Vec<String> {
    let words: Vec<String> =
        Unwatched::ENTRIES.iter().filter(|u| unknown.contains(u)).map(|u| u.words().to_string()).collect();
    taint::add(tainted, &words)
}
