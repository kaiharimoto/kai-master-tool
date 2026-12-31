//! Which conversations are read back by themselves once they are over, held to the crews' own records.

use std::sync::{Arc, Mutex};

use neue_core::ai::chat::{Activity, AiSession, ChatTurn, Context, Part, Role, SESSION_JSON, ToolUse};
use neue_core::ai::check::fact_check::{self, Check};
use neue_core::ai::crew::crew_log::{self, CrewEntry, PROFILE, ROOT, SPAWNED, SUPERVISOR};
use neue_core::ai::crew::schedules;
use neue_core::ai::crew::unwatched::Unwatched;
use neue_core::json::Object;
use neue_core::kotlinx;
use neue_core::sync::http::Http;
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_pages::ai::{AiState, hands};
use neue_pages::backups;
use neue_pages::desk::Input;
use neue_pages::sync::{self, Drive, Ways};
use neue_store::folder_place::FolderPlace;
use neue_store::secrets::Secrets;

use neue_ai::crews::outside::Outside;
use neue_ai::remote::ai_files::AiFiles;
use neue_pages::menus::Ask;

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

/// `session` left, and whether it is read back then, which is `want`: one after it that surely is has been asked about by then.
fn left(room: &mut Room, asked: &Mutex<Vec<String>>, session: &AiSession, want: bool, what: &str) {
    let after = talk(&format!("after-{}", session.id), Vec::new());
    for one in [session, &after] {
        kept(room, one);
        let shown = one.clone();
        room.host.app.with(|ai: &mut AiState, _| ai.show(Some(shown)));
        hands::new_chat(&mut room.host.app);
    }
    let of = |id: &str| asked.lock().expect("held").iter().any(|body| body.contains(&format!("Person: {id} 3.")));
    room.until("the one after it read back", |_| of(&after.id).then_some(()));
    if want {
        room.until(what, |_| of(&session.id).then_some(()));
    } else {
        // Its thread would have begun before the other's.
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!of(&session.id), "{what}");
    }
}

