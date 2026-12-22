//! `GoldfishCodec` of `core/duel/effects/goldfish/GoldfishResult.kt`, borrowed: a target read from what Ai was given,
//! and a target as text. A deck's goldfish file and its kept results are a later slice.
//!
//! Parity lane: `ai-code`.

use crate::ai::take;
use crate::duel::effects::fx_codec::FxCodec;
use crate::json::Element;
use crate::kotlin;
use crate::kotlinx::{self, Typed};

use super::end_board::{BoardCond, EndBoard};

/// `GoldfishCodec.EXAMPLE`: how a target's conditions are written, for an error that teaches.
pub const EXAMPLE: &str = "[{\"t\": \"controls\", \"where\": {\"t\": \"name-has\", \"word\": \"Example\"}, \"n\": 2}, {\"t\": \"interruptions\", \"n\": 1}]";

/// `GoldfishCodec.MOST_CONDITIONS`.
pub const MOST_CONDITIONS: usize = 12;

/// `GoldfishCodec.encodeTarget(t)`.
#[must_use]
pub fn encode_target(t: &EndBoard) -> String {
    kotlinx::encode(t, &FxCodec::JSON).unwrap_or_default()
}

/// `GoldfishCodec.target(id, name, deck, all, by, at)`.
///
/// # Errors
///
/// What is wrong with it, in words that show a call that works.
pub fn target(id: &str, name: &str, deck: &str, all: Option<&Element>, by: &str, at: i64) -> Result<EndBoard, String> {
    if kotlin::is_blank(name) {
        return Err("a target needs a name, like \"Two Example monsters + one negate\"".to_string());
    }
    let Some(Element::Array(list)) = all else {
        return Err(format!("all is a list of conditions, like {EXAMPLE}"));
    };
    if list.is_empty() {
        return Err(format!("all is empty: give at least one condition, like {EXAMPLE}"));
    }
    if list.len() > MOST_CONDITIONS {
        return Err(format!("at most {MOST_CONDITIONS} conditions a target ({} given)", list.len()));
    }
    let mut conditions = Vec::new();
    for (i, e) in list.iter().enumerate() {
        // Reading never fails: a condition this build cannot read is its `Unknown`.
        match BoardCond::read(e, &FxCodec::JSON) {
            Ok(c) if !matches!(c, BoardCond::Unknown(_)) => conditions.push(c),
            _ => {
                return Err(format!(
                    "condition {} is no condition this build knows: “t” is controls, set, holds, gy, banished, \
                     interruptions or any-of — like {EXAMPLE}",
                    i + 1
                ));
            }
        }
    }
    Ok(EndBoard {
        id: id.to_string(),
        name: take(kotlin::trim(name), 120),
        deck: deck.to_string(),
        all: conditions,
        by: by.to_string(),
        at,
    })
}
