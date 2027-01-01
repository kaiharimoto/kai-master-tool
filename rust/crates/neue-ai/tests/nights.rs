//! The morning reports made (IMPROVEMENTS 129): one at every end of a run, whatever closes the app meanwhile, out of what is on the disk.

mod crew_room;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crew_room::{Room, held};
use neue_ai::nights::{self, About, Nights};
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_core::ai::crew::crew_carry_on::DONE;
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::crew_review::{self, CrewWrite, EntryChange};
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::playbook::playbook::{self, Check, Kind, Play, Playbook, line_print};
use neue_core::ai::report::night::own::{self, KEPT_MS, Own};
use neue_core::ai::report::night::report::{self as night, Report};
use neue_core::ai::report::night::telling;
use neue_core::ai::swarm::campaign_log::kinds;
use neue_core::ai::swarm::keep::draft;
use neue_core::ai::swarm::{campaign, swarm_paths};
use neue_core::kotlinx;

const NOW: i64 = 10_000_000_000;

/// The library, with one deck.
struct Library {
    decks: Mutex<Option<Vec<String>>>,
    morning: Mutex<i64>,
    made: Mutex<usize>,
    /// How often it was asked for its decks: once a look.
    asked: Mutex<usize>,
}

impl About for Library {
    fn decks(&self) -> Option<Vec<String>> {
        *held(&self.asked) += 1;
        held(&self.decks).clone()
    }

    fn print(&self, deck: &str) -> String {
        format!("print-of-{deck}")
    }

    fn device(&self) -> String {
        "A made-up desk".to_string()
    }

    fn morning(&self, _: i64) -> i64 {
        *held(&self.morning)
    }

    fn made(&self, reports: &[Report]) {
        *held(&self.made) += reports.len();
    }
}

struct Desk {
    room: Room,
    files: AiFiles,
    library: Arc<Library>,
    nights: Nights,
}

impl Desk {
    fn new() -> Self {
        let room = Room::new();
        *held(&room.time.0) = Some(NOW);
        let decks = Mutex::new(Some(vec!["d-1".to_string()]));
        let library =
            Arc::new(Library { decks, morning: Mutex::new(0), made: Mutex::default(), asked: Mutex::default() });
        let nights = Nights::new((*room.crews).clone(), library.clone());
        Self { files: AiFiles::new(room.root.clone()), library, nights, room }
    }

    fn at(&self, now: i64) {
        *held(&self.room.time.0) = Some(now);
    }

    fn put(&self, path: &str, text: &str) {
        self.files.write(path, Some(text)).expect("written");
    }

    /// A crew on `deck` whose log began at `at`, over a second later where it is.
    fn crew(&self, conversation: &str, deck: &str, at: i64, over: bool) {
        let profile = RunProfile {
            scope: vec![format!("deck:{deck}")],
            ..run_profile::preset(run_profile::OVERNIGHT, "ask", None, None)
        };
        let text = run_profile::encode(&profile).expect("written");
        let mut log = vec![CrewEntry { seq: 1, text, ..CrewEntry::new(at, crew_log::SUPERVISOR, crew_log::PROFILE) }];
        log.push(CrewEntry { seq: 2, cost_usd: Some(0.5), ..CrewEntry::new(at + 1, "t1", crew_log::SPENT) });
        if over {
            let state = Some(crew_log::OVER.to_string());
            log.push(CrewEntry { seq: 3, state, ..CrewEntry::new(at + 2, crew_log::SUPERVISOR, crew_log::BUDGET) });
        }
        let text: String = log.iter().map(|e| crew_log::line(e).expect("a line") + "\n").collect();
        self.put(&format!("crews/{conversation}/{}", crew_log::file(at)), &text);
    }

    fn look(&self) -> usize {
        self.nights.look().expect("looked").len()
    }

    fn own(&self) -> Own {
        own::read(&self.files.read(own::PATH).expect("there")).expect("read")
    }

    fn there(&self) -> Vec<(String, String, Report)> {
        let (all, unread) = nights::reports(&self.files, &["d-1".to_string()]);
        assert_eq!(unread, 0);
        all
    }
}

