//! Seminars' settings (`SeminarSettings`): the ones kept, the speech model and the language they are written out with, and whether
//! a sound stays once it is.

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::ActionStyle;

use super::rows::{Sheet, Switch, chord};
use crate::ai::hearing;
use crate::ai::seminar::list;
use crate::desk::Outcome;
use crate::shell::{App, Menu, Row};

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

/// `SEMINAR_LANGUAGES`: the languages one may be spoken in, by the model's code; blank lets it tell.
const LANGUAGES: [(&str, &str); 12] = [
    ("", "Auto"),
    ("en", "English"),
    ("ja", "Japanese"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("ko", "Korean"),
    ("zh", "Chinese"),
    ("nl", "Dutch"),
    ("pl", "Polish"),
];

/// Whether the model chosen hears other languages than English.
fn any(app: &App) -> bool {
    hearing::model(app) == VoiceModel::Base
}

/// The language in force, as it is called.
pub(super) fn language(app: &App) -> &str {
    let code = if any(app) { app.settings().ai.seminar.language.as_str() } else { "en" };
    LANGUAGES.iter().find(|(own, _)| *own == code).map_or(code, |(_, words)| words)
}

/// The languages to choose from.
pub(super) fn languages(app: &App, at: (f32, f32)) -> Menu {
    let now = language(app).to_string();
    let row = |(code, words): &(&'static str, &str)| {
        let code = *code;
        let does = move |app: &mut App| {
            // An English model hears English, whatever is chosen.
            if any(app) {
                app.update_settings(|s| s.ai.seminar.language = code.to_string());
            }
        };
        Row::new(format!("language-{code}"), *words, does).chosen(now == *words)
    };
    Menu::new("settings-language", at, LANGUAGES.iter().map(row).collect())
}

/// What pressing `name` does, if it is one of these.
pub(super) fn chose(app: &mut App, name: &str) -> Option<Outcome> {
    (name == LIST).then(|| {
        list::open(app);
        Outcome::done()
    })
}
