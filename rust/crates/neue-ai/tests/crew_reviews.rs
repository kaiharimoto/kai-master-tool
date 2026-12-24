//! The crews' review as it is written (`CrewReviews.kt`): what each write changed, by whom and after reading what; kept, undone
//! and settled, and never by itself where it rests on something from outside.

mod crew_room;

use crew_room::Room;
use neue_ai::crews::reviews::{BookWrite, Follows, Writer};
use neue_core::ai::code::{code_mounts, code_package, code_tools};
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::crew_review::{CrewWrite, KEPT, UNDONE};
use neue_core::ai::evidence::ledger::{self, Status};
use neue_core::ai::playbook::playbook::{self, Playbook};

const BOOK: &str = "../guides/d-1.book.json";

struct Saves<'a>(&'a Room);

impl Follows for Saves<'_> {
    fn playbook(&self, book: &Playbook) -> Result<(), String> {
        self.0.put(&format!("../playbooks/{}.json", book.deck_id), &playbook::write(book).expect("written"));
        Ok(())
    }

    /// Whoever held the book before this wrote a chapter of the person's to it.
    fn with_book(&self, deck: &str, step: &mut dyn FnMut()) {
        assert_eq!(deck, "d-1");
        self.0.put(BOOK, &chapters(&[("c-1", "Openings"), ("c-2", "Agent's"), ("c-3", "Person's")]));
        step();
    }

    fn undone(&self, _: &CrewWrite) {}
}

fn chapters(of: &[(&str, &str)]) -> String {
    let all: Vec<String> =
        of.iter().map(|(id, title)| format!(r#"{{"id":"{id}","title":"{title}","sections":[]}}"#)).collect();
    format!(r#"{{"title":"Made up","chapters":[{}]}}"#, all.join(","))
}

const WORKER: Writer<'static> = Writer { crew: "s", task: "t1", role: "worker" };

/// A memory file written as an agent's tool writes it, and the review told.
fn writes(room: &Room, by: Writer<'_>, resource: &str, text: &str) {
    let reviews = room.crews.reviews();
    let before = reviews.snapshot("memory", &[resource.to_string()]).expect("read");
    assert_eq!(before.len(), 1, "{resource} is reviewed");
    let (file, _) = neue_core::ai::crew::review_targets::target("memory", resource).expect("a file");
    room.put(&format!("../{file}"), text);
    reviews.wrote(by, ("memory", "Wrote a note"), &before, None, 7).expect("written down");
}

fn reads(room: &Room, resource: &str) -> Option<String> {
    let (file, _) = neue_core::ai::crew::review_targets::target("memory", resource).expect("a file");
    room.read(&format!("../{file}"))
}

#[test]
fn a_write_is_kept_with_its_undo_and_the_later_goes_first() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    writes(&room, WORKER, "guide:d-1", "- One.\n- Two.\n");
    writes(&room, Writer { task: ROOT, role: ROOT, ..WORKER }, "guide:d-1", "- One.\n- Two.\n- Three.\n");
    let all = reviews.of("s");
    assert_eq!(
        all.iter().map(|w| (w.n, w.task.as_str(), w.role.as_str())).collect::<Vec<_>>(),
        [(1, "t1", "worker"), (2, "root", "root")]
    );
    assert_eq!((all[1].added.len(), all[1].at, all[1].words.as_str()), (1, 7, "Wrote a note"));
    assert_eq!(reviews.waiting("s"), 2);
    let undo = |n: i32| reviews.undo("s", n, &Saves(&room), 9);
    assert!(undo(1).is_err_and(|why| why.contains("decide it first")));
    assert_eq!(undo(2), Ok(()));
    assert_eq!(undo(1), Ok(()));
    assert!(reads(&room, "guide:d-1").is_none_or(|text| !text.contains("One.")), "as it was before either");
    assert!(reviews.of("s").iter().all(|w| w.state == UNDONE));
    // A write that changed nothing is none.
    let before = reviews.snapshot("memory", &["guide:d-1".into(), "nothing:reviewed".into()]).expect("read");
    reviews.wrote(WORKER, ("memory", "x"), &before, None, 8).expect("written down");
    assert_eq!(reviews.of("s").len(), 2);
}

#[test]
fn what_rests_on_the_outside_waits_when_the_next_crew_begins() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    writes(&room, WORKER, "guide:d-1", "- Mine.\n");
    reviews.outside().taint("s", "t2", &["a made-up page".into()]).expect("written");
    let two = Writer { task: "t2", ..WORKER };
    writes(&room, two, "web:w-1", "- From outside.\n");
    reviews.settle("s").expect("written");
    let states: Vec<(String, bool)> = reviews.of("s").iter().map(|w| (w.state.clone(), w.pending())).collect();
    assert_eq!(states[0].0, KEPT);
    assert!(states[1].1, "never kept by a next run: {states:?}");
    assert_eq!(reviews.of("s")[1].outside, ["a made-up page"]);
    // Whoever reads the deck's knowledge while it waits has read it too; the one that wrote it already had.
    reviews.launder("s", "t3").expect("written");
    assert_eq!(reviews.outside().of("s", "t3"), ["a made-up page"]);
    assert_eq!(reviews.keep("s", 2, ""), Ok(()));
    reviews.launder("s", "t4").expect("written");
    assert!(reviews.outside().of("s", "t4").is_empty(), "kept, it is the person's");
}

/// Another's chapter written beside it is never put down to a writer: only what the call itself read and left.
#[test]
fn a_books_write_is_what_the_call_itself_left() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    let (file, kind) = neue_core::ai::crew::review_targets::target("reader_guide", "deck:d-1").expect("a file");
    let before = reviews.snapshot("reader_guide", &["deck:d-1".into()]).expect("read");
    room.put(&format!("../{file}"), "whatever stands there now");
    reviews.wrote(WORKER, ("reader_guide", "x"), &before, None, 7).expect("written down");
    reviews.wrote(WORKER, ("reader_guide", "x"), &before, Some(&BookWrite::default()), 7).expect("written down");
    assert!(reviews.of("s").is_empty(), "{kind}: it wrote nothing itself");
}

