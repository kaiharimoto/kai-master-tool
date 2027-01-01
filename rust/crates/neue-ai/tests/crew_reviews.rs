//! The crews' review as it is written (`CrewReviews.kt`): what each write changed, by whom and after reading what; kept, undone
//! and settled, and never by itself where it rests on something from outside.

mod crew_room;

use crew_room::Room;
use neue_ai::crews::reviews::{BookWrite, Follows, Writer};
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::crew_review::{CrewWrite, KEPT, PENDING, UNDONE};
use neue_core::ai::crew::knowledge_reach::{KnowledgeReach, unreadable_waiting};
use neue_core::ai::playbook::playbook::{self, Playbook};
use neue_core::ai::questions::asking::{self, Ask, Held, Here};
use neue_core::ai::questions::tray::{self, Asker, Deed, Tray, WROTE};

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
    let nothing = KnowledgeReach::default();
    // Whoever reads the deck's knowledge while it waits has read it too; the one that wrote it already had.
    reviews.launder("s", "t3", &nothing).expect("written");
    assert_eq!(reviews.outside().of("s", "t3"), ["a made-up page"]);
    assert_eq!(reviews.keep("s", 2, ""), Ok(()));
    reviews.launder("s", "t4", &nothing).expect("written");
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

/// It waits for whoever reads it in whichever conversation, and what that one writes waits as it does.
#[test]
fn what_waits_is_read_as_its_writer_read_it_in_any_conversation() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    let page = ["a made-up page".to_string()];
    reviews.outside().taint("s", "t1", &page).expect("written");
    writes(&room, WORKER, "guide:d-1", "- The lanterns go last.\n");
    let guide = |deck: &str| KnowledgeReach::named([format!("guide:{deck}")]);
    let of = |conversation: &str| reviews.outside().of(conversation, ROOT);
    let told = reviews.launder("next", ROOT, &guide("d-1")).expect("written");
    assert!(told.contains("waits for the person's Keep") && told.contains(&page[0]), "{told}");
    assert!(told.contains("guide \u{201c}The lanterns go last.\u{201d}"), "{told}");
    assert_eq!(of("next"), page);
    // Another deck's guide, or this deck's notes, is not it.
    assert_eq!(reviews.launder("other", ROOT, &guide("d-2")), Ok(String::new()));
    assert_eq!(reviews.launder("other", ROOT, &KnowledgeReach::named(["notes:d-1".into()])), Ok(String::new()));
    assert!(of("other").is_empty());
    // What the reader writes waits too, and is read so in its turn.
    let next = Writer { crew: "next", task: ROOT, role: ROOT };
    writes(&room, next, "web:w-1", "- Lanterns last.\n");
    reviews.settle("next").expect("written");
    assert!(reviews.of("next")[0].pending());
    assert_eq!(reviews.keep("s", 1, ""), Ok(()));
    reviews.launder("third", ROOT, &KnowledgeReach::named(["web:w-1".into()])).expect("written");
    assert_eq!(of("third"), page);
    // Decided, each is read as any other.
    assert_eq!(reviews.launder("late", ROOT, &guide("d-1")), Ok(String::new()));
    assert_eq!(reviews.undo("next", 1, &Saves(&room), 9), Ok(()));
    assert_eq!(reviews.launder("late", ROOT, &KnowledgeReach::named(["web:w-1".into()])), Ok(String::new()));
    assert!(of("late").is_empty());
}

