//! `core/ai/brain/DecisionCheck.kt`: a decision entry judged by the misplay finder at moments the app's code finds, never
//! moments Ai picks: how its choice fared at each, and the state they give it.
//!
//! Finding the moments, reading the choice there and weighing it (`moments`, `choiceAt`, `outcome`, `run`) need the table's
//! command line and the misplay finder, so they are left to the slice that brings Ai to the table (R6.6).
//!
//! Parity lane: `ai-line-check`.

use std::sync::LazyLock;

use crate::ai::playbook::playbook::Play;
use crate::kotlin::regex::Regex;

use super::brain_items::BrainState;

/// `DecisionCheck.MOST`: the most moments judged.
pub const MOST: usize = 8;
/// `DecisionCheck.FEWEST`: fewer moments, or fewer judged, and the entry cannot be checked.
pub const FEWEST: usize = 3;

/// `DecisionCheck.Outcome`: how the choice fared at a moment: within an inaccuracy, a miss on a complete search, or
/// neither, not judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// `within`.
    pub within: bool,
    /// `missed`.
    pub missed: bool,
}

/// `DecisionCheck.Reading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// `state`.
    pub state: BrainState,
    /// `why`.
    pub why: String,
    /// `found`.
    pub found: usize,
    /// `judged`.
    pub judged: usize,
    /// `within`.
    pub within: usize,
}

/// `DecisionCheck.always(p)`: "always" or "never" asks every judged moment; anything else asks most.
#[must_use]
pub fn always(p: &Play) -> bool {
    static ALWAYS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(always|never|every time)\b", true));
    ALWAYS.contains_match_in(&format!("{} {} {} {}", p.title, p.body, p.choice, p.why))
}

/// `DecisionCheck.verdict(always, found, outcomes)`: the entry's state from its outcomes over `found` moments.
#[must_use]
pub fn verdict(always: bool, found: usize, outcomes: &[Outcome]) -> Reading {
    let judged = outcomes.iter().filter(|o| o.within || o.missed).count();
    let within = outcomes.iter().filter(|o| o.within).count();
    let missed = outcomes.iter().filter(|o| o.missed).count();
    let words = format!("within an inaccuracy at {within} of {judged} moments judged");
    let (state, why) = if found < FEWEST {
        let s = if found == 1 { "" } else { "s" };
        (BrainState::Uncheckable, format!("{found} moment{s} seen in your replays"))
    } else if judged < FEWEST {
        (BrainState::Uncheckable, format!("{judged} of {found} moments could be judged"))
    } else if always && missed > 0 {
        (BrainState::Contradicted, format!("{words}; it says always"))
    } else if always || within * 2 > judged {
        (BrainState::Measured, words)
    } else if missed * 2 >= judged {
        (BrainState::Contradicted, format!("{words}; most of the time it was not"))
    } else {
        (BrainState::Uncheckable, words)
    };
    Reading { state, why, found, judged, within }
}
