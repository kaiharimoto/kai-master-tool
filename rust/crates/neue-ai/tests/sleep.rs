//! Sleep over a folder of its own and made-up models: `SleepHolderTest`, `SleepSweepRunTest` and `SleepDeepTest` by name,
//! with batches asked of a server of our own on this device. No request leaves it, and every key is made up.

use std::sync::{Arc, Mutex};
use std::thread;

use neue_ai::crews::running::Crews;
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::sleep::batches::{self, Batches};
use neue_ai::sleep::{Learning, Sleep};
use neue_ai::traces::Traces;
use neue_core::ai::agent_loop::BackendEvent;
use neue_core::ai::blind_work;
use neue_core::ai::brain::sleep::sleep::{self, AI, COOL, DEEP, DISTIL, KEPT, MERGE, PROPOSED, REFUSED};
use neue_core::ai::brain::sleep::sleep::{STANDARD, SleepOp};
use neue_core::ai::brain::sleep::{sleep_answers, sleep_brief, sleep_words};
use neue_core::ai::brain::{brain_checks, brain_items};
use neue_core::ai::chat::Part;
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::evidence::ledger;
use neue_core::ai::exam::author_exam;
use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind};
use neue_core::ai::playbook::playbook::{self, Confidence, Kind, Play, Playbook, Source};
use neue_core::json::{self, Element};
use neue_core::kotlinx::Map;
use neue_core::stored::generated::{AiConnection, SleepProfile};
use neue_net::live::Stop;

use crew_room::brains::{Brains, Made, told};
use crew_room::{Room, answered, answers, call, connection, held, plain, round, until, used};
use server::{answer, server};

mod crew_room;
mod server;

struct Bed {
    room: Room,
    brains: Arc<Brains>,
    sleep: Sleep,
}

fn bed_on(here: bool) -> Bed {
    let room = Room::new();
    let brains = Brains::new(&room.root);
    let sleep = Sleep::new((*room.crews).clone(), brains.clone(), here);
    Bed { room, brains, sleep }
}

fn bed() -> Bed {
    bed_on(true)
}

impl Bed {
    fn book(&self, deck: &str, entries: Vec<Play>) -> String {
        self.brains.book(deck, entries)
    }

    fn read(&self, deck: &str) -> Playbook {
        self.brains.read(deck)
    }

    fn guide(&self, deck: &str) -> Vec<String> {
        let text = self.brains.files.read(&ai_memory::path(MemoryKind::Guide, Some(deck)));
        ai_memory::parse(&text.expect("a guide")).entries
    }

    fn on(&self, id: &str, provider: &str, model: &str) {
        let on = AiConnection { provider: provider.into(), model: model.into(), ..connection(id) };
        let mut prefs = held(&self.room.desk.prefs);
        prefs.active = Some(on.id.clone());
        prefs.connections = vec![on];
    }
}

fn profile() -> SleepProfile {
    plain("{}")
}

fn of_source(source: &str) -> Vec<Source> {
    vec![Source { ref_: source.into(), note: String::new() }]
}

fn principle(id: &str, title: &str, source: &str) -> Play {
    Play { sources: of_source(source), updated_at: 1, ..Play::new(id, Kind::Principle, title) }
}

/// Two entries that say one thing, as Ai is to find.
fn alike() -> Vec<Play> {
    let cards = vec!["Made Fusion".to_string()];
    let a = principle("principle-1", "Save Made Fusion for going second", "chapter 3");
    let b = Play {
        body: "Best answer to a board.".into(),
        confidence: Confidence::Inferred,
        updated_at: 2,
        sources: Vec::new(),
        ..principle("principle-2", "Save Made Fusion going second", "")
    };
    [a, b].map(|p| Play { cards: cards.clone(), ..p }).to_vec()
}

/// `aLightSleepIsKeptAsItsRecordAndEachChangeIsThePersons`.
#[test]
fn a_light_sleep_is_kept_as_its_record_and_each_change_is_the_persons() {
    let (bed, deck) = (bed(), "sleep-deck");
    let a = principle("principle-1", "Go second into floodgates", "chapter 1");
    let b = Play { id: "principle-2".into(), sources: of_source("replay 2"), ..a.clone() };
    bed.book(deck, vec![a.clone(), b.clone()]);
    let r = bed.sleep.light(deck).expect("a sleep");
    let of_merge = |r: &sleep::SleepRecord| r.ops.iter().find(|o| o.kind == MERGE).expect("a merge").clone();
    let merge = of_merge(&r);
    assert_eq!((r.n, merge.status.as_str()), (1, PROPOSED));
    // Nothing changed until the person keeps it.
    assert_eq!(bed.read(deck).entries.len(), 2);
    assert_eq!(bed.sleep.sleeps(deck), [r]);

    let kept = bed.sleep.decide(deck, 1, merge.n, true).expect("kept");
    assert_eq!(of_merge(&kept).status, KEPT);
    let book = bed.read(deck);
    assert_eq!(book.entries.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["principle-1"]);
    assert_eq!(book.forwards, Map(vec![("principle-2".into(), "principle-1".into())]));
    let archive = || sleep::read_archive(bed.brains.files.read(&sleep::archive_path(deck)).as_deref()).expect("read");
    assert_eq!(archive().iter().map(|a| a.play.id.clone()).collect::<Vec<_>>(), ["principle-2"]);

    bed.sleep.decide(deck, 1, merge.n, false).expect("undone");
    let back = bed.read(deck);
    assert_eq!((back.entries, back.forwards), (vec![a, b], Map::default()));
    assert!(archive().is_empty());
    assert_eq!(
        bed.sleep.decide(deck, 1, merge.n, false),
        Err("Only a kept change can be undone.".to_string()),
        "undone already"
    );
    assert_eq!(bed.sleep.decide(deck, 7, 1, true), Err("That sleep is gone.".to_string()));
    assert_eq!(bed.sleep.decide(deck, 1, 99, true), Err("That change is not in the sleep.".to_string()));

    // A second sleep: the first's changes are folded in, and can no longer be kept or undone.
    assert_eq!(bed.sleep.light(deck).expect("another").n, 2);
    let why = bed.sleep.decide(deck, 1, merge.n, true).expect_err("folded in");
    assert!(why.starts_with("Only the latest sleep's changes"), "{why}");
}