/// What waits on another device, by the list of questions alone: it adds to what this device knows, and takes nothing away from it, whatever
/// becomes of the question.
#[test]
fn a_question_of_another_device_only_adds() {
    const LIST: &str = "../questions/d-1.json";
    let page = "a page read elsewhere".to_string();
    let asked = |of: &str| {
        let deed = Deed {
            kind: WROTE.into(),
            of: of.into(),
            data: r#"{"desk":"x","resource":"guide:d-1","added":["The lanterns go last."]}"#.into(),
            key: of.into(),
            was: String::new(),
            deck: String::new(),
        };
        let ask = Ask {
            claim: format!("What {of} wrote is right"),
            why: "It did not say.".into(),
            pro: Vec::new(),
            con: Vec::new(),
            changes: "No takes it out again.".into(),
            does: Some(deed),
            by: Asker { who: "crew".into(), run: of.into(), task: "t1".into() },
            outside: vec![page.clone()],
            unlike: String::new(),
        };
        let Held::New(tray, id) = asking::hold(&Tray::of("d-1"), &ask, 5) else { panic!("held") };
        (tray, id)
    };
    let here = Here { now: 9, on: "elsewhere", via: "desk" };
    let answered = |(tray, id): &(Tray, String), yes: bool| {
        let print = tray.get(id).expect("there").print();
        asking::answer(tray, id, &print, yes, "", &here).expect("taken")
    };
    let guide = KnowledgeReach::named(["guide:d-1".to_string()]);
    let (theirs, own) = (asked("elsewhere/1"), asked("s/1"));
    let texts = |of: &(Tray, String)| {
        let yes = answered(of, true);
        let all = [of.0.clone(), yes, answered(of, false), asking::drop(&of.0, &of.1, "Decided.", 9)];
        let all = all.map(|tray| Some(tray::encode(&tray).expect("written")));
        [all.to_vec(), vec![None, Some("{\"questions\":".into())]].concat()
    };
    // Nothing waits here: an open question, or a no that is not carried out yet, and no other.
    for (text, adds) in texts(&theirs).into_iter().zip([true, false, true, false, false, false]) {
        let room = Room::new();
        room.put("../guides/d-1.md", "- The lanterns go last.\n- Another.\n");
        let _ = text.map(|text| room.put(LIST, &text));
        let reviews = room.crews.reviews();
        let told = reviews.launder("next", ROOT, &guide).expect("written");
        assert_eq!(reviews.outside().of("next", ROOT) == [page.clone()], adds, "{told}");
        assert_eq!(told.contains("guide \u{201c}The lanterns go last.\u{201d}"), adds, "{told}");
        assert!(!told.contains("Another"), "{told}");
    }
    // It waits here: so it does whatever is said of that question, or of another.
    for text in texts(&own).into_iter().chain(texts(&theirs)) {
        let room = Room::new();
        let reviews = room.crews.reviews();
        reviews.outside().taint("s", "t1", &["a made-up page".into()]).expect("written");
        writes(&room, WORKER, "guide:d-1", "- The lanterns go last.\n");
        let _ = text.map(|text| room.put(LIST, &text));
        reviews.launder("next", ROOT, &guide).expect("written");
        assert_eq!(reviews.outside().of("next", ROOT)[0], "a made-up page");
    }
    // Kept here, by this device's own record, which is newer than a list not yet brought up to it; and changed here since.
    let room = Room::new();
    let reviews = room.crews.reviews();
    reviews.outside().taint("s", "t1", &["a made-up page".into()]).expect("written");
    writes(&room, WORKER, "guide:d-1", "- The lanterns go last.\n");
    room.put(LIST, &tray::encode(&own.0).expect("written"));
    assert_eq!(reviews.keep("s", 1, ""), Ok(()));
    assert_eq!(reviews.launder("next", ROOT, &guide), Ok(String::new()));
    room.put(LIST, &tray::encode(&theirs.0).expect("written"));
    room.put("../guides/d-1.md", "- The lanterns go last, says the person.\n");
    assert_eq!(reviews.launder("next", ROOT, &guide), Ok(String::new()));
}

/// A record that says nothing that can be read is not one of nothing waiting.
#[test]
fn a_torn_record_is_a_source_of_its_own() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    writes(&room, WORKER, "guide:d-1", "- Mine.\n");
    room.put("s/wrote.json", "[{\"n\":1,");
    let told = reviews.launder("next", ROOT, &KnowledgeReach::named(["guide:d-1".into()])).expect("written");
    assert!(told.contains(&unreadable_waiting("s")), "{told}");
    assert_eq!(reviews.outside().of("next", ROOT), [unreadable_waiting("s")]);
}

/// Nor is it one of no writes: neither the next write nor a decision is written over it, or what waits for the person would be
/// gone from the list (B416).
#[test]
fn a_torn_record_is_never_written_over() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    writes(&room, WORKER, "guide:d-1", "- Mine.\n");
    for torn in ["[{\"n\":1,", "{\"version\":9}"] {
        room.put("s/wrote.json", torn);
        let before = reviews.snapshot("memory", &["guide:d-1".into()]).expect("read");
        room.put("../guides/d-1.md", "- Mine.\n- Later.\n");
        let refused = |did: Result<(), String>| did.is_err_and(|why| why.contains("cannot read what it says"));
        assert!(refused(reviews.wrote(WORKER, ("memory", "Wrote a note"), &before, None, 8)));
        assert!(refused(reviews.keep("s", 1, "")) && refused(reviews.settle("s")));
        assert!(refused(reviews.undo("s", 1, &Saves(&room), 9)));
        assert_eq!(room.read("s/wrote.json").as_deref(), Some(torn));
        room.put("../guides/d-1.md", "- Mine.\n");
    }
}

