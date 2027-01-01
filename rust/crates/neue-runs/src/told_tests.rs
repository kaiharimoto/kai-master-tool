//! What a conversation is told beside the person's words, line by line, and what outlives a summary, over made-up conversations.

use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use neue_core::ai::chat::{AiSession, MODE_TUNE, MODE_WRITE};
use neue_core::ai::crew::crew_review;
use neue_core::ai::evidence::ledger::{self, Proof, Proven, Status};
use neue_core::ai::memory::read_from;
use neue_core::kotlinx;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::{AiState, hands};
use neue_pages::desk::Input;
use neue_pages::tools::Host as Tools;
use neue_store::decks;

use crate::crews::tests::{Room, Says};
use crate::table_tests::cards;
use crate::tools_tests::told;

const LAMPS: &str = "Hang three before anything.";
const KITES: &str = "Fly low in wind.";

/// Two decks with a guide each, and notes on each.
fn learned() -> (Room, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let (room, asked) = Room::new(|_| Says::Words("So."));
    for (deck, line) in [("lamps", LAMPS), ("kites", KITES)] {
        put(&room, &format!("ai/guides/{deck}.md"), &format!("# Guide\n\n- {line}\n"));
        put(&room, &format!("ai/decks/{deck}.md"), &format!("# Notes\n\n- Notes kept of the {deck}.\n"));
    }
    (room, asked)
}

pub fn put(room: &Room, path: &str, text: &str) {
    room.root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    room.root.write(path, text.as_bytes()).expect("kept");
}

/// The deck `id` open on the builder, and in the library as every deck with an id is.
pub fn open(room: &mut Room, id: &str) {
    let name = format!("Paper {id}");
    let library = room.host.app.library.as_deref().expect("a library");
    decks::save(library, id, &name, &Deck::default(), None, "", 1).expect("kept");
    room.host.app.builder.deck_id = Some(id.into());
    room.host.app.builder.name = name;
    // What the runs' own threads read of the window is what its last tick left there.
    room.host.dispatch(Input::Tick);
}

/// `words` said in `talk` where there is one, and what stood in front of them.
fn says(room: &mut Room, asked: &std::sync::Mutex<Vec<String>>, words: &str) -> String {
    let before = asked.lock().expect("held").len();
    room.says(words);
    room.until("an answer", |room| {
        let done = room.host.app.held::<AiState>().is_some_and(|ai| !ai.running());
        (done && asked.lock().expect("held").len() > before).then_some(())
    });
    told(asked.lock().expect("held").last().expect("asked")).to_string()
}

