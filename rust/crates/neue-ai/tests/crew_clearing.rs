//! Old crews cleared (B814): on a real folder, with everything else in it compared byte for byte, and the app ended at every step.

mod crew_room;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use crew_room::{Room, held};
use neue_ai::crews::clearing::Cleared;
use neue_ai::crews::running::Crews;
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::traces::Traces;
use neue_core::ai::crew::crew_clearing::{self, DAY_MS, LOOKS, Looks, Stays};
use neue_core::ai::crew::{crew_history, crew_log};
use neue_net::live::Stop;

const NOW: i64 = 1_800_000_000_000;
const OLD: i64 = NOW - 60 * DAY_MS;

type Held = BTreeMap<String, Vec<u8>>;

/// Everything in a folder, by its path.
fn all(root: &Path) -> Held {
    fn walk(at: &Path, root: &Path, out: &mut Held) {
        for entry in std::fs::read_dir(at).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                let name = path.strip_prefix(root).expect("within").to_string_lossy().replace('\\', "/");
                out.insert(name, std::fs::read(&path).expect("read"));
            }
        }
    }
    let mut out = Held::new();
    walk(root, root, &mut out);
    out
}

/// A desk with made-up crews.
struct Desk {
    room: Room,
}

impl Desk {
    fn new() -> Self {
        let room = Room::new();
        *held(&room.time.0) = Some(NOW);
        let looks = Looks {
            since: NOW - 20 * DAY_MS,
            looked: NOW - DAY_MS,
            whose: "abc".into(),
            told: false,
            counted: 0,
            highest: NOW - DAY_MS,
            had: Vec::new(),
        };
        let desk = Self { room };
        desk.put(&format!("ai/{LOOKS}"), &looks.words(), NOW);
        desk
    }

    fn folder(&self) -> std::path::PathBuf {
        self.room.root.file_path("ai").expect("a place").parent().expect("its folder").to_path_buf()
    }

    fn put(&self, path: &str, text: &str, changed: i64) {
        self.room.root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
        self.room.root.write(path, text.as_bytes()).expect("written");
        let at = self.room.root.file_path(path).expect("a place");
        let file = std::fs::File::options().write(true).open(at).expect("open");
        file.set_modified(UNIX_EPOCH + Duration::from_millis(changed.unsigned_abs())).expect("its time");
    }

    /// A crew begun at `began`, of `tasks`, with its transcripts and its history.
    fn crew(&self, conversation: &str, began: i64, tasks: &[&str], over: bool) {
        self.put(&format!("ai/crews/{conversation}/log-{began}.jsonl"), &log(began, tasks, over), began);
        for task in tasks {
            let words = format!("{{\"made\":\"up {conversation} {task} {began}\"}}");
            self.put(&format!("ai/crews/{conversation}/{task}/session.json"), &words, began);
        }
        self.put(
            &format!("ai/{}", crew_history::path(conversation, &format!("log-{began}"))),
            "{\"made\":\"up\"}",
            began,
        );
    }

    fn has(&self, path: &str) -> bool {
        self.room.root.size(path).is_ok()
    }

    /// The app was open on each of the thirty days before now, and cleared nothing.
    fn waited(&self) {
        let now = held(&self.room.time.0).expect("a time");
        let from = now - 31 * DAY_MS;
        let looks = Looks { since: from - 20 * DAY_MS, looked: from, highest: from, ..self.looks() };
        self.put(&format!("ai/{LOOKS}"), &looks.words(), NOW);
        for day in (1..=30).rev() {
            assert_eq!(self.at(now - day * DAY_MS).map_or(0, |done| done.crews), 0, "{day} days before");
        }
        *held(&self.room.time.0) = Some(now);
    }

    /// The look at `now`, by this device's clock.
    fn at(&self, now: i64) -> Option<Cleared> {
        *held(&self.room.time.0) = Some(now);
        self.room.crews.clear_old(None, &Stop::new())
    }

