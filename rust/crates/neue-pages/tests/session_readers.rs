//! A seat's conversation is its own (`SessionReadersLawTest`): its reasoning about a hidden hand is never found by a search of the
//! stored conversations nor recalled, stored or open, and nothing of Ai's reads them around that rule.

use neue_pages_common as common;

use std::path::Path;

use common::said::{object, stored};
use common::window::Window;
use neue_core::ai::chat::{self, AiSession, SESSION_JSON, ToolUse};
use neue_core::kotlinx;
use neue_pages::shell::{App, PageId};
use neue_pages::tools::{Caller, Host};
use serde_json::json;

#[path = "../../../shipped.rs"]
mod shipped;

const HIDDEN: &str = "my hidden hand holds the wardens";

fn session(id: &str, mode: &str, role: &str, said: &str) -> AiSession {
    let turns = json!([{ "role": role, "parts": [{ "type": "text", "text": said }] }]);
    stored(&json!({ "id": id, "title": id, "mode": mode, "turns": turns }).to_string())
}

fn keeps(app: &App, s: &AiSession) {
    let root = app.folder.as_ref().unwrap();
    root.create_dir("ai/sessions").expect("made");
    let text = kotlinx::encode(s, &SESSION_JSON).expect("written");
    root.write(&format!("ai/sessions/{}.json", s.id), text.as_bytes()).expect("kept");
}

fn asks(w: &mut Window, name: &str, input: &str) -> String {
    let call =
        ToolUse { id: "c".into(), name: name.into(), input: object(input), extra: None, extra_from: String::new() };
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let waiting = calls.ask(call, Caller::default);
    for _ in 0..30_000 {
        w.settled();
        if let Some(answer) = waiting.now() {
            return answer.content;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("{name} never answered")
}

#[test]
fn a_seats_conversation_is_never_found_by_search_or_recall() {
    let mut w = Window::desk(PageId::Builder);
    let app = &mut w.hands.app;
    let seat = format!("{}one", chat::SEAT_PREFIX);
    keeps(app, &session(&seat, chat::MODE_MATCH, "ASSISTANT", HIDDEN));
    keeps(app, &session("old", chat::MODE_MATCH, "ASSISTANT", "set two wardens"));
    keeps(app, &session("mine", "", "USER", "ask about wardens"));
    for (tool, input) in
        [("session_search", r#"{"query":"wardens"}"#), ("recall", r#"{"query":"wardens","scope":"all"}"#)]
    {
        let found = asks(&mut w, tool, input);
        assert!(!found.contains("hidden hand") && !found.contains("set two"), "{tool}: {found}");
        assert!(found.contains("ask about"), "{tool}: the person's own is found: {found}");
    }
    // Open in the panel, it is not read back either.
    let open = session(&seat, chat::MODE_MATCH, "ASSISTANT", HIDDEN);
    w.hands.app.with(|host: &mut Host, _| host.talk.session = Some(open));
    let found = asks(&mut w, "recall", r#"{"query":"wardens"}"#);
    assert!(!found.contains("hidden hand"), "{found}");
}

/// Whoever reads the stored conversations as conversations, and is not Ai: the person's own list of them, where every one is
/// shown to them and none to Ai.
const THE_PERSONS: &str = "directory.rs";

/// Whoever lists the stored conversations keeps to the one rule of which Ai may read.
#[test]
fn no_reader_lists_stored_conversations_around_the_filter() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut folders: Vec<_> = ["neue-pages", "neue-ai", "neue-app"].map(|name| crates.join(name).join("src")).to_vec();
    let mut readers = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("a folder").map(|entry| entry.expect("a name").path()) {
            if entry.is_dir() {
                folders.push(entry);
                continue;
            }
            // What the app ships, without its tests.
            let whole = std::fs::read_to_string(&entry).expect("text");
            let text = shipped::own(&whole);
            if entry.to_string_lossy().ends_with("_tests.rs") {
                continue;
            }
            if text.contains("AiSession")
                && text.contains("decode(")
                && text.contains("SESSION_JSON")
                && !entry.ends_with(THE_PERSONS)
            {
                readers
                    .push((entry.file_name().unwrap().to_string_lossy().into_owned(), text.contains("readable_by_ai")));
            }
        }
    }
    readers.sort();
    assert!(!readers.is_empty() && readers.iter().all(|(_, filters)| *filters), "{readers:?}");
}
