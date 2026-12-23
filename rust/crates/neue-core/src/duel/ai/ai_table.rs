//! `core/duel/ai/AiTable.kt`: what Ai may touch at the table. At a networked table both seats are people's, so its tools
//! on the table refuse.
//!
//! Parity lane: `duel-brief`.

/// `TABLE_TOOLS`: the tools that read or move the table in play.
pub const TABLE_TOOLS: &[&str] = &[
    "duel_state",
    "duel_moves",
    "duel_solve",
    "duel_search",
    "duel_opponent",
    "duel_act",
    "duel_peek",
    "duel_log",
    "duel_watch",
    "duel_setup",
];

/// `COMBO_ON_TABLE`: what `duel_combo` does that touches the table.
pub const COMBO_ON_TABLE: &[&str] = &["record", "run"];

const REFUSED: &str = concat!(
    "This is a networked table: both seats are people's, and the guest's seat is the guest's. You neither read nor move ",
    "it. Help after the duel (duel_records, the replay), or play at a table of your own."
);

/// `refusal(tool, action, networked)`: why Ai may not, at this table; none where it may.
#[must_use]
pub fn refusal(tool: &str, action: Option<&str>, networked: bool) -> Option<&'static str> {
    let touches =
        TABLE_TOOLS.contains(&tool) || (tool == "duel_combo" && action.is_some_and(|a| COMBO_ON_TABLE.contains(&a)));
    (networked && touches).then_some(REFUSED)
}
