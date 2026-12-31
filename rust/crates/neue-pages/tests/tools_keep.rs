//! What Ai's tools that write leave as it was: each stands for a planted mistake that the tools' own scenes did not see, and by
//! which something of the person's would have gone.

use neue_pages_common as common;

use std::sync::Arc;
use std::time::Duration;

use common::window::Window;
use neue_core::ai::chat::{AiSession, ToolResult, ToolUse};
use neue_core::ai::proposals::proposals::{self, Proposal};
use neue_core::json::{Element, parse};
use neue_core::model::card::CardId;
use neue_pages::backups;
use neue_pages::field;
use neue_pages::library;
use neue_pages::shell::PageId;
use neue_pages::tools::{Caller, Host, apply_proposal};
use neue_pages::webs::Webs;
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
    for _ in 0..60_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{name} never came back")
}

/// Ai's save of the open deck, and another put in its place, lay over the deck a backup was just putting back (B1370).
#[test]
fn ai_saves_no_deck_over_one_a_backup_is_putting_back() {
    let mut w = window();
    let turn = backups::turn(&mut w.hands.app);
    let held = turn.lock().expect("held");
    // No backup, and it says so once it is its turn.
    backups::restore(&mut w.hands.app, "one.nmtbackup".into(), b"none".to_vec());
    w.hands.app.builder.deck.main.pop().expect("a card");
    w.hands.app.builder.dirty = true;
    for (tool, input, then) in [
        ("save_deck", "{}", "Nothing was saved: try save_deck again then."),
        (
            "import_deck",
            r##"{"text":"#main\n900000001\n900000001\n#extra\n!side"}"##,
            "Nothing was put in its place: try again then.",
        ),
    ] {
        let said = asked(&mut w, tool, input);
        assert!(said.is_error, "{tool}: {}", said.content);
        assert!(said.content.contains("\u{201c}Lanterns\u{201d} can be saved once that is done"), "{}", said.content);
        assert!(said.content.ends_with(then), "{}", said.content);
        assert_eq!(w.deck(DECK).entry.deck.main.len(), 4);
    }
    drop(held);
    for _ in 0..60_000 {
        backups::follow(&mut w.hands.app);
        if !backups::restoring(&w.hands.app) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let said = asked(&mut w, "save_deck", "{}");
    assert!(!said.is_error, "{}", said.content);
    assert_eq!(w.deck(DECK).entry.deck.main.len(), 3);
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

/// The same of a book that reads and says nothing this version knows: a new proposal is refused, nothing is applied, and the book is
/// as it was (B416).
#[test]
fn a_damaged_book_of_proposals_is_never_written_over() {
    let mut w = window();
    let root = root(&w);
    root.create_dir("ai/proposals").expect("made");
    let book = root.file_path("ai/proposals/lanterns.json").expect("its place");
    let before = w.hands.app.builder.deck.clone();
    let card = w.hands.app.builder.cards.cards()[5].name.clone();
    let asks = format!(
        r#"{{"title":"One more","why":"It is good (judgment)","ops":[{{"op":"add","card":{card:?},"count":1}}]}}"#
    );
    for torn in [r#"{"deckId":"lanterns","proposals":[{"id":"older"#, r#"{"proposals":{"of":"a newer shape"}}"#] {
        std::fs::write(&book, torn).expect("torn");
        let refused = "proposals/lanterns.json is there but this version of Neue cannot read what it says, so nothing was written";
        let said = asked(&mut w, "deck_propose", &asks);
        assert!(said.is_error && said.content.contains(refused), "{}", said.content);
        let said = apply_proposal(&mut w.hands.app, &one_more(&card));
        assert!(said.contains(refused) && said.ends_with("put it back from a backup."), "{said}");
        assert_eq!(w.hands.app.builder.deck, before);
        assert_eq!(std::fs::read_to_string(&book).expect("there"), torn);
    }
    std::fs::write(&book, "").expect("nothing yet");
    let said = asked(&mut w, "deck_propose", &asks);
    assert!(!said.is_error, "{}", said.content);
}

/// Nor is a deck's log of reports, or its file of hypotheses.
#[test]
fn damaged_reports_and_hypotheses_are_never_written_over() {
    let mut w = window();
    let root = root(&w);
    w.hands.app.update_settings(|s| s.ai.brain_insights = true);
    w.hands.app.with(|host: &mut Host, _| {
        let mut session = AiSession::new("conv");
        session.deck_id = Some(DECK.into());
        host.talk.session = Some(session);
    });
    for (path, name, asks) in [
        (
            "reports/lanterns.json",
            "session_report",
            r#"{"summary":"Read the list.","why":"One look.","understanding":40,"playing":20,"mirror":10}"#,
        ),
        ("brain/lanterns/hypotheses.json", "brain_hypothesis", r#"{"candidate":"c1","statement":"s","shows":"t"}"#),
    ] {
        let path = format!("ai/{path}");
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        for torn in [r#"[{"id":"older"#, r#"{"version":9}"#] {
            root.write(&path, torn.as_bytes()).expect("torn");
            let said = asked(&mut w, name, asks);
            let refused = "is there but this version of Neue cannot read what it says, so nothing was written";
            assert!(said.is_error && said.content.contains(refused), "{path}: {}", said.content);
            assert_eq!(root.read(&path).expect("there"), torn.as_bytes());
        }
    }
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

/// Where a list came from is kept with the deck wherever it goes: into the library, straight into a web, and from the library
/// into a web. Kotlin keeps it in the first alone.
#[test]
fn a_list_read_from_the_site_says_so_in_a_web_too() {
    let mut w = Window::desk(PageId::Format);
    let page = "var deckname = \"Lantern Parade\"; var maindeckjs = '[\"900000001\",\"900000002\"]'; \
                var extradeckjs = '[]'; var sidedeckjs = '[]';<p>Placement: 1st</p><p>Creator: A. Player</p>\
                <p>Tournament: Regional Example \u{2013} December 1st 2026</p>";
    field::paced_by(&mut w.hands.app, Arc::new(move |_: &str| Ok(page.to_string())), Duration::ZERO);
    let web = w.web().id.clone();
    let came = "From YGOPRODeck: https://ygoprodeck.com/deck/41 \u{2014} 1st of ? at Regional Example";
    let brought = |w: &mut Window, input: &str| {
        let before: Vec<String> = w.kept().into_iter().map(|d| d.entry.id).collect();
        let said = asked(w, "import_ygopro_deck", input);
        assert!(!said.is_error, "{}", said.content);
        let new = w.kept().into_iter().find(|d| !before.contains(&d.entry.id)).expect("a deck more");
        assert!(new.entry.notes.starts_with(came), "{input}: {:?}", new.entry.notes);
        new.entry.id
    };
    let straight = brought(&mut w, &format!(r#"{{"deck_number":41,"web_id":"{web}"}}"#));
    let own = brought(&mut w, r#"{"deck_number":41}"#);
    let by_ai = asked(&mut w, "add_deck_to_web", &format!(r#"{{"web_id":"{web}","deck_id":"{own}"}}"#));
    assert!(!by_ai.is_error, "{}", by_ai.content);
    let last = w.ids().last().cloned().expect("a deck");
    assert!(w.deck(&last).entry.notes.starts_with(came) && last != own, "{:?}", w.deck(&last).entry.notes);
    assert!(w.ids().contains(&straight));
    let into = |webs: &mut Webs, app: &mut neue_pages::shell::App| webs.add_from_library(app, &web, &own);
    let copied = w.hands.app.with(into).expect("added");
    assert!(w.deck(&copied).entry.notes.starts_with(came), "{:?}", w.deck(&copied).entry.notes);
    // Each begins with a version of what came, which a later change is counted from.
    let root = w.hands.app.folder.clone().expect("a folder");
    for id in [&straight, &own, &last, &copied] {
        assert_eq!(library::versions(&root, id).len(), 1, "{id}");
    }
}
