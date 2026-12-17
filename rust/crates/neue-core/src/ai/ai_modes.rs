//! `core/ai/AiModes.kt`: every mode a conversation with Ai can be in, and what it is. A mode an older or newer build
//! does not know reads as a chat, and never sends Claude a word.
//!
//! Parity lane: `ai-tiers`.

use super::chat::{
    MODE_AGENT, MODE_CHAT, MODE_COURSE, MODE_DUEL, MODE_EFFECTS, MODE_KEEPER, MODE_MATCH, MODE_PLANNER, MODE_PRESENT,
    MODE_PRINCIPLES, MODE_PROFILE, MODE_REFACTOR, MODE_RESTYLE, MODE_RUBRIC, MODE_SEMINAR, MODE_SHOOTOUT, MODE_SLEEP,
    MODE_STUDY, MODE_SWARM, MODE_TUNE, MODE_WORLD, MODE_WRITE,
};

/// `AiModes.Mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Mode {
    /// Its id.
    pub id: &'static str,
    /// What the panel's head says while a conversation is in it; none, the connection alone.
    pub heading: Option<&'static str>,
    /// It may change a deck.
    pub changes_decks: bool,
    /// It may open another deck.
    pub opens_other_decks: bool,
    /// From the card text and the rules alone: the web and the field closed.
    pub text_alone: bool,
    /// It may ask an advisor.
    pub takes_advice: bool,
    /// Blind work: a judgment the person's own answers are held out from.
    pub blind: bool,
    /// It may send Claude a message, opted into.
    pub tells_claude: bool,
}

/// `Mode(id)`, every property at its default.
const fn mode(id: &'static str) -> Mode {
    Mode {
        id,
        heading: None,
        changes_decks: true,
        opens_other_decks: true,
        text_alone: false,
        takes_advice: true,
        blind: false,
        tells_claude: false,
    }
}

/// A mode that changes no deck and opens no other.
const fn kept(id: &'static str) -> Mode {
    Mode { changes_decks: false, opens_other_decks: false, ..mode(id) }
}

/// `AiModes.ALL`, in Kotlin's order.
pub const ALL: &[Mode] = &[
    Mode { tells_claude: true, ..mode(MODE_CHAT) },
    kept(MODE_TUNE),
    kept(MODE_STUDY),
    Mode { text_alone: true, takes_advice: false, ..kept(MODE_PRINCIPLES) },
    kept(MODE_REFACTOR),
    kept(MODE_WRITE),
    Mode { heading: Some("Learning from a seminar"), ..kept(MODE_SEMINAR) },
    Mode { changes_decks: false, ..mode(MODE_PROFILE) },
    mode(MODE_PRESENT),
    mode(MODE_RESTYLE),
    Mode { heading: Some("At the duel table"), takes_advice: false, ..mode(MODE_DUEL) },
    Mode { heading: Some("In Ai World"), ..mode(MODE_WORLD) },
    Mode { blind: true, ..kept(MODE_SHOOTOUT) },
    Mode { heading: Some("Shootout interview"), ..kept(MODE_RUBRIC) },
    Mode { heading: Some("Writing effects"), ..kept(MODE_EFFECTS) },
    kept(MODE_COURSE),
    Mode { takes_advice: false, ..mode(MODE_MATCH) },
    Mode { heading: Some("An agent"), ..kept(MODE_AGENT) },
    Mode { heading: Some("Sleep"), takes_advice: false, blind: true, ..kept(MODE_SLEEP) },
    Mode { heading: Some("Heavy Swarm"), takes_advice: false, ..kept(MODE_SWARM) },
    Mode { heading: Some("The advisor"), takes_advice: false, ..kept(MODE_KEEPER) },
    Mode { heading: Some("The planner"), takes_advice: false, ..kept(MODE_PLANNER) },
];

fn by_id(id: &str) -> Option<&'static Mode> {
    ALL.iter().find(|m| m.id == id)
}

/// `AiModes.of(id)`: a mode this build does not know reads as a chat.
#[must_use]
pub fn of(id: &str) -> &'static Mode {
    by_id(id).unwrap_or(&ALL[0])
}

/// `AiModes.tellsClaude(id)`: only a mode that says so; one this build does not know never.
#[must_use]
pub fn tells_claude(id: &str) -> bool {
    by_id(id).is_some_and(|m| m.tells_claude)
}
