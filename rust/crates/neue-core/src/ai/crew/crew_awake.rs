//! *Keep this computer awake* of the swarms' start dialog (`docs/IMPROVEMENTS.md` 123), kept in a file of its own: it is about this computer,
//! so it is in no profile, no setting and no sync.

use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

/// Its file, under Ai's folder.
pub const PATH: &str = "run/awake.json";

kotlinx_class! {
    /// What the person chose on this computer.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct KeptAwake {
        /// While a swarm of theirs works.
        "swarms" => pub swarms: bool = false,
    }
}

/// `text` read: off where nothing was chosen, or it does not read.
#[must_use]
pub fn read(text: Option<&str>) -> KeptAwake {
    let json = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
    text.and_then(|text| kotlinx::decode(text, &json).ok()).unwrap_or_default()
}

/// The text to keep.
#[must_use]
pub fn write(kept: KeptAwake) -> String {
    kotlinx::encode(&kept, &Config { encode_defaults: true, ..Config::DEFAULT }).unwrap_or_default()
}