#[test]
fn a_run_that_ended_has_one_report_and_what_ended_before_is_history() {
    let desk = Desk::new();
    desk.crew("old", "d-1", NOW - 5_000, true);
    assert_eq!((desk.look(), desk.own().since), (0, NOW));
    desk.crew("c1", "d-1", NOW + 10, true);
    desk.at(NOW + 1_000);
    assert_eq!((desk.look(), desk.look()), (1, 0));
    let all = desk.there();
    let (path, text, report) = &all[0];
    assert_eq!((all.len(), report.runs.len(), report.on_name.as_str()), (1, 1, "A made-up desk"));
    assert_eq!((report.from, report.to, report.cost.dollars.to_bits()), (NOW + 10, NOW + 1_000, 0.5_f64.to_bits()));
    assert!(desk.own().is_mine(path, text) && desk.own().owed.is_none());
    // The app closed under the next, and in a conversation that had one before.
    desk.crew("c1", "d-1", NOW + 2_000, false);
    desk.at(NOW + 3_000);
    assert_eq!(desk.look(), 1);
    let last = desk.there().pop().expect("there").2;
    assert_eq!((last.runs[0].how.as_str(), last.runs.len(), last.from), (night::CUT_OFF, 1, NOW + 1_000));
    // All that a page asks comes together.
    let read = desk.nights.read().expect("read");
    assert_eq!((read.reports.len(), read.unread, read.here.as_str()), (2, 0, last.on.as_str()));
    assert_eq!((read.own.as_ref(), read.seen), (Some(&desk.own()), Some(own::Seen::default())));
    assert_eq!(read.records.prints, [("d-1".to_string(), "print-of-d-1".to_string())]);
    // What a page asks is answered by what is on the disk.
    let records = desk.nights.records();
    let desk_id = last.on.clone();
    let page =
        telling::together(&[&last], &|asked| neue_core::ai::report::night::taking::now(&records, &desk_id, asked));
    assert_eq!((page.runs.len(), page.unread.len()), (1, 0));
}

/// What a look at a run's last answer costs is the run's, and comes after its end: its report waits for that, and there is one.
#[test]
fn a_run_whose_last_answer_is_looked_at_is_told_of_once_that_is_over() {
    let desk = Desk::new();
    assert_eq!(desk.look(), 0);
    desk.crew("c1", "d-1", NOW + 10, true);
    desk.at(NOW + 1_000);
    let (looks, puts_right) = (desk.room.crews.looked_at("c1"), desk.room.crews.looked_at("c1"));
    assert_eq!(desk.look(), 0);
    assert!(desk.room.crews.any_at_work(), "and the computer is kept awake for it (B1693)");
    drop(looks);
    assert_eq!(desk.look(), 0, "it is put right still");
    assert!(desk.room.crews.any_at_work());
    drop(puts_right);
    assert!(!desk.room.crews.any_at_work());
    assert_eq!((desk.look(), desk.look()), (1, 0));
    // Another conversation's is nothing to it.
    let _other = desk.room.crews.looked_at("c2");
    desk.crew("c1", "d-1", NOW + 2_000, true);
    desk.at(NOW + 3_000);
    assert_eq!(desk.look(), 1);
}

#[test]
fn a_look_that_is_cut_off_is_made_good_and_nothing_is_told_twice() {
    let desk = Desk::new();
    desk.look();
    desk.crew("c1", "d-1", NOW + 10, true);
    desk.at(NOW + 1_000);
    desk.look();
    let (path, text, report) = desk.there().pop().expect("there");
    // As the app would have left it, closed before the report was in its place.
    let before = Own { owed: None, ..desk.own() };
    let owed = before.wrote(&report, &text, before.reach("d-1").expect("told").clone());
    desk.put(own::PATH, &own::encode(&owed).expect("written"));
    desk.files.write(&path, None).expect("gone");
    desk.at(NOW + 2_000);
    assert_eq!(desk.look(), 0);
    assert_eq!(desk.there(), [(path.clone(), text.clone(), report)]);
    assert!(desk.own().owed.is_none());

    // How far it was told does not read: nothing is made, nothing is written over it, and once it reads the night is told.
    let kept = desk.files.read(own::PATH).expect("there");
    desk.put(own::PATH, "{ of a newer version");
    desk.crew("c2", "d-1", NOW + 2_010, true);
    desk.at(NOW + 3_000);
    assert!(desk.nights.look().is_err());
    assert_eq!((desk.files.read(own::PATH).as_deref(), desk.there().len()), (Some("{ of a newer version"), 1));
    desk.put(own::PATH, &kept);
    assert_eq!((desk.look(), desk.there().len()), (1, 2));
}

