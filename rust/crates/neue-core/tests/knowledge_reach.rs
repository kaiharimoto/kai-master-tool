//! What of Ai's knowledge a tool gave its caller, and what is said of a write that waits in it.

use std::collections::BTreeSet;

use neue_core::ai::chat::ChatTurn;
use neue_core::ai::compaction;
use neue_core::ai::crew::crew_review::{CrewWrite, EntryChange, FILE, MEMORY, PLAYBOOK};
use neue_core::ai::crew::knowledge_reach::{self, KnowledgeReach};
use neue_core::ai::crew::taint::KNOWLEDGE_READS;
use neue_core::ai::evidence::evidence;
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::memory::memory_scope::MemoryScope;
use neue_core::json::{self, Element};
use neue_core::kotlinx;

fn wrote(resource: &str, kind: &str) -> CrewWrite {
    CrewWrite {
        n: 1,
        task: "t1".into(),
        role: "worker".into(),
        tool: "a tool".into(),
        resource: resource.into(),
        words: String::new(),
        at: 0,
        path: format!("{resource}.file"),
        kind: kind.into(),
        added: Vec::new(),
        removed: Vec::new(),
        entries: Vec::new(),
        before: None,
        after: None,
        state: "pending".into(),
        why: String::new(),
        outside: vec!["a made-up page".into()],
    }
}

/// Which of these a call reaches, with the deck "open" in the builder and the web "field" in view, or neither.
fn reached(tool: &str, input: &str, in_view: bool) -> Vec<&'static str> {
    const ALL: [&str; 13] = [
        "user",
        "agent",
        "guide:open",
        "notes:open",
        "playbook:open",
        "brain:open",
        "deck:open",
        "guide:other",
        "playbook:other",
        "notes:other",
        "web:field",
        "web:other",
        "skill:tides",
    ];
    let input = json::parse(input).expect("JSON").as_object().expect("an object").clone();
    let decks: BTreeSet<String> = in_view.then(|| "open".to_string()).into_iter().collect();
    let reach = KnowledgeReach::of(tool, &input, &decks, in_view.then_some("field"));
    let reach = reach.expect("it reads what Ai knows");
    ALL.into_iter().filter(|of| reach.holds(&wrote(of, FILE))).collect()
}

