//! Which conversations are read back by themselves once they are over, held to the crews' own records.

use std::sync::{Arc, Mutex};

use neue_core::ai::chat::{Activity, AiSession, ChatTurn, Part, Role, SESSION_JSON, ToolUse};
use neue_core::ai::crew::crew_log::{self, CrewEntry, PROFILE, ROOT, SPAWNED, SUPERVISOR};
use neue_core::json::Object;
use neue_core::kotlinx;
use neue_pages::ai::{AiState, hands};

use crate::crews::tests::{Room, Says};

fn room() -> (Room, Arc<Mutex<Vec<String>>>) {
    Room::new(|_| Says::Words("done"))
}

/// A conversation of four messages, `more` after them.
fn talk(id: &str, more: Vec<Part>) -> AiSession {
    let mut session = AiSession { connection: Some("c".into()), ..AiSession::new(id) };
    for n in 0..4 {
        session.turns.push(ChatTurn::user(&format!("{id} {n}."), None, 0, Vec::new()));
    }
    session.turns.push(ChatTurn::new(Role::Assistant, more, 0));
    session
}

fn kept(room: &Room, session: &AiSession) {
    let text = kotlinx::encode(session, &SESSION_JSON).expect("written");
    room.root.create_dir("ai/sessions").expect("a folder");
    room.root.write(&format!("ai/sessions/{}.json", session.id), text.as_bytes()).expect("written");
}

fn put(room: &Room, path: &str, text: &str) {
    room.root.create_dir(path.rsplit_once('/').expect("in a folder").0).expect("a folder");
    room.root.write(path, text.as_bytes()).expect("written");
}

/// Whether `session` is read back once it is left: one after it that surely is has been asked about by then.
fn read_back(room: &mut Room, asked: &Mutex<Vec<String>>, session: &AiSession) -> bool {
    let after = talk(&format!("after-{}", session.id), Vec::new());
    for one in [session, &after] {
        kept(room, one);
        let shown = one.clone();
        room.host.app.with(|ai: &mut AiState, _| ai.show(Some(shown)));
        hands::new_chat(&mut room.host.app);
    }
    let of = |id: &str| asked.lock().expect("held").iter().any(|body| body.contains(&format!("Person: {id} 3.")));
    room.until("the one after it read back", |_| of(&after.id).then_some(()));
    of(&session.id)
}

#[test]
fn a_conversation_that_read_from_outside_the_app_is_not_read_back_by_itself() {
    let (mut room, asked) = room();
    let reads = |room: &mut Room, session: &AiSession| read_back(room, &asked, session);
    assert!(reads(&mut room, &talk("plain", Vec::new())), "one that did not");
    // Its record says so.
    let marked = talk("marked", Vec::new());
    let page = ["web_fetch https://lantern.example/".to_string()];
    room.runs.crews().reviews().outside().taint(&marked.id, ROOT, &page).expect("written");
    assert!(!reads(&mut room, &marked), "its record");
    // Its own turns do, where no record is kept: a tool of the app's, or the provider's own.
    let call = || {
        let (extra, extra_from) = (None, String::new());
        Part::ToolUse(ToolUse { id: "w".into(), name: "web_fetch".into(), input: Object::default(), extra, extra_from })
    };
    let seen = |name: &str| Part::Activity(Activity { name: name.into(), summary: "lanterns".into(), is_error: false });
    assert!(!reads(&mut room, &talk("tool", vec![call()])), "a tool of the app's");
    assert!(!reads(&mut room, &talk("web", vec![seen("web_search")])), "the provider's own");
    assert!(reads(&mut room, &talk("list", vec![seen("todo_write")])), "its own list");
    // Its record cannot be read.
    put(&room, "ai/crews/unread/outside.json", "{ cut sh");
    assert!(!reads(&mut room, &talk("unread", Vec::new())), "a record that does not read");
    // A crew of it ran under a profile, in an earlier run of the app; the panel's own scouts are no such crew.
    let line = |from: &str, kind: &str| crew_log::line(&CrewEntry::new(1, from, kind)).expect("a line") + "\n";
    let ran = |room: &Room, id: &str, first: &str| {
        put(room, &format!("ai/crews/{id}/{}", crew_log::file(1)), first);
        put(room, &format!("ai/crews/{id}/{}", crew_log::file(2)), &line(ROOT, SPAWNED));
        talk(id, Vec::new())
    };
    let (profiled, cut, scouts) = (
        ran(&room, "profiled", &line(SUPERVISOR, PROFILE)),
        ran(&room, "cut", "{ cut sh\n"),
        ran(&room, "scouts", &line(ROOT, SPAWNED)),
    );
    assert!(!reads(&mut room, &profiled), "a profile");
    assert!(!reads(&mut room, &cut), "a log that does not read");
    assert!(reads(&mut room, &scouts), "scouts");
    assert!(!reads(&mut room, &talk("swarm-x", Vec::new())), "a swarm's");
    // It carries on from one that did, or that is not there to say.
    let from = |id: &str, from: &str| AiSession { carried_from: Some(from.into()), ..talk(id, Vec::new()) };
    assert!(!reads(&mut room, &from("next", "tool")), "carried on from it");
    assert!(!reads(&mut room, &from("later", "next")), "and on from that");
    assert!(!reads(&mut room, &from("lost", "not-there")), "carried on from one that is gone");
    assert!(reads(&mut room, &from("fine", "plain")), "carried on from one that did not");
}