/// How far it was told is on the disk before the report is: one that could not be written is owed, and is the same one once it can be.
#[test]
fn a_report_the_disk_did_not_take_is_owed() {
    let desk = Desk::new();
    desk.look();
    desk.crew("c1", "d-1", NOW + 10, true);
    desk.at(NOW + 1_000);
    desk.put(&night::dir("d-1"), "a file where the folder would be");
    assert!(desk.nights.look().is_err());
    let owed = desk.own().owed.expect("written down");
    desk.files.write(&night::dir("d-1"), None).expect("gone");
    desk.at(NOW + 2_000);
    assert_eq!(desk.look(), 0);
    let there = desk.there();
    assert_eq!((there.len(), &there[0].0, &there[0].1), (1, &owed.path, &owed.text));
}

#[test]
fn nothing_is_made_for_a_deck_that_is_gone_or_while_the_library_does_not_answer() {
    let desk = Desk::new();
    desk.look();
    desk.crew("c1", "d-1", NOW + 10, true);
    desk.crew("c2", "d-gone", NOW + 10, true);
    desk.at(NOW + 1_000);
    let decks = held(&desk.library.decks).take();
    assert!(desk.nights.look().is_err());
    *held(&desk.library.decks) = decks;
    assert_eq!(desk.look(), 1);
    assert!(desk.files.list("nights/d-gone").is_empty());
    assert!(desk.own().reach("d-1").is_some());
    // It is deleted, and what this device remembered of it goes.
    *held(&desk.library.decks) = Some(Vec::new());
    desk.look();
    let own = desk.own();
    assert!(own.reach("d-1").is_none() && own.written.is_empty());
}

#[test]
fn a_report_goes_after_its_time_and_only_where_it_is_this_devices_own() {
    let desk = Desk::new();
    desk.look();
    for (n, at) in [(1, 10), (2, 2_000), (3, KEPT_MS)] {
        desk.crew(&format!("c{n}"), "d-1", NOW + at, true);
        desk.at(NOW + at + 500);
        assert_eq!(desk.look(), 1, "{n}");
    }
    let all = desk.there();
    assert_eq!(all.len(), 3);
    // Another device's by its words, and one that somebody changed.
    let theirs = Report { on: "another".into(), id: night::id("d-1", "another", all[0].2.to), ..all[0].2.clone() };
    desk.put(&theirs.path(), &night::encode(&theirs).expect("written"));
    let changed = Report { on_name: "Another".into(), ..all[1].2.clone() };
    desk.put(&changed.path(), &night::encode(&changed).expect("written"));
    desk.at(NOW + KEPT_MS + 10_000);
    desk.look();
    let left: Vec<String> = desk.there().into_iter().map(|(path, ..)| path).collect();
    assert_eq!(left, [theirs.path(), changed.path(), all[2].0.clone()]);
    assert_eq!(desk.own().written.len(), 1);
}

#[test]
fn what_stands_in_the_folder_and_is_no_report_is_counted_and_not_shown() {
    let desk = Desk::new();
    desk.look();
    desk.crew("c1", "d-1", NOW + 10, true);
    desk.at(NOW + 1_000);
    desk.look();
    let (path, text, _) = desk.there().pop().expect("there");
    desk.put("nights/d-1/1-elsewhere.json", &text);
    desk.put("nights/d-1/2-none.json", "{");
    desk.put("nights/d-1/notes.txt", "mine");
    let (all, unread) = nights::reports(&desk.files, &["d-1".to_string()]);
    assert_eq!((all.len(), all[0].0.as_str(), unread), (1, path.as_str(), 2));
}