/// The sleeps are listed newest first, whatever else lies in their folder, and each says what the deck's latest exam came to: a
/// sitting with nothing learned is none.
#[test]
fn the_sleeps_are_newest_first_and_say_the_exam_they_began_from() {
    let (bed, deck) = (bed(), "sleep-deck");
    bed.book(deck, vec![principle("principle-1", "Go second into floodgates", "chapter 1")]);
    let first = bed.sleep.light(deck).expect("a sleep");
    assert_eq!((first.exam_before.as_str(), first.exam_at), ("", 0));
    let answer = |id: &str, first: bool| {
        format!(r#"{{"id":"{id}","replay":1,"game":1,"turn":1,"target":["A made-up card"],"first":{first}}}"#)
    };
    let sat = |at: i64, control: bool, answers: &[String]| {
        format!(r#"{{"at":{at},"deckId":"{deck}","control":{control},"answers":[{}]}}"#, answers.join(","))
    };
    let runs = [
        sat(20, false, &[answer("a", true), answer("b", false), answer("c", true)]),
        sat(10, false, &[answer("a", false)]),
        sat(30, true, &[answer("a", false)]),
    ];
    let files = &bed.brains.files;
    files.write(&author_exam::path(deck), Some(&format!("[{}]", runs.join(",")))).expect("written");
    let second = bed.sleep.light(deck).expect("another");
    assert_eq!((second.exam_before.as_str(), second.exam_at), ("2 of 3 first choices", 20));
    let copy = sleep::write_record(&sleep::SleepRecord { n: 9, ..first.clone() }).expect("words");
    files.write(&format!("{}/a copy.txt", sleep::sleeps_path(deck)), Some(&copy)).expect("written");
    assert_eq!(bed.sleep.sleeps(deck), [second, first]);
}

/// `ChecksBeforeCardsTest.aSleepIsNeitherMadeNorKept`: before the app has read its cards every item reads as stale.
#[test]
fn before_the_cards_are_read_a_sleep_is_neither_made_nor_kept() {
    let (bed, deck) = (bed(), "sleep-deck");
    let a = principle("principle-1", "Go second into floodgates", "chapter 1");
    let b = Play { id: "principle-2".into(), sources: of_source("replay 2"), ..a.clone() };
    bed.book(deck, vec![a, b]);
    let r = bed.sleep.light(deck).expect("a sleep");
    let merge = r.ops.iter().find(|o| o.kind == MERGE).expect("a merge").n;
    *held(&bed.brains.no_cards) = true;
    let why = "The app is still reading its cards, so nothing can be checked by them: try again in a moment.";
    assert_eq!(bed.sleep.light(deck).expect_err("no cards"), why);
    assert_eq!(bed.sleep.decide(deck, 1, merge, true).expect_err("no cards"), why);
    assert_eq!((bed.sleep.sleeps(deck), bed.read(deck).entries.len()), (vec![r], 2));
    *held(&bed.brains.no_cards) = false;
    bed.sleep.decide(deck, 1, merge, true).expect("kept");
    // What was kept is taken back without them.
    *held(&bed.brains.no_cards) = true;
    bed.sleep.decide(deck, 1, merge, false).expect("undone");
}

/// `aSleepThatCannotBeReadKeepsItsNumberAndItsFile`: a later version's, with a word this one does not know.
#[test]
fn a_sleep_that_cannot_be_read_keeps_its_number_and_its_file() {
    let (bed, deck) = (bed(), "sleep-deck");
    let a = principle("principle-1", "Go second into floodgates", "chapter 1");
    bed.book(deck, vec![a.clone(), Play { id: "principle-2".into(), sources: of_source("replay 2"), ..a }]);
    let first = bed.sleep.light(deck).expect("a sleep");
    let merge = first.ops.iter().find(|o| o.kind == MERGE).expect("a merge").n;
    let (path, files) = (sleep::record_path(deck, 2), &bed.brains.files);
    let later = files.read(&sleep::record_path(deck, 1)).expect("kept").replace("PRINCIPLE", "A_LATER_BUILDS_WORD");
    assert_eq!(sleep::read_record(Some(&later)), None);
    files.write(&path, Some(&later)).expect("written");

    // It is the latest sleep, though nobody here can read it: what the one before proposed is folded in.
    let why = bed.sleep.decide(deck, 1, merge, true).expect_err("folded in");
    assert!(why.starts_with("Only the latest sleep's changes"), "{why}");
    assert_eq!(bed.sleep.light(deck).expect("another").n, 3);
    assert_eq!(files.read(&path), Some(later), "and nothing is written over it");
}

/// `oneSleepADeckAtATime`, and what else learns about the deck.
#[test]
fn one_sleep_a_deck_at_a_time() {
    let bed = bed();
    bed.book("a", Vec::new());
    bed.book("b", Vec::new());
    let sleep = bed.sleep.clone();
    let gate = held(&bed.brains.gate);
    let first = thread::spawn(move || sleep.light("a"));
    until("the first holds the deck", || {
        let board = bed.room.crews.board().lock().expect("the board");
        !board.holders().is_empty()
    });
    assert_eq!(bed.sleep.light("a"), Err("A sleep is already working on this deck.".to_string()));
    drop(gate);
    assert!(first.join().expect("ran").is_ok());
    assert!(bed.sleep.light("b").is_ok(), "another deck is free");
    assert!(bed.sleep.light("a").is_ok(), "free again once it ends");

    // A crew's worker that writes the deck's brain, and a course study: each is waited for in words.
    let claim = vec![Claim { resource: "brain:a".into(), write: true }];
    bed.room.crews.job_began("study/c-1");
    assert_eq!(bed.room.crews.board().lock().expect("the board").look("study/c-1", &claim, &[]), Ok(()));
    let why = bed.sleep.light("a").expect_err("claimed");
    assert!(why.starts_with("Sleep waits: ") && why.ends_with('.'), "{why}");
    bed.room.crews.release("study/c-1");
    bed.room.crews.job_ended("study/c-1");
    for (what, words) in [(Learning::Course, "A course study"), (Learning::Tuning, "Fine Tuning")] {
        *held(&bed.brains.learning) = Some(what);
        assert!(bed.sleep.light("a").expect_err("busy").starts_with(words));
    }
    *held(&bed.brains.learning) = None;
    assert!(bed.sleep.light("a").is_ok());
    assert!(held(&bed.brains.awake).is_empty(), "code alone holds nothing awake");
}

/// `keepingADistilWritesTheGuideAndUndoPutsItBack`.
#[test]
fn keeping_a_distil_writes_the_guide_and_undo_puts_it_back() {
    let (bed, deck) = (bed(), "distil-deck");
    bed.book(deck, Vec::new());
    let old = [
        "Game plan: open with the engine first.",
        "Game plan: lead with the engine.",
        "Game plan: start with the engine when you can.",
    ]
    .map(str::to_string);
    let doc = MemoryDoc { preamble: vec!["# Guide".into()], entries: old.to_vec() };
    let guide = ai_memory::path(MemoryKind::Guide, Some(deck));
    bed.brains.files.write(&guide, Some(&doc.render())).expect("kept");
    let made = "Game plan: open with the engine.".to_string();
    let mut r = bed.sleep.light(deck).expect("a sleep");
    let n = r.ops.iter().map(|o| o.n).max().unwrap_or(0) + 1;
    let to = |e: &String| (brain_items::guide_id(e), brain_items::guide_id(&made));
    r.ops.push(SleepOp {
        why: "one thing said three ways".into(),
        guide_before: old.to_vec(),
        guide_after: vec![made.clone()],
        guide_forwards: Map(old.iter().map(to).collect()),
        by: AI.into(),
        ..SleepOp::new(n, DISTIL, Vec::new())
    });
    let record = sleep::write_record(&r).expect("written");
    bed.brains.files.write(&sleep::record_path(deck, r.n), Some(&record)).expect("kept");
    let kept = bed.sleep.decide(deck, r.n, n, true).expect("kept");
    let distil = kept.ops.iter().find(|o| o.n == n).expect("it");
    assert_eq!((distil.status.as_str(), distil.refused.as_str()), (KEPT, ""));
    assert_eq!(bed.guide(deck), [made], "the guide holds the distilled entry");
    assert!(bed.brains.files.read(&guide).expect("it").starts_with("# Guide"), "under its own title");
    bed.sleep.decide(deck, r.n, n, false).expect("undone");
    let sorted = |mut of: Vec<String>| {
        of.sort();
        of
    };
    assert_eq!(sorted(bed.guide(deck)), sorted(old.to_vec()));
    // Kept again, then a later sleep is not refused.
    bed.sleep.decide(deck, r.n, n, true).expect("kept again");
    assert!(bed.sleep.light(deck).is_ok(), "a later sleep is not refused");
}

/// An entry written in the guide by another hand, while a Keep or an Undo is worked out, is not lost: neither is written, and it is asked
/// again on the guide as it is.
#[test]
fn a_guide_changed_while_a_decision_is_worked_out_is_not_written_over() {
    let (bed, deck) = (bed(), "moved-deck");
    bed.book(deck, Vec::new());
    let guide = ai_memory::path(MemoryKind::Guide, Some(deck));
    let write = |entries: Vec<String>| {
        let doc = MemoryDoc { preamble: vec!["# Guide".into()], entries };
        bed.brains.files.write(&guide, Some(&doc.render())).expect("kept");
    };
    let old = ["Game plan: open with the engine first.", "Game plan: lead with the engine."].map(str::to_string);
    write(old.to_vec());
    let made = "Game plan: open with the engine.".to_string();
    let mut r = bed.sleep.light(deck).expect("a sleep");
    let n = r.ops.iter().map(|o| o.n).max().unwrap_or(0) + 1;
    r.ops.push(SleepOp {
        why: "one thing said twice".into(),
        guide_before: old.to_vec(),
        guide_after: vec![made.clone()],
        guide_forwards: Map(old.iter().map(|e| (brain_items::guide_id(e), brain_items::guide_id(&made))).collect()),
        by: AI.into(),
        ..SleepOp::new(n, DISTIL, Vec::new())
    });
    let record = sleep::write_record(&r).expect("written");
    bed.brains.files.write(&sleep::record_path(deck, r.n), Some(&record)).expect("kept");
    for keep in [true, false] {
        let theirs = format!("Fears: the wind, keep: {keep}.");
        let mut entries = bed.guide(deck);
        entries.push(theirs.clone());
        let (files, path) = (bed.brains.files.clone(), guide.clone());
        let doc = MemoryDoc { preamble: vec!["# Guide".into()], entries: entries.clone() };
        *held(&bed.brains.once_read) =
            Some(Box::new(move || files.write(&path, Some(&doc.render())).expect("theirs is kept")));
        let why = bed.sleep.decide(deck, r.n, n, keep).expect_err("the guide moved");
        assert!(why.contains("nothing was written"), "{why}");
        assert_eq!(bed.guide(deck), entries, "keep: {keep}");
        bed.sleep.decide(deck, r.n, n, keep).expect("asked again");
        assert!(bed.guide(deck).contains(&theirs), "keep: {keep}");
        assert_eq!(bed.guide(deck).contains(&made), keep);
    }
}

/// `aiProposesWithOneToolAndWritesNothing`: on the desk as a task of its own crew, and where there are no crews as it stands.
#[test]
fn ai_proposes_with_one_tool_and_writes_nothing() {
    for here in [true, false] {
        let (bed, deck) = (bed_on(here), "sleep-ai");
        let stored = bed.book(deck, alike());
        let offered: Arc<Mutex<Vec<String>>> = Arc::default();
        let seen = offered.clone();
        bed.room.mind(move |_, request, _| {
            held(&seen).extend(request.tools.iter().map(|t| t.name.clone()));
            let said = answered(request);
            if let Some(result) = said.last() {
                assert_eq!(result.content, "Noted for the person's review.");
                return vec![round(vec![Part::of_text("Proposed.")], used(1_000, 50, None))];
            }
            let with = [
                ("action", "merge"),
                ("why", "they say the same"),
                ("title", "Save Made Fusion for going second"),
                ("body", "Best answer to a board."),
            ];
            vec![round(vec![call("s1", sleep_brief::TOOL, &with)], used(2_000, 100, None))]
        });
        let r = bed.sleep.with_ai(deck, 5, &profile(), &Stop::new()).expect("a sleep");
        let mut offered = held(&offered).clone();
        offered.dedup();
        assert_eq!(offered, [sleep_brief::TOOL], "one tool, which proposes");
        let merge = r.ops.iter().find(|o| o.by == AI).expect("Ai's");
        assert_eq!((merge.status.as_str(), merge.refused.as_str()), (PROPOSED, ""));
        assert_eq!((r.level.as_str(), r.ai_shown, r.not_reached), (STANDARD, 1, 0));
        // A model the price list does not know is said as unknown, never as free.
        assert!(r.cost_unknown && r.spent.abs() < f64::EPSILON);
        assert!(sleep_words::summary(&r).contains("not known"), "{}", sleep_words::summary(&r));
        // The code's cool of principle-1 clashed with Ai's merge: the cool gave way.
        assert!(r.ops.iter().filter(|o| o.kind == COOL).all(|o| o.status == REFUSED), "{:?}", r.ops);
        assert_eq!(bed.brains.files.read(&playbook::path(deck)), Some(stored), "nothing written until it is kept");
        assert_eq!(bed.sleep.sleeps(deck), std::slice::from_ref(&r));
        assert_eq!(*held(&bed.brains.awake), [true, false]);
        let crew = bed.room.crews.of(&format!("sleep-{deck}-{}", r.n)).snapshot();
        let tasks: Vec<_> = crew.tasks.iter().map(|t| (t.role.as_str(), t.state)).collect();
        assert_eq!(tasks, if here { vec![("sleeper", TaskState::Done)] } else { Vec::new() });
        // Kept, it is the playbook's.
        bed.sleep.decide(deck, r.n, merge.n, true).expect("kept");
        assert_eq!(bed.read(deck).entries.len(), 1);
    }
}

/// A merge and a distil of one sleep: each has a number of its own, in order after the code's, and is kept by it; a profile without
/// distils asks for none.
#[test]
fn a_merge_and_a_distil_each_have_a_number_of_their_own() {
    let (bed, deck) = (bed(), "sleep-both");
    bed.book(deck, alike());
    let old = ["open with the engine first.", "lead with the engine.", "start with the engine when you can."];
    let entries = old.map(|e| format!("Game plan: {e}")).to_vec();
    let guide = ai_memory::path(MemoryKind::Guide, Some(deck));
    let doc = MemoryDoc { preamble: Vec::new(), entries }.render();
    bed.brains.files.write(&guide, Some(&doc)).expect("kept");
    let systems: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = systems.clone();
    bed.room.mind(move |_, request, _| {
        held(&seen).push(request.system.clone());
        if !answered(request).is_empty() {
            return vec![answers("Proposed.")];
        }
        let asked = request.history[0].text();
        let with = if asked.contains("Distil the guide's \"Game plan\"") {
            r#"{"action":"distil","why":"one thing said three ways","entries":["Game plan: open with the engine."],
                "carries":["1:1","2:1","3:1"]}"#
        } else {
            assert!(asked.contains("Merge these 2"), "{asked}");
            r#"{"action":"merge","why":"they say the same","title":"Save Made Fusion for going second",
                "body":"Best answer to a board."}"#
        };
        let mut one = call("s1", sleep_brief::TOOL, &[]);
        if let (Part::ToolUse(one), Element::Object(with)) = (&mut one, json::parse(with).expect("json")) {
            one.input = with;
        }
        vec![round(vec![one], used(10, 5, None))]
    });
    let without = bed.sleep.with_ai(deck, 5, &SleepProfile { distils: false, ..profile() }, &Stop::new());
    assert_eq!(without.expect("a sleep").ai_shown, 1, "no label is shown where the profile leaves distils out");
    let r = bed.sleep.with_ai(deck, 5, &profile(), &Stop::new()).expect("a sleep");
    assert_eq!((r.ai_shown, r.not_reached), (2, 0));
    assert!(held(&systems).iter().all(|s| s.contains("You tidy one deck's notes")));
    let numbers: Vec<i32> = r.ops.iter().map(|o| o.n).collect();
    let mut each = numbers.clone();
    each.sort_unstable();
    each.dedup();
    assert_eq!(numbers, each, "in order, and none twice");
    let of_ai: Vec<_> = r.ops.iter().filter(|o| o.by == AI).map(|o| (o.kind.as_str(), o.status.as_str())).collect();
    assert_eq!(of_ai, [(MERGE, PROPOSED), (DISTIL, PROPOSED)], "{:?}", r.ops);
    let distil = r.ops.iter().find(|o| o.kind == DISTIL).expect("it").n;
    bed.sleep.decide(deck, r.n, distil, true).expect("kept");
    assert_eq!((bed.guide(deck), bed.read(deck).entries.len()), (vec!["Game plan: open with the engine.".into()], 2));
}

