//! The *Undo* beside the line that says what Ai changed in a deck: that change alone, and nothing that was done since.

use neue_pages_common as common;

use std::time::Duration;

use common::ai::{DESK, ai, open, show};
use common::window::Window;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, ToolResult, ToolUse};
use neue_core::json::{Element, parse};
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckSection};
use neue_pages::tools::{Caller, Host};

/// Ai's own `edit_deck` with `ops`, and its line in the conversation on show.
fn changes(w: &mut Window, ops: &str) -> ToolResult {
    let mut talk = ai(w).session().cloned().unwrap_or_else(|| AiSession::new("talk"));
    let calls = w.hands.app.with(|host: &mut Host, _| {
        host.talk.session = Some(talk.clone());
        host.calls()
    });
    let Ok(Element::Object(input)) = parse(&format!(r#"{{"ops":[{ops}]}}"#)) else { panic!("{ops}") };
    let call = ToolUse { id: "call".into(), name: "edit_deck".into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    let result = loop {
        w.settled();
        if let Some(result) = waiting.now() {
            break result;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    talk.turns.push(ChatTurn::new(Role::User, vec![Part::ToolResult(result.clone())], 0));
    talk.turns.push(ChatTurn::assistant("So it is.", 0));
    show(w, talk);
    result
}

fn deck(w: &Window) -> Deck {
    w.hands.app.builder.deck.clone()
}

fn undoes(w: &Window) -> Vec<String> {
    common::ai::called(w, "ai:undo:")
}

fn count(w: &Window, id: CardId) -> usize {
    deck(w).main.iter().filter(|card| **card == id).count()
}

/// The card called `name`.
fn card(w: &Window, name: &str) -> CardId {
    w.hands.app.builder.cards.by_name(name).expect("one of the scene's").id
}

/// One Lantern out and one Hinge in.
const SWAP: &str = r#"{"op":"set","card":"Made-up Lantern","count":2},{"op":"add","card":"Made-up Hinge"}"#;

#[test]
fn what_ai_changed_is_taken_back_beside_the_line_that_says_it() {
    let (mut w, _made) = open(DESK);
    let was = deck(&w);
    let said = changes(&mut w, SWAP);
    assert!(!said.is_error && w.mentions(&said.summary), "{:?}", w.said());
    let made = deck(&w);
    assert_ne!(made, was);
    let [undo] = &undoes(&w)[..] else { panic!("{:?}", undoes(&w)) };
    w.click(undo);
    assert_eq!(deck(&w), was, "every card where it was");
    assert!(w.says("Taken back"), "{:?}", w.said());
    assert_eq!(w.why_not(undo).as_deref(), Some("It is taken back already"));
    // The bar's own Undo brings the change in again, and then it can be taken back again.
    w.hands.app.builder.undo();
    w.settled();
    assert_eq!((deck(&w), w.why_not(undo)), (made, None));
    // Taken back by the bar, there is nothing left to take back here.
    w.hands.app.builder.undo();
    w.settled();
    assert_eq!((deck(&w), w.why_not(undo).as_deref()), (was, Some("It is taken back already")));
}

#[test]
fn what_the_person_did_since_stays() {
    let (mut w, _made) = open(DESK);
    let was = deck(&w);
    changes(&mut w, SWAP);
    let (lantern, hinge, zither) = (card(&w, "Made-up Lantern"), card(&w, "Made-up Hinge"), card(&w, "Made-up Zither"));
    let mine = w.hands.app.builder.cards.by_id(zither).expect("a card").clone();
    assert!(w.hands.app.builder.add_card(&mine, DeckSection::Main), "the person's own");
    w.settled();
    w.click(&undoes(&w)[0]);
    assert_eq!([lantern, hinge, zither].map(|id| count(&w, id)), [3, 0, 1]);
    let without: Vec<CardId> = deck(&w).main.into_iter().filter(|id| *id != zither).collect();
    assert_eq!(without, was.main, "and the others stand as they did");
}

#[test]
fn where_it_can_no_longer_be_taken_back_it_says_why() {
    let (mut w, _made) = open(DESK);
    changes(&mut w, SWAP);
    let undo = undoes(&w).remove(0);
    let hinge = card(&w, "Made-up Hinge");
    let gone = w.hands.app.builder.cards.by_id(hinge).expect("a card").clone();
    w.hands.app.builder.remove_all_copies(&gone, DeckSection::Main);
    w.settled();
    assert_eq!(w.why_not(&undo).as_deref(), Some("Made-up Hinge is not in the Main Deck any more"));
    w.hands.app.builder.undo();
    // The Lantern that went is there again, by the person's hand: a fourth would be too many.
    let lantern = card(&w, "Made-up Lantern");
    let back = w.hands.app.builder.cards.by_id(lantern).expect("a card").clone();
    assert!(w.hands.app.builder.add_card(&back, DeckSection::Main));
    w.settled();
    assert_eq!(w.why_not(&undo).as_deref(), Some("You have put in Made-up Lantern yourself since"));
    // Another deck begun in its place.
    w.hands.app.builder.new_deck();
    w.settled();
    assert_eq!(w.why_not(&undo).as_deref(), Some("Another deck was put in its place since"));
    w.hands.app.builder.history = neue_pages::edits::History::default();
    w.settled();
    assert_eq!(w.why_not(&undo).as_deref(), Some("This is no longer in the deck's History"));
}

/// Each line's own, where two say the same; and nothing to take back of what left the deck as it was.
#[test]
fn two_changes_alike_are_told_apart() {
    let (mut w, _made) = open(DESK);
    let one = r#"{"op":"add","card":"Made-up Hinge"}"#;
    let hinge = card(&w, "Made-up Hinge");
    changes(&mut w, one);
    changes(&mut w, one);
    changes(&mut w, r#"{"op":"set","card":"Made-up Hinge","count":2}"#);
    let both = undoes(&w);
    assert_eq!((both.len(), count(&w, hinge)), (3, 2), "{:?}", w.said());
    assert_eq!(w.why_not(&both[2]).as_deref(), Some("This is no longer in the deck's History"));
    w.click(&both[0]);
    assert_eq!(count(&w, hinge), 1);
    assert_eq!(both.iter().map(|undo| w.why_not(undo).is_some()).collect::<Vec<_>>(), [true, false, true]);
    w.click(&both[1]);
    assert_eq!(count(&w, hinge), 0);
}