/// One that calls itself this device's is so only where this device remembers having written it.
#[test]
fn a_report_said_to_be_made_here_is_so_only_as_it_was_written() {
    let desk = Desk::new();
    desk.look();
    desk.crew("c1", "d-1", NOW + 10, true);
    desk.at(NOW + 1_000);
    desk.look();
    let (path, text, report) = desk.there().pop().expect("there");
    let named = |on: &str, to: i64| {
        let id = night::id("d-1", on, to);
        let other = Report { id, on: on.into(), to, ..report.clone() };
        desk.put(&other.path(), &night::encode(&other).expect("written"));
        other.path()
    };
    named(&report.on, NOW + 2_000);
    let theirs = named("another", NOW + 3_000);
    let read = desk.nights.read().expect("read");
    assert_eq!(read.reports.iter().map(|(p, ..)| p.clone()).collect::<Vec<_>>(), [path.clone(), theirs.clone()]);
    assert_eq!(read.unread, 1);
    // Its own with a letter another is not its own; and where what it wrote does not read, none is.
    desk.put(&path, &text.replacen("made-up", "Made-up", 1));
    let read = desk.nights.read().expect("read");
    assert_eq!((read.reports.len(), read.unread), (1, 2));
    desk.put(&path, &text);
    desk.put(own::PATH, "{");
    let read = desk.nights.read().expect("read");
    assert_eq!((read.reports.len(), read.unread, read.reports[0].0.as_str()), (1, 2, theirs.as_str()));
}

/// The run that proved a line is on no record of the crew's: the playbook as it stands has it.
#[test]
fn a_line_proven_after_it_was_written_is_proven_on_the_report() {
    let desk = Desk::new();
    desk.look();
    desk.crew("c1", "d-1", NOW + 10, true);
    let line = Play::new("e-1", Kind::Line, "The lantern first");
    let bare = r#"{"n":1,"at":1,"task":"root","role":"root","tool":"playbook_write","resource":"deck:d-1","words":"","path":"playbooks/d-1.json","kind":"playbook"}"#;
    let entries = vec![EntryChange { id: "e-1".into(), before: None, after: draft::encode(&line).ok() }];
    let write = CrewWrite { at: NOW + 11, entries, ..kotlinx::constant(bare) };
    desk.put(&crew_review::path("c1"), &crew_review::write(&[write]).expect("written"));
    let check =
        Check { entry: line_print(&line), ..kotlinx::constant(r#"{"tool":"engine","at":9,"deck":"print-of-d-1"}"#) };
    let book = Playbook { entries: vec![Play { check: Some(check), ..line }], ..Playbook::new("d-1") };
    desk.put(&playbook::path("d-1"), &playbook::write(&book).expect("written"));
    desk.at(NOW + 1_000);
    desk.look();
    let (.., report) = desk.there().pop().expect("there");
    let item = report.lines.iter().find(|l| l.part == night::CHANGED).map(|l| l.items[0].clone()).expect("it is told");
    assert_eq!((item.id.as_str(), item.proven), ("e-1", true));
}

/// A run is over in the app before its log on the disk says so. Its report waits for that, and never says that the app closed under it.
#[test]
fn a_run_that_has_just_ended_is_told_as_over_however_slow_the_disk_is() {
    let desk = Desk::new();
    desk.look();
    desk.at(NOW + 10);
    let profile = RunProfile {
        scope: vec!["deck:d-1".to_string()],
        ..run_profile::preset(run_profile::OVERNIGHT, "ask", None, None)
    };
    desk.room.crews.begin("c1", &profile).expect("begun");
    desk.room.crews.settle();
    let (kept, until_kept) = std::sync::mpsc::channel();
    *held(&desk.room.desk.saves) = Some(until_kept);
    desk.at(NOW + 1_000);
    desk.room.crews.root_done("c1", Some(DONE));
    // One that hangs: nothing is said of it, now or for good.
    assert!(desk.nights.look().is_err_and(|why| why.contains("the disk has not yet taken what ended")));
    assert!(desk.there().is_empty());
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        kept.send(()).expect("waited for");
    });
    assert_eq!(desk.look(), 1);
    writer.join().expect("ended");
    assert_eq!(desk.there()[0].2.runs[0].how, night::OVER);
}

