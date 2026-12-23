//! `core/duel/net/DuelWire.kt`, borrowed: a line of the log as one seat saw it ([`Line`]) and which moves ask the other
//! player to respond ([`opens`]). The messages (`Wire`, `WireCodec`) are the network's slice.
//!
//! Parity lane: `duel-table`.

use crate::duel::action::DuelAction;
use crate::kotlinx_class;

kotlinx_class! {
    /// `Line`: a line of the log, as the seat it is sent to saw it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Line {
        /// `i`: its entry.
        "i" => pub i: i32,
        /// `text`.
        "text" => pub text: String,
        /// `seat`: whose.
        "seat" => pub seat: Option<i32> = None,
        /// `chat`: words, not a move.
        "chat" => pub chat: bool = false,
        /// `turn`.
        "turn" => pub turn: i32 = 0,
        /// `at`.
        "at" => pub at: i64 = 0,
    }
}

/// `Windows.OFF`: the other player is never asked.
pub const OFF: &str = "off";
/// `Windows.ACTIVATIONS`: asked on an activation.
pub const ACTIVATIONS: &str = "activations";
/// `Windows.SUMMONS`: asked on a Summon too.
pub const SUMMONS: &str = "summons";
/// `Windows.ALWAYS`: asked on every move.
pub const ALWAYS: &str = "always";
/// `Windows.FULL`: asked on activations, Summons, attacks and each new phase.
pub const FULL: &str = "full";

/// `Windows.opens(actions, setting)`: whether these moves ask a player with this setting.
#[must_use]
pub fn opens(actions: &[DuelAction], setting: &str) -> bool {
    if setting == OFF {
        return false;
    }
    let table: Vec<&DuelAction> = actions.iter().filter(|a| !a.social()).collect();
    if table.is_empty() {
        return false;
    }
    if setting == ALWAYS {
        return true;
    }
    let activation = table.iter().any(|a| matches!(a, DuelAction::ChainAdd(_)));
    let summon = table.iter().any(|a| match a {
        DuelAction::Move(m) => matches!(m.how.as_deref(), Some("normal" | "special" | "tribute")),
        DuelAction::Token(_) => true,
        _ => false,
    });
    let battle_or_phase = table.iter().any(|a| matches!(a, DuelAction::Attack(_) | DuelAction::Phase(_)));
    activation || ((setting == SUMMONS || setting == FULL) && summon) || (setting == FULL && battle_or_phase)
}