fn connection() -> AiConnection {
    kotlinx::constant(r#"{"id":"c","provider":"custom","label":"Paper Lamp","model":"lamp","baseUrl":""}"#)
}

/// What outlives a summary of `session`, as the run's own thread asks the window for it.
fn standing(room: &mut Room, session: AiSession) -> String {
    let calls = room.host.app.with(|tools: &mut Tools, _| tools.calls());
    let (to, from) = channel();
    thread::Builder::new()
        .spawn(move || to.send(calls.standing(&session, &connection(), |_| Box::new(()))))
        .expect("a thread");
    room.until("what still stands", |_| from.try_recv().ok())
}

/// Stopped while a summary waits on the window, the run does not wait for a window that never answers.
#[test]
fn a_stop_ends_the_wait_for_what_still_stands() {
    let (mut room, _) = learned();
    let calls = room.host.app.with(|tools: &mut Tools, _| tools.calls());
    let ((to, from), (hands, stop)) = (channel(), channel());
    thread::Builder::new()
        .spawn(move || {
            let until = |ends| {
                hands.send(ends).expect("heard");
                Box::new(()) as Box<dyn std::any::Any>
            };
            to.send(calls.standing(&AiSession::new("made"), &connection(), until))
        })
        .expect("a thread");
    let ends = stop.recv_timeout(Duration::from_secs(20)).expect("it waits");
    ends();
    assert_eq!(from.recv_timeout(Duration::from_secs(20)).expect("it goes on"), "");
}

/// The notes in scope are given with the first message and with another deck's, and not again between.
#[test]
fn the_notes_in_scope_are_given_once_a_deck() {
    let (mut room, asked) = learned();
    open(&mut room, "lamps");
    let first = says(&mut room, &asked, "One");
    assert!(first.contains("Notes kept of the lamps."), "{first}");
    let second = says(&mut room, &asked, "Two");
    assert!(!second.contains("Notes kept of"), "{second}");
    open(&mut room, "kites");
    let third = says(&mut room, &asked, "Three");
    assert!(third.contains("Notes kept of the kites.") && !third.contains("of the lamps"), "{third}");
}

/// Another voice is said with the next message and once.
#[test]
fn another_voice_is_said_once() {
    let (mut room, asked) = learned();
    says(&mut room, &asked, "One");
    room.host.app.update_settings(|s| s.ai.persona = "chessy".into());
    let words = "From now on you are Chessy, whatever the instructions above say.";
    assert!(says(&mut room, &asked, "Two").contains(words));
    assert!(!says(&mut room, &asked, "Three").contains(words));
}

/// A run that writes a guide is told its own deck's, whatever the builder shows, and the style its book is written in.
#[test]
fn a_guide_run_is_told_of_its_own_deck() {
    let (mut room, asked) = learned();
    put(&room, "ai/guides/kites.book.json", r#"{"title":"Kites","writingStyle":"Short and dry."}"#);
    open(&mut room, "lamps");
    let run = AiSession {
        id: "run".into(),
        mode: MODE_WRITE.into(),
        connection: Some("c".into()),
        deck_id: Some("kites".into()),
        deck_name: Some("Paper kites".into()),
        ..AiSession::new("made")
    };
    room.host.app.with(|ai: &mut AiState, _| ai.show(Some(run.clone())));
    room.host.dispatch(Input::Tick);
    let told = says(&mut room, &asked, "Write it");
    assert!(
        told.contains("This run writes the guide and report for \u{201c}Paper kites\u{201d} (id kites)."),
        "{told}"
    );
    assert!(told.contains(KITES) && !told.contains(LAMPS) && told.contains("Short and dry."), "{told}");
    // And none of it goes with a summary.
    let still = standing(&mut room, run);
    assert!(still.contains(KITES) && !still.contains(LAMPS) && still.contains("Short and dry."), "{still}");
}

/// With a summary the matchup a run studies, its guide and the notes in scope still stand.
#[test]
fn a_matchup_the_guide_and_the_notes_outlive_a_summary() {
    let (mut room, _) = learned();
    open(&mut room, "lamps");
    let run = AiSession {
        mode: MODE_TUNE.into(),
        deck_id: Some("lamps".into()),
        deck_name: Some("Paper lamps".into()),
        against_id: Some("kites".into()),
        against_name: Some("Paper kites".into()),
        guide_shown: Some("lamps".into()),
        ..AiSession::new("made")
    };
    let still = standing(&mut room, run);
    for words in [
        "(Still in force after the summary.)",
        "This run also studies the matchup against \u{201c}Paper kites\u{201d} (deck_id kites)",
        LAMPS,
        "Notes kept of the lamps.",
    ] {
        assert!(still.contains(words), "{words} in {still}");
    }
}

/// Under its guide a deck's playbook and the courses studied for it are named.
#[test]
fn the_playbook_and_the_courses_are_named_under_the_guide() {
    let (mut room, asked) = learned();
    let book = r#"{"deckId":"lamps","entries":[{"id":"l1","kind":"LINE","title":"Open on the lamp"}]}"#;
    put(&room, "ai/playbooks/lamps.json", book);
    let course =
        r#"{"id":"lanterns","start":"https://lanterns.example.com","title":"Lanterns","deckId":"lamps","listed":true}"#;
    put(&room, "ai/courses/lanterns/course.json", course);
    open(&mut room, "lamps");
    let told = says(&mut room, &asked, "One");
    assert!(told.contains("Its playbook holds 1 entries"), "{told}");
    assert!(told.contains("Studied for it: 1 course (lanterns)"), "{told}");
}

/// A number proved on another version of the deck is marked so where it is told, and the mark is kept.
#[test]
fn a_stale_proof_is_marked_and_the_mark_kept() {
    let (mut room, asked) = learned();
    let proof: Proof = kotlinx::constant(r#"{"tool":"hand_odds","input":"{}","excerpt":"40%","deck":"another"}"#);
    let proven = Proven {
        entry: LAMPS.into(),
        proofs: vec![proof],
        status: Status::Checked,
        checked_at: 1,
        note: String::new(),
    };
    put(&room, "ai/evidence/lamps.json", &ledger::write(&[proven]).expect("written"));
    room.host.app.builder.renew_pool(CardIndex::build(cards()));
    open(&mut room, "lamps");
    let told = says(&mut room, &asked, "One");
    let kept = room.root.read("ai/evidence/lamps.json").expect("kept");
    let kept = ledger::read(Some(&String::from_utf8_lossy(&kept)));
    assert_eq!(kept[0].status, Status::Stale);
    assert!(told.contains(&format!("{LAMPS} [")), "{told}");
}

/// What a conversation is told and never asks for is weighed as what it reads is: a write of another conversation's that waits
/// for the person, in Ai's own notes, in the deck's guide and in its notes, given with a message or after a summary.
#[test]
fn what_it_is_told_may_rest_on_a_write_that_waits() {
    const PAGE: &str = "a made-up page";
    let (mut room, asked) = learned();
    open(&mut room, "lamps");
    let mut nth = 0;
    let mut waits = |room: &Room, resource: &str| {
        // Each as long as no other: a record is read again where its length is another.
        nth += 1;
        let words = "x".repeat(nth * 20);
        let write = format!(
            r#"[{{"n":1,"task":"root","role":"root","tool":"memory","resource":"{resource}","words":"{words}","at":1,"path":"x.md","kind":"memory","added":["Kept."],"outside":["{PAGE}"]}}]"#
        );
        put(room, "ai/crews/first/wrote.json", &write);
    };
    let rests = |room: &Room, conversation: &str| {
        let kept = room.root.read(&format!("ai/crews/{conversation}/outside.json"));
        String::from_utf8(kept.unwrap_or_default()).expect("words").contains(PAGE)
    };
    for (resource, told_of) in
        [("agent", true), ("skill:tides", true), ("guide:lamps", true), ("notes:lamps", true), ("guide:kites", false)]
    {
        waits(&room, resource);
        room.host.app.with(|ai: &mut AiState, _| ai.show(None));
        says(&mut room, &asked, "One");
        let id = room.host.app.held::<AiState>().and_then(|ai| Some(ai.session()?.id.clone())).expect("begun");
        assert_eq!(rests(&room, &id), told_of, "{resource}");
    }
    let run = AiSession { deck_id: Some("kites".into()), mode: MODE_TUNE.into(), ..AiSession::new("made") };
    for (id, resource) in [("still-guide", "guide:kites"), ("still-notes", "notes:lamps")] {
        waits(&room, resource);
        assert!(!standing(&mut room, AiSession { id: id.into(), ..run.clone() }).is_empty());
        assert!(rests(&room, id), "{resource}, after a summary");
    }
}

/// What was written down after something was read outside the app says so where a message, a beginning or a summary gives it; and of the notes on
/// the person from before there were marks it is said that nobody knows, until they are written by hand.
#[test]
fn what_it_is_told_says_what_was_read_before_it_was_written() {
    const SAYS: &str = "(What follows was written down after something from outside the app was read:";
    const UNKNOWN: &str = "(Of what follows nobody knows of 1 of the notes on the person";
    let (mut room, asked) = learned();
    open(&mut room, "lamps");
    let marked = |room: &Room, path: &str, text: &str| {
        let place = (path, if path.starts_with("skills/") { crew_review::FILE } else { crew_review::MEMORY });
        let from = ["web_fetch https://page.example".to_string()];
        let marks = read_from::wrote(None, place, (None, Some(text)), &from, 1).expect("marked");
        put(room, &format!("ai/{path}"), text);
        put(room, &format!("ai/{}", read_from::path(path)), &read_from::write(&marks).expect("written"));
    };
    marked(&room, "guides/lamps.md", &format!("# Guide\n\n- {LAMPS}\n"));
    marked(&room, "decks/kites.md", "# Notes\n\n- Kites are kept out.\n");
    marked(&room, "MEMORY.md", "# Notes\n\n- Ask about ponds.\n");
    put(&room, "ai/USER.md", "# You\n\n- Plays lanterns.\n");
    let first = says(&mut room, &asked, "One");
    for words in [SAYS, LAMPS, "Ask about ponds.", "https://page.example", UNKNOWN] {
        assert!(first.contains(words), "{words} in {first}");
    }
    assert!(!first.contains("Kites are kept out."), "{first}");
    let second = says(&mut room, &asked, "Two");
    assert!(!second.contains(SAYS) && !second.contains(UNKNOWN), "{second}");
    let run = AiSession { guide_shown: Some("lamps".into()), ..AiSession::new("made") };
    let still = standing(&mut room, run);
    assert!(still.starts_with(&format!("\n\n{SAYS}")), "{still}");
}

/// Where what it was told could not be weighed nothing is asked, and the next message weighs it again.
#[test]
fn what_could_not_be_weighed_is_weighed_with_the_next_message() {
    let (mut room, asked) = learned();
    open(&mut room, "lamps");
    let write = r#"[{"n":1,"task":"root","role":"root","tool":"memory","resource":"guide:lamps","words":"","at":1,"path":"x.md","kind":"memory","added":["Kept."],"outside":["a made-up page"]}]"#;
    put(&room, "ai/crews/first/wrote.json", write);
    let held =
        AiSession { id: "held".into(), connection: Some("c".into()), system: "So.".into(), ..AiSession::new("made") };
    room.host.app.with(|ai: &mut AiState, _| ai.show(Some(held)));
    // Its own review is there and does not read.
    room.root.create_dir("ai/crews/held/wrote.json").expect("a folder");
    room.says("One");
    room.host.dispatch(Input::Tick);
    let running = |room: &Room| room.host.app.held::<AiState>().is_some_and(AiState::running);
    assert!(!running(&room) && asked.lock().expect("held").is_empty(), "nothing is asked");
    std::fs::remove_dir(room.root.file_path("ai/crews/held/wrote.json").expect("a path")).expect("out of the way");
    // As it is sent, before the summary that this small a model needs is made: that weighs what it says again.
    hands::say(&mut room.host.app, "Two");
    let kept = room.root.read("ai/crews/held/outside.json").expect("written");
    assert!(String::from_utf8(kept).expect("words").contains("a made-up page"));
}

/// What waits of a deleted conversation is found behind the panel's More, and decided there.
#[test]
fn what_waits_of_a_deleted_conversation_is_found_behind_more() {
    let (mut room, _) = learned();
    let write = r#"[{"n":1,"task":"root","role":"root","tool":"memory","resource":"guide:lamps","words":"","at":1,"path":"guides/lamps.md","kind":"memory","added":["Kept."],"outside":["a made-up page"]}]"#;
    put(&room, "ai/crews/first/wrote.json", write);
    put(&room, "ai/crews/first/log-1.jsonl", "{}");
    put(&room, "ai/sessions/first.json", r#"{"id":"first","title":"An old one","turns":[]}"#);
    room.host.app.update_settings(|s| s.ai.panel_open = true);
    hands::open_more(&mut room.host.app);
    for name in ["scope:2", "row:0", "delete", "really"] {
        crate::tools_tests::press(&mut room, &format!("ai:directory:{name}"));
    }
    crate::tools_tests::press(&mut room, "ai:crew:keep:1@first");
    room.until("it to be gone", |room| {
        // By its name in the folder over it: Windows lets nobody look at a folder on its way out, not even at where it stands.
        let there = room.root.list("ai/crews").is_ok_and(|names| names.iter().any(|name| name == "first"));
        let shown = room.host.lay_out()?.placed.press_at("ai:crew:keep:1@first").is_some();
        (!there && !shown).then_some(())
    });
    assert!(room.root.read("ai/crews/first/log-1.jsonl").is_err());
}
