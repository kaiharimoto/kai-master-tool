//! The person opens another deck while Ai answers (B1649): what Ai then writes without naming a deck goes to neither, once, and it is told which
//! is which. What it opens itself it knows.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::chat::AiSession;
use neue_core::duel::effects::fx_ref;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::AiState;
use neue_pages::library;
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;
use neue_store::decks;

use crate::crews::tests::{Room, Says};

const KNIGHT: i32 = 900_000_004;
const LAMP: i32 = 900_000_002;
/// Two more of a card that both decks have room for.
const TWO_MORE: &str = r#"{"ops":[{"op":"add","card":"Example Knight","count":2}]}"#;
const NOTE: &str = r#"{"action":"add","scope":"deck","text":"The lantern comes first."}"#;
const REFUSED: &str = "the person opened something else while you were answering";

/// A room with two decks kept, the first of them open, and a model that makes `calls` one after the other; the first waits until the gate is
/// opened.
fn room(calls: &[(&'static str, String)]) -> (Room, [String; 2], Arc<AtomicBool>) {
    let rounds = calls.iter().map(|(name, input)| Says::Calls(name, Box::leak(input.clone().into_boxed_str())));
    room_of(rounds.collect())
}

/// The same, whose model says `rounds`.
fn room_of(rounds: Vec<Says>) -> (Room, [String; 2], Arc<AtomicBool>) {
    let open = Arc::new(AtomicBool::new(false));
    let gate = open.clone();
    let (mut room, _) = Room::new(move |body| {
        let until = Instant::now() + Duration::from_mins(1);
        while !gate.load(Ordering::SeqCst) && Instant::now() < until {
            thread::sleep(Duration::from_millis(2));
        }
        let mut left = body.matches("\"role\":\"tool\"").count();
        for round in &rounds {
            match round {
                _ if left > 0 => left -= if matches!(round, Says::Both(_)) { 2 } else { 1 },
                Says::Calls(name, input) => return Says::Calls(name, input),
                Says::Both(both) => return Says::Both(*both),
                _ => break,
            }
        }
        Says::Words("That is done.")
    });
    let app = &mut room.host.app;
    app.builder.renew_pool(CardIndex::build(fx_ref::cards()));
    let ids = ["Kites", "Lamps"].map(|name| {
        let main = [[KNIGHT; 1].as_slice(), &[LAMP; 3]].concat().into_iter().map(CardId).collect();
        app.builder.adopt(Deck { main, ..Deck::default() }, name, None);
        library::save_builder(app).expect("kept");
        app.builder.deck_id.clone().expect("an id")
    });
    let [kites, lamps] = ids;
    assert_eq!(app.builder.named(), "Lamps");
    (room, [lamps, kites], open)
}

/// The person asks, and opens the deck `id` before anything is answered.
fn asks_and_opens(room: &mut Room, id: &str, gate: &AtomicBool) -> AiSession {
    room.says("Put two more in");
    room.until("it is asked", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    assert!(library::load(&mut room.host.app, id));
    room.ticks(3);
    gate.store(true, Ordering::SeqCst);
    room.answered()
}

/// Its cards now: the builder's where it is open, else as it is kept.
fn size(room: &Room, id: &str) -> usize {
    let app = &room.host.app;
    if app.builder.deck_id.as_deref() == Some(id) {
        return app.builder.deck.main.len();
    }
    let kept = decks::by_id(app.library.as_ref().expect("a library"), id).expect("read").expect("it");
    kept.entry.deck.main.len()
}

fn notes(room: &Room, id: &str) -> String {
    let text = room.root.read(&format!("ai/decks/{id}.md")).unwrap_or_default();
    String::from_utf8(text).expect("text")
}

fn answers(talk: &AiSession) -> Vec<(bool, String)> {
    talk.turns.iter().flat_map(|t| t.tool_results()).map(|r| (r.is_error, r.content.clone())).collect()
}

#[test]
fn cards_meant_for_one_deck_do_not_go_into_another() {
    let (mut room, [lamps, kites], gate) = room(&[("edit_deck", TWO_MORE.into())]);
    let talk = asks_and_opens(&mut room, &kites, &gate);
    let [(true, why)] = &answers(&talk)[..] else { panic!("{:?}", answers(&talk)) };
    assert!(why.contains(REFUSED), "{why}");
    assert!(why.contains(&format!("\u{201c}Lamps\u{201d} (id {lamps})")) && why.contains(&kites), "{why}");
    assert_eq!([size(&room, &lamps), size(&room, &kites)], [4, 4]);
    // The next message tells it which deck is open, and its answer says which it changed.
    room.says("Into this one then");
    let talk = room.answered();
    assert_eq!(talk.turns.last().expect("one").text(), "That is done.");
}

#[test]
fn asked_for_again_it_goes_to_the_deck_it_was_told_of() {
    let twice = [("edit_deck", TWO_MORE.to_string()), ("edit_deck", TWO_MORE.to_string())];
    let (mut room, [lamps, kites], gate) = room(&twice);
    let talk = asks_and_opens(&mut room, &kites, &gate);
    let [(true, _), (false, done)] = &answers(&talk)[..] else { panic!("{:?}", answers(&talk)) };
    assert!(done.starts_with("Done in \u{201c}Kites\u{201d}: +2 Example Knight"), "{done}");
    assert_eq!([size(&room, &lamps), size(&room, &kites)], [4, 6]);
}

#[test]
fn a_note_meant_for_one_deck_is_not_written_for_another() {
    let (mut room, [lamps, kites], gate) = room(&[("memory", NOTE.into())]);
    let talk = asks_and_opens(&mut room, &kites, &gate);
    let [(true, why)] = &answers(&talk)[..] else { panic!("{:?}", answers(&talk)) };
    assert!(why.contains(REFUSED) && why.contains("Lamps") && why.contains("Kites"), "{why}");
    assert!([&lamps, &kites].iter().all(|id| !notes(&room, id).contains("The lantern")));
}

/// Saved, renamed, exported or undone, it is the other deck too.
#[test]
fn nothing_else_is_done_to_a_deck_it_was_not_told_of() {
    for (name, input) in [
        ("save_deck", "{}"),
        ("rename_deck", r#"{"name":"Paper"}"#),
        ("export_deck", r#"{"format":"YDK"}"#),
        ("undo", "{}"),
        ("run_action", r#"{"action":"SAVE"}"#),
        (
            "playbook_write",
            r#"{"op":"add","entry":{"kind":"principle","title":"Lamps first","body":"The lamps come before anything else here."}}"#,
        ),
        ("hold_question", r#"{"claim":"The lamp comes first","why":"It is dark.","changes":"The order."}"#),
    ] {
        let (mut room, [_, kites], gate) = room(&[(name, input.into())]);
        let talk = asks_and_opens(&mut room, &kites, &gate);
        let answers = answers(&talk);
        assert!(answers.len() == 1 && answers[0].0 && answers[0].1.contains(REFUSED), "{name}: {answers:?}");
        assert_eq!(room.host.app.builder.named(), "Kites", "{name}");
    }
}

/// The same of a web, chosen on Format while it answers.
#[test]
fn a_note_meant_for_one_web_is_not_written_for_another() {
    let (mut room, _, gate) = room(&[("set_web_notes", r#"{"notes":"The bells are fast."}"#.into())]);
    let app = &mut room.host.app;
    let [hall, tent] = ["Hall", "Tent"].map(|name| app.with(|webs: &mut Webs, app| webs.create(app, name)));
    app.with(|webs: &mut Webs, _| webs.select(&hall));
    app.go(PageId::Format, None);
    room.says("Put it in its notes");
    room.until("it is asked", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    room.host.app.with(|webs: &mut Webs, _| webs.select(&tent));
    gate.store(true, Ordering::SeqCst);
    let talk = room.answered();
    let [(true, why)] = &answers(&talk)[..] else { panic!("{:?}", answers(&talk)) };
    assert!(why.contains(REFUSED) && why.contains("Hall") && why.contains("Tent"), "{why}");
}

/// It names its deck, opens one itself, or is told by asking: none of that is refused.
#[test]
fn what_it_names_opens_or_asks_after_is_not_refused() {
    let (mut first, [lamps, kites], gate) = room(&[("get_deck", "{}".into()), ("edit_deck", TWO_MORE.into())]);
    let talk = asks_and_opens(&mut first, &kites, &gate);
    assert!(answers(&talk).iter().all(|(wrong, _)| !wrong), "{:?}", answers(&talk));
    assert_eq!([size(&first, &lamps), size(&first, &kites)], [4, 6]);

    // Its own new deck, and the one it opens after that.
    let made = r#"{"name":"Bells","main":["3 Example Knight"]}"#.to_string();
    let (mut second, [lamps, _], gate) = room(&[("new_deck", made), ("edit_deck", TWO_MORE.replace("Knight", "Lamp"))]);
    gate.store(true, Ordering::SeqCst);
    second.says("Make me one of bells");
    let talk = second.answered();
    let all = answers(&talk);
    assert!(all.len() == 2 && !all[1].1.contains(REFUSED), "{all:?}");
    assert!(all[1].1.contains("\u{201c}Bells\u{201d}"), "{all:?}");
    assert_eq!(size(&second, &lamps), 4);
}

/// The deck it was told of was saved for the first time meanwhile, or another was opened and it came back: it is the same.
#[test]
fn the_same_deck_saved_or_come_back_to_is_no_other() {
    for saved in [true, false] {
        let (mut room, [lamps, kites], gate) = room(&[("edit_deck", TWO_MORE.into()), ("memory", NOTE.into())]);
        if saved {
            let app = &mut room.host.app;
            let deck = app.builder.deck.clone();
            app.builder.adopt(deck, "Bells", None);
        }
        room.says("Put two more in");
        room.until("it is asked", |room| room.host.app.held::<AiState>()?.running().then_some(()));
        if saved {
            library::save_builder(&mut room.host.app).expect("kept");
        } else {
            assert!(library::load(&mut room.host.app, &kites) && library::load(&mut room.host.app, &lamps));
        }
        gate.store(true, Ordering::SeqCst);
        let talk = room.answered();
        assert!(answers(&talk).iter().all(|(wrong, _)| !wrong), "{saved}: {:?}", answers(&talk));
        assert_eq!(room.host.app.builder.deck.main.len(), 6, "{saved}");
    }
}

/// Two calls of one answer: both were written before Ai read that the first is refused, or what is open.
#[test]
fn what_was_written_beside_a_refusal_is_refused_too() {
    let (edit, note) = (("edit_deck", TWO_MORE), ("memory", NOTE));
    for (both, refused) in [([edit, note], 2), ([note, edit], 2), ([edit, edit], 2), ([("get_deck", "{}"), edit], 1)] {
        let (mut room, [lamps, kites], gate) = room_of(vec![Says::Both(both), Says::Calls(edit.0, edit.1)]);
        let talk = asks_and_opens(&mut room, &kites, &gate);
        let all = answers(&talk);
        let no = all.iter().filter(|(wrong, why)| *wrong && why.contains(REFUSED)).count();
        assert!(all.len() == 3 && no == refused, "{both:?}: {all:?}");
        assert!(all[1].1.contains("Lamps") && all[1].1.contains("Kites"), "{both:?}: {all:?}");
        assert!([&lamps, &kites].iter().all(|id| !notes(&room, id).contains("The lantern")), "{both:?}");
        // Asked for once it has read that, it is done, once.
        assert!(!all[2].0, "{both:?}: {all:?}");
        assert_eq!([size(&room, &lamps), size(&room, &kites)], [4, 6], "{both:?}");
    }
}

/// What Ai opened itself by one of the app's actions it knows.
#[test]
fn what_it_opens_by_an_action_is_its_own() {
    for action in ["NEW_DECK", "WEB_NEXT"] {
        let turns = Box::leak(format!(r#"{{"action":"{action}"}}"#).into_boxed_str());
        let (mut room, ids, gate) = room(&[("run_action", turns.to_string()), ("edit_deck", TWO_MORE.into())]);
        let app = &mut room.host.app;
        let hall = app.with(|webs: &mut Webs, app| webs.create(app, "Hall"));
        let put =
            ids.map(|id| app.with(|webs: &mut Webs, app| webs.add_from_library(app, &hall, &id)).expect("put in"));
        assert!(library::load(app, &put[0]));
        app.go(PageId::Builder, None);
        room.ticks(3);
        gate.store(true, Ordering::SeqCst);
        room.says("Open that and put two in");
        let talk = room.answered();
        assert!(answers(&talk).iter().all(|(wrong, _)| !wrong), "{action}: {:?}", answers(&talk));
    }
}

/// A card taken out by one of the app's actions is Ai's step, and no step of the person's: it may take it back, and is not told that it is theirs.
#[test]
fn a_step_it_takes_by_an_action_is_its_own() {
    use neue_core::model::deck::DeckSection;
    use neue_pages::builder::Selection;
    let (mut room, [lamps, _], gate) =
        room(&[("run_action", r#"{"action":"REMOVE_SELECTED"}"#.into()), ("undo", "{}".into())]);
    let app = &mut room.host.app;
    app.go(PageId::Builder, None);
    app.builder.selection = Some(Selection::InDeck(CardId(KNIGHT), DeckSection::Main, 0));
    room.ticks(3);
    gate.store(true, Ordering::SeqCst);
    room.says("Take that out, or better not");
    let talk = room.answered();
    let all = answers(&talk);
    assert!(all[0].1.contains("ran") || !all[0].0, "{all:?}");
    assert!(!all[1].0 && all[1].1.starts_with("Undid 1 step"), "{all:?}");
    assert_eq!(size(&room, &lamps), 4);
}
