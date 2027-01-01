//! What a phone reaches of a desk by its files, in a data folder of the test's own: the schedules, the writes that wait for a
//! Keep and the person's taps (`CrewSchedules`, `CrewReviews`, `FeedbackStore`). Every name and id is made up.

use std::sync::{Arc, Mutex};

use neue_ai::crews::reviews::{Follows, Reviews};
use neue_ai::crews::schedules::{DESK_FILE, Schedules};
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::remote::desk::{App, Live, OpenDeck, RemoteDesk, Swarm, Waiting};
use neue_ai::remote::standing::{NOT_YET, NoneRuns, Now, Runs, Standing};
use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_review::{self, CrewWrite};
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::crew::schedules::{self, Schedule};
use neue_core::ai::feedback;
use neue_core::ai::playbook::playbook::{self, Play, Playbook};
use neue_core::ai::remote::remote_devices::RemoteDevice;
use neue_core::ai::remote::remote_messages;
use neue_core::kotlinx::{self, Config, Typed};
use neue_profile::{DataRoot, Scratch};

struct Room {
    folder: Scratch,
    files: Arc<AiFiles>,
}

impl Room {
    fn new() -> Self {
        let folder = DataRoot::scratch().expect("a folder");
        let files = Arc::new(AiFiles::new(folder.root().clone()));
        Self { folder, files }
    }

    fn put(&self, path: &str, text: &str) {
        self.files.write(path, Some(text)).expect("written");
    }

    fn get(&self, path: &str) -> Option<String> {
        self.files.read(path)
    }
}

fn read<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &Config::DEFAULT).unwrap_or_else(|why| panic!("{why:?}: {text}"))
}

fn no<T>(why: &str) -> Result<T, String> {
    Err(why.to_string())
}

#[test]
fn ais_files_are_in_its_own_folder_and_nowhere_else() {
    let room = Room::new();
    let files = &room.files;
    assert_eq!((files.read("remote/x.json"), files.size("remote/x.json"), files.list("remote")), (None, None, vec![]));
    room.put("remote/x.json", "one");
    assert_eq!((room.get("remote/x.json").as_deref(), files.size("remote/x.json")), (Some("one"), Some(3)));
    assert_eq!(room.folder.root().read("ai/remote/x.json").expect("there"), b"one");
    assert_eq!(files.list("remote"), ["x.json"]);
    files.append("remote/x.json", "two\n").expect("added");
    files.append("log/new.jsonl", "a\n").expect("made");
    assert_eq!(
        (room.get("remote/x.json").as_deref(), room.get("log/new.jsonl").as_deref()),
        (Some("one\ntwo\n"), Some("a\n")),
        "a line of its own, whatever stood there"
    );
    files.write("remote/x.json", None).expect("gone");
    files.write("remote/x.json", None).expect("gone already");
    assert!(files.list("remote").is_empty());
    // Never out of it, and what is said of that names no folder of the person's.
    let why = "It could not be written to this computer's disk.";
    assert_eq!(files.write("../outside.json", Some("x")), no(why));
    assert_eq!(files.append("../outside.json", "x"), no(why));
    assert_eq!(files.read("../library.db"), None);
}

fn schedule(id: &str, desk: &str) -> Schedule {
    let profile = kotlinx::encode(&run_profile::preset("study", "ask", None, None), &Config::DEFAULT).expect("one");
    read(&format!(
        r#"{{"id":"{id}","brief":"Read the field.","profile":{profile},"everyMinutes":1440,"desk":"{desk}"}}"#
    ))
}

