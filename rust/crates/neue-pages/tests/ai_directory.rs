//! Kotlin's `AiDirectoryTest`, by the names it gives them: what is behind More is found by its words, a conversation by what
//! was said on either side and never by what was sent beside it, and Back goes from it a step at a time.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::ai::{draft, keep, open};
use common::window::Window;
use neue_core::ai::chat::{AiSession, ChatTurn};
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::reader::page::{self, CLOSE};

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1600), 1.0);
const NARROW: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (945, 2100), 2.625);

fn sample() -> AiSession {
    let asked = ChatTurn::user("Which extender should I keep?", Some("hidden packet"), 0, Vec::new());
    let mut s = AiSession::new("saved");
    s.title = "Opening hands".into();
    s.turns = vec![asked, ChatTurn::assistant("Compare furniture ratios after siding.", 0)];
    s
}

fn rows(w: &Window) -> Vec<String> {
    let all = w.hands.page.presses().into_iter().map(|(press, _)| press);
    all.filter(|p| p.name.starts_with("ai:directory:row:")).filter_map(|p| p.caption.clone()).collect()
}

/// More, open, with `words` looked for among what `scope` has, and waited for.
fn look(w: &mut Window, scope: usize, words: &str, until: impl Fn(&Window) -> bool) {
    if !w.has("ai:directory:find") {
        w.click("ai:more");
    }
    w.click(&format!("ai:directory:scope:{scope}"));
    w.click("ai:directory:find");
    (0..20).for_each(|_| w.key("backspace"));
    w.typed(words);
    for _ in 0..12_000 {
        w.settled();
        if until(w) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{words}: {:?}", w.said());
}

#[test]
fn blank_search_and_title_matches_use_only_summaries() {
    let (mut w, _) = open(TALL);
    keep(&w, &sample());
    for words in ["", "OPENING hands"] {
        look(&mut w, 2, words, |w| rows(w) == ["Opening hands"]);
        assert!(!w.mentions("extender") && !w.mentions("furniture"), "{words}: nothing said is quoted: {:?}", w.said());
    }
}

#[test]
fn locally_finds_both_sides_of_the_conversation_and_excludes_hidden_context() {
    let (mut w, _) = open(TALL);
    keep(&w, &sample());
    for (words, said) in [("extender", "extender"), ("RATIOS furniture", "ratios")] {
        look(&mut w, 2, words, |w| rows(w) == ["Opening hands"] && w.mentions(said));
    }
    look(&mut w, 2, "hidden packet", |w| w.says("No results."));
    look(&mut w, 2, "not found", |w| w.says("No results."));
}

/// One a newer Neue wrote does not read here: it is left as it is, and the list says that it is kept.
#[test]
fn a_conversation_that_cannot_be_read_is_said_to_be_kept() {
    let said = "One conversation is not shown, as a newer Neue made it or its file is damaged. It is kept.";
    let (mut w, _) = open(TALL);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/sessions").expect("made");
    let newer = br#"{"id":"newer","turns":[{"role":"A_LATER_BUILDS_WORD"}]}"#;
    root.write("ai/sessions/newer.json", newer).expect("written");
    look(&mut w, 2, "", |w| w.says(said));
    assert!(!w.says("No conversations yet."));
    // Each is found as the list is opened.
    w.click("ai:directory:back");
    keep(&w, &sample());
    look(&mut w, 2, "", |w| w.says(said) && rows(w).contains(&"Opening hands".to_string()));
    look(&mut w, 1, "", |w| !w.mentions("not shown"));
    look(&mut w, 2, "Opening", |w| rows(w) == ["Opening hands"] && !w.mentions("not shown"));
    root.write("ai/sessions/newer-2.json", newer).expect("written");
    w.click("ai:directory:back");
    look(&mut w, 2, "", |w| w.mentions("2 conversations are not shown") && w.mentions("They are kept."));
    assert_eq!(root.read("ai/sessions/newer.json").expect("there"), newer);
}

#[test]
fn guide_opens_the_reader_without_a_connection_and_notes_keep_the_same_deck() {
    let (mut w, _) = open(TALL);
    for words in ["player's guide", "player\u{2019}s guide", "reader's guide", "reader\u{2019}s guide"] {
        look(&mut w, 1, words, |w| rows(w) == ["Read the deck guide"]);
    }
    w.hands.app.builder.deck_id = None;
    w.key("enter");
    assert!(w.says("Save the deck first to open its guide") && !w.has(CLOSE), "{:?}", w.said());
    w.hands.app.builder.deck_id = Some("d1".into());
    w.hands.app.update_settings(|s| s.ai.active = None);
    w.settled();
    look(&mut w, 1, "guide", |w| rows(w) == ["Read the deck guide"]);
    w.click("ai:directory:row:0");
    w.settled();
    assert!(w.has(CLOSE), "the reader is open with no connection: {:?}", w.said());
    w.key("escape");
    w.settled();
    // The notes of another deck, over its book: closed, the book is still that deck's.
    page::open(&mut w.hands.app, Some("other"));
    hands::open_notes(&mut w.hands.app, Some("other"));
    w.settled();
    assert!(w.mentions("plays"), "{:?}", w.said());
    w.key("escape");
    w.settled();
    assert!(w.has(CLOSE) && !w.mentions("How this deck plays"), "{:?}", w.said());
}

#[test]
fn directory_back_restores_the_draft_selection_and_tool_aliases_open_the_usual_actions() {
    let (mut w, _) = open(TALL);
    w.click("ai:box");
    w.typed("Which group?");
    w.key("left");
    look(&mut w, 1, "agents", |w| rows(w) == ["Start a Swarm"]);
    w.click("ai:directory:back");
    assert_eq!(draft(&w), "Which group?");
    w.typed("s");
    assert_eq!(draft(&w), "Which groups?", "the caret is where it was left");
    w.click("ai:more");
    assert!(rows(&w).len() > 1 && !w.says("agents"), "and More opens on all of it again");
}

#[test]
fn holder_back_closes_an_overlay_then_preview_then_directory_before_the_builder_layer() {
    let (mut w, _) = open(NARROW);
    keep(&w, &sample());
    w.tap("ai:box");
    w.typed("Keep my question");
    look(&mut w, 2, "hands", |w| rows(w) == ["Opening hands"]);
    w.tap("ai:directory:row:0");
    for _ in 0..12_000 {
        w.settled();
        if w.has("ai:directory:back") && w.mentions("extender") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let back = |w: &mut Window| {
        assert!(w.hands.shell.back(&mut w.hands.app));
        w.settled();
    };
    back(&mut w);
    assert!(w.has("ai:directory:find") && w.says("hands"), "what was looked for is still there");
    assert_eq!(rows(&w), ["Opening hands"]);
    back(&mut w);
    assert!(!w.has("ai:directory:find"));
    assert_eq!(draft(&w), "Keep my question");
    back(&mut w);
    assert!(!w.has("ai:box") && !w.hands.app.covered(), "and then the page under it");
}