#[test]
fn a_conversation_that_read_from_outside_the_app_is_not_read_back_by_itself() {
    let (mut room, asked) = room();
    let reads = |room: &mut Room, session: &AiSession, want: bool, what: &str| left(room, &asked, session, want, what);
    reads(&mut room, &talk("plain", Vec::new()), true, "one that did not");
    // Its record says so.
    let marked = talk("marked", Vec::new());
    let page = ["web_fetch https://lantern.example/".to_string()];
    room.runs.crews().reviews().outside().taint(&marked.id, ROOT, &page).expect("written");
    reads(&mut room, &marked, false, "its record");
    // Its own turns do, where no record is kept: a tool of the app's, or the provider's own.
    let calls = |name: &str| {
        let (extra, extra_from) = (None, String::new());
        Part::ToolUse(ToolUse { id: "w".into(), name: name.into(), input: Object::default(), extra, extra_from })
    };
    let seen = |name: &str| Part::Activity(Activity { name: name.into(), summary: "lanterns".into(), is_error: false });
    reads(&mut room, &talk("tool", vec![calls("web_fetch")]), false, "a tool of the app's");
    reads(&mut room, &talk("web", vec![seen("web_search")]), false, "the provider's own");
    reads(&mut room, &talk("list", vec![seen("todo_write")]), true, "its own list");
    // A helper's report: its record says what that read, where this desk has watched it from its start.
    for tool in ["delegate", "consult", "agent_wait", "agent_inbox"] {
        let helped = |id: &str| talk(&format!("{tool}-{id}"), vec![calls(tool)]);
        let (here, came) = (helped("here"), helped("came"));
        for one in [&here, &came] {
            room.runs.crews().reviews().outside().begun_here(&one.id).expect("written");
        }
        room.runs.crews().reviews().outside().arrived(&came.id).expect("written");
        reads(&mut room, &here, true, &format!("{tool}, watched here"));
        reads(&mut room, &came, false, &format!("{tool}, arrived from another device"));
        reads(&mut room, &helped("nowhere"), false, &format!("{tool}, begun nobody knows where"));
        let on = AiSession { carried_from: Some(came.id.clone()), ..talk(&format!("{tool}-on"), Vec::new()) };
        reads(&mut room, &on, false, &format!("{tool}, carried on from"));
    }
    // A check that found it wrong, which may have read rulings.
    let put_right = |id: &str| {
        let of = Check { turn: 1, claims: Vec::new(), complete: true };
        talk(id, vec![Part::Context(Context { text: fact_check::correction(&of, false) })])
    };
    room.runs.crews().reviews().outside().begun_here("right").expect("written");
    reads(&mut room, &put_right("right"), true, "put right, watched here");
    reads(&mut room, &put_right("right-x"), false, "put right, begun nobody knows where");
    // Its record cannot be read.
    put(&room, "ai/crews/unread/outside.json", "{ cut sh");
    reads(&mut room, &talk("unread", Vec::new()), false, "a record that does not read");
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
    reads(&mut room, &profiled, false, "a profile");
    reads(&mut room, &cut, false, "a log that does not read");
    reads(&mut room, &scouts, true, "scouts");
    reads(&mut room, &talk("swarm-x", Vec::new()), false, "a swarm's");
    // A scheduled run gone on with on another device: its report is all it holds of what was read, and nothing is on record here.
    let mut run = talk("run", Vec::new());
    run.turns
        .insert(1, ChatTurn { by: schedules::BY.to_string(), ..ChatTurn::user("Count them.", None, 0, Vec::new()) });
    reads(&mut room, &run, false, "a scheduled run's");
    room.runs.crews().reviews().outside().begun_here("run-here").expect("written");
    reads(&mut room, &AiSession { id: "run-here".into(), ..run }, false, "a scheduled run's, watched here");
    // It carries on from one that did, or that is not there to say.
    let from = |id: &str, from: &str| AiSession { carried_from: Some(from.into()), ..talk(id, Vec::new()) };
    reads(&mut room, &from("next", "tool"), false, "carried on from it");
    reads(&mut room, &from("later", "next"), false, "and on from that");
    reads(&mut room, &from("lost", "not-there"), false, "carried on from one that is gone");
    reads(&mut room, &from("fine", "plain"), true, "carried on from one that did not");
}

/// A folder of the computer's, and no other place.
struct Folder;