#[test]
fn a_schedule_runs_here_only_as_this_desk_said_yes_to_it() {
    let room = Room::new();
    let kept = Schedules::new(room.files.clone());
    assert!(kept.standing().is_empty() && room.get(DESK_FILE).is_none(), "looking makes no desk");
    let desk = kept.desk().expect("made");
    assert_eq!((desk.len(), kept.desk()), (36, Ok(desk.clone())));
    let parts: Vec<&str> = desk.split('-').collect();
    assert_eq!(parts.iter().map(|part| part.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
    assert!(parts[2].starts_with('4') && parts[3].starts_with(['8', '9', 'a', 'b']), "{desk}");
    room.put(DESK_FILE, " \n");
    let desk = kept.desk().expect("made anew where the file is blank");
    assert_eq!(room.get(DESK_FILE).as_deref(), Some(desk.as_str()));
    let (ours, theirs) = (schedule("n1", &desk), schedule("n2", "another"));
    room.put(schedules::PATH, &schedules::write(&[ours.clone(), theirs.clone()]).expect("written"));
    let here = || kept.standing().into_iter().map(|(s, here)| (s.id, s.paused, here)).collect::<Vec<_>>();
    assert_eq!(here(), [("n1".into(), false, false), ("n2".into(), false, false)]);

    // Another desk's, one that is not there, and one not as the phone was shown it.
    let print = schedules::print(&ours);
    assert_eq!(kept.confirm_from_remote("n2", &schedules::print(&theirs)), no("That schedule is not this desk's."));
    assert_eq!(kept.confirm_from_remote("n3", &print), no("That schedule is not this desk's."));
    let why = kept.confirm_from_remote("n1", &schedules::print(&theirs)).expect_err("not that");
    assert!(why.starts_with("That schedule is not as your phone showed it: it changed since"));
    assert_eq!(room.get(schedules::CONFIRMED_PATH), None);
    assert_eq!(kept.confirm_from_remote("n1", &print), Ok(()));
    assert_eq!(kept.confirm_from_remote("n1", &print), Ok(()));
    assert_eq!(here(), [("n1".into(), false, true), ("n2".into(), false, false)]);
    let yes = schedules::read_confirmed(room.get(schedules::CONFIRMED_PATH).as_deref());
    assert_eq!(yes.0, [("n1".to_string(), print)]);

    kept.pause("n2", true).expect("kept");
    assert_eq!(here().iter().map(|s| s.1).collect::<Vec<_>>(), [false, true]);
    kept.pause("n1", true).expect("kept");
    assert!(here()[0].1);
    kept.pause("n1", false).expect("kept");
    // Changed on another device since: it waits for another yes.
    let other = Schedule { brief: "Something else.".into(), ..ours };
    room.put(schedules::PATH, &schedules::write(&[other]).expect("written"));
    assert_eq!(here(), [("n1".into(), false, false)]);
    // A list that does not read is said, and not written over.
    room.put(schedules::PATH, "{");
    let why = kept.pause("n1", true).expect_err("not kept");
    assert!(why.contains("cannot read what it says, so nothing was written"), "{why}");
    assert_eq!(room.get(schedules::PATH).as_deref(), Some("{"));
}

/// Files of which one is held by another program: there, and not read.
struct Held(Arc<AiFiles>, &'static str);

impl Files for Held {
    fn read(&self, path: &str) -> Option<String> {
        if path == self.1 { None } else { self.0.read(path) }
    }

    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
        self.0.write(path, text)
    }

    fn size(&self, path: &str) -> Option<u64> {
        self.0.size(path)
    }

    fn list(&self, folder: &str) -> Vec<String> {
        self.0.list(folder)
    }
}

#[test]
fn what_is_there_and_is_not_read_is_not_written_over() {
    let room = Room::new();
    let kept = Schedules::new(room.files.clone());
    let desk = kept.desk().expect("made");
    let ours = schedule("n1", &desk);
    room.put(schedules::PATH, &schedules::write(std::slice::from_ref(&ours)).expect("written"));
    room.put(schedules::CONFIRMED_PATH, r#"{"n0":"a yes before"}"#);
    let unread = "What this app kept could not be read. Try again.";
    assert_eq!(Schedules::new(Arc::new(Held(room.files.clone(), DESK_FILE))).desk(), no(unread));
    assert_eq!(kept.desk(), Ok(desk));
    let held = Schedules::new(Arc::new(Held(room.files.clone(), schedules::CONFIRMED_PATH)));
    assert_eq!(held.confirm_from_remote("n1", &schedules::print(&ours)), no(unread));
    assert_eq!(room.get(schedules::CONFIRMED_PATH).as_deref(), Some(r#"{"n0":"a yes before"}"#));
    // A byte that is no letter spoils that letter, as Kotlin reads it.
    room.folder.root().write("ai/odd.md", b"a\xffb").expect("written");
    assert_eq!(room.get("odd.md").as_deref(), Some("a\u{fffd}b"));
}

#[derive(Default)]
struct After(Mutex<Vec<String>>, bool);

impl Follows for After {
    fn playbook(&self, book: &Playbook) -> Result<(), String> {
        if self.1 {
            return no("It could not be written.");
        }
        self.0.lock().expect("mine").push(format!("saved {}", book.entries.len()));
        Ok(())
    }

    fn with_book(&self, deck: &str, step: &mut dyn FnMut()) {
        self.0.lock().expect("mine").push(format!("held {deck}"));
        step();
    }

    fn undone(&self, write: &CrewWrite) {
        self.0.lock().expect("mine").push(format!("undone {}", write.n));
    }
}

fn base(n: i32, resource: &str, path: &str) -> CrewWrite {
    read(&format!(
        r#"{{"n":{n},"task":"t1","role":"worker","tool":"made_up","resource":"{resource}","words":"w","at":1,"path":"{path}","kind":"file"}}"#
    ))
}

#[test]
fn a_write_is_kept_or_taken_back_as_it_was_made() {
    let room = Room::new();
    let reviews = Reviews::new(room.files.clone());
    let after = After::default();
    let undo = |n: i32| reviews.undo("s1", n, &after, 9);
    let told = || std::mem::take(&mut *after.0.lock().expect("mine"));
    let decided = "That write is decided already.";
    assert!(reviews.of("s1").is_empty());
    assert_eq!((reviews.keep("s1", 1, ""), undo(1)), (no(decided), no(decided)));
    assert_eq!(room.get(&crew_review::path("s1")), None);

    let play: Play = read(r#"{"id":"p1","kind":"LINE","title":"A made-up line"}"#);
    let mut book = Playbook::new("d1");
    book.entries.push(play);
    let memory = crew_review::memory(&base(1, "guide:d1", "guides/d1.md"), Some("- one"), Some("- one\n- two"));
    let first = crew_review::file(&base(2, "file:x", "x.md"), Some("a"), Some("b"));
    let second = crew_review::file(&base(3, "file:x", "x.md"), Some("b"), Some("c"));
    let made = crew_review::file(&base(4, "file:y", "y.md"), None, Some("new"));
    let played = crew_review::playbook(&base(5, "playbook:d1", &playbook::path("d1")), None, Some(&book));
    let all: Vec<CrewWrite> =
        [memory, first, second, made].into_iter().flatten().chain(played.ok().flatten()).collect();
    assert_eq!(all.len(), 5);
    room.put(&crew_review::path("s1"), &crew_review::write(&all).expect("written"));
    room.put("guides/d1.md", "- one\n- two\n- three");
    room.put("x.md", "c");
    room.put("y.md", "new");
    room.put(&playbook::path("d1"), &playbook::write(&book).expect("written"));
    let states = || reviews.of("s1").into_iter().map(|w| w.state).collect::<Vec<_>>().join(" ");

    // What was written after it stays.
    let held = Reviews::new(Arc::new(Held(room.files.clone(), "guides/d1.md")));
    assert_eq!(held.undo("s1", 1, &after, 9), no("What this app kept could not be read. Try again."));
    assert_eq!((room.get("guides/d1.md").as_deref(), told().len()), (Some("- one\n- two\n- three"), 0));
    assert_eq!(undo(1), Ok(()));
    let left = room.get("guides/d1.md").expect("there");
    assert!(left.contains("one") && !left.contains("two") && left.contains("three"), "{left}");
    assert_eq!(told(), ["undone 1"]);
    assert_eq!((undo(1), reviews.keep("s1", 1, "")), (no(decided), no(decided)), "though others wait");
    // The later of two on one file goes first.
    assert_eq!(undo(2), no("A later write to the same place waits: decide it first."));
    assert_eq!((undo(3), room.get("x.md").as_deref()), (Ok(()), Some("b")));
    // One changed by hand since is never written over.
    room.put("x.md", "by hand");
    assert_eq!(undo(2), no("x.md changed since this write: keep it, or change it by hand."));
    assert_eq!(room.get("x.md").as_deref(), Some("by hand"));
    assert_eq!(reviews.keep("s1", 2, "read, not verified"), Ok(()));
    assert_eq!(reviews.of("s1")[1].why, "read, not verified");
    assert_eq!((undo(4), room.get("y.md")), (Ok(()), None));
    told();
    // A playbook is the app's to save, its words beside it; one it could not save is not undone.
    assert_eq!(reviews.undo("s1", 5, &After(Mutex::default(), true), 9), no("It could not be written."));
    assert_eq!(states(), "undone kept undone undone pending");
    assert_eq!((undo(5), told()), (Ok(()), vec!["saved 0".to_string(), "undone 5".into()]));
    assert_eq!((undo(5), reviews.keep("s1", 1, "")), (no(decided), no(decided)));
    room.put(&playbook::path("d1"), "{");
    let again: Vec<CrewWrite> = all.into_iter().filter(|w| w.n == 5).collect();
    room.put(&crew_review::path("s2"), &crew_review::write(&again).expect("written"));
    assert_eq!(reviews.undo("s2", 5, &after, 9), no("The playbook could not be read; nothing was undone."));
}

#[test]
fn a_phone_reaches_the_desk_by_its_files() {
    let room = Room::new();
    let logged = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&logged);
    let log = Box::new(move |line: &str| log.lock().expect("mine").push(line.to_string()));
    let desk = Standing::new(room.files.clone(), Box::new(NoneRuns), log, || 77);
    let phone: RemoteDevice = read(r#"{"name":"A made-up phone","fingerprint":"ab","approvalKey":"k","pairedAt":0}"#);
    let says = |text: &str| {
        RemoteDesk::new(&desk, &*room.files).apply(&phone, &remote_messages::decode(text).expect("a message"))
    };
    let stop = r#"{"type":"stop","conversation":"s1"}"#;
    assert_eq!(says(stop), no(neue_ai::remote::desk::AI_OFF), "until the window says that Ai is on");
    let open = OpenDeck { id: "d1".into(), name: "A made-up deck".into(), web: None };
    desk.told(Now { ai_on: true, deck: Some(open), address: "made-up.example".into() });
    assert_eq!(says(stop), Ok("Stopping.".into()));
    let start = r#"{"type":"start","profile":"study","brief":"read","minutes":45,"deck":"d1"}"#;
    assert_eq!(says(start), no(NOT_YET));

    let ours = schedule("n1", &Schedules::new(room.files.clone()).desk().expect("made"));
    room.put(schedules::PATH, &schedules::write(std::slice::from_ref(&ours)).expect("written"));
    let print = schedules::print(&ours);
    let confirm = format!(r#"{{"type":"schedule","id":"n1","op":"confirm","print":"{print}"}}"#);
    assert_eq!(says(&confirm), Ok("Confirmed to run on this desk.".into()));
    assert_eq!(*logged.lock().expect("mine"), ["Schedule n1 confirmed by the person, from a paired phone."]);
    assert_eq!(says(r#"{"type":"schedule","id":"n1","op":"pause","print":"p"}"#), Ok("Paused.".into()));
    let feed = RemoteDesk::new(&desk, &*room.files).through(true).feed();
    assert_eq!((feed.schedules[0].runs_here, feed.schedules[0].paused), (true, true));
    assert_eq!((feed.deck.as_str(), feed.door.as_str()), ("d1", "wss://made-up.example/remote"));

    // A tap is a line of the person's own, and one of no kind or on nothing is none.
    assert!(desk.tap("crew:s1/4", feedback::GOOD, "phone:A made-up phone"));
    assert!(desk.tap("crew:s1/4", feedback::NOT_NOW, &"n".repeat(99)));
    assert!(!desk.tap("crew:s1/4", "great", "x") && !desk.tap("elsewhere/4", feedback::GOOD, "x"));
    let taps = feedback::read(room.get(feedback::FILE).as_deref());
    let said: Vec<_> = taps.iter().map(|t| (t.target.as_str(), t.kind.as_str(), t.at, t.via.len())).collect();
    assert_eq!(said, [("crew:s1/4", "good", 77, 21), ("crew:s1/4", "not_now", 77, 80)]);
    assert_ne!(taps[0].id, taps[1].id);
}

/// Whoever runs the crews, as it was asked.
#[derive(Clone, Default)]
struct Asked(Arc<Mutex<Vec<String>>>);

impl Asked {
    fn note(&self, what: String) {
        self.0.lock().expect("mine").push(what);
    }
}

impl Follows for Asked {
    fn playbook(&self, _: &Playbook) -> Result<(), String> {
        Ok(())
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }

    fn undone(&self, write: &CrewWrite) {
        self.note(format!("undone {}", write.n));
    }
}

impl Runs for Asked {
    fn crews(&self) -> Vec<Live> {
        vec![Live { conversation: "s1".into(), title: None, crew: CrewSnapshot::default() }]
    }

    fn waiting(&self) -> Vec<Waiting> {
        let word = |w: &str| w.to_string();
        vec![Waiting {
            conversation: word("s1"),
            id: word("q"),
            who: word("w"),
            title: word("t"),
            detail: word("d"),
            cut: 0,
        }]
    }

    fn reply(&self, question: &str, yes: bool) {
        self.note(format!("reply {question} {yes}"));
    }

    fn stop(&self, conversation: &str) {
        self.note(format!("stop {conversation}"));
    }

    fn cancel(&self, conversation: &str, task: &str) {
        self.note(format!("cancel {conversation} {task}"));
    }

    fn start(&self, brief: &str, profile: &RunProfile) -> Result<(), String> {
        self.note(format!("start {brief} {}", profile.name));
        no("Not now.")
    }

    fn asks(&self) -> Vec<neue_core::ai::remote::remote_feed::Ask> {
        Vec::new()
    }

    fn decide(&self, _: &neue_core::ai::remote::remote_messages::Decide, _: &str) -> Result<String, String> {
        Err("none".to_string())
    }

    fn swarm(&self) -> Option<&dyn Swarm> {
        None
    }
}

/// What the crews do is asked of whoever runs them, and their writes are decided in the files.
#[test]
fn the_crews_are_asked_of_whoever_runs_them() {
    let room = Room::new();
    let asked = Asked::default();
    let desk = Standing::new(room.files.clone(), Box::new(asked.clone()), Box::new(|_| {}), || 77);
    assert_eq!((desk.crews().len(), desk.waiting().len(), desk.swarm().is_none()), (1, 1, true));
    desk.reply("q", true);
    desk.stop("s1");
    desk.cancel("s1", "t1");
    assert_eq!(desk.start("read", &run_profile::preset("study", "ask", None, None)), no("Not now."));
    let made = |n: i32, path: &str| crew_review::file(&base(n, path, path), None, Some("new")).expect("a change");
    room.put(&crew_review::path("s1"), &crew_review::write(&[made(1, "x.md"), made(2, "y.md")]).expect("written"));
    room.put("x.md", "new");
    room.put("y.md", "new");
    assert_eq!((desk.undo("s1", 1), desk.keep("s1", 2)), (Ok(()), Ok(())));
    assert_eq!((room.get("x.md"), room.get("y.md").as_deref()), (None, Some("new")));
    assert_eq!(desk.reviews("s1").iter().map(|w| w.state.as_str()).collect::<Vec<_>>(), ["undone", "kept"]);
    assert_eq!(
        *asked.0.lock().expect("mine"),
        ["reply q true", "stop s1", "cancel s1 t1", "start read study", "undone 1"]
    );
}