/// A second proposal in one ask, and any other tool, are refused in words.
#[test]
fn a_sleep_takes_one_proposal_an_ask_and_nothing_else() {
    let (bed, deck) = (bed(), "sleep-one");
    bed.book(deck, alike());
    let said: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
    let heard = said.clone();
    bed.room.mind(move |_, request, _| {
        let back = answered(request);
        if !back.is_empty() {
            held(&heard).extend(back.into_iter().map(|r| (r.content, r.is_error)));
            return vec![answers("Done.")];
        }
        let apart = [("action", "keep_apart"), ("why", "they differ")];
        let calls = ["edit_deck", "mcp__neue__sleep_propose", "sleep_propose"];
        vec![round(
            calls.iter().enumerate().map(|(i, name)| call(&format!("s{i}"), name, &apart)).collect(),
            used(1, 1, None),
        )]
    });
    let r = bed.sleep.with_ai(deck, 5, &profile(), &Stop::new()).expect("a sleep");
    assert!(r.ops.iter().all(|o| o.by != AI));
    let one = "One proposal a call, with sleep_propose alone.".to_string();
    let noted = "Noted for the person's review.".to_string();
    assert_eq!(*held(&said), [(one.clone(), true), (noted, false), (one, true)]);
}

/// `theProfileChoosesTheSleepsPartsAndACapNeedsAPrice`, and a sleep stopped at its cap says what it left.
#[test]
fn the_profile_chooses_the_sleeps_parts_and_a_cap_needs_a_price() {
    let (bed, deck) = (bed(), "sleep-profile");
    bed.book(deck, alike());
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = asked.clone();
    bed.room.mind(move |_, request, _| {
        held(&seen).push(request.effort.clone());
        vec![round(vec![Part::of_text("Nothing to propose.")], used(2_000_000, 5, None))]
    });
    let with = |p: &SleepProfile| bed.sleep.with_ai(deck, 5, p, &Stop::new());
    let capped = with(&SleepProfile { dollars: 1.0, ..profile() }).expect_err("no price");
    assert!(capped.contains("price list"), "{capped}");
    let without = with(&SleepProfile { merges: false, effort: "high".into(), ..profile() }).expect("a sleep");
    assert!(without.ops.iter().all(|o| o.by != AI));
    assert!(held(&asked).iter().all(|e| e == "high"), "the profile's thinking");
    let merges = with(&profile()).expect("a sleep");
    assert_eq!(merges.ai_shown, without.ai_shown + 1, "shown only when the profile runs merges");
    // A connection another device chose, not set up here, is the panel's: never a refusal.
    assert!(with(&SleepProfile { connection: "another device's".into(), ..profile() }).is_ok());
    held(&bed.room.desk.prefs).sleep_connection = "gone too".into();
    assert_eq!(bed.sleep.connection(&profile()).map(|c| c.id), Some("c-made".to_string()));

    // Two groups to show, on a priced model whose first answer is past the cap: the second is not asked, and said.
    bed.on("c-priced", "anthropic", "claude-opus-5-5");
    let mut four = alike();
    four.extend(alike().into_iter().enumerate().map(|(i, p)| Play {
        id: format!("principle-{}", i + 3),
        title: p.title.replace("Fusion", "Ritual"),
        cards: vec!["Made Ritual".into()],
        ..p
    }));
    bed.book(deck, four);
    let r = with(&SleepProfile { dollars: 1.0, ..profile() }).expect("a sleep");
    assert_eq!((r.ai_shown, r.not_reached), (1, 1));
    assert!(r.spent > 1.0 && !r.cost_unknown);
}

