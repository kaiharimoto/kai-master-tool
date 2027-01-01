//! A disk that fails under the crews: what could not be read is never taken for none, and what could not be written down never
//! passes for done. Kotlin's `AiFiles.known` and `write` throw at each of these.

mod crew_room;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crew_room::{Room, answers, call, held, plain, round, until, used};
use neue_ai::crews::reviews::{Follows, Reviews, Writer};
use neue_ai::crews::running::Crews;
use neue_ai::crews::schedules::Schedules;
use neue_ai::crews::tools::Call;
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::traces::Traces;
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::crew_review::{self, CrewWrite};
use neue_core::ai::crew::knowledge_reach::{KnowledgeReach, unreadable_waiting};
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::crew::schedules::{self, CONFIRMED_PATH, PATH, Schedule};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::tool_tiers::{ALLOW, ASK, OFF};
use neue_core::json::{self, Element};
use neue_core::stored::generated::TierPrefs;
use neue_net::live::Stop;

const FULL: &str = "disk full";

/// Files in memory: what holds one of `locked`'s words in its path does not read, and one of `full`'s is not written.
#[derive(Default)]
struct Disk {
    files: Mutex<BTreeMap<String, String>>,
    locked: Mutex<Vec<&'static str>>,
    full: Mutex<Vec<&'static str>>,
}

impl Disk {
    fn hits(of: &Mutex<Vec<&'static str>>, path: &str) -> bool {
        held(of).iter().any(|word| path.contains(word))
    }

    fn lock(&self, words: &[&'static str]) {
        *held(&self.locked) = words.to_vec();
    }

    fn fill(&self, words: &[&'static str]) {
        *held(&self.full) = words.to_vec();
    }

    fn put(&self, path: &str, text: &str) {
        held(&self.files).insert(path.into(), text.into());
    }

    fn get(&self, path: &str) -> Option<String> {
        held(&self.files).get(path).cloned()
    }

    fn named(&self, word: &str) -> usize {
        held(&self.files).keys().filter(|path| path.contains(word)).count()
    }
}

impl Files for Disk {
    fn read(&self, path: &str) -> Option<String> {
        if Self::hits(&self.locked, path) { None } else { self.get(path) }
    }

    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
        if Self::hits(&self.full, path) {
            return Err(FULL.into());
        }
        match text {
            Some(text) => self.put(path, text),
            None => drop(held(&self.files).remove(path)),
        }
        Ok(())
    }

    fn size(&self, path: &str) -> Option<u64> {
        self.get(path).and_then(|text| u64::try_from(text.len()).ok())
    }

    fn list(&self, folder: &str) -> Vec<String> {
        let all = held(&self.files);
        let mut names: Vec<String> = all
            .keys()
            .filter_map(|path| path.strip_prefix(folder)?.strip_prefix('/')?.split('/').next().map(str::to_string))
            .collect();
        names.dedup();
        names
    }
}

struct Nobody;

impl Follows for Nobody {
    fn playbook(&self, _: &Playbook) -> Result<(), String> {
        Ok(())
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }

