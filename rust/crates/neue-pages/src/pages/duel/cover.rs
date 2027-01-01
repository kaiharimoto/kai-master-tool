//! Whether a table two people share at one screen is covered as it turns from one to the other. It is, until the person says
//! otherwise, and what they said is kept in a file of this device's own: Kotlin's app has no word for it, and the settings
//! travel to one.

use neue_core::kotlin;

use super::Duels;
use super::store::Kept;
use crate::shell::App;

/// Beside the duel's folder and not in it: no version's sync or backup looks in a folder it does not know, and an older one put back sends out
/// whatever lies in the duel's (B1677).
const FOLDER: &str = "duel-here";
const FILE: &str = "cover.json";
const ON: &str = "{\"cover\":true}\n";
const OFF: &str = "{\"cover\":false}\n";

impl Duels {
    /// Whether the table is covered as it turns: only the person's own no is a no.
    pub(super) fn covers(&self) -> bool {
        self.uncovered.is_none_or(|off| !off)
    }

    /// What was kept here, read as the page is made.
    pub(super) fn read_cover(&mut self) {
        let said = |text: &str| kotlin::trim(text).parse::<serde_json::Value>().ok()?["cover"].as_bool();
        if let Kept::Read(on) = self.store.beside(FOLDER).read(FILE, said) {
            self.uncovered = Some(!on);
        }
    }

    /// The person's word on it, kept. What cannot be is said, and is so until the app closes.
    pub(super) fn turn_cover(&mut self, app: &mut App) {
        let on = !self.covers();
        self.uncovered = Some(!on);
        if let Err(why) = self.store.beside(FOLDER).write(FILE, if on { ON } else { OFF }) {
            app.note(format!("That holds until the app is closed. It could not be kept: {why}"));
        }
    }
}
