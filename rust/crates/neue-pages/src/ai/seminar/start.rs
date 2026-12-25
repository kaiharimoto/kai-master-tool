//! Before a seminar is recorded (`SeminarStartDialog`): what it keeps, where, and that the microphone is the seminar's while
//! it records. Start is the person's press.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::Node;
use neue_kit::press::Press;

use crate::ai::context::{form, labelled};
use crate::seminars::Seminars;
use crate::shell::{After, App, Dialog};

const TITLE: &str = "Record a seminar";
const LATER: &str = "ai:seminar:later";
const START: &str = "ai:seminar:start";

struct Start;

/// The dialog opened, where seminars are recorded at all: on a desk. Open already, it stays the one it is.
pub fn open(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    if !app.android && !app.dialogs().any(|dialog| dialog.title(app) == TITLE) {
        app.open_dialog(Start);
    }
}

impl Dialog for Start {
    fn title(&self, _: &App) -> String {
        TITLE.to_string()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let about = "Teach Ai this deck the way you would teach a friend: talk through your card choices in the builder, then \
                     play test hands on the Duel page. Everything you do and say is stamped on one clock.";
        Some(about.to_string())
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let words = |said: &str| kit.words(said, false, false);
        let kept = "What you do is written as text: the pages you open, every card added or taken out, the cards you open and \
                    select, your groups, and on the Duel page each deal, your opening hand, your moves and notes \u{2014} in the \
                    duel log's own words, so nothing hidden is named.";
        let voice = "Your voice is recorded on this computer and turned into text with the speech model here. The text travels \
                     with your decks; the sound stays on this computer, and you can delete it.";
        let mic = "While it records, the microphone is the seminar's: Ai's voice and the duel's push-to-talk wait until it stops.";
        let bar = "Pause, Mark and Stop are on the bar at the top of the window.";
        let deck = labelled(kit, "The deck", vec![words(&app.builder.name)]);
        Some(form(kit, vec![deck, words(kept), words(voice), words(mic), kit.words(bar, false, true)]))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let why = "Save the deck first: a seminar belongs to a saved deck";
        let why = app.builder.deck_id.is_none().then_some(why);
        let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
        vec![
            kit.action("Not now", ActionStyle::default()).pressing(Press::new(LATER)),
            kit.action("Start recording", style).pressing(Press::new(START).unless(why.is_some(), why)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            LATER => After::Closes,
            START => {
                let begun = app.with(|s: &mut Seminars, app| {
                    s.start(app);
                    s.recording()
                });
                if begun { After::Closes } else { After::Stays }
            }
            _ => After::Stays,
        }
    }
}