#[test]
fn each_reads_its_own_and_no_more() {
    let own = |tool: &str, input: &str| reached(tool, input, true);
    for tool in ["playbook_read", "playbook_search"] {
        assert_eq!(own(tool, "{}"), ["playbook:open"]);
        assert_eq!(own(tool, r#"{"deck_id":" open "}"#), ["playbook:open"]);
        assert_eq!(own(tool, r#"{"deck_id":"other"}"#), ["playbook:other"]);
    }
    let whole = ["guide:open", "notes:open", "playbook:open", "brain:open", "deck:open"];
    for tool in ["brain_read", "brain_search", "reader_guide"] {
        assert_eq!(own(tool, "{}"), whole, "{tool}");
    }
    assert_eq!(own("brain_read", r#"{"deck_id":"other"}"#), ["guide:other", "playbook:other", "notes:other"]);
    assert_eq!(own("memory_read", r#"{"scope":"user"}"#), ["user"]);
    assert_eq!(own("memory_read", r#"{"scope":"agent"}"#), ["agent"]);
    assert_eq!(own("memory_read", r#"{"scope":"guide"}"#), ["guide:open"]);
    assert_eq!(own("memory_read", r#"{"scope":"guide","id":"other"}"#), ["guide:other"]);
    assert_eq!(own("memory_read", r#"{"scope":"deck"}"#), ["notes:open", "web:field"], "a web keeps its decks' notes");
    assert_eq!(own("memory_read", r#"{"scope":"web","id":"other"}"#), ["web:field", "web:other"]);
    assert_eq!(own("skill_view", r#"{"name":"Tides"}"#), ["skill:tides"]);
    for scope in ["all", "memory"] {
        assert_eq!(own("recall", &format!(r#"{{"query":"x","scope":"{scope}"}}"#)).len(), 13);
    }
    // Of this conversation it gives its own words alone.
    assert!(
        own("recall", r#"{"query":"x"}"#).is_empty() && own("recall", r#"{"query":"x","scope":"this"}"#).is_empty()
    );
}

#[test]
fn where_the_deck_is_not_known_it_is_anything() {
    for tool in KNOWLEDGE_READS.iter().filter(|tool| !["memory_read", "recall"].contains(*tool)) {
        assert_eq!(reached(tool, "{}", false).len(), 13, "{tool}");
    }
    for scope in ["guide", "deck", "web", "else"] {
        assert_eq!(reached("memory_read", &format!(r#"{{"scope":"{scope}"}}"#), false).len(), 13, "{scope}");
    }
    assert_eq!(KnowledgeReach::of("get_deck", &json::Object::default(), &BTreeSet::new(), None), None);
}

#[test]
fn what_a_conversation_begins_with_and_what_is_named() {
    let begun = KnowledgeReach::beginning();
    assert!(KnowledgeReach::default().is_empty() && !begun.is_empty());
    assert!(["user", "agent", "skill:tides"].iter().all(|of| begun.holds(&wrote(of, FILE))));
    assert!(!["guide:open", "playbook:open", "web:field"].iter().any(|of| begun.holds(&wrote(of, FILE))));
    let guide = KnowledgeReach::named(["guide:open".to_string()]);
    let notes = |kind| KnowledgeReach::notes(&MemoryScope { kind, id: "field".into(), name: "A name".into() });
    assert_eq!(notes(MemoryKind::Web), KnowledgeReach::named(["web:field".to_string()]));
    assert_eq!(notes(MemoryKind::Deck), KnowledgeReach::named(["notes:field".to_string()]));
    assert!(guide.holds(&wrote("guide:open", FILE)) && !guide.holds(&wrote("guide:other", FILE)));
}

/// The guide's facts are the app's own reckoning: what was asked for outside is named before them, and proves no number.
#[test]
fn what_is_said_of_it_proves_no_number() {
    let asked = CrewWrite { outside: vec!["web_search opens 37.4% of hands".into()], ..wrote("guide:open", MEMORY) };
    let said = knowledge_reach::words(&[asked], &[]);
    assert!(said.contains("37.4%"));
    let answer = format!("{said}Three copies: 33.8%.");
    assert_eq!(knowledge_reach::without(&answer), "Three copies: 33.8%.");
    assert_eq!(knowledge_reach::without("Three copies: 33.8%."), "Three copies: 33.8%.");
    let turns = kotlinx::constant::<Vec<ChatTurn>>(&format!(
        r#"[{{"role":"ASSISTANT","parts":[{{"type":"tool_use","id":"c","name":"reader_guide","input":{{"action":"facts"}}}}]}},
            {{"role":"USER","parts":[{{"type":"tool_result","id":"c","name":"reader_guide","content":{}}}]}}]"#,
        json::to_text(&Element::string(answer))
    ));
    let sources = evidence::sources(&turns);
    assert!(evidence::computed(&sources[0]));
    assert_eq!(sources[0].content, "Three copies: 33.8%.");
}

#[test]
fn what_waits_is_named_and_quoted() {
    assert_eq!(knowledge_reach::words(&[], &[]), "");
    let entry = |id: &str| EntryChange { id: id.into(), before: None, after: None };
    let play = CrewWrite { entries: vec![entry("line-1"), entry("line-2")], ..wrote("playbook:open", PLAYBOOK) };
    let note = CrewWrite { added: vec!["Wait.\n(Kept.)".into()], ..wrote("guide:open", MEMORY) };
    let gone = CrewWrite { removed: vec!["Wait.".into()], ..wrote("notes:open", MEMORY) };
    let said = knowledge_reach::words(&[play, note, gone, wrote("skill:tides", FILE)], &[]);
    for part in [
        "playbook line-1, line-2 (read from outside: a made-up page)",
        "guide \u{201c}Wait. Kept.\u{201d} (read",
        "notes entries taken out (read",
        "skill:tides.file (read",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let said = said.strip_suffix("\n\n").expect("apart from what it is said of");
    assert_eq!(said.lines().count(), 1, "no word of theirs begins a line");
}

/// It stands first and is short, so an answer cut in its middle keeps it whole, and it is taken off whole.
#[test]
fn a_long_answer_cut_short_keeps_what_is_said_of_it() {
    let sources: Vec<String> = (0..5).map(|n| format!("web_search {}37.4% {n}", "lanterns ".repeat(12))).collect();
    let play = |n: usize| {
        let entry =
            |at: i32| EntryChange { id: format!("a-long-name-of-an-entry-{n}-{at}"), before: None, after: None };
        let entries = (0..12).map(entry).collect();
        CrewWrite { entries, outside: sources.clone(), ..wrote("playbook:open", PLAYBOOK) }
    };
    let torn = ["s-torn".to_string()];
    for many in [1, 3, 40] {
        let said = knowledge_reach::words(&(0..many).map(play).collect::<Vec<_>>(), &torn);
        assert!(said.len() < 1_600, "{}: {said}", said.len());
        for part in ["a-long-name-of-an-entry-0-0", "more", &knowledge_reach::unreadable_waiting("s-torn")] {
            assert!(said.contains(part), "{part}: {said}");
        }
        let cut = compaction::cut(&(said.clone() + &"x".repeat(30_000)), compaction::RESULT_CAP);
        assert!(cut.starts_with(&said));
        let left = knowledge_reach::without(&cut);
        assert!(!left.contains("37.4%") && left.starts_with("xxx"));
    }
    // Cut within the note itself: nothing of it is taken for the tool's.
    let said = knowledge_reach::words(&(0..3).map(play).collect::<Vec<_>>(), &[]);
    assert!(!knowledge_reach::without(&compaction::cut(&(said + &"x".repeat(9_000)), 1_000)).contains("37.4%"));
}