/// Stopped, a sleep ends at once with nothing of Ai's kept, and the deck is free again.
#[test]
fn a_sleep_stopped_leaves_the_light_one_and_frees_the_deck() {
    let (bed, deck) = (bed(), "sleep-stop");
    bed.book(deck, alike());
    let asked: Arc<Mutex<bool>> = Arc::default();
    let seen = asked.clone();
    bed.room.mind(move |_, _, stop| {
        *held(&seen) = true;
        assert!(stop.wait(std::time::Duration::from_secs(20)), "told to stop");
        Vec::new()
    });
    let (sleep, stop) = (bed.sleep.clone(), Stop::new());
    let own = stop.clone();
    let run = thread::spawn(move || sleep.with_ai(deck, 5, &profile(), &own));
    until("asked", || *held(&asked));
    let began = std::time::Instant::now();
    stop.stop();
    assert!(run.join().expect("ran").is_err());
    assert!(began.elapsed().as_secs() < 2);
    assert_eq!(bed.sleep.sleeps(deck).iter().map(|r| r.level.clone()).collect::<Vec<_>>(), [sleep::LIGHT]);
    assert_eq!(*held(&bed.brains.awake), [true, false]);
    assert!(bed.sleep.light(deck).is_ok(), "free again");
}

const DECK: &str = "deep";

