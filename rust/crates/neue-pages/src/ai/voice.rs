//! Voice's dialog on a desk (`VoiceDialog.kt`): what speaking to Ai needs, the speech model it is written out with, and its
//! download. Listening itself is another part's (`neue-sound`, R7.12): until it is here the dialog says so, and nothing is
//! downloaded for it.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Node};
use neue_kit::press::Press;

use super::context::{form, labelled};
use super::quick::SPEECH;
use crate::shell::{After, App, Dialog};

const CHOICE: &str = "ai:voice:model:";
const LATER: &str = "ai:voice:later";
const DOWNLOAD: &str = "ai:voice:download";

/// The dialog.
pub(super) struct Voice;

/// The model chosen: its place, and how many megabytes it is, as its own words end.
fn chosen(app: &App) -> (usize, &'static str, &'static str) {
    let now = &app.settings().ai.voice_model;
    let at = SPEECH.iter().position(|(id, ..)| id == now).unwrap_or(1);
    let about = SPEECH[at].2;
    let size = about.trim_end_matches(" MB.").rsplit(' ').next().unwrap_or_default();
    (at, about, size)
}

impl Dialog for Voice {
    fn title(&self, _: &App) -> String {
        "Voice on this computer".to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "Speak to {} and your words are written out here, on this computer \u{2014} nothing you say is sent anywhere until \
             you send the words. That needs a speech model, downloaded once ({} MB).",
            app.settings().ai.name,
            chosen(app).2
        ))
    }

    fn width(&self) -> f32 {
        520.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let (now, about, _) = chosen(app);
        let words = SPEECH.iter().enumerate().map(|(at, (_, words, _))| {
            kit.chosen_word(words, at == now, at == now).pressing(Press::new(format!("{CHOICE}{at}")))
        });
        let row = Node::row(0, Bias::CENTER, words.collect()).outside(vec![kit.flush_start()]);
        let from = format!(
            "It comes from whisper.cpp's own repository and is checked before it is used. You can change it any time in {}'s \
             quick settings.",
            app.settings().ai.name
        );
        let parts = vec![
            labelled(kit, "Speech model", vec![row, kit.words(about, false, false)]),
            kit.words(&from, false, true),
            kit.words("Speaking is not in this version yet. The app you have now has it.", false, false),
        ];
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let style = ActionStyle { primary: true, disabled: true, ..ActionStyle::default() };
        let words = format!("Download {} MB", chosen(app).2);
        vec![
            kit.action("Not now", ActionStyle::default()).pressing(Press::new(LATER)),
            kit.action(&words, style).pressing(Press::new(DOWNLOAD).unless(true, Some("Not in this version yet"))),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == LATER {
            return After::Closes;
        }
        let at = name.strip_prefix(CHOICE).and_then(|at| at.parse::<usize>().ok());
        if let Some((id, ..)) = at.and_then(|at| SPEECH.get(at)) {
            app.update_settings(|s| s.ai.voice_model = (*id).to_string());
        }
        After::Stays
    }
}