    fn undone(&self, _: &CrewWrite) {}
}

const WORKER: Writer<'static> = Writer { crew: "s", task: "t1", role: "worker" };
const GUIDE: &str = "guides/d-1.md";

fn guide() -> Vec<String> {
    vec!["guide:d-1".to_string()]
}

/// The crews of a room, on a disk of our own.
fn on(disk: &Arc<Disk>, room: &Room) -> Crews {
    Crews::new(room.desk.clone(), disk.clone(), Traces::new(room.root.clone(), room.time.clone()), "1.0.0")
}

fn tool(crews: &Crews, room: &Room, name: &str, input: &str) -> neue_ai::crews::tools::Answer {
    let Ok(Element::Object(input)) = json::parse(input) else { panic!("{input}") };
    let call = Call { me: None, conversation: Some("s"), stop: &Stop::new() };
    crews.tool(call, &*room.desk, name, &input).expect("a crew's tool")
}

/// Critic A's: a taint that was not written down is not forgotten, so that `settle` never keeps what rests on it; and whoever
/// read it is told.
#[test]
fn a_taint_that_could_not_be_written_down_is_not_forgotten() {
    let disk = Arc::new(Disk::default());
    let reviews = Reviews::new(disk.clone());
    disk.fill(&["outside.json"]);
    let page = ["a made-up page".to_string()];
    assert_eq!(reviews.outside().taint("s", "t1", &page), Err(FULL.into()));
    assert_eq!(reviews.outside().inherit("s", "t2", &["t1".to_string()]), Err(FULL.into()));
    assert_eq!((reviews.outside().of("s", "t1"), reviews.outside().of("s", "t2")), (page.to_vec(), page.to_vec()));
    disk.fill(&[]);
    let before = reviews.snapshot("memory", &guide()).expect("read");
    disk.put(GUIDE, "- From the page.\n");
    reviews.wrote(WORKER, ("memory", "x"), &before, None, 1).expect("written down");
    reviews.settle("s").expect("settled");
    assert!(reviews.of("s")[0].pending(), "never kept by itself");
    // The next that is written holds it too, for a later run of the app.
    reviews.outside().taint("s", "t1", &["another".to_string()]).expect("written");
    let later = Reviews::new(disk);
    assert_eq!(later.outside().of("s", "t1"), ["a made-up page", "another"]);
}

/// Critic A's: a guide that did not read before the write is not one with nothing in it, which an Undo would put back.
#[test]
fn a_write_over_what_could_not_be_read_never_begins() {
    let disk = Arc::new(Disk::default());
    let reviews = Reviews::new(disk.clone());
    disk.put(GUIDE, "- The person's own line.\n");
    disk.lock(&["guides/"]);
    assert!(reviews.snapshot("memory", &guide()).is_err(), "the tool does not run");
    disk.lock(&[]);
    let before = reviews.snapshot("memory", &guide()).expect("read");
    disk.put(GUIDE, "- The person's own line.\n- The agent's.\n");
    disk.lock(&["guides/"]);
    assert!(reviews.wrote(WORKER, ("memory", "x"), &before, None, 1).is_err());
    disk.lock(&[]);
    reviews.wrote(WORKER, ("memory", "x"), &before, None, 1).expect("written down");
    reviews.undo("s", 1, &Nobody, 2).expect("undone");
    assert!(disk.get(GUIDE).is_some_and(|text| text.contains("The person's own line") && !text.contains("agent")));
}

/// The app ended by force while a write is under way: what was written is in the review when it opens again, once, resting on what its
/// task had read; and what was not written is not.
#[test]
fn a_write_the_app_is_ended_in_is_in_the_review_when_it_opens_again() {
    let left = |disk: &Disk| disk.named("crews/writing/") > 0;
    for ended in ["before", "after it wrote", "after the review"] {
        let disk = Arc::new(Disk::default());
        disk.put(GUIDE, "- The person's own line.\n");
        let reviews = Reviews::new(disk.clone());
        // Another write of the same task's, over and done.
        let before = reviews.snapshot("memory", &guide()).expect("read");
        reviews.begins(WORKER, "memory", &before, 1).expect("begun");
        disk.put(GUIDE, "- The person's own line.\n- The first.\n");
        reviews.wrote(WORKER, ("memory", "x"), &before, None, 1).expect("written down");
        assert!(!left(&disk), "nothing is under way");

        reviews.outside().taint("s", "t1", &["a made-up page".to_string()]).expect("written");
        let before = reviews.snapshot("memory", &guide()).expect("read");
        reviews.begins(WORKER, "memory", &before, 2).expect("begun");
        let mark = format!("crews/writing/{}", disk.list("crews/writing")[0]);
        let under_way = disk.get(&mark).expect("written down");
        if ended != "before" {
            disk.put(GUIDE, "- The person's own line.\n- The first.\n- The second.\n");
        }
        if ended == "after the review" {
            reviews.wrote(WORKER, ("memory", "y"), &before, None, 2).expect("written down");
            disk.put(&mark, &under_way);
        }
        drop(reviews);

        let again = Reviews::new(disk.clone());
        // What cannot be written down waits for the next time.
        disk.fill(&["wrote.json"]);
        assert_eq!(again.finishes().len(), usize::from(ended == "after it wrote"), "{ended}");
        disk.fill(&[]);
        assert_eq!(left(&disk), ended == "after it wrote", "{ended}");
        assert_eq!((again.finishes(), again.finishes()), (Vec::new(), Vec::new()));
        assert!(!left(&disk));
        let all = again.of("s");
        assert_eq!(all.len(), if ended == "before" { 1 } else { 2 }, "{ended}");
        if let [_, second] = &all[..] {
            assert!(second.pending() && second.outside == ["a made-up page"], "{second:?}");
            again.undo("s", second.n, &Nobody, 3).expect("undone");
        }
        assert_eq!(disk.get(GUIDE).as_deref(), Some("- The person's own line.\n- The first.\n"), "{ended}");
    }
}

/// A write whose review could not be written down is put in it before its task writes again, and nothing more is written until it can be. What a call wrote before
/// it failed is there too.
#[test]
fn a_write_the_review_does_not_have_is_never_written_over() {
    let disk = Arc::new(Disk::default());
    let reviews = Reviews::new(disk.clone());
    let notes = vec!["notes:d-1".to_string()];
    let first = reviews.snapshot("memory", &guide()).expect("read");
    reviews.begins(WORKER, "memory", &first, 1).expect("begun");
    disk.put(GUIDE, "- The first.\n");
    disk.fill(&["wrote.json"]);
    assert_eq!(reviews.wrote(WORKER, ("memory", "x"), &first, None, 1), Err(FULL.into()));
    let second = reviews.snapshot("memory", &notes).expect("read");
    assert_eq!(reviews.begins(WORKER, "memory", &second, 2), Err(FULL.into()), "its tool does not run");
    disk.fill(&[]);
    reviews.begins(WORKER, "memory", &second, 2).expect("begun");
    disk.put("decks/d-1.md", "- The second.\n");
    reviews.failed(WORKER).expect("written down");
    let all = reviews.of("s");
    let paths: Vec<&str> = all.iter().map(|w| w.path.as_str()).collect();
    assert_eq!((paths, all.iter().all(CrewWrite::pending)), (vec![GUIDE, "decks/d-1.md"], true));
    assert_eq!(disk.named("crews/writing/"), 0);
    // What is no note is said once, and is not in the way for good.
    disk.put("crews/writing/s.t1.json", "{\"crew\":");
    assert!(reviews.begins(WORKER, "memory", &second, 3).is_err());
    assert_eq!(reviews.begins(WORKER, "memory", &second, 3), Ok(()));
}

/// The app does so itself as it opens, before its crews are asked anything.
#[test]
fn the_app_finishes_it_as_it_opens() {
    let (disk, room) = (Arc::new(Disk::default()), Room::new());
    let before = {
        let reviews = Reviews::new(disk.clone());
        let before = reviews.snapshot("memory", &guide()).expect("read");
        reviews.begins(WORKER, "memory", &before, 1).expect("begun");
        before
    };
    assert_eq!(before, [("guide:d-1".to_string(), None)]);
    disk.put(GUIDE, "- An agent's.\n");
    let crews = on(&disk, &room);
    assert_eq!((crews.reviews().waiting("s"), disk.named("crews/writing/")), (1, 0));
}

/// Of two agents at once each has its own; a tool that failed leaves none; and one that cannot be written down is not run.
#[test]
fn each_write_under_way_is_known_by_whose_it_is() {
    let disk = Arc::new(Disk::default());
    let reviews = Reviews::new(disk.clone());
    let other = Writer { task: "t2", ..WORKER };
    let before = reviews.snapshot("memory", &guide()).expect("read");
    for by in [WORKER, other] {
        reviews.begins(by, "memory", &before, 1).expect("begun");
    }
    reviews.failed(other).expect("nothing was written");
    // One that was stopped in the middle is in the review at once, and has nothing under way.
    let third = Writer { task: "t3", ..WORKER };
    let own = reviews.snapshot("memory", &["notes:d-1".to_string()]).expect("read");
    reviews.begins(third, "memory", &own, 1).expect("begun");
    disk.put("decks/d-1.md", "- The third agent's.\n");
    reviews.cut_off(third).expect("written down");
    reviews.cut_off(third).expect("nothing is under way");
    assert_eq!((reviews.waiting("s"), disk.named("crews/writing/")), (1, 1));
    disk.put(GUIDE, "- The first agent's.\n");
    let again = Reviews::new(disk.clone());
    assert_eq!(again.finishes(), Vec::<String>::new());
    let tasks: Vec<String> = again.of("s").into_iter().map(|w| w.task).collect();
    assert_eq!(tasks, ["t3", "t1"]);
    disk.fill(&["crews/writing/"]);
    assert_eq!(again.begins(WORKER, "memory", &before, 2), Err(FULL.into()));
}

/// The review's own record: there and unreadable, it is never begun again, and nothing is decided of it.
#[test]
fn a_review_that_cannot_be_read_is_never_begun_again() {
    let disk = Arc::new(Disk::default());
    let reviews = Reviews::new(disk.clone());
    let before = reviews.snapshot("memory", &guide()).expect("read");
    disk.put(GUIDE, "- One.\n");
    reviews.outside().taint("s", "t1", &["a made-up page".to_string()]).expect("written");
    reviews.wrote(WORKER, ("memory", "x"), &before, None, 1).expect("written down");
    let path = crew_review::path("s");
    let was = disk.get(&path);
    disk.lock(&["wrote.json"]);
    assert!(reviews.wrote(WORKER, ("memory", "y"), &before, None, 2).is_err());
    assert!(reviews.keep("s", 1, "").is_err() && reviews.undo("s", 1, &Nobody, 3).is_err());
    assert!(reviews.settle("s").is_err());
    assert!(reviews.launder("s", "t9", &KnowledgeReach::default()).is_err(), "what waits in what it read is not known");
    // Another conversation's reader is told as much, and is as one that read outside.
    let told = reviews.launder("next", "root", &KnowledgeReach::beginning()).expect("written");
    assert_eq!(reviews.launder("idle", "root", &KnowledgeReach::default()), Ok(String::new()), "given nothing");
    assert!(told.contains(&unreadable_waiting("s")), "{told}");
    assert_eq!(reviews.outside().of("next", "root"), [unreadable_waiting("s")]);
    assert_eq!(disk.get(&path), was);
    disk.lock(&[]);
    // And one whose decision was not written is not decided.
    disk.fill(&["wrote.json"]);
    assert!(reviews.keep("s", 1, "").is_err());
    disk.fill(&[]);
    assert!(reviews.of("s")[0].pending());
}

fn schedule(id: &str, desk: String) -> Schedule {
    Schedule {
        version: 1,
        id: id.into(),
        brief: "Look.".into(),
        profile: run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None),
        every_minutes: 1_440,
        desk,
        desk_name: "Mine".into(),
        created_at: 1,
        last_run: 0,
        last_conversation: String::new(),
        paused: false,
    }
}

