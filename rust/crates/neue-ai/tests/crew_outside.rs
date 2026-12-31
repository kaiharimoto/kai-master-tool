//! What a task read from outside, and what this desk does not know of a conversation, as the files keep it; and a write decided
//! once, for good.

mod crew_room;

use std::sync::{Arc, Mutex};

use crew_room::{Room, call, held};
use neue_ai::crews::outside::Outside;
use neue_ai::crews::reviews::{Follows, Writer};
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, ToolResult};
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::taint;
use neue_core::ai::crew::unwatched::Unwatched::{Arrived, NotBegunHere};
use neue_core::ai::playbook::playbook::Playbook;

/// The window, and which writes it was told were taken back.
struct Told(Mutex<Vec<i32>>);

impl Follows for Told {
    fn playbook(&self, _: &Playbook) -> Result<(), String> {
        Ok(())
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }

    fn undone(&self, write: &CrewWrite) {
        held(&self.0).push(write.n);
    }
}

#[test]
fn a_write_is_decided_once_and_the_window_hears_of_an_undo() {
    let room = Room::new();
    let (reviews, told) = (room.crews.reviews(), Told(Mutex::default()));
    let note = |of: &str, text: &str| {
        let before = reviews.snapshot("memory", &[of.to_string()]).expect("read");
        let (file, _) = neue_core::ai::crew::review_targets::target("memory", of).expect("a file");
        room.put(&format!("../{file}"), text);
        let by = Writer { crew: "s", task: "t1", role: "worker" };
        reviews.wrote(by, ("memory", "Wrote a note"), &before, None, 7).expect("written down");
    };
    note("guide:d-1", "- One.\n");
    note("guide:d-2", "- Two.\n");
    let decided = Err("That write is decided already.".to_string());
    assert_eq!(reviews.keep("s", 1, ""), Ok(()));
    assert_eq!((reviews.keep("s", 1, "again"), reviews.undo("s", 1, &told, 9)), (decided.clone(), decided.clone()));
    assert_eq!(reviews.of("s")[0].why, "", "the first word stands");
    assert_eq!(reviews.undo("s", 2, &told, 9), Ok(()));
    assert_eq!((reviews.undo("s", 2, &told, 9), reviews.keep("s", 2, "")), (decided.clone(), decided));
    assert_eq!(*held(&told.0), [2]);
}

/// A record that is there and cannot be read is tainted for everyone, and never written over with less.
#[test]
fn a_record_that_cannot_be_read_is_read_as_the_worst() {
    let room = Room::new();
    let outside = room.crews.reviews().outside();
    let path = room.path("s/outside.json");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    std::fs::write(&path, [0xff, 0xfe, 0x00]).expect("written");
    assert_eq!(outside.of("s", "t1"), [taint::UNREADABLE]);
    outside.taint("s", "t1", &["web: a made-up page".to_string()]).expect("written");
    outside.arrived("s").expect("written");
    assert_eq!(outside.unknown_of("s"), [NotBegunHere, Arrived]);
    // Begun here in this run of the app, whatever its file has become.
    outside.begun_here("s").expect("written");
    assert_eq!(outside.unknown_of("s"), [Arrived]);
    assert_eq!(std::fs::read(path).expect("there"), [0xff, 0xfe, 0x00]);
}