    fn looks(&self) -> Looks {
        let held = self.room.root.read(&format!("ai/{LOOKS}")).expect("there");
        Looks::read(std::str::from_utf8(&held).expect("words")).expect("reads")
    }

    /// The look now, after those thirty days.
    fn clear(&self) -> Cleared {
        self.waited();
        self.room.crews.clear_old(None, &Stop::new()).expect("it is time")
    }
}

fn log(began: i64, tasks: &[&str], over: bool) -> String {
    let mut out = String::new();
    let mut say = |n: i64, from: &str, kind: &str, rest: &str| {
        out.push_str(&format!("{{\"seq\":{n},\"at\":{},\"from\":\"{from}\",\"kind\":\"{kind}\"{rest}}}\n", began + n));
    };
    say(1, "person", "profile", r#","text":"{\"id\":\"study\",\"name\":\"Study\"}""#);
    for (n, task) in (1..).zip(tasks) {
        say(n * 10, task, "spawned", r#","text":"Look at the reeds","role":"scout""#);
        say(n * 10 + 1, task, "spent", r#","input":100,"output":10,"costUsd":0.5"#);
        say(n * 10 + 2, task, "ended", r#","to":"root","state":"done""#);
    }
    if over {
        say(900, "supervisor", "budget", r#","state":"over","text":"The swarm's run is over.""#);
    }
    out
}

fn wrote(state: &str, at: i64) -> String {
    format!(
        r#"[{{"n":1,"task":"a1","role":"worker","tool":"t","resource":"playbook:d","words":"w","at":{at},"path":"p","kind":"playbook","state":"{state}"}}]"#
    )
}

fn lines(held: &Held) -> Vec<String> {
    let texts = held.iter().filter(|(path, _)| path.starts_with("ai/crewhistory/ended-"));
    let texts: Vec<&str> = texts.map(|(_, bytes)| std::str::from_utf8(bytes).expect("words")).collect();
    crew_clearing::all(texts).into_iter().map(|crew| crew.id).collect()
}

/// Two hundred crews of every kind, among everything else a data folder has.
fn two_hundred(desk: &Desk) -> BTreeSet<String> {
    let mut go = BTreeSet::new();
    for n in 0..200_i64 {
        let (id, began) = (format!("s-{n}"), OLD - n * 1000);
        let goes = match n % 10 {
            0 => {
                desk.crew(&id, NOW - 29 * DAY_MS, &["a1"], true);
                false
            }
            1 => {
                desk.crew(&id, began, &["a1", "a2"], false);
                false
            }
            2 => {
                desk.crew(&id, began, &["a1"], true);
                desk.put(&format!("ai/crews/{id}/wrote.json"), &wrote("pending", began), began);
                false
            }
            3 => {
                desk.crew(&id, began, &["a1"], true);
                desk.put(&format!("ai/crews/{id}/log-{}.jsonl", began + 5000), "{\"seq\":1", began);
                false
            }
            4 => {
                desk.crew(&format!("swarm-moss-{n}"), began, &["a1"], true);
                false
            }
            5 => {
                desk.crew(&id, began, &["a1"], true);
                desk.put(&format!("ai/crews/{id}/wrote.json"), &wrote("kept", began), NOW - 3 * DAY_MS);
                false
            }
            6 => {
                desk.crew(&id, began, &["a1", "a2"], true);
                desk.put(&format!("ai/crews/{id}/wrote.json"), &wrote("undone", began), began);
                desk.put(&format!("ai/crews/{id}/outside.json"), r#"{"a1":["https://reeds.example"]}"#, began);
                desk.put(&format!("ai/crews/{id}/deleted.json"), "[]", began);
                desk.put(&format!("ai/crews/{id}/a1/notes.txt"), "Something of a newer app's.", began);
                true
            }
            _ => {
                desk.crew(&id, began, &["a1", "a2", "a3"], true);
                true
            }
        };
        if goes {
            go.insert(format!("{id}/log-{began}"));
        }
    }
    let moss = "{\"n\":1,\"at\":1,\"kind\":\"unit-ended\",\"unit\":\"another\",\"crew\":\"swarm-moss-another\"}\n";
    for (path, text) in [
        ("ai/swarm/moss/log.jsonl", moss),
        ("ai/MEMORY.md", "- One.\n"),
        ("ai/playbooks/d.json", "{}"),
        ("ai/sessions/s-7.json", "{}"),
        ("ai/traces/2027-01-01.jsonl", "{}\n"),
        ("ai/crews/log-5.jsonl", "a file where no conversation is\n"),
        ("ai/crewhistory/far/log-9.json", "{\"another\":\"desk's\"}"),
        ("logs/neue.log", "a line\n"),
    ] {
        desk.put(path, text, OLD);
    }
    go
}

/// What may be gone of the crews cleared, and nothing else.
fn is_theirs(path: &str, go: &BTreeSet<String>) -> bool {
    let Some((folder, name)) = path.rsplit_once('/') else { return false };
    let run = |of: &str, end: &str| {
        let conversation = folder.strip_prefix(of).unwrap_or_default();
        name.strip_suffix(end).is_some_and(|run| go.contains(&format!("{conversation}/{run}")))
    };
    let transcript = name == "session.json"
        && folder.strip_prefix("ai/crews/").and_then(|of| of.split_once('/')).is_some_and(|(conversation, _)| {
            go.iter().any(|id| id.split_once('/').is_some_and(|(of, _)| of == conversation))
        });
    transcript || run("ai/crews/", ".jsonl") || run("ai/crewhistory/", ".json")
}

fn is_own(path: &str) -> bool {
    path == format!("ai/{LOOKS}") || path.starts_with("ai/crewhistory/ended-")
}

#[test]
fn of_two_hundred_crews_those_that_ended_long_ago_go_and_nothing_else_changes() {
    let desk = Desk::new();
    let go = two_hundred(&desk);
    let before = all(&desk.folder());
    let done = desk.clear();
    assert_eq!((done.crews, go.len(), done.broke.clone()), (80, 80, None));
    let stay: Vec<_> = done.stay.into_iter().collect();
    assert_eq!(stay, [(Stays::Unread, 40), (Stays::NotOver, 20), (Stays::Waiting, 20), (Stays::Campaign, 20)]);
    let after = all(&desk.folder());
    for (path, was) in &before {
        if is_theirs(path, &go) {
            assert!(!after.contains_key(path), "{path} should be gone");
        } else if !is_own(path) {
            assert!(after.get(path) == Some(was), "{path} is another");
        }
    }
    assert!(after.keys().all(|path| before.contains_key(path) || is_own(path)));
    assert_eq!(lines(&after).into_iter().collect::<BTreeSet<_>>(), go);
    assert!(!desk.room.root.file_path("ai/crews/s-7/a1").expect("a place").exists(), "an empty folder goes too");
    // Said once, and the next day finds nothing more.
    assert_eq!(
        *held(&desk.room.desk.notes),
        ["80 finished swarms older than 30 days were cleared: one line of each is kept."]
    );
    assert_eq!(desk.room.crews.clear_old(None, &Stop::new()), None);
    *held(&desk.room.time.0) = Some(NOW + DAY_MS + DAY_MS / 2);
    assert_eq!(desk.clear().crews, 20, "those that were a day short");
    assert_eq!(held(&desk.room.desk.notes).len(), 1);
}

#[test]
fn what_is_said_of_a_crew_that_was_cleared_is_what_its_log_said() {
    let desk = Desk::new();
    desk.crew("s-1", OLD, &["a1", "a2"], true);
    assert_eq!(desk.clear().crews, 1);
    let told = desk.room.crews.cleared("s-1");
    assert_eq!(told.len(), 1);
    let crew = told[0].snapshot();
    assert_eq!((crew.tasks.len(), crew.spent.input, crew.spent.cost_usd), (2, 200, Some(1.0)));
    assert!(desk.room.crews.cleared("s-2").is_empty() && desk.room.crews.elsewhere("s-1").is_empty());
    // The conversation goes on with a crew of its own.
    assert!(desk.room.crews.of("s-1").snapshot().tasks.is_empty());
}

/// Thirty days after a swarm ended its log goes, and no agent is begun in its conversation without a budget all the same (B1692). One that never
/// had a swarm is as it was; and where the list of those cleared does not read, none is begun anywhere.
#[test]
fn no_agent_is_begun_where_a_swarm_was_cleared() {
    let desk = Desk::new();
    desk.crew("theirs", OLD, &["t1"], true);
    let asks = |conversation: &str| desk.room.tool(conversation, "agent_spawn", r#"{"role":"scout","brief":"three"}"#);
    desk.room.mind(|_, _, _| vec![crew_room::answers("Report")]);
    assert!(asks("theirs").is_error, "its log says it");
    desk.room.crews.forget_crew("theirs");
    assert_eq!(desk.clear().crews, 1);
    assert!(!desk.has(&format!("ai/crews/theirs/log-{OLD}.jsonl")), "the log is gone");
    let refused = asks("theirs");
    assert!(refused.is_error && refused.content.contains("profile_propose"), "{}", refused.content);
    let begun = asks("another");
    assert!(!begun.is_error, "{}", begun.content);
    let list = format!("ai/{}", crew_clearing::file("def", NOW));
    desk.room.root.create_dir(&list).expect("a folder where a list should be");
    assert!(asks("a third").is_error, "what cannot be read does not allow it");
}

#[test]
fn an_open_crew_stays_until_it_is_let_go_of() {
    let desk = Desk::new();
    desk.crew("s-1", OLD, &["a1"], true);
    let scouts = log(OLD, &["a1"], false).split_once('\n').expect("a profile").1.to_string();
    desk.put(&format!("ai/crews/s 2/log-{OLD}.jsonl").replace(' ', "_"), &scouts, OLD);
    let open = desk.room.crews.of("s 2");
    assert_eq!(open.snapshot().tasks.len(), 1);
    assert_eq!(desk.clear().crews, 1);
    assert!(!desk.has(&format!("ai/crews/s-1/log-{OLD}.jsonl")) && desk.has(&format!("ai/crews/s_2/log-{OLD}.jsonl")));
    desk.room.crews.forget_crew("s 2");
    *held(&desk.room.time.0) = Some(NOW + DAY_MS);
    // Opened, it was told again as history: that is of today, and its log's own days are what count.
    assert_eq!(desk.clear().crews, 1);
    assert!(!desk.has(&format!("ai/crews/s_2/log-{OLD}.jsonl")));
}

#[test]
fn a_transcript_that_is_a_later_crews_stays_with_it() {
    let desk = Desk::new();
    desk.crew("s-1", OLD, &["a1", "a2"], true);
    desk.crew("s-1", NOW - DAY_MS, &["a1"], true);
    assert_eq!(desk.clear().crews, 1);
    assert!(desk.has("ai/crews/s-1/a1/session.json") && !desk.has("ai/crews/s-1/a2/session.json"));
    assert!(desk.has(&format!("ai/crews/s-1/log-{}.jsonl", NOW - DAY_MS)));
}

#[test]
fn a_history_another_device_cleared_goes_here_and_does_not_come_back() {
    let desk = Desk::new();
    desk.crew("s-1", OLD, &["a1"], true);
    desk.clear();
    let line = all(&desk.folder()).into_iter().find(|(path, _)| path.contains("/ended-")).expect("a line");
    let phone = Desk::new();
    let history = format!("ai/{}", crew_history::path("s-1", &format!("log-{OLD}")));
    let other = format!("ai/{}", crew_history::path("s-1", &format!("log-{}", OLD + 1)));
    for path in [&history, &other] {
        phone.put(path, "{}", OLD);
    }
    phone.put(&line.0.replace("abc", "def"), std::str::from_utf8(&line.1).expect("words"), OLD);
    assert_eq!(phone.clear(), Cleared::default());
    assert!(!phone.has(&history) && phone.has(&other), "only the one a line tells of");
    // Sent once more by a device that had not heard of it.
    phone.put(&history, "{}", OLD);
    *held(&phone.room.time.0) = Some(NOW + DAY_MS);
    phone.clear();
    assert!(!phone.has(&history));
    // A line of another's never stands in for one of this device's own: a folder copied to a second computer has both.
    let own = format!("ai/{}", crew_clearing::file("abc", NOW));
    phone.crew("s-1", OLD, &["a1"], true);
    *held(&phone.room.time.0) = Some(NOW + 2 * DAY_MS);
    assert_eq!(phone.clear().crews, 1);
    assert!(phone.has(&own) && !phone.has(&format!("ai/crews/s-1/log-{OLD}.jsonl")));
    phone.put(&history, "{}", OLD);
    // Its log here is this device's own to judge.
    phone.crew("s-1", OLD, &["a1"], false);
    *held(&phone.room.time.0) = Some(NOW + 3 * DAY_MS);
    phone.clear();
    assert!(phone.has(&history) && phone.has(&format!("ai/crews/s-1/log-{OLD}.jsonl")));
}

#[test]
fn nothing_is_cleared_before_its_time() {
    let desk = Desk::new();
    desk.crew("s-1", OLD, &["a1"], true);
    desk.waited();
    let (ready, looks) = (desk.looks(), format!("ai/{LOOKS}"));
    let clears = |began| desk.room.crews.clear_old(began, &Stop::new());
    let first = all(&desk.folder());
    // Fourteen days from the first start over the Kotlin app's data.
    assert_eq!(clears(Some(NOW - 2 * DAY_MS)), None);
    // The first look ever, and one whose own record does not read.
    desk.room.root.remove_file(&looks).expect("gone");
    assert_eq!(clears(None), None);
    let made = Looks::read(std::str::from_utf8(&all(&desk.folder())[&looks]).expect("words")).expect("reads");
    assert_eq!((made.since, made.looked, made.whose.len()), (NOW, NOW, 12));
    desk.put(&looks, "{", NOW);
    assert_eq!(clears(None), None);
    // Stopped, as when the app closes.
    desk.put(&looks, &ready.words(), NOW);
    let stop = Stop::new();
    stop.stop();
    assert_eq!(desk.room.crews.clear_old(None, &stop).expect("a look").crews, 0);
    let after = all(&desk.folder());
    assert!(first.iter().all(|(path, was)| *path == looks || after.get(path) == Some(was)) && lines(&after).is_empty());
    // The same look, let go on, clears it.
    desk.put(&looks, &ready.words(), NOW);
    assert_eq!(desk.at(NOW).expect("a look").crews, 1);
}

/// The true days after its end on which the crew goes, where the app is opened at each of `opened` in hours after it, and the clock is out by
/// `out` days at each; the crew ended by a clock that was `ended` days out.
fn goes_on(ended: i64, opened: impl Iterator<Item = i64>, out: impl Fn(i64) -> i64) -> Option<i64> {
    const HOUR: i64 = DAY_MS / 24;
    let desk = Desk::new();
    let looks = Looks { since: NOW - 60 * DAY_MS, looked: NOW - DAY_MS, ..desk.looks() };
    desk.put(&format!("ai/{LOOKS}"), &looks.words(), NOW);
    let (run, by_clock) = (NOW + ended * DAY_MS, NOW + ended * DAY_MS);
    desk.crew("s-1", run, &["a1"], true);
    desk.put("ai/crews/s-1/wrote.json", &wrote("kept", run), by_clock);
    for hour in opened {
        desk.at(NOW + hour * HOUR + out(hour / 24) * DAY_MS);
        if !desk.has(&format!("ai/crews/s-1/log-{run}.jsonl")) {
            return Some(hour / 24);
        }
    }
    None
}

/// B1787: whichever way the clock is wrong, and whenever, a crew goes no more than a week early, and by a clock that flaps not at all.
#[test]
fn no_clock_hurries_the_thirty_days_by_more_than_a_week() {
    let daily = || (1..120).map(|day| day * 24 + 1);
    let right = |_| 0;
    assert_eq!(
        goes_on(0, daily(), right),
        Some(31),
        "the first look sees it ended, and thirty days are counted from it"
    );
    // Behind as it ended: its log says it ended long ago.
    for behind in [-20, -400] {
        assert_eq!(goes_on(behind, daily(), right), Some(31), "{behind}");
    }
    for ahead in [2, 7, 13, 20, 400] {
        // Ahead as it is looked at, from the fourth day and for good.
        let went = goes_on(0, daily(), |day| if day > 3 { ahead } else { 0 }).expect("it goes");
        assert!(went >= 31 - ahead.min(7), "{ahead}: {went}");
        // For a while, and put on and back each day.
        for out in [|day: i64| i64::from((3..9).contains(&day)), |day: i64| day % 2] {
            let went = goes_on(0, daily(), |day| out(day) * ahead);
            assert!(went.is_none_or(|went| went >= 30), "{ahead}: {went:?}");
        }
    }
    // Ahead as it ended: its own times keep it until they are thirty days old too.
    assert_eq!(goes_on(5, daily(), right), Some(35));
    // Both at once.
    assert!(goes_on(-20, daily(), |day| if day > 3 { 13 } else { 0 }) >= Some(24));
}

/// Thirty days are thirty days for whoever opens the app once a week or oftener, at whatever hour.
#[test]
fn nobody_who_opens_the_app_once_a_week_waits_for_long() {
    // Nine, half past eight, eight: each half an hour less than a day after the one before, and the app open for no longer than that.
    let went = goes_on(0, (1..200).map(|day| day * 24 - day / 2), |_| 0).expect("it goes");
    assert!((31..=33).contains(&went), "{went}");
    // Open all day, it asks again each hour.
    assert_eq!(goes_on(0, (25..).take(2000), |_| 0), Some(31));
    // Once a week: the first look a week after sees it ended, and the fifth after that is the first past thirty days.
    assert_eq!(goes_on(0, (1..60).map(|week| week * 7 * 24), |_| 0), Some(42));
    // Away for forty days, they do not count.
    assert_eq!(goes_on(0, (1..120).filter(|day| !(10..50).contains(day)).map(|day| day * 24), |_| 0), Some(72));
}

/// A log that grew and a decision that was made begin the days again, by a clock that is behind too; a change that waits ends them.
#[test]
fn what_is_added_or_decided_begins_the_days_again() {
    let log_at = format!("ai/crews/s-1/log-{OLD}.jsonl");
    let wrote_at = "ai/crews/s-1/wrote.json";
    let more = format!("{{\"seq\":999,\"at\":{},\"from\":\"a1\",\"kind\":\"note\"}}\n", OLD - 9 * DAY_MS);
    for what in ["nothing", "log", "decided", "waits"] {
        let desk = Desk::new();
        desk.crew("s-1", OLD, &["a1"], true);
        desk.put(wrote_at, &wrote("kept", OLD), OLD);
        desk.waited();
        match what {
            "log" => desk.put(&log_at, &(log(OLD, &["a1"], true) + &more), OLD),
            "decided" => desk.put(wrote_at, &wrote("undone", OLD), OLD - 9 * DAY_MS),
            "waits" => {
                desk.put(wrote_at, &wrote("pending", OLD), OLD);
                assert_eq!(desk.at(NOW).expect("a look").crews, 0);
                desk.put(wrote_at, &wrote("kept", OLD), OLD);
            }
            _ => {}
        }
        let after = i64::from(what == "waits");
        let first = desk.at(NOW + after * DAY_MS).expect("a look").crews;
        assert_eq!(first, usize::from(what == "nothing"), "{what}");
        if first == 0 {
            for day in 1..30 {
                assert_eq!(desk.at(NOW + (after + day) * DAY_MS).expect("a look").crews, 0, "{what}, {day}");
            }
            assert_eq!(desk.at(NOW + (after + 30) * DAY_MS).expect("a look").crews, 1, "{what}");
        }
    }
}

/// An app before the count knew nothing of it, and drops it: it begins again.
#[test]
fn the_file_of_an_older_app_begins_the_count() {
    let desk = Desk::new();
    desk.crew("s-1", OLD, &["a1"], true);
    let older = format!(r#"{{"since":{},"looked":{},"whose":"abc","told":true}}"#, NOW - 90 * DAY_MS, NOW - DAY_MS);
    desk.put(&format!("ai/{LOOKS}"), &older, NOW);
    for day in 0..30 {
        assert_eq!(desk.at(NOW + day * DAY_MS).expect("a look").crews, 0, "{day}");
    }
    assert_eq!((desk.looks().counted, desk.looks().had.len(), desk.looks().told), (29 * DAY_MS, 1, true));
    assert_eq!(desk.at(NOW + 30 * DAY_MS).expect("a look").crews, 1);
    // What is cleared is counted no more.
    desk.at(NOW + 31 * DAY_MS);
    assert!(desk.looks().had.is_empty());
}

/// Files that are there no more after `left` changes, as when the app is ended: with `torn`, half of the last line is written.
struct Ends {
    files: AiFiles,
    left: AtomicUsize,
    torn: bool,
    /// A line is said to be written and is not, as a disk that lies has it.
    lies: bool,
    /// What was changed, in order.
    did: Mutex<Vec<String>>,
}

impl Ends {
    fn may(&self, what: String) -> Result<(), String> {
        let ended = self.left.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_err();
        if ended {
            return Err("ended".to_string());
        }
        held(&self.did).push(what);
        Ok(())
    }
}

impl Files for Ends {
    fn read(&self, path: &str) -> Option<String> {
        self.files.read(path)
    }

    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
        if text.is_none() && self.files.size(path).is_none() {
            return Ok(());
        }
        self.may(format!("{} {path}", if text.is_some() { "write" } else { "delete" }))?;
        self.files.write(path, text)
    }

    fn append_line(&self, path: &str, line: &str) -> Result<(), String> {
        if let Err(why) = self.may(format!("line {path}")) {
            if self.torn {
                let _ = self.files.append(path, &line[..line.len() / 2]);
            }
            return Err(why);
        }
        if self.lies { Ok(()) } else { self.files.append_line(path, line) }
    }

    fn size(&self, path: &str) -> Option<u64> {
        self.files.size(path)
    }

    fn changed(&self, path: &str) -> Option<i64> {
        self.files.changed(path)
    }

    fn list(&self, folder: &str) -> Vec<String> {
        self.files.list(folder)
    }

    fn is_folder(&self, folder: &str) -> bool {
        self.files.is_folder(folder)
    }

    fn remove_empty(&self, folder: &str) {
        if self.may(format!("folder {folder}")).is_ok() {
            self.files.remove_empty(folder);
        }
    }
}

#[test]
fn ended_at_any_step_a_crew_is_whole_or_has_its_line_and_the_next_day_clears_the_rest() {
    for torn in [false, true] {
        let mut at = 0;
        loop {
            let desk = Desk::new();
            desk.crew("s-1", OLD, &["a1", "a2"], true);
            desk.crew("s-2", OLD + 1, &["a1"], true);
            desk.waited();
            let before = all(&desk.folder());
            let files = Arc::new(Ends {
                files: AiFiles::new(desk.room.root.clone()),
                left: AtomicUsize::new(at),
                torn,
                lies: false,
                did: Mutex::default(),
            });
            let traces = || Traces::new(desk.room.root.clone(), desk.room.time.clone());
            let crews = Crews::new(desk.room.desk.clone(), files.clone(), traces(), "1");
            let done = crews.clear_old(None, &Stop::new());
            let cut = files.left.load(Ordering::SeqCst) == 0;
            let now = all(&desk.folder());
            let known = lines(&now);
            for (path, was) in before.iter().filter(|(path, _)| path.starts_with("ai/crew") && !is_own(path)) {
                let of = path.split('/').nth(2).expect("a conversation");
                let line = known.iter().any(|id| id.split_once('/').expect("an id").0 == of);
                assert!(line || now.get(path) == Some(was), "at {at}, {path}: {done:?}");
            }
            // A log goes last: while there is anything else of its crew's, it is there.
            for (of, began) in [("s-1", OLD), ("s-2", OLD + 1)] {
                let left = now.keys().any(|p| {
                    p.starts_with(&format!("ai/crews/{of}/")) || p.starts_with(&format!("ai/crewhistory/{of}/"))
                });
                assert_eq!(left, now.contains_key(&format!("ai/crews/{of}/log-{began}.jsonl")), "at {at}, {of}");
            }
            // The next day, the app opened again.
            for day in 1..3 {
                *held(&desk.room.time.0) = Some(NOW + day * DAY_MS);
                desk.room.crews.clear_old(None, &Stop::new());
            }
            let end = all(&desk.folder());
            let mut told = lines(&end);
            told.sort_unstable();
            assert_eq!(told, [format!("s-1/log-{OLD}"), format!("s-2/log-{}", OLD + 1)], "at {at}");
            assert!(end.keys().all(|path| is_own(path) || !path.starts_with("ai/crew")), "at {at}: {:?}", end.keys());
            if !cut {
                let did = held(&files.did);
                let first = |word: &str| did.iter().position(|d| d.contains(word)).expect("done");
                assert!(first("line ") < first("delete "), "{did:?}");
                assert!(first("s-1/a2/session.json") < first("delete crewhistory/s-1") && did.len() > 10, "{did:?}");
                break;
            }
            at += 1;
        }
        assert!(at > 10, "{at}");
    }
}

#[test]
fn a_line_said_to_be_written_that_is_not_there_clears_nothing() {
    let desk = Desk::new();
    desk.crew("s-1", OLD, &["a1"], true);
    desk.waited();
    let before = all(&desk.folder());
    let files = Arc::new(Ends {
        files: AiFiles::new(desk.room.root.clone()),
        left: AtomicUsize::new(usize::MAX),
        torn: false,
        lies: true,
        did: Mutex::default(),
    });
    let traces = Traces::new(desk.room.root.clone(), desk.room.time.clone());
    let crews = Crews::new(desk.room.desk.clone(), files, traces, "1");
    let done = crews.clear_old(None, &Stop::new()).expect("a look");
    assert!(done.crews == 0 && done.broke.is_some(), "{done:?}");
    let after = all(&desk.folder());
    assert!(before.iter().all(|(path, was)| is_own(path) || after.get(path) == Some(was)));
}

#[test]
fn a_line_that_cannot_be_kept_or_a_list_that_does_not_read_clears_nothing() {
    let desk = Desk::new();
    desk.crew("s-1", OLD, &["a1"], true);
    let file = format!("ai/{}", crew_clearing::file("abc", NOW));
    // A folder where the file should be: it neither reads nor takes a line.
    desk.room.root.create_dir(&file).expect("a folder");
    let done = desk.clear();
    assert!(done.crews == 0 && done.broke.is_some(), "{done:?}");
    assert!(desk.has(&format!("ai/crews/s-1/log-{OLD}.jsonl")) && desk.has("ai/crews/s-1/a1/session.json"));
    assert!(!crew_log::read(&log(OLD, &["a1"], true)).is_empty());
}