impl Ways for Folder {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(FolderPlace::new(std::path::Path::new(folder)).of(device)))
    }
    fn folder_label(&self, folder: &str) -> String {
        folder.to_string()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Err("Nobody asks.".into())
    }
    fn drive(&self) -> Option<Drive> {
        None
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        Err(SyncError::said("Nobody asks."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("r".repeat(length))
    }
}

/// A conversation begun here, gone on with on another device and brought back by a sync: what was read there is not known here.
#[test]
fn a_conversation_that_a_sync_brings_back_is_no_longer_wholly_known() {
    let place = tempfile::tempdir().expect("a folder");
    let syncs = |room: &mut Room| {
        let folder = place.path().display().to_string();
        room.host.app.update_settings(|p| {
            p.sync.service = "folder".into();
            p.sync.folder = Some(folder);
            p.sync.auto = true;
        });
        let secrets = Secrets::new(room.root.clone(), None);
        sync::reached_by(&mut room.host.app, Arc::new(Folder), secrets);
    };
    let there = |room: &Room, words: &str| {
        let text = room.root.read("ai/sessions/lantern.json").ok();
        text.is_some_and(|text| String::from_utf8_lossy(&text).contains(words)).then_some(())
    };
    let ((mut desk, _), (mut other, _)) = (room(), room());
    kept(&desk, &talk("lantern", Vec::new()));
    let outside = |room: &Room| room.runs.crews().reviews().outside().unknown_of("lantern");
    desk.runs.crews().reviews().outside().begun_here("lantern").expect("written");
    syncs(&mut desk);
    syncs(&mut other);
    // Each window goes on while the other is waited for.
    let turn = |room: &mut Room| {
        sync::sync_now(&mut room.host.app);
        // As the window does when a thread of its own wakes it.
        sync::follow(&mut room.host.app);
        room.host.dispatch(Input::Tick);
    };
    other.until("it came", |room| {
        turn(&mut desk);
        turn(room);
        there(room, "lantern 3.")
    });
    assert_eq!(outside(&desk), []);
    let alone = |room: &Room| room.runs.crews().reviews().is_known("lantern");
    assert!(alone(&desk), "what is proven in it goes in by itself");
    let words = Part::Activity(Activity { name: "web_fetch".into(), summary: "gone on".into(), is_error: false });
    kept(&other, &talk("lantern", vec![words]));
    desk.until("it came back", |room| {
        turn(&mut other);
        turn(room);
        there(room, "gone on")
    });
    assert_eq!(outside(&desk), [Unwatched::Arrived]);
    assert!(!alone(&desk), "and from now on the person is asked");
}

/// A backup of everything of `room`, made by the device called `device`.
fn backed_up(room: &mut Room, device: &str) -> Vec<u8> {
    room.host.app.device = device.into();
    backups::at_once(&mut room.host.app, neue_pages::library::now);
    backups::export(&mut room.host.app);
    let made = std::mem::take(&mut room.host.app.asked).into_iter().find_map(|asked| match asked {
        Ask::KeepDocument { bytes, .. } => Some(bytes),
        _ => None,
    });
    made.expect("made")
}

/// What `room`, called `desk`, does not know of the conversations `ids` once `bytes` are restored there.
fn restored(room: &mut Room, bytes: &[u8], ids: &[&str]) -> Vec<Vec<Unwatched>> {
    room.host.app.device = "desk".into();
    backups::at_once(&mut room.host.app, neue_pages::library::now);
    backups::restore(&mut room.host.app, "one.nmtbackup".into(), bytes.to_vec());
    for id in ids {
        assert!(room.root.read(&format!("ai/sessions/{id}.json")).is_ok(), "{id} is here");
    }
    // As a later run of the app reads them.
    let later = Outside::new(Arc::new(AiFiles::new(room.root.clone())));
    ids.iter().map(|id| later.unknown_of(id)).collect()
}

/// `more` said in `session` after what it says.
fn gone_on(session: &AiSession, more: &str) -> AiSession {
    let mut session = session.clone();
    session.turns.push(ChatTurn::user(more, None, 0, Vec::new()));
    session
}

/// What was read in a conversation that another device's backup brings is not known here, as of one a sync brings. One of this device's
/// own backups marks nothing.
#[test]
fn a_conversation_from_another_devices_backup_is_no_longer_wholly_known() {
    let begun = |id: &str| talk(id, Vec::new());
    let ids = ["same", "older", "on", "new"];
    // Another device has them too: one as it is here, one as it was, one gone on with there, and one that never was here.
    let (mut other, _) = room();
    for one in [begun("same"), begun("older"), gone_on(&begun("on"), "there"), begun("new")] {
        kept(&other, &one);
    }
    let not_known = [vec![], vec![], vec![Unwatched::Arrived], vec![Unwatched::NotBegunHere, Unwatched::Arrived]];
    // One that does not say whose it is is taken as another's: so is one of a device with no name.
    for from in ["elsewhere", "", "This computer"] {
        let bytes = backed_up(&mut other, from);
        let (mut desk, _) = room();
        for one in [begun("same"), gone_on(&begun("older"), "here"), begun("on")] {
            desk.runs.crews().reviews().outside().begun_here(&one.id).expect("written");
            kept(&desk, &one);
        }
        assert_eq!(restored(&mut desk, &bytes, &ids), not_known, "from {from:?}");
    }
    // Its own, whatever it says of them; one it has no record of was not known before either.
    let own = backed_up(&mut other, "desk");
    let (mut desk, _) = room();
    for id in ["same", "older", "on"] {
        desk.runs.crews().reviews().outside().begun_here(id).expect("written");
    }
    kept(&desk, &begun("on"));
    assert_eq!(restored(&mut desk, &own, &ids), [vec![], vec![], vec![], vec![Unwatched::NotBegunHere]]);
}

/// Nothing passes for an older copy that says anything else to a model.
#[test]
fn a_conversation_with_other_words_is_no_older_copy() {
    let (mut other, _) = room();
    let begun = talk("one", Vec::new());
    let more = gone_on(&gone_on(&begun, "a"), "b");
    let others = [
        ("a turn put in another's place", gone_on(&begun, "c")),
        ("a summary", AiSession { summary: "what was said".into(), ..begun.clone() }),
        ("other instructions", AiSession { system: "be brief".into(), ..begun.clone() }),
        ("carried on from another", AiSession { carried_from: Some("two".into()), ..begun.clone() }),
    ];
    for (what, came) in others {
        kept(&other, &came);
        let bytes = backed_up(&mut other, "elsewhere");
        let (mut desk, _) = room();
        desk.runs.crews().reviews().outside().begun_here("one").expect("written");
        kept(&desk, &more);
        assert_eq!(restored(&mut desk, &bytes, &["one"]), [[Unwatched::Arrived]], "{what}");
    }
}

/// Where it cannot be noted, the conversation stays as it is here, and the rest of the backup comes back.
#[test]
fn a_conversation_that_cannot_be_marked_is_not_put_in_its_place() {
    let (mut other, _) = room();
    let begun = talk("one", Vec::new());
    kept(&other, &gone_on(&begun, "there"));
    put(&other, "ai/MEMORY.md", "- a word");
    let bytes = backed_up(&mut other, "elsewhere");
    let (mut desk, _) = room();
    kept(&desk, &begun);
    let was = desk.root.read("ai/sessions/one.json").expect("there");
    // A file stands where its record's folder would.
    put(&desk, "ai/crews/one", "in the way");
    restored(&mut desk, &bytes, &["one"]);
    assert_eq!(desk.root.read("ai/sessions/one.json").expect("there"), was);
    assert_eq!(desk.root.read("ai/MEMORY.md").expect("back"), b"- a word");
    let said = desk.host.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
    assert!(said.contains("One file could not be written, and was left out (one.json)"), "{said}");
}

/// A backup of everything of `room`, made by the device called `device`.
fn backed_up(room: &mut Room, device: &str) -> Vec<u8> {
    room.host.app.device = device.into();
    backups::at_once(&mut room.host.app, neue_pages::library::now);
    backups::export(&mut room.host.app);
    let made = std::mem::take(&mut room.host.app.asked).into_iter().find_map(|asked| match asked {
        Ask::KeepDocument { bytes, .. } => Some(bytes),
        _ => None,
    });
    made.expect("made")
}

/// What `room`, called `desk`, does not know of the conversations `ids` once `bytes` are restored there.
fn restored(room: &mut Room, bytes: &[u8], ids: &[&str]) -> Vec<Vec<Unwatched>> {
    room.host.app.device = "desk".into();
    backups::at_once(&mut room.host.app, neue_pages::library::now);
    backups::restore(&mut room.host.app, "one.nmtbackup".into(), bytes.to_vec());
    for id in ids {
        assert!(room.root.read(&format!("ai/sessions/{id}.json")).is_ok(), "{id} is here");
    }
    // As a later run of the app reads them.
    let later = Outside::new(Arc::new(AiFiles::new(room.root.clone())));
    ids.iter().map(|id| later.unknown_of(id)).collect()
}

/// `more` said in `session` after what it says.
fn gone_on(session: &AiSession, more: &str) -> AiSession {
    let mut session = session.clone();
    session.turns.push(ChatTurn::user(more, None, 0, Vec::new()));
    session
}

/// What was read in a conversation that another device's backup brings is not known here, as of one a sync brings. One of this device's
/// own backups marks nothing.
#[test]
fn a_conversation_from_another_devices_backup_is_no_longer_wholly_known() {
    let begun = |id: &str| talk(id, Vec::new());
    let ids = ["same", "older", "on", "new"];
    // Another device has them too: one as it is here, one as it was, one gone on with there, and one that never was here.
    let (mut other, _) = room();
    for one in [begun("same"), begun("older"), gone_on(&begun("on"), "there"), begun("new")] {
        kept(&other, &one);
    }
    let not_known = [vec![], vec![], vec![Unwatched::Arrived], vec![Unwatched::NotBegunHere, Unwatched::Arrived]];
    // One that does not say whose it is is taken as another's: so is one of a device with no name.
    for from in ["elsewhere", "", "This computer"] {
        let bytes = backed_up(&mut other, from);
        let (mut desk, _) = room();
        for one in [begun("same"), gone_on(&begun("older"), "here"), begun("on")] {
            desk.runs.crews().reviews().outside().begun_here(&one.id).expect("written");
            kept(&desk, &one);
        }
        assert_eq!(restored(&mut desk, &bytes, &ids), not_known, "from {from:?}");
    }
    // Its own, whatever it says of them; one it has no record of was not known before either.
    let own = backed_up(&mut other, "desk");
    let (mut desk, _) = room();
    for id in ["same", "older", "on"] {
        desk.runs.crews().reviews().outside().begun_here(id).expect("written");
    }
    kept(&desk, &begun("on"));
    assert_eq!(restored(&mut desk, &own, &ids), [vec![], vec![], vec![], vec![Unwatched::NotBegunHere]]);
}

/// Nothing passes for an older copy that says anything else to a model.
#[test]
fn a_conversation_with_other_words_is_no_older_copy() {
    let (mut other, _) = room();
    let begun = talk("one", Vec::new());
    let more = gone_on(&gone_on(&begun, "a"), "b");
    let others = [
        ("a turn put in another's place", gone_on(&begun, "c")),
        ("a summary", AiSession { summary: "what was said".into(), ..begun.clone() }),
        ("other instructions", AiSession { system: "be brief".into(), ..begun.clone() }),
        ("carried on from another", AiSession { carried_from: Some("two".into()), ..begun.clone() }),
    ];
    for (what, came) in others {
        kept(&other, &came);
        let bytes = backed_up(&mut other, "elsewhere");
        let (mut desk, _) = room();
        desk.runs.crews().reviews().outside().begun_here("one").expect("written");
        kept(&desk, &more);
        assert_eq!(restored(&mut desk, &bytes, &["one"]), [[Unwatched::Arrived]], "{what}");
    }
}

/// Where it cannot be noted, the conversation stays as it is here, and the rest of the backup comes back.
#[test]
fn a_conversation_that_cannot_be_marked_is_not_put_in_its_place() {
    let (mut other, _) = room();
    let begun = talk("one", Vec::new());
    kept(&other, &gone_on(&begun, "there"));
    put(&other, "ai/MEMORY.md", "- a word");
    let bytes = backed_up(&mut other, "elsewhere");
    let (mut desk, _) = room();
    kept(&desk, &begun);
    let was = desk.root.read("ai/sessions/one.json").expect("there");
    // A file stands where its record's folder would.
    put(&desk, "ai/crews/one", "in the way");
    restored(&mut desk, &bytes, &["one"]);
    assert_eq!(desk.root.read("ai/sessions/one.json").expect("there"), was);
    assert_eq!(desk.root.read("ai/MEMORY.md").expect("back"), b"- a word");
    let said = desk.host.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
    assert!(said.contains("One file could not be written, and was left out (one.json)"), "{said}");
}