/// Critic A's: written down as run before it runs; a list that does not read is not an empty one, whatever is asked of it.
#[test]
fn a_schedule_runs_only_once_it_is_written_down_as_run() {
    let disk = Arc::new(Disk::default());
    let kept = Schedules::new(disk.clone());
    let own = kept.desk().expect("made");
    kept.add(&schedule("a", own.clone())).expect("kept");
    let ran = Mutex::new(0);
    let tick = |minute: i64| {
        let at = 200_000_000 + minute * 60_000;
        kept.tick(at, &|_| false, &mut |s, conversation| {
            assert_eq!(kept_as_run(&disk, &s.id), conversation, "on the disk before it runs");
            *held(&ran) += 1;
        })
    };
    disk.fill(&["schedules"]);
    for minute in 0..5 {
        assert!(tick(minute).is_err());
    }
    assert_eq!(*held(&ran), 0, "five minutes on a full disk are no paid crew");
    disk.fill(&[]);
    assert!(tick(5).is_ok() && tick(6).is_ok());
    assert_eq!(*held(&ran), 1);
    let was = disk.get(PATH);
    disk.lock(&[PATH]);
    assert!(kept.delete("a").is_err() && kept.pause("a", true).is_err() && tick(7).is_err());
    assert!(kept.add(&schedule("b", own)).is_err() && kept.forget_here().is_err());
    disk.lock(&[CONFIRMED_PATH]);
    assert!(kept.confirm_again("a", &|_| true).is_err(), "the other yeses are not written over");
    disk.lock(&[]);
    assert_eq!(disk.get(PATH), was);
}

