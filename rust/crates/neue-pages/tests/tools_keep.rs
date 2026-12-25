//! What Ai's tools that write leave as it was: each stands for a planted mistake that the tools' own scenes did not see, and by
//! which something of the person's would have gone.

use neue_pages_common as common;

use std::time::Duration;

use common::window::Window;
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::proposals::proposals::{self, Proposal};
use neue_core::json::{Element, parse};
use neue_core::model::card::CardId;
use neue_pages::shell::PageId;
use neue_pages::tools::{Caller, Host, apply_proposal};
use neue_profile::DataRoot;

const DECK: &str = "lanterns";

/// The window with a deck of the person's on its builder.
fn window() -> Window {
    let mut w = Window::desk(PageId::Builder);
    w.keep(DECK, "Lanterns", &[0, 0, 1, 2], None);
    assert!(neue_pages::library::load(&mut w.hands.app, DECK), "open");
    w.settled();
    w
}

fn root(w: &Window) -> DataRoot {
    w.hands.app.folder.clone().expect("a folder")
}

fn asked(w: &mut Window, name: &str, input: &str) -> ToolResult {
    let Element::Object(input) = parse(input).expect("JSON") else { panic!("not an object") };
    let call = ToolUse { id: "t1".into(), name: name.into(), input, extra: None, extra_from: String::new() };
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let waiting = calls.ask(call, Caller::default);
    for _ in 0..5_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{name} never came back")
}

/// A folder stands where Ai's file `path` is, so that it is there and does not read; and what it held, put back by the second.
fn held(root: &DataRoot, path: &str, kept: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let path = format!("ai/{path}");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
    root.write(&path, kept.as_bytes()).expect("kept");
    let (file, aside) = (root.file_path(&path).expect("it"), root.file_path("ai/aside").expect("beside"));
    std::fs::rename(&file, &aside).expect("aside");
    std::fs::create_dir(&file).expect("held");
    (file, aside)
}

fn let_go((file, aside): &(std::path::PathBuf, std::path::PathBuf)) -> String {
    std::fs::remove_dir(file).expect("nothing was put in it");
    std::fs::rename(aside, file).expect("back");
    std::fs::read_to_string(file).expect("there")
}

/// A guide book, the person's suggestions and their marks that do not read just now are said to be so, and none is taken for one
/// that is not there: Ai would write a book of its own over the person's.
#[test]
fn a_guide_that_does_not_read_just_now_is_not_begun_again() {
    let mut w = window();
    let root = root(&w);
    let chapter = r#"{"action":"plan","title":"Lanterns","chapters":[{"id":"open","title":"Opening"}]}"#;
    for (path, asks, says) in [
        ("guides/lanterns.book.json", chapter, "This deck's guide book could not be read from the disk just now"),
        ("guides/lanterns.suggestions.json", r#"{"action":"suggestions"}"#, "Editor Suggestions could not be read"),
        ("guides/lanterns.notes.json", r#"{"action":"review_queue"}"#, "Could not read the review queue."),
    ] {
        let kept = r#"{"kept":"the person's"}"#;
        let it = held(&root, path, kept);
        let said = asked(&mut w, "reader_guide", asks);
        assert!(said.is_error && said.content.contains(says), "{path}: {}", said.content);
        assert_eq!(let_go(&it), kept);
        // It is no book: the next is asked for of a deck that has none yet.
        root.remove_file(&format!("ai/{path}")).expect("gone");
    }
}

/// One more of `card`, as its card in the conversation has it.
fn one_more(card: &str) -> Proposal {
    let text = format!(
        r#"{{"id":"p1","deckId":"{DECK}","title":"One more","ops":[{{"op":"add","card":{card:?},"count":1}}]}}"#
    );
    proposals::read(&format!("{}{text}", proposals::MARK)).expect("a proposal")
}

/// Where the deck's book of proposals does not read just now, Apply changes nothing: one that nothing remembers would be offered
/// again and made twice, and the others in the book are not written over.
#[test]
fn apply_changes_nothing_where_the_book_of_proposals_does_not_read() {
    let mut w = window();
    let root = root(&w);
    let kept = r#"{"entries":[{"id":"older"}]}"#;
    let it = held(&root, "proposals/lanterns.json", kept);
    let before = w.hands.app.builder.deck.clone();
    let card = w.hands.app.builder.cards.cards()[5].name.clone();
    let said = apply_proposal(&mut w.hands.app, &one_more(&card));
    assert!(said.contains("could not be read just now, so nothing was written"), "{said}");
    assert_eq!(w.hands.app.builder.deck, before);
    assert_eq!(let_go(&it), kept);
}

/// A change proposed of one section is made in that one, though another holds the card too.
#[test]
fn a_change_proposed_of_the_side_deck_leaves_the_main_deck() {
    let mut w = window();
    let card = w.hands.app.builder.cards.cards()[0].clone();
    let mut deck = w.hands.app.builder.deck.clone();
    deck.side = vec![card.id];
    w.hands.app.builder.set_cards(deck.clone(), "Sided");
    let asks = format!(
        r#"{{"title":"One fewer","why":"It is seldom sided (judgment)","ops":[{{"op":"remove","card":{:?},"count":1,"section":"side"}}]}}"#,
        card.name
    );
    let said = asked(&mut w, "deck_propose", &asks);
    assert!(!said.is_error, "{}", said.content);
    assert_eq!(w.hands.app.builder.deck, deck, "nothing until they press Apply");
    let card = proposals::read(&said.content).expect("the card they see");
    w.hands.app.builder.dirty = false;
    let said = apply_proposal(&mut w.hands.app, &card);
    assert!(said.starts_with("Applied: "), "{said}");
    let now = &w.hands.app.builder.deck;
    assert_eq!((now.main.as_slice(), now.side.as_slice()), (deck.main.as_slice(), &[] as &[CardId]));
}

/// The groups named anew are the person's groups gone, which they asked for; the order they gave the deck by hand is not.
#[test]
fn groups_made_anew_keep_the_order_the_person_gave_the_cards() {
    let mut w = window();
    let cards: Vec<_> = w.hands.app.builder.cards.cards()[..3].to_vec();
    let order = vec![cards[2].id, cards[0].id, cards[1].id];
    w.hands.app.builder.groups.groups.fitted.clone_from(&order);
    let asks = format!(r#"{{"replace":true,"groups":[{{"name":"Starters","cards":[{:?}]}}]}}"#, cards[0].name);
    let said = asked(&mut w, "set_groups", &asks);
    assert!(!said.is_error, "{}", said.content);
    let groups = &w.hands.app.builder.groups.groups;
    assert_eq!(groups.groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Starters"]);
    assert_eq!(groups.fitted, order);
}
