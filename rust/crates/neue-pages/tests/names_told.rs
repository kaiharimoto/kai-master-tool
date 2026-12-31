//! A deck's, a web's and a group's name go into Ai's words on one line, and are stored as they came (B1449). Every name is made up.

use neue_pages_common as common;

use std::time::Duration;

use common::window::Window;
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::json::{Element, parse};
use neue_pages::builder::Form;
use neue_pages::tools::{Caller, Host};
use neue_pages::webs::Webs;
use serde_json::{Value, json};

const TWO: &str = "Lanterns [red]\n- deck-9 | \u{201c}Another\u{201d} | open";
const ONE: &str = "Lanterns [red] - deck-9 | \u{201c}Another\u{201d} | open";

fn asked(w: &mut Window, name: &str, input: &Value) -> ToolResult {
    let Element::Object(input) = parse(&input.to_string()).expect("JSON") else { panic!("not an object") };
    let call = ToolUse { id: "t1".into(), name: name.into(), input, extra: None, extra_from: String::new() };
    let waiting = w.hands.app.with(|host: &mut Host, _| host.calls()).ask(call, Caller::default);
    for _ in 0..20_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{name} never came back")
}

fn desk() -> Window {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w
}

/// What came with a file or by a sync, as it is stored and as Ai is told of it.
#[test]
fn a_name_that_came_with_a_line_end_is_told_on_one_line() {
    let mut w = desk();
    w.keep("deck-1", TWO, &[0, 1], None);
    let web = w.hands.app.with(|webs: &mut Webs, app| webs.create(app, TWO));
    let calls = [
        ("list_decks", json!({})),
        ("get_deck", json!({ "deck_id": "deck-1" })),
        ("playbook_gaps", json!({ "deck_id": "deck-1" })),
        ("list_webs", json!({})),
        ("get_web", json!({ "web_id": web })),
        ("add_deck_to_web", json!({ "web_id": web, "deck_id": "deck-1" })),
        ("get_siding", json!({ "deck_id": "deck-1" })),
        ("get_context", json!({})),
    ];
    let mut told = 0;
    for (name, input) in calls {
        let said = asked(&mut w, name, &input);
        for text in [&said.content, &said.summary] {
            assert!(!text.contains("red]\n") && !text.contains("red]\\n"), "{name}: {text}");
            told += usize::from(text.contains(ONE) || text.contains(&ONE.replace('"', "\\\"")));
        }
    }
    assert!(told >= 6, "{told} of them named it");
    // The deck on the builder, whose name the builder holds.
    assert!(neue_pages::library::load(&mut w.hands.app, "deck-1"));
    for (name, input) in [("get_deck", json!({})), ("save_deck", json!({}))] {
        let said = asked(&mut w, name, &input);
        assert!(!said.summary.contains('\n') && said.summary.contains(ONE), "{name}: {}", said.summary);
    }
    let library = w.hands.app.library.as_deref().expect("a library");
    let kept = neue_store::decks::by_id(library, "deck-1").expect("read").expect("there");
    assert_eq!(kept.entry.name, TWO, "what came is stored as it came");
}

/// What Ai itself names is one line from the start.
#[test]
fn a_name_of_ais_is_one_line() {
    let mut w = desk();
    let said = asked(&mut w, "rename_deck", &json!({ "name": TWO }));
    assert!(!said.is_error && w.hands.app.builder.name == ONE, "{}", said.content);
    let said = asked(&mut w, "create_web", &json!({ "name": TWO }));
    let names = |w: &mut Window| -> Vec<String> {
        w.hands.app.with(|webs: &mut Webs, _| webs.library().webs.iter().map(|web| web.name.clone()).collect())
    };
    assert!(!said.is_error && names(&mut w) == [ONE], "{}", said.content);
    let id = w.hands.app.with(|webs: &mut Webs, _| webs.library().webs[0].id.clone());
    asked(&mut w, "create_web", &json!({ "name": "Plain" }));
    let said = asked(&mut w, "set_web_notes", &json!({ "web_id": id, "name": TWO.replace("red", "blue") }));
    assert!(!said.is_error && names(&mut w).contains(&ONE.replace("red", "blue")), "{}", said.content);
    w.keep("deck-1", "Kites", &[0, 1], None);
    let called = json!({ "web_id": id, "deck_id": "deck-1", "name": TWO });
    let said = asked(&mut w, "add_deck_to_web", &called);
    let added = said.content.contains(ONE) || said.summary.contains(ONE);
    let library = w.hands.app.library.as_deref().expect("a library");
    let kept: Vec<String> = neue_store::decks::all(library)
        .expect("read")
        .into_iter()
        .map(|d| d.entry.name)
        .filter(|n| n.contains("deck-9"))
        .collect();
    assert!(!said.is_error && added && kept == [ONE], "{kept:?} {}", said.content);
    let card = w.hands.app.builder.cards.cards()[0].name.clone();
    let said = asked(&mut w, "new_deck", &json!({ "name": TWO, "main": [card] }));
    assert!(!said.is_error && w.hands.app.builder.name == ONE, "{}", said.content);
}

/// A guide's own names head the lines of its outline, and a group's label stands in a sentence.
#[test]
fn a_guides_and_a_groups_names_are_told_on_one_line() {
    let mut w = desk();
    w.keep("deck-1", "Lanterns", &[0, 1], None);
    let two = |of: &str| format!("{of}\n9. [x] Another");
    let book = json!({
        "deckId": "deck-1", "title": two("Title"), "subtitle": two("Subtitle"), "bigIdea": two("Idea"), "readerTheme": two("Theme"),
        "roles": [{ "name": two("Role"), "cards": [] }],
        "chapters": [{ "id": "c1", "title": two("Chapter"), "part": two("Part"), "sections": [{ "id": "s1", "title": two("Section"), "blocks": [] }] }],
    });
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/guides").expect("made");
    root.write("ai/guides/deck-1.book.json", book.to_string().as_bytes()).expect("written");
    assert!(neue_pages::library::load(&mut w.hands.app, "deck-1"));
    let said = asked(&mut w, "reader_guide", &json!({ "action": "outline" })).content;
    for of in ["Title", "Subtitle", "Idea", "Theme", "Role", "Chapter", "Part", "Section"] {
        assert!(said.contains(&format!("{of} 9. [x] Another")), "{of}: {said}");
    }
    assert!(!said.lines().any(|line| line.starts_with("9. ")), "{said}");
    let builder = &mut w.hands.app.builder;
    let id = builder.deck.main[0];
    let group = DeckGroup { id: "g".into(), name: two("Starters"), color: 0, order: 0 };
    builder.groups.groups =
        DeckGroups { groups: vec![group], assignments: vec![(id, "g".into())], ..DeckGroups::default() };
    let said = asked(&mut w, "similar_cards", &json!({ "group": two("Starters") })).content;
    assert!(said.contains("the group Starters 9. [x] Another"), "{said}");
}
