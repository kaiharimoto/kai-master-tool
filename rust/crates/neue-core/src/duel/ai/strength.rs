//! `DuelPrefs.effort` and `DuelPrefs.steps` (`core/duel/DuelPrefs.kt`): how hard Ai thinks at the table, and how much it may
//! read before it moves.
//!
//! Parity lane: `ai-strength`.

/// `DuelPrefs.FAST`.
const FAST: &str = "fast";
/// `DuelPrefs.MAX`.
const MAX: &str = "max";

const LADDER: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// `DuelPrefs.effort(strength, offered, fallback)`: the effort wanted at `strength` among what the provider offers, else the
/// nearest below it, else the first it lists; `fallback` where it takes none.
#[must_use]
pub fn effort<'a>(strength: &str, offered: &[&'a str], fallback: &'a str) -> &'a str {
    let Some(first) = offered.first() else { return fallback };
    let want = match strength {
        FAST => 0,
        MAX => 3,
        _ => 2,
    };
    LADDER[..=want].iter().rev().find_map(|e| offered.iter().find(|o| *o == e)).unwrap_or(first)
}

/// `DuelPrefs.steps(strength, base)`: the rounds of tools one cue may take.
#[must_use]
pub fn steps(strength: &str, base: usize) -> usize {
    match strength {
        FAST => base,
        MAX => base * 3,
        _ => base * 2,
    }
}