fn kept_as_run(disk: &Disk, id: &str) -> String {
    let all = schedules::read(disk.get(PATH).as_deref());
    all.into_iter().find(|s| s.id == id).expect("there").last_conversation
}

/// An agent offered the provider's own web begins only once that is written down; a note never goes without what its sender
/// read; and no call of an agent's runs before the turn that asks for it is on the disk.
#[test]
fn an_agent_goes_no_further_than_what_is_on_the_disk() {
    let (room, disk) = (Room::new(), Arc::new(Disk::default()));
    let crews = on(&disk, &room);
    let spawn = |brief: &str| {
        let answer = tool(&crews, &room, "agent_spawn", &format!(r#"{{"role":"scout","brief":"{brief}"}}"#));
        assert!(!answer.is_error, "{}", answer.content);
        until("ended", || crews.of("s").snapshot().tasks.iter().all(|t| t.state.ended()));
        crews.of("s").snapshot().tasks.pop().expect("one")
    };
    held(&room.desk.prefs).tiers = TierPrefs { outward: ALLOW.into(), ..plain("{}") };
    disk.fill(&["outside.json"]);
    let task = spawn("web");
    assert!(task.state == TaskState::Failed && task.why.contains(FULL), "{}", task.why);
    assert!(held(&room.desk.made).is_empty(), "no model was asked");
    assert!(crews.reviews().outside().taint("s", ROOT, &["a made-up page".to_string()]).is_err());
    let note = tool(&crews, &room, "agent_send", r#"{"to":"t1","text":"x"}"#);
    assert!(note.is_error && note.content.starts_with("Not sent: "), "{}", note.content);
    // Nor one whose starter read what cannot be written down for it.
    held(&room.desk.prefs).tiers = TierPrefs { outward: OFF.into(), ..plain("{}") };
    let task = spawn("inherits");
    assert!(task.state == TaskState::Failed && task.why.contains(FULL), "{}", task.why);
    disk.fill(&["session.json"]);
    let task = spawn("no transcript");
    assert!(task.state == TaskState::Failed && task.why.contains("transcript could not be kept"), "{}", task.why);
    // One that fails in the middle: its call is never run.
    disk.fill(&[]);
    let d = disk.clone();
    room.mind(move |_, _, _| {
        d.fill(&["session.json"]);
        vec![round(vec![call("a", "calculate", &[("expression", "1")])], used(1, 1, None))]
    });
    let task = spawn("cut");
    assert!(task.state == TaskState::Failed && task.why.contains("transcript could not be kept"), "{}", task.why);
    assert!(held(&room.desk.ran).is_empty());
}

/// A crew whose log does not read has a budget nobody knows: it starts nothing and only looks, writes no other log in its place,
/// and is itself again once the log reads.
#[test]
fn a_crew_whose_log_cannot_be_read_only_looks() {
    let (room, disk) = (Room::new(), Arc::new(Disk::default()));
    let first = on(&disk, &room);
    let profile = RunProfile {
        budget: RunBudget::of_minutes(30),
        ..run_profile::preset(run_profile::FREE_HAND, ASK, None, None)
    };
    first.begin("s", &profile).expect("begun");
    first.settle();
    let crews = on(&disk, &room);
    disk.lock(&["log-"]);
    assert!(tool(&crews, &room, "agent_spawn", r#"{"role":"scout","brief":"x"}"#).is_error);
    let its = crews.profile_of("s").expect("one of its own");
    assert!(its.inside_only && its.tiers.write == OFF, "{its:?}");
    crews.settle();
    assert_eq!((disk.named("log-"), disk.get("")), (1, None));
    let said = held(&room.desk.events).iter().filter(|line| line.contains("its log could not be read")).count();
    assert_eq!(said, 1);
    disk.lock(&[]);
    room.mind(|_, _, _| vec![answers("Report")]);
    assert!(!tool(&crews, &room, "agent_spawn", r#"{"role":"scout","brief":"x"}"#).is_error);
    assert_eq!(crews.profile_of("s"), Some(profile.sanitised()));
    until("ended", || crews.of("s").snapshot().tasks[0].state.ended());
    assert_eq!(crews.reviews().outside().of("s", ROOT), Vec::<String>::new());
}

/// `aFileThatCouldNotBeReadIsNeverWrittenOver`, at the bottom of it all: whoever forgot to ask is refused, until it reads.
#[test]
fn a_file_that_did_not_read_is_not_written_over() {
    let room = Room::new();
    let files = AiFiles::new(room.root.clone());
    let at = room.path("../guides/d-1.md");
    std::fs::create_dir_all(&at).expect("in its place");
    assert_eq!(files.read(GUIDE), None);
    let (other, new) = (files.clone(), Some("- New.\n"));
    assert!(other.write(GUIDE, new).is_err_and(|why| why.contains("could not be read just now")));
    std::fs::remove_dir(&at).expect("mended");
    assert_eq!((files.write(GUIDE, new), files.read(GUIDE).as_deref()), (Ok(()), new));
    assert_eq!(files.write(GUIDE, None), Ok(()));
}

/// Several files at once are held to the same: one of them that did not read, and none is written.
#[test]
fn of_several_files_one_that_did_not_read_holds_up_all() {
    let room = Room::new();
    let files = AiFiles::new(room.root.clone());
    let both = [("made-up/new.json".to_string(), "{}".to_string()), (GUIDE.to_string(), "- New.\n".to_string())];
    let at = room.path("../guides/d-1.md");
    std::fs::create_dir_all(&at).expect("in its place");
    assert_eq!(files.read(GUIDE), None);
    assert!(files.write_all(&both).is_err_and(|why| why.contains("could not be read just now")));
    assert_eq!(files.size("made-up/new.json"), None, "nor is the one beside it");
    // Gone, it is a new one: nothing is there to be written over.
    std::fs::remove_dir(&at).expect("mended");
    assert_eq!(files.write_all(&both), Ok(()));
    for (path, words) in &both {
        assert_eq!(files.read(path).as_ref(), Some(words), "{path}");
    }
}

/// A write whose own reading nobody could write down is tainted by that alone, and never kept by itself.
#[test]
fn a_write_whose_reading_is_not_known_waits_for_the_person() {
    let disk = Arc::new(Disk::default());
    let reviews = Reviews::new(disk.clone());
    let before = reviews.snapshot("memory", &guide()).expect("read");
    disk.put(GUIDE, "- From somewhere.\n");
    reviews.wrote_unsure(WORKER, ("memory", "x"), &before, None, 1).expect("written down");
    reviews.settle("s").expect("settled");
    let write = &reviews.of("s")[0];
    assert!(write.pending() && write.tainted(), "never kept by itself");
    assert_eq!(write.outside, [neue_ai::crews::reviews::UNREAD]);
    // One like it whose reading is known is kept as ever.
    let before = reviews.snapshot("memory", &guide()).expect("read");
    disk.put(GUIDE, "- From somewhere.\n- And its own.\n");
    reviews.wrote(WORKER, ("memory", "y"), &before, None, 2).expect("written down");
    reviews.settle("s").expect("settled");
    assert!(!reviews.of("s")[1].pending());
}

/// Emptied, the crews' folder keeps sync's mark: one without it would be taken for lost, and what was forgotten brought back.
#[test]
fn a_folder_that_is_emptied_keeps_the_mark_of_sync() {
    let root = neue_profile::DataRoot::scratch().expect("a folder");
    let files = AiFiles::new(root.root().clone());
    for (folder, marked) in [("crews", true), ("other", false)] {
        files.write(&format!("{folder}/log.jsonl"), Some("{}")).expect("written");
        files.write(&format!("{folder}/one/log.jsonl"), Some("{}")).expect("written");
        if marked {
            files.write(&format!("{folder}/.agreed"), Some("a mark")).expect("written");
        }
        files.remove_folder(folder);
        let left = std::fs::read_dir(root.root().file_path(&format!("ai/{folder}")).expect("its place"));
        let left = left.map(|all| all.flatten().map(|at| at.file_name()).collect::<Vec<_>>()).ok();
        assert_eq!(left, marked.then(|| vec![".agreed".into()]), "{folder}");
    }
}
