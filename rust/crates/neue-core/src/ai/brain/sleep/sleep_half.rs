//! What a Deep sleep that is asked one at a time has been answered so far, kept as it comes until its reading is (LATER 57): cut off, it
//! was paid for. Rust's own: Kotlin asks all of it again. It lies in the deck's own folder beside its sleeps, never among them, and stays
//! on this device.

use crate::ai::chat::Usage;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::sync::sha256;

use super::sleep;

kotlinx_class! {
    /// One answer of a Deep sleep's, as it came.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Told {
        /// Its ask's key.
        "ask" => pub ask: String,
        /// The print of the message it answers: a brain that changed since asks something else.
        "of" => pub of: String,
        /// It.
        "said" => pub said: String,
        /// What it used.
        "used" => pub used: Usage = Usage::default(),
    }
}

kotlinx_class! {
    /// What one has been answered.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Half {
        /// The sleep's number.
        "n" => pub n: i32,
        /// The connection and the model asked.
        "on" => pub on: String,
        /// Its answers.
        "told" => pub told: Vec<Told> = Vec::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

impl Half {
    /// What `message`, asked as `ask`, was answered; none where it was not, or was another message then.
    #[must_use]
    pub fn of(&self, (ask, message): &(String, String)) -> Option<&Told> {
        let print = sha256::hex(message.as_bytes());
        self.told.iter().find(|told| told.ask == *ask && told.of == print)
    }
}

/// Where a deck's is, below Ai's folder.
#[must_use]
pub fn path(deck: &str) -> String {
    format!("{}/deep.json", sleep::dir(deck))
}

/// It, as it is kept; none where it does not read, and all of it is asked again.
#[must_use]
pub fn read(text: &str) -> Option<Half> {
    kotlinx::decode(text, &JSON).ok()
}

/// `half` as it is kept.
///
/// # Errors
///
/// A cost that is no number.
pub fn write(half: &Half) -> Result<String, Failure> {
    kotlinx::encode(half, &JSON)
}