/// Deleting the conversation takes all of its crew's away but the writes that wait, and those with the last of them decided.
#[test]
fn a_deleted_conversations_writes_wait_still() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    let names = |of: &str| {
        let mut names: Vec<String> = std::fs::read_dir(room.path(of))
            .map(|all| all.map(|one| one.expect("one").file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        names.sort();
        names
    };
    writes(&room, WORKER, "guide:d-1", "- Mine.\n");
    reviews.outside().taint("s", "t1", &["a made-up page".into()]).expect("written");
    writes(&room, WORKER, "web:w-1", "- Theirs.\n");
    for of in ["s/log-1.jsonl", "s/t1/transcript.json", "../sessions/s.json"] {
        room.put(of, "{}");
    }
    assert!(reviews.left_behind().is_empty(), "it is there to be opened");
    std::fs::remove_file(room.path("../sessions/s.json")).expect("deleted");
    reviews.gone("s").expect("written");
    assert_eq!(names("s"), ["deleted.json", "wrote.json"]);
    let left = reviews.left_behind();
    assert_eq!((left.len(), left[0].0.as_str(), left[0].1.len(), left[0].1[0].n), (1, "s", 1, 2));
    let told = reviews.launder("late", ROOT, &KnowledgeReach::named(["web:w-1".into()])).expect("written");
    assert!(told.contains("a made-up page"), "{told}");
    assert_eq!(reviews.undo("s", 2, &Saves(&room), 9), Ok(()));
    assert!(!room.path("s").exists() && reviews.left_behind().is_empty());
    assert!(!reads(&room, "web:w-1").unwrap_or_default().contains("Theirs"), "undone as any other");
    // One with nothing waiting goes whole, and one that does not read is left as it is.
    room.put("none/wrote.json", "[]");
    room.put("torn/wrote.json", "[{");
    for of in ["none", "torn"] {
        reviews.gone(of).expect("written");
    }
    assert!(!room.path("none").exists());
    assert_eq!(room.read("torn/wrote.json").as_deref(), Some("[{"));
}

/// An agent in the middle of a step when its conversation is deleted writes as the reader it is, and begins no record again.
#[test]
fn an_agent_of_a_deleted_conversation_is_the_reader_it_was() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    let page = ["a made-up page".to_string()];
    reviews.outside().taint("s", "t1", &page).expect("written");
    room.put("torn/outside.json", "{");
    for of in ["s", "torn"] {
        reviews.gone(of).expect("written");
        assert!(!room.path(of).exists());
    }
    assert_eq!(reviews.outside().of("s", "t1"), page);
    assert!(!reviews.outside().of("torn", "t9").is_empty(), "nobody knows what it read");
    // One that had read nothing leaves nothing behind.
    writes(&room, Writer { task: "t2", ..WORKER }, "notes:d-1", "- Plain.\n");
    assert!(!room.path("s").exists());
    writes(&room, WORKER, "guide:d-1", "- Mine.\n");
    assert_eq!(reviews.left_behind()[0].1[0].outside, page);
    let told = reviews.launder("late", ROOT, &KnowledgeReach::named(["guide:d-1".into()])).expect("written");
    assert!(told.contains("a made-up page"), "{told}");
    // The last of it decided while it works still.
    assert_eq!(reviews.undo("s", 1, &Saves(&room), 9), Ok(()));
    assert!(!room.path("s").exists());
    reviews.outside().taint("s", "t1", &["another page".into()]).expect("held");
    assert!(!room.path("s").exists());
    writes(&room, WORKER, "guide:d-1", "- Again.\n");
    assert_eq!(reviews.of("s")[0].outside, ["a made-up page", "another page"]);
    assert!(room.path("s/deleted.json").exists(), "the next run of the app knows it as deleted");
}

