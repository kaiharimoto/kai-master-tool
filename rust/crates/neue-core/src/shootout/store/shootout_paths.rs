//! `ShootoutPaths` (`core/shootout/store/ShootoutLog.kt`): where a deck's trials live, under the data folder.

/// `FOLDER`.
pub const FOLDER: &str = "shootout";
/// `ALONE`: the deck on its own.
pub const ALONE: &str = "alone.json";
/// `RUBRIC`.
pub const RUBRIC: &str = ".rubric.md";
/// `PRIORS`.
pub const PRIORS: &str = ".priors.json";
/// `ABLATION`.
pub const ABLATION: &str = ".ablation.json";
/// `VERSUS`: card against card's logs, a folder of the deck's own.
pub const VERSUS: &str = "versus";

/// `folder(deckId)`.
#[must_use]
pub fn folder(deck: &str) -> String {
    format!("{FOLDER}/{}", safe(deck))
}

/// The target's name in the deck's folder: the opponent deck's, or `alone`.
fn target(opponent: Option<&str>) -> String {
    opponent.map_or_else(|| "alone".to_string(), safe)
}

/// `file(deckId, opponentId)`: the trials.
#[must_use]
pub fn file(deck: &str, opponent: Option<&str>) -> String {
    match opponent {
        None => format!("{}/{ALONE}", folder(deck)),
        Some(id) => format!("{}/{}.json", folder(deck), safe(id)),
    }
}

/// `rubric(deckId, opponentId)`: how the person judges the matchup, in words Ai keeps.
#[must_use]
pub fn rubric(deck: &str, opponent: Option<&str>) -> String {
    format!("{}/{}{RUBRIC}", folder(deck), target(opponent))
}

/// `priors(deckId, opponentId)`: Ai's reading of the deck before any hand.
#[must_use]
pub fn priors(deck: &str, opponent: Option<&str>) -> String {
    format!("{}/{}{PRIORS}", folder(deck), target(opponent))
}

/// `ablation(deckId, opponentId)`: what each thing Ai is handed is worth, never trials.
#[must_use]
pub fn ablation(deck: &str, opponent: Option<&str>) -> String {
    format!("{}/{}{ABLATION}", folder(deck), target(opponent))
}

/// `isLog(name)`: a file of the deck's folder that holds trials.
#[must_use]
pub fn is_log(name: &str) -> bool {
    name.strip_suffix(".json").is_some() && !name.ends_with(PRIORS) && !name.ends_with(ABLATION)
}

/// `versusFolder(deckId)`.
#[must_use]
pub fn versus_folder(deck: &str) -> String {
    format!("{}/{VERSUS}", folder(deck))
}

/// `versus(deckId, opponentId, card, substitute)`: `versus/<target>.<card>.<substitute>.json`.
#[must_use]
pub fn versus(deck: &str, opponent: Option<&str>, card: i32, substitute: i32) -> String {
    format!("{}/{}.{card}.{substitute}.json", versus_folder(deck), target(opponent))
}

/// `safe(id)`: letters, digits, `-` and `_` kept, any other unit as `~` and its code, so two ids never share a file and
/// nothing leaves the folder; `alone` itself is escaped.
#[must_use]
pub fn safe(id: &str) -> String {
    if id == "alone" {
        return "~alone".to_string();
    }
    let mut out = String::new();
    for unit in id.encode_utf16() {
        match u8::try_from(unit).map(char::from) {
            Ok(c) if c.is_ascii_alphanumeric() || c == '-' || c == '_' => out.push(c),
            _ => out.push_str(&format!("~{unit:x}")),
        }
    }
    if out.is_empty() { "~".to_string() } else { out }
}
