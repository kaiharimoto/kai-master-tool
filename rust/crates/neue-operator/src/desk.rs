//! `OperatorDesk`: what the operator's server reads of the app. [`crate::center::Center`] is the app's; a test gives its own.

use neue_core::operator::desk_sight::{ShotBox, SightNode};
use neue_core::operator::operator_inbox::InboxMessage;
use neue_core::operator::operator_log::{OperatorCall, OperatorRefusal};
use neue_core::operator::paired_measures::MeasuredDeck;
use neue_core::stored::generated::OperatorPrefs;
use neue_profile::DataRoot;

use crate::inbox::Inbox;
use crate::sight::Shot;

/// What the server and its tools ask of the app. Every one is asked on a thread of the server's, never the window's.
pub trait Desk: Send + Sync + 'static {
    /// The data folder.
    fn data(&self) -> &DataRoot;
    /// The app's version.
    fn version(&self) -> &str;
    /// Now, in epoch milliseconds.
    fn now(&self) -> i64;
    /// How far this computer's clock is ahead of UTC then, in milliseconds.
    fn zone(&self, at: i64) -> i64;
    /// The token every knock is held against; none while there is none, and then nobody comes in.
    fn token(&self) -> Option<String>;
    /// Its switches.
    fn prefs(&self) -> OperatorPrefs;
    /// `live()`: `desk_status`'s own part.
    ///
    /// # Errors
    ///
    /// The window did not answer.
    fn live(&self) -> Result<String, String>;
    /// `liveCrews()`: the conversations whose crews run in the app now.
    fn live_crews(&self) -> Vec<String> {
        Vec::new()
    }
    /// `prefsJson()`: the settings, with no address that holds a login.
    ///
    /// # Errors
    ///
    /// The window did not answer.
    fn prefs_json(&self) -> Result<String, String>;
    /// `shot(crop)`.
    ///
    /// # Errors
    ///
    /// Why there is no picture.
    fn shot(&self, crop: Option<ShotBox>) -> Result<Shot, String>;
    /// `tree()`.
    ///
    /// # Errors
    ///
    /// Why it cannot be read.
    fn tree(&self) -> Result<SightNode, String> {
        Err("This desk has no window to read".to_string())
    }
    /// `secrets()`: every value kept with the app's keys, withheld from every answer.
    fn secrets(&self) -> Vec<String>;
    /// `called(call)`: a call made, written down.
    fn called(&self, call: OperatorCall);
    /// `refused(rows)`: knocks refused, a line an address a minute.
    fn refused(&self, rows: &[OperatorRefusal]);
    /// `inbox`: what the app has to say to Claude; none where there is none.
    fn inbox(&self) -> Option<&Inbox> {
        None
    }
    /// `delivered(messages)`: these were just given to a reader.
    fn delivered(&self, _messages: &[InboxMessage]) {}
    /// `measureDecks()`.
    fn measure_decks(&self) -> Vec<MeasuredDeck> {
        Vec::new()
    }
}