/// A conversation that carries a summary of another carries what that one read and what is not known of it.
#[test]
fn a_fresh_start_carries_what_was_read_and_what_is_not_known() {
    let room = Room::new();
    let outside = room.crews.reviews().outside();
    outside.begun_here("from").expect("written");
    outside.taint("from", ROOT, &["web: a made-up page".to_string()]).expect("written");
    outside.arrived("from").expect("written");
    outside.begun_here("to").expect("written");
    outside.carry("from", "to").expect("written");
    assert_eq!(outside.of("to", ROOT), ["web: a made-up page"]);
    assert_eq!(outside.unknown_of("to"), [Arrived]);
    assert_eq!(outside.for_claude("to").len(), 2);
    // Said once, however often it is found out.
    room.put("odd/outside.json", r#"{"@unknown":["NOT_BEGUN_HERE","ARRIVED","ARRIVED","made up"]}"#);
    assert_eq!(outside.unknown_of("odd"), [NotBegunHere, Arrived]);
}

/// Those a sync brings, marked together: beside what each had read, and once however often they come.
#[test]
fn conversations_that_arrive_together_are_each_marked() {
    let room = Room::new();
    let outside = room.crews.reviews().outside();
    let ids: Vec<String> = ["read", "plain", "new", "broken"].map(String::from).to_vec();
    for id in &ids[..2] {
        outside.begun_here(id).expect("written");
    }
    outside.taint("read", ROOT, &["web: a made-up page".to_string()]).expect("written");
    let broken = room.path("broken/outside.json");
    room.put("broken/outside.json", "{ cut sh");
    outside.all_arrived(&ids).expect("written");
    // As a later run of the app reads them.
    let later = Outside::new(Arc::new(AiFiles::new(room.root.clone())));
    assert_eq!(later.of("read", ROOT), ["web: a made-up page"]);
    assert_eq!((later.unknown_of("read"), later.unknown_of("plain")), (vec![Arrived], vec![Arrived]));
    assert_eq!(later.unknown_of("new"), [NotBegunHere, Arrived]);
    assert_eq!(later.of("broken", ROOT), [taint::UNREADABLE]);
    assert_eq!(std::fs::read_to_string(broken).expect("there"), "{ cut sh");
    let text = std::fs::read_to_string(room.path("read/outside.json")).expect("there");
    later.all_arrived(&ids[..3]).expect("written");
    assert_eq!(std::fs::read_to_string(room.path("read/outside.json")).expect("there"), text);
}

/// A record another program holds is there and is not read: tainted for everyone, and never taken for none.
#[test]
fn a_record_held_by_another_program_is_tainted() {
    struct Locked(AiFiles);
    impl Files for Locked {
        fn read(&self, _: &str) -> Option<String> {
            None
        }

        fn write(&self, _: &str, _: Option<&str>) -> Result<(), String> {
            panic!("it writes over what it did not read")
        }

        fn size(&self, path: &str) -> Option<u64> {
            self.0.size(path)
        }

        fn list(&self, folder: &str) -> Vec<String> {
            self.0.list(folder)
        }
    }
    let room = Room::new();
    room.put("s/outside.json", "{}");
    let outside = Outside::new(Arc::new(Locked(AiFiles::new(room.root.clone()))));
    assert_eq!(outside.of("s", "t1"), [taint::UNREADABLE]);
    outside.taint("s", "t1", &["web: a made-up page".to_string()]).expect("written");
    assert!(outside.of("another", "t1").is_empty(), "where there is no record nothing was read");
}

/// What a crew's root has to show for its work: its own writes that went through, and its crew's that were not undone.
#[test]
fn work_done_is_what_landed() {
    let room = Room::new();
    let result = |id: &str, is_error: bool| {
        let mut result = ToolResult::new(id, "edit_deck", "x");
        result.is_error = is_error;
        Part::ToolResult(result)
    };
    let calls = vec![call("a", "edit_deck", &[]), call("b", "edit_deck", &[]), call("c", "get_deck", &[])];
    let session = AiSession {
        turns: vec![
            ChatTurn::new(Role::Assistant, calls, 1),
            ChatTurn::new(Role::User, vec![result("a", false), result("b", true)], 2),
        ],
        ..AiSession::new("s")
    };
    assert_eq!(room.crews.work_done(&session), 1, "one was refused, and one only looked");
    let (reviews, told) = (room.crews.reviews(), Told(Mutex::default()));
    let before = reviews.snapshot("memory", &["guide:d-1".to_string()]).expect("read");
    let (file, _) = neue_core::ai::crew::review_targets::target("memory", "guide:d-1").expect("a file");
    room.put(&format!("../{file}"), "- One.\n");
    let by = Writer { crew: "s", task: "t1", role: "worker" };
    reviews.wrote(by, ("memory", "Wrote a note"), &before, None, 7).expect("written down");
    assert_eq!(room.crews.work_done(&session), 2);
    reviews.undo("s", 1, &told, 9).expect("undone");
    assert_eq!(room.crews.work_done(&session), 1);
}

/// What is told of a conversation while its record does not read is not lost: it is known at once, and in the record as soon as
/// that reads again.
#[test]
fn what_is_told_meanwhile_waits_for_the_record() {
    let room = Room::new();
    let files: Arc<dyn Files> = Arc::new(AiFiles::new(room.root.clone()));
    let outside = Outside::new(files.clone());
    outside.begun_here("s").expect("written");
    let (path, aside) = (room.path("s/outside.json"), room.path("s/aside"));
    std::fs::rename(&path, &aside).expect("aside");
    std::fs::create_dir(&path).expect("in its place");
    let page = "web: a made-up page".to_string();
    outside.taint("s", "t1", std::slice::from_ref(&page)).expect("a quiet one");
    outside.arrived("s").expect("a quiet one");
    assert_eq!(outside.of("s", "t1"), [taint::UNREADABLE.to_string(), page.clone()]);
    assert_eq!(outside.unknown_of("s"), [Arrived]);
    std::fs::remove_dir(&path).expect("let go of");
    std::fs::rename(&aside, &path).expect("back");
    assert_eq!(outside.of("s", "t1"), std::slice::from_ref(&page));
    // Written down by that first look: another run of the app knows it.
    let later = Outside::new(files);
    assert_eq!((later.of("s", "t1"), later.unknown_of("s")), (vec![page], vec![Arrived]));
}

/// Everything forgotten while an agent is in the middle of a step, and a moment after a conversation was begun: neither puts a
/// record of itself back, with the pages it read in it (B1361). The agent stays the reader it is.
#[test]
fn what_is_forgotten_puts_no_record_back() {
    let room = Room::new();
    let outside = room.crews.reviews().outside();
    let page = |n: i32| format!("web: made-up page {n}");
    outside.begun_here("s-was").expect("written");
    outside.taint("s-was", "t1", &[page(1)]).expect("written");
    outside.mark_here("s-new");
    // Kept as conversations are: while its file is there it is not gone, whatever is being forgotten.
    for id in ["s-was", "s-new"] {
        room.put(&format!("../sessions/{id}.json"), "{}");
    }
    room.crews.reviews().forget(Vec::new());
    outside.taint("s-was", "t1", &[page(2)]).expect("remembered");
    outside.begun_here("s-new").expect("nothing to write");
    let record = std::fs::read_to_string(room.path("s-was/outside.json")).expect("still there");
    assert!(!record.contains(&page(2)) && !room.path("s-new").exists(), "nothing between the two steps: {record}");
    room.crews.forget();
    room.crews.settle();
    assert!(!room.path("s-was").exists());
    outside.taint("s-was", "t1", &[page(3)]).expect("remembered");
    outside.begun_here("s-new").expect("nothing to write");
    assert!(!room.path("s-was").exists() && !room.path("s-new").exists());
    assert_eq!(outside.of("s-was", "t1"), [page(1), page(2), page(3)]);
    outside.begun_here("s-after").expect("written");
    assert!(room.path("s-after/outside.json").exists(), "one begun after it has its own");
}

/// A record that is damaged says nothing of who read what, and so everybody in it had read outside: cut off anywhere, or with
/// a part in it that is no JSON, whichever task the part is under.
#[test]
fn a_damaged_record_is_read_as_tainted_for_all() {
    let room = Room::new();
    let all = r#"{"@desk":[],"t1":["https://reeds.example"],"t2":[]}"#;
    let says = |text: &str| {
        room.put("s/outside.json", text);
        let outside = Outside::new(Arc::new(AiFiles::new(room.root.clone())));
        ["t1", "t2", "root"].map(|task| outside.of("s", task))
    };
    assert_eq!(says(all), [vec!["https://reeds.example".to_string()], Vec::new(), Vec::new()], "as it is written");
    let unknown = vec![taint::UNREADABLE.to_string()];
    let tainted = |text: &str| {
        assert!(says(text).iter().all(|read| *read == unknown), "{text}: {:?}", says(text));
    };
    for end in 1..all.len() {
        tainted(&all[..end]);
    }
    for part in ["{1 2}", "[1 2]", "[1,,]", "{}", "null", "\"https://reeds.example\"", "[null]", "[[]]", "[{1 2}]"] {
        tainted(&format!(r#"{{"@desk":[],"t1":{part},"t2":[]}}"#));
        tainted(&format!(r#"{{"@desk":[],"t1":["https://reeds.example"],"t9":{part}}}"#));
    }
    for text in ["[]", "null", "7", "{} {}", "{t1:[]}", r#"{"t1":[] "t2":[]}"#] {
        tainted(text);
    }
}
