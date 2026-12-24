//! No key of the desk's but Ai's voice is said to be for later: each is answered by the window or one of its pages, or does
//! nothing away from its own. Asked from the builder, which holds no other page's keys, and from the two pages that hold most.

mod common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::desk::Input;
use neue_pages::shell::PageId;

#[test]
fn every_key_of_the_desk_is_answered() {
    let mut unanswered = Vec::new();
    for page in [PageId::Builder, PageId::Duel, PageId::Present] {
        for action in DeskAction::ENTRIES.iter().copied() {
            let mut w = Window::desk(page);
            w.hands.app.run(action);
            w.hands.dispatch(Input::Tick);
            let said = w.hands.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
            let voice = matches!(action, DeskAction::AiVoice | DeskAction::AiTalk);
            if said.contains("not in this version") != voice {
                unanswered.push(format!("{page:?} {}: {said}", action.name()));
            }
        }
    }
    assert!(unanswered.is_empty(), "{unanswered:#?}");
}