fn decisions() -> Vec<Play> {
    let one = |i: usize| Play {
        situation: format!("facing threat {i}"),
        choice: format!("use Card {i}"),
        cards: vec![format!("Card {i}")],
        sources: of_source(&format!("chapter {i}")),
        updated_at: 1_000_000,
        ..Play::new(&format!("decision-{i}"), Kind::Decision, &format!("Answer number {i}"))
    };
    (0..24).map(one).collect()
}

fn deep_bed() -> Bed {
    let bed = bed();
    bed.book(DECK, decisions());
    bed.room.mind(|_, request, _| {
        let said = told(&request.history[0].text()).unwrap_or_else(|| "Nothing to tidy.".to_string());
        vec![round(vec![Part::of_text(&said)], used(100, 10, None))]
    });
    bed
}

/// `inlineEachSideAnswersFromItsOwnBrainAndTheReadingIsKept`.
#[test]
fn inline_each_side_answers_from_its_own_brain_and_the_reading_is_kept() {
    let bed = deep_bed();
    let r = bed.sleep.deep(DECK, 5, &profile(), &Stop::new()).expect("a sleep");
    assert_eq!((r.level.as_str(), r.questions.len(), r.asked.len()), (DEEP, 24, 96));
    let a = r.answers.clone().expect("a reading");
    assert_eq!(a.verdict, sleep_answers::PASSED, "{a:?}");
    assert_eq!(a.before.to_bits(), a.after.to_bits());
    assert_eq!(bed.sleep.sleeps(DECK), std::slice::from_ref(&r));
    let crew = bed.room.crews.of(&format!("sleep-{DECK}-{}", r.n)).snapshot();
    assert_eq!(crew.tasks.len(), 2, "the tidying and the probes, each seen");
}

/// A Deep sleep cut off while it is asked one at a time has paid for its answers: the next one tidies nothing again and asks only what
/// is missing, and one whose brain changed since begins anew (LATER 57).
#[test]
fn a_deep_sleep_cut_off_asks_only_what_is_missing() {
    for changed in [false, true] {
        let bed = deep_bed();
        let (asked, stop) = (Arc::new(Mutex::new(Vec::new())), Stop::new());
        let (seen, ends) = (asked.clone(), stop.clone());
        bed.room.mind(move |_, request, stop| {
            let message = request.history[0].text();
            let said = told(&message);
            if said.is_some() {
                let mut seen = held(&seen);
                seen.push(message);
                if seen.len() == 40 && !ends.stopped() {
                    ends.stop();
                    assert!(stop.wait(std::time::Duration::from_secs(20)), "told to stop");
                    return vec![answers("too late")];
                }
            }
            vec![round(vec![Part::of_text(&said.unwrap_or_default())], used(100, 10, None))]
        });
        assert!(bed.sleep.deep(DECK, 5, &profile(), &stop).is_err());
        assert_eq!(bed.sleep.sleeps(DECK).iter().map(|r| (r.n, r.level.as_str())).collect::<Vec<_>>(), [(1, STANDARD)]);
        // The one it was cut off in is in the traces with what it was sent.
        let runs = || Traces::new(bed.room.root.clone(), bed.room.time.clone()).read(9);
        let cut = || runs().into_iter().filter(|run| run.end == "stopped").collect::<Vec<_>>();
        // Its own thread may write it a moment later.
        until("traced", || !cut().is_empty());
        let cut = cut();
        assert!(cut.len() == 1 && cut[0].rounds.len() == 1 && cut[0].usage.read() > 0, "{cut:?}");
        assert!(
            bed.sleep
                .deep_estimate(DECK)
                .ends_with("The last one was cut off: 39 of its answers are kept, and only the rest are asked.")
        );
        if changed {
            let more = Play { choice: "wait".into(), ..decisions().remove(0) };
            bed.book(DECK, decisions().into_iter().skip(1).chain([more]).collect());
        }
        held(&asked).clear();
        let done = bed.sleep.deep(DECK, 5, &profile(), &Stop::new()).expect("a sleep");
        assert_eq!(done.n, if changed { 2 } else { 1 });
        assert!(done.asked.iter().all(|a| a.answered));
        assert_eq!(held(&asked).len(), if changed { done.asked.len() } else { 96 - 39 });
        assert!(!bed.sleep.deep_estimate(DECK).contains("cut off"), "read, nothing is owed");
    }
}