/// A run begun a moment ago, its root not heard of yet: it goes on, and no report says that the app closed under it.
#[test]
fn a_run_that_has_just_begun_is_told_of_once_it_is_over() {
    let desk = Desk::new();
    desk.look();
    desk.at(NOW + 1_000);
    let profile = RunProfile {
        scope: vec!["deck:d-1".to_string()],
        ..run_profile::preset(run_profile::OVERNIGHT, "ask", None, None)
    };
    desk.room.crews.begin("c1", &profile).expect("begun");
    desk.room.crews.settle();
    desk.at(NOW + 2_000);
    assert!(desk.room.crews.goes_on("c1") && desk.room.crews.at_rest().is_empty());
    assert_eq!(desk.look(), 0);
    desk.room.crews.root_busy("c1");
    desk.room.crews.root_done("c1", Some(DONE));
    desk.room.crews.settle();
    desk.at(NOW + 3_000);
    assert_eq!((desk.look(), desk.there().len()), (1, 1));
}

/// The app closed on one in that very moment, and it is read again, as its conversation is opened: it is told of, and goes on no more.
#[test]
fn a_run_the_app_closed_on_as_it_began_is_told_of_though_it_is_read_again() {
    let desk = Desk::new();
    desk.look();
    desk.crew("c1", "d-1", NOW + 10, false);
    desk.at(NOW + 1_000);
    let _ = desk.room.crews.of("c1");
    assert!(!desk.room.crews.goes_on("c1"));
    assert_eq!((desk.look(), desk.look()), (1, 0));
    assert_eq!(desk.there()[0].2.runs[0].how, night::CUT_OFF);
}

/// By itself: as the app opens, and as a run ends.
#[test]
fn the_reports_are_made_as_the_app_opens_and_as_a_run_ends() {
    let desk = Desk::new();
    desk.look();
    desk.crew("c1", "d-1", NOW + 10, true);
    desk.at(NOW + 1_000);
    let until = |n: usize| {
        let begun = Instant::now();
        while *held(&desk.library.made) < n && begun.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(20));
        }
        *held(&desk.library.made)
    };
    // The library cannot be asked as the app opens: it is asked again a while later, though nothing ended.
    let decks = held(&desk.library.decks).take();
    desk.nights.start(Duration::from_millis(20));
    desk.nights.start(Duration::from_millis(20));
    std::thread::sleep(Duration::from_millis(200));
    *held(&desk.library.decks) = decks;
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(*held(&desk.library.made), 0, "not at once");
    desk.at(NOW + 1_000 + 5 * 60_000);
    assert_eq!(until(1), 1);
    // A campaign is paused: nobody says so, and it is seen.
    let later = NOW + 10 * 60_000;
    let line = |n: i32, kind: &str| format!("{{\"n\":{n},\"at\":{later},\"kind\":\"{kind}\"}}\n");
    let begun = line(1, kinds::MADE);
    let campaign = format!(r#"{{"id":"s1","deck":"d-1","desk":"","createdAt":{later}}}"#);
    assert!(campaign::read(Some(&campaign)).is_some());
    desk.put(&swarm_paths::campaign("s1"), &campaign);
    desk.at(later + 1_000);
    desk.put(&swarm_paths::log("s1"), &begun);
    let looked = *held(&desk.library.asked);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        (*held(&desk.library.made), *held(&desk.library.asked)),
        (1, looked),
        "it goes on, and nothing is read for it"
    );
    desk.put(&swarm_paths::log("s1"), &(begun + &line(2, kinds::PAUSED)));
    assert_eq!(until(2), 2);
    assert_eq!(desk.there().len(), 2);
}
