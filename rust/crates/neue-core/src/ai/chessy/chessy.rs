//! `core/ai/chessy/Chessy.kt`: the rules of her story that are not a picture: the words typed to call her up, when her
//! takeover is due, and her three sheet faces.
//!
//! Parity lane: `chessy-words`.

use super::chessy_mood::{ChessyEye, ChessyLips, ChessyMood};
use crate::kotlin::{lowercase, trim};
use crate::stored::generated::AiPrefs;

/// `CHESSY_NAME`: her name, shown wherever the assistant is named while she is the assistant.
pub const CHESSY_NAME: &str = "Chessy";

/// `SlashCommand`: what the chat's composer can say to the app itself rather than to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlashCommand {
    /// Makes her the assistant at once, with no cinematic.
    Chessy,
    /// Plays the takeover now, whoever the assistant is.
    Takeover,
    /// Chessy's full cat voice in her replies, on or off.
    CatMode,
    /// Ai back as the assistant.
    Ai,
}

impl SlashCommand {
    /// `entries`.
    pub const ENTRIES: [Self; 4] = [Self::Chessy, Self::Takeover, Self::CatMode, Self::Ai];

    /// `word`: what is typed after the slash.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Chessy => "chessy",
            Self::Takeover => "takeover",
            Self::CatMode => "catmode",
            Self::Ai => "ai",
        }
    }

    /// `parse`: the command a message is, or none: the whole message, after trimming, is a slash and a command's word, in
    /// any case. Anything else goes to the model as it is.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let word = lowercase(trim(text).strip_prefix('/')?);
        Self::ENTRIES.into_iter().find(|c| c.word() == word)
    }
}

/// `TakeoverGate.USES`: replies Ai finishes before she breaks in.
pub const USES: i32 = 5;

/// `AiPrefs.TAKEOVER_NONE`.
const TAKEOVER_NONE: &str = "none";

/// `TakeoverGate.due`: whether her takeover is due now: the assistant is on, it has not played, enough replies are done,
/// and nothing is under way (`busy` is the app's say on that last part).
#[must_use]
pub fn takeover_due(prefs: &AiPrefs, busy: bool) -> bool {
    prefs.enabled && !busy && prefs.takeover == TAKEOVER_NONE && prefs.uses >= USES
}

/// `ChessyFaces.GRIN`: the face her face layer wears.
pub const GRIN: &str = "grin";
/// `ChessyFaces.FANGS`.
pub const FANGS: &str = "fangs";
/// `ChessyFaces.TONGUE`.
pub const TONGUE: &str = "tongue";

/// `ChessyFaces.ofMood`: the whole face nearest a mood, worn when the mood parts are missing.
#[must_use]
pub fn face_of_mood(m: &ChessyMood) -> &'static str {
    if m.lips == ChessyLips::Tongue || (m.eye_l == ChessyEye::Shut && m.eye_r == ChessyEye::Shut) {
        TONGUE
    } else if m.lips == ChessyLips::Fangs || m.eye_l == ChessyEye::Wide {
        FANGS
    } else {
        GRIN
    }
}
