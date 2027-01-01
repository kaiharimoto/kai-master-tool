//! Who the next round of an event is against, kept while the app is not there (B1665): a phone ends an app out of sight, and the round is
//! written down when it is over. A file of its own on this device alone, which no sync, backup or older app reads.

use super::prep_plan;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::stored::generated::{DeckWeb, PrepEvent};

/// Where it is kept.
pub const FOLDER: &str = "prep";
/// The file.
pub const PATH: &str = "prep/next-round.json";

kotlinx_class! {
    /// The next round of an event.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct NextRound {
        /// The event, by its id.
        "event" => pub event: String,
        /// Who it is against, as chosen or typed.
        "against" => pub against: String,
        /// The deck of the event's web it is, where it is one.
        "deck" => pub deck: Option<String> = None,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `text` read; none where it does not read, which is never written over.
#[must_use]
pub fn read(text: &str) -> Option<NextRound> {
    kotlinx::decode(text, &JSON).ok()
}

/// The text to keep.
///
/// # Errors
///
/// Where it cannot be written.
pub fn write(round: &NextRound) -> Result<String, Failure> {
    kotlinx::encode(round, &JSON)
}

impl NextRound {
    /// Whether it is still to be played: its `event` is there and not over, and its `web`, where it can be told, has the deck. An event has
    /// one date and may go on for a second day, and a round past midnight, so it is over a day after that.
    #[must_use]
    pub fn stands(&self, event: Option<&PrepEvent>, today: &str, web: Option<&DeckWeb>) -> bool {
        let Some(event) = event.filter(|event| event.id == self.event) else { return false };
        let over = prep_plan::days_between(Some(today), Some(&event.date)).is_some_and(|days| days < -1);
        let gone = |deck: &String| web.is_some_and(|web| web.entries.iter().all(|entry| entry.deck_id != *deck));
        !over && !self.deck.as_ref().is_some_and(gone)
    }
}