/// `aBatchWaitsInTheRecordAndIsResumedByItsIdAndKeys`.
#[test]
fn a_batch_waits_in_the_record_and_is_resumed_by_its_id_and_keys() {
    let bed = deep_bed();
    bed.on("c-priced", "anthropic", "claude-opus-5-5");
    let made = Arc::new(Made::default());
    *held(&bed.brains.batches) = Some(made.clone());
    let of = made.clone();
    bed.room.mind(move |_, request, _| {
        let message = request.history[0].text();
        // The fifth ask is never answered inline either: it fails twice.
        if held(&of.asked).get(4).is_some_and(|(_, m)| *m == message) {
            return vec![BackendEvent::Failed { message: "busy".into(), auth: false, retryable: false }];
        }
        vec![round(vec![Part::of_text(&told(&message).unwrap_or_default())], used(100, 10, None))]
    });
    let waiting = bed.sleep.deep(DECK, 5, &profile(), &Stop::new()).expect("a sleep");
    assert_eq!((waiting.batch.as_str(), waiting.answers.is_none()), ("batch-1", true));
    assert!(sleep_words::summary(&waiting).contains("Waiting for the batch"));
    let resume = || bed.sleep.resume(DECK, &Stop::new()).expect("looked at").expect("a sleep");
    assert_eq!(resume(), waiting, "not ended: still waiting");
    *held(&made.ended) = true;
    // Opened twice, the brain is finished by one hand: the other leaves it as it is, and asks nothing.
    let asked = held(&bed.room.desk.made).len();
    let other = [Claim::new(&format!("brain:{DECK}"), true)];
    bed.room.crews.job_began("sleep/other#1");
    bed.room.crews.board().lock().expect("held").look("sleep/other#1", &other, &[]).expect("free");
    assert_eq!((resume(), held(&bed.room.desk.made).len()), (waiting.clone(), asked));
    bed.room.crews.release("sleep/other#1");
    bed.room.crews.job_ended("sleep/other#1");
    let done = resume();
    // Every ask but the one that failed twice is answered; that one counts neither way.
    assert_eq!(done.answers.as_ref().map(|a| a.not_answered), Some(1), "{:?}", done.answers);
    assert_eq!(bed.sleep.sleeps(DECK), std::slice::from_ref(&done));
    // What the batch answered is one run in the traces, and all of them together cost what the sleep says it did.
    let batches = || bed.room.crews.traces().recent().iter().filter(|t| t.rounds.len() > 10).count();
    assert_eq!(batches(), 1);
    let traced: f64 = bed.room.crews.traces().recent().iter().filter_map(|t| t.cost_usd).sum();
    assert!(done.spent > 0.0 && (traced - done.spent).abs() < 1e-9, "{traced}, and the sleep says {}", done.spent);
    // Finished, it is not read again.
    held(&made.asked).clear();
    assert_eq!(resume(), done);
    assert_eq!(batches(), 1);
    assert_eq!(bed.sleep.resume("no such deck", &Stop::new()), Ok(None));
}

/// `codexGetsTheBlindWorkRefusalAndLightStillRuns`.
#[test]
fn codex_gets_the_blind_work_refusal_and_light_still_runs() {
    let bed = deep_bed();
    bed.on("c-codex", "codex", "scripted");
    let refused = |what| blind_work::refusal(Some("codex"), what);
    assert_eq!(bed.sleep.with_ai(DECK, 5, &profile(), &Stop::new()).err(), refused("Sleep with Ai"));
    assert_eq!(bed.sleep.deep(DECK, 5, &profile(), &Stop::new()).err(), refused("A Deep sleep"));
    assert_eq!(Some(bed.sleep.deep_estimate(DECK)), refused("A Deep sleep"));
    assert!(held(&bed.room.desk.made).is_empty(), "no model was made");
    assert!(bed.sleep.light(DECK).is_ok(), "the light sleep is code alone");
}

/// `deepsProbesStopAtTheCap`; and a batch past the cap is not sent.
#[test]
fn deeps_probes_stop_at_the_cap() {
    for batched in [false, true] {
        let bed = deep_bed();
        bed.on("c-priced", "anthropic", "claude-opus-5-5");
        let made = Arc::new(Made::default());
        *held(&bed.brains.batches) = batched.then(|| made.clone());
        let cap = 0.02;
        let r = bed.sleep.deep(DECK, 5, &SleepProfile { dollars: cap, ..profile() }, &Stop::new()).expect("a sleep");
        assert!(r.asked.iter().any(|a| !a.answered), "some past the cap were not asked");
        assert!(r.asked.iter().any(|a| a.answered), "the ones before it were");
        assert!(r.spent <= cap + 0.01, "spent {}", r.spent);
        assert!(r.batch.is_empty() && held(&made.asked).is_empty());
    }
}

/// What it asks for of a sleep's minutes, each being over as it begins, or an hour of them left.
fn minutes_of(bed: &Bed, over: bool) -> Arc<Mutex<Vec<i32>>> {
    let asked: Arc<Mutex<Vec<i32>>> = Arc::default();
    let seen = asked.clone();
    bed.sleep.minutes_last(Box::new(move |minutes| {
        held(&seen).push(minutes);
        std::time::Duration::from_hours(u64::from(!over))
    }));
    asked
}

/// The minutes it was given and no more: past them nothing is asked of the model, and what was not reached is said.
#[test]
fn a_sleep_asks_nothing_past_its_minutes() {
    for over in [false, true] {
        for (given, held_to) in [(5, 5), (0, 1), (100_000, 24 * 60)] {
            let (bed, deck) = (bed(), "sleep-minutes");
            bed.book(deck, alike());
            let asked: Arc<Mutex<u32>> = Arc::default();
            let seen = asked.clone();
            bed.room.mind(move |_, _, _| {
                *held(&seen) += 1;
                vec![answers("Nothing to propose.")]
            });
            let minutes = minutes_of(&bed, over);
            let r = bed.sleep.with_ai(deck, given, &profile(), &Stop::new()).expect("a sleep");
            assert_eq!((r.ai_shown, r.not_reached), if over { (0, 1) } else { (1, 0) });
            assert_eq!(*held(&asked), u32::from(!over));
            assert_eq!(*held(&minutes), [held_to]);
        }
    }
}

/// A Deep sleep's probes have as many again, and what they left out ten to be asked once more: past them none is asked.
#[test]
fn a_deep_sleep_asks_nothing_past_its_minutes() {
    for over in [false, true] {
        for (given, held_to) in [(5, 5), (0, 1)] {
            let bed = deep_bed();
            let minutes = minutes_of(&bed, over);
            let r = bed.sleep.deep(DECK, given, &profile(), &Stop::new()).expect("a sleep");
            assert_eq!(r.asked.len(), 96);
            assert!(r.asked.iter().all(|a| a.answered != over));
            let expected = if over { vec![held_to, held_to, 10] } else { vec![held_to, held_to] };
            assert_eq!(*held(&minutes), expected);
        }
    }
}

/// What a Deep sleep is said to cost before it starts.
#[test]
fn a_deep_sleeps_cost_is_said_before_it_starts() {
    let bed = deep_bed();
    let said = "Deep: 24 questions, 96 answers, besides Ai's tidying: about 96 calls of your plan.";
    assert_eq!(bed.sleep.deep_estimate(DECK), said);
    bed.on("c-priced", "anthropic", "claude-opus-5-5");
    *held(&bed.brains.batches) = Some(Arc::default());
    let said = bed.sleep.deep_estimate(DECK);
    let begins =
        "Deep: 24 questions, 96 answers in a batch at half price (up to a day), besides Ai's tidying: \u{2248} $";
    assert!(said.starts_with(begins) && said.ends_with(" at list prices."), "{said}");
    bed.book("empty", Vec::new());
    assert!(bed.sleep.deep_estimate("empty").starts_with("Nothing in this brain makes a question"));
    held(&bed.room.desk.prefs).connections.clear();
    assert_eq!(bed.sleep.deep_estimate(DECK), "Set up a connection first.");
    assert_eq!(bed.sleep.with_ai(DECK, 5, &profile(), &Stop::new()), Err("Set up a connection first.".to_string()));
}

