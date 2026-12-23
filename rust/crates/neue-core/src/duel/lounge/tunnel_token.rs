//! `core/duel/lounge/TunnelToken.kt`: Cloudflare's tunnel token out of whatever was pasted: the bare token, or the install
//! line it shows for each system.
//!
//! Parity lane: `lounge-gate`.

use std::sync::LazyLock;

use crate::kotlin::{self, regex::Regex};

const MIN: usize = 20;
const FLAG: &str = "--token=";

/// `TunnelToken.extract(paste)`: the last word that is a token, else the paste, trimmed.
#[must_use]
pub fn extract(paste: &str) -> String {
    static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s+", false));
    let bare = |w: &str| w.trim_matches(['"', '\'', '`']).to_string();
    let paste = kotlin::trim(paste);
    let word = |w: &String| {
        let w = bare(w);
        bare(w.split_once(FLAG).map_or(w.as_str(), |(_, after)| after))
    };
    let token = |w: &String| w.starts_with("eyJ") && kotlin::length(w) >= MIN && w.encode_utf16().all(token_char);
    SPACES.split(paste).iter().map(word).rfind(token).unwrap_or_else(|| paste.to_string())
}

fn token_char(unit: u16) -> bool {
    kotlin::is_letter_or_digit(unit) || u8::try_from(unit).is_ok_and(|b| b"-_=+/".contains(&b))
}
