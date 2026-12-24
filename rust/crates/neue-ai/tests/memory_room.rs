//! What of Ai's memory is in front of it, over a folder of its own.

use neue_ai::memory_room::MemoryRoom;
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_scope::MemoryScope;
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;

/// Each kind's room follows the model's window; the names of the moment choose what is shown; and what is left out is said.
#[test]
fn a_file_is_shown_within_its_room_and_its_reach_is_said() {
    let profile = neue_profile::DataRoot::scratch().expect("a folder");
    let files = AiFiles::new(profile.root().clone());
    let put = |kind, id: Option<&str>, entries: &[String]| {
        let text: String = entries.iter().flat_map(|e| ["- ", e, "\n"]).collect();
        files.write(&ai_memory::path(kind, id), Some(&text)).expect("kept");
    };
    let small: AiConnection = kotlinx::constant(r#"{"id":"c-1","provider":"ollama","model":"made-up","window":8000}"#);
    let large = AiConnection { window: Some(1_000_000), ..small.clone() };
    let web = MemoryScope { kind: MemoryKind::Web, id: "w-1".into(), name: "Made web".into() };
    let room = MemoryRoom { files: &files, on: Some(&small), open: Some("Made deck"), scope: Some(&web) };
    assert_eq!(room.prompt(MemoryKind::Agent, None, "agent", "anything"), "", "nothing kept, nothing shown");
    assert!(room.report(None).is_empty());
    assert_eq!(room.focus("words").names, ["Made deck", "Made web"]);
    let twice = MemoryScope { name: "Made deck".into(), ..web.clone() };
    assert_eq!(MemoryRoom { scope: Some(&twice), ..room }.focus("").names, ["Made deck"]);

    put(MemoryKind::User, None, &["Plays on Fridays.".to_string()]);
    put(MemoryKind::Web, Some("w-1"), &["Nine decks.".to_string(), "One is new.".to_string()]);
    let mut many: Vec<String> = (0..400).map(|i| format!("Note {i}: {}", "of nothing much ".repeat(6))).collect();
    many[7] = "Note 7: the made-up lantern goes second".to_string();
    put(MemoryKind::Guide, Some("d-1"), &many);
    let shown = room.prompt(MemoryKind::Guide, Some("d-1"), "guide", "when does the lantern go");
    assert!(shown.contains("the made-up lantern goes second"), "the most relevant is among them");
    assert!(shown.lines().last().is_some_and(|l| l.starts_with("(Memory index: ")), "{shown}");
    let whole = MemoryRoom { on: Some(&large), ..room };
    assert_eq!(whole.prompt(MemoryKind::Guide, Some("d-1"), "guide", "").lines().count(), 400);
    assert!(whole.room(MemoryKind::Guide) > room.room(MemoryKind::Guide));
    assert_eq!(
        MemoryRoom { on: None, ..room }.room(MemoryKind::User),
        room.room(MemoryKind::User),
        "the profile's is fixed"
    );

    let said = room.report(Some(("d-1", "Made deck")));
    assert_eq!(said.len(), 3, "{said:?}");
    assert_eq!(said[0], "- Your profile (user): 1 entries, about 5 tokens, all in front of you.");
    assert!(
        said[1].starts_with("- Notes on Made web (web): 2 entries, about 7 tokens, all in front of you."),
        "{said:?}"
    );
    assert!(said[2].starts_with("- The guide to Made deck (guide): 400 entries, about "), "{said:?}");
    let ends = "the rest through memory_read scope guide or recall scope memory.";
    assert!(said[2].contains("; its room here is about ") && said[2].ends_with(ends), "{said:?}");
}