const KEY: &str = "made-up/key+1";

fn asked_of(at: &str) -> Box<dyn Batches> {
    let on = AiConnection { base_url: Some(at.to_string()), ..connection("c-batch") };
    batches::of(&on, Some(KEY), &Stop::new()).expect("batches")
}

/// Batches over HTTP: made, looked at, tried again when the server is busy, and read by key.
#[test]
fn a_batch_is_made_looked_at_and_read_by_its_keys() {
    let lines = [
        r#"{"custom_id":"q0-a-1","result":{"type":"errored","error":{"type":"error","error":{"type":"api_error","message":"no"}}}}"#,
        r#"{"custom_id":"q0-b-1","result":{"type":"succeeded","message":{"content":[{"type":"text","text":"ANSWER: one"},{"type":"thinking","thinking":"x"},{"type":"text","text":"two"}],"usage":{"input_tokens":12,"output_tokens":3}}}}"#,
    ];
    let (at, asked) = server(vec![
        answer("529 Overloaded", r#"{"type":"error","error":{"type":"overloaded_error","message":"busy"}}"#),
        answer("200 OK", r#"{"id":"msgbatch_1","processing_status":"in_progress"}"#),
        answer("200 OK", r#"{"id":"msgbatch_1","processing_status":"in_progress"}"#),
        answer("200 OK", r#"{"id":"msgbatch_1","processing_status":"ended"}"#),
        answer("200 OK", &lines.join("\n")),
        answer("400 Bad Request", &format!(r#"{{"error":{{"type":"invalid_request_error","message":"no {KEY}"}}}}"#)),
    ]);
    let api = asked_of(&at);
    let asks = [("q0-b-1".to_string(), "Before \"it\"?".to_string()), ("q0-a-1".to_string(), "After?".to_string())];
    assert_eq!(api.create("made-up-model", "Be brief.", &asks), Ok("msgbatch_1".to_string()));
    let _busy = asked.recv().expect("asked");
    let sent = asked.recv().expect("asked again");
    assert!(sent.starts_with("POST /v1/messages/batches HTTP/1.1"), "{sent}");
    let (head, body) = sent.split_once("\r\n\r\n").expect("a body");
    let head = head.to_ascii_lowercase();
    for line in ["anthropic-version: 2023-06-01", "content-type: application/json", &format!("x-api-key: {KEY}")] {
        assert!(head.contains(line), "{head}");
    }
    let params = |id: &str, user: &str| {
        format!(
            r#"{{"custom_id":"{id}","params":{{"max_tokens":1024,"messages":[{{"role":"user","content":"{user}"}}],"model":"made-up-model","system":"Be brief."}}}}"#
        )
    };
    let expected =
        format!(r#"{{"requests":[{},{}]}}"#, params("q0-b-1", r#"Before \"it\"?"#), params("q0-a-1", "After?"));
    let read = |text: &str| -> Element { json::parse(text).expect("json") };
    assert_eq!(read(body), read(&expected));

    assert_eq!((api.ended("msgbatch_1"), api.ended("msgbatch_1")), (Ok(false), Ok(true)));
    let got = api.results("msgbatch_1").expect("results");
    assert_eq!(got["q0-a-1"], (None, used(0, 0, None)));
    assert_eq!(got["q0-b-1"], (Some("ANSWER: one\ntwo".to_string()), used(12, 3, None)));
    let lines: Vec<String> = asked.try_iter().map(|s| s.lines().next().unwrap_or("").to_string()).collect();
    let get = |path: &str| format!("GET /v1/messages/batches/msgbatch_1{path} HTTP/1.1");
    assert_eq!(lines, [get(""), get(""), get("/results")]);
    // A refusal is not asked again, and never says the key back.
    let why = api.ended("msgbatch_1").expect_err("refused");
    assert!(why.starts_with("400") && !why.contains(KEY), "{why}");
}

/// Only Anthropic's own wire has them, and only with a key.
#[test]
fn batches_are_anthropics_and_need_a_key() {
    let of = |provider: &str, key| {
        let on = AiConnection { provider: provider.into(), ..connection("c-1") };
        batches::of(&on, key, &Stop::new()).is_some()
    };
    assert!(of("anthropic", Some(KEY)));
    assert!(!of("anthropic", None) && !of("openai", Some(KEY)) && !of("claude-code", Some(KEY)));
}

/// A batch is half price, and what is asked again of it is not.
#[test]
fn a_batch_costs_half_and_an_ask_again_does_not() {
    let spent = |batched: bool| {
        let bed = deep_bed();
        bed.on("c-priced", "anthropic", "claude-opus-5-5");
        let made = Arc::new(Made::default());
        *held(&made.ended) = true;
        *held(&bed.brains.batches) = batched.then_some(made);
        bed.sleep.deep(DECK, 5, &profile(), &Stop::new()).expect("a sleep");
        bed.sleep.resume(DECK, &Stop::new()).expect("looked at").expect("a sleep").spent
    };
    // Of 96 asks two came to nothing in the batch, and were asked once more at the whole price.
    let (inline, batched) = (spent(false), spent(true));
    assert!(inline > 0.0 && (batched / inline - 49.0 / 96.0).abs() < 1e-9, "{batched} of {inline}");
}

/// What a sleep sets aside is marked when the person keeps it, and unmarked when they undo it; and its cools give way when they
/// clash with Ai's merge. Nothing stays claimed after.
#[test]
fn a_cooled_entry_is_marked_only_by_the_persons_keep() {
    let (bed, deck) = (bed(), "sleep-cool");
    // Long after the entries were written.
    *held(&bed.room.time.0) = Some(1_764_547_200_000);
    bed.book(deck, alike());
    let r = bed.sleep.light(deck).expect("a sleep");
    let cool = r.ops.iter().find(|o| o.kind == COOL && o.status == PROPOSED).expect("a cool").clone();
    let cold = || {
        let text = bed.brains.files.read(&sleep::marks_path(deck));
        sleep::read_marks(text.as_deref()).expect("marks").cold.0
    };
    assert!(cold().is_empty(), "nothing until it is kept");
    bed.sleep.decide(deck, r.n, cool.n, true).expect("kept");
    assert_eq!(cold(), cool.ids);
    bed.sleep.decide(deck, r.n, cool.n, false).expect("undone");
    assert!(cold().is_empty());
    assert!(bed.room.crews.board().lock().expect("the board").holders().is_empty());

    bed.room.mind(|_, request, _| {
        if !answered(request).is_empty() {
            return vec![answers("Done.")];
        }
        let with = [
            ("action", "merge"),
            ("why", "they say the same"),
            ("title", "Save Made Fusion for going second"),
            ("body", "Best answer to a board."),
        ];
        vec![round(vec![call("s1", sleep_brief::TOOL, &with)], used(1, 1, None))]
    });
    let r = bed.sleep.with_ai(deck, 5, &profile(), &Stop::new()).expect("a sleep");
    let of = |kind: &str| r.ops.iter().filter(|o| o.kind == kind).map(|o| o.status.as_str()).collect::<Vec<_>>();
    assert_eq!((of(MERGE), of(COOL)), (vec![PROPOSED], vec![REFUSED]));
}

/// Critic A's: a store of the brain that is there and does not read is not an empty one: nothing sleeps on it, and no Keep
/// writes it whole.
#[test]
fn a_brain_that_cannot_be_read_whole_is_not_slept_on() {
    let (bed, deck) = (bed(), "sleep-spoilt");
    *held(&bed.room.time.0) = Some(1_764_547_200_000);
    bed.book(deck, alike());
    let r = bed.sleep.light(deck).expect("a sleep");
    let op = r.ops.iter().find(|o| o.status == PROPOSED).expect("one").n;
    for path in [sleep::marks_path(deck), sleep::archive_path(deck)] {
        let at = bed.room.root.file_path(&format!("ai/{path}")).expect("a path");
        std::fs::create_dir_all(&at).expect("in its place");
        assert!(bed.sleep.light(deck).is_err() && bed.sleep.decide(deck, r.n, op, true).is_err(), "{path}");
        assert!(at.is_dir());
        std::fs::remove_dir(&at).expect("mended");
    }
    // The proofs and the checks are written whole too: one cut off, or a newer version's, is said and left as it is.
    let book = bed.read(deck);
    for path in [ledger::path(deck), brain_checks::path(deck)] {
        let at = bed.room.root.file_path(&format!("ai/{path}")).expect("a path");
        std::fs::create_dir_all(at.parent().expect("a folder")).expect("made");
        for says in [r#"[{"item":"older"#, r#"{"version":9}"#] {
            std::fs::write(&at, says).expect("spoilt");
            let why = bed.sleep.decide(deck, r.n, op, true).expect_err("not kept");
            assert!(why.starts_with(&path) && why.contains("cannot read what it says"), "{why}");
            assert_eq!(std::fs::read_to_string(&at).expect("there"), says);
        }
        std::fs::remove_file(&at).expect("mended");
    }
    assert_eq!(bed.read(deck), book, "nothing was written");
    assert_eq!(bed.sleep.sleeps(deck), std::slice::from_ref(&r), "nothing was decided");
    bed.sleep.decide(deck, r.n, op, true).expect("kept");
}

/// What a run found is kept in the brain's own checks when the person keeps it, and what stood there before comes back with an Undo.
#[test]
fn a_check_run_again_is_written_as_it_is_kept_and_taken_back_as_it_is_undone() {
    let (bed, deck) = (bed(), "sleep-restate");
    let entry =
        Play { kind: Kind::Card, cards: vec!["Made Fusion".into()], ..principle("card-1", "Made Fusion", "chapter 3") };
    bed.book(deck, vec![entry.clone()]);
    let check = |at: i64, why: &str| brain_checks::BrainCheck {
        item: "p:card-1".into(),
        kind: "card".into(),
        print: "made-up".into(),
        deck: "made-up".into(),
        state: "stale".into(),
        why: why.into(),
        at,
        ..plain(r#"{"item":"","kind":"","print":"","state":"","why":"","at":0}"#)
    };
    let (was, now) = (check(5, "older"), check(9, "run again"));
    let write = |path: &str, text: &str| bed.brains.files.write(path, Some(text)).expect("written");
    write(&brain_checks::path(deck), &brain_checks::write(std::slice::from_ref(&was)));
    let mut record = sleep::SleepRecord::new(1, deck, 5);
    record.ops = vec![SleepOp {
        revs: Map(vec![("p:card-1".into(), sleep::rev(&bed.read(deck).entries[0]))]),
        before: vec![entry],
        records: vec![now.clone()],
        records_before: vec![was.clone()],
        ..SleepOp::new(1, sleep::RESTATE, vec!["p:card-1".into()])
    }];
    write(&sleep::record_path(deck, 1), &sleep::write_record(&record).expect("words"));
    let said =
        || brain_checks::read_or_none(bed.brains.files.read(&brain_checks::path(deck)).as_deref()).expect("read");
    bed.sleep.decide(deck, 1, 1, true).expect("kept");
    assert_eq!(said(), [now]);
    bed.sleep.decide(deck, 1, 1, false).expect("undone");
    assert_eq!(said(), [was]);
}

/// What Sleep runs on: this device's own choice, else what an older build wrote, else the panel's.
#[test]
fn sleep_runs_on_the_connection_chosen_for_it() {
    let bed = bed();
    {
        let mut prefs = held(&bed.room.desk.prefs);
        prefs.connections = ["c-1", "c-2", "c-3"].map(connection).to_vec();
        prefs.active = Some("c-1".into());
    }
    let on = |here: &str, older: &str| {
        held(&bed.room.desk.prefs).sleep_connection = here.into();
        let profile = SleepProfile { connection: older.into(), ..profile() };
        bed.sleep.connection(&profile).expect("one").id
    };
    assert_eq!([on("c-2", "c-3"), on(" ", "c-3"), on("", ""), on("gone", "c-3")], ["c-2", "c-3", "c-1", "c-1"]);
}

/// B1141: the folder of a deck's sleeps does not list, though they stand in it. None is written over one.
#[test]
fn no_sleep_is_written_where_one_stands_that_was_not_listed() {
    struct Unlisted(AiFiles);
    impl Files for Unlisted {
        fn read(&self, path: &str) -> Option<String> {
            self.0.read(path)
        }

        fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
            self.0.write(path, text)
        }

        fn size(&self, path: &str) -> Option<u64> {
            self.0.size(path)
        }

        fn list(&self, _: &str) -> Vec<String> {
            Vec::new()
        }
    }
    let (bed, deck) = (bed(), "sleep-deck");
    let a = principle("principle-1", "Go second into floodgates", "chapter 1");
    bed.book(deck, vec![a.clone(), Play { id: "principle-2".into(), sources: of_source("replay 2"), ..a }]);
    bed.sleep.light(deck).expect("a sleep");
    let stood = bed.brains.files.read(&sleep::record_path(deck, 1)).expect("its record");
    let room = &bed.room;
    let files = Arc::new(Unlisted(AiFiles::new(room.root.clone())));
    let crews = Crews::new(room.desk.clone(), files, Traces::new(room.root.clone(), room.time.clone()), "1.0.0");
    let why = Sleep::new(crews, bed.brains.clone(), true).light(deck);
    assert_eq!(why, Err("This deck's sleeps could not be read just now, so none was made. Try again.".to_string()));
    assert_eq!(bed.brains.files.read(&sleep::record_path(deck, 1)), Some(stood));
}