/// A conversation that comes back, from another device or a backup, is one like any other.
#[test]
fn a_conversation_that_comes_back_keeps_its_crews_files() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    let page = ["a made-up page".to_string()];
    reviews.outside().taint("s", "t1", &page).expect("written");
    writes(&room, WORKER, "guide:d-1", "- Mine.\n");
    reviews.gone("s").expect("written");
    assert_eq!(reviews.left_behind().len(), 1);
    room.put("../sessions/s.json", "{}");
    reviews.outside().arrived("s").expect("written");
    assert!(reviews.left_behind().is_empty(), "it is there to be opened");
    room.put("s/log-2.jsonl", "{}");
    writes(&room, Writer { task: "t2", ..WORKER }, "notes:d-1", "- Plain.\n");
    assert_eq!(reviews.of("s").len(), 2, "what waits of no page is kept again");
    assert_eq!(reviews.keep("s", 1, ""), Ok(()));
    assert!(room.path("s/log-2.jsonl").exists());
    // And what was read is in its record again, for the next run of the app.
    let next = neue_ai::crews::reviews::Reviews::new(std::sync::Arc::new(neue_ai::remote::ai_files::AiFiles::new(
        room.root.clone(),
    )));
    assert_eq!(next.outside().of("s", "t1"), page);
    assert_eq!(next.keep("s", 2, ""), Ok(()));
    assert!(room.path("s/log-2.jsonl").exists(), "its mark says nothing any more");
}

/// What the app proved is kept as a write of its own, can be taken back, and only of the write as it was judged where it stands.
#[test]
fn what_the_app_proved_is_parted_from_what_waits() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    reviews.outside().mark_here("s");
    reviews.outside().taint("s", "t1", &["web_fetch a page".to_string()]).expect("kept");
    writes(&room, WORKER, "guide:d-1", "- One.\n- Two.\n");
    let judged = reviews.of("s")[0].clone();
    let one = ["One.".to_string()];
    let proves = |w: &CrewWrite, stands: bool| reviews.proves("s", w, (&one, "so"), &|_| stands);
    assert!(proves(&judged, false).is_err(), "its place has changed");
    assert!(proves(&CrewWrite { words: "other".into(), ..judged.clone() }, true).is_err(), "another write");
    assert_eq!(reviews.of("s"), std::slice::from_ref(&judged));
    assert_eq!(proves(&judged, true), Ok(()));
    let all = reviews.of("s");
    let of = |w: &CrewWrite| (w.n, w.state.clone(), w.added.clone(), w.why.clone());
    assert_eq!(of(&all[0]), (1, "pending".into(), vec!["Two.".into()], String::new()));
    assert_eq!(of(&all[1]), (2, KEPT.into(), one.to_vec(), "The app proved it: so".into()));
    assert!(proves(&judged, true).is_err(), "it was judged as it was before");
    // Both are the person's to take out, the waiting one with a later one beside it; what the person kept is not.
    writes(&room, WORKER, "guide:d-1", "- One.\n- Two.\n- Three.\n");
    assert_eq!(reviews.undo("s", 2, &Saves(&room), 9), Ok(()));
    assert_eq!(reviews.undo("s", 1, &Saves(&room), 9), Ok(()));
    assert_eq!(reviews.taken_back("guide:d-1"), Some(vec!["Two.".to_string(), "One.".to_string()]));
    reviews.keep("s", 3, "").expect("kept");
    assert!(reviews.undo("s", 3, &Saves(&room), 9).is_err());
    assert!(
        reads(&room, "guide:d-1").is_some_and(|t| t.contains("Three.") && !t.contains("One.") && !t.contains("Two."))
    );
    // All of one proven is that write kept.
    writes(&room, WORKER, "guide:d-1", "- Three.\n- One.\n");
    let judged = reviews.of("s")[3].clone();
    assert_eq!(proves(&judged, true), Ok(()));
    assert_eq!((reviews.of("s").len(), reviews.of("s")[3].state.as_str()), (4, KEPT));
}

