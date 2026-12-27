//! Voice's dialog on a desk (`VoiceDialog.kt`): what speaking to Ai, or to the table, needs, the speech model it is written out
//! with, and its download.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Node};
use neue_kit::press::Press;

use super::context::{form, labelled};
use super::hearing::{self, model};
use super::quick::SPEECH;
use crate::shell::{After, App, Dialog};

/// Not of `ai:`, whose presses are the panel's: Settings and the setup draw it too.
const CHOICE: &str = "voice:model:";
const LATER: &str = "ai:voice:later";
const DOWNLOAD: &str = "ai:voice:download";

/// `VoiceModelChoice`: which speech model writes out what is said on this computer.
pub(crate) fn choice(kit: &Kit, app: &App) -> Node {
    let now = model(app).id();
    let words = SPEECH.iter().enumerate().map(|(at, (id, words, _))| {
        kit.chosen_word(words, *id == now, *id == now).pressing(Press::new(format!("{CHOICE}{at}")))
    });
    let row = Node::row(0, Bias::CENTER, words.collect()).outside(vec![kit.flush_start()]);
    let about = SPEECH.iter().find(|(id, ..)| *id == now).map_or("", |(.., about)| about);
    labelled(kit, "Speech model", vec![row, kit.words(about, false, false)])
}

/// `name` pressed, where it is one of [`choice`]'s. Whether it was.
pub(crate) fn chose(app: &mut App, name: &str) -> bool {
    let at = name.strip_prefix(CHOICE).and_then(|at| at.parse::<usize>().ok());
    let Some((id, ..)) = at.and_then(|at| SPEECH.get(at)) else { return false };
    app.update_settings(|s| s.ai.voice_model = (*id).to_string());
    true
}

/// `Download 147 MB`, by the model chosen.
pub(crate) fn download(app: &App) -> String {
    format!("Download {} MB", model(app).megabytes())
}

/// The dialog.
pub(super) struct Voice {
    /// It was the table's push-to-talk that asked, in the table's words: Ai may be off.
    pub for_duel: bool,
    /// It was talk mode that asked, and it goes on at a yes.
    pub talks: bool,
}

impl Dialog for Voice {
    fn title(&self, _: &App) -> String {
        if self.for_duel { "Speak your moves" } else { "Voice on this computer" }.to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let size = model(app).megabytes();
        Some(if self.for_duel {
            format!(
                "Hold M and say a move \u{2014} \"summon Ash Blossom to monster zone three\" \u{2014} and let go: it is written \
                 out here, on this computer, and shown on the table before Enter makes it. Nothing you say leaves the computer. \
                 That needs a speech model, downloaded once ({size} MB)."
            )
        } else {
            format!(
                "Speak to {} and your words are written out here, on this computer \u{2014} nothing you say is sent anywhere until \
                 you send the words. That needs a speech model, downloaded once ({size} MB).",
                app.assistant()
            )
        })
    }

    fn width(&self) -> f32 {
        520.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let then = if self.for_duel {
            "Fast is quickest for short commands.".to_string()
        } else {
            format!("You can change it any time in {}'s quick settings.", app.assistant())
        };
        let from = format!("It comes from whisper.cpp's own repository and is checked before it is used. {then}");
        Some(form(kit, vec![choice(kit, app), kit.words(&from, false, true)]))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let style = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Not now", ActionStyle::default()).pressing(Press::new(LATER)),
            kit.action(&download(app), style).pressing(Press::new(DOWNLOAD)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            LATER => return After::Closes,
            DOWNLOAD => {
                hearing::agreed(app, self.for_duel, self.talks);
                return After::Closes;
            }
            _ => _ = chose(app, name),
        }
        After::Stays
    }
}
