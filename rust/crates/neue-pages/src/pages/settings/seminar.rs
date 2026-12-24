//! Seminars' settings (`SeminarSettings`): the ones kept, and whether a sound stays once it is written out. The speech model
//! and the language it hears come with Ai's voice.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::ActionStyle;

use super::rows::{Sheet, Switch, chord};
use crate::ai::seminar::list;
use crate::desk::Outcome;
use crate::shell::App;

const LIST: &str = "settings:seminars";

/// Whether the sound stays on this computer once it is written out.
pub(super) const SOUND: Switch = Switch {
    name: "settings:seminars:sound:",
    read: |app| app.settings().ai.seminar.keep_audio,
    write: |app, on| app.update_settings(|s| s.ai.seminar.keep_audio = on),
};

impl Sheet<'_> {
    /// The setting the index calls `label`, if it is one of these. Whether it is.
    pub(super) fn seminar(&mut self, label: &str) -> bool {
        match label {
            "Seminars" => {
                let or = |chord: String, words: &str| if chord.is_empty() { words.to_string() } else { chord };
                let help = format!(
                    "Talk through a deck and play it while the app records what you do and say, for {} to learn from. {} records \
                     or stops; {} marks a moment that matters. The text travels with your decks; the sound stays on this computer.",
                    self.app.settings().ai.name,
                    or(chord(DeskAction::SeminarRecord), "the palette"),
                    or(chord(DeskAction::SeminarMark), "Mark on its bar"),
                );
                let goes = ActionStyle { goes: true, ..ActionStyle::default() };
                let list = self.action(LIST, "Your seminars", goes, None);
                self.row("Seminars", &help, None, list);
            }
            "Keep a seminar's sound" => {
                let help = "On, the sound stays on this computer after it is written out, so it can be written out again. Off, it is \
                            deleted once written out. Either way it never leaves this computer.";
                let toggle = self.toggle(&SOUND);
                self.row("Keep a seminar's sound", help, Some(&SOUND), toggle);
            }
            _ => return false,
        }
        true
    }
}

/// What pressing `name` does, if it is one of these.
pub(super) fn chose(app: &mut App, name: &str) -> Option<Outcome> {
    (name == LIST).then(|| {
        list::open(app);
        Outcome::done()
    })
}