/// The playbook of a made-up deck: each entry by its id, its words and the moment its check was set, if it was.
fn book(of: &[(&str, &str, Option<i64>)]) -> String {
    let entry = |(id, body, check): &(&str, &str, Option<i64>)| {
        let proof = check.map_or(String::new(), |at| {
            format!(
                r#","confidence":"VERIFIED","updatedAt":{at},"check":{{"tool":"playbook_check","at":{at},"entry":"p"}}"#
            )
        });
        format!(r#"{{"id":"{id}","kind":"LINE","title":"{id}","body":"{body}"{proof}}}"#)
    };
    format!(r#"{{"deckId":"d-1","entries":[{}]}}"#, of.iter().map(entry).collect::<Vec<_>>().join(","))
}

/// The playbook as it is kept, in the words of [`book`].
fn stands(room: &Room) -> Vec<(String, String, Option<i64>)> {
    let book = playbook::read(room.read("../playbooks/d-1.json").as_deref(), "d-1").expect("a playbook");
    book.entries.into_iter().map(|p| (p.id, p.body, p.check.map(|c| c.at))).collect()
}

/// A playbook put as `of` says; written down as a write of the crew's by `tool`, or by somebody else where there is none.
fn plays(room: &Room, tool: Option<&str>, of: &[(&str, &str, Option<i64>)]) {
    let reviews = room.crews.reviews();
    let before = reviews.snapshot("playbook_write", &["playbook:d-1".into()]).expect("read");
    room.put("../playbooks/d-1.json", &book(of));
    if let Some(tool) = tool {
        reviews.wrote(WORKER, (tool, "An entry"), &before, None, 7).expect("written down");
    }
}

const WRITES: Option<&str> = Some("playbook_write");
const CHECKS: Option<&str> = Some("playbook_check");

/// An entry that was proven after it was written is undone with its check (B1448), whether the check is on record or not, and no entry holds up another's undo.
/// What somebody else made of it since is never written over.
#[test]
fn a_proven_entry_is_undone_with_its_check() {
    let kept = |all: &[(&str, &str, Option<i64>)]| -> Vec<(String, String, Option<i64>)> {
        all.iter().map(|(id, body, at)| ((*id).into(), (*body).into(), *at)).collect()
    };
    let (a, b) = (("a", "First", None), ("b", "Second", None));
    let (a_proven, b_proven) = (("a", "First", Some(20)), ("b", "Second", Some(30)));
    for check in [None, CHECKS] {
        let room = Room::new();
        let undo = |n: i32| room.crews.reviews().undo("s", n, &Saves(&room), 9);
        let states = || room.crews.reviews().of("s").iter().map(|w| w.state.clone()).collect::<Vec<_>>();
        plays(&room, WRITES, &[a]);
        plays(&room, WRITES, &[a, b]);
        plays(&room, check, &[a_proven, b]);
        assert_eq!(undo(1), Ok(()), "{check:?}: the check goes with it, and the later entry stands in no way");
        assert_eq!(stands(&room), kept(&[b]));
        if check.is_some() {
            assert_eq!(states(), [UNDONE, PENDING, UNDONE]);
            assert!(room.crews.reviews().of("s")[2].why.contains("write 1"));
        }
        assert_eq!(undo(2), Ok(()));
        assert!(stands(&room).is_empty());
    }

    // One check of two entries: undoing the one leaves the other proven, and the check is still to be decided for it.
    let room = Room::new();
    let undo = |n: i32| room.crews.reviews().undo("s", n, &Saves(&room), 9);
    plays(&room, WRITES, &[a]);
    plays(&room, WRITES, &[a, b]);
    plays(&room, CHECKS, &[a_proven, b_proven]);
    assert_eq!(undo(1), Ok(()));
    assert_eq!(stands(&room), kept(&[b_proven]));
    assert_eq!(room.crews.reviews().waiting("s"), 2);
    assert_eq!(undo(3), Ok(()), "of the entry that is gone nothing is left to take back");
    assert_eq!(stands(&room), kept(&[b]));
    assert_eq!(undo(2), Ok(()));

    // Words put anew are put back, with the check that they had.
    let room = Room::new();
    let undo = |n: i32| room.crews.reviews().undo("s", n, &Saves(&room), 9);
    plays(&room, None, &[a_proven]);
    plays(&room, WRITES, &[("a", "Anew", None)]);
    plays(&room, CHECKS, &[("a", "Anew", Some(40))]);
    assert_eq!(undo(1), Ok(()));
    assert_eq!((stands(&room), room.crews.reviews().waiting("s")), (kept(&[a_proven]), 0));

    // A later write of the same entry's words is still decided first.
    let room = Room::new();
    let undo = |n: i32| room.crews.reviews().undo("s", n, &Saves(&room), 9);
    plays(&room, WRITES, &[a]);
    plays(&room, WRITES, &[("a", "Anew", None)]);
    assert!(undo(1).is_err_and(|why| why.contains("decide it first")));
    // And one the person or another device changed since is refused, its check or no check, and nothing is written.
    for since in [("a", "Theirs", None), ("a", "Theirs", Some(50))] {
        let room = Room::new();
        plays(&room, WRITES, &[a]);
        plays(&room, WRITES, &[a, b]);
        plays(&room, None, &[since, b]);
        let undo = |n: i32| room.crews.reviews().undo("s", n, &Saves(&room), 9);
        assert!(undo(1).is_err_and(|why| why.contains("changed since this write")));
        assert_eq!(stands(&room), kept(&[since, b]));
        assert_eq!(undo(2), Ok(()), "and it holds up no other");
    }
    // Nor is a check taken back that is no longer the one that was set.
    let room = Room::new();
    plays(&room, None, &[a]);
    plays(&room, CHECKS, &[a_proven]);
    plays(&room, None, &[("a", "First", Some(60))]);
    assert!(room.crews.reviews().undo("s", 1, &Saves(&room), 9).is_err_and(|why| why.contains("changed since")));
}

/// The question about the write `of`, which the person said no to, as its file holds it.
fn refused(of: &str, data: &str) -> Tray {
    let ask = Ask {
        claim: format!("What a worker wrote is right: {of}"),
        why: "It did not say.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "It is in the guide already.".into(),
        does: Some(Deed {
            kind: tray::WROTE.into(),
            of: of.into(),
            data: data.into(),
            key: of.into(),
            was: String::new(),
            deck: String::new(),
        }),
        by: Asker { who: "crew".into(), run: String::new(), task: String::new() },
        outside: vec!["web_fetch a page".into()],
        unlike: String::new(),
    };
    let Held::New(tray, id) = asking::hold(&Tray::of("d-1"), &ask, 5) else { panic!("not held") };
    let print = tray.get(&id).expect("there").print();
    let here = Here { now: 6, on: "desk-1", via: "desk" };
    asking::answer(&tray, &id, &print, false, "", &here).expect("taken")
}

/// What the person said no to in the list of questions, and what could not be taken out, is kept by nobody but their own press: not by Claude, not by a
/// phone's letter and not by the app itself; nor is anything where that list does not read.
#[test]
fn what_the_person_said_no_to_is_kept_by_their_own_press_alone() {
    let room = Room::new();
    let reviews = room.crews.reviews();
    reviews.outside().taint("s", "t1", &["a made-up page".into()]).expect("written");
    writes(&room, WORKER, "guide:d-1", "- One.\n");
    writes(&room, WORKER, "guide:d-1", "- One.\n- Two.\n");
    let asked = |text: &str| room.put("../questions/d-1.json", text);
    let write = |n: i32| reviews.of("s").into_iter().find(|w| w.n == n).expect("there");
    let proves = |n: i32| reviews.proves("s", &write(n), (&write(n).added, "so"), &|_| true);
    asked(&tray::encode(&refused("s/1", r#"{"resource":"guide:d-1","added":["One."]}"#)).expect("text"));
    for said in [reviews.keep("s", 1, "Claude, for you at the desk"), reviews.keep("s", 1, ""), proves(1)] {
        assert!(said.is_err_and(|why| why.starts_with("The person said no to this write")));
    }
    assert!(reviews.may_keep("s", &write(1)).is_err());
    assert_eq!(reviews.may_keep("s", &write(2)), Ok(()), "a no is to the one write");
    let again = CrewWrite { n: 9, ..write(1) };
    assert!(reviews.may_keep("s", &again).is_err_and(|why| why.contains("the same in another write")));
    // One that does not read may hold a no: nothing is kept, whichever deck's it is.
    room.put("../questions/d-2.json", "{\"questions\":");
    for said in [reviews.keep("s", 2, "Claude, for you at the desk"), proves(2), reviews.may_keep("s", &write(2))] {
        assert!(said.is_err_and(|why| why.contains("questions/d-2.json is there and could not be read")));
    }
    assert!(reviews.of("s").iter().all(CrewWrite::pending));
    // What they press on what the window shows them is their newest word.
    assert_eq!(reviews.keep_pressed("s", 1), Ok(()));
    room.put("../questions/d-2.json", "{}");
    assert_eq!(reviews.keep("s", 2, ""), Ok(()));
}