/// An undo reads the book again once it holds it: a chapter written while it waited stays.
#[test]
fn a_books_write_is_undone_over_the_book_as_it_is_once_held() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    let (file, _) = neue_core::ai::crew::review_targets::target("reader_guide", "deck:d-1").expect("a file");
    assert_eq!(format!("../{file}"), BOOK);
    let (was, is) = (chapters(&[("c-1", "Openings")]), chapters(&[("c-1", "Openings"), ("c-2", "Agent's")]));
    room.put(BOOK, &was);
    let before = reviews.snapshot("reader_guide", &["deck:d-1".into()]).expect("read");
    room.put(BOOK, &is);
    let wrote = BookWrite { before: Some(was), after: Some(is) };
    reviews.wrote(WORKER, ("reader_guide", "x"), &before, Some(&wrote), 7).expect("written down");
    assert_eq!(reviews.undo("s", 1, &Saves(&room), 9), Ok(()));
    let left = room.read(BOOK).expect("there");
    assert!(left.contains("Person's") && left.contains("Openings") && !left.contains("Agent's"), "{left}");
}

/// The code library's manifest put back: a number proved by the package that left use is no longer proved.
#[test]
fn a_package_out_of_use_again_takes_its_numbers_with_it() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    let package = r#"{"name":"odds","version":1,"kind":"instrument","summary":"x","main":"","tests":""}"#;
    let admitted = format!(
        r#"{{"{}":{{"gates":[{{"name":"checked a second way","ok":true,"words":"its number is held to the app's own"}}]}}}}"#,
        code_tools::hash(package)
    );
    let at = |path: &str| format!("../{path}");
    room.put(&at(&code_package::version("d-1", "odds", 1)), package);
    room.put(&at(&code_tools::admitted_path("d-1")), &admitted);
    let code = format!("odds@1#{}", code_mounts::short(package));
    let proven = format!(
        r#"[{{"entry":"One in three.","proofs":[{{"tool":"code_run","input":"{{}}","excerpt":"33%","at":1,"code":"{code}"}}],"status":"CHECKED"}}]"#
    );
    let kept = at(&ledger::path("d-1"));
    room.put(&kept, &proven);
    let status = || ledger::read(room.read(&kept).as_deref())[0].status;

    let before = reviews.snapshot("code_propose", &["brain:d-1".to_string()]).expect("read");
    room.put(&at(&code_package::manifest("d-1")), r#"{"inUse":{"odds":1}}"#);
    reviews.wrote(WORKER, ("code_propose", "Admitted odds@1"), &before, None, 7).expect("written down");
    let read = |path: &str| room.read(&at(path));
    assert_eq!(code_mounts::mounted("d-1", &read), [code]);
    assert_eq!((code_mounts::restaled("d-1", &read), status()), (None, Status::Checked));
    assert_eq!(reviews.undo("s", 1, &Saves(&room), 9), Ok(()));
    assert_eq!(status(), Status::Stale);
}
